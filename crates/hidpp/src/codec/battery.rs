//! Battery status codecs for `0x1000` (`BatteryStatus`) and `0x1004` (`UnifiedBattery`).

use domain::{BatteryStatus, ChargingState, DomainError};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Builds a `BatteryStatus` (`0x1000`) `getBatteryLevelStatus` request (fn `0`).
pub fn encode_get_status_1000(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `BatteryStatus` (`0x1000`) response.
pub fn decode_status_1000(packet: &HidppPacket) -> Result<BatteryStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x1000 battery response".into(),
        ));
    }
    let state = match p[2] {
        0 => ChargingState::Discharging,
        1 => ChargingState::Charging,
        2 => ChargingState::AlmostFull,
        3 => ChargingState::Full,
        4 => ChargingState::SlowRecharge,
        _ => ChargingState::Error,
    };
    BatteryStatus::new(p[0], Some(p[1]), state)
}

/// Builds a `UnifiedBattery` (`0x1004`) `getStatus` request (fn `1`).
pub fn encode_get_status_1004(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `UnifiedBattery` (`0x1004`) response.
pub fn decode_status_1004(packet: &HidppPacket) -> Result<BatteryStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x1004 battery response".into(),
        ));
    }
    let state = match p[2] {
        0 => ChargingState::Discharging,
        1 => ChargingState::Charging,
        2 => ChargingState::AlmostFull,
        3 => ChargingState::Full,
        4 => ChargingState::SlowRecharge,
        _ => ChargingState::Error,
    };
    BatteryStatus::new(p[0], None, state)
}
