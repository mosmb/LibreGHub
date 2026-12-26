//! Pure-Rust Workbench renderer, vector hardware schematics, hit-testing, and controller.

pub mod canvas;
pub mod controller;
pub mod layout;
pub mod png;
pub mod preview;
pub mod renderer;
pub mod schematics;
pub mod vector_font;

pub use controller::WorkbenchController;
pub use layout::{HitRegion, HitTarget, MouseZone};
pub use preview::{render_all_previews, PREVIEW_FILES};
