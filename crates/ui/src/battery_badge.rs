//! Top-bar battery hours-remaining badge view model matching Nocturne v1.0.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{BatteryStatus, BatteryTimeEstimate, ChargingState};

/// Visual tone for the single-location top-bar battery badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BatteryBadgeTone {
    /// Healthy discharging level (`> 30%`).
    Healthy,
    /// Caution discharging level (`16..=30%`).
    Caution,
    /// Critical discharging level (`<= 15%`).
    Critical,
    /// Actively recharging (`Charging`, `SlowRecharge`, or `AlmostFull`).
    Charging,
    /// Wired USB peripheral with no battery.
    Usb,
}

/// Factual top-bar battery pill view model with hours-remaining formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryBadgeView {
    /// Semantic badge tone.
    pub tone: BatteryBadgeTone,
    /// Formatted badge text (for example `"● 82% · ~42 h"` or `"● USB · Always powered"`).
    pub label: String,
    /// Raw battery percentage when wireless telemetry is present.
    pub percentage: Option<u8>,
    /// Conservative hours remaining when discharging and available.
    pub estimated_hours: Option<u16>,
    /// Whether the battery is actively charging.
    pub charging: bool,
    /// Whether this badge represents a wired USB peripheral.
    pub wired_usb: bool,
    /// Foreground text and dot color token.
    pub fg_color: ColorToken,
    /// Pill background fill color token.
    pub bg_color: ColorToken,
    /// Pill border stroke color token.
    pub border_color: ColorToken,
}

impl BatteryBadgeView {
    /// Formats a top-bar badge from optional live [`BatteryStatus`] and [`BatteryTimeEstimate`].
    #[must_use]
    pub fn from_status(
        battery: Option<BatteryStatus>,
        estimate: Option<BatteryTimeEstimate>,
        theme: &DesignTheme,
    ) -> Self {
        let Some(status) = battery else {
            return Self::wired_usb(theme);
        };
        let charging = matches!(
            status.charging_state,
            ChargingState::Charging | ChargingState::SlowRecharge | ChargingState::AlmostFull
        ) || estimate.is_some_and(|e| e.charging);
        let pct = status.percentage.min(100);
        if charging {
            return Self::charging(pct, theme);
        }
        let hours = if status.charging_state == ChargingState::Error {
            None
        } else {
            estimate.and_then(|e| e.estimated_hours)
        };
        Self::discharging(pct, hours, theme)
    }

    /// Formats a top-bar badge from a percentage snapshot and optional [`BatteryTimeEstimate`].
    #[must_use]
    pub fn from_percentage(
        percentage: Option<u8>,
        estimate: Option<BatteryTimeEstimate>,
        theme: &DesignTheme,
    ) -> Self {
        let Some(raw_pct) = percentage else {
            return Self::wired_usb(theme);
        };
        let pct = raw_pct.min(100);
        if estimate.is_some_and(|e| e.charging) {
            return Self::charging(pct, theme);
        }
        let hours = estimate.and_then(|e| e.estimated_hours);
        Self::discharging(pct, hours, theme)
    }

    /// Formats the wired USB badge (`● USB · Always powered`).
    #[must_use]
    pub fn wired_usb(theme: &DesignTheme) -> Self {
        Self {
            tone: BatteryBadgeTone::Usb,
            label: "● USB · Always powered".to_string(),
            percentage: None,
            estimated_hours: None,
            charging: false,
            wired_usb: true,
            fg_color: theme.colors.accent,
            bg_color: theme.colors.accent_bg,
            border_color: theme.colors.accent_border,
        }
    }

    fn charging(pct: u8, theme: &DesignTheme) -> Self {
        Self {
            tone: BatteryBadgeTone::Charging,
            label: format!("● {pct}% · Charging"),
            percentage: Some(pct),
            estimated_hours: None,
            charging: true,
            wired_usb: false,
            fg_color: theme.colors.success,
            bg_color: theme.colors.success_bg,
            border_color: theme.colors.success_border,
        }
    }

    fn discharging(pct: u8, estimated_hours: Option<u16>, theme: &DesignTheme) -> Self {
        let (tone, fg_color, bg_color, border_color) = if pct <= 15 {
            (
                BatteryBadgeTone::Critical,
                theme.colors.danger,
                theme.colors.danger_bg,
                theme.colors.danger_border,
            )
        } else if pct <= 30 {
            (
                BatteryBadgeTone::Caution,
                theme.colors.warning,
                theme.colors.warning_bg,
                theme.colors.warning_border,
            )
        } else {
            (
                BatteryBadgeTone::Healthy,
                theme.colors.success,
                theme.colors.success_bg,
                theme.colors.success_border,
            )
        };
        let label = match estimated_hours {
            Some(0) => format!("● {pct}% · <1 h"),
            Some(hours) => format!("● {pct}% · ~{hours} h"),
            None => format!("● {pct}%"),
        };
        Self {
            tone,
            label,
            percentage: Some(pct),
            estimated_hours,
            charging: false,
            wired_usb: false,
            fg_color,
            bg_color,
            border_color,
        }
    }
}
