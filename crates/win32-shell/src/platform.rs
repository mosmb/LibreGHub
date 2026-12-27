//! Safe cross-platform entrypoints delegating to Win32, macOS AppKit, or Linux X11 backends.

use crate::types::{ShellCallbacks, ShellConfig};

/// Runs the native desktop window and tray/menu-bar event loop until exit.
pub fn run_shell(config: ShellConfig, callbacks: &mut dyn ShellCallbacks) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win32_gui::run_win32_shell(config, callbacks)
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos_cocoa::run_macos_shell(config, callbacks)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux_x11::run_linux_x11_shell(config, callbacks)
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = (config, callbacks);
        Err(
            "Native desktop shell is unavailable on this platform. Use --render-preview <dir>."
                .to_string(),
        )
    }
}

/// Opens a native file dialog filtered for Logitech G HUB `settings.db` or JSON exports.
#[must_use]
pub fn pick_open_file(title: &str) -> Option<String> {
    #[cfg(windows)]
    {
        crate::win32_gui::open_settings_db_dialog(0, title)
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos_cocoa::pick_macos_open_file(title)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux_x11::pick_linux_open_file(title)
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = title;
        None
    }
}

/// Queries the current process working-set / resident memory in MiB when supported by the OS.
#[must_use]
pub fn query_process_memory_mb() -> Option<f32> {
    #[cfg(windows)]
    {
        crate::win32_gui::query_working_set_mb()
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos_cocoa::query_macos_memory_mb()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux_x11::query_linux_memory_mb()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

/// Queries whether the OS requests reduced client-area animations.
#[must_use]
pub fn query_reduced_motion() -> bool {
    #[cfg(windows)]
    {
        crate::win32_gui::is_reduced_motion_enabled()
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos_cocoa::query_macos_reduced_motion()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux_x11::query_linux_reduced_motion()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

/// Queries whether LibreGHub is configured to launch automatically at user sign-in.
#[must_use]
pub fn query_start_at_login() -> bool {
    #[cfg(windows)]
    {
        crate::win32_gui::query_start_with_windows()
    }
    #[cfg(target_os = "macos")]
    {
        crate::login_startup::query_macos_login_startup()
    }
    #[cfg(target_os = "linux")]
    {
        crate::login_startup::query_linux_login_startup()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

/// Enables or disables automatic minimized launch at user sign-in.
pub fn set_start_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win32_gui::set_start_with_windows(enabled)
    }
    #[cfg(target_os = "macos")]
    {
        crate::login_startup::set_macos_login_startup(enabled)
    }
    #[cfg(target_os = "linux")]
    {
        crate::login_startup::set_linux_login_startup(enabled)
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = enabled;
        Err("Launch at login is unavailable on this platform.".to_string())
    }
}

/// Queries whether LibreGHub is configured to launch automatically at sign-in.
///
/// Backwards-compatible alias forwarding to [`query_start_at_login`].
#[must_use]
pub fn query_start_with_windows() -> bool {
    query_start_at_login()
}

/// Enables or disables automatic minimized launch at sign-in.
///
/// Backwards-compatible alias forwarding to [`set_start_at_login`].
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    set_start_at_login(enabled)
}
