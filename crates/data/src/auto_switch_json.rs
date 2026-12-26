//! JSON serialization and strict deserialization for [`AutoSwitchConfig`].

use domain::{AppProfileRule, AutoSwitchConfig, DomainError, DpiStage, PollingRate};

use crate::profile_json::{lighting_from_json, lighting_to_json, req_str, req_u16, req_u8};
use crate::{parse_json, serialize_json, JsonValue};

/// Serializes an [`AutoSwitchConfig`] into deterministic, indented UTF-8 JSON.
#[must_use]
pub fn serialize_auto_switch_config(config: &AutoSwitchConfig) -> String {
    let rules = JsonValue::Array(config.rules.iter().map(rule_to_json).collect());
    let root = JsonValue::Object(vec![
        ("enabled".into(), JsonValue::Bool(config.enabled)),
        (
            "restore_default_on_exit".into(),
            JsonValue::Bool(config.restore_default_on_exit),
        ),
        ("rules".into(), rules),
    ]);
    serialize_json(&root)
}

/// Parses and validates an [`AutoSwitchConfig`] from UTF-8 JSON.
pub fn deserialize_auto_switch_config(raw: &str) -> Result<AutoSwitchConfig, DomainError> {
    let root = parse_json(raw)?;
    let enabled = req_bool(&root, "enabled")?;
    let restore_default_on_exit = req_bool(&root, "restore_default_on_exit")?;
    let raw_rules = root
        .get("rules")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'rules' array".into()))?;

    let mut rules = Vec::with_capacity(raw_rules.len());
    for item in raw_rules {
        rules.push(rule_from_json(item)?);
    }

    Ok(AutoSwitchConfig {
        enabled,
        restore_default_on_exit,
        rules,
    })
}

fn rule_to_json(rule: &AppProfileRule) -> JsonValue {
    let target_slot = match rule.target_slot {
        Some(slot) => JsonValue::Int(i64::from(slot)),
        None => JsonValue::Null,
    };
    let target_dpi = match rule.target_dpi {
        Some(stage) => JsonValue::Object(vec![
            ("index".into(), JsonValue::Int(i64::from(stage.index))),
            ("x".into(), JsonValue::Int(i64::from(stage.x))),
            ("y".into(), JsonValue::Int(i64::from(stage.y))),
        ]),
        None => JsonValue::Null,
    };
    let target_polling_rate = match rule.target_polling_rate {
        Some(rate) => JsonValue::Int(i64::from(rate.as_hz())),
        None => JsonValue::Null,
    };
    let target_lighting = match &rule.target_lighting {
        Some(cfg) => lighting_to_json(cfg),
        None => JsonValue::Null,
    };

    JsonValue::Object(vec![
        ("id".into(), JsonValue::String(rule.id.clone())),
        (
            "process_name".into(),
            JsonValue::String(rule.process_name.clone()),
        ),
        (
            "display_name".into(),
            JsonValue::String(rule.display_name.clone()),
        ),
        (
            "device_id".into(),
            JsonValue::String(rule.device_id.clone()),
        ),
        ("target_slot".into(), target_slot),
        ("target_dpi".into(), target_dpi),
        ("target_polling_rate_hz".into(), target_polling_rate),
        ("target_lighting".into(), target_lighting),
        ("enabled".into(), JsonValue::Bool(rule.enabled)),
    ])
}

fn rule_from_json(val: &JsonValue) -> Result<AppProfileRule, DomainError> {
    let id = req_str(val, "id")?.to_string();
    let process_name = req_str(val, "process_name")?.to_string();
    let display_name = req_str(val, "display_name")?.to_string();
    let device_id = req_str(val, "device_id")?.to_string();
    let enabled = req_bool(val, "enabled")?;

    let target_slot = match val.get("target_slot") {
        Some(JsonValue::Null) | None => None,
        Some(v) => {
            let slot = v
                .as_i64()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| DomainError::Storage("invalid 'target_slot'".into()))?;
            Some(slot)
        }
    };

    let target_dpi = match val.get("target_dpi") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => {
            let index = req_u8(obj, "index")?;
            let x = req_u16(obj, "x")?;
            let y = req_u16(obj, "y")?;
            Some(DpiStage::new(index, x, y)?)
        }
    };

    let target_polling_rate = match val.get("target_polling_rate_hz") {
        Some(JsonValue::Null) | None => None,
        Some(v) => {
            let hz = v
                .as_i64()
                .and_then(|n| u16::try_from(n).ok())
                .ok_or_else(|| DomainError::Storage("invalid 'target_polling_rate_hz'".into()))?;
            Some(PollingRate::from_hz(hz)?)
        }
    };

    let target_lighting = match val.get("target_lighting") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(lighting_from_json(obj)?),
    };

    let rule = AppProfileRule {
        id,
        process_name,
        display_name,
        device_id,
        target_slot,
        target_dpi,
        target_polling_rate,
        target_lighting,
        enabled,
    };
    rule.validate()?;
    Ok(rule)
}

fn req_bool(obj: &JsonValue, key: &str) -> Result<bool, DomainError> {
    obj.get(key)
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| DomainError::Storage(format!("missing bool field '{key}'")))
}
