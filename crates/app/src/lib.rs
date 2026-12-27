//! Composition root library exposing the LibreGHub Workbench UI engine, CLI engine, and controller.

pub(crate) mod backup_scope;
pub mod cli;
pub mod selftest;
pub mod workbench;

pub use cli::{execute_cli, parse_args, run_cli_args, CliOutput};
pub use selftest::{run_wire_self_test, SelfTestReport, SelfTestScenarioResult};
pub use workbench::{render_all_previews, WorkbenchController, PREVIEW_FILES};
