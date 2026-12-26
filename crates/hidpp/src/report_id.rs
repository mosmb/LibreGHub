//! HID++ report IDs and exact frame byte lengths.

use domain::DomainError;

/// Standard HID++ 2.0 report types and fixed wire lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ReportId {
    /// Short report (`0x10`, 7 bytes total, 3 payload bytes).
    Short = 0x10,
    /// Long report (`0x11`, 20 bytes total, 16 payload bytes).
    Long = 0x11,
    /// Very-long report (`0x12`, 64 bytes total, 60 payload bytes).
    VeryLong = 0x12,
}

impl ReportId {
    /// Header size shared by all HID++ 2.0 frames.
    pub const HEADER_LEN: usize = 4;

    /// Parses a HID++ report ID byte.
    pub fn from_byte(byte: u8) -> Result<Self, DomainError> {
        match byte {
            0x10 => Ok(Self::Short),
            0x11 => Ok(Self::Long),
            0x12 => Ok(Self::VeryLong),
            other => Err(DomainError::InvalidPacket(format!(
                "unrecognized HID++ report ID 0x{other:02X}"
            ))),
        }
    }

    /// Returns the raw report ID byte.
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        self as u8
    }

    /// Returns the exact total frame length in bytes.
    #[must_use]
    pub const fn frame_len(self) -> usize {
        match self {
            Self::Short => 7,
            Self::Long => 20,
            Self::VeryLong => 64,
        }
    }

    /// Returns the exact payload length in bytes (excluding the 4-byte header).
    #[must_use]
    pub const fn payload_len(self) -> usize {
        self.frame_len() - Self::HEADER_LEN
    }
}
