//! Composition root library exposing the LibreGHub Workbench UI engine, CLI engine, and controller.

pub(crate) mod backup_scope;
pub mod bug_report;
pub mod cli;
pub mod daemon;
pub mod host_engine;
pub mod selftest;
pub mod update_check;
pub mod workbench;

pub use bug_report::{
    collect_bug_report_from_session, collect_live_bug_report, collect_mock_bug_report,
    format_bug_report_json, format_bug_report_markdown, host_redaction_secrets,
    write_bug_report_atomic,
};
pub use cli::{execute_cli, parse_args, run_check_update_with, run_cli_args, CliOutput};
pub use daemon::{
    clamp_poll_ms, install_linux_systemd_daemon_unit, resolve_systemd_unit_path,
    ControllerDaemonHost, DaemonHost, DaemonRunner, DaemonTickReport, SoftwareProfileAutoSwitcher,
    BATTERY_POLL_INTERVAL_MS, DEFAULT_DAEMON_POLL_MS, HOTPLUG_DEBOUNCE_MS, MAX_DAEMON_POLL_MS,
    MIN_DAEMON_POLL_MS,
};
pub use host_engine::{
    apply_auto_switch_rule_to_session, apply_software_profile_to_session, AppliedProfileSummary,
    AudioVisualizer, ButtonDispatcher, DispatchEvent, FrameRateLimiter, MacroScheduler,
    MultiDeviceFrame, MultiDeviceSyncAnimator, ScheduledMacroEvent, ScreenSampler, SyncPattern,
    GKEY_VIRTUAL_CID_BASE, MIN_FRAME_INTERVAL_MS,
};
pub use selftest::{run_wire_self_test, SelfTestReport, SelfTestScenarioResult};
pub use update_check::{
    current_package_version, parse_github_release_response, CurlUpdateChecker, MockUpdateChecker,
    UpdateChecker, GITHUB_LATEST_RELEASE_API_URL, MAX_UPDATE_RESPONSE_BYTES,
    UPDATE_CHECK_TIMEOUT_SECS,
};
pub use workbench::{render_all_previews, WorkbenchController, PREVIEW_FILES};
