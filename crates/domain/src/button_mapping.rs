//! Mapping between a physical control ID and an assigned action.

use crate::ButtonAction;

/// Binding for a single programmable control (`0x1B04` control ID).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonMapping {
    /// HID++ control ID (`CID`) identifying the button or key.
    pub control_id: u16,
    /// Target action assigned to this control.
    pub action: ButtonAction,
    /// Whether raw button presses are diverted to software instead of native HID.
    pub diverted: bool,
}

impl ButtonMapping {
    /// Creates a new button or key mapping entry.
    #[must_use]
    pub fn new(control_id: u16, action: ButtonAction, diverted: bool) -> Self {
        Self {
            control_id,
            action,
            diverted,
        }
    }
}
