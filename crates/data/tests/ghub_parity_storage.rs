//! Integration tests for software profile storage, audio bridge export, auto-switch extensions,
//! and full-fidelity G HUB settings import.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use data::{
    default_audio_bridge_dir, default_software_profiles_path, deserialize_auto_switch_config,
    deserialize_software_profiles, import_settings_json, import_settings_json_full, parse_json,
    serialize_auto_switch_config, serialize_software_profiles, AudioBridgeExporter,
    AudioBridgeTarget, FileSoftwareProfileStore, InMemorySoftwareProfileStore,
};
use domain::{
    AcousticDspPreset, AppProfileRule, AssignmentAction, AssignmentBinding, AutoSwitchConfig,
    DomainError, DpiConfig, DpiStage, ExtendedLightingEffect, FnInversionState, GameModeConfig,
    HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset, KeyboardLayout, MacroPlaybackMode, MacroStep,
    PollingRate, RgbColor, SmartShiftConfig, SmartShiftMode, SoftwareMacro, SoftwareProfile,
    SoftwareProfileStore, WaveDirection, ZoneLightingConfig,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("libreghub-parity-{label}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn rich_software_profile(id: &str, device_id: &str) -> SoftwareProfile {
    let mut profile = SoftwareProfile::new(id, device_id, "Tournament FPS").unwrap();
    profile.is_persistent_default = true;
    profile.dpi = Some(
        DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).unwrap(),
                DpiStage::new(1, 800, 800).unwrap(),
                DpiStage::new(2, 1600, 1200).unwrap(),
            ],
        )
        .unwrap(),
    );
    profile.dpi_shift_stage = Some(0);
    profile.angle_snapping = Some(false);
    profile.smart_shift = Some(SmartShiftConfig::new(SmartShiftMode::FreeSpin, 42).unwrap());
    profile.polling_rate = Some(PollingRate::Hz8000);
    profile.lighting_zones = vec![
        ZoneLightingConfig::new(0, ExtendedLightingEffect::Off, 0, None).unwrap(),
        ZoneLightingConfig::new(
            1,
            ExtendedLightingEffect::Static {
                color: RgbColor::new(10, 20, 30),
            },
            70,
            Some(60),
        )
        .unwrap(),
        ZoneLightingConfig::new(
            2,
            ExtendedLightingEffect::Breathing {
                color: RgbColor::new(0, 184, 252),
                period_ms: 1500,
            },
            80,
            None,
        )
        .unwrap(),
        ZoneLightingConfig::new(
            3,
            ExtendedLightingEffect::ColorCycle { period_ms: 3000 },
            90,
            None,
        )
        .unwrap(),
        ZoneLightingConfig::new(
            4,
            ExtendedLightingEffect::Wave {
                direction: WaveDirection::RadialOut,
                speed_ms: 1200,
            },
            100,
            None,
        )
        .unwrap(),
        ZoneLightingConfig::new(
            5,
            ExtendedLightingEffect::Starlight {
                color: RgbColor::new(255, 255, 255),
                sky_color: RgbColor::new(5, 8, 22),
                speed_ms: 2500,
            },
            60,
            None,
        )
        .unwrap(),
        ZoneLightingConfig::new(
            6,
            ExtendedLightingEffect::Ripple {
                color: RgbColor::new(52, 211, 153),
                speed_ms: 900,
            },
            85,
            None,
        )
        .unwrap(),
        ZoneLightingConfig::new(7, ExtendedLightingEffect::ScreenSampler, 100, None).unwrap(),
        ZoneLightingConfig::new(8, ExtendedLightingEffect::AudioVisualizer, 100, None).unwrap(),
    ];
    profile.per_key_theme = Some("Esports Cyan".into());
    profile.keyboard_layout = KeyboardLayout::Azerty;
    profile.game_mode = Some(GameModeConfig::windows_key_locked());
    profile.fn_inversion = Some(FnInversionState::multi_host(0, true, false, 0x03));
    profile.headset_eq = Some(HeadsetEqConfig::flat(
        HeadsetEqInfo::new(5, -12, 12, vec![60, 250, 1000, 4000, 12000]).unwrap(),
    ));
    profile.acoustic_dsp = Some(AcousticDspPreset::broadcaster());
    profile.primary_assignments = vec![
        AssignmentBinding::new(0x0050, AssignmentAction::Default).unwrap(),
        AssignmentBinding::new(0x0051, AssignmentAction::Disabled).unwrap(),
        AssignmentBinding::new(
            0x0052,
            AssignmentAction::Keystroke {
                modifiers: 0x01,
                usage: 0x06,
            },
        )
        .unwrap(),
        AssignmentBinding::new(0x0053, AssignmentAction::MouseButton(4)).unwrap(),
        AssignmentBinding::new(0x0056, AssignmentAction::MacroRef("m-seq".into())).unwrap(),
        AssignmentBinding::new(0x0057, AssignmentAction::DpiShift).unwrap(),
        AssignmentBinding::new(0x00C4, AssignmentAction::GShift).unwrap(),
        AssignmentBinding::new(0x0058, AssignmentAction::MediaControl(0x00CD)).unwrap(),
        AssignmentBinding::new(
            0x0059,
            AssignmentAction::SystemCommand("volume_mute".into()),
        )
        .unwrap(),
        AssignmentBinding::new(0x005A, AssignmentAction::TextSnippet("gg wp".into())).unwrap(),
        AssignmentBinding::new(
            0x005B,
            AssignmentAction::LaunchApp {
                path: "notepad.exe".into(),
                args: vec!["--safe".into()],
            },
        )
        .unwrap(),
    ];
    profile.gshift_assignments =
        vec![AssignmentBinding::new(0x0053, AssignmentAction::MediaControl(0x00E2)).unwrap()];
    profile.software_macros = vec![
        SoftwareMacro::new(
            "m-one",
            "One Shot",
            MacroPlaybackMode::NoRepeat,
            vec![MacroStep::KeyDown(0x04), MacroStep::KeyUp(0x04)],
            0,
        )
        .unwrap(),
        SoftwareMacro::new(
            "m-hold",
            "Hold Fire",
            MacroPlaybackMode::RepeatWhileHolding,
            vec![MacroStep::MouseDown(1), MacroStep::MouseUp(1)],
            25,
        )
        .unwrap(),
        SoftwareMacro::new(
            "m-toggle",
            "Auto Run",
            MacroPlaybackMode::Toggle,
            vec![
                MacroStep::ConsumerDown(0x00E9),
                MacroStep::ConsumerUp(0x00E9),
            ],
            50,
        )
        .unwrap(),
        SoftwareMacro::new(
            "m-seq",
            "Sequence",
            MacroPlaybackMode::Sequence {
                press: vec![MacroStep::MouseDown(2)],
                while_held: vec![MacroStep::DelayMs(15)],
                release: vec![MacroStep::MouseUp(2)],
            },
            Vec::new(),
            0,
        )
        .unwrap(),
    ];
    profile
}

#[test]
fn software_profile_json_and_file_store_roundtrip_and_enforce_safety() {
    let dir = unique_temp_dir("sw-store");
    let store_path = dir.join("nested").join("software_profiles.json");
    let mut store = FileSoftwareProfileStore::new(&store_path);

    assert!(store.load_profiles().unwrap().is_empty());

    let p1 = rich_software_profile("fps-1", "g-pro-x-lightspeed");
    let mut p2 = SoftwareProfile::new("work-1", "g-pro-x-lightspeed", "Work").unwrap();
    p2.is_persistent_default = true;
    p2.keyboard_layout = KeyboardLayout::Qwertz;

    store.upsert_profile(p1.clone()).unwrap();
    assert_eq!(store.find_profile("fps-1").unwrap(), Some(p1.clone()));

    store.upsert_profile(p2.clone()).unwrap();
    let all = store.load_profiles().unwrap();
    assert_eq!(all.len(), 2);
    assert!(!all[0].is_persistent_default);
    assert!(all[1].is_persistent_default);

    let encoded = serialize_software_profiles(&all);
    let decoded = deserialize_software_profiles(&encoded).unwrap();
    assert_eq!(decoded, all);

    assert!(store.remove_profile("fps-1").unwrap());
    assert!(!store.remove_profile("missing").unwrap());
    assert_eq!(store.load_profiles().unwrap().len(), 1);

    let mut traversal = FileSoftwareProfileStore::new(dir.join("..").join("escape.json"));
    assert!(matches!(
        traversal.load_profiles(),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        traversal.save_profiles(&all),
        Err(DomainError::Validation(_))
    ));

    let bad_schema = r#"{"schema_version": 99, "profiles": []}"#;
    assert!(deserialize_software_profiles(bad_schema).is_err());

    let dup_ids = serialize_software_profiles(&[p1.clone(), p1]);
    assert!(matches!(
        deserialize_software_profiles(&dup_ids),
        Err(DomainError::Validation(_))
    ));

    assert!(default_software_profiles_path().ends_with("software_profiles.json"));
    assert!(default_audio_bridge_dir().ends_with("audio-bridge"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn in_memory_software_profile_store_handles_failure_injection_and_duplicates() {
    let mut store = InMemorySoftwareProfileStore::new();
    let p = rich_software_profile("p1", "g-pro-x-lightspeed");
    store.fail_next_save_with("disk full");
    assert!(matches!(
        store.upsert_profile(p.clone()),
        Err(DomainError::Storage(_))
    ));
    assert!(store.current_profiles().is_empty());

    store.upsert_profile(p.clone()).unwrap();
    assert_eq!(store.current_profiles().len(), 1);
    assert!(matches!(
        store.save_profiles(&[p.clone(), p]),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn auto_switch_json_roundtrips_parity_extensions_and_legacy_payloads() {
    let mut cfg = AutoSwitchConfig::default();
    let rule = AppProfileRule::new("cs2", "cs2.exe", "CS2", "*", None, None, None, None, true)
        .unwrap_err();
    assert!(matches!(rule, DomainError::Validation(_)));

    let extended = AppProfileRule::new(
        "cs2",
        "cs2.exe",
        "CS2",
        "g-pro-x-lightspeed",
        Some(1),
        None,
        Some(PollingRate::Hz4000),
        None,
        true,
    )
    .unwrap()
    .with_software_profile_id("fps-1")
    .unwrap()
    .with_per_key_theme("Esports Cyan")
    .unwrap()
    .with_eq_preset(HeadsetEqPreset::FpsFootsteps)
    .with_game_mode(true);
    cfg.upsert_rule(extended.clone()).unwrap();

    let encoded = serialize_auto_switch_config(&cfg);
    assert!(encoded.contains("target_software_profile_id"));
    assert!(encoded.contains("target_per_key_theme"));
    assert!(encoded.contains("fps_footsteps"));
    assert!(encoded.contains("target_game_mode"));
    let decoded = deserialize_auto_switch_config(&encoded).unwrap();
    assert_eq!(decoded, cfg);

    let legacy = r#"{
      "enabled": true,
      "restore_default_on_exit": true,
      "rules": [{
        "id": "legacy",
        "process_name": "cs2.exe",
        "display_name": "CS2",
        "device_id": "*",
        "target_slot": 0,
        "target_dpi": null,
        "target_polling_rate_hz": null,
        "target_lighting": null,
        "enabled": true
      }]
    }"#;
    let parsed_legacy = deserialize_auto_switch_config(legacy).unwrap();
    assert_eq!(parsed_legacy.rules.len(), 1);
    assert!(parsed_legacy.rules[0].target_software_profile_id.is_none());
    assert!(parsed_legacy.rules[0].target_per_key_theme.is_none());
    assert!(parsed_legacy.rules[0].target_eq_preset.is_none());
    assert!(parsed_legacy.rules[0].target_game_mode.is_none());
}

#[test]
fn audio_bridge_exporter_renders_and_writes_all_targets_atomically() {
    let dir = unique_temp_dir("audio-bridge");
    for preset in AcousticDspPreset::builtins() {
        let apo = AudioBridgeExporter::render_equalizer_apo(&preset).unwrap();
        assert!(apo.contains("Preamp:"));
        assert!(apo.contains("GraphicEQ:"));
        if preset.high_pass_hz > 0 {
            assert!(apo.contains("Filter 1: ON HP Fc"));
        }

        let pw = AudioBridgeExporter::render_pipewire_filter_chain(&preset).unwrap();
        assert!(pw.contains("libpipewire-module-filter-chain"));
        assert!(pw.contains("bq_peaking"));

        let au = AudioBridgeExporter::render_coreaudio_au_json(&preset).unwrap();
        let parsed = parse_json(&au).unwrap();
        assert_eq!(
            parsed.get("format").and_then(|v| v.as_str()),
            Some("libreghub-coreaudio-au")
        );
        assert_eq!(
            parsed
                .get("bands")
                .and_then(|v| v.as_array())
                .map(|a| a.len()),
            Some(10)
        );
    }

    let preset = AcousticDspPreset::broadcaster();
    for target in [
        AudioBridgeTarget::EqualizerApo,
        AudioBridgeTarget::PipeWire,
        AudioBridgeTarget::CoreAudioAu,
    ] {
        let written = AudioBridgeExporter::export_to_dir(&preset, &dir, target).unwrap();
        assert!(written.is_file());
        assert!(!fs::read_to_string(&written).unwrap().is_empty());
    }

    assert!(AudioBridgeExporter::export_to_dir(
        &preset,
        &dir.join("..").join("bad"),
        AudioBridgeTarget::EqualizerApo
    )
    .is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ghub_full_importer_extracts_macros_per_key_eq_and_auto_switch_rules() {
    let json = r##"{
      "applications": {
        "applications": [
          {
            "applicationId": "app-cs2",
            "name": "Counter-Strike 2",
            "applicationPath": "C:\\Games\\CS2\\cs2.exe"
          }
        ]
      },
      "profiles": [
        {
          "id": "p-cs2",
          "name": "CS2 Pro",
          "applicationId": "app-cs2",
          "deviceModel": "PRO X WIRELESS",
          "pointerSettings": {
            "reportRate": 1000,
            "dpiTable": {
              "activeDpi": 800,
              "levels": [400, 800]
            }
          }
        }
      ],
      "macros": [
        {
          "id": "mac-seq-1",
          "name": "Quick Scope",
          "type": "SEQUENCE",
          "sequence": {
            "press": [{ "type": "MOUSE_DOWN", "button": 2 }],
            "while_held": [{ "type": "DELAY_MS", "ms": 20 }],
            "release": [{ "type": "MOUSE_UP", "button": 2 }]
          }
        },
        {
          "id": "mac-toggle-1",
          "name": "Auto Sprint",
          "type": "TOGGLE",
          "repeatDelayMs": 50,
          "steps": [{ "type": "KEY_DOWN", "code": 225 }]
        }
      ],
      "keyLighting": [
        {
          "id": "kl-1",
          "name": "FPS WASD",
          "deviceModel": "G915 X TKL",
          "keys": [
            { "keyCode": 26, "color": "#00B8FC" },
            { "keyCode": 4, "color": "#00B8FC" },
            { "keyCode": 22, "color": "#00B8FC" },
            { "keyCode": 7, "color": "#00B8FC" }
          ]
        }
      ],
      "equalizer": [
        {
          "id": "eq-1",
          "name": "Footsteps",
          "deviceModel": "PRO X HEADSET",
          "gains": [-2, -1, 1, 4, 5],
          "frequencies": [125, 250, 1000, 4000, 8000]
        }
      ],
      "acoustic": [
        {
          "id": "ac-1",
          "name": "Streamer Mic",
          "deviceModel": "PRO X HEADSET",
          "micGainDb": 2,
          "highPassHz": 80,
          "noiseGateDb": -42,
          "compressorRatio": 4,
          "deEsserLevel": 30,
          "eqBandsDb": [-2, 1, 3, 2, -1, 0, 2, 3, 2, 1]
        }
      ]
    }"##;

    let legacy = import_settings_json(json).unwrap();
    assert_eq!(legacy.profiles.len(), 1);

    let full = import_settings_json_full(json).unwrap();
    assert_eq!(full.report, legacy);
    assert_eq!(full.macros.len(), 2);
    assert!(matches!(
        full.macros[0].playback_mode,
        MacroPlaybackMode::Sequence { .. }
    ));
    assert_eq!(full.macros[1].playback_mode, MacroPlaybackMode::Toggle);
    assert_eq!(full.per_key_layouts.len(), 1);
    assert_eq!(full.per_key_layouts[0].theme.len(), 4);
    assert_eq!(full.headset_eqs.len(), 2);
    assert!(full.headset_eqs[0].eq.is_some());
    assert!(full.headset_eqs[1].acoustic_dsp.is_some());
    assert_eq!(full.auto_switch_rules.len(), 1);
    assert_eq!(full.auto_switch_rules[0].process_name, "cs2.exe");
    assert_eq!(
        full.auto_switch_rules[0]
            .target_software_profile_id
            .as_deref(),
        Some("p-cs2")
    );
}

#[test]
fn ghub_full_importer_aligns_auto_switch_rules_after_non_object_profile() {
    let json = r#"{
      "applications": [
        { "applicationId": "app-cs2", "name": "CS2", "applicationPath": "C:\\Games\\cs2.exe" },
        { "applicationId": "app-val", "name": "Valorant", "applicationPath": "C:\\Games\\valorant.exe" }
      ],
      "profiles": [
        "corrupted-entry",
        { "id": "p-cs2", "name": "CS2", "applicationId": "app-cs2", "deviceModel": "PRO X WIRELESS" },
        null,
        { "id": "p-val", "name": "Val", "applicationId": "app-val", "deviceModel": "G915 X TKL" }
      ]
    }"#;

    let full = import_settings_json_full(json).unwrap();
    assert_eq!(full.report.profiles.len(), 2);
    assert_eq!(full.auto_switch_rules.len(), 2);
    assert_eq!(full.auto_switch_rules[0].id, "p-cs2");
    assert_eq!(full.auto_switch_rules[0].process_name, "cs2.exe");
    assert_eq!(
        full.auto_switch_rules[0].device_id,
        full.report.profiles[0].device_id
    );
    assert_eq!(full.auto_switch_rules[1].id, "p-val");
    assert_eq!(full.auto_switch_rules[1].process_name, "valorant.exe");
    assert_eq!(
        full.auto_switch_rules[1].device_id,
        full.report.profiles[1].device_id
    );
}

#[test]
fn ghub_full_importer_accepts_alternate_and_snake_case_eq_and_acoustic_keys() {
    let json = r#"{
      "equalizer": [
        {
          "id": "eq-gains-db",
          "name": "Snake Gains",
          "deviceModel": "PRO X HEADSET",
          "gains_db": [1, 2, 0, -1, -2]
        },
        {
          "id": "eq-bands",
          "name": "Bands Array",
          "deviceModel": "PRO X HEADSET",
          "bands": [0, 1, 2, 3, 4]
        }
      ],
      "acoustic": [
        {
          "id": "ac-mic-snake",
          "name": "Mic Snake",
          "mic_gain_db": 3
        },
        {
          "id": "ac-hp-camel",
          "name": "HP Camel",
          "highPassHz": 100
        },
        {
          "id": "ac-hp-snake",
          "name": "HP Snake",
          "high_pass_hz": 120
        },
        {
          "id": "ac-bands-camel",
          "name": "Bands Camel",
          "eqBandsDb": [1, 0, 0, 0, 0, 0, 0, 0, 0, -1]
        },
        {
          "id": "ac-bands-snake",
          "name": "Bands Snake",
          "eq_bands_db": [0, 1, 0, 0, 0, 0, 0, 0, 0, 2]
        }
      ]
    }"#;

    let full = import_settings_json_full(json).unwrap();
    let eq_names: Vec<&str> = full.headset_eqs.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        eq_names,
        vec![
            "Snake Gains",
            "Bands Array",
            "Mic Snake",
            "HP Camel",
            "HP Snake",
            "Bands Camel",
            "Bands Snake"
        ]
    );
    assert!(full.headset_eqs[0].eq.is_some());
    assert!(full.headset_eqs[1].eq.is_some());
    for entry in &full.headset_eqs[2..] {
        assert!(entry.acoustic_dsp.is_some());
    }
}

#[test]
fn software_profile_json_rejects_malformed_disabled_usages() {
    let json = r#"{
      "schema_version": 1,
      "profiles": [
        {
          "id": "gm-bad",
          "device_id": "g915-x-tkl",
          "name": "Bad Game Mode",
          "game_mode": {
            "disabled_mask": 1,
            "disabled_usages": "not-an-array"
          }
        }
      ]
    }"#;

    assert!(deserialize_software_profiles(json).is_err());
}

#[test]
fn software_macro_json_rejects_sequence_field_on_non_sequence_modes() {
    for mode in ["no_repeat", "repeat_while_holding", "toggle"] {
        let json = format!(
            r#"{{
              "schema_version": 1,
              "profiles": [
                {{
                  "id": "mac-bad",
                  "device_id": "g-pro-x-lightspeed",
                  "name": "Bad Macro",
                  "software_macros": [
                    {{
                      "id": "m1",
                      "name": "Invalid",
                      "playback_mode": "{mode}",
                      "steps": [],
                      "sequence": {{ "press": [], "while_held": [], "release": [] }}
                    }}
                  ]
                }}
              ]
            }}"#
        );
        assert!(
            deserialize_software_profiles(&json).is_err(),
            "expected error when 'sequence' is present on mode '{mode}'"
        );
    }
}

#[test]
fn ghub_full_importer_truncates_sequence_macro_across_combined_step_budget() {
    let press_steps = (0..600)
        .map(|_| r#"{"type":"DELAY_MS","ms":1}"#)
        .collect::<Vec<_>>()
        .join(",");
    let held_steps = (0..600)
        .map(|_| r#"{"type":"DELAY_MS","ms":2}"#)
        .collect::<Vec<_>>()
        .join(",");
    let release_steps = (0..100)
        .map(|_| r#"{"type":"DELAY_MS","ms":3}"#)
        .collect::<Vec<_>>()
        .join(",");
    let json = format!(
        r#"{{
          "macros": [
            {{
              "id": "mac-huge",
              "name": "Huge Sequence",
              "type": "SEQUENCE",
              "sequence": {{
                "press": [{press_steps}],
                "while_held": [{held_steps}],
                "release": [{release_steps}]
              }}
            }}
          ]
        }}"#
    );

    let full = import_settings_json_full(&json).unwrap();
    assert_eq!(full.macros.len(), 1);
    match &full.macros[0].playback_mode {
        MacroPlaybackMode::Sequence {
            press,
            while_held,
            release,
        } => {
            assert_eq!(press.len(), 600);
            assert_eq!(while_held.len(), SoftwareMacro::MAX_STEPS - 600);
            assert!(release.is_empty());
            assert_eq!(
                press.len() + while_held.len() + release.len(),
                SoftwareMacro::MAX_STEPS
            );
        }
        other => panic!("expected Sequence mode, got {other:?}"),
    }
}

#[test]
fn audio_bridge_pipewire_identifier_falls_back_to_preset_when_sanitized_empty() {
    let preset = AcousticDspPreset::new("!!!***", 0, 0, 0, 1, 0, [0; 10]).unwrap();
    let pw = AudioBridgeExporter::render_pipewire_filter_chain(&preset).unwrap();
    assert!(pw.contains("node.description = \"LibreGHub Preset\""));
    assert!(pw.contains("media.name = \"LibreGHub Preset\""));
}
