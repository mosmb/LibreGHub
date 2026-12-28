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
    fn dark_theme_matches_nocturne_color_tokens() {
        let theme = DesignTheme::dark_default();
        let c = theme.colors;

        assert_eq!(c.canvas.to_hex_rgb(), "#0B0F1A");
        assert_eq!(c.rail.to_hex_rgb(), "#0D111C");
        assert_eq!(c.background.to_hex_rgb(), "#0B0F1A");
        assert_eq!(c.surface.to_hex_rgb(), "#151B27");
        assert_eq!(c.surface_muted.to_hex_rgb(), "#182030");
        assert_eq!(c.surface_raised, ColorToken::rgba(255, 255, 255, 36));
        assert_eq!(c.input_well.to_hex_rgb(), "#101521");
        assert_eq!(c.border, ColorToken::rgba(255, 255, 255, 18));
        assert_eq!(c.border_strong, ColorToken::rgba(255, 255, 255, 33));
        assert_eq!(c.text_primary.to_hex_rgb(), "#FFFFFF");
        assert_eq!(c.text_secondary, ColorToken::rgba(255, 255, 255, 168));
        assert_eq!(c.text_tertiary, ColorToken::rgba(255, 255, 255, 122));
        assert_eq!(c.accent.to_hex_rgb(), "#7FD4FF");
        assert_eq!(c.accent_ink.to_hex_rgb(), "#0A0D14");
        assert_eq!(c.accent_bg, ColorToken::rgba(127, 212, 255, 38));
        assert_eq!(c.accent_border, ColorToken::rgba(127, 212, 255, 128));
        assert_eq!(c.primary_cta.to_hex_rgb(), "#FFFFFF");
        assert_eq!(ColorPalette::PRIMARY_CTA_HOVER.to_hex_rgb(), "#E9EFF8");
        assert_eq!(ColorPalette::PRIMARY_CTA_PRESSED.to_hex_rgb(), "#D7E0EE");
        assert_eq!(c.success.to_hex_rgb(), "#56E6A5");
        assert_eq!(c.success_bg, ColorToken::rgba(86, 230, 165, 38));
        assert_eq!(c.success_border, ColorToken::rgba(86, 230, 165, 107));
        assert_eq!(c.warning.to_hex_rgb(), "#FFD166");
        assert_eq!(c.warning_bg.to_hex_rgb(), "#231D14");
        assert_eq!(c.warning_border, ColorToken::rgba(255, 209, 102, 112));
        assert_eq!(c.warning_ink.to_hex_rgb(), "#FFE4A3");
        assert_eq!(c.read_only, c.warning);
        assert_eq!(c.danger.to_hex_rgb(), "#FF8A80");
        assert_eq!(c.danger_bg, ColorToken::rgba(255, 138, 128, 36));
        assert_eq!(c.danger_border, ColorToken::rgba(255, 138, 128, 102));
        assert_eq!(c.close_hover.to_hex_rgb(), "#C42B1C");
        assert_eq!(c.tray_surface(), ColorToken::rgba(21, 27, 39, 245));

        let swatches: Vec<String> = ColorPalette::LIGHTSYNC_SWATCHES
            .iter()
            .map(|token| token.to_hex_rgb())
            .collect();
        assert_eq!(
            swatches,
            vec!["#7FD4FF", "#56E6A5", "#FFD166", "#FF6F9F", "#A78BFA", "#FF8A80", "#FFFFFF"]
        );
        assert_eq!(
            ColorPalette::LIGHTSYNC_SWATCH_NAMES,
            ["Sky Blue", "Mint", "Amber", "Rose", "Violet", "Coral", "White"]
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
            (6, 8, 10, 12, 16, 18, 999)
        );

        let t = theme.typography;
        assert_eq!(
            (
                t.hero_title.size_px,
                t.hero_title.line_height_px,
                t.hero_title.weight
            ),
            (30, 34, 800)
        );
        assert_eq!(
            (
                t.page_title.size_px,
                t.page_title.line_height_px,
                t.page_title.weight
            ),
            (25, 30, 800)
        );
        assert_eq!(
            (
                t.heading.size_px,
                t.heading.line_height_px,
                t.heading.weight
            ),
            (17, 22, 800)
        );
        assert_eq!(
            (t.title.size_px, t.title.line_height_px, t.title.weight),
            (15, 20, 700)
        );
        assert_eq!(
            (t.body.size_px, t.body.line_height_px, t.body.weight),
            (13, 18, 500)
        );
        assert_eq!(
            (t.label.size_px, t.label.line_height_px, t.label.weight),
            (12, 16, 700)
        );
        assert_eq!(
            (t.mono.size_px, t.mono.line_height_px, t.mono.weight),
            (12, 16, 600)
        );
        assert_eq!(
            (
                t.numeric_readout.size_px,
                t.numeric_readout.line_height_px,
                t.numeric_readout.weight,
            ),
            (15, 20, 800)
        );
        assert!(t.label.size_px >= 12);
        assert!(t.body.size_px >= 12);
        assert!(t.mono.size_px >= 12);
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

    fn relative_luminance(c: ColorToken) -> f64 {
        fn channel(v: u8) -> f64 {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }

    fn composite_over(fg: ColorToken, bg: ColorToken) -> ColorToken {
        let a = f64::from(fg.a) / 255.0;
        let inv = 1.0 - a;
        let blend = |f: u8, b: u8| -> u8 { (f64::from(f) * a + f64::from(b) * inv).round() as u8 };
        ColorToken::rgb(blend(fg.r, bg.r), blend(fg.g, bg.g), blend(fg.b, bg.b))
    }

    fn contrast_ratio(a: ColorToken, b: ColorToken) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn nocturne_palette_meets_wcag_contrast_targets() {
        let c = DesignTheme::dark_default().colors;
        let primary_on_surface = contrast_ratio(c.text_primary, c.surface);
        let secondary_on_surface =
            contrast_ratio(composite_over(c.text_secondary, c.surface), c.surface);
        let tertiary_on_surface =
            contrast_ratio(composite_over(c.text_tertiary, c.surface), c.surface);
        let ink_on_cta = contrast_ratio(c.accent_ink, c.primary_cta);
        let ink_on_accent = contrast_ratio(c.accent_ink, c.accent);
        let warning_ink_on_bg = contrast_ratio(c.warning_ink, c.warning_bg);

        assert!(
            primary_on_surface >= 15.0,
            "primary={primary_on_surface:.2}"
        );
        assert!(
            secondary_on_surface >= 7.0,
            "secondary={secondary_on_surface:.2}"
        );
        assert!(
            tertiary_on_surface >= 4.5,
            "tertiary={tertiary_on_surface:.2}"
        );
        assert!(ink_on_cta >= 12.0, "ink_on_cta={ink_on_cta:.2}");
        assert!(ink_on_accent >= 10.0, "ink_on_accent={ink_on_accent:.2}");
        assert!(
            warning_ink_on_bg >= 10.0,
            "warning_ink_on_bg={warning_ink_on_bg:.2}"
        );
    }
}
