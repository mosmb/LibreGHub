//! `FnInversion` (`0x40A0`), `NewFnInversion` (`0x40A2`), and `FnInversionMultiHost` (`0x40A3`).

use domain::{DomainError, FnInversionState};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Sentinel host index selecting the currently active host on `0x40A3`.
pub const HOST_CURRENT: u8 = FnInversionState::CURRENT_HOST;

/// Encodes `getGlobalFnInversion` (`0x40A0` / `0x40A2` fn `0x00`).
pub fn encode_get_fn_inversion(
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

/// Decodes `getGlobalFnInversion` (`0x40A0` / `0x40A2` fn `0x00`).
pub fn decode_fn_inversion(packet: &HidppPacket) -> Result<FnInversionState, DomainError> {
    packet.check_error()?;
    let raw = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing FnInversion state byte".into()))?;
    Ok(FnInversionState::simple(raw & 0x01 != 0))
}

/// Encodes `setGlobalFnInversion` (`0x40A0` / `0x40A2` fn `0x01`).
pub fn encode_set_fn_inversion(
    device_index: u8,
    feature_index: u8,
    inverted: bool,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[u8::from(inverted)],
    )
}

/// Encodes `FnInversionMultiHost::getGlobalFnInversion` (`0x40A3` fn `0x00`).
pub fn encode_get_fn_inversion_multi_host(
    device_index: u8,
    feature_index: u8,
    host_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[host_index],
    )
}

/// Decodes `FnInversionMultiHost::getGlobalFnInversion` (`0x40A3` fn `0x00`).
pub fn decode_fn_inversion_multi_host(
    packet: &HidppPacket,
) -> Result<FnInversionState, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 4 {
        return Err(DomainError::InvalidPacket(
            "short 0x40A3 getGlobalFnInversion response".into(),
        ));
    }
    Ok(FnInversionState::multi_host(
        p[0],
        p[1] & 0x01 != 0,
        p[2] & 0x01 != 0,
        p[3],
    ))
}

/// Encodes `FnInversionMultiHost::setGlobalFnInversion` (`0x40A3` fn `0x01`).
pub fn encode_set_fn_inversion_multi_host(
    device_index: u8,
    feature_index: u8,
    host_index: u8,
    inverted: bool,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[host_index, u8::from(inverted)],
    )
}
