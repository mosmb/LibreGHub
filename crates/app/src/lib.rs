//! Composition root library exposing the LibreGHub Workbench UI engine and controller.

pub mod selftest;
pub mod workbench;

pub use selftest::{run_wire_self_test, SelfTestReport, SelfTestScenarioResult};
pub use workbench::{render_all_previews, WorkbenchController, PREVIEW_FILES};
