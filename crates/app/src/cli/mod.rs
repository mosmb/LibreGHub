//! Scriptable CLI engine for `libreghub-cli` (zero external dependencies).

pub mod args;
pub mod backend;
pub mod runner;

pub use args::{
    help_text, parse_args, version_text, CliCommand, CliOptions, CliParseError, LodLevel,
    CLI_MAX_DPI, CLI_MAX_PROFILE_SLOT, CLI_MIN_DPI, CLI_MIN_PROFILE_SLOT, EXIT_OK, EXIT_RUNTIME,
    EXIT_USAGE,
};
pub use backend::{
    CliBackend, CliDeviceSnapshot, LiveCliBackend, MockCliBackend, SessionCliBackend,
};
pub use runner::{
    execute_cli, resolve_device_selector, run_check_update_with, run_cli_args, CliOutput,
};
