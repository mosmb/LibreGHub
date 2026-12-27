//! Production and mock [`DaemonHost`] adapter backed by [`WorkbenchController`].

use std::time::Instant;

use domain::{BatteryAlertConfig, BatteryStatus};
use win32_shell::{
    query_foreground_process_name, query_usb_topology_signature, send_desktop_notification,
};

use crate::daemon::DaemonHost;
use crate::workbench::WorkbenchController;

/// [`DaemonHost`] wrapping a [`WorkbenchController`] for live or mock headless execution.
pub struct ControllerDaemonHost {
    controller: WorkbenchController,
    start: Instant,
    is_mock: bool,
    recorded_notifications: Vec<(String, String)>,
}

impl ControllerDaemonHost {
    /// Creates a live daemon host connected to native OS HID, foreground, and notification APIs.
    #[must_use]
    pub fn new_live() -> Self {
        Self {
            controller: WorkbenchController::new_live(),
            start: Instant::now(),
            is_mock: false,
            recorded_notifications: Vec::new(),
        }
    }

    /// Creates a deterministic mock daemon host with zero host side effects or notifications.
    #[must_use]
    pub fn new_mock() -> Self {
        Self {
            controller: WorkbenchController::new_mock(),
            start: Instant::now(),
            is_mock: true,
            recorded_notifications: Vec::new(),
        }
    }

    /// Returns immutable access to the underlying [`WorkbenchController`].
    #[must_use]
    pub fn controller(&self) -> &WorkbenchController {
        &self.controller
    }

    /// Returns notifications recorded in mock mode.
    #[must_use]
    pub fn recorded_notifications(&self) -> &[(String, String)] {
        &self.recorded_notifications
    }
}

impl DaemonHost for ControllerDaemonHost {
    fn now_ms(&mut self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn foreground_process(&mut self) -> Option<String> {
        if self.is_mock {
            return None;
        }
        query_foreground_process_name()
    }

    fn usb_topology_signature(&mut self) -> Option<String> {
        if self.is_mock {
            return None;
        }
        query_usb_topology_signature()
    }

    fn rescan_devices(&mut self) {
        self.controller.rescan_for_hotplug();
    }

    fn evaluate_auto_switch(&mut self, foreground_app: Option<&str>) -> bool {
        self.controller.update_foreground_process(foreground_app)
    }

    fn poll_batteries(&mut self) -> Vec<(String, String, BatteryStatus)> {
        if !self.is_mock {
            let _ = self.controller.refresh_live_batteries();
        }
        self.controller.battery_readings()
    }

    fn battery_alert_config(&self) -> BatteryAlertConfig {
        self.controller.preferences.battery_alert
    }

    fn notify(&mut self, title: &str, body: &str) -> Result<(), String> {
        if self.is_mock {
            self.recorded_notifications
                .push((title.to_string(), body.to_string()));
            return Ok(());
        }
        send_desktop_notification(title, body)
    }
}
