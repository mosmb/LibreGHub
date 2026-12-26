//! Integration tests for auto-switch domain rules, JSON codecs, and stores.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use data::{
    deserialize_auto_switch_config, serialize_auto_switch_config, FileAutoSwitchStore,
    InMemoryAutoSwitchStore,
};
use domain::{
    normalize_process_name, AppProfileRule, AutoSwitchConfig, AutoSwitchStore, DomainError,
    DpiStage, LightingConfig, LightingEffect, PollingRate, RgbColor,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("libreghub-autoswitch-{label}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn cs2_rule() -> AppProfileRule {
    AppProfileRule::new(
        "cs2-comp",
        r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\CS2.EXE",
        "Counter-Strike 2",
        "g-pro-x-lightspeed",
        Some(1),
        Some(DpiStage::symmetric(0, 800).unwrap()),
        Some(PollingRate::Hz2000),
        Some(
            LightingConfig::new(
                0,
                LightingEffect::Static {
                    color: RgbColor::new(56, 189, 248),
                },
                80,
            )
            .unwrap(),
        ),
        true,
    )
    .expect("valid cs2 rule")
}

#[test]
fn normalize_process_name_handles_paths_case_and_rejects_unsafe_inputs() {
    assert_eq!(normalize_process_name("  CS2.EXE  ").unwrap(), "cs2.exe");
    assert_eq!(
        normalize_process_name(r"C:\Games\Valorant\VALORANT-Win64-Shipping.exe").unwrap(),
        "valorant-win64-shipping.exe"
    );
    assert_eq!(
        normalize_process_name("/usr/bin/Code.EXE").unwrap(),
        "code.exe"
    );
    assert_eq!(
        normalize_process_name(r"C:/Mixed\Path/Sub/Game.Exe").unwrap(),
        "game.exe"
    );
    assert_eq!(
        normalize_process_name(r"\Device\HarddiskVolume3\Games\CS2.EXE").unwrap(),
        "cs2.exe"
    );
    assert_eq!(
        normalize_process_name(r"C:\Games\Papers...\game.exe").unwrap(),
        "game.exe"
    );
    assert_eq!(
        normalize_process_name("foo..bar.exe").unwrap(),
        "foo..bar.exe"
    );
    assert_eq!(normalize_process_name("ÜBER.EXE").unwrap(), "über.exe");

    let max_len_name = format!(
        "{}.exe",
        "a".repeat(AppProfileRule::MAX_PROCESS_NAME_LEN - 4)
    );
    assert_eq!(normalize_process_name(&max_len_name).unwrap(), max_len_name);

    let too_long_name = format!(
        "{}.exe",
        "a".repeat(AppProfileRule::MAX_PROCESS_NAME_LEN - 3)
    );
    let invalid_inputs = [
        "",
        "   ",
        r"C:\Games\",
        "/usr/bin/",
        ".",
        "..",
        "../cs2.exe",
        r"..\cs2.exe",
        "foo/bar/..",
        r"C:\Games\..\evil.exe",
        "C:",
        "C:cs2.exe",
        "cs2.exe:stream",
        "\ncs2.exe",
        "cs2.exe\r",
        "\tcs2.exe",
        "cs2.exe\0.txt",
        "cs2\n.exe",
        "cs2\t.exe",
        too_long_name.as_str(),
    ];
    for raw in invalid_inputs {
        assert!(
            matches!(normalize_process_name(raw), Err(DomainError::Validation(_))),
            "expected '{raw:?}' to be rejected"
        );
    }
}

#[test]
fn app_profile_rule_validates_fields_and_requires_target_action() {
    let valid_wildcard = AppProfileRule::new(
        "global.code",
        "code.exe",
        "VS Code",
        "*",
        Some(0),
        None,
        None,
        None,
        true,
    )
    .expect("wildcard device rule must be valid");
    assert_eq!(valid_wildcard.process_name, "code.exe");

    assert!(matches!(
        AppProfileRule::new("", "code.exe", "Code", "*", Some(0), None, None, None, true),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        AppProfileRule::new(
            ".",
            "code.exe",
            "Code",
            "*",
            Some(0),
            None,
            None,
            None,
            true
        ),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        AppProfileRule::new(
            "bad-display",
            "code.exe",
            "Bad\nName",
            "*",
            Some(0),
            None,
            None,
            None,
            true
        ),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        AppProfileRule::new(
            "bad/id",
            "code.exe",
            "Code",
            "*",
            Some(0),
            None,
            None,
            None,
            true
        ),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        AppProfileRule::new(
            "bad-dev",
            "code.exe",
            "Code",
            "../dev",
            Some(0),
            None,
            None,
            None,
            true
        ),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        AppProfileRule::new("no-op", "code.exe", "Code", "*", None, None, None, None, true),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        AppProfileRule::new(
            "bad-slot",
            "code.exe",
            "Code",
            "*",
            Some(5),
            None,
            None,
            None,
            true
        ),
        Err(DomainError::Validation(_))
    ));

    let unnormalized = AppProfileRule {
        process_name: "CS2.EXE".into(),
        ..cs2_rule()
    };
    assert!(matches!(
        unnormalized.validate(),
        Err(DomainError::Validation(_))
    ));

    let bad_dpi = AppProfileRule {
        target_dpi: Some(DpiStage {
            index: 0,
            x: 10,
            y: 800,
        }),
        ..cs2_rule()
    };
    assert!(matches!(
        bad_dpi.validate(),
        Err(DomainError::Validation(_))
    ));

    let bad_lighting = AppProfileRule {
        target_lighting: Some(LightingConfig {
            zone_id: 0,
            effect: LightingEffect::Off,
            brightness: 101,
        }),
        ..cs2_rule()
    };
    assert!(matches!(
        bad_lighting.validate(),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn auto_switch_config_matching_upsert_remove_and_toggle() {
    let mut cfg = AutoSwitchConfig::default();
    assert!(cfg.enabled);
    assert!(cfg.restore_default_on_exit);
    assert!(cfg.rules.is_empty());

    let first = cs2_rule();
    let second = AppProfileRule::new(
        "cs2-kb",
        "cs2.exe",
        "CS2 Keyboard",
        "g915-x-lightspeed-tkl",
        None,
        None,
        None,
        Some(LightingConfig::new(0, LightingEffect::Off, 0).unwrap()),
        true,
    )
    .unwrap();
    let disabled = AppProfileRule::new(
        "cs2-disabled",
        "cs2.exe",
        "CS2 Disabled",
        "*",
        Some(2),
        None,
        None,
        None,
        false,
    )
    .unwrap();

    cfg.upsert_rule(first).unwrap();
    cfg.upsert_rule(second).unwrap();
    cfg.upsert_rule(disabled).unwrap();

    let matches = cfg.matching_rules_for_process(r"C:\Steam\CS2.EXE");
    let matched_ids: Vec<&str> = matches.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(matched_ids, vec!["cs2-comp", "cs2-kb"]);

    assert!(cfg.matching_rules_for_process("../bad.exe").is_empty());

    let updated = AppProfileRule {
        display_name: "CS2 Premier".into(),
        ..cs2_rule()
    };
    cfg.upsert_rule(updated).unwrap();
    assert_eq!(cfg.rules.len(), 3);
    assert_eq!(cfg.rules[0].display_name, "CS2 Premier");

    let mut invalid = cs2_rule();
    invalid.target_slot = None;
    invalid.target_dpi = None;
    invalid.target_polling_rate = None;
    invalid.target_lighting = None;
    assert!(matches!(
        cfg.upsert_rule(invalid),
        Err(DomainError::Validation(_))
    ));

    assert!(cfg.toggle_rule("cs2-kb"));
    assert!(!cfg.toggle_rule("missing"));
    assert_eq!(
        cfg.matching_rules_for_process("cs2.exe")
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        vec!["cs2-comp"]
    );

    cfg.enabled = false;
    assert!(cfg.matching_rules_for_process("cs2.exe").is_empty());

    assert!(cfg.remove_rule("cs2-kb"));
    assert!(!cfg.remove_rule("cs2-kb"));
    assert_eq!(cfg.rules.len(), 2);

    let dup_cfg = AutoSwitchConfig {
        enabled: true,
        restore_default_on_exit: true,
        rules: vec![cs2_rule(), cs2_rule()],
    };
    assert!(matches!(
        dup_cfg.validate(),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn auto_switch_json_roundtrip_and_strict_validation() {
    let config = AutoSwitchConfig {
        enabled: true,
        restore_default_on_exit: false,
        rules: vec![
            cs2_rule(),
            AppProfileRule::new(
                "slot-only",
                "valorant-win64-shipping.exe",
                "Valorant",
                "*",
                Some(0),
                None,
                None,
                None,
                true,
            )
            .unwrap(),
            AppProfileRule::new(
                "dpi-only",
                "aimlab.exe",
                "Aim Lab",
                "g-pro-x-lightspeed",
                None,
                Some(DpiStage::new(1, 1600, 1200).unwrap()),
                None,
                None,
                false,
            )
            .unwrap(),
            AppProfileRule::new(
                "poll-only",
                "dota2.exe",
                "Dota 2",
                "g-pro-x-lightspeed",
                None,
                None,
                Some(PollingRate::Hz8000),
                None,
                true,
            )
            .unwrap(),
            AppProfileRule::new(
                "breathing",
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
                            color: RgbColor::new(52, 211, 153),
                            period_ms: 2000,
                        },
                        65,
                    )
                    .unwrap(),
                ),
                true,
            )
            .unwrap(),
            AppProfileRule::new(
                "cycle",
                "obs64.exe",
                "OBS Studio",
                "g915-x-lightspeed-tkl",
                None,
                None,
                None,
                Some(
                    LightingConfig::new(0, LightingEffect::ColorCycle { period_ms: 4000 }, 50)
                        .unwrap(),
                ),
                true,
            )
            .unwrap(),
            AppProfileRule::new(
                "off",
                "vlc.exe",
                "VLC",
                "g915-x-lightspeed-tkl",
                None,
                None,
                None,
                Some(LightingConfig::new(0, LightingEffect::Off, 0).unwrap()),
                true,
            )
            .unwrap(),
        ],
    };

    let encoded = serialize_auto_switch_config(&config);
    let decoded = deserialize_auto_switch_config(&encoded).expect("round-trip decode");
    assert_eq!(decoded, config);

    assert!(deserialize_auto_switch_config("{broken").is_err());
    assert!(deserialize_auto_switch_config("[]").is_err());

    let no_actions = r#"{
      "enabled": true,
      "restore_default_on_exit": true,
      "rules": [{
        "id": "empty",
        "process_name": "cs2.exe",
        "display_name": "CS2",
        "device_id": "*",
        "target_slot": null,
        "target_dpi": null,
        "target_polling_rate_hz": null,
        "target_lighting": null,
        "enabled": true
      }]
    }"#;
    assert!(matches!(
        deserialize_auto_switch_config(no_actions),
        Err(DomainError::Validation(_))
    ));

    let unnormalized = r#"{
      "enabled": true,
      "restore_default_on_exit": true,
      "rules": [{
        "id": "upper",
        "process_name": "CS2.EXE",
        "display_name": "CS2",
        "device_id": "*",
        "target_slot": 1,
        "target_dpi": null,
        "target_polling_rate_hz": null,
        "target_lighting": null,
        "enabled": true
      }]
    }"#;
    assert!(matches!(
        deserialize_auto_switch_config(unnormalized),
        Err(DomainError::Validation(_))
    ));

    let bad_rate = r#"{
      "enabled": true,
      "restore_default_on_exit": true,
      "rules": [{
        "id": "bad-rate",
        "process_name": "cs2.exe",
        "display_name": "CS2",
        "device_id": "*",
        "target_slot": null,
        "target_dpi": null,
        "target_polling_rate_hz": 333,
        "target_lighting": null,
        "enabled": true
      }]
    }"#;
    assert!(matches!(
        deserialize_auto_switch_config(bad_rate),
        Err(DomainError::Validation(_))
    ));

    let duplicate_ids = r#"{
      "enabled": true,
      "restore_default_on_exit": true,
      "rules": [
        {
          "id": "dup",
          "process_name": "cs2.exe",
          "display_name": "CS2",
          "device_id": "*",
          "target_slot": 0,
          "target_dpi": null,
          "target_polling_rate_hz": null,
          "target_lighting": null,
          "enabled": true
        },
        {
          "id": "dup",
          "process_name": "code.exe",
          "display_name": "Code",
          "device_id": "*",
          "target_slot": 1,
          "target_dpi": null,
          "target_polling_rate_hz": null,
          "target_lighting": null,
          "enabled": true
        }
      ]
    }"#;
    assert!(matches!(
        deserialize_auto_switch_config(duplicate_ids),
        Err(DomainError::Validation(_))
    ));

    let strict_rejections = [
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [], "extra": 1}"#,
        r#"{"enabled": true, "enabled": false, "restore_default_on_exit": true, "rules": []}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": 0, "target_dpi": null, "target_polling_rate_hz": null, "target_lighting": null, "enabled": true, "typo": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "id": "r2", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": 0, "target_dpi": null, "target_polling_rate_hz": null, "target_lighting": null, "enabled": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": -1, "target_dpi": null, "target_polling_rate_hz": null, "target_lighting": null, "enabled": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": null, "target_dpi": "bad", "target_polling_rate_hz": null, "target_lighting": null, "enabled": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": null, "target_dpi": {"index": 0, "x": 800, "y": 800, "extra": 1}, "target_polling_rate_hz": null, "target_lighting": null, "enabled": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": null, "target_dpi": {"index": 0, "x": 800, "x": 800, "y": 800}, "target_polling_rate_hz": null, "target_lighting": null, "enabled": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": null, "target_dpi": null, "target_polling_rate_hz": null, "target_lighting": 123, "enabled": true}]}"#,
        r#"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": null, "target_dpi": null, "target_polling_rate_hz": null, "target_lighting": {"zone_id": 0, "brightness": 50, "effect": {"mode": "off"}, "extra": 1}, "enabled": true}]}"#,
        r##"{"enabled": true, "restore_default_on_exit": true, "rules": [{"id": "r", "process_name": "cs2.exe", "display_name": "CS2", "device_id": "*", "target_slot": null, "target_dpi": null, "target_polling_rate_hz": null, "target_lighting": {"zone_id": 0, "brightness": 50, "effect": {"mode": "off", "color": "#FFFFFF"}}, "enabled": true}]}"##,
    ];
    for payload in strict_rejections {
        assert!(
            deserialize_auto_switch_config(payload).is_err(),
            "expected strict JSON rejection for: {payload}"
        );
    }
}

#[test]
fn file_auto_switch_store_defaults_persists_atomically_and_rejects_corrupt_json() {
    let root = unique_temp_dir("file-store");
    let config_path = root.join("nested").join("auto-switch.json");
    let mut store = FileAutoSwitchStore::new(&config_path);
    assert_eq!(store.path(), config_path.as_path());

    assert_eq!(
        store.load_config().expect("missing file defaults"),
        AutoSwitchConfig::default()
    );

    let mut cfg = AutoSwitchConfig::default();
    cfg.upsert_rule(cs2_rule()).unwrap();
    store.save_config(&cfg).expect("initial save");
    assert_eq!(store.load_config().expect("reload"), cfg);

    cfg.restore_default_on_exit = false;
    store.save_config(&cfg).expect("overwrite save");
    assert_eq!(store.load_config().expect("reload overwritten"), cfg);

    let mut invalid = cfg.clone();
    invalid.rules[0].process_name = "CS2.EXE".into();
    assert!(matches!(
        store.save_config(&invalid),
        Err(DomainError::Validation(_))
    ));
    assert_eq!(
        store.load_config().expect("previous valid file intact"),
        cfg
    );

    let mut duplicate = cfg.clone();
    duplicate.rules.push(cs2_rule());
    assert!(matches!(
        store.save_config(&duplicate),
        Err(DomainError::Validation(_))
    ));
    assert_eq!(
        store.load_config().expect("previous valid file intact"),
        cfg
    );

    fs::write(&config_path, "{corrupt json").expect("write corrupt");
    assert!(store.load_config().is_err());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn in_memory_auto_switch_store_injects_failures_and_validates() {
    let mut store = InMemoryAutoSwitchStore::new();
    assert_eq!(store.load_config().unwrap(), AutoSwitchConfig::default());

    let mut cfg = AutoSwitchConfig::default();
    cfg.upsert_rule(cs2_rule()).unwrap();

    store.fail_next_save_with("simulated disk full");
    assert!(matches!(
        store.save_config(&cfg),
        Err(DomainError::Storage(_))
    ));
    assert!(store.current_config().rules.is_empty());

    store
        .save_config(&cfg)
        .expect("save after injected failure");
    assert_eq!(store.load_config().unwrap(), cfg);

    let seeded = InMemoryAutoSwitchStore::with_config(cfg.clone());
    assert_eq!(seeded.current_config(), &cfg);

    let mut duplicate = cfg.clone();
    duplicate.rules.push(cs2_rule());
    assert!(matches!(
        store.save_config(&duplicate),
        Err(DomainError::Validation(_))
    ));
    assert_eq!(store.current_config(), &cfg);

    let mut bad = cfg.clone();
    bad.rules[0].target_slot = Some(9);
    assert!(matches!(
        store.save_config(&bad),
        Err(DomainError::Validation(_))
    ));
    assert_eq!(store.current_config(), &cfg);
}
