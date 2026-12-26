//! Physical or wireless connection transport mode.

use std::fmt;

/// Active or supported connection modes for a peripheral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionMode {
    /// Direct wired USB connection.
    WiredUsb,
    /// Logitech LIGHTSPEED 2.4 GHz wireless receiver.
    Lightspeed,
    /// Bluetooth connection.
    Bluetooth,
}

impl fmt::Display for ConnectionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::WiredUsb => "USB",
            Self::Lightspeed => "LIGHTSPEED",
            Self::Bluetooth => "Bluetooth",
        };
        f.write_str(label)
    }
}
