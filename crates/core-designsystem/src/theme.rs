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
    /// Returns the default Workbench dark theme.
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
    use crate::{ColorPalette, ColorToken, ElevationTokens};

    #[test]
    fn dark_theme_matches_workbench_color_tokens() {
        let theme = DesignTheme::dark_default();
        let c = theme.colors;

        assert_eq!(c.canvas.to_hex_rgb(), "#0B0D12");
        assert_eq!(c.rail.to_hex_rgb(), "#0F1218");
        assert_eq!(c.background.to_hex_rgb(), "#12151C");
        assert_eq!(c.surface.to_hex_rgb(), "#171B24");
        assert_eq!(c.surface_muted.to_hex_rgb(), "#1D222E");
        assert_eq!(c.surface_raised.to_hex_rgb(), "#242A38");
        assert_eq!(c.input_well.to_hex_rgb(), "#0E1117");
        assert_eq!(c.border, ColorToken::rgba(255, 255, 255, 20));
        assert_eq!(c.border_strong, ColorToken::rgba(255, 255, 255, 41));
        assert_eq!(c.text_primary.to_hex_rgb(), "#F1F4F9");
        assert_eq!(c.text_secondary.to_hex_rgb(), "#A5B0C4");
        assert_eq!(c.text_tertiary.to_hex_rgb(), "#8E9BB2");
        assert_eq!(c.accent.to_hex_rgb(), "#38BDF8");
        assert_eq!(c.accent_ink.to_hex_rgb(), "#07131A");
        assert_eq!(c.accent_bg, ColorToken::rgba(56, 189, 248, 33));
        assert_eq!(c.accent_border, ColorToken::rgba(56, 189, 248, 115));
        assert_eq!(c.success.to_hex_rgb(), "#34D399");
        assert_eq!(c.success_bg, ColorToken::rgba(52, 211, 153, 31));
        assert_eq!(c.success_border, ColorToken::rgba(52, 211, 153, 87));
        assert_eq!(c.warning.to_hex_rgb(), "#FBBF24");
        assert_eq!(c.warning_bg, ColorToken::rgba(251, 191, 36, 31));
        assert_eq!(c.warning_border, ColorToken::rgba(251, 191, 36, 97));
        assert_eq!(c.warning_ink.to_hex_rgb(), "#FDE68A");
        assert_eq!(c.read_only, c.warning);
        assert_eq!(c.danger.to_hex_rgb(), "#F87171");
        assert_eq!(c.danger_bg, ColorToken::rgba(248, 113, 113, 31));
        assert_eq!(c.danger_border, ColorToken::rgba(248, 113, 113, 97));
        assert_eq!(c.close_hover.to_hex_rgb(), "#C42B1C");
        assert_eq!(c.tray_surface(), ColorToken::rgba(23, 27, 36, 240));

        let swatches: Vec<String> = ColorPalette::LIGHTSYNC_SWATCHES
            .iter()
            .map(|token| token.to_hex_rgb())
            .collect();
        assert_eq!(
            swatches,
            vec!["#38BDF8", "#34D399", "#FBBF24", "#F472B6", "#A78BFA", "#F87171", "#F8FAFC"]
        );
    }

    #[test]
    fn dark_theme_scales_and_invariants_are_consistent() {
        let theme = DesignTheme::dark_default();

        assert!(theme.spacing.xs < theme.spacing.sm);
        assert!(theme.spacing.sm < theme.spacing.md);
        assert!(theme.spacing.md < theme.spacing.lg);
        assert!(theme.spacing.lg < theme.spacing.xl);
        assert!(theme.spacing.xl < theme.spacing.xxl);

        assert_eq!(
            (
                theme.radius.xs,
                theme.radius.sm,
                theme.radius.control,
                theme.radius.md,
                theme.radius.card,
                theme.radius.lg,
                theme.radius.pill,
            ),
            (5, 6, 7, 8, 10, 12, 999)
        );

        let t = theme.typography;
        assert_eq!(
            (
                t.display.size_px,
                t.display.line_height_px,
                t.display.weight
            ),
            (20, 28, 600)
        );
        assert_eq!(
            (
                t.heading.size_px,
                t.heading.line_height_px,
                t.heading.weight
            ),
            (16, 22, 600)
        );
        assert_eq!(
            (t.title.size_px, t.title.line_height_px, t.title.weight),
            (14, 20, 600)
        );
        assert_eq!(
            (t.body.size_px, t.body.line_height_px, t.body.weight),
            (13, 19, 400)
        );
        assert_eq!(
            (t.label.size_px, t.label.line_height_px, t.label.weight),
            (11, 15, 600)
        );
        assert_eq!(
            (t.mono.size_px, t.mono.line_height_px, t.mono.weight),
            (12, 17, 500)
        );
        assert_eq!(
            (
                t.numeric_readout.size_px,
                t.numeric_readout.line_height_px,
                t.numeric_readout.weight,
            ),
            (14, 20, 700)
        );
        assert!(t.mono.monospace && t.mono.tabular_nums);
        assert!(t.numeric_readout.monospace && t.numeric_readout.tabular_nums);
        assert!(!t.body.tabular_nums);

        let m = theme.motion;
        assert_eq!((m.fast_ms, m.normal_ms, m.slow_ms), (140, 180, 220));
        assert_eq!(m.reduced_motion_ms, 0);
        assert_eq!(m.breathing_period_ms, 2600);
        assert_eq!(m.color_cycle_period_ms, 5000);
        assert_eq!(m.effective_duration_ms(m.fast_ms, false), 140);
        assert_eq!(m.effective_duration_ms(m.fast_ms, true), 0);

        let e = theme.elevation;
        assert_eq!((e.level_0, e.level_1, e.level_2, e.level_3), (0, 1, 2, 4));
        assert_eq!(
            ElevationTokens::LEVEL_3_BORDER,
            ColorToken::rgba(255, 255, 255, 33)
        );
        assert_eq!(
            ElevationTokens::LEVEL_3_SHADOW,
            ColorToken::rgba(0, 0, 0, 153)
        );
        assert_eq!(ElevationTokens::LEVEL_3_SHADOW_OFFSET_Y_PX, 20);
        assert_eq!(ElevationTokens::LEVEL_3_SHADOW_BLUR_PX, 50);
    }
}
