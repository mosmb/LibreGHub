//! Physical key LED assignment and USB HID Usage Page `0x07` keycode mapping.

use std::fmt;

use crate::{DomainError, RgbColor};

/// Reserved USB HID keycode values rejected on `0x8081` wire frames.
pub const KEY_CODE_RESERVED_ZERO: u8 = 0x00;
/// Frame list terminator byte on `0x8081` wire frames.
pub const KEY_CODE_TERMINATOR: u8 = 0xFF;

const KEY_NAMES: &[(u8, &str)] = &[
    (0x01, "LOGO"),
    // Letters A..Z (0x04..=0x1D)
    (0x04, "A"),
    (0x05, "B"),
    (0x06, "C"),
    (0x07, "D"),
    (0x08, "E"),
    (0x09, "F"),
    (0x0A, "G"),
    (0x0B, "H"),
    (0x0C, "I"),
    (0x0D, "J"),
    (0x0E, "K"),
    (0x0F, "L"),
    (0x10, "M"),
    (0x11, "N"),
    (0x12, "O"),
    (0x13, "P"),
    (0x14, "Q"),
    (0x15, "R"),
    (0x16, "S"),
    (0x17, "T"),
    (0x18, "U"),
    (0x19, "V"),
    (0x1A, "W"),
    (0x1B, "X"),
    (0x1C, "Y"),
    (0x1D, "Z"),
    // Digits 1..9, 0 (0x1E..=0x27)
    (0x1E, "1"),
    (0x1F, "2"),
    (0x20, "3"),
    (0x21, "4"),
    (0x22, "5"),
    (0x23, "6"),
    (0x24, "7"),
    (0x25, "8"),
    (0x26, "9"),
    (0x27, "0"),
    // Control & whitespace
    (0x28, "ENTER"),
    (0x29, "ESC"),
    (0x2A, "BACKSPACE"),
    (0x2B, "TAB"),
    (0x2C, "SPACE"),
    // Punctuation (0x2D..=0x38)
    (0x2D, "MINUS"),
    (0x2E, "EQUAL"),
    (0x2F, "LBRACKET"),
    (0x30, "RBRACKET"),
    (0x31, "BACKSLASH"),
    (0x32, "HASH"),
    (0x33, "SEMICOLON"),
    (0x34, "QUOTE"),
    (0x35, "GRAVE"),
    (0x36, "COMMA"),
    (0x37, "PERIOD"),
    (0x38, "SLASH"),
    (0x39, "CAPS"),
    // Function keys F1..F12 (0x3A..=0x45)
    (0x3A, "F1"),
    (0x3B, "F2"),
    (0x3C, "F3"),
    (0x3D, "F4"),
    (0x3E, "F5"),
    (0x3F, "F6"),
    (0x40, "F7"),
    (0x41, "F8"),
    (0x42, "F9"),
    (0x43, "F10"),
    (0x44, "F11"),
    (0x45, "F12"),
    // Navigation cluster (0x46..=0x52)
    (0x46, "PRTSC"),
    (0x47, "SCROLLLOCK"),
    (0x48, "PAUSE"),
    (0x49, "INSERT"),
    (0x4A, "HOME"),
    (0x4B, "PGUP"),
    (0x4C, "DELETE"),
    (0x4D, "END"),
    (0x4E, "PGDN"),
    (0x4F, "RIGHT"),
    (0x50, "LEFT"),
    (0x51, "DOWN"),
    (0x52, "UP"),
    // Logitech lighting / media keys
    (0x99, "BRIGHTNESS"),
    (0x9B, "PLAY"),
    (0x9C, "MUTE"),
    (0x9D, "NEXT"),
    (0x9E, "PREV"),
    // Modifiers (0xE0..=0xE7)
    (0xE0, "LCTRL"),
    (0xE1, "LSHIFT"),
    (0xE2, "LALT"),
    (0xE3, "LWIN"),
    (0xE4, "RCTRL"),
    (0xE5, "RSHIFT"),
    (0xE6, "RALT"),
    (0xE7, "RWIN"),
];

const KEY_ALIASES: &[(&str, u8)] = &[
    ("RETURN", 0x28),
    ("ESCAPE", 0x29),
    ("BKSP", 0x2A),
    ("BS", 0x2A),
    ("NONUS_HASH", 0x32),
    ("APOSTROPHE", 0x34),
    ("BACKTICK", 0x35),
    ("TILDE", 0x35),
    ("DOT", 0x37),
    ("CAPSLOCK", 0x39),
    ("PRINTSCREEN", 0x46),
    ("SCRLK", 0x47),
    ("INS", 0x49),
    ("PAGEUP", 0x4B),
    ("DEL", 0x4C),
    ("PAGEDOWN", 0x4E),
    ("LGUI", 0xE3),
    ("LSUPER", 0xE3),
    ("RGUI", 0xE7),
    ("RSUPER", 0xE7),
];

/// Physical WASD (QWERTY) / ZQSD (French AZERTY) cluster sharing identical HID usage codes.
const GROUP_WASD_ZQSD: &[u8] = &[0x1A, 0x04, 0x16, 0x07];
const GROUP_ARROWS: &[u8] = &[0x52, 0x50, 0x51, 0x4F];
const GROUP_FKEYS: &[u8] = &[
    0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45,
];
const GROUP_MODIFIERS: &[u8] = &[0xE0, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7];

const TKL_MATRIX_KEYS: &[u8] = &[
    // G Logo
    0x01, // A..Z
    0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13,
    0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, // 1..9, 0
    0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
    // Control, whitespace, punctuation, CAPS
    0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
    0x38, 0x39, // F1..F12
    0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45,
    // Navigation & arrows
    0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52,
    // Modifiers
    0xE0, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7,
];

/// Validates that a `0x8081` keycode is strictly within `0x01..=0xFE`.
pub fn validate_key_code(key_code: u8) -> Result<u8, DomainError> {
    if key_code == KEY_CODE_RESERVED_ZERO || key_code == KEY_CODE_TERMINATOR {
        return Err(DomainError::Validation(format!(
            "invalid HID keycode 0x{key_code:02X}: 0x00 and 0xFF are reserved"
        )));
    }
    Ok(key_code)
}

/// Returns the canonical name for a known USB HID Usage Page `0x07` keycode.
#[must_use]
pub fn key_name(key_code: u8) -> Option<&'static str> {
    KEY_NAMES
        .iter()
        .find(|&&(code, _)| code == key_code)
        .map(|&(_, name)| name)
}

/// Formats a keycode as its canonical name or uppercase `0xNN` hex fallback.
#[must_use]
pub fn format_key_code(key_code: u8) -> String {
    key_name(key_code).map_or_else(|| format!("0x{key_code:02X}"), str::to_string)
}

/// Expands a named key group alias (`WASD`, `ZQSD`, `ARROWS`, `FKEYS`, `MODIFIERS`).
#[must_use]
pub fn expand_key_group(alias: &str) -> Option<&'static [u8]> {
    match alias.trim().to_ascii_uppercase().as_str() {
        "WASD" | "ZQSD" => Some(GROUP_WASD_ZQSD),
        "ARROWS" => Some(GROUP_ARROWS),
        "FKEYS" => Some(GROUP_FKEYS),
        "MODIFIERS" => Some(GROUP_MODIFIERS),
        _ => None,
    }
}

/// Returns the standard physical TKL key matrix (including G logo key `0x01`).
#[must_use]
pub const fn tkl_matrix_keys() -> &'static [u8] {
    TKL_MATRIX_KEYS
}

/// Parses a single key name, alias, or raw hex code (`0x01..=0xFE`).
pub fn parse_key_code(input: &str) -> Result<u8, DomainError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Validation("key name cannot be empty".into()));
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if hex.is_empty() || hex.len() > 2 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(DomainError::Validation(format!(
                "invalid raw keycode '{input}'"
            )));
        }
        let code = u8::from_str_radix(hex, 16)
            .map_err(|_| DomainError::Validation(format!("invalid raw keycode '{input}'")))?;
        return validate_key_code(code);
    }
    let upper = trimmed.to_ascii_uppercase();
    if let Some(&(code, _)) = KEY_NAMES.iter().find(|&&(_, name)| name == upper) {
        return Ok(code);
    }
    if let Some(&(_, code)) = KEY_ALIASES.iter().find(|&&(alias, _)| alias == upper) {
        return Ok(code);
    }
    Err(DomainError::Validation(format!(
        "unknown key name '{input}'"
    )))
}

/// Parses a key selector into one or more validated keycodes.
///
/// Expands group aliases (`WASD`, `ZQSD`, `ARROWS`, `FKEYS`, `MODIFIERS`) or delegates
/// to [`parse_key_code`] for single keys and raw `0xNN` codes.
pub fn parse_key_selector(input: &str) -> Result<Vec<u8>, DomainError> {
    if let Some(group) = expand_key_group(input) {
        return Ok(group.to_vec());
    }
    parse_key_code(input).map(|code| vec![code])
}

/// A validated per-key RGB LED assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyLedColor {
    /// USB HID Usage Page `0x07` physical keycode (`0x01..=0xFE`).
    pub key_code: u8,
    /// Target RGB color for this key.
    pub color: RgbColor,
}

impl KeyLedColor {
    /// Constructs a validated key LED color assignment.
    pub fn new(key_code: u8, color: RgbColor) -> Result<Self, DomainError> {
        validate_key_code(key_code)?;
        Ok(Self { key_code, color })
    }
}

impl fmt::Display for KeyLedColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}={}", format_key_code(self.key_code), self.color)
    }
}
