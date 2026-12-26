//! `IRoot` (`0x0000`) and `IFeatureSet` (`0x0001`) discovery codecs.

use domain::DomainError;

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{FeatureEntry, FeatureId, HidppPacket, ProtocolVersion, ReportId};

/// Builds an `IRoot::getFeature(feature_id)` request (feature index `0`, fn `0`).
pub fn encode_get_feature(
    device_index: u8,
    feature_id: FeatureId,
) -> Result<HidppPacket, DomainError> {
    let id = feature_id.raw().to_be_bytes();
    HidppPacket::new(
        ReportId::Short,
        device_index,
        0x00,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[id[0], id[1], 0x00],
    )
}

/// Decodes an `IRoot::getFeature` response into `(index, flags, version)`.
pub fn decode_get_feature(packet: &HidppPacket) -> Result<(u8, u8, u8), DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short getFeature response".into(),
        ));
    }
    Ok((p[0], p[1], p[2]))
}

/// Builds an `IRoot::getProtocolVersion(ping_data)` request (feature index `0`, fn `1`).
pub fn encode_ping(device_index: u8, ping_byte: u8) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        0x00,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x00, 0x00, ping_byte],
    )
}

/// Decodes an `IRoot::getProtocolVersion` response and validates the echoed ping byte.
pub fn decode_ping(
    packet: &HidppPacket,
    expected_ping: u8,
) -> Result<ProtocolVersion, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket("short ping response".into()));
    }
    if p[2] != expected_ping {
        return Err(DomainError::InvalidPacket(format!(
            "ping echo mismatch: expected 0x{expected_ping:02X}, got 0x{:02X}",
            p[2]
        )));
    }
    Ok(ProtocolVersion::new(p[0], p[1]))
}

/// Builds an `IFeatureSet::getCount()` request (fn `0`).
pub fn encode_get_feature_count(
    device_index: u8,
    feature_set_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_set_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes an `IFeatureSet::getCount()` response.
pub fn decode_get_feature_count(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing feature count".into()))
}

/// Builds an `IFeatureSet::getFeatureId(index)` request (fn `1`) using a long report
/// so `p[3]` (`feature_version`) is reliably returned on real HID++ 2.0 devices (`v1+`).
pub fn encode_get_feature_id(
    device_index: u8,
    feature_set_index: u8,
    table_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_set_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[table_index],
    )
}

/// Decodes an `IFeatureSet::getFeatureId(index)` response.
pub fn decode_get_feature_id(
    table_index: u8,
    packet: &HidppPacket,
) -> Result<FeatureEntry, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short getFeatureId response".into(),
        ));
    }
    let id = u16::from_be_bytes([p[0], p[1]]);
    Ok(FeatureEntry {
        index: table_index,
        feature_id: FeatureId(id),
        flags: p[2],
        version: p.get(3).copied().unwrap_or(0),
    })
}
