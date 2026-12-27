//! Integration tests for atomic JSON persistence of [`AppPreferences`].

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use data::{
    default_preferences_path, deserialize_app_preferences, serialize_app_preferences,
    AppPreferences, FilePreferencesStore, MAX_PREFERENCES_BYTES,
};
use domain::{BatteryAlertConfig, DomainError};

fn temp_preferences_path(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir()
        .join(format!(
            "libreghub-preferences-{label}-{}-{nanos}",
            std::process::id()
        ))
        .join("preferences.json")
}

#[test]
fn preferences_json_roundtrip_and_strict_validation() {
    let prefs = AppPreferences {
        battery_alert: BatteryAlertConfig::new(false, 25),
    };
    let encoded = serialize_app_preferences(&prefs);
    let decoded = deserialize_app_preferences(&encoded).expect("roundtrip decode");
    assert_eq!(decoded, prefs);

    let invalid_payloads = [
        "{broken",
        "[]",
        r#"{}"#,
        r#"{"battery_alert": {}}"#,
        r#"{"battery_alert": {"enabled": true, "threshold_percent": 4}}"#,
        r#"{"battery_alert": {"enabled": true, "threshold_percent": 51}}"#,
        r#"{"battery_alert": {"enabled": true, "threshold_percent": 15, "extra": 1}}"#,
        r#"{"battery_alert": {"enabled": true, "threshold_percent": 15}, "extra": 1}"#,
        r#"{"battery_alert": {"enabled": true, "enabled": false, "threshold_percent": 15}}"#,
    ];
    for payload in invalid_payloads {
        assert!(
            deserialize_app_preferences(payload).is_err(),
            "expected invalid JSON to fail: {payload}"
        );
    }
}

#[test]
fn file_preferences_store_roundtrip_defaults_and_path_safety() {
    assert_eq!(
        default_preferences_path()
            .file_name()
            .and_then(|n| n.to_str()),
        Some("preferences.json")
    );

    assert!(matches!(
        FilePreferencesStore::new("").load(),
        Err(DomainError::Validation(_))
    ));
    assert!(matches!(
        FilePreferencesStore::new("../escape/preferences.json").load(),
        Err(DomainError::Validation(_))
    ));

    let path = temp_preferences_path("roundtrip");
    let mut store = FilePreferencesStore::new(&path);
    assert_eq!(store.path(), path.as_path());
    assert_eq!(
        store.load().expect("missing file defaults"),
        AppPreferences::default()
    );

    let updated = AppPreferences {
        battery_alert: BatteryAlertConfig::new(true, 30),
    };
    store.save(&updated).expect("atomic save");
    assert_eq!(store.load().expect("reload"), updated);

    let overwritten = AppPreferences {
        battery_alert: BatteryAlertConfig::new(false, 10),
    };
    store.save(&overwritten).expect("atomic overwrite");
    assert_eq!(store.load().expect("reload overwritten"), overwritten);

    let invalid = AppPreferences {
        battery_alert: BatteryAlertConfig {
            enabled: true,
            threshold_percent: 2,
        },
    };
    assert!(matches!(
        store.save(&invalid),
        Err(DomainError::Validation(_))
    ));
    assert_eq!(
        store.load().expect("previous valid file preserved"),
        overwritten
    );

    fs::write(&path, "{not json").expect("write corrupt");
    assert!(store.load().is_err());

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn file_preferences_store_enforces_256_kib_size_cap() {
    assert_eq!(MAX_PREFERENCES_BYTES, 262_144);
    let path = temp_preferences_path("size-cap");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create dir");
    }
    let store = FilePreferencesStore::new(&path);

    let oversized = vec![b' '; (MAX_PREFERENCES_BYTES + 1) as usize];
    fs::write(&path, oversized).expect("write oversized file");
    assert!(matches!(store.load(), Err(DomainError::Storage(_))));

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}
