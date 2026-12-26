//! Motion timing tokens and reduced-motion contract.

/// Animation duration tokens in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionTokens {
    /// Press, toggle, and chip selection duration (`140 ms`).
    pub fast_ms: u16,
    /// System Tray popover open duration (`180 ms`).
    pub normal_ms: u16,
    /// Modal entrance and battery bar width transition duration (`220 ms`).
    pub slow_ms: u16,
    /// Duration used when reduced motion is enabled (`0 ms`).
    pub reduced_motion_ms: u16,
    /// Keyboard breathing preview loop period (`2600 ms`).
    pub breathing_period_ms: u16,
    /// Keyboard color cycle preview loop period (`5000 ms`).
    pub color_cycle_period_ms: u16,
}

impl MotionTokens {
    /// Returns the Workbench default motion tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            fast_ms: 140,
            normal_ms: 180,
            slow_ms: 220,
            reduced_motion_ms: 0,
            breathing_period_ms: 2600,
            color_cycle_period_ms: 5000,
        }
    }

    /// Resolves the effective animation duration respecting OS reduced-motion settings.
    #[must_use]
    pub const fn effective_duration_ms(self, duration_ms: u16, reduced_motion: bool) -> u16 {
        if reduced_motion {
            self.reduced_motion_ms
        } else {
            duration_ms
        }
    }
}
