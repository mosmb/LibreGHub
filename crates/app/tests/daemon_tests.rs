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

struct SoftwareSwitchHost {
    switcher: app::SoftwareProfileAutoSwitcher,
    sessions: Vec<(String, hidpp::DeviceSession<hidpp::MockTransport>)>,
    foreground: Option<String>,
    now_ms: u64,
}

impl DaemonHost for SoftwareSwitchHost {
    fn now_ms(&mut self) -> u64 {
        self.now_ms
    }

    fn foreground_process(&mut self) -> Option<String> {
        self.foreground.clone()
    }

    fn usb_topology_signature(&mut self) -> Option<String> {
        None
    }

    fn rescan_devices(&mut self) {}

    fn evaluate_auto_switch(&mut self, _foreground_app: Option<&str>) -> bool {
        false
    }

    fn evaluate_software_profile_switch(&mut self, foreground_app: Option<&str>) -> bool {
        self.switcher
            .evaluate_and_apply(foreground_app, &mut self.sessions)
            .is_ok_and(|reports| reports.iter().any(|(_, s)| s.any_applied()))
    }

    fn poll_batteries(&mut self) -> Vec<(String, String, BatteryStatus)> {
        Vec::new()
    }

    fn battery_alert_config(&self) -> BatteryAlertConfig {
        BatteryAlertConfig::new(false, 15)
    }

    fn notify(&mut self, _title: &str, _body: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn daemon_runner_multi_device_software_switch_restores_all_and_skips_read_only() {
    use domain::{
        AppProfileRule, AutoSwitchConfig, ExtendedLightingEffect, HeadsetEqPreset, SoftwareProfile,
        WaveDirection, ZoneLightingConfig,
    };
    use hidpp::{DeviceSession, MockTransport};

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().unwrap();
    let mut hs = DeviceSession::new(MockTransport::g_pro_x_headset());
    hs.discover().unwrap();

    let mut fps_mouse = SoftwareProfile::new("fps-m", "g-pro-x-lightspeed", "FPS Mouse").unwrap();
    fps_mouse.angle_snapping = Some(true);
    let mut desk_mouse =
        SoftwareProfile::new("desk-m", "g-pro-x-lightspeed", "Desk Mouse").unwrap();
    desk_mouse.is_persistent_default = true;
    desk_mouse.angle_snapping = Some(false);

    let mut fps_kb = SoftwareProfile::new("fps-kb", "g915-x-lightspeed-tkl", "FPS KB").unwrap();
    fps_kb.lighting_zones = vec![ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed_ms: 1200,
        },
        90,
        None,
    )
    .unwrap()];
    let mut desk_kb = SoftwareProfile::new("desk-kb", "g915-x-lightspeed-tkl", "Desk KB").unwrap();
    desk_kb.is_persistent_default = true;
    desk_kb.lighting_zones = vec![ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::RightToLeft,
            speed_ms: 2000,
        },
        50,
        None,
    )
    .unwrap()];

    let mut config = AutoSwitchConfig {
        enabled: true,
        restore_default_on_exit: true,
        rules: Vec::new(),
    };
    config
        .upsert_rule(
            AppProfileRule::for_software_profile(
                "cs2-mouse",
                "cs2.exe",
                "CS2 Mouse",
                "g-pro-x-lightspeed",
                "fps-m",
                true,
            )
            .unwrap(),
        )
        .unwrap();
    config
        .upsert_rule(
            AppProfileRule::for_software_profile(
                "cs2-kb",
                "cs2.exe",
                "CS2 KB",
                "g915-x-lightspeed-tkl",
                "fps-kb",
                true,
            )
            .unwrap(),
        )
        .unwrap();
    let mut hs_rule = AppProfileRule::for_software_profile(
        "cs2-hs",
        "cs2.exe",
        "CS2 HS",
        "g-pro-x-headset",
        "unused",
        true,
    )
    .unwrap();
    hs_rule.target_software_profile_id = None;
    hs_rule.target_eq_preset = Some(HeadsetEqPreset::FpsFootsteps);
    config.upsert_rule(hs_rule).unwrap();

    let host = SoftwareSwitchHost {
        switcher: app::SoftwareProfileAutoSwitcher::new(
            config,
            vec![fps_mouse, desk_mouse, fps_kb, desk_kb],
            Vec::new(),
        ),
        sessions: vec![
            ("g-pro-x-lightspeed".into(), mouse),
            ("g915-x-lightspeed-tkl".into(), kb),
            ("g-pro-x-headset".into(), hs),
        ],
        foreground: Some("cs2.exe".into()),
        now_ms: 0,
    };
    let mut runner = DaemonRunner::new(host);

    let entered = runner.tick();
    assert!(entered.auto_switch_applied);
    assert!(runner.host_mut().sessions[0]
        .1
        .read_angle_snapping()
        .unwrap());
    assert!(runner.host().sessions[1]
        .1
        .transport()
        .state()
        .lighting
        .contains_key(&0));
    let hs_eq = runner.host().sessions[2]
        .1
        .transport()
        .state()
        .headset_eq
        .as_ref()
        .unwrap();
    assert_eq!(
        hs_eq.gains_db,
        HeadsetEqPreset::FpsFootsteps.gains_for(&hs_eq.info)
    );

    runner.host_mut().now_ms = 500;
    let steady = runner.tick();
    assert!(!steady.auto_switch_applied);

    runner.host_mut().now_ms = 1_000;
    runner.host_mut().foreground = Some("notepad.exe".into());
    let exited = runner.tick();
    assert!(exited.auto_switch_applied);
    assert!(!runner.host_mut().sessions[0]
        .1
        .read_angle_snapping()
        .unwrap());

    let mut ro_mock = MockTransport::g_pro_x_lightspeed();
    ro_mock.state_mut().info.read_only_reason = Some("locked".into());
    let mut ro_session = DeviceSession::new(ro_mock);
    ro_session.discover().unwrap();
    ro_session.transport_mut().clear_recorded_requests();

    let mut ro_cfg = AutoSwitchConfig {
        enabled: true,
        restore_default_on_exit: true,
        rules: Vec::new(),
    };
    ro_cfg
        .upsert_rule(
            AppProfileRule::for_software_profile(
                "ro-rule",
                "cs2.exe",
                "RO",
                "g-pro-x-lightspeed",
                "fps-ro",
                true,
            )
            .unwrap(),
        )
        .unwrap();
    let mut ro_prof = SoftwareProfile::new("fps-ro", "g-pro-x-lightspeed", "FPS RO").unwrap();
    ro_prof.angle_snapping = Some(true);

    let mut ro_runner = DaemonRunner::new(SoftwareSwitchHost {
        switcher: app::SoftwareProfileAutoSwitcher::new(ro_cfg, vec![ro_prof], Vec::new()),
        sessions: vec![("g-pro-x-lightspeed".into(), ro_session)],
        foreground: Some("cs2.exe".into()),
        now_ms: 0,
    });
    let ro_tick = ro_runner.tick();
    assert!(!ro_tick.auto_switch_applied);
    assert!(ro_runner.host().sessions[0]
        .1
        .transport()
        .recorded_requests()
        .is_empty());
}
