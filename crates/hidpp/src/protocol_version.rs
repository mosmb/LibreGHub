//! HID++ protocol version returned by `IRoot::ping`.

/// Major and minor HID++ protocol version numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtocolVersion {
    /// Major version (must be `>= 2` for HID++ 2.0).
    pub major: u8,
    /// Minor version.
    pub minor: u8,
}

impl ProtocolVersion {
    /// Creates a new protocol version value.
    #[must_use]
    pub const fn new(major: u8, minor: u8) -> Self {
        Self { major, minor }
    }

    /// Returns `true` when this version supports HID++ 2.0 feature discovery.
    #[must_use]
    pub const fn supports_hidpp20(self) -> bool {
        self.major >= 2
    }
}
