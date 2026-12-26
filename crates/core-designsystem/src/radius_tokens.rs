//! Corner radius tokens in logical pixels.

/// Border radius tokens for Workbench Fluent 2 cards, controls, and pills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadiusTokens {
    /// Titlebar window buttons, app mark, and TKL keycaps (`5 px`).
    pub xs: u16,
    /// Pills and titlebar action buttons (`6 px`).
    pub sm: u16,
    /// Segmented buttons, DPI numeric readouts, native selects, and swatches (`7 px`).
    pub control: u16,
    /// Slot tiles, DPI stage chips, key-value rows, buttons, and tray rows (`8 px`).
    pub md: u16,
    /// Section cards, schematic frame, and selected rail tile (`10 px`).
    pub card: u16,
    /// Top-level window frame, System Tray popover, and import modal (`12 px`).
    pub lg: u16,
    /// Full pill radius for slider tracks and status dots (`999 px`).
    pub pill: u16,
}

impl RadiusTokens {
    /// Returns the Workbench default radius tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            xs: 5,
            sm: 6,
            control: 7,
            md: 8,
            card: 10,
            lg: 12,
            pill: 999,
        }
    }
}
