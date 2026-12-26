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
    /// `true` when the device did not match a built-in catalog entry.
    pub is_unknown: bool,
}

struct DeviceRule {
    device_id: &'static str,
    device_name: &'static str,
    device_kind: DeviceKind,
    name_patterns: &'static [&'static str],
    exact_names: &'static [&'static str],
    kind_exact_names: &'static [&'static str],
    compound_all: &'static [&'static str],
    compound_none: &'static [&'static str],
    exact_pids: &'static [&'static str],
}

impl DeviceRule {
    fn matches(&self, norm: &str, expected_kind: Option<DeviceKind>) -> bool {
        if let Some(kind) = expected_kind {
            if self.device_kind != kind {
                return false;
            }
        }
        if self.name_patterns.iter().any(|pat| norm.contains(pat))
            || self.exact_names.contains(&norm)
            || self.exact_pids.contains(&norm)
        {
            return true;
        }
        if expected_kind == Some(self.device_kind) && self.kind_exact_names.contains(&norm) {
            return true;
        }
        !self.compound_all.is_empty()
            && self.compound_all.iter().all(|tok| norm.contains(tok))
            && self.compound_none.iter().all(|tok| !norm.contains(tok))
    }
}

const DEVICE_RULES: &[DeviceRule] = &[
    DeviceRule {
        device_id: "g-pro-x-superlight-2",
        device_name: "Logitech G PRO X SUPERLIGHT 2",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["gproxsuperlight2", "proxsuperlight2", "prox2superlight"],
        exact_names: &[],
        kind_exact_names: &["logitechgprox2", "gprox2", "prox2"],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c09b"],
    },
    DeviceRule {
        device_id: "g-pro-x-2-lightspeed",
        device_name: "Logitech G PRO X 2 LIGHTSPEED",
        device_kind: DeviceKind::Headset,
        name_patterns: &["gprox2lightspeed", "prox2lightspeed", "gprox2", "prox2"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &["prox2", "headset"],
        compound_none: &["superlight"],
        exact_pids: &["0af7"],
    },
    DeviceRule {
        device_id: "g-pro-x-headset",
        device_name: "Logitech G PRO X",
        device_kind: DeviceKind::Headset,
        name_patterns: &["gproxheadset", "proxheadset"],
        exact_names: &["logitechgprox", "gprox", "prox"],
        kind_exact_names: &[],
        compound_all: &["prox", "headset"],
        compound_none: &["prox2", "superlight"],
        exact_pids: &["0aaa", "0aa7", "0aba"],
    },
    DeviceRule {
        device_id: "g-pro-x-lightspeed",
        device_name: "Logitech G PRO X LIGHTSPEED",
        device_kind: DeviceKind::Mouse,
        name_patterns: &[
            "gproxsuperlight",
            "proxsuperlight",
            "gproxlightspeed",
            "proxlightspeed",
            "gproxwireless",
            "proxwireless",
        ],
        exact_names: &[],
        kind_exact_names: &["logitechgprox", "gprox", "prox"],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c094", "c547", "c54d"],
    },
    DeviceRule {
        device_id: "g-pro-wireless",
        device_name: "Logitech G PRO Wireless",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["gprowireless", "prowireless"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c088"],
    },
    DeviceRule {
        device_id: "g502-x-plus",
        device_name: "Logitech G502 X PLUS",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g502xplus"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c095"],
    },
    DeviceRule {
        device_id: "g502-x-lightspeed",
        device_name: "Logitech G502 X LIGHTSPEED",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g502xlightspeed", "g502xwireless"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c098"],
    },
    DeviceRule {
        device_id: "g502-x",
        device_name: "Logitech G502 X",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g502x"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c099"],
    },
    DeviceRule {
        device_id: "g502-lightspeed",
        device_name: "Logitech G502 LIGHTSPEED",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g502lightspeed"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c08d"],
    },
    DeviceRule {
        device_id: "g502-hero",
        device_name: "Logitech G502 HERO",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g502hero"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c08b"],
    },
    DeviceRule {
        device_id: "g305-lightspeed",
        device_name: "Logitech G305 LIGHTSPEED",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g305lightspeed", "g305"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c53f"],
    },
    DeviceRule {
        device_id: "g303-shroud-edition",
        device_name: "Logitech G303 Shroud Edition",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g303shroudedition", "g303shroud", "g303"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c097"],
    },
    DeviceRule {
        device_id: "g703-hero",
        device_name: "Logitech G703 HERO LIGHTSPEED",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g703herolightspeed", "g703hero", "g703lightspeed", "g703"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c090", "c087"],
    },
    DeviceRule {
        device_id: "g903-hero",
        device_name: "Logitech G903 HERO LIGHTSPEED",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g903herolightspeed", "g903hero", "g903lightspeed", "g903"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c091", "c086"],
    },
    DeviceRule {
        device_id: "g203-lightsync",
        device_name: "Logitech G203 LIGHTSYNC",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g203lightsync", "g203"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c092", "c09d", "c084"],
    },
    DeviceRule {
        device_id: "g403-hero",
        device_name: "Logitech G403 HERO",
        device_kind: DeviceKind::Mouse,
        name_patterns: &["g403hero", "g403"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c08f"],
    },
    DeviceRule {
        device_id: "g915-x-lightspeed-tkl",
        device_name: "Logitech G915 X LIGHTSPEED TKL",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["g915xlightspeedtkl", "g915xtkl"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &["g915x", "tkl"],
        compound_none: &[],
        exact_pids: &["c357", "c54b"],
    },
    DeviceRule {
        device_id: "g915-x-lightspeed",
        device_name: "Logitech G915 X LIGHTSPEED",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["g915xlightspeed", "g915x"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c356"],
    },
    DeviceRule {
        device_id: "g915-tkl",
        device_name: "Logitech G915 TKL LIGHTSPEED",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["g915tkllightspeed", "g915lightspeedtkl", "g915tkl"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &["g915", "tkl"],
        compound_none: &["g915x"],
        exact_pids: &["c343", "c545"],
    },
    DeviceRule {
        device_id: "g915-lightspeed",
        device_name: "Logitech G915 LIGHTSPEED",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["g915lightspeed", "g915"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c33e", "c541"],
    },
    DeviceRule {
        device_id: "g515-lightspeed-tkl",
        device_name: "Logitech G515 LIGHTSPEED TKL",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["g515lightspeedtkl", "g515tkl", "g515"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c355"],
    },
    DeviceRule {
        device_id: "g815-rgb",
        device_name: "Logitech G815 RGB Mechanical",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["g815rgbmechanical", "g815rgb", "g815"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c33f"],
    },
    DeviceRule {
        device_id: "g-pro-keyboard",
        device_name: "Logitech G PRO Keyboard",
        device_kind: DeviceKind::Keyboard,
        name_patterns: &["gprokeyboard", "gprotenkeyless", "gprotkl"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["c339"],
    },
    DeviceRule {
        device_id: "g733-lightspeed",
        device_name: "Logitech G733 LIGHTSPEED",
        device_kind: DeviceKind::Headset,
        name_patterns: &["g733lightspeed", "g733"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["0ab5", "0afe", "0b1f"],
    },
    DeviceRule {
        device_id: "g535-lightspeed",
        device_name: "Logitech G535 LIGHTSPEED",
        device_kind: DeviceKind::Headset,
        name_patterns: &["g535lightspeed", "g535"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["0ac4"],
    },
    DeviceRule {
        device_id: "g935-wireless",
        device_name: "Logitech G935 Wireless",
        device_kind: DeviceKind::Headset,
        name_patterns: &["g935wireless", "g935"],
        exact_names: &[],
        kind_exact_names: &[],
        compound_all: &[],
        compound_none: &[],
        exact_pids: &["0a87"],
    },
];

/// Resolves a raw G HUB model string into LibreGHub metadata.
#[must_use]
pub fn match_ghub_device(raw_model: Option<&str>, raw_type: Option<&str>) -> MatchedDevice {
    let model = raw_model.unwrap_or("").trim();
    let norm = normalize_key(model);
    let expected_kind = infer_kind(&norm, raw_type);

    if !norm.is_empty() {
        for rule in DEVICE_RULES {
            if rule.matches(&norm, expected_kind) {
                return MatchedDevice {
                    device_id: rule.device_id.into(),
                    device_name: rule.device_name.into(),
                    device_kind: Some(rule.device_kind),
                    is_unknown: false,
                };
            }
        }
    }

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
        device_kind: expected_kind,
        is_unknown: true,
    }
}

fn normalize_key(input: &str) -> String {
    input
        .chars()
        .filter(char::is_ascii_alphanumeric)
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
