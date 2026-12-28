//! Integration tests for the Workbench layout, hit-testing, safety invariants, and PNG previews.

use std::fs;
use std::path::PathBuf;

use app::{render_all_previews, WorkbenchController, PREVIEW_FILES};
use domain::{
    DeviceKind, DpiConfig, DpiStage, LightingConfig, LightingEffect, PollingRate, RgbColor, UsbId,
};
use hidpp::{
    codec::{
        lighting::{
            LightingEffectInfo, LightingZoneInfo, EFFECT_ID_BREATHING, EFFECT_ID_CYCLE,
            EFFECT_ID_FIXED, EFFECT_ID_OFF,
        },
        onboard_profiles::{self, OnboardMode, PROFILE_FORMAT_G915},
    },
    DeviceSession, FeatureId, MockTransport,
};
use win32_shell::{HostMetrics, ShellCallbacks, ShellEvent, WindowKind};

#[test]
fn mock_controller_enforces_backup_before_write_and_revert() {
    let mut controller = WorkbenchController::new_mock();
    assert_eq!(controller.devices.len(), 3);
    assert_eq!(
        controller.selected_device_id.as_deref(),
        Some("g-pro-x-lightspeed")
    );

    if let Some(dev) = controller.active_device_mut() {
        dev.panel
            .set_polling_rate(PollingRate::Hz2000)
            .expect("high-speed polling supported");
        assert!(dev.panel.is_dirty);
        assert!(dev.panel.commit_bar.can_write());
        assert!(dev.panel.commit_bar.can_revert());
    }

    if let Some(dev) = controller.active_device_mut() {
        dev.panel.revert();
        assert!(!dev.panel.is_dirty);
        assert_eq!(dev.panel.polling_rate, Some(PollingRate::Hz1000));
    }

    if let Some(dev) = controller.active_device_mut() {
        dev.panel
            .set_polling_rate(PollingRate::Hz4000)
            .expect("4kHz supported");
    }
    controller.commit_active_onboard();
    let dev = controller.active_device().expect("active device");
    assert!(!dev.panel.is_dirty);
    assert!(dev
        .panel
        .last_backup_label
        .as_deref()
        .is_some_and(|s| s.starts_with("slot-0-ts-")));
}

#[test]
fn read_only_safety_lock_disables_all_write_controls() {
    let mut controller = WorkbenchController::new_mock();
    controller.lock_active_read_only("unrecognized feature 0x8100 schema version");
    assert!(controller.has_any_read_only());

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let frame = controller.render_main(1040, 680, metrics);
    assert_eq!(frame.framebuffer.width, 1040);
    assert_eq!(frame.framebuffer.height, 680);
    let active = controller.active_device().expect("active device");
    assert_eq!(active.protocol_guard_label, "Fail-closed (0x8100)");
    assert!(active.panel.safety_banner.as_ref().is_some_and(|b| b
        .detail
        .contains("unrecognized feature 0x8100 schema version")));
    assert!(matches!(
        &active.panel.commit_bar,
        ui::CommitBarState::WriteLocked { reason }
            if reason == "unrecognized feature 0x8100 schema version"
    ));

    controller.lock_active_read_only("device protocol probe failed");
    assert_eq!(
        controller
            .active_device()
            .expect("active device")
            .protocol_guard_label,
        "Fail-closed (HID++ unverified)"
    );

    let dev = controller.active_device_mut().expect("active device");
    assert!(dev.panel.set_polling_rate(PollingRate::Hz2000).is_err());
    assert!(dev.panel.select_slot(1).is_err());
    assert!(!dev.panel.commit_bar.can_write());
    assert!(!dev.panel.commit_bar.can_revert());

    controller.open_import_modal();
    let modal = controller.import_modal.as_ref().expect("import modal open");
    assert!(modal.is_read_only);
    assert!(!modal.can_import());
}

#[test]
fn device_switching_and_tray_popover_render_cleanly() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(12.2),
        reduced_motion: false,
        dpi_scale: 1.0,
    };

    for id in [
        "g-pro-x-lightspeed",
        "g915-x-lightspeed-tkl",
        "g-pro-x-headset",
    ] {
        controller.select_device(id);
        assert_eq!(controller.selected_device_id.as_deref(), Some(id));
        let frame = controller.render_main(1040, 680, metrics);
        assert_eq!(frame.framebuffer.width, 1040);
        assert_eq!(frame.framebuffer.height, 680);
        assert!(!frame.texts.is_empty());
    }

    let pop_h = controller.desired_popover_height();
    let pop_frame = controller.render_popover(352, pop_h, metrics);
    assert_eq!(pop_frame.framebuffer.width, 352);
    assert_eq!(pop_frame.framebuffer.height, pop_h);

    controller.open_import_modal();
    assert!(controller.import_modal.is_some());
    let _ = controller.handle_event(ShellEvent::KeyDown {
        vk: 0x1B,
        ctrl: false,
    });
    assert!(controller.import_modal.is_none());

    let action = controller.handle_event(ShellEvent::WindowClose);
    assert_eq!(action, win32_shell::ShellAction::Quit);

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: -10.0,
        y: -10.0,
    });
}

#[test]
fn headless_preview_renders_all_seven_valid_pngs() {
    let dir = std::env::temp_dir().join(format!("libreghub-preview-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let paths: Vec<PathBuf> = render_all_previews(&dir).expect("render previews");
    assert_eq!(paths.len(), PREVIEW_FILES.len());

    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    for expected in PREVIEW_FILES {
        let p = dir.join(expected);
        let bytes = fs::read(&p).expect("png file exists");
        assert!(bytes.len() > 1024, "{} unexpectedly small", expected);
        assert_eq!(&bytes[..8], &PNG_SIG, "{} missing PNG signature", expected);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn two_hundred_dpi_stacked_layout_renders_without_panic() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 2.0,
    };
    let frame = controller.render_main(1040, 1180, metrics);
    assert_eq!(frame.framebuffer.width, 1040);
    assert_eq!(frame.framebuffer.height, 1180);
    assert!(frame.texts.iter().any(|t| t.text.contains("Connected (3)")));
}

#[test]
fn scrolled_controls_hits_are_clipped_to_controls_pane() {
    let mut controller = WorkbenchController::new_mock();
    controller.controls_scroll_y = 220.0;
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let header_bottom = 40.0 + 52.0;
    let commit_top = 680.0 - 48.0;
    for region in hits {
        match region.target {
            app::workbench::HitTarget::SelectSlot(_)
            | app::workbench::HitTarget::SelectDpiStage(_)
            | app::workbench::HitTarget::DpiSlider { .. }
            | app::workbench::HitTarget::SelectPollingRate(_)
            | app::workbench::HitTarget::CycleMouseButtonAction => {
                assert!(
                    region.rect.y >= header_bottom - 0.5,
                    "scrolled hit leaked into header: {:?}",
                    region
                );
                assert!(
                    region.rect.bottom() <= commit_top + 0.5,
                    "scrolled hit leaked into commit bar: {:?}",
                    region
                );
            }
            _ => {}
        }
    }
}

#[test]
fn dpi_slider_drag_supports_25600_dpi_and_numeric_readouts_disable_ellipsis() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.ends_with("DPI") && t.no_ellipsis));
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.contains("Memory:") && t.no_ellipsis));

    let slider_hit = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::DpiSlider { track } => Some(track),
            _ => None,
        })
        .expect("dpi slider hit region");
    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: slider_hit.right(),
        y: slider_hit.y,
    });
    let active_dpi = controller
        .active_device()
        .and_then(|d| d.panel.dpi.as_ref())
        .and_then(|dpi| dpi.current())
        .map(|s| s.x)
        .expect("active dpi stage");
    assert_eq!(active_dpi, 25_600);
}

#[test]
fn live_session_hydration_identifies_all_devices_and_disambiguates_ids() {
    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;

    let mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    let mut kb_transport = MockTransport::g915_x_lightspeed_tkl();
    kb_transport.state_mut().info.usb_id = UsbId::new(0x046D, 0xC547);
    kb_transport.state_mut().info.kind = DeviceKind::Mouse;
    let kb = DeviceSession::new(kb_transport);
    let hs = DeviceSession::new(MockTransport::g_pro_x_headset());
    let dup_mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());

    controller.add_hydrated_mock_session(mouse);
    controller.add_hydrated_mock_session(kb);
    controller.add_hydrated_mock_session(hs);
    controller.add_hydrated_mock_session(dup_mouse);

    assert_eq!(controller.devices.len(), 4);
    assert_eq!(controller.devices[0].summary.id, "g-pro-x-lightspeed");
    assert_eq!(controller.devices[0].summary.kind, DeviceKind::Mouse);
    assert_eq!(
        controller.devices[0].protocol_guard_label,
        "HID++ 4.5 verified"
    );
    assert_eq!(
        controller.devices[0].identity_pill,
        "USB 046D:C094 · Slot 1"
    );
    assert_eq!(controller.devices[0].panel.slots.len(), 2);

    assert_eq!(controller.devices[1].summary.id, "g915-x-lightspeed-tkl");
    assert_eq!(controller.devices[1].summary.kind, DeviceKind::Keyboard);
    assert_eq!(
        controller.devices[1].protocol_guard_label,
        "HID++ 4.5 verified"
    );
    assert!(!controller.devices[1].panel.lighting.is_empty());

    assert_eq!(controller.devices[2].summary.id, "g-pro-x-headset");
    assert_eq!(controller.devices[2].summary.kind, DeviceKind::Headset);
    assert_eq!(
        controller.devices[2].protocol_guard_label,
        "HID++ 4.2 verified"
    );
    assert_eq!(
        controller.devices[2].panel.sidetone.map(|s| s.as_percent()),
        Some(40)
    );

    assert_eq!(controller.devices[3].summary.id, "g-pro-x-lightspeed-2");

    let mut fallback_transport = MockTransport::g915_x_lightspeed_tkl();
    fallback_transport.state_mut().onboard_sectors.clear();
    controller.add_hydrated_mock_session(DeviceSession::new(fallback_transport));
    let fallback_dev = controller.devices.last().expect("fallback keyboard");
    assert_eq!(fallback_dev.panel.slots.len(), 1);
    assert_eq!(fallback_dev.panel.slots[0].name, "Live Profile");
    assert!(!fallback_dev.panel.lighting.is_empty());
}

#[test]
fn commit_on_format_four_keyboard_uses_live_rgb_and_never_writes_flash() {
    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller
        .add_hydrated_mock_session(DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()));
    controller.select_device("g915-x-lightspeed-tkl");

    let new_cfg = LightingConfig::new(
        0,
        LightingEffect::Breathing {
            color: RgbColor::new(52, 211, 153),
            period_ms: 2600,
        },
        80,
    )
    .expect("valid lighting config");
    controller
        .active_device_mut()
        .expect("keyboard active")
        .panel
        .set_lighting(vec![new_cfg])
        .expect("stage lighting");
    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");

    controller.commit_active_onboard();

    let kb = controller.active_device().expect("keyboard active");
    assert!(!kb.panel.is_dirty);
    assert!(kb
        .panel
        .last_backup_label
        .as_deref()
        .is_some_and(|l| l.starts_with("slot-0-ts-")));

    let reqs = controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("recorded requests");
    assert!(reqs
        .iter()
        .any(|r| r.feature_index() == 6 && r.function_id() == 0x05));
    assert!(reqs
        .iter()
        .any(|r| r.feature_index() == 6 && r.function_id() == 0x01));
    assert!(reqs.iter().all(|r| {
        !(r.feature_index() == 7 && matches!(r.function_id(), 0x01 | 0x06 | 0x07 | 0x08))
    }));
}

#[test]
fn commit_on_format_three_mouse_reads_backs_up_and_writes_valid_crc_sector() {
    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(MockTransport::g_pro_x_lightspeed()));
    controller.select_device("g-pro-x-lightspeed");

    controller
        .active_device_mut()
        .expect("mouse active")
        .panel
        .set_polling_rate(PollingRate::Hz4000)
        .expect("stage 4kHz");
    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");

    controller.commit_active_onboard();

    let mouse = controller.active_device().expect("mouse active");
    assert!(!mouse.panel.is_dirty);
    assert!(mouse
        .panel
        .last_backup_label
        .as_deref()
        .is_some_and(|l| l.starts_with("slot-0-ts-")));

    let reqs = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("recorded requests");
    let first_read = reqs
        .iter()
        .position(|r| r.feature_index() == 10 && r.function_id() == 0x05)
        .expect("memoryRead before write");
    let addr_write = reqs
        .iter()
        .position(|r| r.feature_index() == 10 && r.function_id() == 0x06)
        .expect("memoryAddrWrite");
    let write_end = reqs
        .iter()
        .position(|r| r.feature_index() == 10 && r.function_id() == 0x08)
        .expect("memoryWriteEnd");
    assert!(first_read < addr_write);
    assert!(addr_write < write_end);

    let mut written = Vec::new();
    for req in reqs {
        if req.feature_index() == 10 && req.function_id() == 0x07 {
            written.extend_from_slice(&req.payload()[..16]);
        }
    }
    assert_eq!(written.len(), 256);
    assert!(onboard_profiles::verify_sector_crc(&written));
}

#[test]
fn tray_quick_actions_send_verified_commands_and_respect_read_only() {
    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(MockTransport::g_pro_x_lightspeed()));
    controller
        .add_hydrated_mock_session(DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()));

    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let pop_h = controller.desired_popover_height();
    let (_frame, hits) =
        app::workbench::renderer::render_tray_popover(&controller, 352, pop_h, metrics);
    let _ = controller.render_popover(352, pop_h, metrics);

    let slot_rect = hits
        .iter()
        .find_map(|r| match &r.target {
            app::workbench::HitTarget::TraySelectSlot { device_id, slot }
                if device_id == "g-pro-x-lightspeed" && *slot == 1 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("tray slot 1 hit");
    let dpi_rect = hits
        .iter()
        .find_map(|r| match &r.target {
            app::workbench::HitTarget::TraySelectDpi {
                device_id,
                stage_index,
            } if device_id == "g-pro-x-lightspeed" && *stage_index == 1 => Some(r.rect),
            _ => None,
        })
        .expect("tray dpi hit");
    let rgb_rect = hits
        .iter()
        .find_map(|r| match &r.target {
            app::workbench::HitTarget::TrayToggleRgb { device_id }
                if device_id == "g915-x-lightspeed-tkl" =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("tray rgb hit");

    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");
    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::TrayPopover,
        x: slot_rect.x + slot_rect.w * 0.5,
        y: slot_rect.y + slot_rect.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::TrayPopover,
        x: dpi_rect.x + dpi_rect.w * 0.5,
        y: dpi_rect.y + dpi_rect.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::TrayPopover,
        x: rgb_rect.x + rgb_rect.w * 0.5,
        y: rgb_rect.y + rgb_rect.h * 0.5,
    });

    let mouse_reqs = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("mouse requests");
    assert!(mouse_reqs.iter().any(|r| {
        r.feature_index() == 10 && r.function_id() == 0x03 && r.payload()[..2] == [0x00, 0x02]
    }));
    assert!(mouse_reqs
        .iter()
        .any(|r| r.feature_index() == 10 && r.function_id() == 0x0C && r.payload()[0] == 1));

    let kb_reqs = controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb requests");
    assert!(kb_reqs
        .iter()
        .any(|r| r.feature_index() == 6 && r.function_id() == 0x01));

    assert!(
        !controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g-pro-x-lightspeed")
            .expect("mouse")
            .panel
            .is_dirty
    );
    assert!(
        !controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
            .expect("kb")
            .panel
            .is_dirty
    );

    controller.select_device("g-pro-x-lightspeed");
    controller.lock_active_read_only("locked for test");
    controller.select_device("g915-x-lightspeed-tkl");
    controller.lock_active_read_only("locked for test");
    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");
    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");

    let _ = controller.render_popover(352, pop_h, metrics);
    for rect in [slot_rect, dpi_rect, rgb_rect] {
        let _ = controller.handle_event(ShellEvent::PointerDown {
            window: WindowKind::TrayPopover,
            x: rect.x + rect.w * 0.5,
            y: rect.y + rect.h * 0.5,
        });
    }
    assert!(controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("mouse requests")
        .is_empty());
    assert!(controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb requests")
        .is_empty());
}

fn sample_rgb_zones() -> Vec<LightingZoneInfo> {
    let effects = vec![
        LightingEffectInfo {
            index: 0,
            effect_id: EFFECT_ID_OFF,
        },
        LightingEffectInfo {
            index: 1,
            effect_id: EFFECT_ID_FIXED,
        },
        LightingEffectInfo {
            index: 2,
            effect_id: EFFECT_ID_CYCLE,
        },
        LightingEffectInfo {
            index: 3,
            effect_id: EFFECT_ID_BREATHING,
        },
    ];
    vec![
        LightingZoneInfo {
            zone_id: 0,
            location: 0x0001,
            effects: effects.clone(),
        },
        LightingZoneInfo {
            zone_id: 1,
            location: 0x0002,
            effects,
        },
    ]
}

#[test]
fn path_a_host_mode_mouse_syncs_live_dpi_without_clobbering_rgb() {
    let mut transport = MockTransport::g_pro_x_lightspeed();
    transport.state_mut().onboard_mode = OnboardMode::Host;
    transport.state_mut().features.push(FeatureId::RGB_EFFECTS);
    transport.state_mut().lighting_zones = sample_rgb_zones();

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(transport));
    controller.select_device("g-pro-x-lightspeed");

    let new_dpi = DpiConfig::new(
        1,
        vec![
            DpiStage::symmetric(0, 800).expect("800"),
            DpiStage::symmetric(1, 1600).expect("1600"),
        ],
    )
    .expect("dpi config");
    controller
        .active_device_mut()
        .expect("mouse active")
        .panel
        .set_dpi(new_dpi)
        .expect("stage dpi");
    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");

    controller.commit_active_onboard();

    let mouse = controller.active_device().expect("mouse active");
    assert!(!mouse.panel.is_dirty);
    assert!(mouse
        .panel
        .last_backup_label
        .as_deref()
        .is_some_and(|l| l.starts_with("slot-0-ts-")));

    let reqs = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("recorded requests");
    assert!(reqs
        .iter()
        .any(|r| r.feature_index() == 10 && r.function_id() == 0x06));
    assert!(reqs
        .iter()
        .any(|r| r.feature_index() == 6 && r.function_id() == 0x06));
    assert!(reqs.iter().all(|r| r.feature_index() != 11));
}

#[test]
fn path_b_rgb_only_edit_emits_zero_dpi_or_polling_writes() {
    let mut transport = MockTransport::g_pro_x_lightspeed();
    if let Some(desc) = transport.state_mut().onboard_desc.as_mut() {
        desc.profile_format_id = PROFILE_FORMAT_G915;
    }
    transport.state_mut().features.push(FeatureId::RGB_EFFECTS);
    transport.state_mut().lighting_zones = sample_rgb_zones();

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(transport));
    controller.select_device("g-pro-x-lightspeed");

    let cfg = LightingConfig::new(
        1,
        LightingEffect::Breathing {
            color: RgbColor::new(52, 211, 153),
            period_ms: 2600,
        },
        75,
    )
    .expect("valid cfg");
    controller
        .active_device_mut()
        .expect("mouse active")
        .panel
        .set_lighting(vec![cfg])
        .expect("stage rgb");
    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");

    controller.commit_active_onboard();

    let mouse = controller.active_device().expect("mouse active");
    assert!(!mouse.panel.is_dirty);
    assert!(mouse.panel.last_backup_label.is_some());

    let reqs = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("recorded requests");
    assert!(reqs
        .iter()
        .any(|r| r.feature_index() == 11 && r.function_id() == 0x01 && r.payload()[0] == 1));
    assert!(reqs
        .iter()
        .all(|r| !(r.feature_index() == 6 && r.function_id() == 0x06)));
    assert!(reqs
        .iter()
        .all(|r| !(r.feature_index() == 5 && r.function_id() == 0x03)));
    assert!(reqs
        .iter()
        .all(|r| !(r.feature_index() == 8 && r.function_id() == 0x03)));
    assert!(reqs
        .iter()
        .all(|r| !(r.feature_index() == 7 && r.function_id() == 0x02)));
    assert!(reqs.iter().all(|r| {
        !(r.feature_index() == 10 && matches!(r.function_id(), 0x01 | 0x06 | 0x07 | 0x08))
    }));
}

#[test]
fn select_slot_in_host_mode_skips_set_current_profile_and_banner() {
    let mut transport = MockTransport::g_pro_x_lightspeed();
    transport.state_mut().onboard_mode = OnboardMode::Host;

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(transport));
    controller.select_device("g-pro-x-lightspeed");

    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let _ = controller.render_main(1040, 680, metrics);
    let slot_rect = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectSlot(1) => Some(r.rect),
            _ => None,
        })
        .expect("slot 1 button");

    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: slot_rect.x + slot_rect.w * 0.5,
        y: slot_rect.y + slot_rect.h * 0.5,
    });

    let reqs = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("recorded requests");
    assert!(reqs
        .iter()
        .all(|r| !(r.feature_index() == 10 && r.function_id() == 0x03)));
    assert!(controller
        .active_device()
        .expect("mouse active")
        .panel
        .safety_banner
        .is_none());
}

#[test]
fn repeated_sidetone_drag_at_same_percent_emits_single_write() {
    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(MockTransport::g_pro_x_headset()));
    controller.select_device("g-pro-x-headset");

    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let _ = controller.render_main(1040, 680, metrics);
    let track = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SidetoneSlider { track } => Some(track),
            _ => None,
        })
        .expect("sidetone slider track");

    let target_x = track.x + track.w * 0.6;
    controller.clear_mock_recorded_requests("g-pro-x-headset");

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: target_x,
        y: track.y,
    });
    let _ = controller.handle_event(ShellEvent::PointerMove {
        window: WindowKind::Main,
        x: target_x,
        y: track.y,
    });
    let _ = controller.handle_event(ShellEvent::PointerMove {
        window: WindowKind::Main,
        x: target_x,
        y: track.y,
    });

    let write_count = controller
        .mock_recorded_requests("g-pro-x-headset")
        .expect("headset requests")
        .iter()
        .filter(|r| r.feature_index() == 5 && r.function_id() == 0x01)
        .count();
    assert_eq!(write_count, 1);
}

#[test]
fn foreground_auto_switch_deduplicates_restores_and_blocks_read_only() {
    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(MockTransport::g_pro_x_lightspeed()));
    controller
        .add_hydrated_mock_session(DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()));
    controller.select_device("g-pro-x-lightspeed");

    let baseline_rate = controller
        .active_device()
        .expect("mouse active")
        .panel
        .polling_rate;
    let baseline_slot = controller
        .active_device()
        .expect("mouse active")
        .panel
        .active_slot;

    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");
    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some(r"C:\Steam\cs2.exe".to_string()),
    });
    assert_eq!(controller.active_auto_rule_id.as_deref(), Some("cs2"));
    assert_eq!(controller.foreground_process.as_deref(), Some("cs2.exe"));
    let tx_after_match = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("mouse requests")
        .len();
    assert!(tx_after_match > 0);
    assert!(
        !controller
            .active_device()
            .expect("mouse active")
            .panel
            .is_dirty
    );

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("CS2.EXE".to_string()),
    });
    let tx_after_dup = controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("mouse requests")
        .len();
    assert_eq!(tx_after_dup, tx_after_match);

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("explorer.exe".to_string()),
    });
    assert!(controller.active_auto_rule_id.is_none());
    assert_eq!(
        controller
            .active_device()
            .expect("mouse active")
            .panel
            .polling_rate,
        baseline_rate
    );
    assert_eq!(
        controller
            .active_device()
            .expect("mouse active")
            .panel
            .active_slot,
        baseline_slot
    );

    controller.lock_active_read_only("locked for safety test");
    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");
    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("cs2.exe".to_string()),
    });
    assert!(controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .expect("mouse requests")
        .is_empty());
}

#[test]
fn battery_refresh_tick_updates_summary_and_tray_badge_picks_lowest_battery() {
    use domain::{BatteryStatus, ChargingState};
    use win32_shell::ShellAction;

    let mut controller = WorkbenchController::new_mock();
    assert_eq!(
        controller.handle_event(ShellEvent::BatteryRefreshTick),
        ShellAction::None
    );

    let low = BatteryStatus {
        percentage: 12,
        next_percentage: None,
        charging_state: ChargingState::Discharging,
    };
    controller.set_mock_battery_status("g915-x-lightspeed-tkl", Some(low));

    assert_eq!(
        controller.handle_event(ShellEvent::BatteryRefreshTick),
        ShellAction::Redraw
    );
    let kb = controller
        .devices
        .iter()
        .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
        .expect("keyboard present");
    assert_eq!(kb.summary.battery_percentage, Some(12));
    assert_eq!(kb.summary.metric_label, "12%");

    let badge = controller.tray_badge_state();
    assert_eq!(badge.battery_percent, Some(12));
    assert!(!badge.is_charging);
    assert_eq!(
        badge.accent_color,
        app::workbench::canvas::to_shell_color(controller.theme.colors.danger)
    );
    assert!(badge.tooltip.contains("12%"));

    let charging = BatteryStatus {
        percentage: 10,
        next_percentage: None,
        charging_state: ChargingState::Charging,
    };
    controller.set_mock_battery_status("g915-x-lightspeed-tkl", Some(charging));
    assert_eq!(
        controller.handle_event(ShellEvent::BatteryRefreshTick),
        ShellAction::Redraw
    );
    let charging_badge = controller.tray_badge_state();
    assert_eq!(charging_badge.battery_percent, Some(10));
    assert!(charging_badge.is_charging);
    assert!(charging_badge.tooltip.contains("(charging)"));
}

#[test]
fn automation_card_hits_and_startup_menu_toggle_state() {
    let mut controller = WorkbenchController::new_mock();
    assert!(!controller.startup_enabled());
    assert!(controller.auto_switch_config.enabled);

    let _ = controller.handle_event(ShellEvent::TrayMenuToggleStartup);
    assert!(controller.startup_enabled());

    controller.controls_scroll_y = 320.0;
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let _ = controller.render_main(1040, 680, metrics);

    let master_rect = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleAutoSwitch => Some(r.rect),
            _ => None,
        })
        .expect("ToggleAutoSwitch hit region");
    let rule_rect = hits
        .iter()
        .find_map(|r| match &r.target {
            app::workbench::HitTarget::ToggleAutoSwitchRule(id) if id == "cs2" => Some(r.rect),
            _ => None,
        })
        .expect("ToggleAutoSwitchRule(cs2) hit region");
    let startup_rect = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleStartWithWindows => Some(r.rect),
            _ => None,
        })
        .expect("ToggleStartWithWindows hit region");

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: master_rect.x + master_rect.w * 0.5,
        y: master_rect.y + master_rect.h * 0.5,
    });
    assert!(!controller.auto_switch_config.enabled);

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: rule_rect.x + rule_rect.w * 0.5,
        y: rule_rect.y + rule_rect.h * 0.5,
    });
    assert!(
        !controller
            .auto_switch_config
            .rules
            .iter()
            .find(|r| r.id == "cs2")
            .expect("cs2 rule")
            .enabled
    );

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: startup_rect.x + startup_rect.w * 0.5,
        y: startup_rect.y + startup_rect.h * 0.5,
    });
    assert!(!controller.startup_enabled());
}

#[test]
fn game_a_to_game_b_transition_restores_dropped_device_and_tracks_second_rule_edits() {
    use domain::AppProfileRule;

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(MockTransport::g_pro_x_lightspeed()));
    controller
        .add_hydrated_mock_session(DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()));
    controller.auto_switch_config.rules.clear();

    let kb_baseline_lighting = controller
        .devices
        .iter()
        .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
        .expect("keyboard")
        .panel
        .lighting
        .clone();
    let mouse_baseline_rate = controller
        .devices
        .iter()
        .find(|d| d.summary.id == "g-pro-x-lightspeed")
        .expect("mouse")
        .panel
        .polling_rate;

    let game_a_lighting = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(255, 0, 80),
        },
        90,
    )
    .expect("valid game a lighting");
    let game_a_alt_lighting = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(0, 255, 128),
        },
        45,
    )
    .expect("valid game a alt lighting");

    controller
        .upsert_auto_switch_rule(
            AppProfileRule::new(
                "game-a-mouse",
                "gamea.exe",
                "Game A Mouse",
                "g-pro-x-lightspeed",
                None,
                None,
                Some(PollingRate::Hz4000),
                None,
                true,
            )
            .expect("rule"),
        )
        .expect("upsert");
    controller
        .upsert_auto_switch_rule(
            AppProfileRule::new(
                "game-a-kb",
                "gamea.exe",
                "Game A KB",
                "g915-x-lightspeed-tkl",
                None,
                None,
                None,
                Some(game_a_lighting),
                true,
            )
            .expect("rule"),
        )
        .expect("upsert");
    controller
        .upsert_auto_switch_rule(
            AppProfileRule::new(
                "game-b-mouse",
                "gameb.exe",
                "Game B Mouse",
                "g-pro-x-lightspeed",
                None,
                None,
                Some(PollingRate::Hz2000),
                None,
                true,
            )
            .expect("rule"),
        )
        .expect("upsert");

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("gamea.exe".to_string()),
    });
    assert_eq!(
        controller.active_auto_rule_id.as_deref(),
        Some("game-a-mouse")
    );
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g-pro-x-lightspeed")
            .expect("mouse")
            .panel
            .polling_rate,
        Some(PollingRate::Hz4000)
    );
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
            .expect("kb")
            .panel
            .lighting,
        vec![game_a_lighting]
    );

    controller
        .upsert_auto_switch_rule(
            AppProfileRule::new(
                "game-a-kb",
                "gamea.exe",
                "Game A KB Edited",
                "g915-x-lightspeed-tkl",
                None,
                None,
                None,
                Some(game_a_alt_lighting),
                true,
            )
            .expect("rule"),
        )
        .expect("upsert");
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
            .expect("kb")
            .panel
            .lighting,
        vec![game_a_alt_lighting]
    );

    assert!(controller.toggle_auto_switch_rule("game-a-kb"));
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
            .expect("kb")
            .panel
            .lighting,
        kb_baseline_lighting
    );

    assert!(controller.toggle_auto_switch_rule("game-a-kb"));
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
            .expect("kb")
            .panel
            .lighting,
        vec![game_a_alt_lighting]
    );

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("gameb.exe".to_string()),
    });
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
            .expect("kb")
            .panel
            .lighting,
        kb_baseline_lighting
    );
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g-pro-x-lightspeed")
            .expect("mouse")
            .panel
            .polling_rate,
        Some(PollingRate::Hz2000)
    );

    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("explorer.exe".to_string()),
    });
    assert_eq!(
        controller
            .devices
            .iter()
            .find(|d| d.summary.id == "g-pro-x-lightspeed")
            .expect("mouse")
            .panel
            .polling_rate,
        mouse_baseline_rate
    );
    assert!(controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb requests")
        .is_empty());
}

#[test]
fn auto_switch_skips_untouched_devices_restores_exact_dpi_config_and_preserves_dirty_edits() {
    use domain::AppProfileRule;

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_mock_session(DeviceSession::new(MockTransport::g_pro_x_lightspeed()));
    controller
        .add_hydrated_mock_session(DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()));
    controller.select_device("g-pro-x-lightspeed");

    let original_dpi_cfg = controller
        .active_device()
        .expect("mouse")
        .panel
        .dpi
        .clone()
        .expect("dpi config");

    controller
        .active_device_mut()
        .expect("mouse")
        .panel
        .set_button_mapping(domain::ButtonMapping {
            control_id: 0x0056,
            action: domain::ButtonAction::Disabled,
            diverted: false,
        })
        .expect("dirty edit");
    assert!(controller.active_device().expect("mouse").panel.is_dirty);

    controller.auto_switch_config.rules.clear();
    controller
        .upsert_auto_switch_rule(
            AppProfileRule::new(
                "phantom-stage",
                "phantom.exe",
                "Phantom Stage",
                "g-pro-x-lightspeed",
                None,
                Some(DpiStage::symmetric(4, 1200).expect("stage 4")),
                None,
                None,
                true,
            )
            .expect("rule"),
        )
        .expect("upsert");

    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("phantom.exe".to_string()),
    });
    assert!(controller.active_device().expect("mouse").panel.is_dirty);
    assert!(controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb requests")
        .is_empty());

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("explorer.exe".to_string()),
    });
    assert_eq!(
        controller.active_device().expect("mouse").panel.dpi,
        Some(original_dpi_cfg)
    );
    assert!(controller.active_device().expect("mouse").panel.is_dirty);
    assert!(controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb requests")
        .is_empty());
}

#[test]
fn tray_badge_state_uses_danger_at_exact_fifteen_percent() {
    use domain::{BatteryStatus, ChargingState};

    let mut controller = WorkbenchController::new_mock();
    controller.set_mock_battery_status(
        "g915-x-lightspeed-tkl",
        Some(BatteryStatus {
            percentage: 15,
            next_percentage: None,
            charging_state: ChargingState::Discharging,
        }),
    );
    let _ = controller.handle_event(ShellEvent::BatteryRefreshTick);
    let badge = controller.tray_badge_state();
    assert_eq!(badge.battery_percent, Some(15));
    assert_eq!(
        badge.accent_color,
        app::workbench::canvas::to_shell_color(controller.theme.colors.danger)
    );
}

#[test]
fn keyboard_per_key_preset_pills_apply_ram_only_and_respect_read_only_and_clipping() {
    use domain::PerKeyPreset;

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller
        .add_hydrated_mock_session(DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()));
    controller.select_device("g915-x-lightspeed-tkl");
    assert!(
        controller
            .active_device()
            .expect("kb")
            .panel
            .supports_per_key_rgb
    );

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let _ = controller.render_main(1040, 680, metrics);
    assert!(frame.texts.iter().any(|t| t.text.contains("PER-KEY")));

    let fps_hit = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectPerKeyPreset(PerKeyPreset::FpsWasdZqsd) => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("FPS preset pill hit region");

    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fps_hit.x + fps_hit.w * 0.5,
        y: fps_hit.y + fps_hit.h * 0.5,
    });

    let active = controller.active_device().expect("kb");
    assert_eq!(active.panel.per_key_preset, PerKeyPreset::FpsWasdZqsd);
    assert!(!active.panel.is_dirty);

    let reqs = controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb mock requests");
    assert!(!reqs.is_empty());
    let kb_sample = MockTransport::g915_x_lightspeed_tkl();
    let onboard_idx = kb_sample
        .state()
        .features
        .iter()
        .position(|&f| f == FeatureId::ONBOARD_PROFILES)
        .expect("onboard feature") as u8
        + 1;
    let per_key_idx = kb_sample
        .state()
        .features
        .iter()
        .position(|&f| f == FeatureId::PER_KEY_LIGHTING)
        .expect("per-key feature") as u8
        + 1;
    assert_eq!(
        reqs.iter()
            .filter(|p| p.feature_index() == onboard_idx && matches!(p.function_id(), 0x06..=0x08))
            .count(),
        0
    );
    assert!(reqs
        .iter()
        .any(|p| p.feature_index() == per_key_idx && p.function_id() == 0x07));

    let (fps_frame, _) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    assert!(fps_frame
        .texts
        .iter()
        .any(|t| t.text.contains("FPS (WASD / ZQSD)")));

    controller.controls_scroll_y = 220.0;
    let (_scrolled_frame, scrolled_hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let header_bottom = 40.0 + 52.0;
    let commit_top = 680.0 - 48.0;
    for region in scrolled_hits {
        if matches!(
            region.target,
            app::workbench::HitTarget::SelectPerKeyPreset(_)
        ) {
            assert!(region.rect.y >= header_bottom - 0.5);
            assert!(region.rect.bottom() <= commit_top + 0.5);
        }
    }

    controller.controls_scroll_y = 0.0;
    controller.lock_active_read_only("test read-only");
    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fps_hit.x + fps_hit.w * 0.5,
        y: fps_hit.y + fps_hit.h * 0.5,
    });
    assert!(controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .expect("kb mock requests")
        .is_empty());
}

#[test]
fn lot_b_mouse_xy_lod_and_backup_restore_export_import() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let toggle_xy = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleLinkXy => Some(r.rect),
            _ => None,
        })
        .expect("LINK X/Y toggle");
    let lod_high = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectLod(domain::LiftOffDistance::High) => Some(r.rect),
            _ => None,
        })
        .expect("LOD HIGH pill");
    let restore_btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::RestoreLatestBackup if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("enabled Restore Latest button");

    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: toggle_xy.x + toggle_xy.w * 0.5,
        y: toggle_xy.y + toggle_xy.h * 0.5,
    });
    assert!(
        controller
            .active_device()
            .unwrap()
            .panel
            .independent_xy_enabled
    );

    let (_split_frame, split_hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    assert!(split_hits
        .iter()
        .any(|r| matches!(r.target, app::workbench::HitTarget::DpiYSlider { .. })));

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: lod_high.x + lod_high.w * 0.5,
        y: lod_high.y + lod_high.h * 0.5,
    });
    assert_eq!(
        controller.active_device().unwrap().panel.lod,
        Some(domain::LiftOffDistance::High)
    );

    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: restore_btn.x + restore_btn.w * 0.5,
        y: restore_btn.y + restore_btn.h * 0.5,
    });
    assert!(
        controller
            .active_device()
            .unwrap()
            .panel
            .backup_history
            .entries
            .len()
            >= 2
    );

    let dir = std::env::temp_dir().join(format!("libreghub-wb-lot-b-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let path = dir.join("mouse-export.json");
    controller.export_active_profile_to(&path).expect("export");
    assert!(path.is_file());
    controller.import_profile_json_from(&path).expect("import");

    controller.lock_active_read_only("lot-b test lock");
    controller.clear_mock_recorded_requests("g-pro-x-lightspeed");
    controller.restore_latest_backup();
    assert!(controller.import_profile_json_from(&path).is_err());
    assert!(controller
        .mock_recorded_requests("g-pro-x-lightspeed")
        .unwrap()
        .is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn lot_b_headset_eq_and_auto_power_off_controls_and_ro_guard() {
    let mut controller = WorkbenchController::new_mock();
    controller.select_device("g-pro-x-headset");
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    assert!(frame.texts.iter().any(|t| t.text == "Hardware EQ"));
    assert!(frame.texts.iter().any(|t| t.text.contains("HID++ 0x8310")));
    assert!(frame.texts.iter().any(|t| t.text == "Auto Power Off"));
    assert!(frame.texts.iter().any(|t| t.text.contains("HID++ 0x1F20")));

    let fps_pill = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectHeadsetEqPreset(
                domain::HeadsetEqPreset::FpsFootsteps,
            ) => Some(r.rect),
            _ => None,
        })
        .expect("FPS EQ preset pill");
    let off_pill = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectAutoPowerOff(t) if t.as_minutes() == 30 => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("30m auto-off pill");
    let band0_up = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::AdjustHeadsetEqBand {
                band_index: 0,
                delta_db: 1,
            } => Some(r.rect),
            _ => None,
        })
        .expect("band 0 +1 dB zone");

    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fps_pill.x + fps_pill.w * 0.5,
        y: fps_pill.y + fps_pill.h * 0.5,
    });
    assert_eq!(
        controller.active_device().unwrap().panel.headset_eq_preset,
        Some(domain::HeadsetEqPreset::FpsFootsteps)
    );

    let gain_before = controller
        .active_device()
        .unwrap()
        .panel
        .headset_eq
        .as_ref()
        .unwrap()
        .gains_db[0];
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: band0_up.x + band0_up.w * 0.5,
        y: band0_up.y + band0_up.h * 0.5,
    });
    let gain_after = controller
        .active_device()
        .unwrap()
        .panel
        .headset_eq
        .as_ref()
        .unwrap()
        .gains_db[0];
    assert_eq!(gain_after, gain_before + 1);

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: off_pill.x + off_pill.w * 0.5,
        y: off_pill.y + off_pill.h * 0.5,
    });
    assert_eq!(
        controller
            .active_device()
            .unwrap()
            .panel
            .auto_power_off
            .map(|t| t.as_minutes()),
        Some(30)
    );

    controller.lock_active_read_only("headset test lock");
    controller.clear_mock_recorded_requests("g-pro-x-headset");
    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fps_pill.x + fps_pill.w * 0.5,
        y: fps_pill.y + fps_pill.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: off_pill.x + off_pill.w * 0.5,
        y: off_pill.y + off_pill.h * 0.5,
    });
    assert!(controller
        .mock_recorded_requests("g-pro-x-headset")
        .unwrap()
        .is_empty());
}

#[test]
fn select_lod_preserves_unrelated_dirty_onboard_edits() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    controller
        .active_device_mut()
        .unwrap()
        .panel
        .set_polling_rate(PollingRate::Hz4000)
        .expect("4kHz supported");
    assert!(controller.active_device().unwrap().panel.is_dirty);

    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let lod_high = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectLod(domain::LiftOffDistance::High) => Some(r.rect),
            _ => None,
        })
        .expect("LOD HIGH pill");

    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: lod_high.x + lod_high.w * 0.5,
        y: lod_high.y + lod_high.h * 0.5,
    });

    let active = controller.active_device().unwrap();
    assert_eq!(active.panel.lod, Some(domain::LiftOffDistance::High));
    assert_eq!(active.panel.polling_rate, Some(PollingRate::Hz4000));
    assert!(
        active.panel.is_dirty,
        "LOD update must not clear unrelated dirty onboard edits"
    );
    assert!(active.panel.commit_bar.can_write());
    assert!(active.panel.commit_bar.can_revert());

    controller.active_device_mut().unwrap().panel.revert();
    assert_eq!(
        controller.active_device().unwrap().panel.polling_rate,
        Some(PollingRate::Hz1000)
    );
    assert!(!controller.active_device().unwrap().panel.is_dirty);
}

#[test]
fn lot_d_workbench_button_macro_gamemode_fn_and_per_key_painter() {
    let mut controller = WorkbenchController::new_mock();
    let theme_path = std::env::temp_dir().join(format!(
        "libreghub-wb-lot-d-themes-{}.json",
        std::process::id()
    ));
    controller.set_per_key_theme_store(data::FilePerKeyThemeStore::new(&theme_path));
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    controller.controls_scroll_y = 120.0;
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let shift_pill = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectMouseActionPreset(
                app::workbench::layout::ButtonActionPreset::DpiShift,
            ) => Some(r.rect),
            _ => None,
        })
        .expect("DPI Shift preset pill");
    let add_key_a = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::AddMacroStep(domain::MacroStep::KeyDown(0x04)) => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("+A macro step button");
    let save_macro = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SaveMacroSector => Some(r.rect),
            _ => None,
        })
        .expect("SAVE macro button");

    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: shift_pill.x + shift_pill.w * 0.5,
        y: shift_pill.y + shift_pill.h * 0.5,
    });
    assert!(controller
        .active_device()
        .unwrap()
        .panel
        .button_mappings
        .iter()
        .any(
            |m| m.control_id == controller.selected_mouse_zone.control_id()
                && m.action == domain::ButtonAction::DpiShift
        ));
    assert!(controller.active_device().unwrap().panel.is_dirty);

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: add_key_a.x + add_key_a.w * 0.5,
        y: add_key_a.y + add_key_a.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: save_macro.x + save_macro.w * 0.5,
        y: save_macro.y + save_macro.h * 0.5,
    });
    assert_eq!(
        controller
            .active_device()
            .unwrap()
            .panel
            .backup_history
            .status_message
            .as_deref(),
        Some("Macro saved to sector 6")
    );

    controller.select_device("g915-x-lightspeed-tkl");
    let (_kb_frame, kb_hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let win_toggle = kb_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleGameModeKey(0xE3) => Some(r.rect),
            _ => None,
        })
        .expect("WIN KEY toggle");
    let fn_toggle = kb_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleFnInversion => Some(r.rect),
            _ => None,
        })
        .expect("FN LOCK toggle");
    let paint_toggle = kb_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::TogglePerKeyPaintMode => Some(r.rect),
            _ => None,
        })
        .expect("PAINT toggle");
    let w_key_idx = app::workbench::layout::TKL_KEYS
        .iter()
        .position(|k| k.label == "W")
        .expect("W key");
    let w_rect = kb_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectTklKey(idx) if idx == w_key_idx => Some(r.rect),
            _ => None,
        })
        .expect("W keycap rect");

    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: win_toggle.x + win_toggle.w * 0.5,
        y: win_toggle.y + win_toggle.h * 0.5,
    });
    assert!(controller
        .active_device()
        .unwrap()
        .panel
        .game_mode
        .disabled_usages()
        .contains(&0xE3));

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fn_toggle.x + fn_toggle.w * 0.5,
        y: fn_toggle.y + fn_toggle.h * 0.5,
    });
    assert!(controller
        .active_device()
        .unwrap()
        .panel
        .fn_inversion
        .is_some_and(|s| s.inverted));

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: paint_toggle.x + paint_toggle.w * 0.5,
        y: paint_toggle.y + paint_toggle.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: w_rect.x + w_rect.w * 0.5,
        y: w_rect.y + w_rect.h * 0.5,
    });
    assert_eq!(
        controller
            .active_device()
            .unwrap()
            .panel
            .per_key_painted
            .len(),
        1
    );

    let saved = controller
        .save_current_per_key_theme("Painted Cyan".into())
        .expect("persist custom theme");
    assert_eq!(saved.name(), "Painted Cyan");
    assert!(theme_path.is_file());

    controller.lock_active_read_only("lot-d ro check");
    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: win_toggle.x + win_toggle.w * 0.5,
        y: win_toggle.y + win_toggle.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fn_toggle.x + fn_toggle.w * 0.5,
        y: fn_toggle.y + fn_toggle.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: w_rect.x + w_rect.w * 0.5,
        y: w_rect.y + w_rect.h * 0.5,
    });
    assert!(controller
        .mock_recorded_requests("g915-x-lightspeed-tkl")
        .unwrap()
        .is_empty());

    let _ = fs::remove_file(&theme_path);
}

#[test]
fn lot_d_review_regressions_backup_filter_theme_sync_painter_and_macro_sector() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let mut controller = WorkbenchController::new_mock();

    controller.select_device("g-pro-x-lightspeed");
    controller
        .active_device_mut()
        .unwrap()
        .panel
        .add_macro_step(domain::MacroStep::KeyDown(0x04))
        .unwrap();
    controller
        .save_active_macro_sector()
        .expect("save macro sector 6");
    let mouse_entries = &controller
        .active_device()
        .unwrap()
        .panel
        .backup_history
        .entries;
    assert!(
        mouse_entries.iter().all(|b| b.slot < 5),
        "macro sector backup must not appear in profile restore history"
    );
    controller.restore_latest_backup();
    assert_ne!(
        controller
            .active_device()
            .unwrap()
            .panel
            .backup_history
            .status_message
            .as_deref(),
        Some("Restored slot 7 (pre-restore backup saved)")
    );

    controller.select_device("g915-x-lightspeed-tkl");
    assert_eq!(controller.active_device().unwrap().panel.macro_sector, 4);

    let kb = controller.active_device_mut().unwrap();
    kb.panel.set_per_key_paint_mode(true).unwrap();
    kb.panel.paint_key(0x1A).unwrap();
    controller
        .save_current_per_key_theme("Custom 2".into())
        .expect("save Custom 2");
    let (_f, hits) = app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);
    let save_btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SaveCustomPerKeyTheme if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("save custom theme button");
    let _ = controller.render_main(1040, 680, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: save_btn.x + save_btn.w * 0.5,
        y: save_btn.y + save_btn.h * 0.5,
    });
    assert!(controller
        .active_device()
        .unwrap()
        .panel
        .custom_themes
        .iter()
        .any(|t| t.name() == "Custom 1"));
    assert_eq!(
        controller
            .active_device()
            .unwrap()
            .panel
            .custom_themes
            .len(),
        2
    );

    controller
        .active_device_mut()
        .unwrap()
        .panel
        .set_per_key_preset(domain::PerKeyPreset::FpsWasdZqsd)
        .unwrap();
    assert!(controller
        .active_device()
        .unwrap()
        .panel
        .per_key_painted
        .is_empty());
    assert!(controller
        .active_device()
        .unwrap()
        .panel
        .selected_custom_theme
        .is_none());

    let before_count = controller.devices.len();
    let hydrated_kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    controller.add_hydrated_mock_session(hydrated_kb);
    let new_kb = &controller.devices[before_count];
    assert_eq!(new_kb.panel.macro_sector, 4);
    assert_eq!(new_kb.panel.custom_themes.len(), 2);
}

#[test]
fn lot_e_workbench_lightsync_sync_button_and_battery_alert_pills_with_notifier() {
    let mut controller = WorkbenchController::new_mock();
    let prefs_path =
        std::env::temp_dir().join(format!("libreghub-wb-prefs-{}.json", std::process::id()));
    let _ = fs::remove_file(&prefs_path);
    controller.set_preferences_store(data::FilePreferencesStore::new(&prefs_path));

    controller.select_device("g915-x-lightspeed-tkl");
    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 1280, metrics);
    assert!(frame.texts.iter().any(|t| t.text.contains("SYNC ALL RGB")));
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.contains("Low Battery Alert")));

    let sync_btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SyncLightingAllDevices if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("SYNC ALL RGB hit region");
    let alert_20_btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectBatteryAlertThreshold(Some(20)) => Some(r.rect),
            _ => None,
        })
        .expect("20% battery alert pill");

    let _ = controller.render_main(1040, 1280, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: sync_btn.x + sync_btn.w * 0.5,
        y: sync_btn.y + sync_btn.h * 0.5,
    });
    assert!(controller
        .last_lighting_sync_summary
        .as_deref()
        .is_some_and(|s| s.contains("Synced LIGHTSYNC RGB across")));

    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: alert_20_btn.x + alert_20_btn.w * 0.5,
        y: alert_20_btn.y + alert_20_btn.h * 0.5,
    });
    assert!(controller.preferences.battery_alert.enabled);
    assert_eq!(controller.preferences.battery_alert.threshold_percent, 20);
    let loaded = data::FilePreferencesStore::new(&prefs_path).load().unwrap();
    assert_eq!(loaded.battery_alert.threshold_percent, 20);
    let _ = fs::remove_file(&prefs_path);

    let fired = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(String, String)>::new()));
    let fired_clone = std::sync::Arc::clone(&fired);
    controller.set_notifier(Box::new(move |title, body| {
        fired_clone
            .lock()
            .unwrap()
            .push((title.to_string(), body.to_string()));
        Ok(())
    }));

    controller.set_mock_battery_status(
        "g915-x-lightspeed-tkl",
        Some(domain::BatteryStatus::new(15, None, domain::ChargingState::Discharging).unwrap()),
    );
    let _ = controller.handle_event(ShellEvent::BatteryRefreshTick);
    assert_eq!(fired.lock().unwrap().len(), 1);

    controller.set_mock_battery_status(
        "g915-x-lightspeed-tkl",
        Some(domain::BatteryStatus::new(14, None, domain::ChargingState::Discharging).unwrap()),
    );
    let _ = controller.handle_event(ShellEvent::BatteryRefreshTick);
    assert_eq!(fired.lock().unwrap().len(), 1);

    controller.set_mock_battery_status(
        "g915-x-lightspeed-tkl",
        Some(domain::BatteryStatus::new(30, None, domain::ChargingState::Discharging).unwrap()),
    );
    let _ = controller.handle_event(ShellEvent::BatteryRefreshTick);
    assert_eq!(fired.lock().unwrap().len(), 1);

    controller.set_mock_battery_status(
        "g915-x-lightspeed-tkl",
        Some(domain::BatteryStatus::new(12, None, domain::ChargingState::Discharging).unwrap()),
    );
    let _ = controller.handle_event(ShellEvent::BatteryRefreshTick);
    assert_eq!(fired.lock().unwrap().len(), 2);
}

#[test]
fn workbench_check_updates_is_manual_only_and_preserves_read_only_banner() {
    let mut controller = WorkbenchController::new_mock();
    assert!(controller.update_status.is_none());
    assert!(controller.app_view_state().update_status.is_none());

    controller.select_device("g915-x-lightspeed-tkl");
    controller.devices[1].panel.is_read_only = true;
    controller.devices[1].summary.is_read_only = true;
    let ro_banner = ui::SafetyBanner::read_only("unrecognized feature 0xBEEF", &controller.theme);
    controller.devices[1].panel.safety_banner = Some(ro_banner.clone());

    controller.set_update_checker(Box::new(app::MockUpdateChecker::update_available(
        "v99.0.0",
        "https://github.com/mosmb/LibreGHub/releases/tag/v99.0.0",
    )));

    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 1280, metrics);
    assert!(frame.texts.iter().any(|t| t.text == "Check updates"));
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.contains("Updates: manual only")));

    let btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::CheckForUpdates if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("Check updates enabled hit region");

    let _ = controller.render_main(1040, 1280, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: btn.x + btn.w * 0.5,
        y: btn.y + btn.h * 0.5,
    });

    assert_eq!(
        controller.app_view_state().update_status_label().as_deref(),
        Some("Update v99.0.0 available")
    );
    assert_eq!(
        controller.devices[1].panel.safety_banner.as_ref(),
        Some(&ro_banner)
    );

    let (frame_after, _) =
        app::workbench::renderer::render_main_window(&controller, 1040, 1280, metrics);
    assert!(frame_after
        .texts
        .iter()
        .any(|t| t.text.contains("Update v99.0.0 available")));
}

fn independent_windows_text_width_bound(text: &str, size_px: f32, monospace: bool) -> f32 {
    if monospace {
        return text.chars().count() as f32 * size_px * 0.59;
    }
    text.chars()
        .map(|ch| match ch {
            'M' | 'W' | 'm' | 'w' | '→' | '←' | '●' => 0.78,
            'I' | 'i' | 'l' | '!' | '.' | ',' | ':' | ';' | '·' | ' ' => 0.30,
            '0'..='9' => 0.56,
            'A'..='Z' | '%' | '+' => 0.68,
            _ => 0.54,
        })
        .sum::<f32>()
        * size_px
}

#[test]
fn measure_native_text_width_orders_wide_normal_and_narrow_glyphs() {
    use app::workbench::layout::measure_native_text_width;

    let size = 12.0;
    let w_a = measure_native_text_width("A", size, false);
    let w_m = measure_native_text_width("M", size, false);
    let w_w = measure_native_text_width("W", size, false);
    let w_i = measure_native_text_width("I", size, false);
    let w_lower_i = measure_native_text_width("i", size, false);
    let w_lower_l = measure_native_text_width("l", size, false);

    assert!(w_m > w_a, "expected 'M' ({w_m}) wider than 'A' ({w_a})");
    assert!(w_w > w_a, "expected 'W' ({w_w}) wider than 'A' ({w_a})");
    assert!(w_i < w_a, "expected 'I' ({w_i}) narrower than 'A' ({w_a})");
    assert!(
        w_lower_i < w_a && w_lower_l < w_a,
        "expected narrow lowercase glyphs smaller than 'A' ({w_a})"
    );
    assert_eq!(
        measure_native_text_width("I", size, true),
        measure_native_text_width("W", size, true),
        "monospace width must be uniform"
    );
}

#[test]
fn titlebar_header_and_buttons_fit_windows_font_widths_across_dpi_scales() {
    for scale in [1.0f32, 1.5, 2.0] {
        let w = (1040.0 * scale).round() as u32;
        let h = (1460.0 * scale).round() as u32;
        let metrics = HostMetrics {
            memory_mb: Some(11.4),
            reduced_motion: true,
            dpi_scale: scale,
        };
        let stacked = scale >= app::workbench::layout::STACK_DPI_SCALE;

        let mut mouse = WorkbenchController::new_mock();
        mouse.draw_caption_buttons = true;
        let (mouse_frame, _) = app::workbench::renderer::render_main_window(&mouse, w, h, metrics);
        let title_status = if stacked {
            "HID++ 2.0"
        } else {
            "HID++ 2.0 verified"
        };
        let import_btn = if stacked { "Import" } else { "Import G HUB" };
        for label in [
            title_status,
            import_btn,
            "Tray",
            "Check updates",
            "Restore Latest",
            "Export JSON",
            "Import JSON",
            "USB 046D:C094",
            "1 backup ready",
        ] {
            let cmd = mouse_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("scale={scale} missing mouse label {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace)
                    + 6.0 * scale;
            assert!(
                cmd.rect.w >= needed,
                "scale={scale} label={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }
        for preset in app::workbench::layout::ButtonActionPreset::MOUSE_PRESETS {
            let label = preset.short_label();
            let cmd = mouse_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("scale={scale} missing mouse preset {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace)
                    + 4.0 * scale;
            assert!(
                cmd.rect.w >= needed,
                "scale={scale} preset={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }

        let mut mouse_slot = WorkbenchController::new_mock();
        mouse_slot.devices[0].identity_pill =
            app::workbench::controller::format_identity_pill("046d:c094", 0x01);
        let (slot_frame, _) =
            app::workbench::renderer::render_main_window(&mouse_slot, w, h, metrics);
        let slot_pill = slot_frame
            .texts
            .iter()
            .find(|t| t.text == "USB 046D:C094 · Slot 1")
            .unwrap_or_else(|| panic!("scale={scale} missing slot identity pill"));
        let slot_needed = independent_windows_text_width_bound(
            &slot_pill.text,
            slot_pill.size_px,
            slot_pill.monospace,
        ) + 6.0 * scale;
        assert!(
            slot_pill.rect.w >= slot_needed,
            "scale={scale} slot pill rect.w={:.1} < needed={:.1}",
            slot_pill.rect.w,
            slot_needed
        );

        let mut ro = WorkbenchController::new_mock();
        ro.devices[0]
            .panel
            .set_read_only("unverified".to_string(), &ro.theme);
        ro.devices[0].summary.is_read_only = true;
        let (ro_frame, _) = app::workbench::renderer::render_main_window(&ro, w, h, metrics);
        let ro_label = if stacked {
            "Read-only"
        } else {
            "Read-only · HID++ unverified"
        };
        let ro_pill = ro_frame
            .texts
            .iter()
            .find(|t| t.text == ro_label)
            .unwrap_or_else(|| panic!("scale={scale} missing read-only title pill {ro_label:?}"));
        let ro_needed =
            independent_windows_text_width_bound(&ro_pill.text, ro_pill.size_px, ro_pill.monospace)
                + 6.0 * scale;
        assert!(
            ro_pill.rect.w >= ro_needed,
            "scale={scale} ro pill rect.w={:.1} < needed={:.1}",
            ro_pill.rect.w,
            ro_needed
        );

        let mut kb = WorkbenchController::new_mock();
        kb.select_device("g915-x-lightspeed-tkl");
        kb.controls_scroll_y = 320.0;
        let (kb_frame, _) = app::workbench::renderer::render_main_window(&kb, w, h, metrics);
        for label in [
            "SYNC ALL RGB",
            "PAINT",
            "SAVE THEME",
            "Import JSON",
            "Export JSON",
            "No backups yet",
        ] {
            let cmd = kb_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("scale={scale} missing keyboard label {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace)
                    + 6.0 * scale;
            assert!(
                cmd.rect.w >= needed,
                "scale={scale} kb label={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }
        for preset in app::workbench::layout::ButtonActionPreset::KEY_PRESETS {
            let label = preset.short_label();
            let cmd = kb_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("scale={scale} missing keyboard preset {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace)
                    + 4.0 * scale;
            assert!(
                cmd.rect.w >= needed,
                "scale={scale} kb preset={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }

        let mut mouse_macro = WorkbenchController::new_mock();
        for _ in 0..12 {
            let _ = mouse_macro.devices[0]
                .panel
                .add_macro_step(domain::MacroStep::DelayMs(50));
        }
        let (macro_frame, macro_hits) =
            app::workbench::renderer::render_main_window(&mouse_macro, w, h, metrics);
        let macro_lbl = "MACRO (12 steps)";
        let macro_cmd = macro_frame
            .texts
            .iter()
            .find(|t| t.text == macro_lbl)
            .unwrap_or_else(|| panic!("scale={scale} missing {macro_lbl:?}"));
        assert!(
            !macro_cmd.monospace,
            "scale={scale} {macro_lbl:?} must use proportional UI font"
        );
        let macro_needed = independent_windows_text_width_bound(
            &macro_cmd.text,
            macro_cmd.size_px,
            macro_cmd.monospace,
        ) + 6.0 * scale;
        assert!(
            macro_cmd.rect.w >= macro_needed,
            "scale={scale} {macro_lbl:?} rect.w={:.1} < needed={:.1}",
            macro_cmd.rect.w,
            macro_needed
        );
        let first_macro_btn = macro_hits
            .iter()
            .find(|hit| {
                matches!(
                    hit.target,
                    app::workbench::layout::HitTarget::AddMacroStep(domain::MacroStep::KeyDown(
                        0x04
                    ))
                )
            })
            .unwrap_or_else(|| panic!("scale={scale} missing +A macro button hit region"));
        assert!(
            macro_cmd.rect.right() <= first_macro_btn.rect.x,
            "scale={scale} {macro_lbl:?} overlaps +A button ({:.1} > {:.1})",
            macro_cmd.rect.right(),
            first_macro_btn.rect.x
        );

        let mut hs = WorkbenchController::new_mock();
        hs.select_device("g-pro-x-headset");
        let (hs_frame, _) = app::workbench::renderer::render_main_window(&hs, w, h, metrics);
        for label in [
            "Flat",
            "Bass",
            "FPS",
            "Voice",
            "Off",
            "10%",
            "15%",
            "20%",
            "USB 046D:0AAA",
        ] {
            let cmd = hs_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("scale={scale} missing headset label {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace)
                    + 4.0 * scale;
            assert!(
                cmd.rect.w >= needed,
                "scale={scale} label={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }

        let mut imp = WorkbenchController::new_mock();
        imp.open_import_modal();
        let (imp_frame, _) = app::workbench::renderer::render_main_window(&imp, w, h, metrics);
        for label in ["Read-only SQLite", "File untouched"] {
            let cmd = imp_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("scale={scale} missing import modal label {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace)
                    + 6.0 * scale;
            assert!(
                cmd.rect.w >= needed,
                "scale={scale} import label={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }
    }
}

#[test]
fn mouse_preset_pills_fit_at_default_and_wide_resolutions() {
    for (w, h) in [(1040u32, 680u32), (1920, 1080)] {
        let mut controller = WorkbenchController::new_mock();
        controller.controls_scroll_y = 120.0;
        let metrics = HostMetrics {
            memory_mb: Some(11.4),
            reduced_motion: true,
            dpi_scale: 1.0,
        };
        let (frame, _) = app::workbench::renderer::render_main_window(&controller, w, h, metrics);
        for preset in app::workbench::layout::ButtonActionPreset::MOUSE_PRESETS {
            let label = preset.short_label();
            let cmd = frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("{w}x{h} missing mouse preset {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace) + 6.0;
            assert!(
                cmd.rect.w >= needed,
                "{w}x{h} preset={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }

        let mut kb = WorkbenchController::new_mock();
        kb.select_device("g915-x-lightspeed-tkl");
        kb.controls_scroll_y = 360.0;
        let (kb_frame, _) = app::workbench::renderer::render_main_window(&kb, w, h, metrics);
        for preset in app::workbench::layout::ButtonActionPreset::KEY_PRESETS {
            let label = preset.short_label();
            let cmd = kb_frame
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("{w}x{h} missing keyboard preset {label:?}"));
            let needed =
                independent_windows_text_width_bound(&cmd.text, cmd.size_px, cmd.monospace) + 6.0;
            assert!(
                cmd.rect.w >= needed,
                "{w}x{h} kb preset={label:?} rect.w={:.1} < needed={:.1}",
                cmd.rect.w,
                needed
            );
        }
    }
}

#[test]
fn keyboard_schematic_emits_esc_and_f12_without_ellipsis() {
    let mut kb = WorkbenchController::new_mock();
    kb.select_device("g915-x-lightspeed-tkl");
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, _) = app::workbench::renderer::render_main_window(&kb, 1040, 680, metrics);
    for key in [
        "ESC", "F10", "F11", "F12", "PRT", "INS", "DEL", "END", "PGD",
    ] {
        let cmd = frame
            .texts
            .iter()
            .find(|t| t.text == key)
            .unwrap_or_else(|| panic!("keyboard schematic missing keycap legend {key:?}"));
        assert!(
            cmd.no_ellipsis,
            "keycap legend {key:?} must set no_ellipsis=true"
        );
        assert!(
            !cmd.monospace,
            "keycap legend {key:?} should use proportional font to fit 1.0u keycaps"
        );
    }
}

#[test]
fn tray_popover_status_label_uses_sans_font() {
    let controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, _) = app::workbench::renderer::render_tray_popover(&controller, 352, 310, metrics);
    let status = frame
        .texts
        .iter()
        .find(|t| t.text == "3 Ready")
        .expect("tray ready status pill");
    assert!(
        !status.monospace,
        "tray ready status pill must use sans font matching its width measurement"
    );
}

#[test]
fn card_headings_share_title_case_and_fluent_scale_across_devices() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let cases = [
        (
            "g-pro-x-lightspeed",
            vec![
                "Onboard Memory Slots",
                "DPI Stages",
                "USB Polling Rate",
                "Button Mapping",
                "Automation & Startup",
            ],
        ),
        (
            "g915-x-lightspeed-tkl",
            vec![
                "Onboard Profiles",
                "LIGHTSYNC RGB",
                "Game Mode & Fn",
                "Key Remap & Macros",
                "Automation & Startup",
            ],
        ),
        (
            "g-pro-x-headset",
            vec![
                "Native USB HID Sidetone",
                "Hardware EQ",
                "Auto Power Off",
                "Automation & Startup",
            ],
        ),
    ];

    for (device_id, expected_headings) in cases {
        let mut controller = WorkbenchController::new_mock();
        controller.select_device(device_id);
        let (frame, _) =
            app::workbench::renderer::render_main_window(&controller, 1040, 1400, metrics);
        assert!(
            !frame.texts.iter().any(|t| t.text == "GAME MODE & FN"),
            "all-caps heading leaked on {device_id}"
        );
        for heading in expected_headings {
            let cmd = frame
                .texts
                .iter()
                .find(|t| t.text == heading)
                .unwrap_or_else(|| panic!("missing heading {heading:?} on {device_id}"));
            assert!(
                (cmd.size_px - 14.5).abs() < 0.01 && cmd.weight == 700,
                "heading {heading:?} on {device_id} expected 14.5px/700, got {}px/{}",
                cmd.size_px,
                cmd.weight
            );
        }
    }
}

#[test]
fn controls_scroll_clamps_on_resize_and_thumb_shows_for_small_overflow() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    let _ = controller.render_main(1040, 680, metrics);
    let small_max = controller.scroll_bounds().controls_max_scroll;
    assert!(small_max > 100.0);
    controller.controls_scroll_y = small_max;

    let frame_big = controller.render_main(1920, 1080, metrics);
    let big_max = controller.scroll_bounds().controls_max_scroll;
    assert!(big_max < small_max);
    assert_eq!(controller.controls_scroll_y, big_max);

    let first_card = frame_big
        .texts
        .iter()
        .find(|t| t.text == "Onboard Memory Slots")
        .expect("first card title visible after maximize clamp");
    assert!(
        first_card.rect.y >= 90.0 && first_card.rect.y < 140.0,
        "expected first card near top after maximize, got {:?}",
        first_card.rect
    );

    let mut hs = WorkbenchController::new_mock();
    hs.select_device("g-pro-x-headset");
    let _ = hs.render_main(1040, 1280, metrics);
    let full_h = hs.scroll_bounds().controls_max_scroll;
    assert_eq!(full_h, 0.0);

    let mut found_height = None;
    for test_h in (600u32..1000).step_by(2) {
        let _ = hs.render_main(1040, test_h, metrics);
        let overflow = hs.scroll_bounds().controls_max_scroll;
        if overflow > 2.0 && overflow <= 18.0 {
            found_height = Some(test_h);
            break;
        }
    }
    let test_h = found_height.expect("expected height producing 2..=18px overflow");
    let frame_overflow = hs.render_main(1040, test_h, metrics);
    let bounds = hs.scroll_bounds();
    let thumb_x = (bounds.controls_rect.right() - 5.0).round() as u32;
    let thumb_y = (bounds.controls_rect.y + 30.0).round() as u32;
    let idx = ((thumb_y * frame_overflow.framebuffer.width + thumb_x) * 4) as usize;
    let bg = hs.theme.colors.background;
    let dr = (frame_overflow.framebuffer.pixels[idx] as i32 - bg.r as i32).abs();
    let dg = (frame_overflow.framebuffer.pixels[idx + 1] as i32 - bg.g as i32).abs();
    let db = (frame_overflow.framebuffer.pixels[idx + 2] as i32 - bg.b as i32).abs();
    assert!(
        dr + dg + db > 25,
        "expected visible scrollbar thumb at ({thumb_x},{thumb_y}) for overflow={:.1}px",
        bounds.controls_max_scroll
    );
}

#[test]
fn headset_schematic_header_labels_do_not_overlap() {
    for (base_w, base_h) in [(1040.0f32, 680.0f32), (1920.0, 1080.0)] {
        for scale in [1.0f32, 1.5, 2.0] {
            let w = (base_w * scale).round() as u32;
            let h = (base_h * scale).round() as u32;
            let metrics = HostMetrics {
                memory_mb: Some(11.4),
                reduced_motion: true,
                dpi_scale: scale,
            };
            let mut hs = WorkbenchController::new_mock();
            hs.select_device("g-pro-x-headset");
            let (frame, _) = app::workbench::renderer::render_main_window(&hs, w, h, metrics);
            let left = frame
                .texts
                .iter()
                .find(|t| t.text.contains("Acoustic monitor"))
                .expect("headset schematic left header");
            let right = frame
                .texts
                .iter()
                .find(|t| t.text.contains("sidetone") && t.text.contains('%'))
                .expect("headset schematic right status");

            let disjoint_x = left.rect.right() <= right.rect.x;
            let disjoint_y = left.rect.bottom() <= right.rect.y;
            assert!(
                disjoint_x || disjoint_y,
                "{base_w}x{base_h} scale={scale} bounding boxes overlap: left={:?} right={:?}",
                left.rect,
                right.rect
            );
            if base_w >= 1920.0 && scale < 1.8 {
                assert!(
                    disjoint_x,
                    "{base_w}x{base_h} scale={scale} wide headset header should sit on one non-overlapping row: left={:?} right={:?}",
                    left.rect,
                    right.rect
                );
            }
            let left_needed =
                independent_windows_text_width_bound(&left.text, left.size_px, left.monospace);
            let right_needed =
                independent_windows_text_width_bound(&right.text, right.size_px, right.monospace);
            assert!(
                left.rect.w >= left_needed && right.rect.w >= right_needed,
                "{base_w}x{base_h} scale={scale} header text overflows: left_w={:.1}/{:.1} right_w={:.1}/{:.1}",
                left.rect.w,
                left_needed,
                right.rect.w,
                right_needed
            );
        }
    }
}

#[test]
fn pointer_aware_wheel_routes_rail_and_controls_independently() {
    let mut controller = WorkbenchController::new_mock();
    for i in 3..12 {
        let mut transport = MockTransport::g_pro_x_lightspeed();
        transport.state_mut().info.name = format!("Logitech Test Device {i}");
        controller.add_hydrated_mock_session(DeviceSession::new(transport));
    }
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let _ = controller.render_main(1040, 680, metrics);
    let bounds = controller.scroll_bounds();
    assert!(bounds.rail_max_scroll > 100.0);
    assert!(bounds.controls_max_scroll > 50.0);

    let rail_x = bounds.rail_rect.x + bounds.rail_rect.w * 0.5;
    let rail_y = bounds.rail_rect.y + bounds.rail_rect.h * 0.5;
    let _ = controller.handle_event(ShellEvent::Wheel {
        window: WindowKind::Main,
        x: rail_x,
        y: rail_y,
        delta_y: -120.0,
    });
    assert_eq!(controller.rail_scroll_y, 120.0);
    assert_eq!(controller.controls_scroll_y, 0.0);

    let ctrl_x = bounds.controls_rect.x + bounds.controls_rect.w * 0.5;
    let ctrl_y = bounds.controls_rect.y + bounds.controls_rect.h * 0.5;
    let _ = controller.handle_event(ShellEvent::Wheel {
        window: WindowKind::Main,
        x: ctrl_x,
        y: ctrl_y,
        delta_y: -96.0,
    });
    assert_eq!(controller.rail_scroll_y, 120.0);
    assert_eq!(controller.controls_scroll_y, 96.0);

    let _ = controller.handle_event(ShellEvent::Wheel {
        window: WindowKind::Main,
        x: rail_x,
        y: rail_y,
        delta_y: -9999.0,
    });
    assert_eq!(controller.rail_scroll_y, bounds.rail_max_scroll);

    let _ = controller.handle_event(ShellEvent::Wheel {
        window: WindowKind::Main,
        x: ctrl_x,
        y: ctrl_y,
        delta_y: -9999.0,
    });
    assert_eq!(controller.controls_scroll_y, bounds.controls_max_scroll);
}

#[test]
fn format_identity_pill_cleans_hex_and_slot_range() {
    use app::workbench::controller::format_identity_pill;
    assert_eq!(format_identity_pill("046d:0aaa", 0xFF), "USB 046D:0AAA");
    assert_eq!(format_identity_pill("046d:0aaa", 0x00), "USB 046D:0AAA");
    assert_eq!(
        format_identity_pill("046d:c094", 0x01),
        "USB 046D:C094 · Slot 1"
    );
    assert_eq!(
        format_identity_pill("046d:c547", 0x06),
        "USB 046D:C547 · Slot 6"
    );
    assert_eq!(format_identity_pill("046d:c547", 0x07), "USB 046D:C547");
}

#[test]
fn wide_window_caps_controls_content_width() {
    let controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1920, 1080, metrics);
    let slot_left = hits
        .iter()
        .filter_map(|r| match r.target {
            app::workbench::HitTarget::SelectSlot(_) => Some(r.rect.x),
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    let slot_right = hits
        .iter()
        .filter_map(|r| match r.target {
            app::workbench::HitTarget::SelectSlot(_) => Some(r.rect.right()),
            _ => None,
        })
        .fold(0.0f32, f32::max);
    let stack_w = slot_right - slot_left;
    assert!(
        stack_w <= app::workbench::layout::MAX_CONTROLS_CONTENT_WIDTH,
        "wide 1920x1080 controls stack stretched to {stack_w}px > cap {}",
        app::workbench::layout::MAX_CONTROLS_CONTENT_WIDTH
    );
    assert!(
        frame.texts.iter().any(|t| t.text == "HID++ 2.0 verified"),
        "missing titlebar status pill at 1920x1080"
    );
}

#[test]
fn fluent_minimum_font_scale_and_sans_status_copy() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let mut hs = WorkbenchController::new_mock();
    hs.select_device("g-pro-x-headset");
    let (frame, _) = app::workbench::renderer::render_main_window(&hs, 1040, 1280, metrics);

    for cmd in &frame.texts {
        if cmd.text.contains("Live sidetone")
            || cmd.text.contains("Memory:")
            || cmd.text.contains("Charging")
            || cmd.text.contains("Full")
            || cmd.text.ends_with('%')
                && cmd.text.len() <= 4
                && cmd.rect.w > 40.0
                && cmd.rect.x < 240.0
        {
            assert!(
                !cmd.monospace,
                "UI status copy {:?} must use sans font, not monospace",
                cmd.text
            );
        }
        assert!(
            cmd.size_px >= 12.0,
            "text {:?} uses tiny font size {} < 12.0",
            cmd.text,
            cmd.size_px
        );
    }

    assert!(frame.texts.iter().any(|t| t.text == "Hardware EQ"));
    assert!(frame.texts.iter().any(|t| t.text == "Automation & Startup"));
    assert!(frame.texts.iter().any(|t| t.text == "Check updates"));
}

#[test]
fn rail_with_twelve_devices_pins_footer_and_clips_hits() {
    let mut controller = WorkbenchController::new_mock();
    for i in 3..12 {
        let mut transport = MockTransport::g_pro_x_lightspeed();
        transport.state_mut().info.name = format!("Logitech Test Device {i}");
        controller.add_hydrated_mock_session(DeviceSession::new(transport));
    }
    const { assert!(app::workbench::layout::RAIL_WIDTH >= 244.0) };

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1040, 680, metrics);

    let header = frame
        .texts
        .iter()
        .find(|t| t.text == "Connected (12)")
        .expect("rail header");
    let footer = frame
        .texts
        .iter()
        .find(|t| t.text == "Local-only · No account")
        .expect("rail footer");
    assert!(
        footer.rect.bottom() <= 680.0,
        "rail footer pushed off-screen: {:?}",
        footer.rect
    );
    assert!(
        footer.rect.y > header.rect.bottom(),
        "rail footer collided with header"
    );

    for region in &hits {
        if matches!(region.target, app::workbench::HitTarget::SelectDevice(_)) {
            assert!(
                region.rect.y >= header.rect.bottom() - 0.5,
                "device tile hit leaked into header: {:?}",
                region
            );
            assert!(
                region.rect.bottom() <= footer.rect.y + 0.5,
                "device tile hit leaked into footer: {:?}",
                region
            );
        }
    }
}

#[test]
fn headset_eq_renders_readable_labels_and_zero_db_thumb() {
    let mut hs = WorkbenchController::new_mock();
    hs.select_device("g-pro-x-headset");
    if let Some(dev) = hs.active_device_mut() {
        let _ = dev
            .panel
            .apply_headset_eq_preset(domain::HeadsetEqPreset::Flat);
    }
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) = app::workbench::renderer::render_main_window(&hs, 1040, 680, metrics);
    let freq_texts: Vec<_> = frame
        .texts
        .iter()
        .filter(|t| t.text.ends_with("Hz"))
        .collect();
    assert!(
        freq_texts.len() >= 5,
        "expected >= 5 readable Hz/kHz EQ labels, got: {:?}",
        freq_texts.iter().map(|t| &t.text).collect::<Vec<_>>()
    );
    for t in freq_texts {
        assert!(
            t.size_px >= 12.0,
            "EQ label {:?} too small: {}",
            t.text,
            t.size_px
        );
    }

    let band0_up = hits
        .iter()
        .find(|r| {
            matches!(
                r.target,
                app::workbench::HitTarget::AdjustHeadsetEqBand {
                    band_index: 0,
                    delta_db: 1
                }
            )
        })
        .expect("band 0 up hit");
    let center_x = (band0_up.rect.x + band0_up.rect.w * 0.5).round() as u32;
    let center_y = band0_up.rect.bottom().round() as u32;
    let idx = ((center_y * frame.framebuffer.width + center_x) * 4) as usize;
    let r = frame.framebuffer.pixels[idx];
    let g = frame.framebuffer.pixels[idx + 1];
    let b = frame.framebuffer.pixels[idx + 2];
    let accent = core_designsystem::DesignTheme::dark_default().colors.accent;
    assert_eq!(
        (r, g, b),
        (accent.r, accent.g, accent.b),
        "expected Nocturne accent EQ thumb at 0 dB center ({center_x},{center_y}), got rgb({r},{g},{b})"
    );
}
