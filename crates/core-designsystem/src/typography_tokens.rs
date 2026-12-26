//! Typography scale tokens.

/// Semantic text style descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextStyle {
    /// Logical font size in pixels.
    pub size_px: u16,
    /// Line height in pixels.
    pub line_height_px: u16,
    /// Numeric font weight (`400`, `500`, `600`, `700`).
    pub weight: u16,
    /// Whether the style prefers a monospace typeface.
    pub monospace: bool,
}

/// Complete typography scale for LibreGHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypographyTokens {
    /// Hero or primary view heading.
    pub display: TextStyle,
    /// Section or card heading.
    pub title: TextStyle,
    /// Default body copy.
    pub body: TextStyle,
    /// Compact UI label.
    pub label: TextStyle,
    /// Numeric telemetry / hex readout style.
    pub mono: TextStyle,
}

impl TypographyTokens {
    /// Returns the default typography tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            display: TextStyle {
                size_px: 24,
                line_height_px: 32,
                weight: 700,
                monospace: false,
            },
            title: TextStyle {
                size_px: 16,
                line_height_px: 24,
                weight: 600,
                monospace: false,
            },
            body: TextStyle {
                size_px: 14,
                line_height_px: 20,
                weight: 400,
                monospace: false,
            },
            label: TextStyle {
                size_px: 12,
                line_height_px: 16,
                weight: 500,
                monospace: false,
            },
            mono: TextStyle {
                size_px: 13,
                line_height_px: 18,
                weight: 500,
                monospace: true,
            },
        }
    }
}
