//! `ReprogControlsV4` (`0x1B04`) button and key remapping codec.
//!
//! **Prototype note:** The `0x1B04` (`ReprogControlsV4`) `setCidReporting`
//! byte layout is a mock-aligned prototype and must be validated against live
//! Windows USB captures in Unit 5 before enabling writes on real hardware.

use domain::{ButtonAction, ButtonMapping, DomainError};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes a `setCidReporting` (`0x1B04` fn `3`) request for a single button or key.
pub fn encode_set_mapping(
    device_index: u8,
    feature_index: u8,
    mapping: &ButtonMapping,
) -> Result<HidppPacket, DomainError> {
    let cid = mapping.control_id.to_be_bytes();
    let flags = if mapping.diverted { 0x03 } else { 0x02 };
    let (action_kind, p1, p2) = match &mapping.action {
        ButtonAction::Default => (0x00, 0x00, 0x00),
        ButtonAction::Disabled => (0x01, 0x00, 0x00),
        ButtonAction::MouseButton(btn) => (0x02, *btn, 0x00),
        ButtonAction::KeyCombo { modifiers, usage } => (0x03, *modifiers, *usage),
        ButtonAction::MacroRef(_) => (0x04, 0x00, 0x00),
        ButtonAction::DpiCycle => (0x05, 0x00, 0x00),
    };
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[cid[0], cid[1], flags, action_kind, p1, p2],
    )
}
