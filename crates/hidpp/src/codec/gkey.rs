//! `Gkey` (`0x8010`) and `Mkeys` (`0x8020`) RAM-only wire codecs for G-series keyboards.

use domain::DomainError;

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Active macro bank indicator on Logitech G keyboards (`0x8020`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MkeyBank {
    /// Bank M1 (LED bit `0x01`).
    M1,
    /// Bank M2 (LED bit `0x02`).
    M2,
    /// Bank M3 (LED bit `0x04`).
    M3,
}

impl MkeyBank {
    /// Returns the `0x8020` LED bitmask for this bank.
    #[must_use]
    pub const fn to_led_mask(self) -> u8 {
        match self {
            Self::M1 => 0x01,
            Self::M2 => 0x02,
            Self::M3 => 0x04,
        }
    }

    /// Parses a single-bank `0x8020` LED bitmask into [`MkeyBank`].
    pub fn from_led_mask(mask: u8) -> Result<Self, DomainError> {
        match mask & 0x07 {
            0x01 => Ok(Self::M1),
            0x02 => Ok(Self::M2),
            0x04 => Ok(Self::M3),
            other => Err(DomainError::InvalidPacket(format!(
                "invalid 0x8020 M-key LED bank mask 0x{other:02X}"
            ))),
        }
    }

    /// Returns the lowercase bank name (`"m1"`, `"m2"`, `"m3"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M1 => "m1",
            Self::M2 => "m2",
            Self::M3 => "m3",
        }
    }
}

/// Encodes `Gkey::getCount` (`0x8010` fn `0`).
pub fn encode_get_gkey_count(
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

/// Decodes `Gkey::getCount` (`0x8010` fn `0`).
pub fn decode_gkey_count(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8010 G-key count".into()))
}

/// Encodes `Gkey::enableSoftwareMode` (`0x8010` fn `2`, RAM-only).
pub fn encode_set_gkey_software_mode(
    device_index: u8,
    feature_index: u8,
    enabled: bool,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[u8::from(enabled)],
    )
}

/// Decodes a `Gkey` software event (`0x8010` fn `0`) bitmask into active 1-based G-key indices.
pub fn decode_gkey_event_mask(packet: &HidppPacket) -> Result<u32, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.is_empty() {
        return Err(DomainError::InvalidPacket(
            "empty 0x8010 G-key event payload".into(),
        ));
    }
    let mut bytes = [0u8; 4];
    for (dst, src) in bytes.iter_mut().zip(p.iter().take(4)) {
        *dst = *src;
    }
    Ok(u32::from_le_bytes(bytes))
}

/// Converts a `0x8010` G-key bitmask into sorted 1-based G-key numbers (`1..=32`).
#[must_use]
pub fn gkey_mask_to_indices(mask: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for bit in 0u8..32 {
        if (mask & (1u32 << bit)) != 0 {
            out.push(bit + 1);
        }
    }
    out
}

/// Encodes `Mkeys::getCount` (`0x8020` fn `0`).
pub fn encode_get_mkey_count(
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

/// Decodes `Mkeys::getCount` (`0x8020` fn `0`).
pub fn decode_mkey_count(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8020 M-key count".into()))
}

/// Encodes `Mkeys::setMkeyLEDs` (`0x8020` fn `2`, RAM-only).
pub fn encode_set_mkey_leds(
    device_index: u8,
    feature_index: u8,
    bank: MkeyBank,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[bank.to_led_mask()],
    )
}

/// Decodes a raw `0x8020` M-key bank state response or event payload byte.
pub fn decode_mkey_bank(packet: &HidppPacket) -> Result<MkeyBank, DomainError> {
    packet.check_error()?;
    let raw = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8020 M-key state byte".into()))?;
    MkeyBank::from_led_mask(raw)
}
