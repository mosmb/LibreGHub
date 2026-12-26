//! Spacing scale tokens in logical pixels.

/// Consistent spacing scale for layouts and controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpacingTokens {
    /// Extra-small spacing.
    pub xs: u16,
    /// Small spacing.
    pub sm: u16,
    /// Medium spacing.
    pub md: u16,
    /// Large spacing.
    pub lg: u16,
    /// Extra-large spacing.
    pub xl: u16,
    /// Double extra-large spacing.
    pub xxl: u16,
}

impl SpacingTokens {
    /// Returns the default spacing scale.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            xs: 4,
            sm: 8,
            md: 12,
            lg: 16,
            xl: 24,
            xxl: 32,
        }
    }
}
