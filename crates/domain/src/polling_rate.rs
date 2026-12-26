//! USB/LIGHTSPEED polling rate values up to 8 kHz.

use std::fmt;

use crate::DomainError;

/// Supported HID++ report/polling rates up to 8000 Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PollingRate {
    /// 125 Hz (8000 us interval).
    Hz125,
    /// 250 Hz (4000 us interval).
    Hz250,
    /// 500 Hz (2000 us interval).
    Hz500,
    /// 1000 Hz (1000 us interval).
    Hz1000,
    /// 2000 Hz (500 us interval).
    Hz2000,
    /// 4000 Hz (250 us interval).
    Hz4000,
    /// 8000 Hz (125 us interval).
    Hz8000,
}

impl PollingRate {
    /// Returns the polling rate in hertz.
    #[must_use]
    pub const fn as_hz(self) -> u16 {
        match self {
            Self::Hz125 => 125,
            Self::Hz250 => 250,
            Self::Hz500 => 500,
            Self::Hz1000 => 1000,
            Self::Hz2000 => 2000,
            Self::Hz4000 => 4000,
            Self::Hz8000 => 8000,
        }
    }

    /// Returns the report interval in microseconds.
    #[must_use]
    pub const fn interval_us(self) -> u16 {
        match self {
            Self::Hz125 => 8000,
            Self::Hz250 => 4000,
            Self::Hz500 => 2000,
            Self::Hz1000 => 1000,
            Self::Hz2000 => 500,
            Self::Hz4000 => 250,
            Self::Hz8000 => 125,
        }
    }

    /// Returns `true` when this rate exceeds 1000 Hz and requires extended report rate (`0x8061`).
    #[must_use]
    pub const fn is_high_speed(self) -> bool {
        self.as_hz() > 1000
    }

    /// Parses a polling rate from hertz.
    pub fn from_hz(hz: u16) -> Result<Self, DomainError> {
        match hz {
            125 => Ok(Self::Hz125),
            250 => Ok(Self::Hz250),
            500 => Ok(Self::Hz500),
            1000 => Ok(Self::Hz1000),
            2000 => Ok(Self::Hz2000),
            4000 => Ok(Self::Hz4000),
            8000 => Ok(Self::Hz8000),
            _ => Err(DomainError::Validation(format!(
                "unsupported polling rate {hz} Hz"
            ))),
        }
    }
}

impl fmt::Display for PollingRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.as_hz())
    }
}
