//! Filter categories for mouse button and keyboard key action pickers.

/// Action preset category rendered as filter pills in button and key studios.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ActionCategory {
    /// Default, disabled, and core device actions.
    #[default]
    Standard,
    /// Mouse buttons, DPI cycling, and profile switching.
    Mouse,
    /// Playback and volume controls.
    Media,
    /// Operating system and launcher actions.
    System,
    /// Common keyboard shortcuts and function keys.
    Shortcuts,
    /// Onboard macro slots.
    Macros,
}

impl ActionCategory {
    /// Ordered list of all action categories.
    pub const ALL: [Self; 6] = [
        Self::Standard,
        Self::Mouse,
        Self::Media,
        Self::System,
        Self::Shortcuts,
        Self::Macros,
    ];

    /// Returns the human-readable pill label for this category.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Mouse => "Mouse",
            Self::Media => "Media",
            Self::System => "System",
            Self::Shortcuts => "Shortcuts",
            Self::Macros => "Macros",
        }
    }
}
