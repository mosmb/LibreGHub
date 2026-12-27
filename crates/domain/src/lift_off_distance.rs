//! Sensor lift-off distance (`LOD`) preset used by `ExtendedAdjustableDpi` (`0x2202`).

use std::fmt;

use crate::DomainError;

/// Validated sensor lift-off distance setting (`1` Low, `2` Medium, `3` High).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LiftOffDistance {
    /// Low lift-off distance (`0x01`).
    Low = 1,
    /// Medium lift-off distance (`0x02`).
    Medium = 2,
    /// High lift-off distance (`0x03`).
    High = 3,
}

impl LiftOffDistance {
    /// All supported lift-off distance presets in ascending order.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// Parses a wire byte from `0x2202` (`1`, `2`, or `3`).
    pub fn from_wire_byte(byte: u8) -> Result<Self, DomainError> {
        match byte {
            1 => Ok(Self::Low),
            2 => Ok(Self::Medium),
            3 => Ok(Self::High),
            other => Err(DomainError::Validation(format!(
                "invalid lift-off distance wire byte {other}; expected 1 (low), 2 (medium), or 3 (high)"
            ))),
        }
    }

    /// Returns the HID++ `0x2202` wire byte (`1`, `2`, or `3`).
    #[must_use]
    pub const fn as_wire_byte(self) -> u8 {
        self as u8
    }

    /// Parses a user-facing string or numeric preset (`low`/`1`, `medium`/`med`/`2`, `high`/`3`).
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" | "1" => Ok(Self::Low),
            "medium" | "med" | "2" => Ok(Self::Medium),
            "high" | "3" => Ok(Self::High),
            other => Err(DomainError::Validation(format!(
                "invalid lift-off distance '{other}'; expected low, medium, or high"
            ))),
        }
    }

    /// Returns the canonical lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

impl fmt::Display for LiftOffDistance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
