//! JSON serialization and strict deserialization for [`CustomPerKeyTheme`] lists.

use std::collections::HashSet;

use domain::{CustomPerKeyTheme, DomainError, KeyLedColor, RgbColor};

use crate::profile_json::{req_str, req_u8};
use crate::{parse_json, serialize_json, JsonValue};

const ROOT_KEYS: &[&str] = &["themes"];
const THEME_KEYS: &[&str] = &["name", "entries"];
const ENTRY_KEYS: &[&str] = &["key_code", "color"];

/// Serializes a slice of [`CustomPerKeyTheme`] entries into deterministic UTF-8 JSON.
#[must_use]
pub fn serialize_per_key_themes(themes: &[CustomPerKeyTheme]) -> String {
    let items = JsonValue::Array(themes.iter().map(theme_to_json).collect());
    let root = JsonValue::Object(vec![("themes".into(), items)]);
    serialize_json(&root)
}

/// Parses and validates a list of [`CustomPerKeyTheme`] entries from UTF-8 JSON.
pub fn deserialize_per_key_themes(raw: &str) -> Result<Vec<CustomPerKeyTheme>, DomainError> {
    let root = parse_json(raw)?;
    check_keys(&root, ROOT_KEYS, "per-key themes")?;
    let raw_themes = root
        .get("themes")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'themes' array".into()))?;

    let mut themes = Vec::with_capacity(raw_themes.len());
    let mut seen_names = HashSet::with_capacity(raw_themes.len());
    for item in raw_themes {
        let theme = theme_from_json(item)?;
        let key = theme.name().to_ascii_lowercase();
        if !seen_names.insert(key) {
            return Err(DomainError::Validation(format!(
                "duplicate custom per-key theme name '{}'",
                theme.name()
            )));
        }
        themes.push(theme);
    }
    Ok(themes)
}

fn theme_to_json(theme: &CustomPerKeyTheme) -> JsonValue {
    let entries = JsonValue::Array(
        theme
            .entries()
            .iter()
            .map(|entry| {
                JsonValue::Object(vec![
                    ("key_code".into(), JsonValue::Int(i64::from(entry.key_code))),
                    ("color".into(), JsonValue::String(entry.color.to_string())),
                ])
            })
            .collect(),
    );
    JsonValue::Object(vec![
        ("name".into(), JsonValue::String(theme.name().to_string())),
        ("entries".into(), entries),
    ])
}

fn theme_from_json(val: &JsonValue) -> Result<CustomPerKeyTheme, DomainError> {
    check_keys(val, THEME_KEYS, "per-key theme")?;
    let name = req_str(val, "name")?.to_string();
    let raw_entries = val
        .get("entries")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'entries' array".into()))?;
    let mut entries = Vec::with_capacity(raw_entries.len());
    for item in raw_entries {
        check_keys(item, ENTRY_KEYS, "per-key theme entry")?;
        let key_code = req_u8(item, "key_code")?;
        let color = RgbColor::parse_hex(req_str(item, "color")?)?;
        entries.push(KeyLedColor::new(key_code, color)?);
    }
    CustomPerKeyTheme::new(name, entries)
}

fn check_keys(obj: &JsonValue, allowed: &[&str], context: &str) -> Result<(), DomainError> {
    let entries = match obj {
        JsonValue::Object(entries) => entries,
        _ => {
            return Err(DomainError::Validation(format!(
                "{context} must be a JSON object"
            )));
        }
    };
    let mut seen = HashSet::with_capacity(entries.len());
    for (key, _) in entries {
        if !allowed.contains(&key.as_str()) {
            return Err(DomainError::Validation(format!(
                "unknown key '{key}' in {context}"
            )));
        }
        if !seen.insert(key.as_str()) {
            return Err(DomainError::Validation(format!(
                "duplicate key '{key}' in {context}"
            )));
        }
    }
    Ok(())
}
