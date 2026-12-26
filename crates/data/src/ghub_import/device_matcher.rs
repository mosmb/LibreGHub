//! Mapping Logitech G HUB device signatures/models to LibreGHub device metadata.

use domain::DeviceKind;

/// Resolved device identity produced from G HUB model metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedDevice {
    /// Normalized LibreGHub device slug.
    pub device_id: String,
    /// Human-readable product name.
    pub device_name: String,
    /// Device category when known or inferred.
    pub device_kind: Option<DeviceKind>,
    /// `true` when the device did not match a built-in priority V1 entry.
    pub is_unknown: bool,
}

/// Resolves a raw G HUB model string into LibreGHub metadata.
#[must_use]
pub fn match_ghub_device(raw_model: Option<&str>, raw_type: Option<&str>) -> MatchedDevice {
    let model = raw_model.unwrap_or("").trim();
    let norm = normalize_key(model);

    if matches_pro_x_lightspeed(&norm) {
        return MatchedDevice {
            device_id: "g-pro-x-lightspeed".into(),
            device_name: "Logitech G PRO X LIGHTSPEED".into(),
            device_kind: Some(DeviceKind::Mouse),
            is_unknown: false,
        };
    }
    if matches_g915_x_tkl(&norm) {
        return MatchedDevice {
            device_id: "g915-x-lightspeed-tkl".into(),
            device_name: "Logitech G915 X LIGHTSPEED TKL".into(),
            device_kind: Some(DeviceKind::Keyboard),
            is_unknown: false,
        };
    }
    if matches_pro_x_headset(&norm) {
        return MatchedDevice {
            device_id: "g-pro-x-headset".into(),
            device_name: "Logitech G PRO X".into(),
            device_kind: Some(DeviceKind::Headset),
            is_unknown: false,
        };
    }

    let kind = infer_kind(&norm, raw_type);
    let slug = sanitize_slug(model);
    let (device_id, device_name) = if slug.is_empty() {
        ("generic-logitech-g".into(), "Logitech G Device".into())
    } else {
        let display = if model.is_empty() {
            slug.clone()
        } else {
            model.to_string()
        };
        (slug, display)
    };

    MatchedDevice {
        device_id,
        device_name,
        device_kind: kind,
        is_unknown: true,
    }
}

fn normalize_key(input: &str) -> String {
    input
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn sanitize_slug(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !out.is_empty() && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn matches_pro_x_lightspeed(norm: &str) -> bool {
    norm.contains("proxlightspeed")
        || norm.contains("proxsuperlight")
        || norm.contains("gproxwireless")
        || norm.contains("proxwireless")
        || norm == "c094"
        || norm == "c547"
        || norm == "c54d"
}

fn matches_g915_x_tkl(norm: &str) -> bool {
    norm.contains("g915xtkl")
        || norm.contains("g915xlightspeedtkl")
        || norm == "c357"
        || norm == "c54b"
}

fn matches_pro_x_headset(norm: &str) -> bool {
    norm.contains("proxheadset")
        || norm.contains("gproxheadset")
        || norm == "0aaa"
        || norm == "0aba"
}

fn infer_kind(norm_model: &str, raw_type: Option<&str>) -> Option<DeviceKind> {
    let type_norm = raw_type.map(normalize_key).unwrap_or_default();
    for candidate in [type_norm.as_str(), norm_model] {
        if candidate.contains("mouse") {
            return Some(DeviceKind::Mouse);
        }
        if candidate.contains("keyboard") || candidate.contains("tkl") {
            return Some(DeviceKind::Keyboard);
        }
        if candidate.contains("headset") || candidate.contains("audio") {
            return Some(DeviceKind::Headset);
        }
    }
    None
}
