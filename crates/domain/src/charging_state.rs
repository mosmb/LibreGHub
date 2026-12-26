//! Wireless battery charging state.

use std::fmt;

/// Charging state reported by HID++ battery features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChargingState {
    /// Running on battery.
    Discharging,
    /// Actively charging.
    Charging,
    /// Nearly full charge.
    AlmostFull,
    /// Fully charged.
    Full,
    /// Slow trickle recharge (HID++ status code `4`).
    SlowRecharge,
    /// Hardware reported a charging fault.
    Error,
}

impl fmt::Display for ChargingState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Discharging => "discharging",
            Self::Charging => "charging",
            Self::AlmostFull => "almost full",
            Self::Full => "full",
            Self::SlowRecharge => "slow recharge",
            Self::Error => "error",
        };
        f.write_str(label)
    }
}
