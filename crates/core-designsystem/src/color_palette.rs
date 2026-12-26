//! Semantic color palette tokens.

use crate::ColorToken;

/// Semantic color roles used across LibreGHub views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPalette {
    /// Primary application canvas background.
    pub background: ColorToken,
    /// Elevated panel surface.
    pub surface: ColorToken,
    /// Subtle nested card or control surface.
    pub surface_muted: ColorToken,
    /// Default hairline border.
    pub border: ColorToken,
    /// High-contrast primary foreground text.
    pub text_primary: ColorToken,
    /// Secondary muted foreground text.
    pub text_secondary: ColorToken,
    /// Primary brand accent.
    pub accent: ColorToken,
    /// Positive / connected / safe status color.
    pub success: ColorToken,
    /// Caution / low battery / unsaved status color.
    pub warning: ColorToken,
    /// Error / blocked write status color.
    pub danger: ColorToken,
    /// Read-only hardware safety banner accent.
    pub read_only: ColorToken,
}

impl ColorPalette {
    /// Returns the default dark theme color palette.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            background: ColorToken::rgb(13, 17, 23),
            surface: ColorToken::rgb(22, 27, 34),
            surface_muted: ColorToken::rgb(33, 38, 45),
            border: ColorToken::rgb(48, 54, 61),
            text_primary: ColorToken::rgb(240, 246, 252),
            text_secondary: ColorToken::rgb(139, 148, 158),
            accent: ColorToken::rgb(0, 184, 252),
            success: ColorToken::rgb(63, 185, 80),
            warning: ColorToken::rgb(210, 153, 34),
            danger: ColorToken::rgb(248, 81, 73),
            read_only: ColorToken::rgb(227, 179, 65),
        }
    }
}
