//! Mapping between domain profiles/backups and [`JsonValue`].

use domain::{
    ButtonAction, ButtonMapping, DomainError, DpiConfig, DpiStage, LightingConfig, LightingEffect,
    MacroDefinition, MacroStep, OnboardProfile, PollingRate, ProfileBackup, RgbColor,
};

use crate::JsonValue;

/// Encodes an [`OnboardProfile`] into a [`JsonValue`].
#[must_use]
pub fn profile_to_json(profile: &OnboardProfile) -> JsonValue {
    let dpi = match &profile.dpi {
        Some(cfg) => JsonValue::Object(vec![
            (
                "active_stage".into(),
                JsonValue::Int(i64::from(cfg.active_stage)),
            ),
            (
                "stages".into(),
                JsonValue::Array(
                    cfg.stages
                        .iter()
                        .map(|s| {
                            JsonValue::Object(vec![
                                ("index".into(), JsonValue::Int(i64::from(s.index))),
                                ("x".into(), JsonValue::Int(i64::from(s.x))),
                                ("y".into(), JsonValue::Int(i64::from(s.y))),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]),
        None => JsonValue::Null,
    };

    let polling_rate = match profile.polling_rate {
        Some(rate) => JsonValue::Int(i64::from(rate.as_hz())),
        None => JsonValue::Null,
    };

    let lighting = JsonValue::Array(profile.lighting.iter().map(lighting_to_json).collect());
    let button_mappings = JsonValue::Array(
        profile
            .button_mappings
            .iter()
            .map(mapping_to_json)
            .collect(),
    );
    let macros = JsonValue::Array(profile.macros.iter().map(macro_to_json).collect());

    JsonValue::Object(vec![
        ("slot".into(), JsonValue::Int(i64::from(profile.slot))),
        ("name".into(), JsonValue::String(profile.name.clone())),
        ("enabled".into(), JsonValue::Bool(profile.enabled)),
        ("dpi".into(), dpi),
        ("polling_rate_hz".into(), polling_rate),
        ("lighting".into(), lighting),
        ("button_mappings".into(), button_mappings),
        ("macros".into(), macros),
    ])
}

/// Decodes an [`OnboardProfile`] from a [`JsonValue`].
pub fn profile_from_json(val: &JsonValue) -> Result<OnboardProfile, DomainError> {
    let slot = req_u8(val, "slot")?;
    let name = req_str(val, "name")?.to_string();
    let enabled = val
        .get("enabled")
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| DomainError::Storage("missing 'enabled' bool".into()))?;

    let dpi = match val.get("dpi") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => {
            let active_stage = req_u8(obj, "active_stage")?;
            let raw_stages = obj
                .get("stages")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| DomainError::Storage("missing 'dpi.stages' array".into()))?;
            let mut stages = Vec::with_capacity(raw_stages.len());
            for item in raw_stages {
                let index = req_u8(item, "index")?;
                let x = req_u16(item, "x")?;
                let y = req_u16(item, "y")?;
                stages.push(DpiStage::new(index, x, y)?);
            }
            Some(DpiConfig::new(active_stage, stages)?)
        }
    };

    let polling_rate = match val.get("polling_rate_hz") {
        Some(JsonValue::Null) | None => None,
        Some(v) => {
            let hz = v
                .as_i64()
                .and_then(|n| u16::try_from(n).ok())
                .ok_or_else(|| DomainError::Storage("invalid 'polling_rate_hz'".into()))?;
            Some(PollingRate::from_hz(hz)?)
        }
    };

    let lighting = match val.get("lighting").and_then(JsonValue::as_array) {
        Some(items) => items
            .iter()
            .map(lighting_from_json)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };

    let button_mappings = match val.get("button_mappings").and_then(JsonValue::as_array) {
        Some(items) => items
            .iter()
            .map(mapping_from_json)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };

    let macros = match val.get("macros").and_then(JsonValue::as_array) {
        Some(items) => items
            .iter()
            .map(macro_from_json)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };

    Ok(OnboardProfile {
        slot,
        name,
        enabled,
        dpi,
        polling_rate,
        lighting,
        button_mappings,
        macros,
    })
}

/// Encodes a [`ProfileBackup`] into a [`JsonValue`].
#[must_use]
pub fn backup_to_json(backup: &ProfileBackup) -> JsonValue {
    JsonValue::Object(vec![
        (
            "device_id".into(),
            JsonValue::String(backup.device_id.clone()),
        ),
        ("slot".into(), JsonValue::Int(i64::from(backup.slot))),
        (
            "captured_at_epoch_secs".into(),
            JsonValue::Int(backup.captured_at_epoch_secs as i64),
        ),
        (
            "raw_payload_hex".into(),
            JsonValue::String(backup.raw_payload_hex.clone()),
        ),
        ("profile".into(), profile_to_json(&backup.profile)),
    ])
}

/// Decodes a [`ProfileBackup`] from a [`JsonValue`].
pub fn backup_from_json(val: &JsonValue) -> Result<ProfileBackup, DomainError> {
    let device_id = req_str(val, "device_id")?.to_string();
    let slot = req_u8(val, "slot")?;
    let captured_raw = val
        .get("captured_at_epoch_secs")
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| DomainError::Storage("missing 'captured_at_epoch_secs'".into()))?;
    let captured_at_epoch_secs = u64::try_from(captured_raw)
        .map_err(|_| DomainError::Storage("negative 'captured_at_epoch_secs'".into()))?;
    let raw_payload_hex = req_str(val, "raw_payload_hex")?.to_string();
    let profile_val = val
        .get("profile")
        .ok_or_else(|| DomainError::Storage("missing 'profile' object".into()))?;
    let profile = profile_from_json(profile_val)?;

    Ok(ProfileBackup {
        device_id,
        slot,
        captured_at_epoch_secs,
        profile,
        raw_payload_hex,
    })
}

pub(crate) fn lighting_to_json(cfg: &LightingConfig) -> JsonValue {
    let effect = match cfg.effect {
        LightingEffect::Off => {
            JsonValue::Object(vec![("mode".into(), JsonValue::String("off".into()))])
        }
        LightingEffect::Static { color } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("static".into())),
            ("color".into(), JsonValue::String(color.to_string())),
        ]),
        LightingEffect::Breathing { color, period_ms } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("breathing".into())),
            ("color".into(), JsonValue::String(color.to_string())),
            ("period_ms".into(), JsonValue::Int(i64::from(period_ms))),
        ]),
        LightingEffect::ColorCycle { period_ms } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("color_cycle".into())),
            ("period_ms".into(), JsonValue::Int(i64::from(period_ms))),
        ]),
    };
    JsonValue::Object(vec![
        ("zone_id".into(), JsonValue::Int(i64::from(cfg.zone_id))),
        (
            "brightness".into(),
            JsonValue::Int(i64::from(cfg.brightness)),
        ),
        ("effect".into(), effect),
    ])
}

pub(crate) fn lighting_from_json(val: &JsonValue) -> Result<LightingConfig, DomainError> {
    let zone_id = req_u8(val, "zone_id")?;
    let brightness = req_u8(val, "brightness")?;
    let eff = val
        .get("effect")
        .ok_or_else(|| DomainError::Storage("missing 'lighting.effect'".into()))?;
    let effect = match req_str(eff, "mode")? {
        "off" => LightingEffect::Off,
        "static" => LightingEffect::Static {
            color: RgbColor::parse_hex(req_str(eff, "color")?)?,
        },
        "breathing" => LightingEffect::Breathing {
            color: RgbColor::parse_hex(req_str(eff, "color")?)?,
            period_ms: req_u16(eff, "period_ms")?,
        },
        "color_cycle" => LightingEffect::ColorCycle {
            period_ms: req_u16(eff, "period_ms")?,
        },
        other => {
            return Err(DomainError::Storage(format!(
                "unknown lighting mode '{other}'"
            )))
        }
    };
    LightingConfig::new(zone_id, effect, brightness)
}

fn mapping_to_json(mapping: &ButtonMapping) -> JsonValue {
    let action = match &mapping.action {
        ButtonAction::Default => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("default".into()))])
        }
        ButtonAction::Disabled => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("disabled".into()))])
        }
        ButtonAction::MouseButton(btn) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("mouse_button".into())),
            ("button".into(), JsonValue::Int(i64::from(*btn))),
        ]),
        ButtonAction::KeyCombo { modifiers, usage } => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("key_combo".into())),
            ("modifiers".into(), JsonValue::Int(i64::from(*modifiers))),
            ("usage".into(), JsonValue::Int(i64::from(*usage))),
        ]),
        ButtonAction::ConsumerControl(usage) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("consumer_control".into())),
            ("usage".into(), JsonValue::Int(i64::from(*usage))),
        ]),
        ButtonAction::MacroRef(id) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("macro_ref".into())),
            ("id".into(), JsonValue::String(id.clone())),
        ]),
        ButtonAction::DpiCycle => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("dpi_cycle".into()))])
        }
        ButtonAction::DpiShift => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("dpi_shift".into()))])
        }
        ButtonAction::DpiUp => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("dpi_up".into()))])
        }
        ButtonAction::DpiDown => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("dpi_down".into()))])
        }
        ButtonAction::ProfileCycle => JsonValue::Object(vec![(
            "type".into(),
            JsonValue::String("profile_cycle".into()),
        )]),
    };
    JsonValue::Object(vec![
        (
            "control_id".into(),
            JsonValue::Int(i64::from(mapping.control_id)),
        ),
        ("diverted".into(), JsonValue::Bool(mapping.diverted)),
        ("action".into(), action),
    ])
}

fn mapping_from_json(val: &JsonValue) -> Result<ButtonMapping, DomainError> {
    let control_id = req_u16(val, "control_id")?;
    let diverted = val
        .get("diverted")
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| DomainError::Storage("missing 'diverted' bool".into()))?;
    let act = val
        .get("action")
        .ok_or_else(|| DomainError::Storage("missing 'action' object".into()))?;
    let action = match req_str(act, "type")? {
        "default" => ButtonAction::Default,
        "disabled" => ButtonAction::Disabled,
        "mouse_button" => ButtonAction::MouseButton(req_u8(act, "button")?),
        "key_combo" => ButtonAction::KeyCombo {
            modifiers: req_u8(act, "modifiers")?,
            usage: req_u8(act, "usage")?,
        },
        "consumer_control" => ButtonAction::ConsumerControl(req_u16(act, "usage")?),
        "macro_ref" => ButtonAction::MacroRef(req_str(act, "id")?.to_string()),
        "dpi_cycle" => ButtonAction::DpiCycle,
        "dpi_shift" => ButtonAction::DpiShift,
        "dpi_up" => ButtonAction::DpiUp,
        "dpi_down" => ButtonAction::DpiDown,
        "profile_cycle" => ButtonAction::ProfileCycle,
        other => {
            return Err(DomainError::Storage(format!(
                "unknown button action '{other}'"
            )))
        }
    };
    Ok(ButtonMapping::new(control_id, action, diverted))
}

fn macro_to_json(def: &MacroDefinition) -> JsonValue {
    let steps = JsonValue::Array(
        def.steps
            .iter()
            .map(|step| match *step {
                MacroStep::KeyDown(code) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("key_down".into())),
                    ("code".into(), JsonValue::Int(i64::from(code))),
                ]),
                MacroStep::KeyUp(code) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("key_up".into())),
                    ("code".into(), JsonValue::Int(i64::from(code))),
                ]),
                MacroStep::DelayMs(ms) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("delay_ms".into())),
                    ("ms".into(), JsonValue::Int(i64::from(ms))),
                ]),
                MacroStep::MouseDown(btn) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("mouse_down".into())),
                    ("button".into(), JsonValue::Int(i64::from(btn))),
                ]),
                MacroStep::MouseUp(btn) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("mouse_up".into())),
                    ("button".into(), JsonValue::Int(i64::from(btn))),
                ]),
                MacroStep::ConsumerDown(usage) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("consumer_down".into())),
                    ("usage".into(), JsonValue::Int(i64::from(usage))),
                ]),
                MacroStep::ConsumerUp(usage) => JsonValue::Object(vec![
                    ("op".into(), JsonValue::String("consumer_up".into())),
                    ("usage".into(), JsonValue::Int(i64::from(usage))),
                ]),
            })
            .collect(),
    );
    JsonValue::Object(vec![
        ("id".into(), JsonValue::String(def.id.clone())),
        ("name".into(), JsonValue::String(def.name.clone())),
        ("steps".into(), steps),
    ])
}

fn macro_from_json(val: &JsonValue) -> Result<MacroDefinition, DomainError> {
    let id = req_str(val, "id")?.to_string();
    let name = req_str(val, "name")?.to_string();
    let raw_steps = val
        .get("steps")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'macros.steps' array".into()))?;
    let mut steps = Vec::with_capacity(raw_steps.len());
    for item in raw_steps {
        let step = match req_str(item, "op")? {
            "key_down" => MacroStep::KeyDown(req_u8(item, "code")?),
            "key_up" => MacroStep::KeyUp(req_u8(item, "code")?),
            "delay_ms" => MacroStep::DelayMs(req_u16(item, "ms")?),
            "mouse_down" => MacroStep::MouseDown(req_u8(item, "button")?),
            "mouse_up" => MacroStep::MouseUp(req_u8(item, "button")?),
            "consumer_down" => MacroStep::ConsumerDown(req_u16(item, "usage")?),
            "consumer_up" => MacroStep::ConsumerUp(req_u16(item, "usage")?),
            other => {
                return Err(DomainError::Storage(format!(
                    "unknown macro step '{other}'"
                )))
            }
        };
        steps.push(step);
    }
    MacroDefinition::new(id, name, steps)
}

pub(crate) fn req_str<'a>(obj: &'a JsonValue, key: &str) -> Result<&'a str, DomainError> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| DomainError::Storage(format!("missing string field '{key}'")))
}

pub(crate) fn req_u8(obj: &JsonValue, key: &str) -> Result<u8, DomainError> {
    let v = obj
        .get(key)
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| DomainError::Storage(format!("missing integer field '{key}'")))?;
    u8::try_from(v).map_err(|_| DomainError::Storage(format!("field '{key}' out of u8 range")))
}

pub(crate) fn req_u16(obj: &JsonValue, key: &str) -> Result<u16, DomainError> {
    let v = obj
        .get(key)
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| DomainError::Storage(format!("missing integer field '{key}'")))?;
    u16::try_from(v).map_err(|_| DomainError::Storage(format!("field '{key}' out of u16 range")))
}
