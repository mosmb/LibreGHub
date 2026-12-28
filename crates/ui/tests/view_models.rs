//! Tests for Workbench presentation view models, state machines, and design tokens.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{
    AppProfileRule, AutoPowerOffTimeout, AutoSwitchConfig, BatteryStatus, ButtonAction,
    ButtonMapping, ChargingState, ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind,
    DomainError, DpiConfig, DpiStage, HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset,
    ImportReport, ImportWarning, ImportedProfile, LiftOffDistance, LightingConfig, LightingEffect,
    OnboardProfile, PerKeyPreset, PollingRate, ProfileBackup, RgbColor, SidetoneLevel, UsbId,
};
use ui::{
    AppViewState, AutoSwitchViewState, BannerSeverity, CommitBarState, ControlPanelState,
    DeviceSummaryView, ImportModalPhase, ImportModalState, ImportPreviewView, SafetyBanner,
    TrayPopoverView,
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
    assert_eq!(tray.status_label, "3 Ready");
    assert_eq!(tray.status_color, theme.colors.success);
    assert_eq!(tray.background_color, ColorToken::rgba(21, 27, 39, 245));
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
    assert_eq!(kb_row.lights_label.as_deref(), Some("Lights On · 65%"));
    assert_eq!(kb_row.rgb_toggle_label, Some("RGB Off"));
    assert_eq!(kb_row.status_color, theme.colors.danger);

    let hs_row = &tray.rows[2];
    assert_eq!(hs_row.sidetone_percent, Some(35));
    assert_eq!(hs_row.headset_eq_preset, None);
    assert_eq!(hs_row.status_label, "Sidetone 35%");
    assert_eq!(mouse_row.headset_eq_preset, None);
    assert_eq!(kb_row.headset_eq_preset, None);

    let mut hs_eq_info = sample_headset();
    hs_eq_info
        .capabilities
        .push(DeviceCapability::HeadsetEqualizer);
    let mut hs_eq_panel =
        ControlPanelState::from_device(&hs_eq_info, Vec::new(), 0, None, None, &theme);
    let eq_info = HeadsetEqInfo::new(5, -12, 12, vec![64, 250, 1000, 4000, 16000]).unwrap();
    hs_eq_panel.hydrate_headset_eq(HeadsetEqConfig::flat(eq_info));
    hs_eq_panel
        .apply_headset_eq_preset(HeadsetEqPreset::FpsFootsteps)
        .unwrap();
    let eq_panels = [("g-pro-x-headset", &hs_eq_panel)];
    let eq_tray = TrayPopoverView::from_app_state_with_panels(&state, &eq_panels, None);
    assert_eq!(eq_tray.rows[2].headset_eq_preset.as_deref(), Some("FPS EQ"));
    hs_eq_panel.set_headset_eq_band(0, 6).unwrap();
    let custom_eq_panels = [("g-pro-x-headset", &hs_eq_panel)];
    let custom_eq_tray =
        TrayPopoverView::from_app_state_with_panels(&state, &custom_eq_panels, None);
    assert_eq!(
        custom_eq_tray.rows[2].headset_eq_preset.as_deref(),
        Some("Custom EQ")
    );

    kb_panel
        .toggle_rgb(RgbColor::new(56, 189, 248), 65)
        .unwrap();
    let panels_off = [("g915-x-lightspeed-tkl", &kb_panel)];
    let tray_off = TrayPopoverView::from_app_state_with_panels(&state, &panels_off, None);
    assert_eq!(tray_off.status_label, "3 Ready");
    assert_eq!(tray_off.rows[1].rgb_enabled, Some(false));
    assert_eq!(tray_off.rows[1].lights_label.as_deref(), Some("Lights Off"));
    assert_eq!(tray_off.rows[1].rgb_toggle_label, Some("RGB On"));

    state.devices[0].is_read_only = true;
    let locked_tray = TrayPopoverView::from_app_state(&state, Some(14.2));
    assert!(locked_tray.has_read_only_device);
    assert_eq!(locked_tray.status_label, "Read-Only");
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
        "Imported 1 profile locally · Pre-import backup saved to backups/slot0.json"
    );

    let mut multi = ImportModalState::from_report(&report, &theme, false, None);
    multi.begin_import().unwrap();
    multi.complete_import(2, "backups/slots.json");
    assert_eq!(
        multi.footer_message(),
        "Imported 2 profiles locally · Pre-import backup saved to backups/slots.json"
    );

    let mut failed = ImportModalState::from_report(&report, &theme, false, None);
    failed.begin_import().unwrap();
    failed.fail_import(
        &DomainError::BackupFailed("permission denied".into()),
        &theme,
    );
    assert_eq!(failed.phase, ImportModalPhase::PreviewReady);
    assert!(failed.preview.is_some());
    assert!(failed.can_import());
    assert_eq!(failed.selected_rows, vec![true, true]);
    assert_eq!(
        failed.error_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );
    // Retry succeeds after backup failure keeps PreviewReady
    assert_eq!(failed.begin_import().unwrap(), vec![0, 1]);
    assert_eq!(failed.phase, ImportModalPhase::Importing);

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
    assert_eq!(missing.primary_cta_label(), "Choose settings.db...");
    assert!(!missing.can_import());

    let errored = ImportModalState::from_error(
        &DomainError::Storage("corrupt SQLite header".into()),
        &theme,
        false,
        None,
    );
    assert!(matches!(errored.phase, ImportModalPhase::Error { .. }));
    assert_eq!(errored.primary_cta_label(), "Choose another file...");
    assert_eq!(
        errored.error_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );
}

#[test]
fn import_modal_phase_gates_selection_mutations_and_no_preview_failure() {
    let theme = DesignTheme::dark_default();
    let report = sample_import_report();

    let mut importing = ImportModalState::from_report(&report, &theme, false, None);
    importing.begin_import().unwrap();
    assert!(matches!(
        importing.toggle_row(0),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        importing.set_row_selected(0, false),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        importing.set_all_selected(false),
        Err(DomainError::Validation(_))
    ));
    assert_eq!(importing.selected_rows, vec![true, true]);

    let mut complete = ImportModalState::from_report(&report, &theme, false, None);
    complete.begin_import().unwrap();
    complete.complete_import(2, "backups/done.json");
    assert!(matches!(
        complete.toggle_row(0),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        complete.set_row_selected(1, false),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        complete.set_all_selected(false),
        Err(DomainError::Validation(_))
    ));

    let mut missing = ImportModalState::no_file_found("settings.db", false, None);
    assert!(matches!(
        missing.toggle_row(0),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        missing.set_row_selected(0, true),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        missing.set_all_selected(true),
        Err(DomainError::Validation(_))
    ));

    // fail_import without a preview transitions to Error
    missing.fail_import(&DomainError::BackupFailed("no folder".into()), &theme);
    assert!(matches!(missing.phase, ImportModalPhase::Error { .. }));
    assert!(matches!(
        missing.toggle_row(0),
        Err(DomainError::Validation(_))
    ));

    let mut errored =
        ImportModalState::from_error(&DomainError::Storage("bad db".into()), &theme, false, None);
    assert!(matches!(
        errored.toggle_row(0),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        errored.set_row_selected(0, true),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        errored.set_all_selected(false),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn control_panel_guards_writing_revert_complete_and_fail_write_invariants() {
    let theme = DesignTheme::dark_default();
    let mut panel =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);

    // complete_write is a no-op when not in Writing
    panel.complete_write("premature.json");
    assert_eq!(panel.commit_bar, CommitBarState::Synced);
    assert!(panel.last_backup_label.is_none());

    panel.set_polling_rate(PollingRate::Hz4000).unwrap();
    panel.begin_write().unwrap();
    assert_eq!(panel.commit_bar, CommitBarState::Writing);

    // revert is a no-op during Writing
    panel.revert();
    assert_eq!(panel.commit_bar, CommitBarState::Writing);
    assert_eq!(panel.polling_rate, Some(PollingRate::Hz4000));
    assert!(panel.is_dirty);

    // All mutations are rejected during Writing
    assert!(matches!(
        panel.select_slot(1),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.set_dpi(DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap()),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.set_active_dpi_stage(0),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.set_polling_rate(PollingRate::Hz500),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.set_lighting(Vec::new()),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.toggle_rgb(RgbColor::new(56, 189, 248), 50),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.set_button_mapping(ButtonMapping {
            control_id: 0x0053,
            action: ButtonAction::Disabled,
            diverted: false,
        }),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.set_sidetone(SidetoneLevel::new(40).unwrap()),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        panel.begin_write(),
        Err(DomainError::Validation(_))
    ));

    // fail_write returns to Dirty with error banner; revert clears stale error banner
    panel.fail_write(&DomainError::BackupFailed("io error".into()), &theme);
    assert_eq!(panel.commit_bar, CommitBarState::Dirty);
    assert!(panel.is_dirty);
    assert_eq!(
        panel.safety_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );
    panel.revert();
    assert_eq!(panel.commit_bar, CommitBarState::Synced);
    assert!(!panel.is_dirty);
    assert!(panel.safety_banner.is_none());
    assert_eq!(panel.polling_rate, Some(PollingRate::Hz1000));

    // complete_write on Saved state is a no-op
    panel.set_polling_rate(PollingRate::Hz2000).unwrap();
    panel.begin_write().unwrap();
    panel.complete_write("first.json");
    assert_eq!(
        panel.commit_bar,
        CommitBarState::Saved {
            backup_label: "first.json".into()
        }
    );
    panel.complete_write("second.json");
    assert_eq!(panel.last_backup_label.as_deref(), Some("first.json"));
    // revert is a no-op when Saved
    panel.revert();
    assert_eq!(
        panel.commit_bar,
        CommitBarState::Saved {
            backup_label: "first.json".into()
        }
    );

    // DirectWrite headset keeps committed_sidetone in sync and never becomes dirty on fail_write
    let mut headset = ControlPanelState::from_device(
        &sample_headset(),
        Vec::new(),
        0,
        Some(SidetoneLevel::new(35).unwrap()),
        None,
        &theme,
    );
    headset
        .set_sidetone(SidetoneLevel::new(75).unwrap())
        .unwrap();
    headset.revert();
    assert_eq!(headset.sidetone.map(|s| s.as_percent()), Some(75));
    assert_eq!(headset.commit_bar, CommitBarState::DirectWrite);
    headset.fail_write(&DomainError::Transport("usb disconnect".into()), &theme);
    assert!(!headset.is_dirty);
    assert_eq!(headset.commit_bar, CommitBarState::DirectWrite);
    assert_eq!(
        headset.safety_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Error)
    );

    // WriteLocked preserves amber read-only banner and never marks dirty on fail_write
    let mut locked = ControlPanelState::from_device(
        &sample_mouse(true),
        mouse_slots(),
        0,
        None,
        Some("unknown feature 0xBEEF".into()),
        &theme,
    );
    let original_banner = locked.safety_banner.clone();
    locked.fail_write(&DomainError::Transport("blocked".into()), &theme);
    assert!(!locked.is_dirty);
    assert_eq!(locked.safety_banner, original_banner);
    assert_eq!(
        locked.safety_banner.as_ref().map(|b| b.severity),
        Some(BannerSeverity::Warning)
    );
    locked.complete_write("should-not-commit.json");
    assert!(locked.last_backup_label.is_none());
    assert!(matches!(
        locked.commit_bar,
        CommitBarState::WriteLocked { .. }
    ));
}

#[test]
fn control_panel_validates_pub_field_dpi_and_lighting_inputs() {
    let theme = DesignTheme::dark_default();
    let mut mouse =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);

    let invalid_dpis = vec![
        // DPI = 0
        DpiConfig {
            active_stage: 0,
            stages: vec![DpiStage {
                index: 0,
                x: 0,
                y: 800,
            }],
        },
        // DPI = 50_000
        DpiConfig {
            active_stage: 0,
            stages: vec![DpiStage {
                index: 0,
                x: 50_000,
                y: 50_000,
            }],
        },
        // Empty stages
        DpiConfig {
            active_stage: 0,
            stages: Vec::new(),
        },
        // > 5 stages
        DpiConfig {
            active_stage: 0,
            stages: vec![
                DpiStage {
                    index: 0,
                    x: 400,
                    y: 400,
                },
                DpiStage {
                    index: 1,
                    x: 800,
                    y: 800,
                },
                DpiStage {
                    index: 2,
                    x: 1200,
                    y: 1200,
                },
                DpiStage {
                    index: 3,
                    x: 1600,
                    y: 1600,
                },
                DpiStage {
                    index: 4,
                    x: 2400,
                    y: 2400,
                },
                DpiStage {
                    index: 4,
                    x: 3200,
                    y: 3200,
                },
            ],
        },
        // Duplicate stage indices
        DpiConfig {
            active_stage: 0,
            stages: vec![
                DpiStage {
                    index: 0,
                    x: 400,
                    y: 400,
                },
                DpiStage {
                    index: 0,
                    x: 800,
                    y: 800,
                },
            ],
        },
        // Missing active_stage
        DpiConfig {
            active_stage: 3,
            stages: vec![
                DpiStage {
                    index: 0,
                    x: 400,
                    y: 400,
                },
                DpiStage {
                    index: 1,
                    x: 800,
                    y: 800,
                },
            ],
        },
    ];
    for bad in invalid_dpis {
        assert!(
            matches!(mouse.set_dpi(bad), Err(DomainError::Validation(_))),
            "expected invalid DPI config to be rejected"
        );
    }
    assert!(!mouse.is_dirty);

    let mut kb =
        ControlPanelState::from_device(&sample_keyboard(), keyboard_slots(), 0, None, None, &theme);
    let bad_lighting = vec![LightingConfig {
        zone_id: 0,
        effect: LightingEffect::Static {
            color: RgbColor::new(56, 189, 248),
        },
        brightness: 150,
    }];
    assert!(matches!(
        kb.set_lighting(bad_lighting),
        Err(DomainError::Validation(_))
    ));
    assert!(!kb.is_dirty);
}

#[test]
fn control_panel_gates_unsupported_capabilities() {
    let theme = DesignTheme::dark_default();
    let mut mouse =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);
    assert!(matches!(
        mouse.set_lighting(Vec::new()),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        mouse.toggle_rgb(RgbColor::new(56, 189, 248), 50),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        mouse.set_sidetone(SidetoneLevel::new(50).unwrap()),
        Err(DomainError::UnsupportedFeature(_))
    ));

    let mut kb =
        ControlPanelState::from_device(&sample_keyboard(), keyboard_slots(), 0, None, None, &theme);
    assert!(kb.available_polling_rates().is_empty());
    assert!(matches!(
        kb.set_polling_rate(PollingRate::Hz1000),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        kb.set_dpi(DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap()),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        kb.set_active_dpi_stage(0),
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
    assert!(headset.available_polling_rates().is_empty());
    assert!(matches!(
        headset.set_polling_rate(PollingRate::Hz1000),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        headset.set_dpi(DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap()),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        headset.set_lighting(Vec::new()),
        Err(DomainError::UnsupportedFeature(_))
    ));
}

#[test]
fn device_summary_and_tray_popover_fail_closed_and_guard_inputs() {
    let theme = DesignTheme::dark_default();
    let mut ro_mouse = sample_mouse(true);
    ro_mouse.read_only_reason = Some("unverified HID++ feature".into());

    // Even if caller passes is_read_only = false, info.read_only_reason forces fail-closed
    let summary = DeviceSummaryView::from_device(
        &ro_mouse,
        Some(BatteryStatus::new(80, None, ChargingState::Discharging).unwrap()),
        false,
        &theme,
    );
    assert!(summary.is_read_only);
    assert_eq!(summary.metric_label, "Read-only");
    assert_eq!(summary.status_color, theme.colors.read_only);

    // Tray fails closed when panel is read-only even if summary wasn't flagged
    let writable_summary = DeviceSummaryView::from_device(
        &sample_mouse(true),
        Some(BatteryStatus::new(80, None, ChargingState::Discharging).unwrap()),
        false,
        &theme,
    );
    let ro_panel = ControlPanelState::from_device(
        &sample_mouse(true),
        mouse_slots(),
        0,
        None,
        Some("feature check failed".into()),
        &theme,
    );
    let mut state = AppViewState::empty(theme);
    state.devices = vec![writable_summary];
    let tray = TrayPopoverView::from_app_state_with_panels(
        &state,
        &[("g-pro-x-lightspeed", &ro_panel)],
        Some(12.5),
    );
    assert!(tray.has_read_only_device);
    assert_eq!(tray.status_label, "Read-Only");
    assert_eq!(tray.status_color, theme.colors.read_only);
    assert!(tray.rows[0].is_read_only);
    assert!(!tray.rows[0].controls_enabled);
    assert_eq!(tray.rows[0].status_label, "Read-only");

    // Non-finite and negative RAM readings fall back to "HID++ OK"
    let mut kb_state = AppViewState::empty(theme);
    kb_state.devices = vec![DeviceSummaryView::from_device(
        &sample_keyboard(),
        None,
        false,
        &theme,
    )];
    let mut kb_panel =
        ControlPanelState::from_device(&sample_keyboard(), keyboard_slots(), 0, None, None, &theme);
    kb_panel
        .set_lighting(vec![
            LightingConfig::new(0, LightingEffect::Off, 0).unwrap(),
            LightingConfig::new(
                1,
                LightingEffect::Static {
                    color: RgbColor::new(56, 189, 248),
                },
                85,
            )
            .unwrap(),
            LightingConfig::new(
                2,
                LightingEffect::Static {
                    color: RgbColor::new(52, 211, 153),
                },
                40,
            )
            .unwrap(),
        ])
        .unwrap();

    for bad_ram in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
        let t = TrayPopoverView::from_app_state_with_panels(
            &kb_state,
            &[("g915-x-lightspeed-tkl", &kb_panel)],
            Some(bad_ram),
        );
        assert_eq!(t.status_label, "1 Ready");
        assert_eq!(t.rows[0].rgb_enabled, Some(true));
        assert_eq!(t.rows[0].rgb_brightness, Some(85));
        assert_eq!(t.rows[0].lights_label.as_deref(), Some("Lights On · 85%"));
    }

    // All zones Off falls back to first zone brightness
    kb_panel
        .set_lighting(vec![
            LightingConfig::new(0, LightingEffect::Off, 10).unwrap(),
            LightingConfig::new(1, LightingEffect::Off, 90).unwrap(),
        ])
        .unwrap();
    let all_off = TrayPopoverView::from_app_state_with_panels(
        &kb_state,
        &[("g915-x-lightspeed-tkl", &kb_panel)],
        Some(0.0),
    );
    assert_eq!(all_off.status_label, "1 Ready");
    assert_eq!(all_off.rows[0].rgb_enabled, Some(false));
    assert_eq!(all_off.rows[0].rgb_brightness, Some(10));
    assert_eq!(all_off.rows[0].lights_label.as_deref(), Some("Lights Off"));
}

#[test]
fn auto_switch_view_state_formats_status_colors_and_rule_summaries() {
    let theme = DesignTheme::dark_default();
    let mut cfg = AutoSwitchConfig {
        enabled: true,
        restore_default_on_exit: true,
        rules: Vec::new(),
    };
    cfg.upsert_rule(
        AppProfileRule::new(
            "cs2-rule",
            "cs2.exe",
            "Counter-Strike 2",
            "g-pro-x-lightspeed",
            Some(1),
            Some(DpiStage::symmetric(0, 800).unwrap()),
            Some(PollingRate::Hz2000),
            None,
            true,
        )
        .unwrap(),
    )
    .unwrap();
    cfg.upsert_rule(
        AppProfileRule::new(
            "aim-rule",
            "aimlab.exe",
            "   ",
            "*",
            None,
            Some(DpiStage::new(1, 1600, 1200).unwrap()),
            None,
            Some(
                LightingConfig::new(
                    0,
                    LightingEffect::Static {
                        color: RgbColor::new(127, 212, 255),
                    },
                    80,
                )
                .unwrap(),
            ),
            true,
        )
        .unwrap(),
    )
    .unwrap();
    cfg.upsert_rule(
        AppProfileRule::new(
            "breathing-rule",
            "blender.exe",
            "Blender",
            "g915-x-lightspeed-tkl",
            None,
            None,
            None,
            Some(
                LightingConfig::new(
                    1,
                    LightingEffect::Breathing {
                        color: RgbColor::new(86, 230, 165),
                        period_ms: 2000,
                    },
                    65,
                )
                .unwrap(),
            ),
            true,
        )
        .unwrap(),
    )
    .unwrap();
    cfg.upsert_rule(
        AppProfileRule::new(
            "cycle-rule",
            "obs64.exe",
            "OBS Studio",
            "g915-x-lightspeed-tkl",
            None,
            None,
            None,
            Some(
                LightingConfig::new(0, LightingEffect::ColorCycle { period_ms: 4000 }, 50).unwrap(),
            ),
            true,
        )
        .unwrap(),
    )
    .unwrap();
    cfg.upsert_rule(
        AppProfileRule::new(
            "disabled-rule",
            "vlc.exe",
            "VLC",
            "g915-x-lightspeed-tkl",
            None,
            None,
            None,
            Some(LightingConfig::new(0, LightingEffect::Off, 0).unwrap()),
            false,
        )
        .unwrap(),
    )
    .unwrap();

    let active =
        AutoSwitchViewState::from_config(&cfg, Some("cs2.exe"), Some("cs2-rule"), true, &theme);
    assert!(active.enabled);
    assert!(active.restore_default_on_exit);
    assert!(active.start_with_windows);
    assert_eq!(active.foreground_process.as_deref(), Some("cs2.exe"));
    assert_eq!(active.active_rule_id.as_deref(), Some("cs2-rule"));
    assert_eq!(active.status_label, "Active: Counter-Strike 2");
    assert_eq!(active.status_color, theme.colors.success);
    assert_eq!(active.rules.len(), 5);
    assert_eq!(active.rules[0].summary_label, "Slot 2 · 800 DPI · 2000 Hz");
    assert!(active.rules[0].is_active);
    assert_eq!(active.rules[0].badge_color, theme.colors.success);
    assert_eq!(
        active.rules[1].summary_label,
        "1600×1200 DPI · RGB Sky Blue"
    );
    assert!(!active.rules[1].summary_label.contains('#'));
    assert!(!active.rules[1].is_active);
    assert_eq!(active.rules[1].badge_color, theme.colors.accent);
    assert_eq!(active.rules[2].summary_label, "RGB Breathing Mint");
    assert!(!active.rules[2].summary_label.contains('#'));
    assert_eq!(active.rules[3].summary_label, "RGB Cycle");
    assert_eq!(active.rules[4].summary_label, "RGB Off");
    assert!(!active.rules[4].is_active);
    assert_eq!(active.rules[4].badge_color, theme.colors.text_tertiary);

    let fallback_active =
        AutoSwitchViewState::from_config(&cfg, Some("aimlab.exe"), Some("aim-rule"), false, &theme);
    assert_eq!(fallback_active.status_label, "Active: aimlab.exe");
    assert_eq!(fallback_active.status_color, theme.colors.success);

    let watching =
        AutoSwitchViewState::from_config(&cfg, Some("explorer.exe"), None, false, &theme);
    assert_eq!(watching.active_rule_id, None);
    assert_eq!(watching.status_label, "Watching foreground app");
    assert_eq!(watching.status_color, theme.colors.accent);

    let unknown_active = AutoSwitchViewState::from_config(
        &cfg,
        Some("unknown.exe"),
        Some("missing-rule"),
        false,
        &theme,
    );
    assert_eq!(unknown_active.active_rule_id, None);
    assert_eq!(unknown_active.status_label, "Watching foreground app");
    assert_eq!(unknown_active.status_color, theme.colors.accent);

    let disabled_active = AutoSwitchViewState::from_config(
        &cfg,
        Some("vlc.exe"),
        Some("disabled-rule"),
        false,
        &theme,
    );
    assert_eq!(disabled_active.active_rule_id, None);
    assert_eq!(disabled_active.status_label, "Watching foreground app");
    assert_eq!(disabled_active.status_color, theme.colors.accent);

    let mut paused_cfg = cfg;
    paused_cfg.enabled = false;
    let paused = AutoSwitchViewState::from_config(
        &paused_cfg,
        Some("cs2.exe"),
        Some("cs2-rule"),
        true,
        &theme,
    );
    assert!(!paused.enabled);
    assert_eq!(paused.active_rule_id, None);
    assert_eq!(paused.status_label, "Auto-switch paused");
    assert_eq!(paused.status_color, theme.colors.text_tertiary);
    assert!(paused.rules.iter().all(|r| !r.is_active));
    assert!(paused
        .rules
        .iter()
        .all(|r| r.badge_color == theme.colors.text_tertiary));
}

#[test]
fn control_panel_gates_per_key_preset_by_capability_and_read_only() {
    let theme = DesignTheme::dark_default();
    let mut mouse =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);
    assert!(!mouse.supports_per_key_rgb);
    assert_eq!(mouse.per_key_preset, PerKeyPreset::Off);
    assert!(matches!(
        mouse.set_per_key_preset(PerKeyPreset::FpsWasdZqsd),
        Err(DomainError::UnsupportedFeature(_))
    ));

    let mut kb_info = sample_keyboard();
    kb_info.capabilities.push(DeviceCapability::PerKeyRgb);
    let mut kb = ControlPanelState::from_device(&kb_info, keyboard_slots(), 0, None, None, &theme);
    assert!(kb.supports_per_key_rgb);
    assert_eq!(kb.per_key_preset, PerKeyPreset::Off);
    kb.set_per_key_preset(PerKeyPreset::FpsWasdZqsd).unwrap();
    assert_eq!(kb.per_key_preset, PerKeyPreset::FpsWasdZqsd);
    assert!(!kb.is_dirty);

    kb.set_read_only("locked", &theme);
    assert!(matches!(
        kb.set_per_key_preset(PerKeyPreset::MobaQwer),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert_eq!(kb.per_key_preset, PerKeyPreset::FpsWasdZqsd);
}

#[test]
fn control_panel_handles_extended_dpi_lod_eq_auto_off_and_backup_history() {
    let theme = DesignTheme::dark_default();

    // Mouse: extended DPI X/Y, LOD, and backup history.
    let mut mouse =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);
    mouse.hydrate_extended_dpi(true, true, Some(LiftOffDistance::Medium));
    assert!(mouse.supports_independent_xy);
    assert!(mouse.supports_lod);
    assert_eq!(mouse.lod, Some(LiftOffDistance::Medium));

    mouse.set_independent_xy_enabled(true).unwrap();
    assert!(mouse.independent_xy_enabled);
    mouse
        .set_dpi(DpiConfig::new(0, vec![DpiStage::new(0, 1600, 1200).unwrap()]).unwrap())
        .unwrap();
    mouse.set_independent_xy_enabled(false).unwrap();
    assert_eq!(mouse.dpi.as_ref().unwrap().current().unwrap().y, 1600);

    mouse.set_lod(LiftOffDistance::High).unwrap();
    assert_eq!(mouse.lod, Some(LiftOffDistance::High));
    assert!(mouse.is_dirty);

    // Reverting syncs independent_xy_enabled and lod back to committed state.
    mouse
        .set_dpi(DpiConfig::new(0, vec![DpiStage::new(0, 1600, 1200).unwrap()]).unwrap())
        .unwrap();
    mouse.set_independent_xy_enabled(true).unwrap();
    mouse.revert();
    assert!(!mouse.independent_xy_enabled);
    assert_eq!(mouse.lod, Some(LiftOffDistance::Medium));

    // Selecting a slot with asymmetric DPI enables independent_xy_enabled; switching back clears it.
    let mut asym_slots = mouse_slots();
    asym_slots[1].dpi =
        Some(DpiConfig::new(0, vec![DpiStage::new(0, 1200, 800).unwrap()]).unwrap());
    let mut slot_mouse =
        ControlPanelState::from_device(&sample_mouse(true), asym_slots, 0, None, None, &theme);
    slot_mouse.hydrate_extended_dpi(true, true, Some(LiftOffDistance::Medium));
    assert!(!slot_mouse.independent_xy_enabled);
    slot_mouse.select_slot(1).unwrap();
    assert!(slot_mouse.independent_xy_enabled);
    slot_mouse.select_slot(0).unwrap();
    assert!(!slot_mouse.independent_xy_enabled);

    // BackupEntryView handles slot == 255 without u8 overflow.
    let max_slot_backup = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: u8::MAX,
        captured_at_epoch_secs: 300,
        profile: OnboardProfile::new(u8::MAX, "Max".into()),
        raw_payload_hex: "cc".into(),
    };
    let max_entry = ui::BackupEntryView::from_backup(&max_slot_backup);
    assert_eq!(max_entry.summary_label, "Slot 256");

    let older = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 0,
        captured_at_epoch_secs: 100,
        profile: mouse_slots()[0].clone(),
        raw_payload_hex: "aa".into(),
    };
    let newer = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 1,
        captured_at_epoch_secs: 200,
        profile: mouse_slots()[1].clone(),
        raw_payload_hex: "bb".into(),
    };
    mouse.set_backup_entries(vec![older, newer]);
    assert!(mouse.backup_history.can_restore);
    assert_eq!(mouse.backup_history.entries.len(), 2);
    assert_eq!(mouse.backup_history.entries[0].captured_at_epoch_secs, 200);
    assert_eq!(mouse.backup_history.entries[0].slot, 1);

    mouse.set_read_only("locked", &theme);
    assert!(!mouse.backup_history.can_restore);
    assert!(matches!(
        mouse.set_lod(LiftOffDistance::Low),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        mouse.set_independent_xy_enabled(true),
        Err(DomainError::ReadOnlyMode { .. })
    ));

    // Headset: EQ bands/presets and auto-power-off (direct write, no dirty flag).
    let mut hs_info = sample_headset();
    hs_info
        .capabilities
        .push(DeviceCapability::HeadsetEqualizer);
    hs_info
        .capabilities
        .push(DeviceCapability::HeadsetAutoPowerOff);
    let mut headset = ControlPanelState::from_device(&hs_info, Vec::new(), 0, None, None, &theme);
    let eq_info = HeadsetEqInfo::new(5, -12, 12, vec![64, 250, 1000, 4000, 16000]).unwrap();
    headset.hydrate_headset_eq(HeadsetEqConfig::flat(eq_info));
    headset.hydrate_auto_power_off(AutoPowerOffTimeout::new(15));
    assert_eq!(headset.headset_eq_preset, Some(HeadsetEqPreset::Flat));

    headset.set_headset_eq_band(0, 6).unwrap();
    assert_eq!(headset.headset_eq.as_ref().unwrap().gains_db[0], 6);
    assert_eq!(headset.headset_eq_preset, None);
    assert!(headset.set_headset_eq_band(0, 20).is_err());

    headset
        .apply_headset_eq_preset(HeadsetEqPreset::VoiceClarity)
        .unwrap();
    assert_eq!(
        headset.headset_eq_preset,
        Some(HeadsetEqPreset::VoiceClarity)
    );
    headset
        .set_auto_power_off(AutoPowerOffTimeout::disabled())
        .unwrap();
    assert!(headset.auto_power_off.unwrap().is_disabled());
    assert!(!headset.is_dirty);

    headset.set_read_only("locked", &theme);
    assert!(matches!(
        headset.set_headset_eq_band(1, 2),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        headset.apply_headset_eq_preset(HeadsetEqPreset::Flat),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        headset.set_auto_power_off(AutoPowerOffTimeout::new(5)),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn lot_d_control_panel_game_mode_fn_inversion_painter_and_macro_editor() {
    let theme = DesignTheme::dark_default();
    let mut kb_info = sample_keyboard();
    kb_info.capabilities.push(DeviceCapability::PerKeyRgb);
    kb_info.capabilities.push(DeviceCapability::GameMode);
    kb_info.capabilities.push(DeviceCapability::FnInversion);

    let mut panel =
        ControlPanelState::from_device(&kb_info, keyboard_slots(), 0, None, None, &theme);
    assert!(panel.supports_game_mode);
    assert!(panel.supports_fn_inversion);
    assert!(!panel.per_key_paint_mode);

    let gm = panel.toggle_game_mode_usage(0xE3).expect("toggle win key");
    assert!(gm.is_enabled());
    assert!(gm.disabled_usages().contains(&0xE3));
    assert_ne!(gm.disabled_mask(), 0);
    let gm_off = panel.toggle_game_mode_usage(0xE3).expect("toggle back off");
    assert!(!gm_off.is_enabled());

    panel.hydrate_game_mode(domain::GameModeConfig::from_mask(0x10).expect("mask-only win"));
    assert!(panel.is_game_mode_usage_disabled(0xE3));
    let mask_off = panel
        .toggle_game_mode_usage(0xE3)
        .expect("toggle mask-only win off");
    assert_eq!(mask_off.disabled_mask(), 0x00);
    assert!(mask_off.disabled_usages().is_empty());
    assert!(!panel.is_game_mode_usage_disabled(0xE3));

    panel.hydrate_fn_inversion(domain::FnInversionState::multi_host(1, false, false, 0x01));
    let next_fn = panel.set_fn_inversion(true).expect("enable fn lock");
    assert!(next_fn.inverted);
    assert_eq!(next_fn.host_index, Some(1));

    panel.set_per_key_paint_mode(true).expect("paint mode on");
    panel
        .set_per_key_paint_color(RgbColor::new(52, 211, 153))
        .expect("swatch");
    let frame = panel.paint_key(0x1A).expect("paint W");
    assert_eq!(frame.len(), 1);
    assert!(panel.paint_key(0x00).is_err());

    let saved = panel
        .save_current_custom_theme("Emerald".into())
        .expect("save theme");
    assert_eq!(saved.name(), "Emerald");
    assert_eq!(panel.selected_custom_theme.as_deref(), Some("Emerald"));

    let reapplied = panel.apply_custom_theme("emerald").expect("apply theme");
    assert_eq!(reapplied.len(), 1);

    panel
        .add_macro_step(domain::MacroStep::KeyDown(0x04))
        .expect("add down");
    panel
        .add_macro_step(domain::MacroStep::DelayMs(50))
        .expect("add delay");
    panel
        .add_macro_step(domain::MacroStep::KeyUp(0x04))
        .expect("add up");
    assert_eq!(panel.macro_steps.len(), 3);
    panel.clear_macro_steps().expect("clear");
    assert!(panel.macro_steps.is_empty());

    panel.set_read_only("locked", &theme);
    assert!(matches!(
        panel.toggle_game_mode_usage(0xE3),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.set_fn_inversion(false),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.paint_key(0x1A),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        panel.add_macro_step(domain::MacroStep::DelayMs(25)),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn lot_e_synced_lighting_does_not_dirty_panel_or_clear_unrelated_edits() {
    let theme = DesignTheme::dark_default();
    let kb_info = sample_keyboard();
    let mut panel =
        ControlPanelState::from_device(&kb_info, keyboard_slots(), 0, None, None, &theme);
    assert!(!panel.is_dirty);

    let synced = LightingConfig::new(
        panel.lighting[0].zone_id,
        LightingEffect::Static {
            color: RgbColor::new(56, 189, 248),
        },
        75,
    )
    .expect("valid lighting");
    panel.apply_synced_lighting(synced);
    assert!(!panel.is_dirty);
    assert_eq!(panel.lighting[0], synced);
    assert_eq!(panel.active_profile().unwrap().lighting[0], synced);

    let mut mouse =
        ControlPanelState::from_device(&sample_mouse(true), mouse_slots(), 0, None, None, &theme);
    mouse.supports_rgb_lighting = true;
    mouse
        .set_polling_rate(PollingRate::Hz2000)
        .expect("dirty polling");
    assert!(mouse.is_dirty);
    mouse.apply_synced_lighting(synced);
    assert!(mouse.is_dirty);
    assert_eq!(mouse.polling_rate, Some(PollingRate::Hz2000));
    assert_eq!(mouse.lighting[0], synced);

    let app_state = AppViewState::empty(theme);
    assert_eq!(
        app_state.battery_alert,
        domain::BatteryAlertConfig::default()
    );
    assert_eq!(app_state.last_lighting_sync_summary, None);
    assert_eq!(app_state.update_status, None);
    assert_eq!(app_state.update_status_label(), None);

    let mut updated = app_state;
    updated.update_status = Some(domain::UpdateStatus::UpdateAvailable {
        current: domain::SemVer::parse("0.5.0").unwrap(),
        latest: domain::SemVer::parse("0.6.0").unwrap(),
        release_url: "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0".into(),
    });
    assert_eq!(
        updated.update_status_label().as_deref(),
        Some("Update v0.6.0 available")
    );
}
