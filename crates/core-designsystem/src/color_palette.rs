//! Semantic color palette tokens matching the Workbench dark Fluent 2 theme.

use crate::ColorToken;

/// Semantic color roles used across LibreGHub views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPalette {
    /// Outer backdrop and schematic inset ground (`#0B0D12`).
    pub canvas: ColorToken,
    /// Left device rail and bottom commit bar background (`#0F1218`).
    pub rail: ColorToken,
    /// Main desktop window ground (`#12151C`).
    pub background: ColorToken,
    /// Section cards, active rail item, and popover base (`#171B24`).
    pub surface: ColorToken,
    /// Control wells, segmented buttons, slot tiles, and key-value rows (`#1D222E`).
    pub surface_muted: ColorToken,
    /// Slider tracks and hover fills (`#242A38`).
    pub surface_raised: ColorToken,
    /// Numeric readouts and native select input wells (`#0E1117`).
    pub input_well: ColorToken,
    /// Hairline 1 px border across titlebar, rail, cards, and rows.
    pub border: ColorToken,
    /// Stronger border for interactive controls, readouts, and hover states.
    pub border_strong: ColorToken,
    /// Primary headings, device names, and active values (`#F1F4F9`).
    pub text_primary: ColorToken,
    /// Subtitles, inactive segmented labels, and metadata (`#A5B0C4`).
    pub text_secondary: ColorToken,
    /// Rail section headings, slot numbers, and helper captions (`#6E7A90`).
    pub text_tertiary: ColorToken,
    /// Primary cyan focus, button fill, slider thumb, and selected border (`#38BDF8`).
    pub accent: ColorToken,
    /// Primary button label ink on top of `accent` (`#07131A`).
    pub accent_ink: ColorToken,
    /// Subtle cyan fill for selected segmented controls, slots, and DPI chips.
    pub accent_bg: ColorToken,
    /// Cyan border for selected rail items and accent badges.
    pub accent_border: ColorToken,
    /// Verified HID++, healthy battery (`> 30%`), saved backup, and active mic (`#34D399`).
    pub success: ColorToken,
    /// Subtle emerald background for verified/backup pills.
    pub success_bg: ColorToken,
    /// Emerald border for verified/backup pills.
    pub success_border: ColorToken,
    /// Caution battery (`16..=30%`), WAL sidecar warning, and partial import skip (`#FBBF24`).
    pub warning: ColorToken,
    /// Subtle amber background for warning pills and read-only banner.
    pub warning_bg: ColorToken,
    /// Amber border for warning pills and read-only banner.
    pub warning_border: ColorToken,
    /// Readable amber body copy on top of `warning_bg` (`#FDE68A`).
    pub warning_ink: ColorToken,
    /// Read-only hardware safety lock accent (matches `warning`, `#FBBF24`).
    pub read_only: ColorToken,
    /// Critical battery (`<= 15%`), muted mic, and failed writes (`#F87171`).
    pub danger: ColorToken,
    /// Subtle coral background for error and muted pills.
    pub danger_bg: ColorToken,
    /// Coral border for error and muted pills.
    pub danger_border: ColorToken,
    /// Native Windows 11 close button hover fill (`#C42B1C`).
    pub close_hover: ColorToken,
}

impl ColorPalette {
    /// Alpha channel (94%) for the floating System Tray flyout surface.
    pub const TRAY_SURFACE_ALPHA: u8 = 240;

    /// Seven preset LIGHTSYNC RGB swatches from the Workbench palette.
    pub const LIGHTSYNC_SWATCHES: [ColorToken; 7] = [
        ColorToken::rgb(56, 189, 248),  // #38BDF8 Cyan
        ColorToken::rgb(52, 211, 153),  // #34D399 Emerald
        ColorToken::rgb(251, 191, 36),  // #FBBF24 Amber
        ColorToken::rgb(244, 114, 182), // #F472B6 Pink
        ColorToken::rgb(167, 139, 250), // #A78BFA Violet
        ColorToken::rgb(248, 113, 113), // #F87171 Coral
        ColorToken::rgb(248, 250, 252), // #F8FAFC White
    ];

    /// Returns the Workbench dark theme color palette.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            canvas: ColorToken::rgb(11, 13, 18),
            rail: ColorToken::rgb(15, 18, 24),
            background: ColorToken::rgb(18, 21, 28),
            surface: ColorToken::rgb(23, 27, 36),
            surface_muted: ColorToken::rgb(29, 34, 46),
            surface_raised: ColorToken::rgb(36, 42, 56),
            input_well: ColorToken::rgb(14, 17, 23),
            border: ColorToken::rgba(255, 255, 255, 20),
            border_strong: ColorToken::rgba(255, 255, 255, 41),
            text_primary: ColorToken::rgb(241, 244, 249),
            text_secondary: ColorToken::rgb(165, 176, 196),
            text_tertiary: ColorToken::rgb(110, 122, 144),
            accent: ColorToken::rgb(56, 189, 248),
            accent_ink: ColorToken::rgb(7, 19, 26),
            accent_bg: ColorToken::rgba(56, 189, 248, 33),
            accent_border: ColorToken::rgba(56, 189, 248, 115),
            success: ColorToken::rgb(52, 211, 153),
            success_bg: ColorToken::rgba(52, 211, 153, 31),
            success_border: ColorToken::rgba(52, 211, 153, 87),
            warning: ColorToken::rgb(251, 191, 36),
            warning_bg: ColorToken::rgba(251, 191, 36, 31),
            warning_border: ColorToken::rgba(251, 191, 36, 97),
            warning_ink: ColorToken::rgb(253, 230, 138),
            read_only: ColorToken::rgb(251, 191, 36),
            danger: ColorToken::rgb(248, 113, 113),
            danger_bg: ColorToken::rgba(248, 113, 113, 31),
            danger_border: ColorToken::rgba(248, 113, 113, 97),
            close_hover: ColorToken::rgb(196, 43, 28),
        }
    }

    /// Returns the translucent System Tray flyout surface color (`94%` alpha).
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
