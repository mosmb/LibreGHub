//! `DeviceName` (`0x0005`) codec.

use domain::{DeviceKind, DomainError};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// HID++ 2.0 device type enum returned by `DeviceName::getDeviceType` (`0x0005` fn `2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HidppDeviceType {
    /// Keyboard (`0x00`).
    Keyboard,
    /// Remote control (`0x01`).
    RemoteControl,
    /// Numpad (`0x02`).
    Numpad,
    /// Mouse (`0x03`).
    Mouse,
    /// Trackpad (`0x04`).
    Trackpad,
    /// Trackball (`0x05`).
    Trackball,
    /// Presenter (`0x06`).
    Presenter,
    /// Wireless receiver (`0x07`).
    Receiver,
    /// Headset (`0x08`).
    Headset,
    /// Unrecognized device type byte.
    Unknown(u8),
}

impl HidppDeviceType {
    /// Decodes a raw HID++ 2.0 device type byte.
    #[must_use]
    pub const fn from_byte(raw: u8) -> Self {
        match raw {
            0x00 => Self::Keyboard,
            0x01 => Self::RemoteControl,
            0x02 => Self::Numpad,
            0x03 => Self::Mouse,
            0x04 => Self::Trackpad,
            0x05 => Self::Trackball,
            0x06 => Self::Presenter,
            0x07 => Self::Receiver,
            0x08 => Self::Headset,
            other => Self::Unknown(other),
        }
    }

    /// Returns the raw HID++ 2.0 device type byte.
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        match self {
            Self::Keyboard => 0x00,
            Self::RemoteControl => 0x01,
            Self::Numpad => 0x02,
            Self::Mouse => 0x03,
            Self::Trackpad => 0x04,
            Self::Trackball => 0x05,
            Self::Presenter => 0x06,
            Self::Receiver => 0x07,
            Self::Headset => 0x08,
            Self::Unknown(other) => other,
        }
    }

    /// Maps this HID++ device type into a [`DeviceKind`] when supported by LibreGHub.
    #[must_use]
    pub const fn to_device_kind(self) -> Option<DeviceKind> {
        match self {
            Self::Keyboard | Self::RemoteControl | Self::Numpad => Some(DeviceKind::Keyboard),
            Self::Mouse | Self::Trackpad | Self::Trackball | Self::Presenter => {
                Some(DeviceKind::Mouse)
            }
            Self::Headset => Some(DeviceKind::Headset),
            Self::Receiver | Self::Unknown(_) => None,
        }
    }
}

/// Builds a `DeviceName::getCount()` request (fn `0`, long report).
pub fn encode_get_count(device_index: u8, feature_index: u8) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `DeviceName::getCount()` response.
pub fn decode_get_count(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing device name length".into()))
}

/// Builds a `DeviceName::getName(offset)` request (fn `1`, long report).
pub fn encode_get_name_chunk(
    device_index: u8,
    feature_index: u8,
    offset: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[offset],
    )
}

/// Decodes a chunk of UTF-8 device name bytes from a `DeviceName::getName` response,
/// trimming trailing NUL padding bytes.
pub fn decode_name_chunk(packet: &HidppPacket, remaining: usize) -> Result<Vec<u8>, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    let take = remaining.min(p.len());
    let mut chunk = p[..take].to_vec();
    while chunk.last() == Some(&0) {
        chunk.pop();
    }
    Ok(chunk)
}

/// Builds a `DeviceName::getDeviceType()` request (fn `2`, long report).
pub fn encode_get_device_type(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `DeviceName::getDeviceType()` response into [`HidppDeviceType`].
pub fn decode_device_type(packet: &HidppPacket) -> Result<HidppDeviceType, DomainError> {
    packet.check_error()?;
    let raw = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing device type byte".into()))?;
    Ok(HidppDeviceType::from_byte(raw))
}
