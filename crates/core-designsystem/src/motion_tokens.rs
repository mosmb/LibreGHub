//! Motion timing tokens.

/// Animation duration tokens in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionTokens {
    /// Instant feedback duration for hover or toggle states.
    pub fast_ms: u16,
    /// Standard transition duration for panels and tabs.
    pub normal_ms: u16,
    /// Emphasis transition duration for modals or banners.
    pub slow_ms: u16,
}

impl MotionTokens {
    /// Returns the default motion tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            fast_ms: 100,
            normal_ms: 180,
            slow_ms: 280,
        }
    }
}
