//! `DisableKeys` (`0x4521`) and `DisableKeysByUsage` (`0x4522`) HID++ 2.0 codecs.

use domain::{
    DomainError, GAME_MODE_CAPS_LOCK, GAME_MODE_INSERT, GAME_MODE_NUM_LOCK, GAME_MODE_SCROLL_LOCK,
    GAME_MODE_WINDOWS,
};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Maximum non-zero 8-bit USB HID usages carried by a single `0x4522` long report.
pub const MAX_USAGES_PER_PACKET: usize = 16;

/// Hardware capability descriptor returned by `0x4521` or `0x4522` `getCapabilities`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameModeCapabilities {
    /// `0x4521`: supported bitmask of lock/system keys.
    Mask(u8),
    /// `0x4522`: maximum simultaneously disabled 8-bit USB HID usages.
    ByUsage {
        /// Maximum number of usages that may be disabled at once.
        max_disabled: u8,
    },
}

const USAGE_CAPS_LOCK: u8 = 0x39;
const USAGE_SCROLL_LOCK: u8 = 0x47;
const USAGE_INSERT: u8 = 0x49;
const USAGE_NUM_LOCK: u8 = 0x53;
const USAGE_LEFT_WIN: u8 = 0xE3;
const USAGE_RIGHT_WIN: u8 = 0xE7;

/// Expands a `0x4521` bitmask into its corresponding USB HID Usage Page `0x07` usages.
#[must_use]
pub fn mask_to_hid_usages(mask: u8) -> Vec<u8> {
    let mut usages = Vec::new();
    if mask & GAME_MODE_CAPS_LOCK != 0 {
        usages.push(USAGE_CAPS_LOCK);
    }
    if mask & GAME_MODE_NUM_LOCK != 0 {
        usages.push(USAGE_NUM_LOCK);
    }
    if mask & GAME_MODE_SCROLL_LOCK != 0 {
        usages.push(USAGE_SCROLL_LOCK);
    }
    if mask & GAME_MODE_INSERT != 0 {
        usages.push(USAGE_INSERT);
    }
    if mask & GAME_MODE_WINDOWS != 0 {
        usages.push(USAGE_LEFT_WIN);
        usages.push(USAGE_RIGHT_WIN);
    }
    usages
}

/// Maps USB HID usages onto a `0x4521` bitmask, rejecting usages not covered by `0x4521`.
pub fn hid_usages_to_mask(usages: &[u8]) -> Result<u8, DomainError> {
    let mut mask = 0u8;
    for &usage in usages {
        match usage {
            USAGE_CAPS_LOCK => mask |= GAME_MODE_CAPS_LOCK,
            USAGE_NUM_LOCK => mask |= GAME_MODE_NUM_LOCK,
            USAGE_SCROLL_LOCK => mask |= GAME_MODE_SCROLL_LOCK,
            USAGE_INSERT => mask |= GAME_MODE_INSERT,
            USAGE_LEFT_WIN | USAGE_RIGHT_WIN => mask |= GAME_MODE_WINDOWS,
            other => {
                return Err(DomainError::UnsupportedFeature(format!(
                    "HID usage 0x{other:02X} cannot be represented by 0x4521 DisableKeys mask"
                )));
            }
        }
    }
    Ok(mask)
}

/// Encodes `DisableKeys::getCapabilities` (`0x4521` fn `0x00`).
pub fn encode_get_capabilities_4521(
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

/// Decodes `DisableKeys::getCapabilities` (`0x4521` fn `0x00`) into the supported bitmask.
pub fn decode_capabilities_4521(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x4521 capabilities byte".into()))
}

/// Encodes `DisableKeys::getDisabledKeys` (`0x4521` fn `0x01`).
pub fn encode_get_disabled_keys_4521(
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

/// Decodes `DisableKeys::getDisabledKeys` (`0x4521` fn `0x01`) into the active bitmask.
pub fn decode_disabled_keys_4521(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x4521 disabled keys byte".into()))
}

/// Encodes `DisableKeys::setDisabledKeys` (`0x4521` fn `0x02`), failing closed on unsupported bits.
pub fn encode_set_disabled_keys_4521(
    device_index: u8,
    feature_index: u8,
    mask: u8,
    supported_mask: u8,
) -> Result<HidppPacket, DomainError> {
    let unsupported = mask & !supported_mask;
    if unsupported != 0 {
        return Err(DomainError::UnsupportedFeature(format!(
            "0x4521 disable mask 0x{mask:02X} sets unsupported bits 0x{unsupported:02X} (capabilities: 0x{supported_mask:02X})"
        )));
    }
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[mask],
    )
}

/// Encodes `DisableKeysByUsage::getCapabilities` (`0x4522` fn `0x00`).
pub fn encode_get_capabilities_4522(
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

/// Decodes `DisableKeysByUsage::getCapabilities` (`0x4522` fn `0x00`) into max disabled count.
pub fn decode_capabilities_4522(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x4522 max disabled byte".into()))
}

/// Encodes `DisableKeysByUsage::disableKeys` (`0x4522` fn `0x01`) as zero-padded 16-byte reports.
pub fn encode_disable_keys_4522(
    device_index: u8,
    feature_index: u8,
    usages: &[u8],
    max_disabled: u8,
) -> Result<Vec<HidppPacket>, DomainError> {
    validate_usages_nonzero(usages)?;
    if usages.len() > usize::from(max_disabled) {
        return Err(DomainError::Validation(format!(
            "0x4522 cannot disable {} keys; device supports at most {max_disabled}",
            usages.len()
        )));
    }
    encode_usage_chunks_4522(device_index, feature_index, 0x01, usages)
}

/// Encodes `DisableKeysByUsage::enableKeys` (`0x4522` fn `0x02`) as zero-padded 16-byte reports.
pub fn encode_enable_keys_4522(
    device_index: u8,
    feature_index: u8,
    usages: &[u8],
) -> Result<Vec<HidppPacket>, DomainError> {
    validate_usages_nonzero(usages)?;
    encode_usage_chunks_4522(device_index, feature_index, 0x02, usages)
}

/// Encodes `DisableKeysByUsage::enableAllKeys` (`0x4522` fn `0x03`).
pub fn encode_enable_all_keys_4522(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

fn validate_usages_nonzero(usages: &[u8]) -> Result<(), DomainError> {
    if usages.contains(&0x00) {
        return Err(DomainError::Validation(
            "0x4522 HID usage 0x00 is reserved and rejected".into(),
        ));
    }
    Ok(())
}

fn encode_usage_chunks_4522(
    device_index: u8,
    feature_index: u8,
    function_id: u8,
    usages: &[u8],
) -> Result<Vec<HidppPacket>, DomainError> {
    let mut packets = Vec::with_capacity(usages.len().div_ceil(MAX_USAGES_PER_PACKET));
    for chunk in usages.chunks(MAX_USAGES_PER_PACKET) {
        let mut payload = [0u8; MAX_USAGES_PER_PACKET];
        payload[..chunk.len()].copy_from_slice(chunk);
        packets.push(HidppPacket::new_exact(
            ReportId::Long,
            device_index,
            feature_index,
            function_id,
            DEFAULT_SOFTWARE_ID,
            &payload,
        )?);
    }
    Ok(packets)
}
