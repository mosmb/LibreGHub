//! Unit tests for G HUB parity pure domain models and conversions.

use domain::{
    estimate_battery_hours, AcousticDspPreset, AppProfileRule, AssignmentAction, AssignmentBinding,
    BatteryStatus, ButtonAction, ButtonMapping, ChargingState, DeviceKind, DomainError, DpiConfig,
    DpiStage, ExtendedLightingEffect, FnInversionState, GameModeConfig, HeadsetEqConfig,
    HeadsetEqInfo, HeadsetEqPreset, KeyboardLayout, LightingConfig, LightingEffect,
    MacroDefinition, MacroPlaybackMode, MacroStep, OnboardProfile, PollingRate, RgbColor,
    SmartShiftConfig, SmartShiftMode, SoftwareMacro, SoftwareProfile, WaveDirection,
    ZoneLightingConfig, STANDARD_EQ_FREQUENCIES_HZ,
};

#[test]
fn smart_shift_validates_threshold_and_parses_modes() {
    assert_eq!(
        SmartShiftMode::parse("ratchet").unwrap(),
        SmartShiftMode::Ratchet
    );
    assert_eq!(
        SmartShiftMode::parse("FREE-SPIN").unwrap(),
        SmartShiftMode::FreeSpin
    );
    assert_eq!(
        SmartShiftMode::parse("freespin").unwrap(),
        SmartShiftMode::FreeSpin
    );
    assert!(matches!(
        SmartShiftMode::parse("turbo"),
        Err(DomainError::Validation(_))
    ));

    let valid = SmartShiftConfig::new(SmartShiftMode::FreeSpin, 1).unwrap();
    assert_eq!(valid.auto_disengage_threshold, 1);
    assert_eq!(
        SmartShiftConfig::new(SmartShiftMode::Ratchet, 255)
            .unwrap()
            .auto_disengage_threshold,
        255
    );
    assert!(matches!(
        SmartShiftConfig::new(SmartShiftMode::Ratchet, 0),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn keyboard_layout_roundtrips_all_variants() {
    for layout in KeyboardLayout::ALL {
        assert_eq!(KeyboardLayout::parse(layout.as_str()).unwrap(), layout);
        assert_eq!(
            KeyboardLayout::parse(layout.display_name()).unwrap(),
            layout
        );
    }
    assert_eq!(KeyboardLayout::default(), KeyboardLayout::Ansi);
    assert!(matches!(
        KeyboardLayout::parse("dvorak"),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn extended_lighting_validates_bounds_and_converts_basic_effects() {
    let basic_cases = [
        ExtendedLightingEffect::Off,
        ExtendedLightingEffect::Static {
            color: RgbColor::new(10, 20, 30),
        },
        ExtendedLightingEffect::Breathing {
            color: RgbColor::new(0, 184, 252),
            period_ms: 1500,
        },
        ExtendedLightingEffect::ColorCycle { period_ms: 3000 },
    ];
    for eff in basic_cases {
        let zone = ZoneLightingConfig::new(0, eff, 80, Some(120)).unwrap();
        let basic = zone.to_basic_lighting().expect("basic convertible");
        let back = ZoneLightingConfig::from_basic_lighting(&basic);
        assert_eq!(back.zone_id, 0);
        assert_eq!(back.brightness, 80);
        assert_eq!(back.effect, eff);
        assert_eq!(back.inactivity_dim_secs, None);
    }

    let software_only = [
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::RadialOut,
            speed_ms: 1200,
        },
        ExtendedLightingEffect::Starlight {
            color: RgbColor::new(255, 255, 255),
            sky_color: RgbColor::new(5, 10, 30),
            speed_ms: 2000,
        },
        ExtendedLightingEffect::Ripple {
            color: RgbColor::new(52, 211, 153),
            speed_ms: 800,
        },
        ExtendedLightingEffect::ScreenSampler,
        ExtendedLightingEffect::AudioVisualizer,
    ];
    for eff in software_only {
        let zone = ZoneLightingConfig::new(1, eff, 100, None).unwrap();
        assert!(zone.to_basic_lighting().is_none());
    }

    assert!(ZoneLightingConfig::new(0, ExtendedLightingEffect::Off, 101, None).is_err());
    assert!(ZoneLightingConfig::new(0, ExtendedLightingEffect::Off, 50, Some(0)).is_err());
    assert!(ZoneLightingConfig::new(0, ExtendedLightingEffect::Off, 50, Some(3601)).is_err());
    assert!(ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed_ms: 50,
        },
        50,
        None,
    )
    .is_err());
}

#[test]
fn software_macro_supports_all_four_modes_and_onboard_conversion() {
    let single = SoftwareMacro::new(
        "m-single",
        "Quick Reload",
        MacroPlaybackMode::NoRepeat,
        vec![MacroStep::KeyDown(0x15), MacroStep::KeyUp(0x15)],
        0,
    )
    .unwrap();
    let hold = SoftwareMacro::new(
        "m-hold",
        "Rapid Fire",
        MacroPlaybackMode::RepeatWhileHolding,
        vec![MacroStep::MouseDown(1), MacroStep::MouseUp(1)],
        50,
    )
    .unwrap();
    let toggle = SoftwareMacro::new(
        "m-toggle",
        "Auto Sprint",
        MacroPlaybackMode::Toggle,
        vec![MacroStep::KeyDown(0xE1)],
        100,
    )
    .unwrap();
    let seq = SoftwareMacro::new(
        "m-seq",
        "ADS Combo",
        MacroPlaybackMode::Sequence {
            press: vec![MacroStep::MouseDown(2)],
            while_held: vec![MacroStep::DelayMs(20)],
            release: vec![MacroStep::MouseUp(2)],
        },
        Vec::new(),
        0,
    )
    .unwrap();

    for mac in [&single, &hold, &toggle, &seq] {
        mac.validate().unwrap();
        let onboard = mac.to_onboard_macro().unwrap();
        assert_eq!(onboard.id, mac.id);
    }
    assert_eq!(seq.to_onboard_macro().unwrap().steps.len(), 3);

    let too_many = vec![MacroStep::DelayMs(10); SoftwareMacro::MAX_STEPS + 1];
    assert!(matches!(
        SoftwareMacro::new("big", "Too Big", MacroPlaybackMode::NoRepeat, too_many, 0),
        Err(DomainError::Validation(_))
    ));
    assert!(SoftwareMacro::new("bad\nid", "Name", MacroPlaybackMode::NoRepeat, vec![], 0).is_err());
    assert!(SoftwareMacro::new(
        "ok",
        "Name",
        MacroPlaybackMode::Toggle,
        vec![],
        SoftwareMacro::MAX_REPEAT_DELAY_MS + 1,
    )
    .is_err());
}

#[test]
fn acoustic_dsp_presets_validate_and_project_to_headset_eq() {
    let builtins = AcousticDspPreset::builtins();
    assert_eq!(builtins.len(), 6);
    for preset in &builtins {
        preset.validate().unwrap();
        assert_eq!(AcousticDspPreset::from_name(&preset.name).unwrap(), *preset);
        let eq = preset.to_headset_eq_config();
        assert_eq!(eq.info.band_count, 10);
        assert_eq!(eq.info.frequencies_hz, STANDARD_EQ_FREQUENCIES_HZ);
        assert_eq!(eq.gains_db, preset.eq_bands_db.to_vec());
    }

    assert!(AcousticDspPreset::new("Bad\nName", 0, 80, -40, 2, 10, [0; 10]).is_err());
    assert!(AcousticDspPreset::new("BadGain", 13, 80, -40, 2, 10, [0; 10]).is_err());
    assert!(AcousticDspPreset::new("BadHpf", 0, 251, -40, 2, 10, [0; 10]).is_err());
    assert!(AcousticDspPreset::new("BadGate", 0, 80, -81, 2, 10, [0; 10]).is_err());
    assert!(AcousticDspPreset::new("BadComp", 0, 80, -40, 0, 10, [0; 10]).is_err());
    assert!(AcousticDspPreset::new("BadDeEss", 0, 80, -40, 2, 101, [0; 10]).is_err());
    assert!(
        AcousticDspPreset::new("BadEq", 0, 80, -40, 2, 10, [0, 0, 0, 0, 13, 0, 0, 0, 0, 0])
            .is_err()
    );
}

#[test]
fn software_profile_converts_bidirectionally_with_onboard_profile() {
    let mut profile =
        SoftwareProfile::new("pro-fps", "g-pro-x-lightspeed", "Competitive FPS").unwrap();
    profile.is_persistent_default = true;
    profile.dpi = Some(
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
    profile.dpi_shift_stage = Some(0);
    profile.angle_snapping = Some(false);
    profile.smart_shift = Some(SmartShiftConfig::new(SmartShiftMode::Ratchet, 25).unwrap());
    profile.polling_rate = Some(PollingRate::Hz4000);
    profile.lighting_zones = vec![
        ZoneLightingConfig::new(
            0,
            ExtendedLightingEffect::Static {
                color: RgbColor::new(56, 189, 248),
            },
            75,
            Some(300),
        )
        .unwrap(),
        ZoneLightingConfig::new(
            1,
            ExtendedLightingEffect::Wave {
                direction: WaveDirection::LeftToRight,
                speed_ms: 1000,
            },
            100,
            None,
        )
        .unwrap(),
    ];
    profile.per_key_theme = Some("Esports Cyan".into());
    profile.keyboard_layout = KeyboardLayout::Azerty;
    profile.game_mode = Some(GameModeConfig::windows_key_locked());
    profile.fn_inversion = Some(FnInversionState::simple(true));
    profile.headset_eq = Some(HeadsetEqConfig::flat(
        HeadsetEqInfo::new(5, -12, 12, vec![60, 250, 1000, 4000, 12000]).unwrap(),
    ));
    profile.acoustic_dsp = Some(AcousticDspPreset::broadcaster());
    profile.primary_assignments = vec![
        AssignmentBinding::new(0x0053, AssignmentAction::DpiShift).unwrap(),
        AssignmentBinding::new(
            0x0056,
            AssignmentAction::LaunchApp {
                path: "notepad.exe".into(),
                args: vec!["--new".into()],
            },
        )
        .unwrap(),
    ];
    profile.gshift_assignments =
        vec![AssignmentBinding::new(0x0053, AssignmentAction::TextSnippet("glhf".into())).unwrap()];
    profile.software_macros = vec![SoftwareMacro::new(
        "m1",
        "Jump Throw",
        MacroPlaybackMode::NoRepeat,
        vec![MacroStep::KeyDown(0x2C), MacroStep::KeyUp(0x2C)],
        0,
    )
    .unwrap()];

    profile.validate().unwrap();
    let onboard = profile.to_onboard_profile(2).unwrap();
    assert_eq!(onboard.slot, 2);
    assert_eq!(onboard.name, "Competitive FPS");
    assert_eq!(onboard.lighting.len(), 1);
    assert_eq!(onboard.button_mappings.len(), 1);
    assert_eq!(onboard.macros.len(), 1);

    let reimported =
        SoftwareProfile::from_onboard_profile("from-slot-2", "g-pro-x-lightspeed", &onboard)
            .unwrap();
    assert_eq!(reimported.dpi, profile.dpi);
    assert_eq!(reimported.polling_rate, profile.polling_rate);
    assert_eq!(reimported.software_macros.len(), 1);

    let mut bad_shift = profile.clone();
    bad_shift.dpi_shift_stage = Some(4);
    assert!(matches!(
        bad_shift.validate(),
        Err(DomainError::Validation(_))
    ));

    let onboard_src = OnboardProfile {
        slot: 0,
        name: "Default".into(),
        enabled: true,
        dpi: None,
        polling_rate: Some(PollingRate::Hz1000),
        lighting: vec![LightingConfig::new(0, LightingEffect::Off, 0).unwrap()],
        button_mappings: vec![ButtonMapping::new(0x0052, ButtonAction::DpiCycle, true)],
        macros: vec![MacroDefinition::new("m0".into(), "Ping".into(), vec![]).unwrap()],
    };
    let converted =
        SoftwareProfile::from_onboard_profile("slot-0", "g-pro-x-lightspeed", &onboard_src)
            .unwrap();
    assert_eq!(converted.primary_assignments.len(), 1);
    assert_eq!(converted.macros_count(), 1);
}

trait ProfileTestExt {
    fn macros_count(&self) -> usize;
}

impl ProfileTestExt for SoftwareProfile {
    fn macros_count(&self) -> usize {
        self.software_macros.len()
    }
}

#[test]
fn battery_estimator_scales_by_device_polling_rate_rgb_and_charging_state() {
    let mid = BatteryStatus::new(50, None, ChargingState::Discharging).unwrap();
    let mouse_1k =
        estimate_battery_hours(DeviceKind::Mouse, &mid, Some(PollingRate::Hz1000), false).unwrap();
    let mouse_8k =
        estimate_battery_hours(DeviceKind::Mouse, &mid, Some(PollingRate::Hz8000), false).unwrap();
    let mouse_rgb =
        estimate_battery_hours(DeviceKind::Mouse, &mid, Some(PollingRate::Hz1000), true).unwrap();

    assert!(mouse_1k.estimated_hours.unwrap() > mouse_8k.estimated_hours.unwrap());
    assert!(mouse_1k.estimated_hours.unwrap() > mouse_rgb.estimated_hours.unwrap());
    assert!(!mouse_1k.low_confidence);
    assert!(mouse_1k.label().ends_with(" h remaining"));

    let low = BatteryStatus::new(5, None, ChargingState::Discharging).unwrap();
    let low_est = estimate_battery_hours(DeviceKind::Keyboard, &low, None, true).unwrap();
    assert!(low_est.low_confidence);

    let zero = BatteryStatus::new(0, None, ChargingState::Discharging).unwrap();
    let zero_est = estimate_battery_hours(DeviceKind::Headset, &zero, None, false).unwrap();
    assert_eq!(zero_est.estimated_hours, Some(0));
    assert_eq!(zero_est.label(), "<1 h remaining");

    let charging = BatteryStatus::new(60, None, ChargingState::Charging).unwrap();
    let ch_est = estimate_battery_hours(DeviceKind::Mouse, &charging, None, false).unwrap();
    assert!(ch_est.charging);
    assert_eq!(ch_est.estimated_hours, None);
    assert_eq!(ch_est.label(), "Charging");

    let error = BatteryStatus::new(0, None, ChargingState::Error).unwrap();
    assert!(estimate_battery_hours(DeviceKind::Mouse, &error, None, false).is_none());
}

#[test]
fn app_profile_rule_accepts_parity_extension_actions_alone_and_validates() {
    let sw_only = AppProfileRule::new(
        "sw-only",
        "cs2.exe",
        "CS2",
        "*",
        Some(0),
        None,
        None,
        None,
        true,
    )
    .unwrap()
    .with_software_profile_id("pro-fps")
    .unwrap()
    .with_per_key_theme("Esports Cyan")
    .unwrap()
    .with_eq_preset(HeadsetEqPreset::FpsFootsteps)
    .with_game_mode(true);
    let mut cleared = sw_only.clone();
    cleared.target_slot = None;
    cleared.validate().unwrap();

    assert!(sw_only.clone().with_software_profile_id("../evil").is_err());
    assert!(sw_only.with_per_key_theme("bad\ntheme").is_err());
}

#[test]
fn software_profile_validate_rejects_mutated_out_of_range_dpi_stage() {
    let mut profile =
        SoftwareProfile::new("bad-dpi", "g-pro-x-lightspeed", "Bad DPI").unwrap();
    let mut dpi = DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap();
    dpi.stages[0].x = 0;
    profile.dpi = Some(dpi);

    assert!(matches!(
        profile.validate(),
        Err(DomainError::Validation(_))
    ));
}
