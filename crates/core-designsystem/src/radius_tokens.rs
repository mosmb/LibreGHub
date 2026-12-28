//! Corner radius tokens in logical pixels.

/// Border radius tokens for Nocturne cards, controls, and pills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadiusTokens {
    /// Keycap shortcut badges and compact keycaps (`6 px`).
    pub xs: u16,
    /// Small action pills, tray quick chips, and macro step chips (`8 px`).
    pub sm: u16,
    /// Filter/tab pills, search box, standard buttons, and color swatches (`10 px`).
    pub control: u16,
    /// Quick action icon tiles, tray device cards, and toast notifications (`12 px`).
    pub md: u16,
    /// Settings section cards, gear cards, Quick Find modal, and tray popover (`16 px`).
    pub card: u16,
    /// Hero Showcase card and G HUB import modal (`18 px`).
    pub lg: u16,
    /// Full pill radius for primary CTA pills, segmented tracks, toggles, and sliders (`999 px`).
    pub pill: u16,
}

impl RadiusTokens {
    /// Returns the Nocturne default radius tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            xs: 6,
            sm: 8,
            control: 10,
            md: 12,
            card: 16,
            lg: 18,
            pill: 999,
        }
    }
}
