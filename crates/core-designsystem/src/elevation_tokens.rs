//! Elevation tokens defining surface layering depth.

use crate::ColorToken;

/// Elevation border and shadow depth descriptors in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElevationTokens {
    /// Base window ground and rail level (no border, no shadow).
    pub level_0: u8,
    /// Section cards, schematic frame, and device rows (1 px hairline border).
    pub level_1: u8,
    /// Active controls, dropdowns, and numeric readouts (1 px strong border).
    pub level_2: u8,
    /// Floating System Tray popover and Import modal overlay.
    pub level_3: u8,
}

impl ElevationTokens {
    /// Hairline border color used for floating `level_3` overlays (`rgba(255,255,255,0.13)`).
    pub const LEVEL_3_BORDER: ColorToken = ColorToken::rgba(255, 255, 255, 33);

    /// Drop shadow color used for floating `level_3` overlays (`rgba(0,0,0,0.60)`).
    pub const LEVEL_3_SHADOW: ColorToken = ColorToken::rgba(0, 0, 0, 153);

    /// Vertical drop shadow offset in logical pixels for `level_3` overlays.
    pub const LEVEL_3_SHADOW_OFFSET_Y_PX: u16 = 20;

    /// Drop shadow blur radius in logical pixels for `level_3` overlays.
    pub const LEVEL_3_SHADOW_BLUR_PX: u16 = 50;

    /// Returns the Workbench default elevation tokens.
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
