//! Typography scale tokens with tabular numeral support.

/// Semantic text style descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextStyle {
    /// Logical font size in pixels.
    pub size_px: u16,
    /// Line height in pixels.
    pub line_height_px: u16,
    /// Numeric font weight (`500`, `600`, `700`, `800`).
    pub weight: u16,
    /// Whether the style prefers a monospace typeface.
    pub monospace: bool,
    /// Whether tabular figures are enabled so live numeric ticks avoid jitter.
    pub tabular_nums: bool,
}

/// Complete Nocturne typography scale for LibreGHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypographyTokens {
    /// Home Hero active device title (`30 / 34 / 800`).
    pub hero_title: TextStyle,
    /// Top bar screen title (`25 / 30 / 800`).
    pub page_title: TextStyle,
    /// Home shelf headings and section headers (`17 / 22 / 800`).
    pub heading: TextStyle,
    /// Settings row titles, gear card names, and profile slot names (`15 / 20 / 700`).
    pub title: TextStyle,
    /// Row descriptions, secondary metadata, and body copy (`13 / 18 / 500`).
    pub body: TextStyle,
    /// Uppercase section kickers, pill badges, and captions (`12 / 16 / 700`).
    pub label: TextStyle,
    /// Top bar subtitle, spec pills, bottom status bar, paths, and keycaps (`12 / 16 / 600`).
    pub mono: TextStyle,
    /// Right-aligned live slider numeric readouts (`15 / 20 / 800`).
    pub numeric_readout: TextStyle,
}

impl TypographyTokens {
    /// Primary Windows system font family stack (zero bundled font files).
    pub const UI_FONT_FAMILY: &'static str = "Segoe UI Variable, Segoe UI";

    /// Monospace font family stack for numeric readouts and identifiers.
    pub const MONO_FONT_FAMILY: &'static str = "Cascadia Code, Consolas, monospace";

    /// Returns the Nocturne default typography tokens.
    #[must_use]
    pub const fn default_scale() -> Self {
        Self {
            hero_title: TextStyle {
                size_px: 30,
                line_height_px: 34,
                weight: 800,
                monospace: false,
                tabular_nums: false,
            },
            page_title: TextStyle {
                size_px: 25,
                line_height_px: 30,
                weight: 800,
                monospace: false,
                tabular_nums: false,
            },
            heading: TextStyle {
                size_px: 17,
                line_height_px: 22,
                weight: 800,
                monospace: false,
                tabular_nums: false,
            },
            title: TextStyle {
                size_px: 15,
                line_height_px: 20,
                weight: 700,
                monospace: false,
                tabular_nums: false,
            },
            body: TextStyle {
                size_px: 13,
                line_height_px: 18,
                weight: 500,
                monospace: false,
                tabular_nums: false,
            },
            label: TextStyle {
                size_px: 12,
                line_height_px: 16,
                weight: 700,
                monospace: false,
                tabular_nums: false,
            },
            mono: TextStyle {
                size_px: 12,
                line_height_px: 16,
                weight: 600,
                monospace: true,
                tabular_nums: true,
            },
            numeric_readout: TextStyle {
                size_px: 15,
                line_height_px: 20,
                weight: 800,
                monospace: true,
                tabular_nums: true,
            },
        }
    }
}
