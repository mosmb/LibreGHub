//! Isolated native Windows desktop shell for LibreGHub.
//!
//! All Win32 FFI `unsafe` code is confined strictly to `win32_gui.rs` (`#[cfg(windows)]`).

pub mod platform;
pub mod tray_badge;
pub mod types;
#[cfg(windows)]
mod win32_gui;

pub use platform::{
    pick_open_file, query_process_memory_mb, query_reduced_motion, query_start_with_windows,
    run_shell, set_start_with_windows,
};
pub use types::{
    FrameBuffer, HostMetrics, RenderedFrame, ShellAction, ShellCallbacks, ShellColor, ShellConfig,
    ShellEvent, ShellRect, TextAlign, TextDrawCmd, TrayBadgeState, WindowKind,
};
