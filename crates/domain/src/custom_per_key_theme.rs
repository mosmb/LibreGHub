//! Validated custom per-key RGB keyboard theme built on [`KeyLedColor`] and [`PerKeyLightingFrame`].

use crate::{DomainError, KeyLedColor, PerKeyLightingFrame};

/// User-authored named per-key RGB lighting theme (up to 108 unique keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomPerKeyTheme {
    name: String,
    entries: Vec<KeyLedColor>,
}

impl CustomPerKeyTheme {
    /// Maximum unique key LED entries permitted in a single custom theme.
    pub const MAX_KEYS: usize = 108;
    /// Maximum UTF-8 byte length for a theme name.
    pub const MAX_NAME_LEN: usize = 64;

    /// Validates a theme name and key LED entries, deduplicating duplicate keys (last entry wins).
    pub fn new(name: String, entries: Vec<KeyLedColor>) -> Result<Self, DomainError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(DomainError::Validation(
                "custom per-key theme name must not be empty".into(),
            ));
        }
        if trimmed.len() > Self::MAX_NAME_LEN {
            return Err(DomainError::Validation(format!(
                "custom per-key theme name length {} exceeds maximum {}",
                trimmed.len(),
                Self::MAX_NAME_LEN
            )));
        }
        let validated = PerKeyLightingFrame::new(entries, 100)?;
        if validated.len() > Self::MAX_KEYS {
            return Err(DomainError::Validation(format!(
                "custom per-key theme key count {} exceeds maximum {}",
                validated.len(),
                Self::MAX_KEYS
            )));
        }
        Ok(Self {
            name: trimmed.to_string(),
            entries: validated.entries,
        })
    }

    /// Returns the trimmed, non-empty theme name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the validated, deduplicated per-key color entries.
    #[must_use]
    pub fn entries(&self) -> &[KeyLedColor] {
        &self.entries
    }

    /// Converts this theme into a validated [`PerKeyLightingFrame`] at the given brightness (`0..=100`).
    pub fn to_frame(&self, brightness: u8) -> Result<PerKeyLightingFrame, DomainError> {
        PerKeyLightingFrame::new(self.entries.clone(), brightness)
    }

    /// Returns the number of unique key assignments in this theme.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when this theme contains no key assignments.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
