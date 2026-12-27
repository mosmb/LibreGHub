//! Local user application preferences persisted as `preferences.json`.

use domain::{BatteryAlertConfig, DomainError};

/// Persisted LibreGHub application preferences.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppPreferences {
    /// Low-battery desktop alert settings.
    pub battery_alert: BatteryAlertConfig,
}

impl AppPreferences {
    /// Validates all nested preference settings.
    pub fn validate(&self) -> Result<(), DomainError> {
        self.battery_alert.validate()
    }
}
