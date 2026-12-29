//! Headless automation daemon runner for foreground auto-switch, hot-plug, and battery alerts.

pub mod host;
pub mod runner;
pub mod software_switch;

pub use host::ControllerDaemonHost;
pub use runner::{
    clamp_poll_ms, install_linux_systemd_daemon_unit, resolve_systemd_unit_path, DaemonHost,
    DaemonRunner, DaemonTickReport, BATTERY_POLL_INTERVAL_MS, DEFAULT_DAEMON_POLL_MS,
    HOTPLUG_DEBOUNCE_MS, MAX_DAEMON_POLL_MS, MIN_DAEMON_POLL_MS,
};
pub use software_switch::SoftwareProfileAutoSwitcher;
