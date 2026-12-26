//! `DeviceName` (`0x0005`) codec.

use domain::DomainError;

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Builds a `DeviceName::getCount()` request (fn `0`).
pub fn encode_get_count(device_index: u8, feature_index: u8) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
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

/// Builds a `DeviceName::getName(offset)` request (fn `1`).
pub fn encode_get_name_chunk(
    device_index: u8,
    feature_index: u8,
    offset: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[offset],
    )
}

/// Decodes a chunk of UTF-8 device name bytes from a `DeviceName::getName` response.
pub fn decode_name_chunk(packet: &HidppPacket, remaining: usize) -> Result<Vec<u8>, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    let take = remaining.min(p.len());
    Ok(p[..take].to_vec())
}
