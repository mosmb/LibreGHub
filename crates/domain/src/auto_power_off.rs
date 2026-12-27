//! Validated headset auto-power-off timeout (`0x1F20` v2+).

use std::fmt;

/// Auto-power-off inactivity timeout in minutes (`0` = Never / disabled, `1..=255` minutes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutoPowerOffTimeout(u8);

impl AutoPowerOffTimeout {
    /// Wire value disabling automatic power-off.
    pub const NEVER: u8 = 0;

    /// Common preset values in minutes (`0` = Never).
    pub const PRESETS: [u8; 4] = [0, 5, 15, 30];

    /// Constructs a timeout from minutes (`0` disables auto-power-off).
    #[must_use]
    pub const fn new(minutes: u8) -> Self {
        Self(minutes)
    }

    /// Returns a timeout that disables automatic power-off (`0` minutes).
    #[must_use]
    pub const fn disabled() -> Self {
        Self(Self::NEVER)
    }

    /// Returns the raw timeout in minutes (`0` when disabled).
    #[must_use]
    pub const fn as_minutes(self) -> u8 {
        self.0
    }

    /// Returns `true` when automatic power-off is disabled (`0` minutes).
    #[must_use]
    pub const fn is_disabled(self) -> bool {
        self.0 == Self::NEVER
    }
}

impl fmt::Display for AutoPowerOffTimeout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_disabled() {
            f.write_str("Never")
        } else {
            write!(f, "{} min", self.0)
        }
    }
}
