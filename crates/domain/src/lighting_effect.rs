//! LIGHTSYNC RGB lighting effect variants.

use crate::RgbColor;

/// Hardware lighting effect modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightingEffect {
    /// LEDs turned off.
    Off,
    /// Constant static color.
    Static {
        /// Target LED color.
        color: RgbColor,
    },
    /// Pulsing breathing effect.
    Breathing {
        /// Target LED color.
        color: RgbColor,
        /// Full cycle period in milliseconds.
        period_ms: u16,
    },
    /// Continuous spectrum color cycle.
    ColorCycle {
        /// Full cycle period in milliseconds.
        period_ms: u16,
    },
}
