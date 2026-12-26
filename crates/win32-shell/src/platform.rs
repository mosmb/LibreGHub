//! Safe cross-platform entrypoints delegating to `win32_gui` on Windows.

use crate::types::{ShellCallbacks, ShellConfig};

/// Runs the native desktop window and System Tray event loop until exit.
///
/// Returns an error on non-Windows platforms where the Win32 GUI is unavailable.
pub fn run_shell(config: ShellConfig, callbacks: &mut dyn ShellCallbacks) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win32_gui::run_win32_shell(config, callbacks)
    }
    #[cfg(not(windows))]
    {
        let _ = (config, callbacks);
        Err("Native Win32 desktop shell is only available on Windows. Use --render-preview <dir> on macOS/Linux.".to_string())
    }
}

/// Opens a native file dialog filtered for Logitech G HUB `settings.db` or JSON exports.
#[must_use]
pub fn pick_open_file(title: &str) -> Option<String> {
    #[cfg(windows)]
    {
        crate::win32_gui::open_settings_db_dialog(0, title)
    }
    #[cfg(not(windows))]
    {
        let _ = title;
        None
    }
}

/// Queries the current process working-set memory in MiB when supported by the OS.
#[must_use]
pub fn query_process_memory_mb() -> Option<f32> {
    #[cfg(windows)]
    {
        crate::win32_gui::query_working_set_mb()
    }
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
    {
        false
    }
}
