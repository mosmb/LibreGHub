//! Validated headset sidetone (microphone monitoring) percentage.

use crate::DomainError;

/// Validated sidetone level in the `0..=100` percentage range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SidetoneLevel(u8);

impl SidetoneLevel {
    /// Maximum allowed sidetone percentage.
    pub const MAX_PERCENT: u8 = 100;

    /// Constructs a validated sidetone percentage (`0..=100`).
    pub fn new(percent: u8) -> Result<Self, DomainError> {
        if percent > Self::MAX_PERCENT {
            return Err(DomainError::Validation(format!(
                "sidetone level {percent} exceeds {}%",
                Self::MAX_PERCENT
            )));
        }
        Ok(Self(percent))
    }

    /// Returns the sidetone level as a percentage (`0..=100`).
    #[must_use]
    pub const fn as_percent(self) -> u8 {
        self.0
    }

    /// Converts percentage (`0..=100`) to a raw `0..=128` hardware scale byte.
    #[must_use]
    pub const fn to_raw_128(self) -> u8 {
        ((self.0 as u16 * 128 + 50) / 100) as u8
    }

    /// Converts a raw `0..=128` hardware scale byte back to percentage (`0..=100`).
    #[must_use]
    pub const fn from_raw_128(raw: u8) -> Self {
        let clamped = if raw > 128 { 128 } else { raw };
        let pct = ((clamped as u16 * 100 + 64) / 128) as u8;
        Self(pct)
    }
}
