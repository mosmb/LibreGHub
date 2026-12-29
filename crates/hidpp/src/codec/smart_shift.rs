//! `SmartShift` (`0x2110`) and `SmartShiftEnhanced` (`0x2111`) wire codecs.

use domain::{DomainError, SmartShiftConfig, SmartShiftMode};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Wire byte for hyper-fast free-spin wheel mode.
pub const WHEEL_MODE_FREE_SPIN: u8 = 0x01;
/// Wire byte for tactile ratchet wheel mode.
pub const WHEEL_MODE_RATCHET: u8 = 0x02;

/// Maps [`SmartShiftMode`] to its HID++ 2.0 wire byte.
#[must_use]
pub const fn wheel_mode_to_wire(mode: SmartShiftMode) -> u8 {
    match mode {
        SmartShiftMode::FreeSpin => WHEEL_MODE_FREE_SPIN,
        SmartShiftMode::Ratchet => WHEEL_MODE_RATCHET,
    }
}

/// Parses a HID++ 2.0 wheel mode byte into [`SmartShiftMode`].
pub fn wheel_mode_from_wire(raw: u8) -> Result<SmartShiftMode, DomainError> {
    match raw {
        WHEEL_MODE_FREE_SPIN => Ok(SmartShiftMode::FreeSpin),
        WHEEL_MODE_RATCHET => Ok(SmartShiftMode::Ratchet),
        other => Err(DomainError::InvalidPacket(format!(
            "invalid SmartShift wheel mode byte 0x{other:02X}"
        ))),
    }
}

/// Decoded `SmartShiftEnhanced` (`0x2111` fn `0`) capability metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartShiftCapabilities {
    /// Whether wheel torque strength is tunable.
    pub tunable_torque: bool,
    /// Default auto-disengage threshold reported by firmware.
    pub default_auto_disengage: u8,
    /// Default torque value reported by firmware.
    pub default_torque: u8,
}

/// Decoded `SmartShiftEnhanced` (`0x2111` fn `1`) state including torque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartShiftEnhancedState {
    /// Mode and auto-disengage configuration.
    pub config: SmartShiftConfig,
    /// Current hardware torque setting byte.
    pub torque: u8,
}

/// Encodes `SmartShift::getRatchetControlMode` (`0x2110` fn `0`).
pub fn encode_get_smart_shift_2110(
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

/// Decodes `SmartShift::getRatchetControlMode` (`0x2110` fn `0`) into [`SmartShiftConfig`].
pub fn decode_smart_shift_2110(packet: &HidppPacket) -> Result<SmartShiftConfig, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "short 0x2110 getRatchetControlMode response".into(),
        ));
    }
    let mode = wheel_mode_from_wire(p[0])?;
    SmartShiftConfig::new(mode, p[1])
}

/// Encodes `SmartShift::setRatchetControlMode` (`0x2110` fn `1`).
pub fn encode_set_smart_shift_2110(
    device_index: u8,
    feature_index: u8,
    config: SmartShiftConfig,
) -> Result<HidppPacket, DomainError> {
    config.validate()?;
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[
            wheel_mode_to_wire(config.mode),
            config.auto_disengage_threshold,
            config.auto_disengage_threshold,
        ],
    )
}

/// Encodes `SmartShiftEnhanced::getCapabilities` (`0x2111` fn `0`).
pub fn encode_get_capabilities_2111(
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

/// Decodes `SmartShiftEnhanced::getCapabilities` (`0x2111` fn `0`).
pub fn decode_capabilities_2111(
    packet: &HidppPacket,
) -> Result<SmartShiftCapabilities, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x2111 getCapabilities response".into(),
        ));
    }
    Ok(SmartShiftCapabilities {
        tunable_torque: (p[0] & 0x01) != 0,
        default_auto_disengage: p[1],
        default_torque: p[2],
    })
}

/// Encodes `SmartShiftEnhanced::getRatchetControlMode` (`0x2111` fn `1`).
pub fn encode_get_smart_shift_2111(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes `SmartShiftEnhanced::getRatchetControlMode` (`0x2111` fn `1`).
pub fn decode_smart_shift_2111(
    packet: &HidppPacket,
) -> Result<SmartShiftEnhancedState, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x2111 getRatchetControlMode response".into(),
        ));
    }
    let mode = wheel_mode_from_wire(p[0])?;
    let config = SmartShiftConfig::new(mode, p[1])?;
    Ok(SmartShiftEnhancedState {
        config,
        torque: p[2],
    })
}

/// Encodes `SmartShiftEnhanced::setRatchetControlMode` (`0x2111` fn `2`).
pub fn encode_set_smart_shift_2111(
    device_index: u8,
    feature_index: u8,
    config: SmartShiftConfig,
    torque: u8,
) -> Result<HidppPacket, DomainError> {
    config.validate()?;
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[
            wheel_mode_to_wire(config.mode),
            config.auto_disengage_threshold,
            torque,
        ],
    )
}
