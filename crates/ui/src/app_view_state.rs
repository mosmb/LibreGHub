//! Top-level application view state snapshot.

use core_designsystem::DesignTheme;
use domain::BatteryAlertConfig;

use crate::{ControlPanelState, DeviceSummaryView};

/// Immutable view state rendered by the future native Windows UI layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppViewState {
    /// Active theme tokens.
    pub theme: DesignTheme,
    /// Detected peripherals.
    pub devices: Vec<DeviceSummaryView>,
    /// Currently selected device ID, if any.
    pub selected_device_id: Option<String>,
    /// Control state for the selected peripheral.
    pub active_panel: ControlPanelState,
    /// Active low-battery notification threshold configuration.
    pub battery_alert: BatteryAlertConfig,
    /// Optional summary of the most recent multi-device LIGHTSYNC sync pass.
    pub last_lighting_sync_summary: Option<String>,
}

impl AppViewState {
    /// Creates an empty initial view state using the provided theme.
    #[must_use]
    pub fn empty(theme: DesignTheme) -> Self {
        Self {
            theme,
            devices: Vec::new(),
            selected_device_id: None,
            active_panel: ControlPanelState::default(),
            battery_alert: BatteryAlertConfig::default(),
            last_lighting_sync_summary: None,
        }
    }
}
