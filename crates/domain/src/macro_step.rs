//! Individual step inside a user-defined macro sequence.

/// Atomic event step in a macro sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroStep {
    /// Press a USB HID keyboard usage code.
    KeyDown(u8),
    /// Release a USB HID keyboard usage code.
    KeyUp(u8),
    /// Wait for the specified number of milliseconds.
    DelayMs(u16),
    /// Press a mouse button index.
    MouseDown(u8),
    /// Release a mouse button index.
    MouseUp(u8),
    /// Press a USB HID Consumer Control usage code.
    ConsumerDown(u16),
    /// Release a USB HID Consumer Control usage code.
    ConsumerUp(u16),
}
