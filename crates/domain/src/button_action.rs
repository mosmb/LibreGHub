//! Action bound to a programmable mouse button or keyboard key.

/// Action assignable to a programmable control (`0x1B04`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonAction {
    /// Restore factory default behavior for this control.
    Default,
    /// Disable the control completely.
    Disabled,
    /// Remap to a standard mouse button index (`1..=5`).
    MouseButton(u8),
    /// Remap to a HID keyboard modifier mask and usage code.
    KeyCombo {
        /// HID modifier bitmask (Ctrl/Shift/Alt/Meta).
        modifiers: u8,
        /// USB HID keyboard usage code.
        usage: u8,
    },
    /// Trigger a locally defined macro by identifier.
    MacroRef(String),
    /// Cycle through configured DPI stages.
    DpiCycle,
}
