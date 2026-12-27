//! Integration tests for atomic JSON storage of custom per-key RGB themes.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use data::{
    default_per_key_themes_path, deserialize_per_key_themes, serialize_per_key_themes,
    FilePerKeyThemeStore, MAX_PER_KEY_THEMES_BYTES,
};
use domain::{CustomPerKeyTheme, DomainError, KeyLedColor, RgbColor};

fn temp_store_path(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir()
        .join(format!(
            "libreghub-per-key-themes-{label}-{}-{nanos}",
            std::process::id()
        ))
        .join("per_key_themes.json")
}

#[test]
fn per_key_themes_json_roundtrip_and_strict_validation() {
    let cyber = CustomPerKeyTheme::new(
        "Cyber Cyan".into(),
        vec![
            KeyLedColor::new(0x1A, RgbColor::new(56, 189, 248)).expect("W"),
            KeyLedColor::new(0x04, RgbColor::new(244, 114, 182)).expect("A"),
        ],
    )
    .expect("valid theme");
    let stealth = CustomPerKeyTheme::new(
        "Stealth".into(),
        vec![KeyLedColor::new(0x29, RgbColor::new(248, 113, 113)).expect("ESC")],
    )
    .expect("valid theme");

    let encoded = serialize_per_key_themes(&[cyber.clone(), stealth.clone()]);
    let decoded = deserialize_per_key_themes(&encoded).expect("roundtrip");
    assert_eq!(decoded, vec![cyber, stealth]);

    let dup_json = r#"{
        "themes": [
            { "name": "FPS", "entries": [] },
            { "name": "fps", "entries": [] }
        ]
    }"#;
    assert!(matches!(
        deserialize_per_key_themes(dup_json),
        Err(DomainError::Validation(_))
    ));

    let extra_key_json = r#"{ "themes": [], "unexpected": true }"#;
    assert!(matches!(
        deserialize_per_key_themes(extra_key_json),
        Err(DomainError::Validation(_))
    ));
}

#[test]
fn file_per_key_theme_store_crud_and_path_safety() {
    assert_eq!(
        default_per_key_themes_path()
            .file_name()
            .and_then(|n| n.to_str()),
        Some("per_key_themes.json")
    );

    let traversal = FilePerKeyThemeStore::new("../escape/per_key_themes.json");
    assert!(matches!(
        traversal.load_themes(),
        Err(DomainError::Validation(_))
    ));

    let path = temp_store_path("crud");
    let mut store = FilePerKeyThemeStore::new(&path);
    assert!(store
        .load_themes()
        .expect("missing returns empty")
        .is_empty());

    let theme_v1 = CustomPerKeyTheme::new(
        "Arena".into(),
        vec![KeyLedColor::new(0x1A, RgbColor::new(56, 189, 248)).expect("W")],
    )
    .expect("theme");
    store.upsert_theme(theme_v1).expect("insert");

    let theme_v2 = CustomPerKeyTheme::new(
        "arena".into(),
        vec![KeyLedColor::new(0x1A, RgbColor::new(52, 211, 153)).expect("W")],
    )
    .expect("theme");
    store
        .upsert_theme(theme_v2.clone())
        .expect("replace case-insensitive");

    let loaded = store.load_themes().expect("load");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0], theme_v2);
    assert_eq!(store.find_theme("ARENA").expect("find"), Some(theme_v2));

    assert!(store.remove_theme("Arena").expect("remove"));
    assert!(!store.remove_theme("Arena").expect("remove missing"));
    assert!(store.load_themes().expect("empty after remove").is_empty());

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn file_per_key_theme_store_enforces_size_cap_on_read_and_write() {
    let path = temp_store_path("size-cap");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("dir");
    }
    let mut store = FilePerKeyThemeStore::new(&path);

    let oversized = vec![b' '; (MAX_PER_KEY_THEMES_BYTES + 1) as usize];
    fs::write(&path, oversized).expect("write oversized file");
    assert!(matches!(store.load_themes(), Err(DomainError::Storage(_))));
    fs::remove_file(&path).expect("remove oversized");

    let entries: Vec<KeyLedColor> = (1u8..=100u8)
        .map(|code| KeyLedColor::new(code, RgbColor::new(56, 189, 248)).expect("key"))
        .collect();
    let themes: Vec<CustomPerKeyTheme> = (0..180)
        .map(|i| CustomPerKeyTheme::new(format!("Theme {i}"), entries.clone()).expect("theme"))
        .collect();
    assert!(
        serialize_per_key_themes(&themes).len() as u64 > MAX_PER_KEY_THEMES_BYTES,
        "fixture must exceed 1 MiB"
    );
    assert!(matches!(
        store.save_themes(&themes),
        Err(DomainError::Storage(_))
    ));
    assert!(!path.exists(), "oversized save must not write file");

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}
