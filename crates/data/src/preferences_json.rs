//! JSON serialization and strict deserialization for [`AppPreferences`].

use std::collections::HashSet;

use domain::{BatteryAlertConfig, DomainError};

use crate::profile_json::req_u8;
use crate::{parse_json, serialize_json, AppPreferences, JsonValue};

const ROOT_KEYS: &[&str] = &["battery_alert"];
const BATTERY_ALERT_KEYS: &[&str] = &["enabled", "threshold_percent"];

/// Serializes [`AppPreferences`] into deterministic UTF-8 JSON.
#[must_use]
pub fn serialize_app_preferences(prefs: &AppPreferences) -> String {
    let battery_alert = JsonValue::Object(vec![
        (
            "enabled".into(),
            JsonValue::Bool(prefs.battery_alert.enabled),
        ),
        (
            "threshold_percent".into(),
            JsonValue::Int(i64::from(prefs.battery_alert.threshold_percent)),
        ),
    ]);
    let root = JsonValue::Object(vec![("battery_alert".into(), battery_alert)]);
    serialize_json(&root)
}

/// Parses and validates [`AppPreferences`] from UTF-8 JSON.
pub fn deserialize_app_preferences(raw: &str) -> Result<AppPreferences, DomainError> {
    let root = parse_json(raw)?;
    check_keys(&root, ROOT_KEYS, "preferences")?;
    let alert_obj = root
        .get("battery_alert")
        .ok_or_else(|| DomainError::Storage("missing 'battery_alert' object".into()))?;
    check_keys(alert_obj, BATTERY_ALERT_KEYS, "battery_alert")?;
    let enabled = alert_obj
        .get("enabled")
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| DomainError::Storage("missing bool field 'enabled'".into()))?;
    let threshold_percent = req_u8(alert_obj, "threshold_percent")?;

    let prefs = AppPreferences {
        battery_alert: BatteryAlertConfig {
            enabled,
            threshold_percent,
        },
    };
    prefs.validate()?;
    Ok(prefs)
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
