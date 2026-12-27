//! Low-battery alert configuration and hysteresis event tracker.

use std::collections::HashSet;

use crate::{BatteryStatus, ChargingState, DomainError};

/// Configuration controlling local low-battery desktop notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryAlertConfig {
    /// Whether low-battery alerts are enabled.
    pub enabled: bool,
    /// Battery percentage threshold (`5..=50`) at or below which an alert fires.
    pub threshold_percent: u8,
}

impl BatteryAlertConfig {
    /// Minimum allowed low-battery threshold percentage.
    pub const MIN_THRESHOLD_PERCENT: u8 = 5;
    /// Maximum allowed low-battery threshold percentage.
    pub const MAX_THRESHOLD_PERCENT: u8 = 50;
    /// Default low-battery threshold percentage.
    pub const DEFAULT_THRESHOLD_PERCENT: u8 = 15;
    /// Hysteresis recovery margin added above `threshold_percent` before rearming.
    pub const HYSTERESIS_MARGIN_PERCENT: u8 = 5;

    /// Creates a new configuration with `threshold_percent` clamped to `5..=50`.
    #[must_use]
    pub fn new(enabled: bool, threshold_percent: u8) -> Self {
        Self {
            enabled,
            threshold_percent: threshold_percent
                .clamp(Self::MIN_THRESHOLD_PERCENT, Self::MAX_THRESHOLD_PERCENT),
        }
    }

    /// Validates that `threshold_percent` lies within `5..=50`.
    pub fn validate(&self) -> Result<(), DomainError> {
        if !(Self::MIN_THRESHOLD_PERCENT..=Self::MAX_THRESHOLD_PERCENT)
            .contains(&self.threshold_percent)
        {
            return Err(DomainError::Validation(format!(
                "battery alert threshold {}% must be between {}% and {}%",
                self.threshold_percent,
                Self::MIN_THRESHOLD_PERCENT,
                Self::MAX_THRESHOLD_PERCENT
            )));
        }
        Ok(())
    }

    /// Returns the recovery percentage required to rearm a discharging device.
    #[must_use]
    pub fn rearm_percent(&self) -> u8 {
        self.threshold_percent
            .saturating_add(Self::HYSTERESIS_MARGIN_PERCENT)
            .min(100)
    }
}

impl Default for BatteryAlertConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold_percent: Self::DEFAULT_THRESHOLD_PERCENT,
        }
    }
}

/// Event emitted once when a discharging device crosses into low-battery state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryAlertEvent {
    /// Stable device identifier.
    pub device_id: String,
    /// Human-readable device name.
    pub device_name: String,
    /// Observed battery percentage.
    pub percentage: u8,
    /// Active alert threshold percentage.
    pub threshold_percent: u8,
}

/// Per-device hysteresis tracker preventing duplicate low-battery notifications.
#[derive(Debug, Default, Clone)]
pub struct BatteryAlertTracker {
    alerted_devices: HashSet<String>,
}

impl BatteryAlertTracker {
    /// Creates an empty tracker with no suppressed devices.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates a battery reading and emits an alert once per low-battery excursion.
    pub fn evaluate(
        &mut self,
        device_id: &str,
        device_name: &str,
        status: BatteryStatus,
        config: &BatteryAlertConfig,
    ) -> Option<BatteryAlertEvent> {
        if status.charging_state == ChargingState::Error {
            return None;
        }
        if is_charging_or_full(status.charging_state) || status.percentage >= config.rearm_percent()
        {
            self.alerted_devices.remove(device_id);
            return None;
        }
        if status.charging_state != ChargingState::Discharging || !config.enabled {
            return None;
        }
        if status.percentage <= config.threshold_percent
            && self.alerted_devices.insert(device_id.to_string())
        {
            return Some(BatteryAlertEvent {
                device_id: device_id.to_string(),
                device_name: device_name.to_string(),
                percentage: status.percentage,
                threshold_percent: config.threshold_percent,
            });
        }
        None
    }

    /// Returns `true` when `device_id` is currently suppressed after firing an alert.
    #[must_use]
    pub fn is_alerted(&self, device_id: &str) -> bool {
        self.alerted_devices.contains(device_id)
    }

    /// Clears all tracked alert states.
    pub fn reset(&mut self) {
        self.alerted_devices.clear();
    }
}

fn is_charging_or_full(state: ChargingState) -> bool {
    matches!(
        state,
        ChargingState::Charging
            | ChargingState::AlmostFull
            | ChargingState::Full
            | ChargingState::SlowRecharge
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(pct: u8, state: ChargingState) -> BatteryStatus {
        BatteryStatus::new(pct, None, state).expect("valid battery status")
    }

    #[test]
    fn config_clamps_and_validates_threshold() {
        let low = BatteryAlertConfig::new(true, 1);
        assert_eq!(low.threshold_percent, 5);
        assert_eq!(low.rearm_percent(), 10);

        let high = BatteryAlertConfig::new(false, 95);
        assert_eq!(high.threshold_percent, 50);
        assert_eq!(high.rearm_percent(), 55);
        assert!(!high.enabled);

        assert!(BatteryAlertConfig::default().validate().is_ok());
        assert!(BatteryAlertConfig {
            enabled: true,
            threshold_percent: 4,
        }
        .validate()
        .is_err());
        assert!(BatteryAlertConfig {
            enabled: true,
            threshold_percent: 51,
        }
        .validate()
        .is_err());
    }

    #[test]
    fn tracker_fires_once_suppresses_duplicates_ignores_charging_and_rearms() {
        let cfg = BatteryAlertConfig::new(true, 15);
        let mut tracker = BatteryAlertTracker::new();

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(25, ChargingState::Discharging),
                &cfg
            ),
            None
        );

        let first = tracker
            .evaluate(
                "mouse-1",
                "G PRO X",
                status(15, ChargingState::Discharging),
                &cfg,
            )
            .expect("must alert at threshold");
        assert_eq!(first.device_id, "mouse-1");
        assert_eq!(first.device_name, "G PRO X");
        assert_eq!(first.percentage, 15);
        assert_eq!(first.threshold_percent, 15);
        assert!(tracker.is_alerted("mouse-1"));

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(10, ChargingState::Discharging),
                &cfg
            ),
            None
        );

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(19, ChargingState::Discharging),
                &cfg
            ),
            None
        );
        assert!(tracker.is_alerted("mouse-1"));

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(20, ChargingState::Discharging),
                &cfg
            ),
            None
        );
        assert!(!tracker.is_alerted("mouse-1"));

        let second = tracker
            .evaluate(
                "mouse-1",
                "G PRO X",
                status(12, ChargingState::Discharging),
                &cfg,
            )
            .expect("must alert again after rearm");
        assert_eq!(second.percentage, 12);

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(10, ChargingState::Charging),
                &cfg
            ),
            None
        );
        assert!(!tracker.is_alerted("mouse-1"));

        assert_eq!(
            tracker.evaluate(
                "kb-1",
                "G915 X TKL",
                status(5, ChargingState::Charging),
                &cfg
            ),
            None
        );
        assert_eq!(
            tracker.evaluate("kb-1", "G915 X TKL", status(5, ChargingState::Error), &cfg),
            None
        );

        let disabled = BatteryAlertConfig::new(false, 15);
        assert_eq!(
            tracker.evaluate(
                "kb-1",
                "G915 X TKL",
                status(5, ChargingState::Discharging),
                &disabled
            ),
            None
        );
        assert!(!tracker.is_alerted("kb-1"));

        assert!(tracker
            .evaluate(
                "kb-1",
                "G915 X TKL",
                status(5, ChargingState::Discharging),
                &cfg
            )
            .is_some());
    }

    #[test]
    fn error_state_does_not_rearm_already_alerted_device() {
        let cfg = BatteryAlertConfig::new(true, 15);
        let mut tracker = BatteryAlertTracker::new();

        assert!(tracker
            .evaluate(
                "mouse-1",
                "G PRO X",
                status(10, ChargingState::Discharging),
                &cfg
            )
            .is_some());
        assert!(tracker.is_alerted("mouse-1"));

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(100, ChargingState::Error),
                &cfg
            ),
            None
        );
        assert!(tracker.is_alerted("mouse-1"));

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(10, ChargingState::Discharging),
                &cfg
            ),
            None
        );
    }

    #[test]
    fn tracker_isolates_simultaneous_devices() {
        let cfg = BatteryAlertConfig::new(true, 15);
        let mut tracker = BatteryAlertTracker::new();

        assert!(tracker
            .evaluate(
                "mouse-1",
                "G PRO X",
                status(12, ChargingState::Discharging),
                &cfg
            )
            .is_some());
        assert!(tracker
            .evaluate(
                "kb-1",
                "G915 X TKL",
                status(14, ChargingState::Discharging),
                &cfg
            )
            .is_some());
        assert!(tracker.is_alerted("mouse-1"));
        assert!(tracker.is_alerted("kb-1"));

        assert_eq!(
            tracker.evaluate(
                "kb-1",
                "G915 X TKL",
                status(25, ChargingState::Discharging),
                &cfg
            ),
            None
        );
        assert!(tracker.is_alerted("mouse-1"));
        assert!(!tracker.is_alerted("kb-1"));

        assert_eq!(
            tracker.evaluate(
                "mouse-1",
                "G PRO X",
                status(10, ChargingState::Discharging),
                &cfg
            ),
            None
        );
        let re_alert = tracker
            .evaluate(
                "kb-1",
                "G915 X TKL",
                status(10, ChargingState::Discharging),
                &cfg,
            )
            .expect("kb-1 must re-alert independently");
        assert_eq!(re_alert.device_id, "kb-1");
        assert_eq!(re_alert.percentage, 10);
    }
}
