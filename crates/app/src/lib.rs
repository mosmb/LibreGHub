//! Composition root library exposing the LibreGHub Workbench UI engine, CLI engine, and controller.

pub(crate) mod backup_scope;
pub mod cli;
pub mod daemon;
pub mod selftest;
pub mod workbench;

pub use cli::{execute_cli, parse_args, run_cli_args, CliOutput};
pub use daemon::{
    clamp_poll_ms, install_linux_systemd_daemon_unit, resolve_systemd_unit_path,
    ControllerDaemonHost, DaemonHost, DaemonRunner, DaemonTickReport, BATTERY_POLL_INTERVAL_MS,
    DEFAULT_DAEMON_POLL_MS, HOTPLUG_DEBOUNCE_MS, MAX_DAEMON_POLL_MS, MIN_DAEMON_POLL_MS,
};
pub use selftest::{run_wire_self_test, SelfTestReport, SelfTestScenarioResult};
pub use workbench::{render_all_previews, WorkbenchController, PREVIEW_FILES};
