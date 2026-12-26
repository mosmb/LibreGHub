//! Corner radius tokens in logical pixels.

/// Border radius tokens for cards, controls, and pills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadiusTokens {
    /// Compact control radius.
    pub sm: u16,
    /// Standard card/panel radius.
    pub md: u16,
    /// Large container radius.
    pub lg: u16,
    /// Full pill radius.
    pub pill: u16,
}

impl RadiusTokens {
    /// Returns the default radius tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            sm: 4,
            md: 8,
            lg: 12,
            pill: 999,
        }
    }
}
