//! Elevation tokens defining surface layering depth.

/// Elevation border/shadow depth descriptors in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElevationTokens {
    /// Base canvas level.
    pub level_0: u8,
    /// Card surface level.
    pub level_1: u8,
    /// Raised interactive surface level.
    pub level_2: u8,
    /// Modal or overlay level.
    pub level_3: u8,
}

impl ElevationTokens {
    /// Returns the default elevation tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            level_0: 0,
            level_1: 1,
            level_2: 2,
            level_3: 4,
        }
    }
}
