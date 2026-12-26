//! `OnboardProfiles` (`0x8100`) snapshot read/write codec.
//!
//! **Prototype note:** The `0x8100` (`OnboardProfiles`) slot snapshot byte layout
//! is a mock-aligned prototype and must be validated against live Windows USB
//! captures in Unit 5 before enabling writes on real hardware.

use domain::{DomainError, DpiConfig, DpiStage, OnboardProfile, PollingRate};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes a read request for one onboard profile slot (`0x8100` fn `5`).
pub fn encode_read_slot(
    device_index: u8,
    feature_index: u8,
    slot: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x05,
        DEFAULT_SOFTWARE_ID,
        &[slot],
    )
}

/// Decodes a raw onboard slot snapshot into raw bytes and a [`OnboardProfile`].
pub fn decode_slot(
    slot: u8,
    packet: &HidppPacket,
) -> Result<(Vec<u8>, OnboardProfile), DomainError> {
    packet.check_error()?;
    decode_slot_payload(slot, packet.payload())
}

fn decode_slot_payload(slot: u8, p: &[u8]) -> Result<(Vec<u8>, OnboardProfile), DomainError> {
    if p.len() < 9 {
        return Err(DomainError::InvalidPacket(
            "short 0x8100 onboard profile snapshot".into(),
        ));
    }
    let enabled = p[1] != 0;
    let active_stage = p[2];
    let dpi_x = u16::from_be_bytes([p[3], p[4]]);
    let dpi_y = u16::from_be_bytes([p[5], p[6]]);
    let interval_us = u16::from_be_bytes([p[7], p[8]]);

    let mut profile = OnboardProfile::new(slot, format!("Onboard Slot {}", slot + 1));
    profile.enabled = enabled;
    if dpi_x >= DpiStage::MIN_DPI && dpi_y >= DpiStage::MIN_DPI {
        let stage = DpiStage::new(active_stage, dpi_x, dpi_y)?;
        profile.dpi = Some(DpiConfig::new(active_stage, vec![stage])?);
    }
    if interval_us > 0 {
        profile.polling_rate = Some(interval_to_rate(interval_us)?);
    }
    Ok((p.to_vec(), profile))
}

/// Encodes a write request for one onboard profile slot (`0x8100` fn `6`).
pub fn encode_write_slot(
    device_index: u8,
    feature_index: u8,
    profile: &OnboardProfile,
) -> Result<HidppPacket, DomainError> {
    let mut payload = [0u8; 16];
    payload[0] = profile.slot;
    payload[1] = u8::from(profile.enabled);
    if let Some(dpi) = &profile.dpi {
        payload[2] = dpi.active_stage;
        if let Some(stage) = dpi.current() {
            let x = stage.x.to_be_bytes();
            let y = stage.y.to_be_bytes();
            payload[3] = x[0];
            payload[4] = x[1];
            payload[5] = y[0];
            payload[6] = y[1];
        }
    }
    if let Some(rate) = profile.polling_rate {
        let interval = rate.interval_us().to_be_bytes();
        payload[7] = interval[0];
        payload[8] = interval[1];
    }
    HidppPacket::new_exact(
        ReportId::Long,
        device_index,
        feature_index,
        0x06,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Formats raw onboard bytes as lowercase hexadecimal.
#[must_use]
pub fn to_lower_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn interval_to_rate(interval_us: u16) -> Result<PollingRate, DomainError> {
    match interval_us {
        8000 => Ok(PollingRate::Hz125),
        4000 => Ok(PollingRate::Hz250),
        2000 => Ok(PollingRate::Hz500),
        1000 => Ok(PollingRate::Hz1000),
        500 => Ok(PollingRate::Hz2000),
        250 => Ok(PollingRate::Hz4000),
        125 => Ok(PollingRate::Hz8000),
        other => Err(DomainError::Validation(format!(
            "invalid onboard polling interval {other} us"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_slot_payload_rejects_8_byte_payload_without_panicking() {
        let eight_bytes = [0u8; 8];
        let err = decode_slot_payload(0, &eight_bytes)
            .expect_err("8-byte payload must return Err without panicking");
        assert!(matches!(err, DomainError::InvalidPacket(_)));
    }
}
