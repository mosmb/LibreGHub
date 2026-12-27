//! Isolated zero-dependency native desktop shell for LibreGHub (Windows, macOS, Linux).
//!
//! All `unsafe` FFI code is confined strictly to `win32_gui.rs` (`#[cfg(windows)]`) and
//! `macos_cocoa.rs` (`#[cfg(target_os = "macos")]`). `linux_x11.rs`, `text_raster.rs`,
//! `login_startup.rs`, and `platform.rs` remain 100% safe Rust.

pub mod linux_x11;
pub mod login_startup;
#[cfg(target_os = "macos")]
mod macos_cocoa;
pub mod platform;
pub mod text_raster;
pub mod tray_badge;
pub mod types;
#[cfg(windows)]
mod win32_gui;

pub use platform::{
    pick_open_file, query_foreground_process_name, query_process_memory_mb, query_reduced_motion,
    query_start_at_login, query_start_with_windows, query_usb_topology_signature, run_shell,
    send_desktop_notification, set_start_at_login, set_start_with_windows,
};
pub use types::{
    FrameBuffer, HostMetrics, RenderedFrame, ShellAction, ShellCallbacks, ShellColor, ShellConfig,
    ShellEvent, ShellRect, TextAlign, TextDrawCmd, TrayBadgeState, WindowKind,
};
