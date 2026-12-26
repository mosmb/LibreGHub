//! Composed design theme aggregating all token families.

use crate::{
    ColorPalette, ElevationTokens, MotionTokens, RadiusTokens, SpacingTokens, TypographyTokens,
};

/// Complete domain-free theme bundle for LibreGHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignTheme {
    /// Semantic colors.
    pub colors: ColorPalette,
    /// Spacing scale.
    pub spacing: SpacingTokens,
    /// Border radii.
    pub radius: RadiusTokens,
    /// Typography scale.
    pub typography: TypographyTokens,
    /// Motion timings.
    pub motion: MotionTokens,
    /// Elevation levels.
    pub elevation: ElevationTokens,
}

impl DesignTheme {
    /// Returns the default dark theme.
    #[must_use]
    pub const fn dark_default() -> Self {
        Self {
            colors: ColorPalette::dark(),
            spacing: SpacingTokens::default_scale(),
            radius: RadiusTokens::default_scale(),
            typography: TypographyTokens::default_scale(),
            motion: MotionTokens::default_scale(),
            elevation: ElevationTokens::default_scale(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DesignTheme;

    #[test]
    fn dark_theme_tokens_are_consistent() {
        let theme = DesignTheme::dark_default();
        assert_eq!(theme.colors.accent.to_hex_rgb(), "#00B8FC");
        assert!(theme.spacing.xs < theme.spacing.sm);
        assert!(theme.spacing.sm < theme.spacing.md);
        assert!(theme.spacing.md < theme.spacing.lg);
        assert!(theme.motion.fast_ms < theme.motion.normal_ms);
        assert!(theme.motion.normal_ms < theme.motion.slow_ms);
        assert!(theme.typography.label.size_px < theme.typography.body.size_px);
        assert!(theme.typography.body.size_px < theme.typography.title.size_px);
        assert!(theme.typography.title.size_px < theme.typography.display.size_px);
    }
}
