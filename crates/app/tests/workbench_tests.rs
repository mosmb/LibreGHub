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
fn headless_preview_renders_all_fifteen_valid_pngs() {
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
    assert!(frame.texts.iter().any(|t| t.text == "3 connected"));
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
            | app::workbench::HitTarget::SelectPollingRate(_) => {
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
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.ends_with("DPI") && t.no_ellipsis));
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.contains("NOCTURNE") && t.no_ellipsis));

    let slider_hit = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::DpiSlider { track } => Some(track),
            _ => None,
        })
        .expect("dpi slider hit region");
    let _ = controller.render_main(1280, 800, metrics);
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
    let expected_max_dpi = controller
        .active_device()
        .and_then(|d| d.parity.dpi_editor.as_ref())
        .map_or(25_600, |ed| ed.max_dpi);
    assert_eq!(active_dpi, expected_max_dpi);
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
    let rgb_idx = transport.state().features.len() as u8;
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
    assert!(reqs.iter().all(|r| r.feature_index() != rgb_idx));
}

#[test]
fn path_b_rgb_only_edit_emits_zero_dpi_or_polling_writes() {
    let mut transport = MockTransport::g_pro_x_lightspeed();
    if let Some(desc) = transport.state_mut().onboard_desc.as_mut() {
        desc.profile_format_id = PROFILE_FORMAT_G915;
    }
    transport.state_mut().features.push(FeatureId::RGB_EFFECTS);
    let rgb_idx = transport.state().features.len() as u8;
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
        .any(|r| r.feature_index() == rgb_idx && r.function_id() == 0x01 && r.payload()[0] == 1));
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
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::Profiles,
    });

    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let _ = controller.render_main(1280, 800, metrics);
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
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: ui::StudioTab::HeadsetSound,
    });

    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::Automation);
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let _ = controller.render_main(1280, 800, metrics);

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
        x: master_rect.x + master_rect.w * 0.5,
        y: master_rect.y + master_rect.h * 0.5,
    });
    assert!(!controller.auto_switch_config.enabled);

    controller.navigate(ui::Route::Settings);
    let (_s_frame, s_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let _ = controller.render_main(1280, 800, metrics);
    let startup_rect = s_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleStartWithWindows => Some(r.rect),
            _ => None,
        })
        .expect("ToggleStartWithWindows hit region");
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
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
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
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let _ = controller.render_main(1280, 800, metrics);
    assert!(frame.texts.iter().any(|t| t.text == "Quick Key Zones"));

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
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(fps_frame
        .texts
        .iter()
        .any(|t| t.text.contains("FPS (WASD / ZQSD)")));

    controller.controls_scroll_y = 120.0;
    let (_scrolled_frame, scrolled_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 680, metrics);
    let header_bottom = app::workbench::layout::TOP_BAR_HEIGHT;
    let bottom_top = 680.0 - app::workbench::layout::BOTTOM_BAR_HEIGHT;
    for region in scrolled_hits {
        if matches!(
            region.target,
            app::workbench::HitTarget::SelectPerKeyPreset(_)
        ) {
            assert!(region.rect.y >= header_bottom - 0.5);
            assert!(region.rect.bottom() <= bottom_top + 0.5);
        }
    }

    controller.controls_scroll_y = 0.0;
    controller.lock_active_read_only("test read-only");
    controller.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    let _ = controller.render_main(1280, 800, metrics);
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
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    controller.advanced_sensor_expanded = true;
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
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

    let _ = controller.render_main(1280, 800, metrics);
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
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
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

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::Profiles,
    });
    let (_p_frame, p_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let restore_btn = p_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::RestoreLatestBackup if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("enabled Restore Latest button");
    let _ = controller.render_main(1280, 800, metrics);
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
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: ui::StudioTab::HeadsetSound,
    });
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(frame.texts.iter().any(|t| t.text == "Equalizer"));
    assert!(
        !frame.texts.iter().any(|t| t.text.contains("0x8310")),
        "primary Headset Studio must not leak raw hex 0x8310"
    );

    let fps_pill = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectHeadsetEqPreset(
                domain::HeadsetEqPreset::FpsFootsteps,
            ) => Some(r.rect),
            _ => None,
        })
        .expect("FPS EQ preset pill");
    let band0_slider = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::HeadsetEqBandSlider {
                band_index: 0,
                track,
            } => Some(track),
            _ => None,
        })
        .expect("band 0 vertical EQ slider track");

    let _ = controller.render_main(1280, 800, metrics);
    controller.clear_mock_recorded_requests("g-pro-x-headset");
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fps_pill.x + fps_pill.w * 0.5,
        y: fps_pill.y + fps_pill.h * 0.5,
    });
    let preset_prefixes: Vec<u8> = controller
        .mock_recorded_requests("g-pro-x-headset")
        .unwrap()
        .iter()
        .filter(|r| r.function_id() == 0x03 && r.payload().len() >= 6)
        .map(|r| r.payload()[0])
        .collect();
    assert_eq!(
        preset_prefixes,
        vec![0x01],
        "EQ preset click must persist with 0x01 (RAM+EEPROM)"
    );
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
    controller.clear_mock_recorded_requests("g-pro-x-headset");
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: band0_slider.x,
        y: band0_slider.y + band0_slider.h * 0.2,
    });
    let _ = controller.handle_event(ShellEvent::PointerMove {
        window: WindowKind::Main,
        x: band0_slider.x,
        y: band0_slider.y + band0_slider.h * 0.1,
    });
    let drag_prefixes: Vec<u8> = controller
        .mock_recorded_requests("g-pro-x-headset")
        .unwrap()
        .iter()
        .filter(|r| r.function_id() == 0x03 && r.payload().len() >= 6)
        .map(|r| r.payload()[0])
        .collect();
    assert!(
        !drag_prefixes.is_empty() && drag_prefixes.iter().all(|&p| p == 0x00),
        "EQ slider drag must emit only 0x00 (RAM) writes, got {drag_prefixes:?}"
    );
    controller.clear_mock_recorded_requests("g-pro-x-headset");
    let _ = controller.handle_event(ShellEvent::PointerUp {
        window: WindowKind::Main,
        x: band0_slider.x,
        y: band0_slider.y + band0_slider.h * 0.1,
    });
    let release_prefixes: Vec<u8> = controller
        .mock_recorded_requests("g-pro-x-headset")
        .unwrap()
        .iter()
        .filter(|r| r.function_id() == 0x03 && r.payload().len() >= 6)
        .map(|r| r.payload()[0])
        .collect();
    assert_eq!(
        release_prefixes,
        vec![0x01],
        "EQ slider release must persist with 0x01 (RAM+EEPROM)"
    );
    let gain_after = controller
        .active_device()
        .unwrap()
        .panel
        .headset_eq
        .as_ref()
        .unwrap()
        .gains_db[0];
    assert!(
        gain_after > gain_before,
        "expected vertical EQ drag upward to increase gain ({gain_before} -> {gain_after})"
    );

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: ui::StudioTab::HeadsetPower,
    });
    let (pwr_frame, pwr_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(pwr_frame.texts.iter().any(|t| t.text == "Auto Sleep"));
    assert!(
        !pwr_frame.texts.iter().any(|t| t.text.contains("0x1F20")),
        "Headset Power tab must not leak raw hex 0x1F20"
    );
    let off_pill = pwr_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectAutoPowerOff(t) if t.as_minutes() == 30 => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("30m auto-off pill");
    let _ = controller.render_main(1280, 800, metrics);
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
    let _ = controller.render_main(1280, 800, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: off_pill.x + off_pill.w * 0.5,
        y: off_pill.y + off_pill.h * 0.5,
    });
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: ui::StudioTab::HeadsetSound,
    });
    let _ = controller.render_main(1280, 800, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: fps_pill.x + fps_pill.w * 0.5,
        y: fps_pill.y + fps_pill.h * 0.5,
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

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    controller.advanced_sensor_expanded = true;

    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let lod_high = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectLod(domain::LiftOffDistance::High) => Some(r.rect),
            _ => None,
        })
        .expect("LOD HIGH pill");

    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseButtons,
    });
    controller.selected_action_category = ui::ActionCategory::Mouse;
    let (_frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let shift_pill = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectMouseActionPreset(
                app::workbench::layout::ButtonActionPreset::DpiShift,
            ) => Some(r.rect),
            _ => None,
        })
        .expect("DPI Shift preset pill");
    let add_key_m = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::AddMacroStep(domain::MacroStep::KeyDown(0x10)) => {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("+ Key Step macro button");
    let _ = controller.render_main(1280, 800, metrics);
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
        x: add_key_m.x + add_key_m.w * 0.5,
        y: add_key_m.y + add_key_m.h * 0.5,
    });
    if let Some(dev) = controller.active_device_mut() {
        let _ = dev
            .parity
            .profile_bar
            .set_operating_mode(ui::OperatingMode::Onboard);
    }
    let (_m_frame, m_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let save_macro = m_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SaveMacroSector => Some(r.rect),
            _ => None,
        })
        .expect("Save Macro button");
    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardKeys,
    });
    let (_kb_frame, kb_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let win_toggle = kb_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleGameModeKey(0xE3) => Some(r.rect),
            _ => None,
        })
        .expect("Win toggle");
    let fn_toggle = kb_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleFnInversion => Some(r.rect),
            _ => None,
        })
        .expect("Fn inversion toggle");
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

    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    let (_l_frame, l_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let paint_toggle = l_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::TogglePerKeyPaintMode => Some(r.rect),
            _ => None,
        })
        .expect("Paint Keys toggle");
    let w_paint_rect = l_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectTklKey(idx) if idx == w_key_idx => Some(r.rect),
            _ => None,
        })
        .expect("W keycap rect in Lighting tab");
    let _ = controller.render_main(1280, 800, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: paint_toggle.x + paint_toggle.w * 0.5,
        y: paint_toggle.y + paint_toggle.h * 0.5,
    });
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: w_paint_rect.x + w_paint_rect.w * 0.5,
        y: w_paint_rect.y + w_paint_rect.h * 0.5,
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
    let _ = controller.render_main(1280, 800, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: w_paint_rect.x + w_paint_rect.w * 0.5,
        y: w_paint_rect.y + w_paint_rect.h * 0.5,
    });
    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardKeys,
    });
    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    assert_eq!(controller.active_device().unwrap().panel.macro_sector, 4);

    let kb = controller.active_device_mut().unwrap();
    kb.panel.set_per_key_paint_mode(true).unwrap();
    kb.panel.paint_key(0x1A).unwrap();
    controller
        .save_current_per_key_theme("Custom 2".into())
        .expect("save Custom 2");
    let (_f, hits) = app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    let save_btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SaveCustomPerKeyTheme if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("save custom theme button");
    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::Automation);
    let metrics = HostMetrics {
        memory_mb: Some(12.0),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.contains("Sync All Lighting")));

    let sync_btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SyncLightingAllDevices if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("Sync All Lights hit region");

    let _ = controller.render_main(1280, 800, metrics);
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: sync_btn.x + sync_btn.w * 0.5,
        y: sync_btn.y + sync_btn.h * 0.5,
    });
    assert!(controller
        .last_lighting_sync_summary
        .as_deref()
        .is_some_and(|s| s.contains("Synced LIGHTSYNC RGB across")));

    controller.navigate(ui::Route::Settings);
    let (s_frame, s_hits) =
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(s_frame
        .texts
        .iter()
        .any(|t| t.text.contains("Low-Battery Alert")));
    let alert_20_btn = s_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SelectBatteryAlertThreshold(Some(20)) => Some(r.rect),
            _ => None,
        })
        .expect("20% battery alert pill");
    let _ = controller.render_main(1280, 800, metrics);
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

    controller.navigate(ui::Route::Settings);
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
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(frame.texts.iter().any(|t| t.text == "Check Now"));
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.contains("Manual check only")));

    let btn = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::CheckForUpdates if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("Check Now enabled hit region");

    let _ = controller.render_main(1280, 800, metrics);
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
        app::workbench::renderer::render_main_window(&controller, 1280, 800, metrics);
    assert!(frame_after
        .texts
        .iter()
        .any(|t| t.text.contains("Update v99.0.0 available")));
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
fn tray_popover_status_label_uses_sans_font() {
    let controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let pop_h = app::workbench::renderer::desired_tray_height(&controller);
    let (frame, _) = app::workbench::renderer::render_tray_popover(
        &controller,
        app::workbench::layout::TRAY_POPOVER_WIDTH as u32,
        pop_h,
        metrics,
    );
    let status = frame
        .texts
        .iter()
        .find(|t| t.text.ends_with("Ready"))
        .expect("tray status pill");
    assert!(!status.monospace);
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
fn ui_v2_home_hero_gear_navigation_and_empty_state() {
    let mut ctrl = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(frame.texts.iter().any(|t| t.text == "Your gear"));
    assert!(frame.texts.iter().any(|t| t.text == "3 connected"));
    assert!(frame.texts.iter().any(|t| t.text == "Quick actions"));
    assert!(frame.texts.iter().any(|t| t.text.contains("Sky Blue")));
    assert!(!frame.texts.iter().any(|t| t.text.contains("Open studio")));

    let kb_hit = hits
        .iter()
        .find(|r| {
            matches!(
                &r.target,
                app::workbench::HitTarget::Navigate(ui::Route::DeviceStudio { device_id, .. })
                    if device_id == "g915-x-lightspeed-tkl"
            )
        })
        .expect("one-click keyboard gear card hit");
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: kb_hit.rect.x + kb_hit.rect.w * 0.5,
        y: kb_hit.rect.y + kb_hit.rect.h * 0.5,
    });
    assert!(matches!(
        &ctrl.route,
        ui::Route::DeviceStudio { device_id, tab: ui::StudioTab::KeyboardLighting }
            if device_id == "g915-x-lightspeed-tkl"
    ));

    let _ = ctrl.handle_event(ShellEvent::KeyDown {
        vk: 0x1B,
        ctrl: false,
    });
    assert_eq!(ctrl.route, ui::Route::Home);

    ctrl.devices.clear();
    ctrl.selected_device_id = None;
    let (empty_frame, empty_hits) =
        app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(empty_frame
        .texts
        .iter()
        .any(|t| t.text == "No Logitech G gear detected"));
    assert!(empty_hits
        .iter()
        .any(|r| matches!(r.target, app::workbench::HitTarget::RescanDevices)));
}

#[test]
fn ui_v2_quick_find_keyboard_typing_arrow_and_enter_jump() {
    let mut ctrl = WorkbenchController::new_mock();
    assert!(ctrl.quick_find.is_none());

    let _ = ctrl.handle_event(ShellEvent::TextInput { ch: '/' });
    assert!(ctrl.quick_find.is_some());

    for ch in ['e', 'q'] {
        let _ = ctrl.handle_event(ShellEvent::TextInput { ch });
    }
    let filtered = ctrl
        .quick_find
        .as_ref()
        .expect("quick find open")
        .filtered_items();
    assert!(!filtered.is_empty());

    let _ = ctrl.handle_event(ShellEvent::KeyDown {
        vk: 0x0D,
        ctrl: false,
    });
    assert!(ctrl.quick_find.is_none());
    assert!(matches!(
        &ctrl.route,
        ui::Route::DeviceStudio { device_id, tab: ui::StudioTab::HeadsetSound }
            if device_id == "g-pro-x-headset"
    ));

    let _ = ctrl.handle_event(ShellEvent::KeyDown {
        vk: b'K' as u32,
        ctrl: true,
    });
    assert!(ctrl.quick_find.is_some());
    let _ = ctrl.handle_event(ShellEvent::KeyDown {
        vk: 0x28,
        ctrl: false,
    });
    assert_eq!(ctrl.quick_find.as_ref().unwrap().selected_index, 1);
    let _ = ctrl.handle_event(ShellEvent::KeyDown {
        vk: 0x1B,
        ctrl: false,
    });
    assert!(ctrl.quick_find.is_none());
}

#[test]
fn ui_v2_floating_pending_changes_bar_commit_and_revert_toast() {
    let mut ctrl = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    let (clean_frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(!clean_frame
        .texts
        .iter()
        .any(|t| t.text == "Unsaved changes"));

    let _ = ctrl
        .active_device_mut()
        .unwrap()
        .panel
        .set_active_dpi_stage(2);
    let (dirty_frame, dirty_hits) =
        app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(dirty_frame
        .texts
        .iter()
        .any(|t| t.text == "Unsaved changes"));
    let save_rect = dirty_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::CommitOnboard if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("Save to Device hit region");

    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: save_rect.x + save_rect.w * 0.5,
        y: save_rect.y + save_rect.h * 0.5,
    });
    assert!(!ctrl.active_device().unwrap().panel.is_dirty);
    assert!(ctrl
        .saved_toast
        .as_deref()
        .is_some_and(|s| s.contains("Saved to") && s.contains("Backup created")));

    let _ = ctrl
        .active_device_mut()
        .unwrap()
        .panel
        .set_active_dpi_stage(1);
    let (_, revert_hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    let revert_rect = revert_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::RevertChanges if r.enabled => Some(r.rect),
            _ => None,
        })
        .expect("Revert hit region");
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: revert_rect.x + revert_rect.w * 0.5,
        y: revert_rect.y + revert_rect.h * 0.5,
    });
    assert!(!ctrl.active_device().unwrap().panel.is_dirty);
}

#[test]
fn ui_v2_wide_1920x1080_caps_content_1320_and_tkl_960() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let mut kb = WorkbenchController::new_mock();
    kb.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    let (_frame, hits) = app::workbench::renderer::render_main_window(&kb, 1920, 1080, metrics);
    let mut min_x = f32::INFINITY;
    let mut max_r = 0.0f32;
    for region in &hits {
        if matches!(region.target, app::workbench::HitTarget::SelectTklKey(_)) {
            min_x = min_x.min(region.rect.x);
            max_r = max_r.max(region.rect.right());
        }
    }
    let tkl_w = max_r - min_x;
    assert!(
        tkl_w > 500.0 && tkl_w <= app::workbench::layout::TKL_MAX_WIDTH + 1.0,
        "TKL board width {tkl_w}px exceeded 960px cap at 1920x1080"
    );
    let home = WorkbenchController::new_mock();
    let (_hf, h_hits) = app::workbench::renderer::render_main_window(&home, 1920, 1080, metrics);
    let content_left = h_hits
        .iter()
        .filter_map(|r| match r.target {
            app::workbench::HitTarget::Navigate(ui::Route::DeviceStudio { .. })
                if r.rect.w > 200.0 =>
            {
                Some(r.rect.x)
            }
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    let content_right = h_hits
        .iter()
        .filter_map(|r| match r.target {
            app::workbench::HitTarget::Navigate(ui::Route::DeviceStudio { .. })
                if r.rect.w > 200.0 =>
            {
                Some(r.rect.right())
            }
            _ => None,
        })
        .fold(0.0f32, f32::max);
    let grid_w = content_right - content_left;
    assert!(
        grid_w <= app::workbench::layout::CONTENT_MAX_WIDTH + 1.0,
        "Home grid width {grid_w}px exceeded 1320px cap at 1920x1080"
    );
}

#[test]
fn ui_v2_headset_5band_and_10band_eq_thumbs_and_no_overlap() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    for (count, freqs, gains) in [
        (5u8, vec![64, 250, 1000, 4000, 16000], vec![0i8, 0, 0, 0, 0]),
        (
            10,
            vec![32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
            vec![-2, 1, 3, 6, 4, 2, 0, 3, 5, 2],
        ),
    ] {
        let mut hs = WorkbenchController::new_mock();
        hs.navigate(ui::Route::DeviceStudio {
            device_id: "g-pro-x-headset".to_string(),
            tab: ui::StudioTab::HeadsetSound,
        });
        let info = domain::HeadsetEqInfo::new(count, -12, 12, freqs).unwrap();
        let cfg = domain::HeadsetEqConfig::new(info, gains).unwrap();
        hs.active_device_mut()
            .unwrap()
            .panel
            .hydrate_headset_eq(cfg);

        let (frame, hits) = app::workbench::renderer::render_main_window(&hs, 1280, 800, metrics);
        let sliders: Vec<_> = hits
            .iter()
            .filter_map(|r| match r.target {
                app::workbench::HitTarget::HeadsetEqBandSlider { band_index, track } => {
                    Some((band_index, r.rect, track))
                }
                _ => None,
            })
            .collect();
        assert_eq!(sliders.len(), usize::from(count));

        for pair in sliders.windows(2) {
            assert!(
                pair[0].1.right() <= pair[1].1.x + 1.0,
                "EQ slider hitboxes overlap on {count}-band EQ: {:?} vs {:?}",
                pair[0].1,
                pair[1].1
            );
        }

        if count == 5 {
            let track = sliders[0].2;
            let cx = (track.x + 10.0).round() as u32;
            let cy = (track.y + track.h * 0.5).round() as u32;
            let idx = ((cy * frame.framebuffer.width + cx) * 4) as usize;
            let accent = hs.theme.colors.accent;
            assert_eq!(
                (
                    frame.framebuffer.pixels[idx],
                    frame.framebuffer.pixels[idx + 1],
                    frame.framebuffer.pixels[idx + 2],
                ),
                (accent.r, accent.g, accent.b),
                "expected visible accent ring on 0 dB EQ thumb"
            );
        }
    }
}

#[test]
fn ui_v2_zero_hex_jargon_and_zero_v2_notices_across_primary_screens() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let routes = [
        ui::Route::Home,
        ui::Route::DeviceStudio {
            device_id: "g-pro-x-lightspeed".to_string(),
            tab: ui::StudioTab::MouseSensitivity,
        },
        ui::Route::DeviceStudio {
            device_id: "g-pro-x-lightspeed".to_string(),
            tab: ui::StudioTab::MouseButtons,
        },
        ui::Route::DeviceStudio {
            device_id: "g915-x-lightspeed-tkl".to_string(),
            tab: ui::StudioTab::KeyboardLighting,
        },
        ui::Route::DeviceStudio {
            device_id: "g915-x-lightspeed-tkl".to_string(),
            tab: ui::StudioTab::KeyboardKeys,
        },
        ui::Route::DeviceStudio {
            device_id: "g-pro-x-headset".to_string(),
            tab: ui::StudioTab::HeadsetSound,
        },
        ui::Route::DeviceStudio {
            device_id: "g-pro-x-headset".to_string(),
            tab: ui::StudioTab::HeadsetPower,
        },
        ui::Route::Automation,
        ui::Route::Settings,
    ];
    let v2 = concat!("V", "2");
    let planned_v2 = format!("Planned for {v2}");
    let available_v2 = format!("Available in {v2}");
    let coming_notice = concat!("Coming ", "soon");
    let scope_notice = format!("{v2}ScopeNotice");
    let forbidden = [
        "0x8310",
        "0x8081",
        "0x1F20",
        "0x2202",
        "0x8100",
        "0x1B04",
        "046D:",
        "HID++ 2.0 verified",
        planned_v2.as_str(),
        available_v2.as_str(),
        coming_notice,
        scope_notice.as_str(),
    ];
    for route in routes {
        let mut ctrl = WorkbenchController::new_mock();
        ctrl.navigate(route.clone());
        let (frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
        for cmd in &frame.texts {
            for pat in forbidden {
                assert!(
                    !cmd.text.to_lowercase().contains(&pat.to_lowercase()),
                    "route {route:?} leaked forbidden string {pat:?} in {:?}",
                    cmd.text
                );
            }
        }
    }
}

#[test]
fn ui_v2_settings_hides_search_pill_and_diagnostics_collapsed_by_default() {
    let mut ctrl = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    ctrl.navigate(ui::Route::Settings);
    let (collapsed_frame, collapsed_hits) =
        app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(!collapsed_frame
        .texts
        .iter()
        .any(|t| t.text == "Search gear or settings"));
    assert!(!collapsed_frame
        .texts
        .iter()
        .any(|t| t.text.contains("046D:")));

    let show_diag = collapsed_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ToggleHardwareDiagnostics => Some(r.rect),
            _ => None,
        })
        .expect("Hardware Diagnostics Show pill");
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: show_diag.x + show_diag.w * 0.5,
        y: show_diag.y + show_diag.h * 0.5,
    });
    assert!(ctrl.diagnostics_expanded);
    let (expanded_frame, _) =
        app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(expanded_frame
        .texts
        .iter()
        .any(|t| t.text.contains("046D:C094")));
}

#[test]
fn ui_v2_tray_keyboard_toggle_uses_explicit_lights_label_and_bool() {
    let mut ctrl = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let pop_h = app::workbench::renderer::desired_tray_height(&ctrl);
    let (frame, hits) = app::workbench::renderer::render_tray_popover(
        &ctrl,
        app::workbench::layout::TRAY_POPOVER_WIDTH as u32,
        pop_h,
        metrics,
    );
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text.starts_with("Lights On · ")));
    let toggle_rect = hits
        .iter()
        .find_map(|r| match &r.target {
            app::workbench::HitTarget::TrayToggleRgb { device_id }
                if device_id == "g915-x-lightspeed-tkl" =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("Tray keyboard RGB toggle");
    let _ = ctrl.render_popover(
        app::workbench::layout::TRAY_POPOVER_WIDTH as u32,
        pop_h,
        metrics,
    );
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::TrayPopover,
        x: toggle_rect.x + toggle_rect.w * 0.5,
        y: toggle_rect.y + toggle_rect.h * 0.5,
    });
    let (after_frame, _) = app::workbench::renderer::render_tray_popover(
        &ctrl,
        app::workbench::layout::TRAY_POPOVER_WIDTH as u32,
        pop_h,
        metrics,
    );
    assert!(after_frame.texts.iter().any(|t| t.text == "Lights Off"));
}

fn rects_overlap(a: win32_shell::ShellRect, b: win32_shell::ShellRect) -> bool {
    a.x < b.right() - 0.5
        && a.right() > b.x + 0.5
        && a.y < b.bottom() - 0.5
        && a.bottom() > b.y + 0.5
}

#[test]
fn review_fix_export_bug_report_writes_redacted_markdown_and_surfaces_error() {
    let mut ctrl = WorkbenchController::new_mock();
    let unique = format!(
        "libreghub-diag-test-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    );
    let temp_dir = std::env::temp_dir().join(unique);
    let _ = fs::remove_dir_all(&temp_dir);
    ctrl.diagnostics_export_dir = temp_dir.clone();
    ctrl.clear_mock_recorded_requests("g-pro-x-lightspeed");

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    ctrl.navigate(ui::Route::Settings);
    ctrl.diagnostics_expanded = true;
    let _ = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    ctrl.controls_scroll_y = ctrl.scroll_bounds().controls_max_scroll;
    let (_, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    let export_rect = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::ExportBugReport => Some(r.rect),
            _ => None,
        })
        .expect("ExportBugReport button");
    assert!(
        export_rect.h > 0.0,
        "ExportBugReport button must be visible"
    );
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: export_rect.x + export_rect.w * 0.5,
        y: export_rect.y + export_rect.h * 0.5,
    });

    let entries: Vec<_> = fs::read_dir(&temp_dir)
        .expect("temp dir created")
        .filter_map(Result::ok)
        .collect();
    assert_eq!(entries.len(), 1);
    let report_path = entries[0].path();
    let body = fs::read_to_string(&report_path).expect("read bug report");
    assert!(body.contains("## LibreGHub Diagnostic Bug Report (Anonymized)"));
    assert!(body.contains("No write commands were sent."));
    assert!(ctrl
        .saved_toast
        .as_deref()
        .is_some_and(|t| t.contains("Diagnostics report saved:")));
    assert!(ctrl
        .mock_recorded_requests("g-pro-x-lightspeed")
        .is_some_and(|reqs| reqs.is_empty()));
    if let Ok(home) = std::env::var("HOME") {
        if home.trim().len() >= 4 {
            assert!(!body.contains(home.trim()));
        }
    }
    let _ = fs::remove_dir_all(&temp_dir);

    ctrl.diagnostics_export_dir = PathBuf::from("invalid/../traversal");
    let err = ctrl.export_bug_report();
    assert!(err.is_err());
    assert!(ctrl.saved_toast.is_none());
    let (err_frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(err_frame
        .texts
        .iter()
        .any(|t| t.text == "Diagnostics export failed"));
}

#[test]
fn review_fix_mouse_quick_presets_work_after_custom_dpi_drag() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    if let Some(dev) = ctrl.active_device_mut() {
        let mut dpi = dev.panel.dpi.clone().expect("dpi");
        let active = dpi.active_stage;
        if let Some(stage) = dpi.stages.iter_mut().find(|s| s.index == active) {
            stage.x = 1350;
            stage.y = 1350;
        }
        dev.panel.set_dpi(dpi).expect("custom dpi");
    }

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    for expected in [400u16, 800, 1600, 3200] {
        let region = hits
            .iter()
            .find(|r| r.target == app::workbench::HitTarget::SetActiveDpiPreset(expected))
            .expect("quick preset hit");
        assert!(region.enabled, "preset {expected} must be enabled");
    }

    let p1600 = hits
        .iter()
        .find(|r| r.target == app::workbench::HitTarget::SetActiveDpiPreset(1600))
        .expect("1600 preset")
        .rect;
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: p1600.x + p1600.w * 0.5,
        y: p1600.y + p1600.h * 0.5,
    });
    let stage = ctrl
        .active_device()
        .expect("mouse")
        .panel
        .dpi
        .as_ref()
        .and_then(DpiConfig::current)
        .expect("current stage");
    assert_eq!((stage.x, stage.y), (1600, 1600));

    if let Some(dev) = ctrl.active_device_mut() {
        dev.panel
            .set_independent_xy_enabled(true)
            .expect("split xy");
        let mut dpi = dev.panel.dpi.clone().expect("dpi");
        let active = dpi.active_stage;
        if let Some(s) = dpi.stages.iter_mut().find(|s| s.index == active) {
            s.y = 950;
        }
        dev.panel.set_dpi(dpi).expect("split y");
    }
    let _ = ctrl.render_main(1280, 800, metrics);
    let p800 = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics)
        .1
        .into_iter()
        .find(|r| r.target == app::workbench::HitTarget::SetActiveDpiPreset(800))
        .expect("800 preset")
        .rect;
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: p800.x + p800.w * 0.5,
        y: p800.y + p800.h * 0.5,
    });
    let stage = ctrl
        .active_device()
        .expect("mouse")
        .panel
        .dpi
        .as_ref()
        .and_then(DpiConfig::current)
        .expect("current stage");
    assert_eq!((stage.x, stage.y), (800, 950));
}

#[test]
fn review_fix_hero_quick_action_syncs_live_and_clears_dirty_state() {
    let mut ctrl = WorkbenchController::new_mock();

    let before_stage = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == "g-pro-x-lightspeed")
        .expect("mouse")
        .panel
        .dpi
        .as_ref()
        .expect("dpi")
        .active_stage;
    ctrl.clear_mock_recorded_requests("g-pro-x-lightspeed");
    ctrl.run_hero_quick_action("g-pro-x-lightspeed");
    let mouse = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == "g-pro-x-lightspeed")
        .expect("mouse");
    let after_stage = mouse.panel.dpi.as_ref().expect("dpi").active_stage;
    assert_ne!(after_stage, before_stage);
    assert!(!mouse.panel.is_dirty);
    assert!(ctrl
        .mock_recorded_requests("g-pro-x-lightspeed")
        .is_some_and(|reqs| !reqs.is_empty()));

    ctrl.clear_mock_recorded_requests("g915-x-lightspeed-tkl");
    ctrl.run_hero_quick_action("g915-x-lightspeed-tkl");
    let kb_off = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
        .expect("kb");
    assert!(!kb_off.panel.is_dirty);
    assert!(matches!(
        kb_off.panel.lighting.first().map(|z| z.effect),
        Some(LightingEffect::Off)
    ));
    ctrl.run_hero_quick_action("g915-x-lightspeed-tkl");
    let kb_on = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == "g915-x-lightspeed-tkl")
        .expect("kb");
    assert!(!kb_on.panel.is_dirty);
    assert_eq!(
        kb_on.panel.lighting.first().map(|z| z.effect),
        Some(LightingEffect::Static {
            color: RgbColor::new(127, 212, 255)
        })
    );

    let eq_before = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == "g-pro-x-headset")
        .expect("hs")
        .panel
        .headset_eq_preset;
    ctrl.run_hero_quick_action("g-pro-x-headset");
    let hs = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == "g-pro-x-headset")
        .expect("hs");
    assert_ne!(hs.panel.headset_eq_preset, eq_before);
    assert!(!hs.panel.is_dirty);

    ctrl.lock_active_read_only("unverified device");
    ctrl.clear_mock_recorded_requests("g-pro-x-lightspeed");
    let stage_locked = ctrl
        .active_device()
        .expect("mouse")
        .panel
        .dpi
        .as_ref()
        .expect("dpi")
        .active_stage;
    ctrl.run_hero_quick_action("g-pro-x-lightspeed");
    assert_eq!(
        ctrl.active_device()
            .expect("mouse")
            .panel
            .dpi
            .as_ref()
            .expect("dpi")
            .active_stage,
        stage_locked
    );
    assert!(ctrl
        .mock_recorded_requests("g-pro-x-lightspeed")
        .is_some_and(|reqs| reqs.is_empty()));
}

#[test]
fn review_fix_safety_banner_error_renders_inline() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    let danger = ctrl.theme.colors.danger;
    if let Some(dev) = ctrl.active_device_mut() {
        dev.panel.safety_banner = Some(ui::SafetyBanner {
            severity: ui::BannerSeverity::Error,
            title: "Hardware write failed".to_string(),
            detail: "Transport timed out while saving profile".to_string(),
            accent_color: danger,
        });
    }
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (studio_frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(studio_frame
        .texts
        .iter()
        .any(|t| t.text == "Hardware write failed"));
    assert!(studio_frame
        .texts
        .iter()
        .any(|t| t.text == "Transport timed out while saving profile"));

    ctrl.navigate(ui::Route::Home);
    let (home_frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1920, 1080, metrics);
    let banner_cmd = home_frame
        .texts
        .iter()
        .find(|t| t.text == "Hardware write failed")
        .expect("banner on home");
    assert!(banner_cmd.rect.w <= 1320.0);
}

#[test]
fn review_fix_pending_bar_and_toast_cull_texts_and_absorb_clicks() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseButtons,
    });
    ctrl.selected_action_category = ui::ActionCategory::Mouse;
    if let Some(dev) = ctrl.active_device_mut() {
        dev.panel
            .set_polling_rate(PollingRate::Hz500)
            .expect("dirty");
    }
    ctrl.saved_toast = Some("Saved to G PRO X · Backup created".to_string());
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) = app::workbench::renderer::render_main_window(&ctrl, 1040, 680, metrics);
    let bar = hits
        .iter()
        .find(|r| r.target == app::workbench::HitTarget::NoOp && r.rect.h >= 50.0)
        .expect("floating bar absorber");
    assert!(!bar.enabled);

    for t in &frame.texts {
        if matches!(
            t.text.as_str(),
            "Unsaved changes" | "· Auto-backup enabled" | "Revert" | "Save to Device"
        ) {
            continue;
        }
        assert!(
            !rects_overlap(t.rect, bar.rect),
            "background text {:?} leaked under pending bar {:?}",
            t.text,
            bar.rect
        );
    }

    let _ = ctrl.render_main(1040, 680, metrics);
    let bar_mid_hit = app::workbench::layout::hit_test(
        &hits,
        bar.rect.x + bar.rect.w * 0.25,
        bar.rect.y + bar.rect.h * 0.5,
    )
    .expect("bar hit");
    assert_eq!(bar_mid_hit.target, app::workbench::HitTarget::NoOp);
    assert!(!bar_mid_hit.enabled);
    assert_eq!(
        ctrl.handle_event(ShellEvent::PointerDown {
            window: WindowKind::Main,
            x: bar.rect.x + bar.rect.w * 0.25,
            y: bar.rect.y + bar.rect.h * 0.5,
        }),
        win32_shell::ShellAction::None
    );

    let toast = hits
        .iter()
        .find(|r| r.target == app::workbench::HitTarget::NoOp && r.rect.h < 50.0)
        .expect("toast absorber");
    for t in &frame.texts {
        if t.text == "Saved to G PRO X · Backup created" {
            continue;
        }
        assert!(
            !rects_overlap(t.rect, toast.rect),
            "background text {:?} leaked under toast {:?}",
            t.text,
            toast.rect
        );
    }
}

#[test]
fn review_fix_select_tkl_key_never_paints_on_keys_tab() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    if let Some(dev) = ctrl.active_device_mut() {
        dev.panel
            .set_per_key_paint_mode(true)
            .expect("enable paint mode");
    }

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (_, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    let keys_tab = hits
        .iter()
        .find(|r| {
            r.target == app::workbench::HitTarget::SelectStudioTab(ui::StudioTab::KeyboardKeys)
        })
        .expect("Keys & Macros tab")
        .rect;
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: keys_tab.x + keys_tab.w * 0.5,
        y: keys_tab.y + keys_tab.h * 0.5,
    });
    assert!(!ctrl.active_device().expect("kb").panel.per_key_paint_mode);

    if let Some(dev) = ctrl.active_device_mut() {
        dev.panel.per_key_paint_mode = true;
    }
    let (_, key_hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    let any_key = key_hits
        .iter()
        .find(|r| matches!(r.target, app::workbench::HitTarget::SelectTklKey(_)))
        .expect("TKL key hit")
        .rect;
    let _ = ctrl.render_main(1280, 800, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: any_key.x + any_key.w * 0.5,
        y: any_key.y + any_key.h * 0.5,
    });
    assert!(ctrl
        .active_device()
        .expect("kb")
        .panel
        .per_key_painted
        .is_empty());

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    assert!(!ctrl.active_device().expect("kb").panel.per_key_paint_mode);
}

#[test]
fn review_fix_responsive_layouts_and_macro_keyup() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseButtons,
    });
    ctrl.selected_action_category = ui::ActionCategory::Mouse;

    for (w, h, scale) in [
        (1040u32, 1260u32, 1.0f32),
        (1040, 2200, 1.5),
        (1040, 2800, 2.0),
    ] {
        let metrics = HostMetrics {
            memory_mb: Some(11.4),
            reduced_motion: true,
            dpi_scale: scale,
        };
        let (frame, hits) = app::workbench::renderer::render_main_window(&ctrl, w, h, metrics);
        let title_rect = frame
            .texts
            .iter()
            .find(|t| t.text == "4-Mode Macro Builder")
            .expect("Macro Builder title")
            .rect;
        let release_btn = hits
            .iter()
            .find(|r| {
                r.target == app::workbench::HitTarget::AddMacroStep(domain::MacroStep::KeyUp(0x10))
            })
            .expect("+ Release Key button");
        assert!(
            !rects_overlap(release_btn.rect, title_rect),
            "Release Key overlapped title at scale {scale}"
        );
        for preset in hits.iter().filter(|r| {
            matches!(
                r.target,
                app::workbench::HitTarget::SelectMouseActionPreset(_)
            )
        }) {
            assert!(
                preset.rect.bottom() <= title_rect.y + 1.0,
                "Mouse preset {:?} overlapped Macro Builder at scale {scale}",
                preset.target
            );
        }
        for macro_btn in hits.iter().filter(|r| {
            matches!(
                r.target,
                app::workbench::HitTarget::AddMacroStep(_)
                    | app::workbench::HitTarget::ClearMacroSteps
                    | app::workbench::HitTarget::SaveMacroSector
            )
        }) {
            assert!(
                !rects_overlap(macro_btn.rect, title_rect),
                "Macro button {:?} overlapped title at scale {scale}",
                macro_btn.target
            );
        }
    }

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardKeys,
    });
    ctrl.selected_action_category = ui::ActionCategory::Media;
    let metrics_15 = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.5,
    };
    let (keys_frame, keys_hits) =
        app::workbench::renderer::render_main_window(&ctrl, 1040, 2200, metrics_15);
    let preset_hits = keys_hits
        .iter()
        .filter(|r| {
            matches!(
                r.target,
                app::workbench::HitTarget::SelectKeyActionPreset(_)
            )
        })
        .count();
    assert_eq!(
        preset_hits, 6,
        "all 6 Media presets must render without breaking"
    );
    let fn_title = keys_frame
        .texts
        .iter()
        .find(|t| t.text == "Fn Key Inversion")
        .expect("Fn Key Inversion title")
        .rect;
    for preset in keys_hits.iter().filter(|r| {
        matches!(
            r.target,
            app::workbench::HitTarget::SelectKeyActionPreset(_)
        )
    }) {
        assert!(preset.rect.bottom() <= fn_title.y + 1.0);
    }

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    ctrl.rail_expanded = true;
    for (h, scale) in [(1050u32, 1.0f32), (2400, 1.5), (3200, 2.0)] {
        let metrics = HostMetrics {
            memory_mb: Some(11.4),
            reduced_motion: true,
            dpi_scale: scale,
        };
        let (lt_frame, lt_hits) =
            app::workbench::renderer::render_main_window(&ctrl, 1040, h, metrics);
        let base_color = lt_frame
            .texts
            .iter()
            .find(|t| t.text.starts_with("Color:"))
            .expect("Color subtitle")
            .rect;
        for sw in lt_hits
            .iter()
            .filter(|r| matches!(r.target, app::workbench::HitTarget::SelectLightingSwatch(_)))
        {
            assert!(
                !rects_overlap(sw.rect, base_color),
                "swatch overlapped Base color at scale {scale}"
            );
        }
        let zones_sub = lt_frame
            .texts
            .iter()
            .find(|t| t.text == "Highlight gaming clusters in one click")
            .expect("zones subtitle")
            .rect;
        for zp in lt_hits
            .iter()
            .filter(|r| matches!(r.target, app::workbench::HitTarget::SelectPerKeyPreset(_)))
        {
            assert!(
                !rects_overlap(zp.rect, zones_sub),
                "zone pill overlapped subtitle at scale {scale}"
            );
        }
    }
}

#[test]
fn review_fix_automation_single_status_cyan_fallback_and_modal_scroll_lock() {
    let mut ctrl = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    ctrl.navigate(ui::Route::Automation);
    let _ = ctrl.update_foreground_process(Some("cs2.exe"));
    let expected_status = ctrl.auto_switch_view_state().status_label;
    let (auto_frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    let status_count = auto_frame
        .texts
        .iter()
        .filter(|t| t.text == expected_status)
        .count();
    assert_eq!(status_count, 1, "status_label must appear only in top bar");

    ctrl.controls_scroll_y = 42.0;
    ctrl.open_quick_find();
    let _ = ctrl.handle_event(ShellEvent::Wheel {
        window: WindowKind::Main,
        x: 400.0,
        y: 400.0,
        delta_y: -120.0,
    });
    assert_eq!(ctrl.controls_scroll_y, 42.0);
    ctrl.close_quick_find();

    ctrl.open_import_modal();
    ctrl.expanded_import_modal = None;
    if let Some(modal) = ctrl.import_modal.as_mut() {
        if let Some(preview) = modal.preview.as_mut() {
            let extra = preview.rows[0].clone();
            while preview.rows.len() < 7 {
                let mut cloned = extra.clone();
                cloned.profile_name = format!("Extra Profile {}", preview.rows.len() + 1);
                preview.rows.push(cloned);
                modal.selected_rows.push(false);
            }
        }
    }
    let _ = ctrl.handle_event(ShellEvent::Wheel {
        window: WindowKind::Main,
        x: 640.0,
        y: 400.0,
        delta_y: -120.0,
    });
    assert_eq!(ctrl.controls_scroll_y, 42.0);
    assert_eq!(ctrl.import_scroll_offset, 1);
    let (imp_frame, _) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(imp_frame
        .texts
        .iter()
        .any(|t| t.text.contains("Extra Profile")));

    let pop_h = app::workbench::renderer::desired_tray_height(&ctrl);
    let _ = ctrl.render_popover(
        app::workbench::layout::TRAY_POPOVER_WIDTH as u32,
        pop_h,
        metrics,
    );
    let kb_id = "g915-x-lightspeed-tkl".to_string();
    let (_, pop_hits) = app::workbench::renderer::render_tray_popover(
        &ctrl,
        app::workbench::layout::TRAY_POPOVER_WIDTH as u32,
        pop_h,
        metrics,
    );
    let tg = pop_hits
        .iter()
        .find(|r| {
            r.target
                == app::workbench::HitTarget::TrayToggleRgb {
                    device_id: kb_id.clone(),
                }
        })
        .expect("tray rgb toggle")
        .rect;
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::TrayPopover,
        x: tg.x + tg.w * 0.5,
        y: tg.y + tg.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::TrayPopover,
        x: tg.x + tg.w * 0.5,
        y: tg.y + tg.h * 0.5,
    });
    let kb = ctrl
        .devices
        .iter()
        .find(|d| d.summary.id == kb_id)
        .expect("kb");
    assert_eq!(
        kb.panel.lighting.first().map(|z| z.effect),
        Some(LightingEffect::Static {
            color: RgbColor::new(127, 212, 255)
        })
    );
}

#[test]
fn v1_parity_inline_strip_mouse_keyboard_headset_automation_and_import() {
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });

    let _ = ctrl.render_main(1280, 800, metrics);
    let (_, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    let click = |c: &mut WorkbenchController, pred: &dyn Fn(&app::workbench::HitTarget) -> bool| {
        let (_, hs) = app::workbench::renderer::render_main_window(c, 1280, 800, metrics);
        let rect = hs
            .iter()
            .find(|r| r.enabled && pred(&r.target))
            .map(|r| r.rect)
            .expect("enabled hit target");
        let _ = c.render_main(1280, 800, metrics);
        let _ = c.handle_event(ShellEvent::PointerDown {
            window: WindowKind::Main,
            x: rect.x + rect.w * 0.5,
            y: rect.y + rect.h * 0.5,
        });
    };

    assert!(hits
        .iter()
        .any(|r| matches!(r.target, app::workbench::HitTarget::ToggleProfilePopover)));
    let start_profiles = ctrl.active_device().unwrap().parity.software_profiles.len();
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::CreateSoftwareProfile)
    });
    assert_eq!(
        ctrl.active_device().unwrap().parity.software_profiles.len(),
        start_profiles + 1
    );
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleProfilePopover)
    });
    assert!(
        ctrl.active_device()
            .unwrap()
            .parity
            .profile_bar
            .popover_open
    );
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::DeleteSoftwareProfile)
    });
    assert_eq!(
        ctrl.active_device().unwrap().parity.software_profiles.len(),
        start_profiles
    );

    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::AddDpiStage)
    });
    assert_eq!(
        ctrl.active_device()
            .unwrap()
            .parity
            .dpi_editor
            .as_ref()
            .unwrap()
            .config
            .stages
            .len(),
        5
    );
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::MarkDpiShiftStage)
    });
    assert_eq!(
        ctrl.active_device()
            .unwrap()
            .parity
            .dpi_editor
            .as_ref()
            .unwrap()
            .dpi_shift_stage,
        Some(4)
    );
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::RemoveDpiStage)
    });
    assert_eq!(
        ctrl.active_device()
            .unwrap()
            .parity
            .dpi_editor
            .as_ref()
            .unwrap()
            .config
            .stages
            .len(),
        4
    );

    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleAdvancedSensor)
    });
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleAngleSnapping)
    });
    assert_eq!(
        ctrl.active_device()
            .unwrap()
            .parity
            .advanced_sensor
            .angle_snapping,
        Some(true)
    );
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectSmartShiftMode(domain::SmartShiftMode::FreeSpin)
        )
    });
    assert_eq!(
        ctrl.active_device()
            .unwrap()
            .parity
            .advanced_sensor
            .smart_shift
            .unwrap()
            .mode,
        domain::SmartShiftMode::FreeSpin
    );

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseButtons,
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectAssignmentLayer(ui::AssignmentLayer::GShift)
        )
    });
    assert_eq!(
        ctrl.active_device().unwrap().parity.assignment_layer,
        ui::AssignmentLayer::GShift
    );
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectActionCategory(ui::ActionCategory::System)
        )
    });
    assert_eq!(ctrl.selected_action_category, ui::ActionCategory::System);
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectMacroSequenceLane(ui::MacroSequenceLane::Release)
        )
    });
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::SaveSoftwareMacro)
    });
    assert!(ctrl
        .saved_toast
        .as_deref()
        .is_some_and(|m| m.contains("Saved macro")));

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardLighting,
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectExtendedLightingEffect(
                ui::ExtendedLightingEffectChoice::AudioVisualizer
            )
        )
    });
    assert_eq!(
        ctrl.active_device().unwrap().parity.keyboard.effect,
        ui::ExtendedLightingEffectChoice::AudioVisualizer
    );
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectKeyboardLayout(domain::KeyboardLayout::Azerty)
        )
    });
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: ui::StudioTab::KeyboardKeys,
    });
    assert_eq!(
        ctrl.active_device().unwrap().parity.keyboard.layout,
        domain::KeyboardLayout::Azerty
    );
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectKeyboardMBank(ui::KeyboardMBank::M2)
        )
    });
    assert_eq!(
        ctrl.active_device().unwrap().parity.keyboard.m_bank,
        ui::KeyboardMBank::M2
    );
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::EnableAllGameModeKeys)
    });
    assert_eq!(
        ctrl.active_device()
            .unwrap()
            .parity
            .keyboard
            .blocked_key_count(),
        0
    );

    let tmp_dir = std::env::temp_dir().join("libreghub-v1-ui-bridge-test");
    let _ = fs::remove_dir_all(&tmp_dir);
    ctrl.audio_bridge_export_dir = tmp_dir.clone();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: ui::StudioTab::HeadsetSound,
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectMicDspPreset(ui::MicDspPreset::Radio)
        )
    });
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ExportAudioBridgeConfig)
    });
    assert!(ctrl
        .active_device()
        .unwrap()
        .parity
        .mic_dsp
        .exported_filename
        .is_some());
    let _ = fs::remove_dir_all(&tmp_dir);

    ctrl.navigate(ui::Route::Automation);
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleOsdNotification)
    });
    assert!(!ctrl.osd_notifications_enabled);
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::AddAutoSwitchRule)
    });
    assert!(ctrl.editing_rule.is_some());
    let rule_id = ctrl.editing_rule.as_ref().unwrap().rule_id.clone();
    click(
        &mut ctrl,
        &|t| matches!(t, app::workbench::HitTarget::SaveAutoSwitchRule(id) if id == &rule_id),
    );
    assert!(ctrl.editing_rule.is_none());

    ctrl.open_import_modal();
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectImportCategory(ui::ImportAssetCategory::Macros)
        )
    });
    assert_eq!(
        ctrl.expanded_import_modal.as_ref().unwrap().active_category,
        ui::ImportAssetCategory::Macros
    );
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ExecuteImport)
    });
    assert!(ctrl.expanded_import_modal.is_none());
}

#[test]
fn v1_parity_zero_brick_guard_locks_onboard_but_keeps_host_mode_writable() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    ctrl.lock_active_read_only("format 4 flash read-only");
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let (frame, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 800, metrics);
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text == ui::StudioProfileBarState::ZERO_BRICK_GUARD_BADGE));
    assert!(frame
        .texts
        .iter()
        .any(|t| t.text == "Flash Locked (Host Active)"));
    assert!(hits.iter().any(|r| {
        r.target == app::workbench::HitTarget::SetOperatingMode(ui::OperatingMode::Onboard)
            && !r.enabled
    }));
    assert!(hits.iter().any(|r| {
        r.target == app::workbench::HitTarget::SetOperatingMode(ui::OperatingMode::Host)
            && r.enabled
    }));
    assert!(hits
        .iter()
        .any(|r| r.target == app::workbench::HitTarget::SyncProfileToOnboard && !r.enabled));
    assert!(hits
        .iter()
        .any(|r| r.target == app::workbench::HitTarget::AddDpiStage && r.enabled));
}

#[test]
fn v1_sync_profile_to_onboard_writes_real_backup_and_fails_closed_on_read_only() {
    use std::sync::{Arc, Mutex};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct SharedBackupStore {
        entries: Arc<Mutex<Vec<domain::ProfileBackup>>>,
        fail_with: Option<String>,
    }

    impl domain::OnboardBackupStore for SharedBackupStore {
        fn save_backup(
            &mut self,
            backup: &domain::ProfileBackup,
        ) -> Result<(), domain::DomainError> {
            if let Some(msg) = &self.fail_with {
                return Err(domain::DomainError::Storage(msg.clone()));
            }
            self.entries.lock().unwrap().push(backup.clone());
            Ok(())
        }

        fn list_backups(
            &self,
            device_id: &str,
        ) -> Result<Vec<domain::ProfileBackup>, domain::DomainError> {
            Ok(self
                .entries
                .lock()
                .unwrap()
                .iter()
                .filter(|b| b.device_id == device_id)
                .cloned()
                .collect())
        }

        fn latest_backup(
            &self,
            device_id: &str,
            slot: u8,
        ) -> Result<Option<domain::ProfileBackup>, domain::DomainError> {
            Ok(self
                .entries
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|b| b.device_id == device_id && b.slot == slot)
                .cloned())
        }
    }

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let click_sync = |ctrl: &mut WorkbenchController| {
        let (_, hits) = app::workbench::renderer::render_main_window(ctrl, 1280, 800, metrics);
        let rect = hits
            .iter()
            .find(|r| r.target == app::workbench::HitTarget::SyncProfileToOnboard)
            .expect("SyncProfileToOnboard hit region")
            .rect;
        let _ = ctrl.render_main(1280, 800, metrics);
        let _ = ctrl.handle_event(ShellEvent::PointerDown {
            window: WindowKind::Main,
            x: rect.x + rect.w * 0.5,
            y: rect.y + rect.h * 0.5,
        });
    };

    let entries = Arc::new(Mutex::new(Vec::new()));
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.set_backup_store(Box::new(SharedBackupStore {
        entries: Arc::clone(&entries),
        fail_with: None,
    }));
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    if let Some(dev) = ctrl.active_device_mut() {
        dev.parity.profile_bar.last_backup_time_label = None;
        let new_dpi = DpiConfig::new(0, vec![DpiStage::symmetric(0, 2400).unwrap()]).unwrap();
        dev.parity.dpi_editor =
            Some(ui::DpiStageEditorState::new(new_dpi.clone(), 32_000, None).unwrap());
        let sp = dev.parity.active_software_profile_mut().unwrap();
        sp.dpi = Some(new_dpi);
        sp.polling_rate = Some(PollingRate::Hz2000);
    }
    ctrl.clear_mock_recorded_requests("g-pro-x-lightspeed");

    let before_min = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 60;
    click_sync(&mut ctrl);
    let after_min = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 60;

    assert!(
        !entries.lock().unwrap().is_empty(),
        "writable SyncProfileToOnboard must persist a real backup"
    );
    let tx_after_sync = ctrl
        .mock_recorded_requests("g-pro-x-lightspeed")
        .unwrap()
        .len();
    assert!(
        tx_after_sync > 0,
        "writable SyncProfileToOnboard must emit hardware HID++ packets"
    );
    let active = ctrl.active_device().unwrap();
    assert!(!active.panel.is_dirty);
    assert_eq!(
        active.panel.dpi.as_ref().unwrap().current().unwrap().x,
        2400
    );
    assert_eq!(active.panel.polling_rate, Some(PollingRate::Hz2000));
    let hhmm = active
        .parity
        .profile_bar
        .last_backup_time_label
        .as_deref()
        .expect("real UTC HH:MM recorded on sync");
    let valid_times: Vec<String> = (before_min..=after_min)
        .map(|m| {
            let day_m = m % 1440;
            format!("{:02}:{:02}", day_m / 60, day_m % 60)
        })
        .collect();
    assert!(
        valid_times.iter().any(|t| t == hhmm),
        "expected live UTC HH:MM in {valid_times:?}, got {hhmm}"
    );
    assert!(ctrl
        .saved_toast
        .as_deref()
        .is_some_and(|t| t.contains("Synced") && t.contains("Verified backup saved")));

    let fail_entries = Arc::new(Mutex::new(Vec::new()));
    let mut fail_ctrl = WorkbenchController::new_mock();
    fail_ctrl.set_backup_store(Box::new(SharedBackupStore {
        entries: Arc::clone(&fail_entries),
        fail_with: Some("disk full".to_string()),
    }));
    fail_ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    if let Some(dev) = fail_ctrl.active_device_mut() {
        dev.parity.profile_bar.last_backup_time_label = None;
        let new_dpi = DpiConfig::new(0, vec![DpiStage::symmetric(0, 1200).unwrap()]).unwrap();
        dev.parity.dpi_editor =
            Some(ui::DpiStageEditorState::new(new_dpi.clone(), 32_000, None).unwrap());
        dev.parity.active_software_profile_mut().unwrap().dpi = Some(new_dpi);
    }
    fail_ctrl.saved_toast = None;
    click_sync(&mut fail_ctrl);

    let failed_dev = fail_ctrl.active_device().unwrap();
    assert!(
        failed_dev.panel.is_dirty,
        "unsaved edits must remain intact on failure"
    );
    assert!(
        failed_dev
            .parity
            .profile_bar
            .last_backup_time_label
            .is_none(),
        "record_sync_success must not run when backup fails"
    );
    assert!(failed_dev
        .panel
        .safety_banner
        .as_ref()
        .is_some_and(|b| b.detail.contains("disk full")));
    assert!(fail_ctrl.saved_toast.is_none());

    let ro_entries = Arc::new(Mutex::new(Vec::new()));
    let mut ro_ctrl = WorkbenchController::new_mock();
    ro_ctrl.set_backup_store(Box::new(SharedBackupStore {
        entries: Arc::clone(&ro_entries),
        fail_with: None,
    }));
    ro_ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    ro_ctrl.lock_active_read_only("format 4 flash read-only");
    ro_ctrl.clear_mock_recorded_requests("g-pro-x-lightspeed");
    click_sync(&mut ro_ctrl);

    assert_eq!(ro_entries.lock().unwrap().len(), 0);
    assert_eq!(
        ro_ctrl
            .mock_recorded_requests("g-pro-x-lightspeed")
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn v1_dpi_and_dpi_y_slider_drags_sync_editor_panel_and_profile_with_max_dpi() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let click = |c: &mut WorkbenchController, pred: &dyn Fn(&app::workbench::HitTarget) -> bool| {
        let (_, hits) = app::workbench::renderer::render_main_window(c, 1280, 1100, metrics);
        let rect = hits
            .iter()
            .find(|r| pred(&r.target))
            .expect("target hit region")
            .rect;
        let _ = c.render_main(1280, 1100, metrics);
        let _ = c.handle_event(ShellEvent::PointerDown {
            window: WindowKind::Main,
            x: rect.x + rect.w * 0.5,
            y: rect.y + rect.h * 0.5,
        });
    };

    let (_, hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 900, metrics);
    let dpi_track = hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::DpiSlider { track } => Some(track),
            _ => None,
        })
        .expect("DpiSlider track");
    let _ = ctrl.render_main(1280, 900, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: dpi_track.x + dpi_track.w * 0.5,
        y: dpi_track.y + dpi_track.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerMove {
        window: WindowKind::Main,
        x: dpi_track.x + dpi_track.w,
        y: dpi_track.y + dpi_track.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerUp {
        window: WindowKind::Main,
        x: dpi_track.x + dpi_track.w,
        y: dpi_track.y + dpi_track.h * 0.5,
    });

    let dev = ctrl.active_device().unwrap();
    let max_dpi = dev.parity.dpi_editor.as_ref().unwrap().max_dpi;
    assert_eq!(max_dpi, 32_000);
    assert_eq!(
        dev.parity
            .dpi_editor
            .as_ref()
            .unwrap()
            .current_stage()
            .unwrap()
            .x,
        32_000
    );
    assert_eq!(dev.panel.dpi.as_ref().unwrap().current().unwrap().x, 32_000);
    assert_eq!(
        dev.parity
            .active_software_profile()
            .unwrap()
            .dpi
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .x,
        32_000
    );

    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleAdvancedSensor)
    });
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleLinkXy)
    });
    let (_, hits_y) = app::workbench::renderer::render_main_window(&ctrl, 1280, 1100, metrics);
    let dpi_y_track = hits_y
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::DpiYSlider { track } => Some(track),
            _ => None,
        })
        .expect("DpiYSlider track");
    let _ = ctrl.render_main(1280, 1100, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: dpi_y_track.x + dpi_y_track.w * 0.25,
        y: dpi_y_track.y + dpi_y_track.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerMove {
        window: WindowKind::Main,
        x: dpi_y_track.x + dpi_y_track.w * 0.5,
        y: dpi_y_track.y + dpi_y_track.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerUp {
        window: WindowKind::Main,
        x: dpi_y_track.x + dpi_y_track.w * 0.5,
        y: dpi_y_track.y + dpi_y_track.h * 0.5,
    });

    let dev = ctrl.active_device().unwrap();
    let ed_stage = dev
        .parity
        .dpi_editor
        .as_ref()
        .unwrap()
        .current_stage()
        .unwrap();
    let panel_stage = dev.panel.dpi.as_ref().unwrap().current().unwrap();
    assert_eq!(ed_stage.x, 32_000);
    assert_eq!(ed_stage.y, panel_stage.y);
    assert!(
        ed_stage.y > 10_000 && ed_stage.y < 20_000,
        "expected mid-range Y DPI near 16000, got {}",
        ed_stage.y
    );
    assert_eq!(
        dev.parity
            .active_software_profile()
            .unwrap()
            .dpi
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .y,
        ed_stage.y
    );
}

#[test]
fn v1_load_import_path_populates_expanded_5_category_modal_and_handles_errors() {
    let json = r##"{
      "applications": [
        { "applicationId": "app-cs2", "name": "Counter-Strike 2", "applicationPath": "C:\\Games\\cs2.exe" },
        { "applicationId": "app-val", "name": "Valorant", "applicationPath": "C:\\Games\\valorant.exe" }
      ],
      "profiles": [
        {
          "id": "p-cs2",
          "name": "CS2 Competitive",
          "applicationId": "app-cs2",
          "deviceModel": "G PRO X LIGHTSPEED",
          "dpi": 800,
          "reportRate": 1000
        },
        {
          "id": "p-val",
          "name": "Valorant Precision",
          "applicationId": "app-val",
          "deviceModel": "G PRO X LIGHTSPEED",
          "dpi": 400,
          "reportRate": 1000
        }
      ],
      "macros": [
        { "id": "m-seq", "name": "Jump Throw", "type": "SEQUENCE", "sequence": { "press": [{ "keycode": 44 }], "hold": [], "release": [{ "keycode": 44 }] } }
      ],
      "keyLighting": [
        {
          "id": "rgb-wasd",
          "name": "Imported WASD Mint",
          "deviceModel": "G915 X LIGHTSPEED TKL",
          "keys": [
            { "keyCode": 26, "color": "#56E6A5" },
            { "keyCode": 4, "color": "#56E6A5" },
            { "keyCode": 22, "color": "#56E6A5" },
            { "keyCode": 7, "color": "#56E6A5" }
          ]
        }
      ],
      "equalizer": [
        {
          "id": "eq-fps",
          "name": "Imported FPS EQ",
          "deviceModel": "G PRO X HEADSET",
          "gains": [2, 1, 0, 4, 3],
          "frequencies": [125, 250, 1000, 4000, 8000]
        }
      ],
      "acoustic": [
        {
          "id": "ac-broadcaster",
          "name": "Imported Broadcaster DSP",
          "deviceModel": "G PRO X HEADSET",
          "micGainDb": 5,
          "highPassHz": 90,
          "noiseGateDb": -40,
          "compressorRatio": 4,
          "deEsserLevel": 35
        }
      ]
    }"##;

    let temp_dir = std::env::temp_dir().join("libreghub-v1-live-import-test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    let json_path = temp_dir.join("settings.json");
    fs::write(&json_path, json).unwrap();

    let mut ctrl = WorkbenchController::new_mock();
    ctrl.expanded_import_modal = None;
    ctrl.full_import_report = None;
    ctrl.load_import_path(&json_path);

    let modal = ctrl
        .expanded_import_modal
        .as_ref()
        .expect("load_import_path must populate expanded 5-category modal");
    assert_eq!(modal.profile_count, 2);
    assert_eq!(modal.macro_count, 1);
    assert_eq!(modal.per_key_rgb_count, 1);
    assert_eq!(modal.headset_eq_count, 2);
    assert_eq!(modal.app_rule_count, 2);

    let bad_path = temp_dir.join("does-not-exist.json");
    ctrl.load_import_path(&bad_path);
    assert!(ctrl.expanded_import_modal.is_none());
    assert!(ctrl.full_import_report.is_none());
    assert!(matches!(
        ctrl.import_modal.as_ref().map(|m| &m.phase),
        Some(ui::ImportModalPhase::Error { .. })
    ));

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn v1_execute_expanded_import_imports_all_selected_categories_and_skips_unchecked_rules() {
    let json = r##"{
      "applications": [
        { "applicationId": "app-cs2", "name": "Counter-Strike 2", "applicationPath": "C:\\Games\\cs2.exe" },
        { "applicationId": "app-val", "name": "Valorant", "applicationPath": "C:\\Games\\valorant.exe" }
      ],
      "profiles": [
        {
          "id": "p-cs2",
          "name": "CS2 Imported Profile",
          "applicationId": "app-cs2",
          "deviceModel": "G PRO X LIGHTSPEED",
          "dpi": 800,
          "reportRate": 1000
        },
        {
          "id": "p-val",
          "name": "Valorant Imported Profile",
          "applicationId": "app-val",
          "deviceModel": "G PRO X LIGHTSPEED",
          "dpi": 400,
          "reportRate": 1000
        }
      ],
      "macros": [
        { "id": "m-toggle", "name": "Auto Sprint", "type": "TOGGLE", "steps": [{ "keycode": 225 }] }
      ],
      "keyLighting": [
        {
          "id": "rgb-wasd",
          "name": "Imported WASD Mint",
          "deviceModel": "G915 X LIGHTSPEED TKL",
          "keys": [
            { "keyCode": 26, "color": "#56E6A5" },
            { "keyCode": 4, "color": "#56E6A5" },
            { "keyCode": 22, "color": "#56E6A5" },
            { "keyCode": 7, "color": "#56E6A5" }
          ]
        }
      ],
      "equalizer": [
        {
          "id": "eq-fps",
          "name": "Imported FPS EQ",
          "deviceModel": "G PRO X HEADSET",
          "gains": [3, 2, 0, 5, 4],
          "frequencies": [125, 250, 1000, 4000, 8000]
        }
      ],
      "acoustic": [
        {
          "id": "ac-broadcaster",
          "name": "Imported Broadcaster DSP",
          "deviceModel": "G PRO X HEADSET",
          "micGainDb": 6,
          "highPassHz": 100,
          "noiseGateDb": -38,
          "compressorRatio": 5,
          "deEsserLevel": 40
        }
      ]
    }"##;

    let temp_dir = std::env::temp_dir().join("libreghub-v1-exec-import-test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    let json_path = temp_dir.join("settings.json");
    fs::write(&json_path, json).unwrap();

    let mut ctrl = WorkbenchController::new_mock();
    ctrl.auto_switch_config.rules.clear();
    let start_profiles = ctrl.devices[0].parity.software_profiles.len();
    ctrl.load_import_path(&json_path);

    let unchecked_rule_idx = ctrl
        .expanded_import_modal
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|i| i.category == ui::ImportAssetCategory::AppRules)
        .nth(1)
        .expect("second app rule row")
        .index;
    ctrl.expanded_import_modal
        .as_mut()
        .unwrap()
        .toggle_item(unchecked_rule_idx)
        .expect("toggle second app rule");

    let imported = ctrl.execute_expanded_import();
    assert!(imported > 0);

    assert_eq!(
        ctrl.devices[0].parity.software_profiles.len(),
        start_profiles + 2
    );
    assert!(ctrl.devices[0]
        .parity
        .active_software_profile()
        .unwrap()
        .software_macros
        .iter()
        .any(|m| m.id == "m-toggle"));
    let kb = ctrl
        .devices
        .iter()
        .find(|d| d.summary.kind == DeviceKind::Keyboard)
        .unwrap();
    assert!(kb
        .panel
        .custom_themes
        .iter()
        .any(|t| t.name() == "Imported WASD Mint"));
    let hs = ctrl
        .devices
        .iter()
        .find(|d| d.summary.kind == DeviceKind::Headset)
        .unwrap();
    assert_eq!(
        hs.panel.headset_eq.as_ref().unwrap().gains_db,
        vec![3, 2, 0, 5, 4]
    );
    assert_eq!(hs.parity.mic_dsp.preset.mic_gain_db, 6);
    assert_eq!(hs.parity.mic_dsp.preset.high_pass_hz, 100);
    assert!(ctrl
        .auto_switch_config
        .rules
        .iter()
        .any(|r| r.process_name == "cs2.exe"));
    assert!(
        !ctrl
            .auto_switch_config
            .rules
            .iter()
            .any(|r| r.process_name == "valorant.exe"),
        "unchecked app rule must NOT be imported"
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn v1_live_session_hydration_and_hidpp_writes_for_angle_snapping_smart_shift_mkeys_and_mode() {
    let mut ctrl = WorkbenchController::new_mock();
    ctrl.devices.clear();
    ctrl.selected_device_id = None;

    let mouse_session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    let kb_session = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());

    ctrl.add_hydrated_mock_session(mouse_session);
    ctrl.add_hydrated_mock_session(kb_session);
    assert_eq!(ctrl.devices.len(), 2);

    let mouse_id = ctrl.devices[0].summary.id.clone();
    let kb_id = ctrl.devices[1].summary.id.clone();

    assert!(
        ctrl.devices[0]
            .parity
            .advanced_sensor
            .angle_snapping
            .is_some(),
        "hydrated mouse must probe ANGLE_SNAPPING"
    );
    assert!(
        ctrl.devices[0].parity.advanced_sensor.smart_shift.is_some(),
        "hydrated mouse must probe SMART_SHIFT / SMART_SHIFT_ENHANCED"
    );
    assert!(
        ctrl.devices[1].parity.keyboard.supports_m_keys,
        "hydrated keyboard must probe MKEYS"
    );

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let click = |c: &mut WorkbenchController, pred: &dyn Fn(&app::workbench::HitTarget) -> bool| {
        let (_, hits) = app::workbench::renderer::render_main_window(c, 1280, 1200, metrics);
        let rect = hits
            .iter()
            .find(|r| pred(&r.target))
            .expect("target hit region")
            .rect;
        let _ = c.render_main(1280, 1200, metrics);
        let _ = c.handle_event(ShellEvent::PointerDown {
            window: WindowKind::Main,
            x: rect.x + rect.w * 0.5,
            y: rect.y + rect.h * 0.5,
        });
    };

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: mouse_id.clone(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleAdvancedSensor)
    });
    ctrl.clear_mock_recorded_requests(&mouse_id);
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleAngleSnapping)
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectSmartShiftMode(domain::SmartShiftMode::FreeSpin)
        )
    });
    let (_, ss_hits) = app::workbench::renderer::render_main_window(&ctrl, 1280, 1200, metrics);
    let ss_track = ss_hits
        .iter()
        .find_map(|r| match r.target {
            app::workbench::HitTarget::SmartShiftThresholdSlider { track } => Some(track),
            _ => None,
        })
        .expect("SmartShiftThresholdSlider track");
    let _ = ctrl.render_main(1280, 1200, metrics);
    let _ = ctrl.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: ss_track.x + ss_track.w * 0.2,
        y: ss_track.y + ss_track.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerMove {
        window: WindowKind::Main,
        x: ss_track.x + ss_track.w * 0.8,
        y: ss_track.y + ss_track.h * 0.5,
    });
    let _ = ctrl.handle_event(ShellEvent::PointerUp {
        window: WindowKind::Main,
        x: ss_track.x + ss_track.w * 0.8,
        y: ss_track.y + ss_track.h * 0.5,
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SetOperatingMode(ui::OperatingMode::Onboard)
        )
    });
    let mouse_tx = ctrl.mock_recorded_requests(&mouse_id).unwrap();
    assert!(
        mouse_tx.len() >= 4,
        "expected writable mouse HID++ packets for Angle Snapping, SmartShift, and Operating Mode, got {}",
        mouse_tx.len()
    );

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: kb_id.clone(),
        tab: ui::StudioTab::KeyboardKeys,
    });
    ctrl.clear_mock_recorded_requests(&kb_id);
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectKeyboardMBank(ui::KeyboardMBank::M2)
        )
    });
    let kb_tx = ctrl.mock_recorded_requests(&kb_id).unwrap();
    assert!(
        kb_tx
            .iter()
            .any(|p| p.function_id() == 0x02 && p.payload().first() == Some(&0x02)),
        "expected MKEYS bank M2 LED packet on writable keyboard, got {kb_tx:?}"
    );

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: mouse_id.clone(),
        tab: ui::StudioTab::MouseSensitivity,
    });
    ctrl.lock_active_read_only("read-only test");
    ctrl.clear_mock_recorded_requests(&mouse_id);
    let prev_snap = ctrl
        .active_device()
        .unwrap()
        .parity
        .advanced_sensor
        .angle_snapping;
    click(&mut ctrl, &|t| {
        matches!(t, app::workbench::HitTarget::ToggleAngleSnapping)
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectSmartShiftMode(domain::SmartShiftMode::Ratchet)
        )
    });
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SetOperatingMode(ui::OperatingMode::Onboard)
        )
    });
    assert_eq!(
        ctrl.mock_recorded_requests(&mouse_id).unwrap().len(),
        0,
        "read-only mouse must emit 0 TX"
    );
    assert_ne!(
        ctrl.active_device()
            .unwrap()
            .parity
            .advanced_sensor
            .angle_snapping,
        prev_snap,
        "Host Mode local profile edits must remain writable on read-only devices"
    );

    ctrl.navigate(ui::Route::DeviceStudio {
        device_id: kb_id.clone(),
        tab: ui::StudioTab::KeyboardKeys,
    });
    ctrl.lock_active_read_only("read-only test");
    ctrl.clear_mock_recorded_requests(&kb_id);
    click(&mut ctrl, &|t| {
        matches!(
            t,
            app::workbench::HitTarget::SelectKeyboardMBank(ui::KeyboardMBank::M3)
        )
    });
    assert_eq!(
        ctrl.mock_recorded_requests(&kb_id).unwrap().len(),
        0,
        "read-only keyboard must emit 0 TX"
    );
}
