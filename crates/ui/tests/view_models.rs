//! Tests for Workbench presentation view models, state machines, and design tokens.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{
    BatteryStatus, ButtonAction, ButtonMapping, ChargingState, ConnectionMode, DeviceCapability,
    DeviceInfo, DeviceKind, DomainError, DpiConfig, DpiStage, ImportReport, ImportWarning,
    ImportedProfile, LightingConfig, LightingEffect, OnboardProfile, PollingRate, RgbColor,
    SidetoneLevel, UsbId,
};
use ui::{
    AppViewState, BannerSeverity, CommitBarState, ControlPanelState, DeviceSummaryView,
    ImportModalPhase, ImportModalState, ImportPreviewView, SafetyBanner, TrayPopoverView,
};

fn sample_mouse(high_speed_polling: bool) -> DeviceInfo {
    let mut capabilities = vec![
        DeviceCapability::Dpi,
        DeviceCapability::ExtendedDpi,
        DeviceCapability::PollingRate,
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::BatteryStatus,
    ];
    if high_speed_polling {
        capabilities.push(DeviceCapability::HighSpeedPolling);
    }
    DeviceInfo {
        id: "g-pro-x-lightspeed".into(),
        name: "Logitech G PRO X LIGHTSPEED".into(),
        kind: DeviceKind::Mouse,
        usb_id: UsbId::logitech(0xC094),
        receiver_ids: vec![UsbId::logitech(0xC547)],
        connection_mode: ConnectionMode::Lightspeed,
        supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
        capabilities,
        read_only_reason: None,
    }
}

fn sample_keyboard() -> DeviceInfo {
    DeviceInfo {
        id: "g915-x-lightspeed-tkl".into(),
        name: "Logitech G915 X LIGHTSPEED TKL".into(),
        kind: DeviceKind::Keyboard,
        usb_id: UsbId::logitech(0xC359),
        receiver_ids: vec![UsbId::logitech(0xC547)],
        connection_mode: ConnectionMode::Lightspeed,
        supported_connections: vec![
            ConnectionMode::WiredUsb,
            ConnectionMode::Lightspeed,
            ConnectionMode::Bluetooth,
        ],
        capabilities: vec![
            DeviceCapability::OnboardProfiles,
            DeviceCapability::ProgrammableControls,
            DeviceCapability::RgbLighting,
            DeviceCapability::BatteryStatus,
        ],
        read_only_reason: None,
    }
}

fn sample_headset() -> DeviceInfo {
    DeviceInfo {
        id: "g-pro-x-headset".into(),
        name: "Logitech G PRO X".into(),
        kind: DeviceKind::Headset,
        usb_id: UsbId::logitech(0x0AAA),
        receiver_ids: Vec::new(),
        connection_mode: ConnectionMode::WiredUsb,
        supported_connections: vec![ConnectionMode::WiredUsb],
        capabilities: vec![DeviceCapability::HeadsetSidetone],
        read_only_reason: None,
    }
}

fn mouse_slots() -> Vec<OnboardProfile> {
    let mut slot_0 = OnboardProfile::new(0, "Competitive".into());
    slot_0.dpi = Some(
        DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).unwrap(),
                DpiStage::symmetric(1, 800).unwrap(),
                DpiStage::symmetric(2, 1600).unwrap(),
            ],
        )
        .unwrap(),
    );
    slot_0.polling_rate = Some(PollingRate::Hz1000);
    slot_0.button_mappings = vec![ButtonMapping {
        control_id: 0x0053,
        action: ButtonAction::MouseButton(4),
        diverted: false,
    }];

    let mut slot_1 = OnboardProfile::new(1, "Desktop".into());
    slot_1.dpi = Some(
        DpiConfig::new(
            0,
            vec![
                DpiStage::symmetric(0, 1200).unwrap(),
                DpiStage::symmetric(1, 2400).unwrap(),
            ],
        )
        .unwrap(),
    );
    slot_1.polling_rate = Some(PollingRate::Hz500);

    vec![slot_0, slot_1]
}

fn keyboard_slots() -> Vec<OnboardProfile> {
    let mut slot_0 = OnboardProfile::new(0, "Memory 1".into());
    slot_0.lighting = vec![LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(56, 189, 248),
        },
        65,
    )
    .unwrap()];
    let mut slot_1 = OnboardProfile::new(1, "Memory 2".into());
    slot_1.lighting = vec![LightingConfig::new(0, LightingEffect::Off, 0).unwrap()];
    vec![slot_0, slot_1]
}

fn sample_import_report() -> ImportReport {
    let mut p1 = OnboardProfile::new(0, "Competitive".into());
    p1.dpi = Some(
        DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).unwrap(),
                DpiStage::symmetric(1, 800).unwrap(),
            ],
        )
        .unwrap(),
    );
    p1.polling_rate = Some(PollingRate::Hz1000);

    let mut p2 = OnboardProfile::new(1, "Night Typing".into());
    p2.lighting = vec![LightingConfig::new(
        0,
        LightingEffect::Breathing {
            color: RgbColor::new(52, 211, 153),
            period_ms: 2600,
        },
        50,
    )
    .unwrap()];

    ImportReport {
        source_label: r"C:\Users\demo\AppData\Local\LGHUB\settings.db".into(),
        profiles: vec![
            ImportedProfile {
                device_id: "g-pro-x-lightspeed".into(),
                device_name: "Logitech G PRO X LIGHTSPEED".into(),
                device_kind: Some(DeviceKind::Mouse),
                source_model_id: Some("pro_x_wireless".into()),
                profile: p1,
            },
            ImportedProfile {
                device_id: "g915-x-lightspeed-tkl".into(),
                device_name: "Logitech G915 X LIGHTSPEED TKL".into(),
                device_kind: Some(DeviceKind::Keyboard),
                source_model_id: Some("g915_x_tkl".into()),
                profile: p2,
            },
        ],
        warnings: vec![
            ImportWarning::wal_sidecar("settings.db-wal".into()),
            ImportWarning::unsupported_card("BLUE_VOICE", Some("card-bv".into())),
        ],
        skipped_count: 1,
        wal_detected: true,
        source_bytes: 4096,
    }
}

#[test]
fn device_summary_applies_workbench_battery_thresholds_and_labels() {
    let theme = DesignTheme::dark_default();
    let info = sample_mouse(true);

    for pct in [0, 7, 15] {
        let view = DeviceSummaryView::from_device(
            &info,
            Some(BatteryStatus::new(pct, None, ChargingState::Discharging).unwrap()),
            false,
            &theme,
        );
        assert_eq!(view.status_color, theme.colors.danger);
        assert_eq!(view.battery_color, Some(theme.colors.danger));
        assert_eq!(view.battery_label, Some(format!("{pct}%")));
        assert!(!view.metric_label.contains('h'));
    }

    for pct in [16, 25, 30] {
        let view = DeviceSummaryView::from_device(
            &info,
            Some(BatteryStatus::new(pct, None, ChargingState::Discharging).unwrap()),
            false,
            &theme,
        );
        assert_eq!(view.status_color, theme.colors.warning);
        assert_eq!(view.battery_color, Some(theme.colors.warning));
    }

    for pct in [31, 84, 100] {
        let view = DeviceSummaryView::from_device(
            &info,
            Some(BatteryStatus::new(pct, None, ChargingState::Discharging).unwrap()),
            false,
            &theme,
        );
        assert_eq!(view.status_color, theme.colors.success);
        assert_eq!(view.battery_color, Some(theme.colors.success));
    }

    let charging = DeviceSummaryView::from_device(
        &info,
        Some(BatteryStatus::new(62, None, ChargingState::Charging).unwrap()),
        false,
        &theme,
    );
    assert_eq!(charging.battery_label.as_deref(), Some("62% · Charging"));
    assert_eq!(charging.metric_label, "62% · Charging");

    let full = DeviceSummaryView::from_device(
        &info,
        Some(BatteryStatus::new(100, None, ChargingState::Full).unwrap()),
        false,
        &theme,
    );
    assert_eq!(full.battery_label.as_deref(), Some("100% · Full"));

    let read_only = DeviceSummaryView::from_device(
        &info,
        Some(BatteryStatus::new(84, None, ChargingState::Discharging).unwrap()),
        true,
        &theme,
    );
    assert_eq!(read_only.status_color, theme.colors.read_only);
    assert_eq!(read_only.metric_label, "Read-only");
    assert_eq!(read_only.battery_label.as_deref(), Some("84%"));
    assert!(read_only.is_read_only);

    let headset = DeviceSummaryView::from_device(&sample_headset(), None, false, &theme)
        .with_sidetone(Some(SidetoneLevel::new(35).unwrap()));
    assert_eq!(headset.metric_label, "Sidetone 35%");
    assert_eq!(headset.status_color, theme.colors.success);

    let banner = SafetyBanner::read_only("unknown feature 0xBEEF", &theme);
    assert_eq!(banner.severity, BannerSeverity::Warning);
    assert_eq!(banner.accent_color, theme.colors.read_only);
}

#[test]
fn control_panel_handles_slots_dirty_revert_commit_and_failure() {
    let theme = DesignTheme::dark_default();
    let mut panel =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);

    assert_eq!(panel.commit_bar, CommitBarState::Synced);
    assert!(!panel.is_dirty);
    assert_eq!(panel.available_polling_rates().len(), 7);
    assert!(panel.v2_notice.is_none());

    panel.select_slot(1).unwrap();
    assert_eq!(panel.active_slot, 1);
    assert_eq!(panel.polling_rate, Some(PollingRate::Hz500));
    assert!(panel.is_dirty);
    assert_eq!(panel.commit_bar, CommitBarState::Dirty);
    assert_eq!(
        panel.commit_bar.primary_button_label(),
        "Backup & Write Onboard"
    );

    panel.revert();
    assert_eq!(panel.active_slot, 0);
    assert_eq!(panel.polling_rate, Some(PollingRate::Hz1000));
    assert!(!panel.is_dirty);
    assert_eq!(panel.commit_bar, CommitBarState::Synced);

    panel.set_active_dpi_stage(2).unwrap();
    panel.set_polling_rate(PollingRate::Hz4000).unwrap();
    panel
        .set_button_mapping(ButtonMapping {
            control_id: 0x0053,
            action: ButtonAction::DpiCycle,
            diverted: false,
        })
        .unwrap();
    assert!(panel.is_dirty);

    panel.begin_write().unwrap();
    assert_eq!(panel.commit_bar, CommitBarState::Writing);
    assert_eq!(
        panel.commit_bar.primary_button_label(),
        "Backing up & writing..."
    );

    let backup_err = DomainError::BackupFailed("disk full".into());
    panel.fail_write(&backup_err, &theme);
    assert!(panel.is_dirty);
    assert_eq!(panel.commit_bar, CommitBarState::Dirty);
    assert_eq!(panel.polling_rate, Some(PollingRate::Hz4000));
    assert_eq!(
        panel.safety_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );

    panel.begin_write().unwrap();
    panel.complete_write("g-pro-x-slot0-20261226.json");
    assert!(!panel.is_dirty);
    assert!(panel.safety_banner.is_none());
    assert_eq!(
        panel.last_backup_label.as_deref(),
        Some("g-pro-x-slot0-20261226.json")
    );
    assert_eq!(
        panel.commit_bar,
        CommitBarState::Saved {
            backup_label: "g-pro-x-slot0-20261226.json".into()
        }
    );
    assert_eq!(
        panel
            .commit_bar
            .status_message(panel.last_backup_label.as_deref()),
        "Backup saved (g-pro-x-slot0-20261226.json) & onboard memory verified"
    );
}

#[test]
fn control_panel_rejects_high_speed_polling_without_capability_and_tracks_headset() {
    let theme = DesignTheme::dark_default();
    let mut mouse =
        ControlPanelState::from_device(&sample_mouse(false), mouse_slots(), 0, None, None, &theme);
    assert_eq!(mouse.available_polling_rates().len(), 4);
    assert!(matches!(
        mouse.set_polling_rate(PollingRate::Hz2000),
        Err(DomainError::UnsupportedFeature(_))
    ));

    let mut headset = ControlPanelState::from_device(
        &sample_headset(),
        Vec::new(),
        0,
        Some(SidetoneLevel::new(35).unwrap()),
        None,
        &theme,
    );
    assert_eq!(headset.commit_bar, CommitBarState::DirectWrite);
    assert_eq!(
        headset.commit_bar.status_message(None),
        "Direct USB HID write · no onboard flash memory"
    );
    let notice = headset.v2_notice.as_ref().unwrap();
    assert_eq!(notice.badge, "V2");
    assert_eq!(notice.title, "Software EQ & Blue VO!CE · Planned for V2");

    headset
        .set_sidetone(SidetoneLevel::new(50).unwrap())
        .unwrap();
    assert!(!headset.is_dirty);
    assert_eq!(headset.commit_bar, CommitBarState::DirectWrite);
    assert!(matches!(
        headset.begin_write(),
        Err(DomainError::UnsupportedFeature(_))
    ));
}

#[test]
fn read_only_control_panel_blocks_every_mutation() {
    let theme = DesignTheme::dark_default();
    let mut panel = ControlPanelState::from_device(
        &sample_mouse(true),
        mouse_slots(),
        0,
        Some(SidetoneLevel::new(20).unwrap()),
        Some("unrecognized feature 0xBEEF".into()),
        &theme,
    );
    assert!(panel.is_read_only);
    assert!(matches!(
        panel.commit_bar,
        CommitBarState::WriteLocked { .. }
    ));
    assert_eq!(panel.commit_bar.primary_button_label(), "Write locked");
    assert!(!panel.commit_bar.can_write());
    assert!(!panel.commit_bar.can_revert());

    assert!(matches!(
        panel.select_slot(1),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_dpi(DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap()),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_active_dpi_stage(0),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_polling_rate(PollingRate::Hz500),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_lighting(Vec::new()),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.toggle_rgb(RgbColor::new(56, 189, 248), 80),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_button_mapping(ButtonMapping {
            control_id: 0x0053,
            action: ButtonAction::Disabled,
            diverted: false,
        }),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_sidetone(SidetoneLevel::new(50).unwrap()),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.begin_write(),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn tray_popover_maps_all_priority_devices_and_read_only_state() {
    let theme = DesignTheme::dark_default();
    let mouse_panel =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);
    let mut kb_panel =
        ControlPanelState::from_device(&sample_keyboard(), keyboard_slots(), 0, None, None, &theme);
    let headset_panel = ControlPanelState::from_device(
        &sample_headset(),
        Vec::new(),
        0,
        Some(SidetoneLevel::new(35).unwrap()),
        None,
        &theme,
    );

    let mut state = AppViewState::empty(theme);
    state.selected_device_id = Some("g-pro-x-lightspeed".into());
    state.active_panel = mouse_panel.clone();
    state.devices = vec![
        DeviceSummaryView::from_device(
            &sample_mouse(true),
            Some(BatteryStatus::new(84, None, ChargingState::Discharging).unwrap()),
            false,
            &theme,
        ),
        DeviceSummaryView::from_device(
            &sample_keyboard(),
            Some(BatteryStatus::new(12, None, ChargingState::Discharging).unwrap()),
            false,
            &theme,
        ),
        DeviceSummaryView::from_device(&sample_headset(), None, false, &theme)
            .with_sidetone(Some(SidetoneLevel::new(35).unwrap())),
    ];

    let panels = [
        ("g-pro-x-lightspeed", &mouse_panel),
        ("g915-x-lightspeed-tkl", &kb_panel),
        ("g-pro-x-headset", &headset_panel),
    ];
    let tray = TrayPopoverView::from_app_state_with_panels(&state, &panels, Some(14.2));
    assert_eq!(tray.title, "LibreGHub");
    assert_eq!(tray.status_label, "Memory: 14.2 MB");
    assert_eq!(tray.status_color, theme.colors.success);
    assert_eq!(tray.background_color, ColorToken::rgba(23, 27, 36, 240));
    assert_eq!(tray.rows.len(), 3);

    let mouse_row = &tray.rows[0];
    assert_eq!(mouse_row.short_name, "G PRO X LIGHTSPEED");
    assert_eq!(mouse_row.active_slot_name.as_deref(), Some("Competitive"));
    assert_eq!(mouse_row.dpi_stages, vec![(0, 400), (1, 800), (2, 1600)]);
    assert_eq!(mouse_row.active_dpi_stage, Some(1));
    assert_eq!(
        mouse_row.slot_labels,
        vec![(0, "Slot 1".into()), (1, "Slot 2".into())]
    );
    assert!(mouse_row.controls_enabled);

    let kb_row = &tray.rows[1];
    assert_eq!(kb_row.rgb_enabled, Some(true));
    assert_eq!(kb_row.rgb_brightness, Some(65));
    assert_eq!(kb_row.rgb_toggle_label, Some("RGB Off"));
    assert_eq!(kb_row.status_color, theme.colors.danger);

    let hs_row = &tray.rows[2];
    assert_eq!(hs_row.sidetone_percent, Some(35));
    assert_eq!(hs_row.status_label, "Sidetone 35%");

    kb_panel
        .toggle_rgb(RgbColor::new(56, 189, 248), 65)
        .unwrap();
    let panels_off = [("g915-x-lightspeed-tkl", &kb_panel)];
    let tray_off = TrayPopoverView::from_app_state_with_panels(&state, &panels_off, None);
    assert_eq!(tray_off.status_label, "HID++ OK");
    assert_eq!(tray_off.rows[1].rgb_enabled, Some(false));
    assert_eq!(tray_off.rows[1].rgb_toggle_label, Some("RGB On"));

    state.devices[0].is_read_only = true;
    let locked_tray = TrayPopoverView::from_app_state(&state, Some(14.2));
    assert!(locked_tray.has_read_only_device);
    assert_eq!(locked_tray.status_label, "Read-only");
    assert_eq!(locked_tray.status_color, theme.colors.read_only);
    assert!(!locked_tray.rows[0].controls_enabled);
    assert_eq!(locked_tray.rows[0].battery_label.as_deref(), Some("84%"));
}

#[test]
fn import_preview_and_modal_enforce_factual_wal_copy_selection_and_read_only_lock() {
    let theme = DesignTheme::dark_default();
    let report = sample_import_report();

    let preview = ImportPreviewView::from_report(&report, &theme);
    assert_eq!(preview.headline, "Ready to import 2 profiles");
    assert_eq!(preview.source_bytes, 4096);
    assert_eq!(preview.status_color, theme.colors.warning);
    assert_eq!(preview.rows[0].summary_badge, "2 DPI · 1000 Hz");
    assert_eq!(preview.rows[1].summary_badge, "1 RGB");
    assert_eq!(
        preview.warnings[0].detail,
        "Sibling settings.db-wal file detected · uncheckpointed G HUB changes are not included while G HUB is open."
    );
    assert!(!preview.warnings[0]
        .detail
        .to_lowercase()
        .contains("close logitech"));
    assert_eq!(preview.warnings[1].severity, BannerSeverity::Info);
    assert_eq!(preview.warnings[1].accent_color, theme.colors.accent);

    let mut modal = ImportModalState::from_report(&report, &theme, false, None);
    assert_eq!(modal.selected_rows, vec![true, true]);
    assert_eq!(modal.selected_count(), 2);
    assert!(modal.can_import());
    assert_eq!(modal.primary_cta_label(), "Import 2 profiles");

    modal.toggle_row(1).unwrap();
    assert_eq!(modal.selected_count(), 1);
    assert_eq!(modal.selected_indices(), vec![0]);
    assert_eq!(modal.primary_cta_label(), "Import 1 profile");

    modal.set_all_selected(false).unwrap();
    assert!(!modal.can_import());
    assert!(matches!(
        modal.begin_import(),
        Err(DomainError::Validation(_))
    ));

    modal.set_row_selected(0, true).unwrap();
    let indices = modal.begin_import().unwrap();
    assert_eq!(indices, vec![0]);
    assert_eq!(modal.phase, ImportModalPhase::Importing);

    modal.complete_import(1, "backups/slot0.json");
    assert_eq!(modal.primary_cta_label(), "Open Devices");
    assert_eq!(
        modal.footer_message(),
        "Imported 1 profiles locally · Pre-import backup saved to backups/slot0.json"
    );

    let mut failed = ImportModalState::from_report(&report, &theme, false, None);
    failed.begin_import().unwrap();
    failed.fail_import(
        &DomainError::BackupFailed("permission denied".into()),
        &theme,
    );
    assert!(matches!(failed.phase, ImportModalPhase::Error { .. }));
    assert!(failed.preview.is_some());
    assert_eq!(failed.selected_rows, vec![true, true]);
    assert_eq!(
        failed.error_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );

    let mut locked =
        ImportModalState::from_report(&report, &theme, true, Some("unverified protocol".into()));
    assert!(!locked.can_import());
    assert_eq!(
        locked.footer_message(),
        "Import writes locked in read-only safety mode"
    );
    assert!(matches!(
        locked.toggle_row(99),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        locked.set_all_selected(false),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        locked.begin_import(),
        Err(DomainError::ReadOnlyMode { .. })
    ));

    let missing = ImportModalState::no_file_found("settings.db", false, None);
    assert!(matches!(
        missing.phase,
        ImportModalPhase::NoFileFound { .. }
    ));
    assert!(!missing.can_import());

    let errored = ImportModalState::from_error(
        &DomainError::Storage("corrupt SQLite header".into()),
        &theme,
        false,
        None,
    );
    assert!(matches!(errored.phase, ImportModalPhase::Error { .. }));
    assert_eq!(
        errored.error_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );
}
