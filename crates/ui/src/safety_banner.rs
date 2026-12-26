//! Safety banner model surfaced when hardware writes are restricted.

use core_designsystem::{ColorToken, DesignTheme};

/// Visual severity for a safety notice banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerSeverity {
    /// Informational status message.
    Info,
    /// Caution notice (for example read-only mode or low battery).
    Warning,
    /// Blocked or failed operation notice.
    Error,
}

/// Banner rendered above controls when hardware safety state needs attention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyBanner {
    /// Banner severity level.
    pub severity: BannerSeverity,
    /// Short headline for the user.
    pub title: String,
    /// Actionable detail text.
    pub detail: String,
    /// Accent color resolved from [`DesignTheme`].
    pub accent_color: ColorToken,
}

impl SafetyBanner {
    /// Builds a read-only mode banner styled from the active theme.
    #[must_use]
    pub fn read_only(reason: impl Into<String>, theme: &DesignTheme) -> Self {
        Self {
            severity: BannerSeverity::Warning,
            title: "Read-only safety mode".to_string(),
            detail: reason.into(),
            accent_color: theme.colors.read_only,
        }
    }

    /// Builds a low-battery banner styled from the active theme.
    #[must_use]
    pub fn low_battery(device_name: &str, percent: u8, theme: &DesignTheme) -> Self {
        Self {
            severity: BannerSeverity::Warning,
            title: format!("Low battery on {device_name}"),
            detail: format!("Remaining charge is {percent}%."),
            accent_color: theme.colors.warning,
        }
    }
}
