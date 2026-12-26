//! Headset `Sidetone` (`0x8300`) codec using the hardware `0..=100` percentage scale.

use domain::{DomainError, SidetoneLevel};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes a `getSidetone` (`0x8300` fn `0`) request.
pub fn encode_get_sidetone(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `getSidetone` (`0x8300` fn `0`) response (`0..=100`) into [`SidetoneLevel`].
pub fn decode_sidetone(packet: &HidppPacket) -> Result<SidetoneLevel, DomainError> {
    packet.check_error()?;
    let raw = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing sidetone byte".into()))?;
    SidetoneLevel::new(raw.min(SidetoneLevel::MAX_PERCENT))
}

/// Encodes a `setSidetone` (`0x8300` fn `1`) request using the `0..=100` hardware scale.
pub fn encode_set_sidetone(
    device_index: u8,
    feature_index: u8,
    level: SidetoneLevel,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[level.as_percent()],
    )
}
