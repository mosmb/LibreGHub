//! `AdjustableDpi` (`0x2201`) and `ExtendedAdjustableDpi` (`0x2202`) codecs.
//!
//! **Prototype note:** The `0x2202` (`ExtendedAdjustableDpi`) byte layout is a
//! mock-aligned prototype and must be validated against live Windows USB captures
//! in Unit 5 before enabling writes on real hardware.

use domain::{DomainError, DpiConfig, DpiStage};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Builds a `getSensorDpi` (`0x2201` fn `2`) request for sensor `0`.
pub fn encode_get_dpi_2201(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index],
    )
}

/// Decodes a `getSensorDpi` (`0x2201`) response into a validated [`DpiStage`].
pub fn decode_dpi_2201(packet: &HidppPacket, stage_index: u8) -> Result<DpiStage, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket("short DPI response".into()));
    }
    let dpi = u16::from_be_bytes([p[1], p[2]]);
    DpiStage::symmetric(stage_index, dpi)
}

/// Builds a `setSensorDpi` (`0x2201` fn `3`) request for sensor `0`.
pub fn encode_set_dpi_2201(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
    dpi: u16,
) -> Result<HidppPacket, DomainError> {
    let stage = DpiStage::symmetric(0, dpi)?;
    let bytes = stage.x.to_be_bytes();
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index, bytes[0], bytes[1]],
    )
}

/// Builds an `ExtendedAdjustableDpi` (`0x2202` fn `2`) `getDpi` request.
pub fn encode_get_dpi_2202(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index],
    )
}

/// Decodes an `ExtendedAdjustableDpi` (`0x2202`) response into a validated [`DpiConfig`].
pub fn decode_dpi_2202(packet: &HidppPacket) -> Result<DpiConfig, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 6 {
        return Err(DomainError::InvalidPacket(
            "short 0x2202 DPI response".into(),
        ));
    }
    let active_stage = p[0];
    let x = u16::from_be_bytes([p[1], p[2]]);
    let y = u16::from_be_bytes([p[3], p[4]]);
    let stage = DpiStage::new(active_stage, x, y)?;
    DpiConfig::new(active_stage, vec![stage])
}

/// Builds an `ExtendedAdjustableDpi` (`0x2202` fn `3`) `setDpi` request with independent X/Y DPI.
pub fn encode_set_dpi_2202(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
    stage: DpiStage,
) -> Result<HidppPacket, DomainError> {
    let x = stage.x.to_be_bytes();
    let y = stage.y.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index, stage.index, x[0], x[1], y[0], y[1]],
    )
}
