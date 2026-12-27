//! Headset auto-power-off timeout codec (`0x1F20` v2+ `ADCPower` / `ADCMeasurement`).
//!
//! Only devices advertising `0x1F20` with feature version `>= 2` support fn `0x01`
//! (`getAutoPowerOff`) and fn `0x02` (`setAutoPowerOff`). Callers must verify the
//! discovered `FeatureEntry::version` before emitting any request.

use domain::{AutoPowerOffTimeout, DomainError};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Minimum `0x1F20` feature version required for auto-power-off reads and writes.
pub const MIN_AUTO_POWER_OFF_VERSION: u8 = 2;

/// Encodes a `getAutoPowerOff` (`0x1F20` v2+ fn `0x01`) request.
pub fn encode_get_auto_power_off(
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

/// Decodes a `getAutoPowerOff` (`0x1F20` v2+ fn `0x01`) response into [`AutoPowerOffTimeout`].
pub fn decode_auto_power_off(packet: &HidppPacket) -> Result<AutoPowerOffTimeout, DomainError> {
    packet.check_error()?;
    let raw =
        packet.payload().first().copied().ok_or_else(|| {
            DomainError::InvalidPacket("missing 0x1F20 auto-power-off byte".into())
        })?;
    Ok(AutoPowerOffTimeout::new(raw))
}

/// Encodes a `setAutoPowerOff` (`0x1F20` v2+ fn `0x02`) request.
pub fn encode_set_auto_power_off(
    device_index: u8,
    feature_index: u8,
    timeout: AutoPowerOffTimeout,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[timeout.as_minutes()],
    )
}
