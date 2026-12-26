//! Summary card view model for a single connected or cataloged device.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{BatteryStatus, ConnectionMode, DeviceInfo, DeviceKind};

/// Presentation snapshot for a device entry in the sidebar or tray menu.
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
    /// Formatted battery readout if reported.
    pub battery_label: Option<String>,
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
        let battery_label = battery.map(|b| format!("{}% ({})", b.percentage, b.charging_state));
        let status_color = if is_read_only {
            theme.colors.read_only
        } else if battery.is_some_and(|b| b.percentage <= 20) {
            theme.colors.warning
        } else {
            theme.colors.success
        };
        Self {
            id: info.id.clone(),
            name: info.name.clone(),
            kind: info.kind,
            connection_mode: info.connection_mode,
            battery_label,
            status_color,
            is_read_only,
        }
    }
}
