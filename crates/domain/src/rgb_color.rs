//! 24-bit RGB color value for LIGHTSYNC lighting.

use std::fmt;

use crate::DomainError;

/// An RGB lighting color value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RgbColor {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
}

impl RgbColor {
    /// Creates a new RGB color.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses a `#RRGGBB` or `RRGGBB` hex string.
    pub fn parse_hex(input: &str) -> Result<Self, DomainError> {
        let hex = input.strip_prefix('#').unwrap_or(input);
        if hex.len() != 6 || !hex.is_ascii() {
            return Err(DomainError::Validation(format!(
                "invalid RGB hex color '{input}'"
            )));
        }
        let r = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| DomainError::Validation(format!("invalid RGB hex color '{input}'")))?;
        let g = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| DomainError::Validation(format!("invalid RGB hex color '{input}'")))?;
        let b = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| DomainError::Validation(format!("invalid RGB hex color '{input}'")))?;
        Ok(Self { r, g, b })
    }
}

impl fmt::Display for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}
