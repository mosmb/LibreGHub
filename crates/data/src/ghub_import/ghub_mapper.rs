//! Maps parsed Logitech G HUB JSON structures into LibreGHub domain models.

use std::collections::{HashMap, HashSet};

use domain::{
    AcousticDspPreset, AppProfileRule, ButtonAction, ButtonMapping, CustomPerKeyTheme, DpiConfig,
    DpiStage, FullImportReport, HeadsetEqConfig, HeadsetEqInfo, ImportReport, ImportWarning,
    ImportedHeadsetEq, ImportedPerKeyLayout, ImportedProfile, KeyLedColor, LightingConfig,
    LightingEffect, MacroPlaybackMode, MacroStep, OnboardProfile, PollingRate, RgbColor,
    SoftwareMacro, STANDARD_EQ_FREQUENCIES_HZ,
};

use crate::ghub_import::device_matcher::match_ghub_device;
use crate::JsonValue;

/// Maps a parsed G HUB `settings.db` JSON root into a full parity [`FullImportReport`].
#[must_use]
pub fn map_ghub_json_full(
    root: &JsonValue,
    source_label: String,
    source_bytes: usize,
) -> FullImportReport {
    let report = map_ghub_json(root, source_label, source_bytes);
    let cards = extract_collection(root, "cards");
    let raw_profiles = extract_collection(root, "profiles");
    let macros = extract_ghub_macros(root, &cards);
    let per_key_layouts = extract_ghub_per_key_layouts(root, &cards, &raw_profiles);
    let headset_eqs = extract_ghub_headset_eqs(root, &cards, &raw_profiles);
    let auto_switch_rules = extract_ghub_auto_switch_rules(root, &raw_profiles, &report.profiles);

    FullImportReport {
        report,
        macros,
        per_key_layouts,
        headset_eqs,
        auto_switch_rules,
    }
}

/// Maps a parsed G HUB `settings.db` JSON root into an [`ImportReport`].
#[must_use]
pub fn map_ghub_json(root: &JsonValue, source_label: String, source_bytes: usize) -> ImportReport {
    let mut warnings = Vec::new();
    let mut skipped_count = 0usize;
    let mut profiles_out = Vec::new();

    let cards = extract_collection(root, "cards");
    let mut cards_by_id: HashMap<String, usize> = HashMap::new();
    let mut cards_by_profile: HashMap<String, Vec<usize>> = HashMap::new();
    let mut referenced_or_mapped_cards: HashSet<usize> = HashSet::new();

    for (idx, card) in cards.iter().enumerate() {
        if let Some(id) = card.get("id").and_then(JsonValue::as_str) {
            cards_by_id.insert(id.to_string(), idx);
        }
        if let Some(pid) = first_str(card, &["profileId", "profile_id"]) {
            cards_by_profile
                .entry(pid.to_string())
                .or_default()
                .push(idx);
        }
    }

    let raw_profiles = extract_collection(root, "profiles");
    let mut next_slot_by_device: HashMap<String, u8> = HashMap::new();
    let mut unknown_models_warned: HashSet<String> = HashSet::new();

    for raw_profile in &raw_profiles {
        if !matches!(raw_profile, JsonValue::Object(_)) {
            skipped_count += 1;
            warnings.push(ImportWarning::skipped_entry(
                "Skipped non-object entry in profiles list.",
                None,
            ));
            continue;
        }

        let profile_id = first_str(raw_profile, &["id", "profileId"]);
        let name = first_str(raw_profile, &["name", "profileName"])
            .unwrap_or("Imported Profile")
            .to_string();
        let enabled = raw_profile
            .get("activeForApplication")
            .or_else(|| raw_profile.get("enabled"))
            .and_then(JsonValue::as_bool)
            .unwrap_or(true);

        let mut linked_cards: Vec<(Option<usize>, &JsonValue)> = Vec::new();
        let mut seen_card_indices: HashSet<usize> = HashSet::new();
        let mut seen_card_ids: HashSet<String> = HashSet::new();

        if let Some(pid) = profile_id {
            if let Some(list) = cards_by_profile.get(pid) {
                for &idx in list {
                    push_unique_card(
                        Some(idx),
                        cards[idx],
                        &mut linked_cards,
                        &mut seen_card_indices,
                        &mut seen_card_ids,
                    );
                }
            }
        }
        if let Some(refs) = raw_profile.get("assignments").and_then(JsonValue::as_array) {
            for entry in refs {
                if let Some(cid) = first_str(entry, &["cardId", "card_id"]) {
                    if let Some(&idx) = cards_by_id.get(cid) {
                        push_unique_card(
                            Some(idx),
                            cards[idx],
                            &mut linked_cards,
                            &mut seen_card_indices,
                            &mut seen_card_ids,
                        );
                    }
                }
            }
        }
        if let Some(embedded) = raw_profile.get("cards").and_then(JsonValue::as_array) {
            for card in embedded {
                push_unique_card(
                    None,
                    card,
                    &mut linked_cards,
                    &mut seen_card_indices,
                    &mut seen_card_ids,
                );
            }
        }

        let raw_model = first_str(
            raw_profile,
            &["deviceModel", "deviceSignature", "model", "deviceId"],
        )
        .or_else(|| {
            linked_cards
                .iter()
                .find_map(|(_, card)| first_str(card, &["deviceModel", "deviceSignature", "model"]))
        });
        let raw_type = first_str(raw_profile, &["deviceType", "category"]).or_else(|| {
            linked_cards
                .iter()
                .find_map(|(_, card)| first_str(card, &["deviceType", "category"]))
        });

        let matched = match_ghub_device(raw_model, raw_type);
        if matched.is_unknown {
            let label = raw_model.unwrap_or("unknown");
            if unknown_models_warned.insert(label.to_string()) {
                warnings.push(ImportWarning::unknown_device(label));
            }
        }

        let slot_entry = next_slot_by_device
            .entry(matched.device_id.clone())
            .or_insert(0);
        let slot = *slot_entry;
        *slot_entry = slot_entry.saturating_add(1);

        let mut profile = OnboardProfile::new(slot, name.clone());
        profile.enabled = enabled;

        if let Some(ptr) = raw_profile.get("pointerSettings") {
            apply_pointer_settings(ptr, &name, &mut profile, &mut warnings);
        }
        if let Some(light) = raw_profile.get("lightingSettings") {
            if let Some(cfg) = parse_lighting_settings(light, &name, &mut warnings) {
                profile.lighting.push(cfg);
            }
        }

        for (card_idx, card) in linked_cards {
            if let Some(idx) = card_idx {
                referenced_or_mapped_cards.insert(idx);
            }
            apply_card(card, &name, &mut profile, &mut warnings, &mut skipped_count);
        }

        profiles_out.push(ImportedProfile {
            device_id: matched.device_id,
            device_name: matched.device_name,
            device_kind: matched.device_kind,
            source_model_id: raw_model.map(ToString::to_string),
            profile,
        });
    }

    // Warn about unlinked V2-only or unrecognized top-level cards.
    for (idx, card) in cards.iter().enumerate() {
        if referenced_or_mapped_cards.contains(&idx) {
            continue;
        }
        let card_id = card.get("id").and_then(JsonValue::as_str);
        let attr = first_str(card, &["attribute", "type", "category"]).unwrap_or("UNKNOWN");
        if !is_supported_card_attribute(attr) {
            skipped_count += 1;
            warnings.push(ImportWarning::unsupported_card(
                attr,
                card_id.map(ToString::to_string),
            ));
        }
    }

    ImportReport {
        source_label,
        profiles: profiles_out,
        warnings,
        skipped_count,
        wal_detected: false,
        source_bytes,
    }
}

fn extract_collection<'a>(root: &'a JsonValue, key: &str) -> Vec<&'a JsonValue> {
    match root.get(key) {
        Some(JsonValue::Array(items)) => items.iter().collect(),
        Some(obj @ JsonValue::Object(_)) => obj
            .get(key)
            .and_then(JsonValue::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn push_unique_card<'a>(
    card_idx: Option<usize>,
    card: &'a JsonValue,
    out: &mut Vec<(Option<usize>, &'a JsonValue)>,
    seen_indices: &mut HashSet<usize>,
    seen_ids: &mut HashSet<String>,
) {
    if let Some(idx) = card_idx {
        if !seen_indices.insert(idx) {
            return;
        }
    }
    if let Some(id) = card.get("id").and_then(JsonValue::as_str) {
        if !seen_ids.insert(id.to_string()) {
            return;
        }
    }
    out.push((card_idx, card));
}

fn is_supported_card_attribute(attr: &str) -> bool {
    matches!(
        attr.to_ascii_uppercase().as_str(),
        "POINTER" | "DPI" | "SENSITIVITY" | "LIGHTING" | "LIGHTSYNC" | "ASSIGNMENTS" | "BUTTONS"
    )
}

fn apply_card(
    card: &JsonValue,
    profile_name: &str,
    profile: &mut OnboardProfile,
    warnings: &mut Vec<ImportWarning>,
    skipped_count: &mut usize,
) {
    let attr = first_str(card, &["attribute", "type", "category"]).unwrap_or("UNKNOWN");
    let card_id = card
        .get("id")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);

    match attr.to_ascii_uppercase().as_str() {
        "POINTER" | "DPI" | "SENSITIVITY" => {
            let settings = card.get("pointerSettings").unwrap_or(card);
            apply_pointer_settings(settings, profile_name, profile, warnings);
        }
        "LIGHTING" | "LIGHTSYNC" => {
            let settings = card.get("lightingSettings").unwrap_or(card);
            if let Some(cfg) = parse_lighting_settings(settings, profile_name, warnings) {
                profile.lighting.push(cfg);
            }
        }
        "ASSIGNMENTS" | "BUTTONS" => {
            if let Some(items) = card.get("assignments").and_then(JsonValue::as_array) {
                for item in items {
                    if let Some(mapping) = parse_assignment(item, profile_name, warnings) {
                        profile.button_mappings.push(mapping);
                    } else {
                        *skipped_count += 1;
                    }
                }
            } else if let Some(mapping) = parse_assignment(card, profile_name, warnings) {
                profile.button_mappings.push(mapping);
            } else {
                *skipped_count += 1;
            }
        }
        _ => {
            *skipped_count += 1;
            warnings.push(ImportWarning::unsupported_card(attr, card_id));
        }
    }
}

fn apply_pointer_settings(
    settings: &JsonValue,
    profile_name: &str,
    profile: &mut OnboardProfile,
    warnings: &mut Vec<ImportWarning>,
) {
    if let Some(dpi_table) = settings.get("dpiTable").or_else(|| {
        if settings.get("levels").is_some() {
            Some(settings)
        } else {
            None
        }
    }) {
        if let Some(dpi_cfg) = parse_dpi_table(dpi_table, profile_name, warnings) {
            profile.dpi = Some(dpi_cfg);
        }
    }

    if let Some(raw_rate) = first_number_u16(
        settings,
        &[
            "reportRate",
            "pollingRate",
            "polling_rate_hz",
            "report_rate_hz",
        ],
    ) {
        match PollingRate::from_hz(raw_rate) {
            Ok(rate) => profile.polling_rate = Some(rate),
            Err(err) => warnings.push(ImportWarning::invalid_field(
                format!("Omitted invalid polling rate: {err}"),
                Some(profile_name.to_string()),
            )),
        }
    }
}

fn parse_dpi_table(
    table: &JsonValue,
    profile_name: &str,
    warnings: &mut Vec<ImportWarning>,
) -> Option<DpiConfig> {
    let raw_levels = table.get("levels").and_then(JsonValue::as_array)?;
    let active_dpi = first_number_u16(table, &["activeDpi", "defaultDpi", "active_dpi"]);

    let mut stages = Vec::new();
    let mut active_stage_idx = 0u8;

    for (raw_idx, item) in raw_levels.iter().enumerate() {
        if stages.len() >= DpiConfig::MAX_STAGES {
            warnings.push(ImportWarning::invalid_field(
                format!(
                    "Truncated DPI stages beyond maximum of {} stages.",
                    DpiConfig::MAX_STAGES
                ),
                Some(profile_name.to_string()),
            ));
            break;
        }
        let stage_idx = stages.len() as u8;
        let parsed = match item {
            JsonValue::Int(_) | JsonValue::Float(_) => {
                value_to_u16(item).and_then(|dpi| DpiStage::symmetric(stage_idx, dpi).ok())
            }
            JsonValue::Object(_) => {
                let x = first_number_u16(item, &["x", "dpi", "value"]);
                let y = first_number_u16(item, &["y"]).or(x);
                match (x, y) {
                    (Some(vx), Some(vy)) => DpiStage::new(stage_idx, vx, vy).ok(),
                    _ => None,
                }
            }
            _ => None,
        };

        if let Some(stage) = parsed {
            if active_dpi == Some(stage.x) {
                active_stage_idx = stage_idx;
            }
            stages.push(stage);
        } else {
            warnings.push(ImportWarning::invalid_field(
                format!("Skipped invalid DPI stage at index {raw_idx}."),
                Some(profile_name.to_string()),
            ));
        }
    }

    if stages.is_empty() {
        return None;
    }

    if let Some(explicit_idx) = first_number_u16(table, &["activeStage", "active_stage"]) {
        if (explicit_idx as usize) < stages.len() {
            active_stage_idx = explicit_idx as u8;
        }
    }

    match DpiConfig::new(active_stage_idx, stages) {
        Ok(cfg) => Some(cfg),
        Err(err) => {
            warnings.push(ImportWarning::invalid_field(
                format!("Omitted invalid DPI config: {err}"),
                Some(profile_name.to_string()),
            ));
            None
        }
    }
}

fn parse_lighting_settings(
    settings: &JsonValue,
    profile_name: &str,
    warnings: &mut Vec<ImportWarning>,
) -> Option<LightingConfig> {
    let zone_id = match first_number_u16(settings, &["zoneId", "zone_id"]) {
        None => 0,
        Some(raw) => match u8::try_from(raw) {
            Ok(id) => id,
            Err(_) => {
                warnings.push(ImportWarning::invalid_field(
                    format!(
                        "Skipped lighting config with out-of-range zoneId {raw} (expected 0..=255)."
                    ),
                    Some(profile_name.to_string()),
                ));
                return None;
            }
        },
    };
    let brightness = parse_brightness(settings).unwrap_or(100);
    let mode = first_str(settings, &["effect", "mode"])
        .unwrap_or("FIXED")
        .to_ascii_uppercase();
    let period_ms = first_number_u16(settings, &["rate", "period_ms", "periodMs", "speed"])
        .unwrap_or(1500)
        .max(100);

    let effect = match mode.as_str() {
        "OFF" | "NONE" => LightingEffect::Off,
        "FIXED" | "STATIC" | "SOLID" => {
            let color = parse_rgb_color(settings.get("color"))
                .unwrap_or_else(|| RgbColor::new(0, 184, 252));
            LightingEffect::Static { color }
        }
        "BREATHING" | "BREATHE" => {
            let color = parse_rgb_color(settings.get("color"))
                .unwrap_or_else(|| RgbColor::new(0, 184, 252));
            LightingEffect::Breathing { color, period_ms }
        }
        "CYCLE" | "COLOR_CYCLE" | "SPECTRUM" => LightingEffect::ColorCycle { period_ms },
        other => {
            warnings.push(ImportWarning::invalid_field(
                format!("Skipped unsupported lighting effect '{other}'."),
                Some(profile_name.to_string()),
            ));
            return None;
        }
    };

    match LightingConfig::new(zone_id, effect, brightness) {
        Ok(cfg) => Some(cfg),
        Err(err) => {
            warnings.push(ImportWarning::invalid_field(
                format!("Omitted invalid lighting config: {err}"),
                Some(profile_name.to_string()),
            ));
            None
        }
    }
}

fn parse_brightness(settings: &JsonValue) -> Option<u8> {
    let val = settings.get("brightness")?.as_f64()?;
    if !val.is_finite() {
        return None;
    }
    let pct = if (0.0..=1.0).contains(&val)
        && matches!(settings.get("brightness"), Some(JsonValue::Float(_)))
    {
        (val * 100.0).round()
    } else {
        val.round()
    };
    if (0.0..=100.0).contains(&pct) {
        Some(pct as u8)
    } else {
        None
    }
}

fn parse_rgb_color(value: Option<&JsonValue>) -> Option<RgbColor> {
    match value? {
        JsonValue::String(s) => RgbColor::parse_hex(s).ok(),
        obj @ JsonValue::Object(_) => {
            if let Some(hex) = obj.get("hex").and_then(JsonValue::as_str) {
                return RgbColor::parse_hex(hex).ok();
            }
            let r = first_number_u16(obj, &["r", "red"]).and_then(|v| u8::try_from(v).ok())?;
            let g = first_number_u16(obj, &["g", "green"]).and_then(|v| u8::try_from(v).ok())?;
            let b = first_number_u16(obj, &["b", "blue"]).and_then(|v| u8::try_from(v).ok())?;
            Some(RgbColor::new(r, g, b))
        }
        _ => None,
    }
}

fn parse_assignment(
    item: &JsonValue,
    profile_name: &str,
    warnings: &mut Vec<ImportWarning>,
) -> Option<ButtonMapping> {
    let Some(control_id) = resolve_control_id(item) else {
        warnings.push(ImportWarning::invalid_field(
            "Skipped assignment missing valid controlId or slotId.",
            Some(profile_name.to_string()),
        ));
        return None;
    };
    let diverted = item
        .get("diverted")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);

    let action = match item.get("action") {
        Some(JsonValue::String(label)) => match label.to_ascii_uppercase().as_str() {
            "DEFAULT" => ButtonAction::Default,
            "DISABLED" | "NONE" => ButtonAction::Disabled,
            "DPI_CYCLE" => ButtonAction::DpiCycle,
            other => {
                warnings.push(ImportWarning::invalid_field(
                    format!("Skipped unsupported button action '{other}'."),
                    Some(profile_name.to_string()),
                ));
                return None;
            }
        },
        Some(obj @ JsonValue::Object(_)) => {
            let kind = first_str(obj, &["type", "kind"])
                .unwrap_or("")
                .to_ascii_uppercase();
            match kind.as_str() {
                "DEFAULT" => ButtonAction::Default,
                "DISABLED" => ButtonAction::Disabled,
                "DPI_CYCLE" => ButtonAction::DpiCycle,
                "MOUSE_BUTTON" => {
                    let Some(btn) = first_number_u16(obj, &["button", "index"])
                        .and_then(|v| u8::try_from(v).ok())
                    else {
                        warnings.push(ImportWarning::invalid_field(
                            "Skipped MOUSE_BUTTON assignment missing valid button index.",
                            Some(profile_name.to_string()),
                        ));
                        return None;
                    };
                    ButtonAction::MouseButton(btn)
                }
                "KEY" | "KEY_COMBO" => {
                    let modifiers = first_number_u16(obj, &["modifiers"])
                        .and_then(|v| u8::try_from(v).ok())
                        .unwrap_or(0);
                    let Some(usage) = first_number_u16(obj, &["usage", "code"])
                        .and_then(|v| u8::try_from(v).ok())
                    else {
                        warnings.push(ImportWarning::invalid_field(
                            "Skipped KEY_COMBO assignment missing valid usage code.",
                            Some(profile_name.to_string()),
                        ));
                        return None;
                    };
                    ButtonAction::KeyCombo { modifiers, usage }
                }
                "MACRO" | "MACRO_REF" => {
                    let Some(id) = first_str(obj, &["id", "macroId"]) else {
                        warnings.push(ImportWarning::invalid_field(
                            "Skipped MACRO assignment missing macro id.",
                            Some(profile_name.to_string()),
                        ));
                        return None;
                    };
                    ButtonAction::MacroRef(id.to_string())
                }
                other => {
                    warnings.push(ImportWarning::invalid_field(
                        format!("Skipped unsupported button action '{other}'."),
                        Some(profile_name.to_string()),
                    ));
                    return None;
                }
            }
        }
        _ => {
            warnings.push(ImportWarning::invalid_field(
                "Skipped assignment missing action payload.",
                Some(profile_name.to_string()),
            ));
            return None;
        }
    };

    Some(ButtonMapping::new(control_id, action, diverted))
}

fn resolve_control_id(item: &JsonValue) -> Option<u16> {
    if let Some(cid) = first_number_u16(item, &["controlId", "control_id", "cid"]) {
        return Some(cid);
    }
    let slot = first_str(item, &["slotId", "slot_id", "button"])?;
    match slot.to_ascii_lowercase().as_str() {
        "button_1" | "mouse_button_1" | "left" => Some(0x0050),
        "button_2" | "mouse_button_2" | "right" => Some(0x0051),
        "button_3" | "mouse_button_3" | "middle" => Some(0x0052),
        "button_4" | "mouse_button_4" | "back" => Some(0x0053),
        "button_5" | "mouse_button_5" | "forward" => Some(0x0056),
        "dpi_cycle" => Some(0x00FD),
        "g_shift" => Some(0x00C4),
        other => other.parse::<u16>().ok(),
    }
}

fn first_str<'a>(obj: &'a JsonValue, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| obj.get(key).and_then(JsonValue::as_str))
}

fn first_number_u16(obj: &JsonValue, keys: &[&str]) -> Option<u16> {
    keys.iter()
        .find_map(|key| obj.get(key).and_then(value_to_u16))
}

fn value_to_u16(value: &JsonValue) -> Option<u16> {
    match value {
        JsonValue::Int(v) => u16::try_from(*v).ok(),
        JsonValue::Float(v) if v.is_finite() && *v >= 0.0 && *v <= f64::from(u16::MAX) => {
            let rounded = v.round();
            if (v - rounded).abs() < 1e-6 {
                Some(rounded as u16)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn extract_ghub_macros(root: &JsonValue, cards: &[&JsonValue]) -> Vec<SoftwareMacro> {
    let mut out = Vec::new();
    let mut seen_ids = HashSet::new();

    for item in extract_collection(root, "macros") {
        if let Some(mac) = parse_ghub_software_macro(item) {
            if seen_ids.insert(mac.id.clone()) {
                out.push(mac);
            }
        }
    }
    for card in cards {
        let attr = first_str(card, &["attribute", "type", "category"])
            .unwrap_or("")
            .to_ascii_uppercase();
        if matches!(attr.as_str(), "MACRO" | "MACROS") {
            let target = card.get("macro").unwrap_or(card);
            if let Some(mac) = parse_ghub_software_macro(target) {
                if seen_ids.insert(mac.id.clone()) {
                    out.push(mac);
                }
            }
        }
    }
    out
}

fn parse_ghub_software_macro(obj: &JsonValue) -> Option<SoftwareMacro> {
    let id = first_str(obj, &["id", "macroId", "macro_id"])?;
    let name = first_str(obj, &["name", "displayName"]).unwrap_or(id);
    let repeat_delay_ms = first_number_u16(obj, &["repeatDelayMs", "repeat_delay_ms", "delayMs"])
        .unwrap_or(0)
        .min(SoftwareMacro::MAX_REPEAT_DELAY_MS);
    let mode_tag = first_str(obj, &["type", "playbackMode", "playback_mode", "mode"])
        .unwrap_or("NO_REPEAT")
        .to_ascii_uppercase();
    let steps = obj
        .get("steps")
        .or_else(|| obj.get("actions"))
        .and_then(JsonValue::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(parse_ghub_macro_step)
                .take(SoftwareMacro::MAX_STEPS)
                .collect()
        })
        .unwrap_or_default();
    let playback_mode = match mode_tag.as_str() {
        "REPEAT" | "REPEAT_WHILE_HOLDING" => MacroPlaybackMode::RepeatWhileHolding,
        "TOGGLE" => MacroPlaybackMode::Toggle,
        "SEQUENCE" => {
            let seq = obj.get("sequence").unwrap_or(obj);
            let mut remaining = SoftwareMacro::MAX_STEPS;
            let press = parse_macro_step_list(seq, &["press", "onPress"], &mut remaining);
            let while_held =
                parse_macro_step_list(seq, &["while_held", "whileHeld", "hold"], &mut remaining);
            let release = parse_macro_step_list(seq, &["release", "onRelease"], &mut remaining);
            MacroPlaybackMode::Sequence {
                press,
                while_held,
                release,
            }
        }
        _ => MacroPlaybackMode::NoRepeat,
    };
    let final_steps = if matches!(playback_mode, MacroPlaybackMode::Sequence { .. }) {
        Vec::new()
    } else {
        steps
    };
    SoftwareMacro::new(
        truncate_utf8(id, SoftwareMacro::MAX_ID_LEN),
        truncate_utf8(name, SoftwareMacro::MAX_NAME_LEN),
        playback_mode,
        final_steps,
        repeat_delay_ms,
    )
    .ok()
}

fn parse_macro_step_list(obj: &JsonValue, keys: &[&str], remaining: &mut usize) -> Vec<MacroStep> {
    if *remaining == 0 {
        return Vec::new();
    }
    let steps: Vec<MacroStep> = keys
        .iter()
        .find_map(|key| obj.get(key).and_then(JsonValue::as_array))
        .map(|items| {
            items
                .iter()
                .filter_map(parse_ghub_macro_step)
                .take(*remaining)
                .collect()
        })
        .unwrap_or_default();
    *remaining = remaining.saturating_sub(steps.len());
    steps
}

fn parse_ghub_macro_step(item: &JsonValue) -> Option<MacroStep> {
    let op = first_str(item, &["op", "type", "action", "event"])?.to_ascii_uppercase();
    match op.as_str() {
        "KEY_DOWN" | "KEYDOWN" => first_number_u16(item, &["code", "usage", "hidCode"])
            .and_then(|v| u8::try_from(v).ok())
            .map(MacroStep::KeyDown),
        "KEY_UP" | "KEYUP" => first_number_u16(item, &["code", "usage", "hidCode"])
            .and_then(|v| u8::try_from(v).ok())
            .map(MacroStep::KeyUp),
        "DELAY" | "DELAY_MS" | "WAIT" => {
            first_number_u16(item, &["ms", "duration", "delayMs"]).map(MacroStep::DelayMs)
        }
        "MOUSE_DOWN" | "MOUSEDOWN" => first_number_u16(item, &["button", "index"])
            .and_then(|v| u8::try_from(v).ok())
            .map(MacroStep::MouseDown),
        "MOUSE_UP" | "MOUSEUP" => first_number_u16(item, &["button", "index"])
            .and_then(|v| u8::try_from(v).ok())
            .map(MacroStep::MouseUp),
        "CONSUMER_DOWN" => first_number_u16(item, &["usage", "code"]).map(MacroStep::ConsumerDown),
        "CONSUMER_UP" => first_number_u16(item, &["usage", "code"]).map(MacroStep::ConsumerUp),
        _ => None,
    }
}

fn extract_ghub_per_key_layouts(
    root: &JsonValue,
    cards: &[&JsonValue],
    raw_profiles: &[&JsonValue],
) -> Vec<ImportedPerKeyLayout> {
    let mut out = Vec::new();
    for src in extract_collection(root, "keyLighting")
        .into_iter()
        .chain(extract_collection(root, "perKeyLighting"))
        .chain(cards.iter().copied())
        .chain(raw_profiles.iter().copied())
    {
        let key_obj = src
            .get("keyLighting")
            .or_else(|| src.get("perKeyLighting"))
            .or_else(|| src.get("lighting").filter(|v| v.get("keys").is_some()))
            .or_else(|| {
                let attr = first_str(src, &["attribute", "type", "category"])
                    .unwrap_or("")
                    .to_ascii_uppercase();
                if matches!(attr.as_str(), "KEY_LIGHTING" | "PER_KEY_LIGHTING")
                    || src.get("keys").is_some()
                {
                    Some(src)
                } else {
                    None
                }
            });
        let Some(key_obj) = key_obj else {
            continue;
        };
        let Some(raw_keys) = key_obj.get("keys").and_then(JsonValue::as_array) else {
            continue;
        };
        let mut entries = Vec::new();
        for entry in raw_keys.iter().take(CustomPerKeyTheme::MAX_KEYS) {
            let key_code = first_number_u16(entry, &["keyCode", "key_code", "code", "hid"])
                .and_then(|v| u8::try_from(v).ok());
            let color = parse_rgb_color(entry.get("color").or(Some(entry)));
            if let (Some(key_code), Some(color)) = (key_code, color) {
                if key_code > 0 {
                    entries.push(KeyLedColor { key_code, color });
                }
            }
        }
        if entries.is_empty() {
            continue;
        }
        let name = first_str(key_obj, &["name", "themeName"])
            .or_else(|| first_str(src, &["name", "id"]))
            .unwrap_or("Imported Theme");
        let device_id = first_str(
            src,
            &["deviceModel", "deviceSignature", "model", "deviceId"],
        )
        .map(|m| match_ghub_device(Some(m), None).device_id);
        if let Ok(theme) = CustomPerKeyTheme::new(
            truncate_utf8(name, CustomPerKeyTheme::MAX_NAME_LEN),
            entries,
        ) {
            out.push(ImportedPerKeyLayout { device_id, theme });
        }
    }
    out
}

#[derive(Clone, Copy)]
enum EqSourceKind {
    EqualizerCollection,
    AcousticCollection,
    CardOrProfile,
}

fn has_any_key(obj: &JsonValue, keys: &[&str]) -> bool {
    keys.iter().any(|k| obj.get(k).is_some())
}

fn extract_ghub_headset_eqs(
    root: &JsonValue,
    cards: &[&JsonValue],
    raw_profiles: &[&JsonValue],
) -> Vec<ImportedHeadsetEq> {
    const EQ_KEYS: &[&str] = &["gains", "gains_db", "bands"];
    const ACOUSTIC_KEYS: &[&str] = &[
        "micGainDb",
        "mic_gain_db",
        "highPassHz",
        "high_pass_hz",
        "noiseGateDb",
        "noise_gate_db",
        "compressorRatio",
        "compressor_ratio",
        "deEsserLevel",
        "de_esser_level",
        "eqBandsDb",
        "eq_bands_db",
    ];

    let mut out = Vec::new();
    let sources = extract_collection(root, "equalizer")
        .into_iter()
        .map(|s| (EqSourceKind::EqualizerCollection, s))
        .chain(
            extract_collection(root, "acoustic")
                .into_iter()
                .map(|s| (EqSourceKind::AcousticCollection, s)),
        )
        .chain(
            cards
                .iter()
                .copied()
                .chain(raw_profiles.iter().copied())
                .map(|s| (EqSourceKind::CardOrProfile, s)),
        );

    for (source_kind, src) in sources {
        let attr = first_str(src, &["attribute", "type", "category"])
            .unwrap_or("")
            .to_ascii_uppercase();
        let eq_obj = src
            .get("equalizer")
            .or_else(|| src.get("equalizerSettings"))
            .or_else(|| {
                if matches!(source_kind, EqSourceKind::EqualizerCollection)
                    || matches!(attr.as_str(), "EQUALIZER" | "EQ")
                    || has_any_key(src, EQ_KEYS)
                {
                    Some(src)
                } else {
                    None
                }
            });
        let acoustic_obj = src
            .get("acoustic")
            .or_else(|| src.get("acousticSettings"))
            .or_else(|| {
                if matches!(source_kind, EqSourceKind::AcousticCollection)
                    || matches!(attr.as_str(), "ACOUSTIC" | "MIC_DSP")
                    || has_any_key(src, ACOUSTIC_KEYS)
                {
                    Some(src)
                } else {
                    None
                }
            });

        let eq = eq_obj.and_then(parse_ghub_eq_config);
        let name = first_str(src, &["name", "presetName", "id"]).unwrap_or("Imported EQ");
        let acoustic_dsp = acoustic_obj.and_then(|obj| parse_ghub_acoustic_dsp(obj, name));
        if eq.is_none() && acoustic_dsp.is_none() {
            continue;
        }
        let device_id = first_str(
            src,
            &["deviceModel", "deviceSignature", "model", "deviceId"],
        )
        .map(|m| match_ghub_device(Some(m), Some("HEADSET")).device_id);
        out.push(ImportedHeadsetEq {
            device_id,
            name: truncate_utf8(name, 64),
            eq,
            acoustic_dsp,
        });
    }
    out
}

fn parse_ghub_eq_config(obj: &JsonValue) -> Option<HeadsetEqConfig> {
    let raw_gains = obj
        .get("gains")
        .or_else(|| obj.get("gains_db"))
        .or_else(|| obj.get("bands"))
        .and_then(JsonValue::as_array)?;
    if raw_gains.is_empty() || raw_gains.len() > usize::from(HeadsetEqInfo::MAX_BANDS) {
        return None;
    }
    let gains: Vec<i8> = raw_gains
        .iter()
        .filter_map(|v| {
            v.as_i64().and_then(|n| i8::try_from(n).ok()).or_else(|| {
                v.as_f64()
                    .filter(|f| f.is_finite())
                    .map(|f| f.round().clamp(-12.0, 12.0) as i8)
            })
        })
        .collect();
    if gains.len() != raw_gains.len() {
        return None;
    }
    let freqs: Vec<u16> = obj
        .get("frequencies")
        .or_else(|| obj.get("frequencies_hz"))
        .and_then(JsonValue::as_array)
        .map(|items| items.iter().filter_map(value_to_u16).collect())
        .filter(|list: &Vec<u16>| list.len() == gains.len())
        .unwrap_or_else(|| {
            if gains.len() == STANDARD_EQ_FREQUENCIES_HZ.len() {
                STANDARD_EQ_FREQUENCIES_HZ.to_vec()
            } else {
                (0..gains.len())
                    .map(|idx| 60u16.saturating_mul(1u16 << (idx.min(8))))
                    .collect()
            }
        });
    let info = HeadsetEqInfo::new(gains.len() as u8, -12, 12, freqs).ok()?;
    let clamped: Vec<i8> = gains.into_iter().map(|g| info.clamp_gain(g)).collect();
    HeadsetEqConfig::new(info, clamped).ok()
}

fn parse_ghub_acoustic_dsp(obj: &JsonValue, fallback_name: &str) -> Option<AcousticDspPreset> {
    let name = first_str(obj, &["name", "presetName"]).unwrap_or(fallback_name);
    let mic_gain_db = first_i8(obj, &["micGainDb", "mic_gain_db"])
        .unwrap_or(0)
        .clamp(
            AcousticDspPreset::MIN_MIC_GAIN_DB,
            AcousticDspPreset::MAX_MIC_GAIN_DB,
        );
    let high_pass_hz = first_number_u16(obj, &["highPassHz", "high_pass_hz"])
        .unwrap_or(0)
        .min(AcousticDspPreset::MAX_HIGH_PASS_HZ);
    let noise_gate_db = first_i8(obj, &["noiseGateDb", "noise_gate_db"])
        .unwrap_or(0)
        .clamp(
            AcousticDspPreset::MIN_NOISE_GATE_DB,
            AcousticDspPreset::MAX_NOISE_GATE_DB,
        );
    let compressor_ratio = first_number_u16(obj, &["compressorRatio", "compressor_ratio"])
        .unwrap_or(1)
        .clamp(
            u16::from(AcousticDspPreset::MIN_COMPRESSOR_RATIO),
            u16::from(AcousticDspPreset::MAX_COMPRESSOR_RATIO),
        ) as u8;
    let de_esser_level = first_number_u16(obj, &["deEsserLevel", "de_esser_level"])
        .unwrap_or(0)
        .min(u16::from(AcousticDspPreset::MAX_DE_ESSER_LEVEL)) as u8;
    let mut eq_bands_db = [0i8; 10];
    if let Some(arr) = obj
        .get("eqBandsDb")
        .or_else(|| obj.get("eq_bands_db"))
        .and_then(JsonValue::as_array)
    {
        for (idx, val) in arr.iter().take(10).enumerate() {
            if let Some(gain) = val.as_i64().and_then(|n| i8::try_from(n).ok()) {
                eq_bands_db[idx] =
                    gain.clamp(AcousticDspPreset::MIN_EQ_DB, AcousticDspPreset::MAX_EQ_DB);
            }
        }
    }
    AcousticDspPreset::new(
        truncate_utf8(name, AcousticDspPreset::MAX_NAME_LEN),
        mic_gain_db,
        high_pass_hz,
        noise_gate_db,
        compressor_ratio,
        de_esser_level,
        eq_bands_db,
    )
    .ok()
}

fn extract_ghub_auto_switch_rules(
    root: &JsonValue,
    raw_profiles: &[&JsonValue],
    imported_profiles: &[ImportedProfile],
) -> Vec<AppProfileRule> {
    let apps = match root.get("applications") {
        Some(obj @ JsonValue::Object(_)) => obj
            .get("applications")
            .and_then(JsonValue::as_array)
            .map(|a| a.iter().collect::<Vec<_>>())
            .unwrap_or_default(),
        Some(JsonValue::Array(items)) => items.iter().collect(),
        _ => Vec::new(),
    };
    let mut app_by_id: HashMap<&str, (&str, &str)> = HashMap::new();
    for app in apps {
        let Some(id) = first_str(app, &["applicationId", "id"]) else {
            continue;
        };
        let Some(exe) = first_str(app, &["applicationPath", "processName", "executable"]) else {
            continue;
        };
        let display = first_str(app, &["name", "displayName"]).unwrap_or(exe);
        app_by_id.insert(id, (exe, display));
    }

    let mut rules = Vec::new();
    let mut seen_rule_ids = HashSet::new();
    for (raw_profile, imported) in raw_profiles
        .iter()
        .filter(|p| matches!(p, JsonValue::Object(_)))
        .zip(imported_profiles.iter())
    {
        let Some(app_id) = first_str(raw_profile, &["applicationId", "application_id"]) else {
            continue;
        };
        let Some(&(exe, display)) = app_by_id.get(app_id) else {
            continue;
        };
        let raw_rule_id = first_str(raw_profile, &["id", "profileId"]).unwrap_or(app_id);
        let rule_id = sanitize_rule_id(raw_rule_id);
        if rule_id.is_empty() || !seen_rule_ids.insert(rule_id.clone()) {
            continue;
        }
        let target_slot = if imported.profile.slot <= AppProfileRule::MAX_TARGET_SLOT {
            Some(imported.profile.slot)
        } else {
            None
        };
        let target_dpi = imported.profile.dpi.as_ref().and_then(|d| d.current());
        let target_polling_rate = imported.profile.polling_rate;
        let target_lighting = imported.profile.lighting.first().copied();
        if let Ok(mut rule) = AppProfileRule::new(
            rule_id.clone(),
            exe,
            sanitize_display_name(display),
            imported.device_id.clone(),
            target_slot,
            target_dpi,
            target_polling_rate,
            target_lighting,
            true,
        ) {
            let _ = rule.target_software_profile_id.get_or_insert(rule_id);
            rules.push(rule);
        } else if let Ok(rule) = AppProfileRule::for_software_profile(
            rule_id.clone(),
            exe,
            sanitize_display_name(display),
            imported.device_id.clone(),
            rule_id,
            true,
        ) {
            rules.push(rule);
        }
    }
    rules
}

fn first_i8(obj: &JsonValue, keys: &[&str]) -> Option<i8> {
    keys.iter()
        .find_map(|key| obj.get(key).and_then(JsonValue::as_i64))
        .and_then(|n| i8::try_from(n).ok())
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    let trimmed = s.trim();
    if trimmed.len() <= max_bytes {
        return trimmed.chars().filter(|c| !c.is_control()).collect();
    }
    let mut out = String::new();
    for ch in trimmed.chars() {
        if ch.is_control() {
            continue;
        }
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        out.push(ch);
    }
    out
}

fn sanitize_rule_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    cleaned.trim_matches('.').replace("..", "-")
}

fn sanitize_display_name(raw: &str) -> String {
    truncate_utf8(raw, 64)
}
