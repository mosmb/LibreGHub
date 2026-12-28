//! Human-readable names for LIGHTSYNC RGB colors.

use core_designsystem::ColorPalette;
use domain::RgbColor;

/// Returns the human display name for a Nocturne preset swatch, or `"Custom"` otherwise.
#[must_use]
pub fn human_color_name(color: RgbColor) -> &'static str {
    for (swatch, name) in ColorPalette::LIGHTSYNC_SWATCHES
        .iter()
        .zip(ColorPalette::LIGHTSYNC_SWATCH_NAMES.iter())
    {
        if swatch.r == color.r && swatch.g == color.g && swatch.b == color.b {
            return name;
        }
    }
    "Custom"
}
