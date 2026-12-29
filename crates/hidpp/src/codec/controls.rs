//! `ReprogControlsV4` (`0x1B04`) control discovery, reporting, and remapping codec.

use domain::{ButtonAction, ButtonMapping, DomainError};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Standard Logitech control ID (`CID`) for left mouse button.
pub const CID_LEFT_CLICK: u16 = 0x0050;
/// Standard Logitech control ID (`CID`) for right mouse button.
pub const CID_RIGHT_CLICK: u16 = 0x0051;
/// Standard Logitech control ID (`CID`) for middle mouse button.
pub const CID_MIDDLE_CLICK: u16 = 0x0052;
/// Standard Logitech control ID (`CID`) for back mouse button.
pub const CID_BACK: u16 = 0x0053;
/// Standard Logitech control ID (`CID`) for forward mouse button.
pub const CID_FORWARD: u16 = 0x0056;
/// Standard Logitech control ID (`CID`) for DPI cycle button.
pub const CID_DPI_CYCLE: u16 = 0x00FD;

/// `setCidReporting` flag bit: divert raw presses to software.
pub const FLAG_DIVERT: u8 = 0x01;
/// `setCidReporting` flag bit: mark divert bit valid.
pub const FLAG_DVALID: u8 = 0x02;

/// Control descriptor returned by `ReprogControlsV4::getCidInfo` (`0x1B04` fn `1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlInfo {
    /// Control identifier (`CID`).
    pub cid: u16,
    /// Task identifier (`TID`).
    pub tid: u16,
    /// Control capability flags byte 1.
    pub flags: u8,
    /// Physical position byte.
    pub pos: u8,
    /// Group index byte.
    pub group: u8,
    /// Compatible remap group bitmask.
    pub gmask: u8,
    /// Control capability flags byte 2.
    pub flags2: u8,
}

/// Active reporting state returned by `ReprogControlsV4::getCidReporting` (`0x1B04` fn `2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlReporting {
    /// Control identifier (`CID`).
    pub cid: u16,
    /// Reporting flags byte (`divert`, `dvalid`, `persist`, etc.).
    pub flags: u8,
    /// Active remap target `CID` (`0x0000` for default).
    pub remap: u16,
}

/// Encodes `ReprogControlsV4::getCount` (`0x1B04` fn `0`).
pub fn encode_get_count(device_index: u8, feature_index: u8) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes `ReprogControlsV4::getCount` (`0x1B04` fn `0`).
pub fn decode_count(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x1B04 control count".into()))
}

/// Encodes `ReprogControlsV4::getCidInfo(index)` (`0x1B04` fn `1`).
pub fn encode_get_cid_info(
    device_index: u8,
    feature_index: u8,
    index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[index],
    )
}

/// Decodes `ReprogControlsV4::getCidInfo` (`0x1B04` fn `1`).
pub fn decode_cid_info(packet: &HidppPacket) -> Result<ControlInfo, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 9 {
        return Err(DomainError::InvalidPacket(
            "short 0x1B04 getCidInfo response".into(),
        ));
    }
    Ok(ControlInfo {
        cid: u16::from_be_bytes([p[0], p[1]]),
        tid: u16::from_be_bytes([p[2], p[3]]),
        flags: p[4],
        pos: p[5],
        group: p[6],
        gmask: p[7],
        flags2: p[8],
    })
}

/// Encodes `ReprogControlsV4::getCidReporting(cid)` (`0x1B04` fn `2`).
pub fn encode_get_cid_reporting(
    device_index: u8,
    feature_index: u8,
    cid: u16,
) -> Result<HidppPacket, DomainError> {
    let cid_bytes = cid.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &cid_bytes,
    )
}

/// Decodes `ReprogControlsV4::getCidReporting` (`0x1B04` fn `2`).
pub fn decode_cid_reporting(packet: &HidppPacket) -> Result<ControlReporting, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 5 {
        return Err(DomainError::InvalidPacket(
            "short 0x1B04 getCidReporting response".into(),
        ));
    }
    Ok(ControlReporting {
        cid: u16::from_be_bytes([p[0], p[1]]),
        flags: p[2],
        remap: u16::from_be_bytes([p[3], p[4]]),
    })
}

/// Encodes `ReprogControlsV4::setCidReporting` (`0x1B04` fn `3`) as the exact 5-byte payload
/// `[cid_hi, cid_lo, flags, remap_hi, remap_lo]` in a long report.
pub fn encode_set_mapping(
    device_index: u8,
    feature_index: u8,
    mapping: &ButtonMapping,
) -> Result<HidppPacket, DomainError> {
    let cid = mapping.control_id.to_be_bytes();
    let flags = if mapping.diverted {
        FLAG_DVALID | FLAG_DIVERT
    } else {
        FLAG_DVALID
    };
    let remap: u16 = match &mapping.action {
        ButtonAction::Default => 0x0000,
        ButtonAction::MouseButton(btn) => match btn {
            1 => CID_LEFT_CLICK,
            2 => CID_RIGHT_CLICK,
            3 => CID_MIDDLE_CLICK,
            4 => CID_BACK,
            5 => CID_FORWARD,
            other => {
                return Err(DomainError::Validation(format!(
                    "mouse button index {other} outside supported range 1..=5"
                )))
            }
        },
        ButtonAction::DpiCycle => CID_DPI_CYCLE,
        ButtonAction::KeyCombo { .. }
        | ButtonAction::ConsumerControl(_)
        | ButtonAction::MacroRef(_)
        | ButtonAction::Disabled
        | ButtonAction::DpiShift
        | ButtonAction::DpiUp
        | ButtonAction::DpiDown
        | ButtonAction::ProfileCycle => {
            if mapping.diverted {
                0x0000
            } else {
                return Err(DomainError::UnsupportedFeature(
                    "action cannot be encoded directly via 0x1B04 without diversion or onboard profile"
                        .into(),
                ));
            }
        }
    };
    let remap_bytes = remap.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[cid[0], cid[1], flags, remap_bytes[0], remap_bytes[1]],
    )
}

/// Decodes a `ReprogControlsV4` diverted buttons broadcast event (`0x1B04` fn `0`).
///
/// The payload lists up to 4 active big-endian control IDs terminated by `0x0000`.
pub fn decode_diverted_buttons_event(packet: &HidppPacket) -> Result<Vec<u16>, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "short 0x1B04 diverted buttons event".into(),
        ));
    }
    let mut pressed = Vec::with_capacity(4);
    for chunk in p.chunks_exact(2).take(4) {
        let cid = u16::from_be_bytes([chunk[0], chunk[1]]);
        if cid == 0x0000 {
            break;
        }
        pressed.push(cid);
    }
    Ok(pressed)
}
