//! Composition root library exposing the LibreGHub Workbench UI engine and controller.

pub mod workbench;

pub use workbench::{render_all_previews, WorkbenchController, PREVIEW_FILES};
