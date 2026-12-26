//! Integration tests for pure-Rust JSON codecs and local profile/backup stores.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use data::{
    backup_from_json, backup_to_json, parse_json, profile_from_json, profile_to_json,
    serialize_json, FileBackupStore, FileProfileRepository, InMemoryBackupStore,
};
use domain::{
    ButtonAction, ButtonMapping, DomainError, DpiConfig, DpiStage, LightingConfig, LightingEffect,
    MacroDefinition, MacroStep, OnboardBackupStore, OnboardProfile, PollingRate, ProfileBackup,
    ProfileRepository, RgbColor,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("libreghub-{label}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn sample_profile() -> OnboardProfile {
    OnboardProfile {
        slot: 0,
        name: "FPS \"Pro\" \\ Main".into(),
        enabled: true,
        dpi: Some(
            DpiConfig::new(
                1,
                vec![
                    DpiStage::symmetric(0, 800).unwrap(),
                    DpiStage::new(1, 1600, 1200).unwrap(),
                ],
            )
            .unwrap(),
        ),
        polling_rate: Some(PollingRate::Hz8000),
        lighting: vec![LightingConfig::new(
            1,
            LightingEffect::Breathing {
                color: RgbColor::new(0, 184, 252),
                period_ms: 1500,
            },
            75,
        )
        .unwrap()],
        button_mappings: vec![ButtonMapping::new(
            0x0053,
            ButtonAction::KeyCombo {
                modifiers: 0x02,
                usage: 0x06,
            },
            true,
        )],
        macros: vec![MacroDefinition::new(
            "m1".into(),
            "Quick Swap".into(),
            vec![
                MacroStep::KeyDown(0x1E),
                MacroStep::DelayMs(25),
                MacroStep::KeyUp(0x1E),
            ],
        )
        .unwrap()],
    }
}

#[test]
fn json_roundtrip_preserves_profile_and_backup() {
    let profile = sample_profile();
    let raw_profile = serialize_json(&profile_to_json(&profile));
    let decoded_profile =
        profile_from_json(&parse_json(&raw_profile).expect("parse")).expect("decode");
    assert_eq!(decoded_profile, profile);

    let backup = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 0,
        captured_at_epoch_secs: 1_700_000_000,
        profile,
        raw_payload_hex: "0001000320032003e800000000000000".into(),
    };
    let raw_backup = serialize_json(&backup_to_json(&backup));
    let decoded_backup =
        backup_from_json(&parse_json(&raw_backup).expect("parse")).expect("decode");
    assert_eq!(decoded_backup, backup);
}

#[test]
fn file_stores_persist_atomically_and_reject_path_traversal() {
    let root = unique_temp_dir("file-stores");
    let mut backup_store = FileBackupStore::new(root.join("backups"));
    let mut repo = FileProfileRepository::new(root.join("profiles"));

    let profile = sample_profile();
    repo.save_profile("g-pro-x-lightspeed", &profile)
        .expect("save profile");
    assert_eq!(
        repo.load_profile("g-pro-x-lightspeed", 0).expect("load"),
        Some(profile.clone())
    );

    let backup = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 0,
        captured_at_epoch_secs: 1_700_000_010,
        profile,
        raw_payload_hex: "deadbeef".into(),
    };
    backup_store.save_backup(&backup).expect("save backup");
    assert_eq!(
        backup_store
            .latest_backup("g-pro-x-lightspeed", 0)
            .expect("latest"),
        Some(backup)
    );

    let err = repo
        .save_profile("../escape", &sample_profile())
        .expect_err("traversal must fail");
    assert!(matches!(err, DomainError::Validation(_)));

    for reserved in [
        "CON", "con", "PRN", "AUX", "NUL", "COM1", "com9", "LPT1", "lpt9",
    ] {
        assert!(
            matches!(
                repo.save_profile(reserved, &sample_profile()),
                Err(DomainError::Validation(_))
            ),
            "expected Windows reserved name {reserved} to be rejected"
        );
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn file_backup_store_preserves_both_backups_on_same_second_timestamp() {
    let root = unique_temp_dir("backup-collision");
    let mut backup_store = FileBackupStore::new(&root);

    let first = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 0,
        captured_at_epoch_secs: 1_700_000_050,
        profile: sample_profile(),
        raw_payload_hex: "0001".into(),
    };
    let second = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 0,
        captured_at_epoch_secs: 1_700_000_050,
        profile: sample_profile(),
        raw_payload_hex: "0002".into(),
    };
    backup_store.save_backup(&first).expect("save first");
    backup_store.save_backup(&second).expect("save second");

    let backups = backup_store
        .list_backups("g-pro-x-lightspeed")
        .expect("list backups");
    assert_eq!(backups.len(), 2);
    assert_eq!(backups[0].raw_payload_hex, "0001");
    assert_eq!(backups[1].raw_payload_hex, "0002");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn parse_json_rfc8259_escapes_control_chars_and_surrogates() {
    assert_eq!(
        parse_json(r#""a\bb\fc""#).expect("valid \\b and \\f"),
        data::JsonValue::String("a\u{0008}b\u{000C}c".into())
    );
    assert_eq!(
        parse_json(r#""\uD83D\uDE00""#).expect("valid surrogate pair"),
        data::JsonValue::String("😀".into())
    );
    assert!(parse_json("\"bad\ncontrol\"").is_err());
    assert!(parse_json("\"bad\u{0000}nul\"").is_err());
    assert!(parse_json(r#""\uD83D""#).is_err());
    assert!(parse_json(r#""\uDE00""#).is_err());
    assert!(parse_json(r#""\uD83D\u0041""#).is_err());
}

#[test]
fn parse_json_rejects_corrupt_input_and_memory_store_injects_failures() {
    assert!(parse_json("{unterminated").is_err());
    assert!(parse_json("[1, 2,]").is_err());

    let mut mem = InMemoryBackupStore::new();
    mem.fail_next_save_with("simulated I/O error");
    let backup = ProfileBackup {
        device_id: "g-pro-x-lightspeed".into(),
        slot: 0,
        captured_at_epoch_secs: 1,
        profile: sample_profile(),
        raw_payload_hex: "00".into(),
    };
    assert!(matches!(
        mem.save_backup(&backup),
        Err(DomainError::BackupFailed(_))
    ));
    mem.save_backup(&backup).expect("subsequent save succeeds");
    assert_eq!(mem.all_backups().len(), 1);
}
