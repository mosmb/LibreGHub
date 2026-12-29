//! Deterministic headless daemon state machine with injectable OS host hooks.

use std::fmt::Write as _;
use std::path::PathBuf;

use domain::{BatteryAlertConfig, BatteryAlertEvent, BatteryAlertTracker, BatteryStatus};
use win32_shell::login_startup::{render_linux_systemd_daemon_unit, SYSTEMD_DAEMON_UNIT_FILENAME};

/// Default headless daemon polling interval in milliseconds.
pub const DEFAULT_DAEMON_POLL_MS: u64 = 250;
/// Minimum allowed headless daemon polling interval in milliseconds.
pub const MIN_DAEMON_POLL_MS: u64 = 100;
/// Maximum allowed headless daemon polling interval in milliseconds.
pub const MAX_DAEMON_POLL_MS: u64 = 5_000;
/// Debounce window applied to USB HID topology signature changes before rescanning.
pub const HOTPLUG_DEBOUNCE_MS: u64 = 400;
/// Interval between periodic battery status polls in milliseconds.
pub const BATTERY_POLL_INTERVAL_MS: u64 = 60_000;

/// Clamps a requested polling interval into [`MIN_DAEMON_POLL_MS`]..=[`MAX_DAEMON_POLL_MS`].
#[must_use]
pub const fn clamp_poll_ms(raw: u64) -> u64 {
    if raw < MIN_DAEMON_POLL_MS {
        MIN_DAEMON_POLL_MS
    } else if raw > MAX_DAEMON_POLL_MS {
        MAX_DAEMON_POLL_MS
    } else {
        raw
    }
}

/// Summary of work performed during a single [`DaemonRunner::tick`] pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaemonTickReport {
    /// Foreground executable basename observed during this tick, if available.
    pub foreground_app: Option<String>,
    /// Whether foreground auto-switch updated any device configuration.
    pub auto_switch_applied: bool,
    /// Whether a debounced USB topology change triggered a device rescan.
    pub hotplug_rescan_triggered: bool,
    /// Number of battery-capable devices evaluated during this tick.
    pub devices_checked: usize,
    /// Deduplicated low-battery alert events emitted during this tick.
    pub alerts_emitted: Vec<BatteryAlertEvent>,
}

/// Injectable platform and controller boundary for [`DaemonRunner`].
pub trait DaemonHost {
    /// Returns a monotonic timestamp in milliseconds.
    fn now_ms(&mut self) -> u64;

    /// Returns the normalized lowercase basename of the foreground process, if accessible.
    fn foreground_process(&mut self) -> Option<String>;

    /// Returns a deterministic snapshot signature of attached Logitech USB HID interfaces.
    fn usb_topology_signature(&mut self) -> Option<String>;

    /// Rescans connected HID peripherals after a debounced hot-plug event.
    fn rescan_devices(&mut self);

    /// Evaluates per-app auto-switch rules against `foreground_app`.
    fn evaluate_auto_switch(&mut self, foreground_app: Option<&str>) -> bool;

    /// Evaluates extended software-profile auto-switch targets against `foreground_app`.
    fn evaluate_software_profile_switch(&mut self, _foreground_app: Option<&str>) -> bool {
        false
    }

    /// Polls live battery telemetry across all battery-capable devices.
    fn poll_batteries(&mut self) -> Vec<(String, String, BatteryStatus)>;

    /// Returns the active low-battery notification configuration.
    fn battery_alert_config(&self) -> BatteryAlertConfig;

    /// Dispatches a native desktop notification (or test sink in mock/test runs).
    fn notify(&mut self, title: &str, body: &str) -> Result<(), String>;
}

/// Stateful headless daemon coordinating hot-plug debounce, auto-switch, and battery alerts.
pub struct DaemonRunner<H: DaemonHost> {
    host: H,
    last_settled_topology: Option<String>,
    pending_topology: Option<(String, u64)>,
    last_battery_poll_ms: Option<u64>,
    force_battery_poll: bool,
    battery_tracker: BatteryAlertTracker,
    notify_body_buf: String,
}

impl<H: DaemonHost> DaemonRunner<H> {
    /// Creates a new headless daemon wrapping `host`.
    #[must_use]
    pub fn new(host: H) -> Self {
        Self {
            host,
            last_settled_topology: None,
            pending_topology: None,
            last_battery_poll_ms: None,
            force_battery_poll: false,
            battery_tracker: BatteryAlertTracker::new(),
            notify_body_buf: String::new(),
        }
    }

    /// Returns immutable access to the underlying [`DaemonHost`].
    #[must_use]
    pub fn host(&self) -> &H {
        &self.host
    }

    /// Returns mutable access to the underlying [`DaemonHost`].
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Returns immutable access to the internal [`BatteryAlertTracker`].
    #[must_use]
    pub fn battery_tracker(&self) -> &BatteryAlertTracker {
        &self.battery_tracker
    }

    /// Executes one deterministic daemon cycle with zero sleeps.
    pub fn tick(&mut self) -> DaemonTickReport {
        let now = self.host.now_ms();
        let mut report = DaemonTickReport::default();

        if let Some(sig) = self.host.usb_topology_signature() {
            if self.last_settled_topology.is_none() {
                self.last_settled_topology = Some(sig);
            } else if self.last_settled_topology.as_deref() == Some(sig.as_str()) {
                self.pending_topology = None;
            } else {
                let pending_matches = self
                    .pending_topology
                    .as_ref()
                    .is_some_and(|(pending_sig, _)| pending_sig == &sig);
                if pending_matches {
                    let debounced = self.pending_topology.as_ref().is_some_and(|(_, since_ms)| {
                        now.saturating_sub(*since_ms) >= HOTPLUG_DEBOUNCE_MS
                    });
                    if debounced {
                        self.last_settled_topology = Some(sig);
                        self.pending_topology = None;
                        self.host.rescan_devices();
                        report.hotplug_rescan_triggered = true;
                        self.force_battery_poll = true;
                    }
                } else {
                    self.pending_topology = Some((sig, now));
                }
            }
        }

        let foreground_app = self.host.foreground_process();
        let base_switched = self.host.evaluate_auto_switch(foreground_app.as_deref());
        let sw_switched = self
            .host
            .evaluate_software_profile_switch(foreground_app.as_deref());
        report.auto_switch_applied = base_switched || sw_switched;
        report.foreground_app = foreground_app;

        let battery_due = self.force_battery_poll
            || match self.last_battery_poll_ms {
                None => true,
                Some(last) => now.saturating_sub(last) >= BATTERY_POLL_INTERVAL_MS,
            };
        if battery_due {
            let readings = self.host.poll_batteries();
            let cfg = self.host.battery_alert_config();
            report.devices_checked = readings.len();
            self.last_battery_poll_ms = Some(now);
            self.force_battery_poll = false;
            for (device_id, device_name, status) in readings {
                if let Some(event) =
                    self.battery_tracker
                        .evaluate(&device_id, &device_name, status, &cfg)
                {
                    let title = "LibreGHub — Low Battery";
                    self.notify_body_buf.clear();
                    let _ = write!(
                        self.notify_body_buf,
                        "{} is at {}% battery.",
                        event.device_name, event.percentage
                    );
                    let _ = self.host.notify(title, &self.notify_body_buf);
                    report.alerts_emitted.push(event);
                }
            }
        }

        report
    }
}

/// Resolves `$XDG_CONFIG_HOME/systemd/user/libreghub.service` (or `$HOME/.config/...`).
#[must_use]
pub fn resolve_systemd_unit_path(
    xdg_config_home: Option<&str>,
    home_dir: Option<&str>,
) -> Option<PathBuf> {
    let base = xdg_config_home
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.starts_with('/'))
        .map(PathBuf::from)
        .or_else(|| {
            home_dir
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.starts_with('/'))
                .map(|home| PathBuf::from(home).join(".config"))
        })?;
    Some(
        base.join("systemd")
            .join("user")
            .join(SYSTEMD_DAEMON_UNIT_FILENAME),
    )
}

/// Renders and writes the Linux systemd user unit for `exe_path --daemon`.
pub fn install_linux_systemd_daemon_unit(exe_path: &str) -> Result<PathBuf, String> {
    let unit = render_linux_systemd_daemon_unit(exe_path)?;
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").ok();
    let path = resolve_systemd_unit_path(xdg.as_deref(), home.as_deref()).ok_or_else(|| {
        "Neither XDG_CONFIG_HOME nor HOME is set to an absolute path.".to_string()
    })?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid systemd unit path: {}", path.display()))?;
    std::fs::create_dir_all(parent).map_err(|err| {
        format!(
            "Failed to create systemd user dir {}: {err}",
            parent.display()
        )
    })?;
    let tmp = parent.join(format!(
        ".{SYSTEMD_DAEMON_UNIT_FILENAME}.tmp.{}",
        std::process::id()
    ));
    std::fs::write(&tmp, unit.as_bytes())
        .map_err(|err| format!("Failed to write temporary systemd unit: {err}"))?;
    std::fs::rename(&tmp, &path).map_err(|err| {
        let _ = std::fs::remove_file(&tmp);
        format!("Failed to install systemd unit {}: {err}", path.display())
    })?;
    Ok(path)
}
