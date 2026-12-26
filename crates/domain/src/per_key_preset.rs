//! Built-in per-key RGB presets using layout-independent physical HID keycodes.

use std::fmt;
use std::str::FromStr;

use crate::DomainError;

const KEY_A: u8 = 0x04;
const KEY_B: u8 = 0x05;
const KEY_D: u8 = 0x07;
const KEY_E: u8 = 0x08;
const KEY_F: u8 = 0x09;
const KEY_Q: u8 = 0x14;
const KEY_R: u8 = 0x15;
const KEY_S: u8 = 0x16;
const KEY_W: u8 = 0x1A;
const KEY_1: u8 = 0x1E;
const KEY_2: u8 = 0x1F;
const KEY_3: u8 = 0x20;
const KEY_4: u8 = 0x21;
const KEY_SPACE: u8 = 0x2C;
const KEY_RIGHT: u8 = 0x4F;
const KEY_LEFT: u8 = 0x50;
const KEY_DOWN: u8 = 0x51;
const KEY_UP: u8 = 0x52;
const KEY_LCTRL: u8 = 0xE0;
const KEY_LSHIFT: u8 = 0xE1;
const KEY_LALT: u8 = 0xE2;
const KEY_LWIN: u8 = 0xE3;
const KEY_RCTRL: u8 = 0xE4;
const KEY_RSHIFT: u8 = 0xE5;
const KEY_RALT: u8 = 0xE6;
const KEY_RWIN: u8 = 0xE7;

const FPS_WASD_ZQSD_KEYS: &[u8] = &[
    KEY_W, KEY_A, KEY_S, KEY_D, KEY_LSHIFT, KEY_LCTRL, KEY_SPACE, KEY_R, KEY_E, KEY_F,
];

const MOBA_QWER_KEYS: &[u8] = &[
    KEY_Q, KEY_W, KEY_E, KEY_R, KEY_D, KEY_F, KEY_1, KEY_2, KEY_3, KEY_4, KEY_B, KEY_SPACE,
];

const ARROWS_MODIFIERS_KEYS: &[u8] = &[
    KEY_UP, KEY_LEFT, KEY_DOWN, KEY_RIGHT, KEY_LCTRL, KEY_LSHIFT, KEY_LALT, KEY_LWIN, KEY_RCTRL,
    KEY_RSHIFT, KEY_RALT, KEY_RWIN,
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
