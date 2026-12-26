//! Maps parsed Logitech G HUB JSON structures into LibreGHub domain models.

use std::collections::{HashMap, HashSet};

use domain::{
    ButtonAction, ButtonMapping, DpiConfig, DpiStage, ImportReport, ImportWarning, ImportedProfile,
    LightingConfig, LightingEffect, OnboardProfile, PollingRate, RgbColor,
};

use crate::ghub_import::device_matcher::match_ghub_device;
use crate::JsonValue;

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
