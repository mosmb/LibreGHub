//! Integration tests for Nocturne v1.0 parity view-models and state invariants.

use core_designsystem::DesignTheme;
use domain::{
    AcousticDspPreset, AppProfileRule, AutoSwitchConfig, BatteryStatus, BatteryTimeEstimate,
    ChargingState, ConnectionMode, CustomPerKeyTheme, DeviceCapability, DeviceInfo, DeviceKind,
    DomainError, DpiConfig, DpiStage, ExtendedLightingEffect, FullImportReport, GameModeConfig,
    HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset, ImportReport, ImportedHeadsetEq,
    ImportedPerKeyLayout, ImportedProfile, KeyLedColor, KeyboardLayout, LiftOffDistance,
    LightingConfig, LightingEffect, MacroPlaybackMode, MacroStep, OnboardProfile, PollingRate,
    RgbColor, SmartShiftConfig, SmartShiftMode, SoftwareMacro, SoftwareProfile, UsbId,
    WaveDirection, GAME_MODE_CAPS_LOCK, GAME_MODE_WINDOWS,
};
use ui::{
    is_iso_enter, key_legend_for_layout, wave_direction_label, AdvancedSensorState,
    AssignmentLayer, AudioBridgeTarget, AutoSwitchViewState, BatteryBadgeTone, BatteryBadgeView,
    DeviceSummaryView, DpiStageEditorState, ExpandedImportModalState, ExtendedLightingEffectChoice,
    FullPayloadRuleEditorState, ImportAssetCategory, InactivityDimTimeout, KeyboardInteractionMode,
    KeyboardMBank, KeyboardParityState, LightingZoneTarget, MacroBuilderState,
    MacroPlaybackModeKind, MacroSequenceLane, MicDspPanelState, MicDspPreset, OperatingMode,
    StudioProfileBarState,
};

fn dark_theme() -> DesignTheme {
    DesignTheme::dark_default()
}

#[test]
fn battery_badge_formats_thresholds_charging_missing_estimate_and_usb() {
    let theme = dark_theme();

    let healthy = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(82, None, ChargingState::Discharging).unwrap()),
        Some(BatteryTimeEstimate {
            estimated_hours: Some(42),
            charging: false,
            low_confidence: false,
        }),
        &theme,
    );
    assert_eq!(healthy.tone, BatteryBadgeTone::Healthy);
    assert_eq!(healthy.label, "● 82% · ~42 h");
    assert_eq!(healthy.fg_color, theme.colors.success);

    let caution = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(22, None, ChargingState::Discharging).unwrap()),
        Some(BatteryTimeEstimate {
            estimated_hours: Some(9),
            charging: false,
            low_confidence: false,
        }),
        &theme,
    );
    assert_eq!(caution.tone, BatteryBadgeTone::Caution);
    assert_eq!(caution.label, "● 22% · ~9 h");
    assert_eq!(caution.fg_color, theme.colors.warning);

    let critical = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(14, None, ChargingState::Discharging).unwrap()),
        Some(BatteryTimeEstimate {
            estimated_hours: Some(5),
            charging: false,
            low_confidence: true,
        }),
        &theme,
    );
    assert_eq!(critical.tone, BatteryBadgeTone::Critical);
    assert_eq!(critical.label, "● 14% · ~5 h");
    assert_eq!(critical.fg_color, theme.colors.danger);

    let boundary_30 = BatteryBadgeView::from_percentage(Some(30), None, &theme);
    assert_eq!(boundary_30.tone, BatteryBadgeTone::Caution);
    assert_eq!(boundary_30.label, "● 30%");

    let boundary_15 = BatteryBadgeView::from_percentage(Some(15), None, &theme);
    assert_eq!(boundary_15.tone, BatteryBadgeTone::Critical);
    assert_eq!(boundary_15.label, "● 15%");

    let charging = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(78, None, ChargingState::Charging).unwrap()),
        None,
        &theme,
    );
    assert_eq!(charging.tone, BatteryBadgeTone::Charging);
    assert_eq!(charging.label, "● 78% · Charging");

    let slow_recharge = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(65, None, ChargingState::SlowRecharge).unwrap()),
        None,
        &theme,
    );
    assert_eq!(slow_recharge.tone, BatteryBadgeTone::Charging);
    assert_eq!(slow_recharge.label, "● 65% · Charging");

    let no_estimate = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(82, None, ChargingState::Discharging).unwrap()),
        None,
        &theme,
    );
    assert_eq!(no_estimate.label, "● 82%");
    assert!(!no_estimate.label.contains("~0 h"));
    assert!(!no_estimate.label.contains("N/A"));

    let sub_hour = BatteryBadgeView::from_status(
        Some(BatteryStatus::new(4, None, ChargingState::Discharging).unwrap()),
        Some(BatteryTimeEstimate {
            estimated_hours: Some(0),
            charging: false,
            low_confidence: true,
        }),
        &theme,
    );
    assert_eq!(sub_hour.label, "● 4% · <1 h");
    assert!(!sub_hour.label.contains("~0 h"));

    let usb = BatteryBadgeView::from_status(None, None, &theme);
    assert_eq!(usb.tone, BatteryBadgeTone::Usb);
    assert!(usb.wired_usb);
    assert_eq!(usb.label, "● USB · Always powered");

    let info = DeviceInfo {
        id: "mouse-1".into(),
        name: "G PRO X".into(),
        kind: DeviceKind::Mouse,
        usb_id: UsbId::new(0x046D, 0xC094),
        receiver_ids: Vec::new(),
        connection_mode: ConnectionMode::Lightspeed,
        supported_connections: vec![ConnectionMode::Lightspeed, ConnectionMode::WiredUsb],
        capabilities: vec![DeviceCapability::BatteryStatus],
        read_only_reason: None,
    };
    let summary = DeviceSummaryView::from_device(
        &info,
        Some(BatteryStatus::new(82, None, ChargingState::Discharging).unwrap()),
        false,
        &theme,
    );
    let via_summary = summary.battery_badge(
        Some(BatteryTimeEstimate {
            estimated_hours: Some(42),
            charging: false,
            low_confidence: false,
        }),
        &theme,
    );
    assert_eq!(via_summary.label, "● 82% · ~42 h");
}

#[test]
fn studio_profile_bar_enforces_delete_guard_and_zero_brick_host_mode() {
    let theme = dark_theme();
    let mut default_profile = SoftwareProfile::new("default", "g-pro-x", "Desktop").unwrap();
    default_profile.is_persistent_default = true;

    let mut bar =
        StudioProfileBarState::from_software_profiles(&[default_profile], None, false, None);
    assert_eq!(bar.operating_mode, OperatingMode::Host);
    assert_eq!(bar.active_profile_label(), "★ Desktop ▾");
    assert!(!bar.can_delete_active_profile());
    assert!(bar.delete_active_profile().is_err());
    assert_eq!(bar.backup_badge_label(), "● Auto-backup ready");

    bar.toggle_popover();
    assert!(bar.popover_open);
    bar.create_profile("fps", "FPS Competitive").unwrap();
    assert!(!bar.popover_open);
    assert_eq!(bar.active_profile_id.as_deref(), Some("fps"));
    assert_eq!(bar.active_profile_label(), "FPS Competitive ▾");
    assert!(bar.can_delete_active_profile());

    bar.duplicate_active_profile("fps-2", "FPS Practice")
        .unwrap();
    assert_eq!(bar.profiles.len(), 3);
    assert_eq!(bar.active_profile_label(), "FPS Practice ▾");
    assert_eq!(bar.toggle_default_label(), "☆ Set Default");
    assert!(bar.toggle_persistent_default().unwrap());
    assert_eq!(bar.toggle_default_label(), "★ Persistent Default");
    assert_eq!(
        bar.profiles
            .iter()
            .filter(|p| p.is_persistent_default)
            .count(),
        1
    );

    bar.set_operating_mode(OperatingMode::Onboard).unwrap();
    assert_eq!(bar.operating_mode.status_bar_label(), "ONBOARD MODE");
    bar.record_sync_success("FPS Practice", 1, "14:32");
    assert_eq!(bar.backup_badge_label(), "● Auto-backup 14:32");
    assert_eq!(
        bar.status_toast.as_deref(),
        Some("Synced \"FPS Practice\" to Onboard Slot 1 · Verified backup saved")
    );

    bar.set_flash_read_only(true, Some("Unverified flash layout".into()));
    assert_eq!(bar.operating_mode, OperatingMode::Host);
    assert!(bar.is_host_mode_writable());
    assert!(!bar.can_select_onboard_mode());
    assert!(!bar.can_sync_to_onboard());
    assert_eq!(bar.sync_cta_label(), "Flash Locked (Host Active)");
    assert_eq!(bar.backup_badge_label(), "● 0 flash writes");
    assert!(matches!(
        bar.set_operating_mode(OperatingMode::Onboard),
        Err(DomainError::ReadOnlyMode { .. })
    ));

    let banner = bar.zero_brick_banner(&theme).expect("banner must render");
    assert_eq!(banner.title, "Zero-Brick Guard");
    assert_eq!(
        banner.detail,
        "Onboard flash read-only protection active · Host Mode software profiles remain 100% active with zero flash writes."
    );

    let removed = bar.delete_active_profile().unwrap();
    assert_eq!(removed, "fps-2");
    assert_eq!(bar.profiles.len(), 2);
    assert!(bar.profiles.iter().any(|p| p.is_persistent_default));

    bar.select_profile("default").unwrap();
    bar.delete_active_profile().unwrap();
    assert_eq!(bar.profiles.len(), 1);
    assert!(!bar.can_delete_active_profile());
    assert!(bar.delete_active_profile().is_err());
}

#[test]
fn dpi_stage_editor_enforces_stage_bounds_clamping_and_markers() {
    let config = DpiConfig::new(
        1,
        vec![
            DpiStage::symmetric(0, 400).unwrap(),
            DpiStage::symmetric(1, 800).unwrap(),
        ],
    )
    .unwrap();
    let mut editor = DpiStageEditorState::new(config, 32_000, Some(0)).unwrap();
    assert_eq!(editor.stage_count_label(), "DPI Stages (2 of 5)");
    assert_eq!(editor.default_stage, 1);
    assert_eq!(editor.dpi_shift_stage, Some(0));

    let idx2 = editor.add_stage(1600).unwrap();
    assert_eq!(idx2, 2);
    editor.add_stage(3200).unwrap();
    editor.add_stage(60_000).unwrap();
    assert_eq!(editor.config.stages[4].x, 32_000);
    assert!(!editor.can_add_stage());
    assert!(editor.add_stage(800).is_err());

    editor.set_selected_stage_dpi(10, Some(40_000)).unwrap();
    let stage4 = editor.current_stage().unwrap();
    assert_eq!(stage4.x, 50);
    assert_eq!(stage4.y, 32_000);
    assert_eq!(editor.selected_dpi_label(), "50×32000 DPI");

    editor.select_stage(2).unwrap();
    editor.mark_default_stage(2).unwrap();
    editor.mark_dpi_shift_stage(0).unwrap();
    assert_eq!(
        editor.preview_pill_label("1000 Hz"),
        "● Stage 3 · 1600 DPI · 1000 Hz"
    );

    editor.select_stage(0).unwrap();
    editor.remove_selected_stage().unwrap();
    assert_eq!(editor.config.stages.len(), 4);
    assert_eq!(editor.dpi_shift_stage, None);
    assert_eq!(editor.default_stage, 1);
    assert_eq!(editor.config.stages[0].x, 800);
    assert_eq!(editor.config.stages[1].x, 1600);

    for _ in 0..3 {
        editor.remove_selected_stage().unwrap();
    }
    assert_eq!(editor.config.stages.len(), 1);
    assert!(!editor.can_remove_stage());
    assert!(editor.remove_selected_stage().is_err());
}

#[test]
fn advanced_sensor_omits_unsupported_capabilities_and_clamps_smart_shift() {
    let mut sensor = AdvancedSensorState::default();
    assert!(!sensor.expanded);
    assert!(!sensor.has_any_capability());
    assert_eq!(sensor.collapsed_summary(), "");
    assert!(matches!(
        sensor.toggle_angle_snapping(),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        sensor.set_smart_shift_mode(SmartShiftMode::FreeSpin),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        sensor.set_lod(LiftOffDistance::Low),
        Err(DomainError::UnsupportedFeature(_))
    ));

    sensor.angle_snapping = Some(false);
    sensor.smart_shift = Some(SmartShiftConfig::new(SmartShiftMode::Ratchet, 35).unwrap());
    sensor.lod = Some(LiftOffDistance::Low);
    assert!(sensor.has_any_capability());
    assert_eq!(
        sensor.collapsed_summary(),
        "Angle Snapping (Off) · SmartShift Ratchet (35) · LOD Low"
    );

    sensor.toggle_expanded();
    assert!(sensor.expanded);
    assert!(sensor.toggle_angle_snapping().unwrap());
    assert_eq!(sensor.set_smart_shift_threshold(0).unwrap(), 1);
    sensor
        .set_smart_shift_mode(SmartShiftMode::FreeSpin)
        .unwrap();
    sensor.set_lod(LiftOffDistance::High).unwrap();
    assert_eq!(
        sensor.collapsed_summary(),
        "Angle Snapping (On) · SmartShift Free-Spin (1) · LOD High"
    );

    sensor.smart_shift = None;
    assert_eq!(sensor.collapsed_summary(), "Angle Snapping (On) · LOD High");
}

#[test]
fn assignment_layers_and_four_mode_macro_builder_manage_sequence_lanes() {
    assert_eq!(AssignmentLayer::ALL.len(), 2);
    assert_eq!(AssignmentLayer::GShift.label(), "G-Shift Layer");
    assert_eq!(MacroSequenceLane::ALL.len(), 3);
    assert_eq!(MacroPlaybackModeKind::ALL.len(), 4);

    let mut builder = MacroBuilderState::new("rapid-ping", "Rapid Ping", true);
    builder.add_step(MacroStep::DelayMs(25)).unwrap();
    builder.set_mode_kind(MacroPlaybackModeKind::RepeatWhileHolding);
    assert_eq!(builder.total_step_count(), 1);
    builder.set_mode_kind(MacroPlaybackModeKind::Toggle);
    assert_eq!(builder.mode_kind(), MacroPlaybackModeKind::Toggle);

    builder.set_mode_kind(MacroPlaybackModeKind::Sequence);
    assert_eq!(builder.lane_steps(MacroSequenceLane::Press).len(), 1);
    builder.select_lane(MacroSequenceLane::WhileHeld);
    builder.add_step(MacroStep::KeyDown(0x0A)).unwrap();
    builder.select_lane(MacroSequenceLane::Release);
    builder.add_step(MacroStep::DelayMs(50)).unwrap();
    assert_eq!(builder.total_step_count(), 3);
    assert_eq!(builder.lane_steps(MacroSequenceLane::WhileHeld).len(), 1);
    assert_eq!(builder.lane_steps(MacroSequenceLane::Release).len(), 1);

    let mut profile = SoftwareProfile::new("fps", "g-pro-x", "FPS").unwrap();
    let saved = builder.save_into_profile(&mut profile).unwrap();
    assert!(matches!(
        saved.playback_mode,
        MacroPlaybackMode::Sequence { .. }
    ));
    assert_eq!(profile.software_macros.len(), 1);

    builder.select_lane(MacroSequenceLane::WhileHeld);
    builder.clear_active_steps();
    assert_eq!(builder.lane_steps(MacroSequenceLane::WhileHeld).len(), 0);
    assert_eq!(builder.total_step_count(), 2);

    let restored = MacroBuilderState::from_macro(&saved, false);
    assert!(!restored.host_mode);
    assert!(restored.subtitle_label().contains("Onboard Mode"));
}

#[test]
fn keyboard_parity_covers_9_effects_layouts_m_banks_and_game_mode_picker() {
    assert_eq!(ExtendedLightingEffectChoice::ALL.len(), 9);
    assert_eq!(LightingZoneTarget::ALL.len(), 5);
    assert_eq!(InactivityDimTimeout::ALL.len(), 5);
    assert_eq!(InactivityDimTimeout::Off.secs(), None);
    assert_eq!(InactivityDimTimeout::Min1.secs(), Some(60));
    assert_eq!(InactivityDimTimeout::Min5.secs(), Some(300));
    assert_eq!(InactivityDimTimeout::Min15.secs(), Some(900));
    assert_eq!(InactivityDimTimeout::Min30.secs(), Some(1_800));
    assert_eq!(
        wave_direction_label(WaveDirection::LeftToRight),
        "Left → Right"
    );

    let mut kb = KeyboardParityState::default();
    assert_eq!(kb.color_label(), "Color: Sky Blue");
    assert_eq!(kb.star_color_label(), "Star: White");
    assert!(!kb.color_label().contains('#'));
    assert!(!kb.star_color_label().contains('#'));
    assert_eq!(kb.preview_badge_label(), "Wave · 75%");
    assert!(matches!(
        kb.domain_effect(),
        ExtendedLightingEffect::Wave { .. }
    ));

    kb.effect = ExtendedLightingEffectChoice::AudioVisualizer;
    assert!(kb.effect.is_ram_only());
    assert_eq!(
        kb.preview_badge_label(),
        "Audio Visualizer · 75% · RAM-only"
    );
    assert!(kb.effect_subtitle().contains("RAM-only"));

    kb.effect = ExtendedLightingEffectChoice::Off;
    assert_eq!(kb.preview_badge_label(), "Off");

    kb.set_brightness(140);
    assert_eq!(kb.brightness, 100);

    assert_eq!(key_legend_for_layout(KeyboardLayout::Ansi, 0x1A), "W");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Azerty, 0x1A), "Z");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Azerty, 0x14), "A");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Azerty, 0x04), "Q");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Azerty, 0x1D), "W");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Qwertz, 0x1C), "Z");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Qwertz, 0x1D), "Y");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Ansi, 0xE6), "RAlt");
    assert_eq!(key_legend_for_layout(KeyboardLayout::Iso, 0xE6), "AltGr");
    assert_eq!(
        key_legend_for_layout(KeyboardLayout::Azerty, 0x28),
        "Enter ↵"
    );
    assert!(!is_iso_enter(KeyboardLayout::Ansi));
    assert!(is_iso_enter(KeyboardLayout::Iso));
    assert!(is_iso_enter(KeyboardLayout::Azerty));
    assert!(is_iso_enter(KeyboardLayout::Qwertz));

    assert!(matches!(
        kb.set_m_bank(KeyboardMBank::M2),
        Err(DomainError::UnsupportedFeature(_))
    ));
    kb.supports_m_keys = true;
    kb.set_m_bank(KeyboardMBank::M3).unwrap();
    assert!(kb.mode_cue_line("F1").contains("Bank M3"));

    kb.interaction_mode = KeyboardInteractionMode::CustomGameModePicker;
    assert!(kb.toggle_game_mode_key(0xE3).unwrap());
    assert_ne!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert!(kb.toggle_game_mode_key(0x39).unwrap());
    assert!(kb.toggle_game_mode_key(0x00).is_err());
    assert_eq!(kb.blocked_key_count(), 2);
    let chips = kb.game_mode_chips();
    assert_eq!(chips[0].label, "WIN");
    assert_eq!(chips[1].label, "CAPS");
    assert!(kb.mode_cue_line("F1").contains("2 keys blocked"));

    kb.remove_game_mode_key(0xE3).unwrap();
    assert_eq!(kb.blocked_key_count(), 1);
    assert_eq!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);

    kb.enable_all_game_mode_keys();
    assert_eq!(kb.blocked_key_count(), 0);
}

#[test]
fn mic_dsp_panel_supports_presets_clamping_and_local_bridge_export() {
    assert_eq!(MicDspPreset::ALL.len(), 5);
    assert_eq!(AudioBridgeTarget::ALL.len(), 3);

    let mut panel = MicDspPanelState::default();
    assert!(!panel.expanded);
    assert_eq!(panel.selected_preset, Some(MicDspPreset::Broadcaster));
    assert_eq!(panel.export_status_label(), "Local file · 0 kernel drivers");
    assert_eq!(
        panel.collapsed_summary(),
        "Preset: Broadcaster · Gain +2 dB · Gate -42 dB · Local Bridge Ready"
    );

    panel.set_mic_gain_db(4);
    assert_eq!(panel.selected_preset, None);
    assert_eq!(
        panel.collapsed_summary(),
        "Preset: Custom · Gain +4 dB · Gate -42 dB · Local Bridge Ready"
    );

    panel.set_mic_gain_db(40);
    assert_eq!(panel.preset.mic_gain_db, 12);
    assert_eq!(panel.mic_gain_label(), "+12 dB");
    panel.set_high_pass_hz(500);
    assert_eq!(panel.preset.high_pass_hz, 250);
    panel.set_noise_gate_db(-120);
    assert_eq!(panel.preset.noise_gate_db, -80);
    panel.set_compressor_ratio(99);
    assert_eq!(panel.preset.compressor_ratio, 10);
    assert_eq!(panel.compressor_label(), "10:1");
    panel.set_de_esser_level(150);
    assert_eq!(panel.preset.de_esser_level, 100);
    assert_eq!(panel.de_esser_label(), "100%");

    panel.select_preset(MicDspPreset::FpsFootsteps);
    assert_eq!(panel.selected_preset, Some(MicDspPreset::FpsFootsteps));
    panel.set_bridge_target(AudioBridgeTarget::EqualizerApo);
    panel.mark_exported(AudioBridgeTarget::EqualizerApo.default_filename());
    assert_eq!(panel.export_status_label(), "Exported · libreghub_dsp.txt");
    assert!(panel.collapsed_summary().contains("Local Bridge Exported"));

    panel.set_bridge_target(AudioBridgeTarget::PipeWire);
    assert_eq!(panel.export_status_label(), "Local file · 0 kernel drivers");
}

#[test]
fn automation_osd_rule_editor_and_expanded_import_modal_enforce_clean_copy() {
    let theme = dark_theme();
    let rule = AppProfileRule::for_software_profile(
        "cs2",
        "C:\\Games\\cs2.exe",
        "Counter-Strike 2",
        "*",
        "fps-comp",
        true,
    )
    .unwrap()
    .with_per_key_theme("WASD Mint")
    .unwrap()
    .with_eq_preset(HeadsetEqPreset::FpsFootsteps)
    .with_game_mode(true);

    let cfg = AutoSwitchConfig {
        enabled: true,
        restore_default_on_exit: true,
        rules: vec![rule.clone()],
    };
    let mut auto_view =
        AutoSwitchViewState::from_config(&cfg, Some("cs2.exe"), Some("cs2"), false, &theme)
            .with_osd_enabled(true);
    assert!(auto_view.osd_enabled);
    assert!(!auto_view.toggle_osd());
    assert!(auto_view.rules[0].summary_label.contains("WASD Mint"));
    assert!(auto_view.rules[0].summary_label.contains("FPS EQ"));

    let mut editor = FullPayloadRuleEditorState::from_rule(&rule);
    assert_eq!(
        editor.payload_summary(Some("FPS Competitive")),
        "FPS Competitive · WASD Mint · FPS EQ · Game Mode"
    );
    editor.target_game_mode = false;
    assert_eq!(
        editor.payload_summary(Some("FPS Competitive")),
        "FPS Competitive · WASD Mint · FPS EQ"
    );
    let rebuilt = editor.build_rule().unwrap();
    assert_eq!(rebuilt.process_name, "cs2.exe");
    assert_eq!(
        rebuilt.target_eq_preset,
        Some(HeadsetEqPreset::FpsFootsteps)
    );

    let full = FullImportReport {
        report: ImportReport {
            source_label: "settings.db".into(),
            source_bytes: 4096,
            profiles: vec![ImportedProfile {
                device_id: "g-pro-x".into(),
                device_name: "G PRO X".into(),
                device_kind: Some(DeviceKind::Mouse),
                source_model_id: None,
                profile: OnboardProfile {
                    slot: 0,
                    name: "FPS".into(),
                    enabled: true,
                    dpi: Some(
                        DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap(),
                    ),
                    polling_rate: Some(PollingRate::Hz1000),
                    lighting: Vec::new(),
                    button_mappings: Vec::new(),
                    macros: Vec::new(),
                },
            }],
            warnings: Vec::new(),
            skipped_count: 0,
            wal_detected: true,
        },
        macros: vec![SoftwareMacro::new(
            "m1",
            "Rapid Ping",
            MacroPlaybackMode::NoRepeat,
            vec![MacroStep::DelayMs(25)],
            0,
        )
        .unwrap()],
        per_key_layouts: vec![ImportedPerKeyLayout {
            device_id: Some("g915-x".into()),
            theme: CustomPerKeyTheme::new(
                "WASD Mint".to_string(),
                vec![KeyLedColor::new(0x1A, RgbColor::new(86, 230, 165)).unwrap()],
            )
            .unwrap(),
        }],
        headset_eqs: vec![ImportedHeadsetEq {
            device_id: Some("g-pro-x-headset".into()),
            name: "FPS Voice".into(),
            eq: Some(
                HeadsetEqConfig::new(
                    HeadsetEqInfo::new(5, -12, 12, vec![64, 250, 1000, 4000, 12000]).unwrap(),
                    vec![0, 0, 1, 3, 2],
                )
                .unwrap(),
            ),
            acoustic_dsp: Some(AcousticDspPreset::broadcaster()),
        }],
        auto_switch_rules: vec![rule],
    };

    let mut modal = ExpandedImportModalState::from_full_report(&full, false, None);
    assert_eq!(ImportAssetCategory::ALL.len(), 6);
    assert_eq!(modal.profile_count, 1);
    assert_eq!(modal.macro_count, 1);
    assert_eq!(modal.per_key_rgb_count, 1);
    assert_eq!(modal.headset_eq_count, 1);
    assert_eq!(modal.app_rule_count, 1);
    assert_eq!(modal.selected_count(), 5);
    assert_eq!(modal.cta_label(), "Import 5 Selected Items");
    assert!(modal.can_import());

    modal.select_category(ImportAssetCategory::Macros);
    assert_eq!(modal.visible_items().len(), 1);
    modal.set_visible_selected(false).unwrap();
    assert_eq!(modal.selected_count(), 4);

    modal.select_category(ImportAssetCategory::All);
    for item in &modal.items {
        let combined = format!("{} {} {}", item.title, item.summary, item.device_label);
        assert!(!combined.contains("0x"));
        assert!(!combined.contains("V2"));
        assert!(!combined.contains("Phase 2"));
    }
    assert!(!modal.footer_message().contains("V2"));

    let mut locked =
        ExpandedImportModalState::from_full_report(&full, true, Some("Safety lock".into()));
    assert!(!locked.can_import());
    assert!(matches!(
        locked.toggle_item(0),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn keyboard_lighting_speed_clamps_upper_and_lower_bounds() {
    let mut kb = KeyboardParityState::default();
    kb.set_speed_ms(65_535);
    assert_eq!(kb.speed_ms, ExtendedLightingEffect::MAX_PERIOD_MS);
    kb.set_speed_ms(0);
    assert_eq!(kb.speed_ms, ExtendedLightingEffect::MIN_PERIOD_MS);

    let color = RgbColor::new(255, 255, 255);
    for choice in [
        ExtendedLightingEffectChoice::Breathing,
        ExtendedLightingEffectChoice::Cycle,
        ExtendedLightingEffectChoice::Wave,
        ExtendedLightingEffectChoice::Starlight,
        ExtendedLightingEffectChoice::Ripple,
    ] {
        let too_fast = choice.to_domain(color, color, WaveDirection::LeftToRight, 0);
        assert!(too_fast.validate().is_ok());

        let too_slow = choice.to_domain(color, color, WaveDirection::LeftToRight, 65_535);
        assert!(too_slow.validate().is_ok());
        match too_slow {
            ExtendedLightingEffect::Breathing { period_ms, .. }
            | ExtendedLightingEffect::ColorCycle { period_ms } => {
                assert_eq!(period_ms, 60_000);
            }
            ExtendedLightingEffect::Wave { speed_ms, .. }
            | ExtendedLightingEffect::Starlight { speed_ms, .. }
            | ExtendedLightingEffect::Ripple { speed_ms, .. } => {
                assert_eq!(speed_ms, 60_000);
            }
            _ => unreachable!("timed effect expected"),
        }
    }
}

#[test]
fn game_mode_toggle_unblocks_mask_backed_keys_and_avoids_win_drift() {
    let mut kb = KeyboardParityState {
        game_mode: GameModeConfig::from_mask(GAME_MODE_CAPS_LOCK).unwrap(),
        ..Default::default()
    };
    assert!(!kb.toggle_game_mode_key(0x39).unwrap());
    assert_eq!(kb.game_mode.disabled_mask() & GAME_MODE_CAPS_LOCK, 0);
    assert_eq!(kb.blocked_key_count(), 0);

    kb.game_mode = GameModeConfig::from_mask(GAME_MODE_WINDOWS).unwrap();
    assert_eq!(kb.game_mode_chips().len(), 1);
    assert_eq!(kb.game_mode_chips()[0].usage, 0xE3);
    assert!(!kb.toggle_game_mode_key(0xE3).unwrap());
    assert_eq!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert_eq!(kb.blocked_key_count(), 0);

    kb.game_mode = GameModeConfig::windows_key_locked();
    assert_eq!(kb.game_mode_chips().len(), 2);
    assert!(!kb.toggle_game_mode_key(0xE3).unwrap());
    assert_ne!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert_eq!(kb.game_mode.disabled_usages(), &[0xE7]);
    assert_eq!(kb.game_mode_chips().len(), 1);
    assert_eq!(kb.game_mode_chips()[0].usage, 0xE7);

    kb.remove_game_mode_key(0xE7).unwrap();
    assert_eq!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert_eq!(kb.blocked_key_count(), 0);

    kb.game_mode = GameModeConfig::windows_key_locked();
    kb.remove_game_mode_key(0xE3).unwrap();
    assert_ne!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert_eq!(kb.game_mode_chips().len(), 1);
    assert_eq!(kb.game_mode_chips()[0].usage, 0xE7);

    kb.game_mode = GameModeConfig::windows_key_locked();
    assert!(!kb.toggle_game_mode_key(0xE3).unwrap());
    assert!(kb.toggle_game_mode_key(0xE3).unwrap());
    assert_ne!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert!(kb.game_mode.disabled_usages().contains(&0xE3));
    assert!(kb.game_mode.disabled_usages().contains(&0xE7));
    assert_eq!(kb.game_mode_chips().len(), 2);

    kb.game_mode = GameModeConfig::off();
    assert!(kb.toggle_game_mode_key(0xE3).unwrap());
    assert!(kb.toggle_game_mode_key(0xE7).unwrap());
    assert_ne!(kb.game_mode.disabled_mask() & GAME_MODE_WINDOWS, 0);
    assert!(kb.game_mode.disabled_usages().contains(&0xE3));
    assert!(kb.game_mode.disabled_usages().contains(&0xE7));
    assert_eq!(kb.game_mode_chips().len(), 2);
}

#[test]
fn dpi_stage_editor_validates_and_normalizes_stage_indices() {
    let empty = DpiConfig {
        active_stage: 0,
        stages: Vec::new(),
    };
    assert!(DpiStageEditorState::new(empty, 32_000, None).is_err());

    let duplicate = DpiConfig {
        active_stage: 1,
        stages: vec![
            DpiStage::symmetric(1, 800).unwrap(),
            DpiStage::symmetric(1, 1600).unwrap(),
        ],
    };
    assert!(DpiStageEditorState::new(duplicate, 32_000, None).is_err());

    let bad_active = DpiConfig {
        active_stage: 4,
        stages: vec![DpiStage::symmetric(1, 800).unwrap()],
    };
    assert!(DpiStageEditorState::new(bad_active, 32_000, None).is_err());

    let bad_stage = DpiConfig {
        active_stage: 0,
        stages: vec![DpiStage {
            index: 0,
            x: 10,
            y: 800,
        }],
    };
    assert!(DpiStageEditorState::new(bad_stage, 32_000, None).is_err());

    let non_contiguous = DpiConfig::new(
        2,
        vec![
            DpiStage::symmetric(1, 800).unwrap(),
            DpiStage::symmetric(2, 1600).unwrap(),
        ],
    )
    .unwrap();
    let mut editor = DpiStageEditorState::new(non_contiguous, 32_000, Some(1)).unwrap();
    assert_eq!(
        editor
            .config
            .stages
            .iter()
            .map(|s| s.index)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(editor.selected_stage, 1);
    assert_eq!(editor.default_stage, 1);
    assert_eq!(editor.config.active_stage, 1);
    assert_eq!(editor.dpi_shift_stage, Some(0));

    let added = editor.add_stage(3200).unwrap();
    assert_eq!(added, 2);
    assert_eq!(
        editor
            .config
            .stages
            .iter()
            .map(|s| s.index)
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );

    editor.remove_selected_stage().unwrap();
    assert_eq!(
        editor
            .config
            .stages
            .iter()
            .map(|s| s.index)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(editor.selected_stage, 1);
    assert_eq!(editor.default_stage, 1);
    assert_eq!(editor.dpi_shift_stage, Some(0));
}

#[test]
fn full_payload_rule_editor_preserves_legacy_targets_and_trims_blank_theme() {
    let lighting = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(0, 180, 255),
        },
        80,
    )
    .unwrap();
    let dpi = DpiStage::symmetric(0, 1600).unwrap();
    let rule = AppProfileRule::new(
        "legacy-cs2",
        "cs2.exe",
        "Counter-Strike 2",
        "g-pro-x",
        Some(2),
        Some(dpi),
        Some(PollingRate::Hz1000),
        Some(lighting),
        true,
    )
    .unwrap()
    .with_per_key_theme("WASD Mint")
    .unwrap()
    .with_eq_preset(HeadsetEqPreset::FpsFootsteps)
    .with_game_mode(true);

    let mut editor = FullPayloadRuleEditorState::from_rule(&rule);
    editor.target_per_key_theme = Some("   ".to_string());
    let rebuilt = editor.build_rule().unwrap();
    assert_eq!(rebuilt.target_slot, Some(2));
    assert_eq!(rebuilt.target_dpi, Some(dpi));
    assert_eq!(rebuilt.target_polling_rate, Some(PollingRate::Hz1000));
    assert_eq!(rebuilt.target_lighting, Some(lighting));
    assert_eq!(rebuilt.target_per_key_theme, None);
    assert_eq!(
        rebuilt.target_eq_preset,
        Some(HeadsetEqPreset::FpsFootsteps)
    );
    assert_eq!(rebuilt.target_game_mode, Some(true));

    editor.target_per_key_theme = Some("  Ice Blue  ".to_string());
    let rebuilt_trimmed = editor.build_rule().unwrap();
    assert_eq!(
        rebuilt_trimmed.target_per_key_theme.as_deref(),
        Some("Ice Blue")
    );
}
