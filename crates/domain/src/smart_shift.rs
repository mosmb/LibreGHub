//! SmartShift scroll wheel mode and auto-disengage threshold configuration.

use std::fmt;

use crate::DomainError;

/// Operating mode of a dual-mode Logitech SmartShift scroll wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmartShiftMode {
    /// Tactile notched detent scrolling.
    Ratchet,
    /// Low-friction hyper-fast free-spinning scrolling.
    FreeSpin,
}

impl SmartShiftMode {
    /// Returns the canonical lowercase identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ratchet => "ratchet",
            Self::FreeSpin => "free_spin",
        }
    }

    /// Parses a mode identifier case-insensitively.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ratchet" => Ok(Self::Ratchet),
            "free_spin" | "free-spin" | "freespin" => Ok(Self::FreeSpin),
            other => Err(DomainError::Validation(format!(
                "invalid SmartShift mode '{other}'; expected 'ratchet' or 'free_spin'"
            ))),
        }
    }
}

impl fmt::Display for SmartShiftMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Validated SmartShift wheel configuration stored in a [`crate::SoftwareProfile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartShiftConfig {
    /// Active scroll wheel detent mode.
    pub mode: SmartShiftMode,
    /// Auto-disengage wheel force threshold (`1..=255`).
    pub auto_disengage_threshold: u8,
}

impl SmartShiftConfig {
    /// Minimum valid auto-disengage threshold.
    pub const MIN_THRESHOLD: u8 = 1;
    /// Maximum valid auto-disengage threshold.
    pub const MAX_THRESHOLD: u8 = 255;

    /// Constructs a validated SmartShift configuration.
    pub fn new(mode: SmartShiftMode, auto_disengage_threshold: u8) -> Result<Self, DomainError> {
        if !(Self::MIN_THRESHOLD..=Self::MAX_THRESHOLD).contains(&auto_disengage_threshold) {
            return Err(DomainError::Validation(format!(
                "SmartShift auto-disengage threshold {auto_disengage_threshold} outside allowed range {}..={}",
                Self::MIN_THRESHOLD,
                Self::MAX_THRESHOLD
            )));
        }
        Ok(Self {
            mode,
            auto_disengage_threshold,
        })
    }

    /// Validates invariants on this configuration.
    pub fn validate(&self) -> Result<(), DomainError> {
        Self::new(self.mode, self.auto_disengage_threshold).map(|_| ())
    }
}

impl Default for SmartShiftConfig {
    fn default() -> Self {
        Self {
            mode: SmartShiftMode::Ratchet,
            auto_disengage_threshold: 10,
        }
    }
}
