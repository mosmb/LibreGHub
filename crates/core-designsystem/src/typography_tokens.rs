//! Typography scale tokens with tabular numeral support.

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
    /// Whether tabular figures are enabled so live numeric ticks avoid jitter.
    pub tabular_nums: bool,
}

/// Complete Workbench typography scale for LibreGHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypographyTokens {
    /// Modal headline or empty-state title (`20 / 28 / 600`).
    pub display: TextStyle,
    /// Selected device header title (`16 / 22 / 600`).
    pub heading: TextStyle,
    /// Section card title (`14 / 20 / 600`).
    pub title: TextStyle,
    /// Primary body copy and labels (`13 / 19 / 400`).
    pub body: TextStyle,
    /// Pills, rail heading, slot index, and helper captions (`11 / 15 / 600`).
    pub label: TextStyle,
    /// Hex feature IDs, intervals, backup filenames, and paths (`12 / 17 / 500`).
    pub mono: TextStyle,
    /// Live slider numeric readout boxes (`14 / 20 / 700`).
    pub numeric_readout: TextStyle,
}

impl TypographyTokens {
    /// Primary Windows system font family stack (zero bundled font files).
    pub const UI_FONT_FAMILY: &'static str = "Segoe UI Variable, Segoe UI";

    /// Monospace font family stack for numeric readouts and identifiers.
    pub const MONO_FONT_FAMILY: &'static str = "Cascadia Code, Consolas, monospace";

    /// Returns the Workbench default typography tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            display: TextStyle {
                size_px: 20,
                line_height_px: 28,
                weight: 600,
                monospace: false,
                tabular_nums: false,
            },
            heading: TextStyle {
                size_px: 16,
                line_height_px: 22,
                weight: 600,
                monospace: false,
                tabular_nums: false,
            },
            title: TextStyle {
                size_px: 14,
                line_height_px: 20,
                weight: 600,
                monospace: false,
                tabular_nums: false,
            },
            body: TextStyle {
                size_px: 13,
                line_height_px: 19,
                weight: 400,
                monospace: false,
                tabular_nums: false,
            },
            label: TextStyle {
                size_px: 11,
                line_height_px: 15,
                weight: 600,
                monospace: false,
                tabular_nums: false,
            },
            mono: TextStyle {
                size_px: 12,
                line_height_px: 17,
                weight: 500,
                monospace: true,
                tabular_nums: true,
            },
            numeric_readout: TextStyle {
                size_px: 14,
                line_height_px: 20,
                weight: 700,
                monospace: true,
                tabular_nums: true,
            },
        }
    }
}
