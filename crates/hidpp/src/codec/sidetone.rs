//! Headset `Sidetone` (`0x8300`) codec.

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

/// Decodes a `getSidetone` (`0x8300`) response into a validated [`SidetoneLevel`].
pub fn decode_sidetone(packet: &HidppPacket) -> Result<SidetoneLevel, DomainError> {
    packet.check_error()?;
    let raw = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing sidetone byte".into()))?;
    Ok(SidetoneLevel::from_raw_128(raw))
}

/// Encodes a `setSidetone` (`0x8300` fn `1`) request.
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
        &[level.to_raw_128()],
    )
}
