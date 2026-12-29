//! `AngleSnapping` (`0x2230`) wire codec for optical mouse sensors.

use domain::DomainError;

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes `AngleSnapping::getAngleSnapping` (`0x2230` fn `0`).
pub fn encode_get_angle_snapping(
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

/// Decodes `AngleSnapping::getAngleSnapping` (`0x2230` fn `0`) boolean state.
pub fn decode_angle_snapping(packet: &HidppPacket) -> Result<bool, DomainError> {
    packet.check_error()?;
    let state = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x2230 angle snapping byte".into()))?;
    Ok((state & 0x01) != 0)
}

/// Encodes `AngleSnapping::setAngleSnapping` (`0x2230` fn `1`).
pub fn encode_set_angle_snapping(
    device_index: u8,
    feature_index: u8,
    enabled: bool,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[u8::from(enabled)],
    )
}
