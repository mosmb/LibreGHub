//! Physical keyboard layout variants supported by local software profiles.

use std::fmt;

use crate::DomainError;

/// Physical keycap and legend layout for keyboard profiles and visualizers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KeyboardLayout {
    /// US ANSI layout.
    #[default]
    Ansi,
    /// European ISO layout.
    Iso,
    /// French AZERTY layout.
    Azerty,
    /// German/Central European QWERTZ layout.
    Qwertz,
}

impl KeyboardLayout {
    /// All supported layouts in display order.
    pub const ALL: [Self; 4] = [Self::Ansi, Self::Iso, Self::Azerty, Self::Qwertz];

    /// Returns the canonical lowercase identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ansi => "ansi",
            Self::Iso => "iso",
            Self::Azerty => "azerty",
            Self::Qwertz => "qwertz",
        }
    }

    /// Returns the human-readable layout label.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Ansi => "ANSI",
            Self::Iso => "ISO",
            Self::Azerty => "AZERTY",
            Self::Qwertz => "QWERTZ",
        }
    }

    /// Parses a layout identifier case-insensitively.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ansi" => Ok(Self::Ansi),
            "iso" => Ok(Self::Iso),
            "azerty" => Ok(Self::Azerty),
            "qwertz" => Ok(Self::Qwertz),
            other => Err(DomainError::Validation(format!(
                "invalid keyboard layout '{other}'; expected ansi, iso, azerty, or qwertz"
            ))),
        }
    }
}

impl fmt::Display for KeyboardLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}
