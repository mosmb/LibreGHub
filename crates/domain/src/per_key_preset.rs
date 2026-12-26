//! Built-in per-key RGB presets using layout-independent physical HID keycodes.

use std::fmt;
use std::str::FromStr;

use crate::DomainError;

const FPS_WASD_ZQSD_KEYS: &[u8] = &[
    0x1A, // W (QWERTY) / Z (AZERTY)
    0x04, // A (QWERTY) / Q (AZERTY)
    0x16, // S
    0x07, // D
    0xE1, // LSHIFT
    0xE0, // LCTRL
    0x2C, // SPACE
    0x15, // R
    0x08, // E
    0x09, // F
];

const MOBA_QWER_KEYS: &[u8] = &[
    0x14, // Q
    0x1A, // W
    0x08, // E
    0x15, // R
    0x07, // D
    0x09, // F
    0x1E, // 1
    0x1F, // 2
    0x20, // 3
    0x21, // 4
    0x05, // B
    0x2C, // SPACE
];

const ARROWS_MODIFIERS_KEYS: &[u8] = &[
    0x52, // UP
    0x50, // LEFT
    0x51, // DOWN
    0x4F, // RIGHT
    0xE0, // LCTRL
    0xE1, // LSHIFT
    0xE2, // LALT
    0xE3, // LWIN
    0xE4, // RCTRL
    0xE5, // RSHIFT
    0xE6, // RALT
    0xE7, // RWIN
];

/// Built-in per-key RGB layout presets for Logitech TKL and full-size keyboards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PerKeyPreset {
    /// Turns all TKL matrix keys off (`#000000`).
    Off,
    /// Highlights physical WASD (QWERTY) / ZQSD (AZERTY) and core FPS action keys.
    FpsWasdZqsd,
    /// Highlights QWER, summoner spells, item slots `1..=4`, recall `B`, and `SPACE`.
    MobaQwer,
    /// Highlights arrow keys and all left/right modifier keys.
    ArrowsModifiers,
}

impl PerKeyPreset {
    /// All built-in presets in display order.
    pub const ALL: [Self; 4] = [
        Self::Off,
        Self::FpsWasdZqsd,
        Self::MobaQwer,
        Self::ArrowsModifiers,
    ];

    /// Canonical CLI slug for this preset.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::FpsWasdZqsd => "fps-wasd-zqsd",
            Self::MobaQwer => "moba-qwer",
            Self::ArrowsModifiers => "arrows-modifiers",
        }
    }

    /// Short human-readable label for this preset.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::FpsWasdZqsd => "FPS (WASD / ZQSD)",
            Self::MobaQwer => "MOBA (QWER)",
            Self::ArrowsModifiers => "Arrows & Modifiers",
        }
    }

    /// Physical USB HID Usage Page `0x07` keycodes highlighted with the accent color.
    #[must_use]
    pub const fn highlight_keys(self) -> &'static [u8] {
        match self {
            Self::Off => &[],
            Self::FpsWasdZqsd => FPS_WASD_ZQSD_KEYS,
            Self::MobaQwer => MOBA_QWER_KEYS,
            Self::ArrowsModifiers => ARROWS_MODIFIERS_KEYS,
        }
    }

    /// Parses a preset CLI slug (case-insensitive).
    pub fn parse_slug(input: &str) -> Result<Self, DomainError> {
        let normalized = input.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "off" => Ok(Self::Off),
            "fps-wasd-zqsd" | "fps" | "wasd" | "zqsd" | "wasd-zqsd" => Ok(Self::FpsWasdZqsd),
            "moba-qwer" | "moba" | "qwer" => Ok(Self::MobaQwer),
            "arrows-modifiers" | "arrows" => Ok(Self::ArrowsModifiers),
            _ => Err(DomainError::Validation(format!(
                "unknown per-key preset '{input}' (expected: off, fps-wasd-zqsd, moba-qwer, arrows-modifiers)"
            ))),
        }
    }
}

impl fmt::Display for PerKeyPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for PerKeyPreset {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_slug(s)
    }
}
