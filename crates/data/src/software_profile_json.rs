//! Schema-versioned JSON serialization and strict deserialization for [`SoftwareProfile`].

use std::collections::HashSet;

use domain::{
    AcousticDspPreset, AssignmentAction, AssignmentBinding, DomainError, DpiConfig, DpiStage,
    ExtendedLightingEffect, FnInversionState, GameModeConfig, HeadsetEqConfig, HeadsetEqInfo,
    KeyboardLayout, MacroPlaybackMode, MacroStep, PollingRate, RgbColor, SmartShiftConfig,
    SmartShiftMode, SoftwareMacro, SoftwareProfile, WaveDirection, ZoneLightingConfig,
};

use crate::profile_json::{req_str, req_u16, req_u8};
use crate::{parse_json, serialize_json, JsonValue};

/// Current on-disk schema version for `software_profiles.json`.
pub const SOFTWARE_PROFILES_SCHEMA_VERSION: u32 = 1;

const ROOT_KEYS: &[&str] = &["schema_version", "profiles"];
const PROFILE_KEYS: &[&str] = &[
    "id",
    "device_id",
    "name",
    "is_persistent_default",
    "dpi",
    "dpi_shift_stage",
    "angle_snapping",
    "smart_shift",
    "polling_rate_hz",
    "lighting_zones",
    "per_key_theme",
    "keyboard_layout",
    "game_mode",
    "fn_inversion",
    "headset_eq",
    "acoustic_dsp",
    "primary_assignments",
    "gshift_assignments",
    "software_macros",
];

/// Serializes a slice of [`SoftwareProfile`] records into indented schema-versioned UTF-8 JSON.
#[must_use]
pub fn serialize_software_profiles(profiles: &[SoftwareProfile]) -> String {
    let items = JsonValue::Array(profiles.iter().map(software_profile_to_json).collect());
    let root = JsonValue::Object(vec![
        (
            "schema_version".into(),
            JsonValue::Int(i64::from(SOFTWARE_PROFILES_SCHEMA_VERSION)),
        ),
        ("profiles".into(), items),
    ]);
    serialize_json(&root)
}

/// Parses and strictly validates a schema-versioned `software_profiles.json` document.
pub fn deserialize_software_profiles(raw: &str) -> Result<Vec<SoftwareProfile>, DomainError> {
    let root = parse_json(raw)?;
    check_keys(&root, ROOT_KEYS, "software_profiles")?;
    let version = req_u32(&root, "schema_version")?;
    if version != SOFTWARE_PROFILES_SCHEMA_VERSION {
        return Err(DomainError::Storage(format!(
            "unsupported software_profiles schema_version {version} (expected {SOFTWARE_PROFILES_SCHEMA_VERSION})"
        )));
    }
    let raw_profiles = root
        .get("profiles")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'profiles' array".into()))?;
    let mut profiles = Vec::with_capacity(raw_profiles.len());
    let mut seen_ids = HashSet::with_capacity(raw_profiles.len());
    for item in raw_profiles {
        let profile = software_profile_from_json(item)?;
        if !seen_ids.insert(profile.id.clone()) {
            return Err(DomainError::Validation(format!(
                "duplicate software profile id '{}'",
                profile.id
            )));
        }
        profiles.push(profile);
    }
    Ok(profiles)
}

/// Encodes a single [`SoftwareProfile`] into a [`JsonValue`].
#[must_use]
pub fn software_profile_to_json(profile: &SoftwareProfile) -> JsonValue {
    let mut fields = vec![
        ("id".into(), JsonValue::String(profile.id.clone())),
        (
            "device_id".into(),
            JsonValue::String(profile.device_id.clone()),
        ),
        ("name".into(), JsonValue::String(profile.name.clone())),
        (
            "is_persistent_default".into(),
            JsonValue::Bool(profile.is_persistent_default),
        ),
        (
            "keyboard_layout".into(),
            JsonValue::String(profile.keyboard_layout.as_str().into()),
        ),
        (
            "lighting_zones".into(),
            JsonValue::Array(profile.lighting_zones.iter().map(zone_to_json).collect()),
        ),
        (
            "primary_assignments".into(),
            JsonValue::Array(
                profile
                    .primary_assignments
                    .iter()
                    .map(assignment_to_json)
                    .collect(),
            ),
        ),
        (
            "gshift_assignments".into(),
            JsonValue::Array(
                profile
                    .gshift_assignments
                    .iter()
                    .map(assignment_to_json)
                    .collect(),
            ),
        ),
        (
            "software_macros".into(),
            JsonValue::Array(
                profile
                    .software_macros
                    .iter()
                    .map(software_macro_to_json)
                    .collect(),
            ),
        ),
    ];

    if let Some(dpi) = &profile.dpi {
        fields.push(("dpi".into(), dpi_to_json(dpi)));
    }
    if let Some(shift) = profile.dpi_shift_stage {
        fields.push(("dpi_shift_stage".into(), JsonValue::Int(i64::from(shift))));
    }
    if let Some(snap) = profile.angle_snapping {
        fields.push(("angle_snapping".into(), JsonValue::Bool(snap)));
    }
    if let Some(ss) = &profile.smart_shift {
        fields.push(("smart_shift".into(), smart_shift_to_json(ss)));
    }
    if let Some(rate) = profile.polling_rate {
        fields.push((
            "polling_rate_hz".into(),
            JsonValue::Int(i64::from(rate.as_hz())),
        ));
    }
    if let Some(theme) = &profile.per_key_theme {
        fields.push(("per_key_theme".into(), JsonValue::String(theme.clone())));
    }
    if let Some(gm) = &profile.game_mode {
        fields.push(("game_mode".into(), game_mode_to_json(gm)));
    }
    if let Some(fn_inv) = &profile.fn_inversion {
        fields.push(("fn_inversion".into(), fn_inversion_to_json(fn_inv)));
    }
    if let Some(eq) = &profile.headset_eq {
        fields.push(("headset_eq".into(), headset_eq_to_json(eq)));
    }
    if let Some(dsp) = &profile.acoustic_dsp {
        fields.push(("acoustic_dsp".into(), acoustic_dsp_to_json(dsp)));
    }

    JsonValue::Object(fields)
}

/// Decodes and validates a single [`SoftwareProfile`] from a [`JsonValue`].
pub fn software_profile_from_json(val: &JsonValue) -> Result<SoftwareProfile, DomainError> {
    check_keys(val, PROFILE_KEYS, "software_profile")?;
    let id = req_str(val, "id")?.to_string();
    let device_id = req_str(val, "device_id")?.to_string();
    let name = req_str(val, "name")?.to_string();
    let is_persistent_default = opt_bool(val, "is_persistent_default")?.unwrap_or(false);
    let keyboard_layout = match opt_str(val, "keyboard_layout")? {
        Some(raw) => KeyboardLayout::parse(raw)?,
        None => KeyboardLayout::default(),
    };
    let dpi = match val.get("dpi") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(dpi_from_json(obj)?),
    };
    let dpi_shift_stage = opt_u8(val, "dpi_shift_stage")?;
    let angle_snapping = opt_bool(val, "angle_snapping")?;
    let smart_shift = match val.get("smart_shift") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(smart_shift_from_json(obj)?),
    };
    let polling_rate = match opt_u16(val, "polling_rate_hz")? {
        Some(hz) => Some(PollingRate::from_hz(hz)?),
        None => None,
    };
    let lighting_zones = opt_array(val, "lighting_zones", zone_from_json)?;
    let per_key_theme = opt_str(val, "per_key_theme")?.map(ToString::to_string);
    let game_mode = match val.get("game_mode") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(game_mode_from_json(obj)?),
    };
    let fn_inversion = match val.get("fn_inversion") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(fn_inversion_from_json(obj)?),
    };
    let headset_eq = match val.get("headset_eq") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(headset_eq_from_json(obj)?),
    };
    let acoustic_dsp = match val.get("acoustic_dsp") {
        Some(JsonValue::Null) | None => None,
        Some(obj) => Some(acoustic_dsp_from_json(obj)?),
    };
    let primary_assignments = opt_array(val, "primary_assignments", assignment_from_json)?;
    let gshift_assignments = opt_array(val, "gshift_assignments", assignment_from_json)?;
    let software_macros = opt_array(val, "software_macros", software_macro_from_json)?;

    let profile = SoftwareProfile {
        id,
        device_id,
        name,
        is_persistent_default,
        dpi,
        dpi_shift_stage,
        angle_snapping,
        smart_shift,
        polling_rate,
        lighting_zones,
        per_key_theme,
        keyboard_layout,
        game_mode,
        fn_inversion,
        headset_eq,
        acoustic_dsp,
        primary_assignments,
        gshift_assignments,
        software_macros,
    };
    profile.validate()?;
    Ok(profile)
}

fn dpi_to_json(cfg: &DpiConfig) -> JsonValue {
    JsonValue::Object(vec![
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
    ])
}

fn dpi_from_json(obj: &JsonValue) -> Result<DpiConfig, DomainError> {
    check_keys(obj, &["active_stage", "stages"], "dpi")?;
    let active_stage = req_u8(obj, "active_stage")?;
    let raw_stages = obj
        .get("stages")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'dpi.stages' array".into()))?;
    let mut stages = Vec::with_capacity(raw_stages.len());
    for item in raw_stages {
        check_keys(item, &["index", "x", "y"], "dpi.stage")?;
        stages.push(DpiStage::new(
            req_u8(item, "index")?,
            req_u16(item, "x")?,
            req_u16(item, "y")?,
        )?);
    }
    DpiConfig::new(active_stage, stages)
}

fn smart_shift_to_json(cfg: &SmartShiftConfig) -> JsonValue {
    JsonValue::Object(vec![
        ("mode".into(), JsonValue::String(cfg.mode.as_str().into())),
        (
            "auto_disengage_threshold".into(),
            JsonValue::Int(i64::from(cfg.auto_disengage_threshold)),
        ),
    ])
}

fn smart_shift_from_json(obj: &JsonValue) -> Result<SmartShiftConfig, DomainError> {
    check_keys(obj, &["mode", "auto_disengage_threshold"], "smart_shift")?;
    SmartShiftConfig::new(
        SmartShiftMode::parse(req_str(obj, "mode")?)?,
        req_u8(obj, "auto_disengage_threshold")?,
    )
}

fn zone_to_json(zone: &ZoneLightingConfig) -> JsonValue {
    let effect = match zone.effect {
        ExtendedLightingEffect::Off => {
            JsonValue::Object(vec![("mode".into(), JsonValue::String("off".into()))])
        }
        ExtendedLightingEffect::Static { color } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("static".into())),
            ("color".into(), JsonValue::String(color.to_string())),
        ]),
        ExtendedLightingEffect::Breathing { color, period_ms } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("breathing".into())),
            ("color".into(), JsonValue::String(color.to_string())),
            ("period_ms".into(), JsonValue::Int(i64::from(period_ms))),
        ]),
        ExtendedLightingEffect::ColorCycle { period_ms } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("color_cycle".into())),
            ("period_ms".into(), JsonValue::Int(i64::from(period_ms))),
        ]),
        ExtendedLightingEffect::Wave {
            direction,
            speed_ms,
        } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("wave".into())),
            (
                "direction".into(),
                JsonValue::String(direction.as_str().into()),
            ),
            ("speed_ms".into(), JsonValue::Int(i64::from(speed_ms))),
        ]),
        ExtendedLightingEffect::Starlight {
            color,
            sky_color,
            speed_ms,
        } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("starlight".into())),
            ("color".into(), JsonValue::String(color.to_string())),
            ("sky_color".into(), JsonValue::String(sky_color.to_string())),
            ("speed_ms".into(), JsonValue::Int(i64::from(speed_ms))),
        ]),
        ExtendedLightingEffect::Ripple { color, speed_ms } => JsonValue::Object(vec![
            ("mode".into(), JsonValue::String("ripple".into())),
            ("color".into(), JsonValue::String(color.to_string())),
            ("speed_ms".into(), JsonValue::Int(i64::from(speed_ms))),
        ]),
        ExtendedLightingEffect::ScreenSampler => JsonValue::Object(vec![(
            "mode".into(),
            JsonValue::String("screen_sampler".into()),
        )]),
        ExtendedLightingEffect::AudioVisualizer => JsonValue::Object(vec![(
            "mode".into(),
            JsonValue::String("audio_visualizer".into()),
        )]),
    };
    let mut fields = vec![
        ("zone_id".into(), JsonValue::Int(i64::from(zone.zone_id))),
        (
            "brightness".into(),
            JsonValue::Int(i64::from(zone.brightness)),
        ),
        ("effect".into(), effect),
    ];
    if let Some(secs) = zone.inactivity_dim_secs {
        fields.push((
            "inactivity_dim_secs".into(),
            JsonValue::Int(i64::from(secs)),
        ));
    }
    JsonValue::Object(fields)
}

fn zone_from_json(obj: &JsonValue) -> Result<ZoneLightingConfig, DomainError> {
    check_keys(
        obj,
        &["zone_id", "brightness", "effect", "inactivity_dim_secs"],
        "lighting_zone",
    )?;
    let zone_id = req_u8(obj, "zone_id")?;
    let brightness = req_u8(obj, "brightness")?;
    let inactivity_dim_secs = opt_u16(obj, "inactivity_dim_secs")?;
    let eff = obj
        .get("effect")
        .ok_or_else(|| DomainError::Storage("missing 'lighting_zone.effect'".into()))?;
    let mode = req_str(eff, "mode")?;
    let effect = match mode {
        "off" => {
            check_keys(eff, &["mode"], "lighting_zone.effect")?;
            ExtendedLightingEffect::Off
        }
        "static" => {
            check_keys(eff, &["mode", "color"], "lighting_zone.effect")?;
            ExtendedLightingEffect::Static {
                color: RgbColor::parse_hex(req_str(eff, "color")?)?,
            }
        }
        "breathing" => {
            check_keys(eff, &["mode", "color", "period_ms"], "lighting_zone.effect")?;
            ExtendedLightingEffect::Breathing {
                color: RgbColor::parse_hex(req_str(eff, "color")?)?,
                period_ms: req_u16(eff, "period_ms")?,
            }
        }
        "color_cycle" => {
            check_keys(eff, &["mode", "period_ms"], "lighting_zone.effect")?;
            ExtendedLightingEffect::ColorCycle {
                period_ms: req_u16(eff, "period_ms")?,
            }
        }
        "wave" => {
            check_keys(
                eff,
                &["mode", "direction", "speed_ms"],
                "lighting_zone.effect",
            )?;
            ExtendedLightingEffect::Wave {
                direction: WaveDirection::parse(req_str(eff, "direction")?)?,
                speed_ms: req_u16(eff, "speed_ms")?,
            }
        }
        "starlight" => {
            check_keys(
                eff,
                &["mode", "color", "sky_color", "speed_ms"],
                "lighting_zone.effect",
            )?;
            ExtendedLightingEffect::Starlight {
                color: RgbColor::parse_hex(req_str(eff, "color")?)?,
                sky_color: RgbColor::parse_hex(req_str(eff, "sky_color")?)?,
                speed_ms: req_u16(eff, "speed_ms")?,
            }
        }
        "ripple" => {
            check_keys(eff, &["mode", "color", "speed_ms"], "lighting_zone.effect")?;
            ExtendedLightingEffect::Ripple {
                color: RgbColor::parse_hex(req_str(eff, "color")?)?,
                speed_ms: req_u16(eff, "speed_ms")?,
            }
        }
        "screen_sampler" => {
            check_keys(eff, &["mode"], "lighting_zone.effect")?;
            ExtendedLightingEffect::ScreenSampler
        }
        "audio_visualizer" => {
            check_keys(eff, &["mode"], "lighting_zone.effect")?;
            ExtendedLightingEffect::AudioVisualizer
        }
        other => {
            return Err(DomainError::Storage(format!(
                "unknown extended lighting mode '{other}'"
            )));
        }
    };
    ZoneLightingConfig::new(zone_id, effect, brightness, inactivity_dim_secs)
}

fn game_mode_to_json(gm: &GameModeConfig) -> JsonValue {
    JsonValue::Object(vec![
        (
            "disabled_mask".into(),
            JsonValue::Int(i64::from(gm.disabled_mask())),
        ),
        (
            "disabled_usages".into(),
            JsonValue::Array(
                gm.disabled_usages()
                    .iter()
                    .map(|&u| JsonValue::Int(i64::from(u)))
                    .collect(),
            ),
        ),
    ])
}

fn game_mode_from_json(obj: &JsonValue) -> Result<GameModeConfig, DomainError> {
    check_keys(obj, &["disabled_mask", "disabled_usages"], "game_mode")?;
    let mask = req_u8(obj, "disabled_mask")?;
    let usages = opt_array(obj, "disabled_usages", |v| {
        v.as_i64()
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| DomainError::Storage("invalid game_mode usage".into()))
    })?;
    GameModeConfig::new(mask, usages)
}

fn fn_inversion_to_json(state: &FnInversionState) -> JsonValue {
    let mut fields = vec![("inverted".into(), JsonValue::Bool(state.inverted))];
    if let Some(d) = state.default_inverted {
        fields.push(("default_inverted".into(), JsonValue::Bool(d)));
    }
    if let Some(h) = state.host_index {
        fields.push(("host_index".into(), JsonValue::Int(i64::from(h))));
    }
    if let Some(c) = state.capabilities {
        fields.push(("capabilities".into(), JsonValue::Int(i64::from(c))));
    }
    JsonValue::Object(fields)
}

fn fn_inversion_from_json(obj: &JsonValue) -> Result<FnInversionState, DomainError> {
    check_keys(
        obj,
        &["inverted", "default_inverted", "host_index", "capabilities"],
        "fn_inversion",
    )?;
    let inverted = obj
        .get("inverted")
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| DomainError::Storage("missing bool field 'inverted'".into()))?;
    Ok(FnInversionState {
        inverted,
        default_inverted: opt_bool(obj, "default_inverted")?,
        host_index: opt_u8(obj, "host_index")?,
        capabilities: opt_u8(obj, "capabilities")?,
    })
}

fn headset_eq_to_json(eq: &HeadsetEqConfig) -> JsonValue {
    JsonValue::Object(vec![
        (
            "band_count".into(),
            JsonValue::Int(i64::from(eq.info.band_count)),
        ),
        ("db_min".into(), JsonValue::Int(i64::from(eq.info.db_min))),
        ("db_max".into(), JsonValue::Int(i64::from(eq.info.db_max))),
        (
            "frequencies_hz".into(),
            JsonValue::Array(
                eq.info
                    .frequencies_hz
                    .iter()
                    .map(|&f| JsonValue::Int(i64::from(f)))
                    .collect(),
            ),
        ),
        (
            "gains_db".into(),
            JsonValue::Array(
                eq.gains_db
                    .iter()
                    .map(|&g| JsonValue::Int(i64::from(g)))
                    .collect(),
            ),
        ),
    ])
}

fn headset_eq_from_json(obj: &JsonValue) -> Result<HeadsetEqConfig, DomainError> {
    check_keys(
        obj,
        &[
            "band_count",
            "db_min",
            "db_max",
            "frequencies_hz",
            "gains_db",
        ],
        "headset_eq",
    )?;
    let band_count = req_u8(obj, "band_count")?;
    let db_min = req_i8(obj, "db_min")?;
    let db_max = req_i8(obj, "db_max")?;
    let freqs = obj
        .get("frequencies_hz")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'frequencies_hz' array".into()))?
        .iter()
        .map(|v| {
            v.as_i64()
                .and_then(|n| u16::try_from(n).ok())
                .ok_or_else(|| DomainError::Storage("invalid frequency_hz".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let gains = obj
        .get("gains_db")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'gains_db' array".into()))?
        .iter()
        .map(|v| {
            v.as_i64()
                .and_then(|n| i8::try_from(n).ok())
                .ok_or_else(|| DomainError::Storage("invalid gain_db".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let info = HeadsetEqInfo::new(band_count, db_min, db_max, freqs)?;
    HeadsetEqConfig::new(info, gains)
}

fn acoustic_dsp_to_json(dsp: &AcousticDspPreset) -> JsonValue {
    JsonValue::Object(vec![
        ("name".into(), JsonValue::String(dsp.name.clone())),
        (
            "mic_gain_db".into(),
            JsonValue::Int(i64::from(dsp.mic_gain_db)),
        ),
        (
            "high_pass_hz".into(),
            JsonValue::Int(i64::from(dsp.high_pass_hz)),
        ),
        (
            "noise_gate_db".into(),
            JsonValue::Int(i64::from(dsp.noise_gate_db)),
        ),
        (
            "compressor_ratio".into(),
            JsonValue::Int(i64::from(dsp.compressor_ratio)),
        ),
        (
            "de_esser_level".into(),
            JsonValue::Int(i64::from(dsp.de_esser_level)),
        ),
        (
            "eq_bands_db".into(),
            JsonValue::Array(
                dsp.eq_bands_db
                    .iter()
                    .map(|&g| JsonValue::Int(i64::from(g)))
                    .collect(),
            ),
        ),
    ])
}

fn acoustic_dsp_from_json(obj: &JsonValue) -> Result<AcousticDspPreset, DomainError> {
    check_keys(
        obj,
        &[
            "name",
            "mic_gain_db",
            "high_pass_hz",
            "noise_gate_db",
            "compressor_ratio",
            "de_esser_level",
            "eq_bands_db",
        ],
        "acoustic_dsp",
    )?;
    let name = req_str(obj, "name")?;
    let mic_gain_db = req_i8(obj, "mic_gain_db")?;
    let high_pass_hz = req_u16(obj, "high_pass_hz")?;
    let noise_gate_db = req_i8(obj, "noise_gate_db")?;
    let compressor_ratio = req_u8(obj, "compressor_ratio")?;
    let de_esser_level = req_u8(obj, "de_esser_level")?;
    let raw_bands = obj
        .get("eq_bands_db")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| DomainError::Storage("missing 'eq_bands_db' array".into()))?;
    if raw_bands.len() != 10 {
        return Err(DomainError::Validation(format!(
            "acoustic_dsp.eq_bands_db must have exactly 10 entries, got {}",
            raw_bands.len()
        )));
    }
    let mut eq_bands_db = [0i8; 10];
    for (idx, val) in raw_bands.iter().enumerate() {
        eq_bands_db[idx] = val
            .as_i64()
            .and_then(|n| i8::try_from(n).ok())
            .ok_or_else(|| DomainError::Storage("invalid eq_bands_db entry".into()))?;
    }
    AcousticDspPreset::new(
        name,
        mic_gain_db,
        high_pass_hz,
        noise_gate_db,
        compressor_ratio,
        de_esser_level,
        eq_bands_db,
    )
}

fn assignment_to_json(binding: &AssignmentBinding) -> JsonValue {
    let action = match &binding.action {
        AssignmentAction::Default => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("default".into()))])
        }
        AssignmentAction::Disabled => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("disabled".into()))])
        }
        AssignmentAction::Keystroke { modifiers, usage } => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("keystroke".into())),
            ("modifiers".into(), JsonValue::Int(i64::from(*modifiers))),
            ("usage".into(), JsonValue::Int(i64::from(*usage))),
        ]),
        AssignmentAction::MouseButton(btn) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("mouse_button".into())),
            ("button".into(), JsonValue::Int(i64::from(*btn))),
        ]),
        AssignmentAction::MacroRef(id) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("macro_ref".into())),
            ("id".into(), JsonValue::String(id.clone())),
        ]),
        AssignmentAction::DpiShift => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("dpi_shift".into()))])
        }
        AssignmentAction::GShift => {
            JsonValue::Object(vec![("type".into(), JsonValue::String("g_shift".into()))])
        }
        AssignmentAction::MediaControl(usage) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("media_control".into())),
            ("usage".into(), JsonValue::Int(i64::from(*usage))),
        ]),
        AssignmentAction::SystemCommand(cmd) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("system_command".into())),
            ("command".into(), JsonValue::String(cmd.clone())),
        ]),
        AssignmentAction::TextSnippet(text) => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("text_snippet".into())),
            ("text".into(), JsonValue::String(text.clone())),
        ]),
        AssignmentAction::LaunchApp { path, args } => JsonValue::Object(vec![
            ("type".into(), JsonValue::String("launch_app".into())),
            ("path".into(), JsonValue::String(path.clone())),
            (
                "args".into(),
                JsonValue::Array(args.iter().cloned().map(JsonValue::String).collect()),
            ),
        ]),
    };
    JsonValue::Object(vec![
        (
            "control_id".into(),
            JsonValue::Int(i64::from(binding.control_id)),
        ),
        ("action".into(), action),
    ])
}

fn assignment_from_json(obj: &JsonValue) -> Result<AssignmentBinding, DomainError> {
    check_keys(obj, &["control_id", "action"], "assignment")?;
    let control_id = req_u16(obj, "control_id")?;
    let act = obj
        .get("action")
        .ok_or_else(|| DomainError::Storage("missing 'assignment.action'".into()))?;
    let action = match req_str(act, "type")? {
        "default" => {
            check_keys(act, &["type"], "assignment.action")?;
            AssignmentAction::Default
        }
        "disabled" => {
            check_keys(act, &["type"], "assignment.action")?;
            AssignmentAction::Disabled
        }
        "keystroke" => {
            check_keys(act, &["type", "modifiers", "usage"], "assignment.action")?;
            AssignmentAction::Keystroke {
                modifiers: req_u8(act, "modifiers")?,
                usage: req_u8(act, "usage")?,
            }
        }
        "mouse_button" => {
            check_keys(act, &["type", "button"], "assignment.action")?;
            AssignmentAction::MouseButton(req_u8(act, "button")?)
        }
        "macro_ref" => {
            check_keys(act, &["type", "id"], "assignment.action")?;
            AssignmentAction::MacroRef(req_str(act, "id")?.to_string())
        }
        "dpi_shift" => {
            check_keys(act, &["type"], "assignment.action")?;
            AssignmentAction::DpiShift
        }
        "g_shift" => {
            check_keys(act, &["type"], "assignment.action")?;
            AssignmentAction::GShift
        }
        "media_control" => {
            check_keys(act, &["type", "usage"], "assignment.action")?;
            AssignmentAction::MediaControl(req_u16(act, "usage")?)
        }
        "system_command" => {
            check_keys(act, &["type", "command"], "assignment.action")?;
            AssignmentAction::SystemCommand(req_str(act, "command")?.to_string())
        }
        "text_snippet" => {
            check_keys(act, &["type", "text"], "assignment.action")?;
            AssignmentAction::TextSnippet(req_str(act, "text")?.to_string())
        }
        "launch_app" => {
            check_keys(act, &["type", "path", "args"], "assignment.action")?;
            let path = req_str(act, "path")?.to_string();
            let args = match act.get("args") {
                Some(JsonValue::Array(items)) => items
                    .iter()
                    .map(|v| {
                        v.as_str().map(ToString::to_string).ok_or_else(|| {
                            DomainError::Storage("launch_app arg must be string".into())
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
                Some(_) => {
                    return Err(DomainError::Storage(
                        "launch_app.args must be an array".into(),
                    ))
                }
            };
            AssignmentAction::LaunchApp { path, args }
        }
        other => {
            return Err(DomainError::Storage(format!(
                "unknown assignment action '{other}'"
            )));
        }
    };
    AssignmentBinding::new(control_id, action)
}

fn software_macro_to_json(mac: &SoftwareMacro) -> JsonValue {
    let mut fields = vec![
        ("id".into(), JsonValue::String(mac.id.clone())),
        ("name".into(), JsonValue::String(mac.name.clone())),
        (
            "playback_mode".into(),
            JsonValue::String(mac.playback_mode.as_str().into()),
        ),
        (
            "repeat_delay_ms".into(),
            JsonValue::Int(i64::from(mac.repeat_delay_ms)),
        ),
        (
            "steps".into(),
            JsonValue::Array(mac.steps.iter().map(macro_step_to_json).collect()),
        ),
    ];
    if let MacroPlaybackMode::Sequence {
        press,
        while_held,
        release,
    } = &mac.playback_mode
    {
        fields.push((
            "sequence".into(),
            JsonValue::Object(vec![
                (
                    "press".into(),
                    JsonValue::Array(press.iter().map(macro_step_to_json).collect()),
                ),
                (
                    "while_held".into(),
                    JsonValue::Array(while_held.iter().map(macro_step_to_json).collect()),
                ),
                (
                    "release".into(),
                    JsonValue::Array(release.iter().map(macro_step_to_json).collect()),
                ),
            ]),
        ));
    }
    JsonValue::Object(fields)
}

fn software_macro_from_json(obj: &JsonValue) -> Result<SoftwareMacro, DomainError> {
    const BASE_KEYS: &[&str] = &["id", "name", "playback_mode", "repeat_delay_ms", "steps"];
    const SEQUENCE_KEYS: &[&str] = &[
        "id",
        "name",
        "playback_mode",
        "repeat_delay_ms",
        "steps",
        "sequence",
    ];
    let mode_tag = req_str(obj, "playback_mode")?;
    let mode = match mode_tag {
        "no_repeat" => {
            check_keys(obj, BASE_KEYS, "software_macro")?;
            MacroPlaybackMode::NoRepeat
        }
        "repeat_while_holding" => {
            check_keys(obj, BASE_KEYS, "software_macro")?;
            MacroPlaybackMode::RepeatWhileHolding
        }
        "toggle" => {
            check_keys(obj, BASE_KEYS, "software_macro")?;
            MacroPlaybackMode::Toggle
        }
        "sequence" => {
            check_keys(obj, SEQUENCE_KEYS, "software_macro")?;
            let seq = obj
                .get("sequence")
                .ok_or_else(|| DomainError::Storage("missing 'sequence' object".into()))?;
            check_keys(seq, &["press", "while_held", "release"], "sequence")?;
            MacroPlaybackMode::Sequence {
                press: opt_array(seq, "press", macro_step_from_json)?,
                while_held: opt_array(seq, "while_held", macro_step_from_json)?,
                release: opt_array(seq, "release", macro_step_from_json)?,
            }
        }
        other => {
            return Err(DomainError::Storage(format!(
                "unknown macro playback_mode '{other}'"
            )));
        }
    };
    let id = req_str(obj, "id")?.to_string();
    let name = req_str(obj, "name")?.to_string();
    let repeat_delay_ms = opt_u16(obj, "repeat_delay_ms")?.unwrap_or(0);
    let steps = opt_array(obj, "steps", macro_step_from_json)?;
    SoftwareMacro::new(id, name, mode, steps, repeat_delay_ms)
}

fn macro_step_to_json(step: &MacroStep) -> JsonValue {
    match *step {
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
    }
}

fn macro_step_from_json(item: &JsonValue) -> Result<MacroStep, DomainError> {
    match req_str(item, "op")? {
        "key_down" => {
            check_keys(item, &["op", "code"], "macro_step")?;
            Ok(MacroStep::KeyDown(req_u8(item, "code")?))
        }
        "key_up" => {
            check_keys(item, &["op", "code"], "macro_step")?;
            Ok(MacroStep::KeyUp(req_u8(item, "code")?))
        }
        "delay_ms" => {
            check_keys(item, &["op", "ms"], "macro_step")?;
            Ok(MacroStep::DelayMs(req_u16(item, "ms")?))
        }
        "mouse_down" => {
            check_keys(item, &["op", "button"], "macro_step")?;
            Ok(MacroStep::MouseDown(req_u8(item, "button")?))
        }
        "mouse_up" => {
            check_keys(item, &["op", "button"], "macro_step")?;
            Ok(MacroStep::MouseUp(req_u8(item, "button")?))
        }
        "consumer_down" => {
            check_keys(item, &["op", "usage"], "macro_step")?;
            Ok(MacroStep::ConsumerDown(req_u16(item, "usage")?))
        }
        "consumer_up" => {
            check_keys(item, &["op", "usage"], "macro_step")?;
            Ok(MacroStep::ConsumerUp(req_u16(item, "usage")?))
        }
        other => Err(DomainError::Storage(format!(
            "unknown macro step '{other}'"
        ))),
    }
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

fn req_u32(obj: &JsonValue, key: &str) -> Result<u32, DomainError> {
    let v = obj
        .get(key)
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| DomainError::Storage(format!("missing integer field '{key}'")))?;
    u32::try_from(v).map_err(|_| DomainError::Storage(format!("field '{key}' out of u32 range")))
}

fn req_i8(obj: &JsonValue, key: &str) -> Result<i8, DomainError> {
    let v = obj
        .get(key)
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| DomainError::Storage(format!("missing integer field '{key}'")))?;
    i8::try_from(v).map_err(|_| DomainError::Storage(format!("field '{key}' out of i8 range")))
}

fn opt_u8(obj: &JsonValue, key: &str) -> Result<Option<u8>, DomainError> {
    match obj.get(key) {
        Some(JsonValue::Null) | None => Ok(None),
        Some(v) => v
            .as_i64()
            .and_then(|n| u8::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| DomainError::Storage(format!("invalid u8 field '{key}'"))),
    }
}

fn opt_u16(obj: &JsonValue, key: &str) -> Result<Option<u16>, DomainError> {
    match obj.get(key) {
        Some(JsonValue::Null) | None => Ok(None),
        Some(v) => v
            .as_i64()
            .and_then(|n| u16::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| DomainError::Storage(format!("invalid u16 field '{key}'"))),
    }
}

fn opt_bool(obj: &JsonValue, key: &str) -> Result<Option<bool>, DomainError> {
    match obj.get(key) {
        Some(JsonValue::Null) | None => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| DomainError::Storage(format!("invalid bool field '{key}'"))),
    }
}

fn opt_str<'a>(obj: &'a JsonValue, key: &str) -> Result<Option<&'a str>, DomainError> {
    match obj.get(key) {
        Some(JsonValue::Null) | None => Ok(None),
        Some(v) => v
            .as_str()
            .map(Some)
            .ok_or_else(|| DomainError::Storage(format!("invalid string field '{key}'"))),
    }
}

fn opt_array<T, F>(obj: &JsonValue, key: &str, decode: F) -> Result<Vec<T>, DomainError>
where
    F: Fn(&JsonValue) -> Result<T, DomainError>,
{
    match obj.get(key) {
        Some(JsonValue::Null) | None => Ok(Vec::new()),
        Some(JsonValue::Array(items)) => items.iter().map(decode).collect(),
        Some(_) => Err(DomainError::Storage(format!(
            "field '{key}' must be an array"
        ))),
    }
}
