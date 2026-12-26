//! Peripheral hardware category.

use std::fmt;

/// Supported Logitech G peripheral classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    /// Gaming mouse.
    Mouse,
    /// Gaming keyboard.
    Keyboard,
    /// Gaming headset (V1: detection, native status, sidetone where supported).
    Headset,
}

impl fmt::Display for DeviceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Mouse => "mouse",
            Self::Keyboard => "keyboard",
            Self::Headset => "headset",
        };
        f.write_str(label)
    }
}
