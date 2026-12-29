//! Unit and integration tests for the headless daemon runner and systemd unit helpers.

use app::{
    clamp_poll_ms, resolve_systemd_unit_path, ControllerDaemonHost, DaemonHost, DaemonRunner,
    BATTERY_POLL_INTERVAL_MS, HOTPLUG_DEBOUNCE_MS, MAX_DAEMON_POLL_MS, MIN_DAEMON_POLL_MS,
};
use domain::{BatteryAlertConfig, BatteryStatus, ChargingState};

struct FakeHost {
    now_ms: u64,
    foreground: Option<String>,
    topology: Option<String>,
    rescans: usize,
    auto_switches: usize,
    battery_polls: usize,
    battery: Option<BatteryStatus>,
    alert_cfg: BatteryAlertConfig,
    notifications: Vec<(String, String)>,
}

impl DaemonHost for FakeHost {
    fn now_ms(&mut self) -> u64 {
        self.now_ms
    }

    fn foreground_process(&mut self) -> Option<String> {
        self.foreground.clone()
    }

    fn usb_topology_signature(&mut self) -> Option<String> {
        self.topology.clone()
    }

    fn rescan_devices(&mut self) {
        self.rescans += 1;
    }

    fn evaluate_auto_switch(&mut self, foreground_app: Option<&str>) -> bool {
        if foreground_app == Some("game.exe") {
            self.auto_switches += 1;
            return true;
        }
        false
    }

    fn poll_batteries(&mut self) -> Vec<(String, String, BatteryStatus)> {
        self.battery_polls += 1;
        match self.battery {
            Some(status) => vec![("mouse-1".to_string(), "G PRO X".to_string(), status)],
            None => Vec::new(),
        }
    }

    fn battery_alert_config(&self) -> BatteryAlertConfig {
        self.alert_cfg
    }

    fn notify(&mut self, title: &str, body: &str) -> Result<(), String> {
        self.notifications
            .push((title.to_string(), body.to_string()));
        Ok(())
    }
}

#[test]
fn clamp_poll_ms_enforces_safe_bounds() {
    assert_eq!(clamp_poll_ms(0), MIN_DAEMON_POLL_MS);
    assert_eq!(clamp_poll_ms(50), MIN_DAEMON_POLL_MS);
    assert_eq!(clamp_poll_ms(250), 250);
    assert_eq!(clamp_poll_ms(10_000), MAX_DAEMON_POLL_MS);
}

#[test]
fn resolve_systemd_unit_path_prefers_xdg_then_home() {
    assert_eq!(
        resolve_systemd_unit_path(Some("/xdg"), Some("/home/u")),
        Some(std::path::PathBuf::from(
            "/xdg/systemd/user/libreghub.service"
        ))
    );
    assert_eq!(
        resolve_systemd_unit_path(None, Some("/home/u")),
        Some(std::path::PathBuf::from(
            "/home/u/.config/systemd/user/libreghub.service"
        ))
    );
    assert_eq!(resolve_systemd_unit_path(Some("relative"), None), None);
}

#[test]
fn daemon_runner_debounces_hotplug_polls_battery_and_applies_hysteresis() {
    let host = FakeHost {
        now_ms: 0,
        foreground: Some("desktop".to_string()),
        topology: Some("sig-a".to_string()),
        rescans: 0,
        auto_switches: 0,
        battery_polls: 0,
        battery: Some(BatteryStatus::new(40, None, ChargingState::Discharging).unwrap()),
        alert_cfg: BatteryAlertConfig::new(true, 15),
        notifications: Vec::new(),
    };
    let mut runner = DaemonRunner::new(host);

    let r0 = runner.tick();
    assert!(!r0.hotplug_rescan_triggered);
    assert_eq!(r0.devices_checked, 1);
    assert_eq!(runner.host().battery_polls, 1);
    assert!(r0.alerts_emitted.is_empty());

    runner.host_mut().now_ms = 1_000;
    runner.host_mut().topology = Some("sig-b".to_string());
    assert!(!runner.tick().hotplug_rescan_triggered);
    assert_eq!(runner.host().rescans, 0);

    runner.host_mut().now_ms = 1_200;
    runner.host_mut().topology = Some("sig-c".to_string());
    assert!(!runner.tick().hotplug_rescan_triggered);
    assert_eq!(runner.host().rescans, 0);

    runner.host_mut().now_ms = 1_200 + HOTPLUG_DEBOUNCE_MS - 1;
    assert!(!runner.tick().hotplug_rescan_triggered);
    assert_eq!(runner.host().rescans, 0);

    runner.host_mut().now_ms = 1_200 + HOTPLUG_DEBOUNCE_MS;
    runner.host_mut().foreground = Some("game.exe".to_string());
    runner.host_mut().battery =
        Some(BatteryStatus::new(15, None, ChargingState::Discharging).unwrap());
    let r_settled = runner.tick();
    assert!(r_settled.hotplug_rescan_triggered);
    assert!(r_settled.auto_switch_applied);
    assert_eq!(runner.host().rescans, 1);
    assert_eq!(r_settled.alerts_emitted.len(), 1);
    assert_eq!(runner.host().notifications.len(), 1);

    runner.host_mut().now_ms += 1_000;
    runner.host_mut().battery =
        Some(BatteryStatus::new(10, None, ChargingState::Discharging).unwrap());
    let r_skip_poll = runner.tick();
    assert_eq!(r_skip_poll.devices_checked, 0);
    assert_eq!(runner.host().notifications.len(), 1);

    runner.host_mut().now_ms += BATTERY_POLL_INTERVAL_MS;
    let r_dup = runner.tick();
    assert_eq!(r_dup.devices_checked, 1);
    assert!(r_dup.alerts_emitted.is_empty());
    assert_eq!(runner.host().notifications.len(), 1);

    runner.host_mut().now_ms += BATTERY_POLL_INTERVAL_MS;
    runner.host_mut().battery =
        Some(BatteryStatus::new(20, None, ChargingState::Discharging).unwrap());
    let r_rearm = runner.tick();
    assert!(r_rearm.alerts_emitted.is_empty());
    assert!(!runner.battery_tracker().is_alerted("mouse-1"));

    runner.host_mut().now_ms += BATTERY_POLL_INTERVAL_MS;
    runner.host_mut().battery =
        Some(BatteryStatus::new(12, None, ChargingState::Discharging).unwrap());
    let r_again = runner.tick();
    assert_eq!(r_again.alerts_emitted.len(), 1);
    assert_eq!(runner.host().notifications.len(), 2);
}

#[test]
fn mock_controller_daemon_host_never_sends_os_notifications() {
    let mut runner = DaemonRunner::new(ControllerDaemonHost::new_mock());
    let report = runner.tick();
    assert_eq!(report.devices_checked, 3);
    assert!(report.alerts_emitted.is_empty());
    assert!(runner.host().recorded_notifications().is_empty());
}

struct ControllerHotplugHost {
    controller: app::workbench::WorkbenchController,
    now_ms: u64,
    foreground: Option<String>,
    topology: Option<String>,
}

impl DaemonHost for ControllerHotplugHost {
    fn now_ms(&mut self) -> u64 {
        self.now_ms
    }

    fn foreground_process(&mut self) -> Option<String> {
        self.foreground.clone()
    }

    fn usb_topology_signature(&mut self) -> Option<String> {
        self.topology.clone()
    }

    fn rescan_devices(&mut self) {
        let prev = self.controller.selected_device_id.clone();
        self.controller.reconcile_after_hotplug(prev.as_deref());
    }

    fn evaluate_auto_switch(&mut self, foreground_app: Option<&str>) -> bool {
        self.controller.update_foreground_process(foreground_app)
    }

    fn poll_batteries(&mut self) -> Vec<(String, String, BatteryStatus)> {
        self.controller.battery_readings()
    }

    fn battery_alert_config(&self) -> BatteryAlertConfig {
        self.controller.preferences.battery_alert
    }

    fn notify(&mut self, _title: &str, _body: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn hotplug_tick_reports_auto_switch_applied_for_active_foreground_app() {
    let host = ControllerHotplugHost {
        controller: app::workbench::WorkbenchController::new_mock(),
        now_ms: 0,
        foreground: Some("cs2.exe".to_string()),
        topology: Some("sig-initial".to_string()),
    };
    let mut runner = DaemonRunner::new(host);

    let first = runner.tick();
    assert!(first.auto_switch_applied);
    assert!(!first.hotplug_rescan_triggered);

    runner.host_mut().now_ms = 500;
    let steady = runner.tick();
    assert!(!steady.auto_switch_applied);

    runner.host_mut().now_ms = 1_000;
    runner.host_mut().topology = Some("sig-hotplug".to_string());
    assert!(!runner.tick().hotplug_rescan_triggered);

    runner.host_mut().now_ms = 1_000 + HOTPLUG_DEBOUNCE_MS;
    let hotplug = runner.tick();
    assert!(hotplug.hotplug_rescan_triggered);
    assert!(hotplug.auto_switch_applied);
}

#[test]
fn daemon_runner_reuses_notification_buffer_without_stale_text() {
    let host = FakeHost {
        now_ms: 0,
        foreground: None,
        topology: Some("sig-a".to_string()),
        rescans: 0,
        auto_switches: 0,
        battery_polls: 0,
        battery: Some(BatteryStatus::new(10, None, ChargingState::Discharging).unwrap()),
        alert_cfg: BatteryAlertConfig::new(true, 15),
        notifications: Vec::new(),
    };
    let mut runner = DaemonRunner::new(host);
    let r1 = runner.tick();
    assert_eq!(r1.alerts_emitted.len(), 1);
    assert_eq!(
        runner.host().notifications[0].1,
        "G PRO X is at 10% battery."
    );

    runner.host_mut().now_ms += BATTERY_POLL_INTERVAL_MS;
    runner.host_mut().battery =
        Some(BatteryStatus::new(30, None, ChargingState::Discharging).unwrap());
    let _ = runner.tick();

    runner.host_mut().now_ms += BATTERY_POLL_INTERVAL_MS;
    runner.host_mut().battery =
        Some(BatteryStatus::new(5, None, ChargingState::Discharging).unwrap());
    let r2 = runner.tick();
    assert_eq!(r2.alerts_emitted.len(), 1);
    assert_eq!(
        runner.host().notifications[1].1,
        "G PRO X is at 5% battery."
    );
}
