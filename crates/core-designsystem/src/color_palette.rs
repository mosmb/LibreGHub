//! Semantic color palette tokens matching the Nocturne dark theme.

use crate::ColorToken;

/// Semantic color roles used across LibreGHub views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPalette {
    /// Main Nocturne shell backdrop behind ambient radial washes (`#0B0F1A`).
    pub canvas: ColorToken,
    /// Left icon rail and modal footer background (`#0D111C`).
    pub rail: ColorToken,
    /// Top-level window ground (`#0B0F1A`).
    pub background: ColorToken,
    /// Section cards, quick action tiles, gear cards, and tray popover base (`#151B27`).
    pub surface: ColorToken,
    /// Active nav pill, hover cards, floating pending bar, and tray rows (`#182030`).
    pub surface_muted: ColorToken,
    /// Unfilled slider tracks, inactive toggle tracks, and active filter fill (`rgba(255,255,255,0.14)`).
    pub surface_raised: ColorToken,
    /// DPI stage pills, EQ well, macro steps box, and keyboard chassis (`#101521`).
    pub input_well: ColorToken,
    /// Soft 1 px row dividers and shell seams (`rgba(255,255,255,0.07)`).
    pub border: ColorToken,
    /// Card borders, secondary buttons, segmented track border, and search box (`rgba(255,255,255,0.13)`).
    pub border_strong: ColorToken,
    /// Primary headings, hero titles, row titles, and active readouts (`#FFFFFF`).
    pub text_primary: ColorToken,
    /// Subtitles, row descriptions, and inactive labels (`rgba(255,255,255,0.66)`).
    pub text_secondary: ColorToken,
    /// Section kickers, stage numbers, and quiet counts (`rgba(255,255,255,0.48)`).
    pub text_tertiary: ColorToken,
    /// Nocturne Sky focus ring, active segmented fill, slider fill, and toggle ON (`#7FD4FF`).
    pub accent: ColorToken,
    /// Dark ink on top of `primary_cta` and `accent` fills (`#0A0D14`).
    pub accent_ink: ColorToken,
    /// Selected DPI stage, preset highlight, active device pill, and Quick Find row fill.
    pub accent_bg: ColorToken,
    /// Focused gear card ring, selected DPI stage border, and floating bar border.
    pub accent_border: ColorToken,
    /// High-contrast solid white primary pill CTA (`#FFFFFF`).
    pub primary_cta: ColorToken,
    /// Mint online dot, healthy battery (`> 30%`), and local-only badge (`#56E6A5`).
    pub success: ColorToken,
    /// Mint status pill background.
    pub success_bg: ColorToken,
    /// Mint confirmation toast and badge border.
    pub success_border: ColorToken,
    /// Caution battery (`16..=30%`), read-only lock, and blocked Game Mode keys (`#FFD166`).
    pub warning: ColorToken,
    /// Opaque dark-amber read-only banner fill (`#231D14`).
    pub warning_bg: ColorToken,
    /// Read-only banner border.
    pub warning_border: ColorToken,
    /// Read-only banner copy (`#FFE4A3`).
    pub warning_ink: ColorToken,
    /// Read-only hardware safety lock accent (matches `warning`, `#FFD166`).
    pub read_only: ColorToken,
    /// Critical battery (`<= 15%`) and transport/write errors (`#FF8A80`).
    pub danger: ColorToken,
    /// Critical pill and error banner fill.
    pub danger_bg: ColorToken,
    /// Critical pill and error banner border.
    pub danger_border: ColorToken,
    /// Native Windows close button hover fill (`#C42B1C`).
    pub close_hover: ColorToken,
}

impl ColorPalette {
    /// Alpha channel (96%) for the floating System Tray popover surface.
    pub const TRAY_SURFACE_ALPHA: u8 = 245;

    /// Hover fill for `primary_cta` pills (`#E9EFF8`).
    pub const PRIMARY_CTA_HOVER: ColorToken = ColorToken::rgb(233, 239, 248);

    /// Pressed fill for `primary_cta` pills (`#D7E0EE`).
    pub const PRIMARY_CTA_PRESSED: ColorToken = ColorToken::rgb(215, 224, 238);

    /// Seven preset LIGHTSYNC RGB swatches for the Nocturne palette.
    pub const LIGHTSYNC_SWATCHES: [ColorToken; 7] = [
        ColorToken::rgb(127, 212, 255),
        ColorToken::rgb(86, 230, 165),
        ColorToken::rgb(255, 209, 102),
        ColorToken::rgb(255, 111, 159),
        ColorToken::rgb(167, 139, 250),
        ColorToken::rgb(255, 138, 128),
        ColorToken::rgb(255, 255, 255),
    ];

    /// Human display names aligned index-for-index with [`Self::LIGHTSYNC_SWATCHES`].
    pub const LIGHTSYNC_SWATCH_NAMES: [&'static str; 7] = [
        "Sky Blue", "Mint", "Amber", "Rose", "Violet", "Coral", "White",
    ];

    /// Returns the Nocturne dark theme color palette.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            canvas: ColorToken::rgb(11, 15, 26),
            rail: ColorToken::rgb(13, 17, 28),
            background: ColorToken::rgb(11, 15, 26),
            surface: ColorToken::rgb(21, 27, 39),
            surface_muted: ColorToken::rgb(24, 32, 48),
            surface_raised: ColorToken::rgba(255, 255, 255, 36),
            input_well: ColorToken::rgb(16, 21, 33),
            border: ColorToken::rgba(255, 255, 255, 18),
            border_strong: ColorToken::rgba(255, 255, 255, 33),
            text_primary: ColorToken::rgb(255, 255, 255),
            text_secondary: ColorToken::rgba(255, 255, 255, 168),
            text_tertiary: ColorToken::rgba(255, 255, 255, 122),
            accent: ColorToken::rgb(127, 212, 255),
            accent_ink: ColorToken::rgb(10, 13, 20),
            accent_bg: ColorToken::rgba(127, 212, 255, 38),
            accent_border: ColorToken::rgba(127, 212, 255, 128),
            primary_cta: ColorToken::rgb(255, 255, 255),
            success: ColorToken::rgb(86, 230, 165),
            success_bg: ColorToken::rgba(86, 230, 165, 38),
            success_border: ColorToken::rgba(86, 230, 165, 107),
            warning: ColorToken::rgb(255, 209, 102),
            warning_bg: ColorToken::rgb(35, 29, 20),
            warning_border: ColorToken::rgba(255, 209, 102, 112),
            warning_ink: ColorToken::rgb(255, 228, 163),
            read_only: ColorToken::rgb(255, 209, 102),
            danger: ColorToken::rgb(255, 138, 128),
            danger_bg: ColorToken::rgba(255, 138, 128, 36),
            danger_border: ColorToken::rgba(255, 138, 128, 102),
            close_hover: ColorToken::rgb(196, 43, 28),
        }
    }

    /// Returns the translucent System Tray popover surface color (`96%` alpha).
    #[must_use]
    pub const fn tray_surface(self) -> ColorToken {
        ColorToken::rgba(
            self.surface.r,
            self.surface.g,
            self.surface.b,
            Self::TRAY_SURFACE_ALPHA,
        )
    }
}
