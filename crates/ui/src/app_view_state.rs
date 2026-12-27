//! Top-level application view state snapshot.

use core_designsystem::DesignTheme;
use domain::{BatteryAlertConfig, UpdateStatus};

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
    /// Result of the most recent manual opt-in update check (`None` until requested).
    pub update_status: Option<UpdateStatus>,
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
            update_status: None,
        }
    }

    /// Returns a compact factual label for the latest manual update check status.
    #[must_use]
    pub fn update_status_label(&self) -> Option<String> {
        match &self.update_status {
            None => None,
            Some(UpdateStatus::UpToDate { current }) => Some(format!("Up to date (v{current})")),
            Some(UpdateStatus::UpdateAvailable { latest, .. }) => {
                Some(format!("Update v{latest} available"))
            }
            Some(UpdateStatus::CheckFailed { .. }) => Some("Update check failed".to_string()),
        }
    }
}
