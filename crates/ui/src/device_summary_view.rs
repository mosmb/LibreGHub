//! Summary card view model for a single connected or cataloged device.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{
    BatteryStatus, BatteryTimeEstimate, ChargingState, ConnectionMode, DeviceInfo, DeviceKind,
    SidetoneLevel,
};

use crate::BatteryBadgeView;

/// Presentation snapshot for a device entry in the left rail or System Tray popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSummaryView {
    /// Stable device ID.
    pub id: String,
    /// Display product name.
    pub name: String,
    /// Hardware class.
    pub kind: DeviceKind,
    /// Active connection mode.
    pub connection_mode: ConnectionMode,
    /// Raw battery percentage if reported (`0..=100`).
    pub battery_percentage: Option<u8>,
    /// Formatted battery readout if reported (never invents remaining hours).
    pub battery_label: Option<String>,
    /// Threshold-colored battery indicator token when battery telemetry is present.
    pub battery_color: Option<ColorToken>,
    /// Right-aligned metric label for the left rail (`Read-only`, battery, sidetone, or `USB HID`).
    pub metric_label: String,
    /// Status indicator color token from the active theme.
    pub status_color: ColorToken,
    /// Whether writes are disabled for safety.
    pub is_read_only: bool,
}

impl DeviceSummaryView {
    /// Maps domain device metadata and optional telemetry into a themed view model.
    #[must_use]
    pub fn from_device(
        info: &DeviceInfo,
        battery: Option<BatteryStatus>,
        is_read_only: bool,
        theme: &DesignTheme,
    ) -> Self {
        let is_read_only = is_read_only || info.read_only_reason.is_some();
        let battery_percentage = battery.map(|b| b.percentage);
        let battery_label = battery.map(format_battery_label);
        let battery_color = battery_percentage.map(|pct| battery_threshold_color(pct, theme));
        let status_color = if is_read_only {
            theme.colors.read_only
        } else {
            battery_color.unwrap_or(theme.colors.success)
        };
        let metric_label = if is_read_only {
            "Read-only".to_string()
        } else {
            battery_label
                .clone()
                .unwrap_or_else(|| "USB HID".to_string())
        };

        Self {
            id: info.id.clone(),
            name: info.name.clone(),
            kind: info.kind,
            connection_mode: info.connection_mode,
            battery_percentage,
            battery_label,
            battery_color,
            metric_label,
            status_color,
            is_read_only,
        }
    }

    /// Updates the rail metric label with headset sidetone when no battery is reported.
    #[must_use]
    pub fn with_sidetone(mut self, sidetone: Option<SidetoneLevel>) -> Self {
        if !self.is_read_only && self.battery_label.is_none() {
            if let Some(level) = sidetone {
                self.metric_label = format!("Sidetone {}%", level.as_percent());
            }
        }
        self
    }

    /// Formats the single-location top-bar battery hours-remaining badge for this device.
    #[must_use]
    pub fn battery_badge(
        &self,
        estimate: Option<BatteryTimeEstimate>,
        theme: &DesignTheme,
    ) -> BatteryBadgeView {
        BatteryBadgeView::from_percentage(self.battery_percentage, estimate, theme)
    }
}

fn format_battery_label(status: BatteryStatus) -> String {
    match status.charging_state {
        ChargingState::Discharging => format!("{}%", status.percentage),
        ChargingState::Charging | ChargingState::SlowRecharge => {
            format!("{}% · Charging", status.percentage)
        }
        ChargingState::AlmostFull => format!("{}% · Almost full", status.percentage),
        ChargingState::Full => format!("{}% · Full", status.percentage),
        ChargingState::Error => format!("{}% · Fault", status.percentage),
    }
}

fn battery_threshold_color(percentage: u8, theme: &DesignTheme) -> ColorToken {
    if percentage <= 15 {
        theme.colors.danger
    } else if percentage <= 30 {
        theme.colors.warning
    } else {
        theme.colors.success
    }
}
