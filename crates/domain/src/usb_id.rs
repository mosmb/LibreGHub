//! USB Vendor ID and Product ID identifier.

use std::fmt;

/// A USB Vendor ID and Product ID pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UsbId {
    /// USB Vendor ID (for Logitech, `0x046D`).
    pub vid: u16,
    /// USB Product ID.
    pub pid: u16,
}

impl UsbId {
    /// Logitech, Inc. USB Vendor ID.
    pub const LOGITECH_VID: u16 = 0x046D;

    /// Creates a new USB ID pair.
    #[must_use]
    pub const fn new(vid: u16, pid: u16) -> Self {
        Self { vid, pid }
    }

    /// Creates a USB ID pair with Logitech's Vendor ID.
    #[must_use]
    pub const fn logitech(pid: u16) -> Self {
        Self::new(Self::LOGITECH_VID, pid)
    }

    /// Returns `true` when this USB ID belongs to Logitech.
    #[must_use]
    pub const fn is_logitech(self) -> bool {
        self.vid == Self::LOGITECH_VID
    }
}

impl fmt::Display for UsbId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04x}:{:04x}", self.vid, self.pid)
    }
}
