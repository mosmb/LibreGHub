//! Single sensor DPI stage with range invariants.

use crate::DomainError;

/// A validated DPI sensitivity stage (independent X and Y axes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpiStage {
    /// Zero-based stage slot (`0..=4`).
    pub index: u8,
    /// Horizontal DPI value.
    pub x: u16,
    /// Vertical DPI value.
    pub y: u16,
}

impl DpiStage {
    /// Minimum safe sensor DPI supported across V1 mice.
    pub const MIN_DPI: u16 = 50;
    /// Maximum sensor DPI supported across V1 mice (for example HERO 2).
    pub const MAX_DPI: u16 = 44_000;
    /// Maximum stage index (`0..=4`, five stages).
    pub const MAX_INDEX: u8 = 4;

    /// Constructs a validated DPI stage with independent X and Y values.
    pub fn new(index: u8, x: u16, y: u16) -> Result<Self, DomainError> {
        if index > Self::MAX_INDEX {
            return Err(DomainError::Validation(format!(
                "DPI stage index {index} exceeds maximum {}",
                Self::MAX_INDEX
            )));
        }
        Self::validate_axis("x", x)?;
        Self::validate_axis("y", y)?;
        Ok(Self { index, x, y })
    }

    /// Constructs a validated symmetric DPI stage (`x == y`).
    pub fn symmetric(index: u8, dpi: u16) -> Result<Self, DomainError> {
        Self::new(index, dpi, dpi)
    }

    fn validate_axis(axis: &str, value: u16) -> Result<(), DomainError> {
        if !(Self::MIN_DPI..=Self::MAX_DPI).contains(&value) {
            return Err(DomainError::Validation(format!(
                "DPI {axis} value {value} outside allowed range {}..={}",
                Self::MIN_DPI,
                Self::MAX_DPI
            )));
        }
        Ok(())
    }
}
