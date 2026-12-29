//! `ModeStatus` (`0x8090`) strictly read-only wire codec.

use domain::DomainError;

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Power/gaming surface mode status flags reported by `0x8090`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeStatus {
    /// Raw 16-bit big-endian mode status bitmask.
    pub raw_flags: u16,
    /// Performance / gaming mode active flag (bit `0x0001`).
    pub gaming_mode_active: bool,
    /// Power-save / low-power mode active flag (bit `0x0002`).
    pub power_save_active: bool,
}

/// Encodes `ModeStatus::getModeStatus` (`0x8090` fn `0`).
pub fn encode_get_mode_status(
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

/// Decodes `ModeStatus::getModeStatus` (`0x8090` fn `0`).
pub fn decode_mode_status(packet: &HidppPacket) -> Result<ModeStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "short 0x8090 getModeStatus response".into(),
        ));
    }
    let raw_flags = u16::from_be_bytes([p[0], p[1]]);
    Ok(ModeStatus {
        raw_flags,
        gaming_mode_active: (raw_flags & 0x0001) != 0,
        power_save_active: (raw_flags & 0x0002) != 0,
    })
}
