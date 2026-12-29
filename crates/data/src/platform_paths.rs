//! Cross-platform OS data directory resolution for LibreGHub persistence.

use std::ffi::OsStr;
use std::path::PathBuf;

/// Resolves the LibreGHub application data directory for the given OS and environment values.
#[must_use]
pub fn resolve_data_dir(
    os: &str,
    local_app_data: Option<&OsStr>,
    xdg_data_home: Option<&OsStr>,
    home: Option<&OsStr>,
) -> PathBuf {
    match os {
        "windows" => non_empty(local_app_data)
            .map(|dir| PathBuf::from(dir).join("LibreGHub"))
            .unwrap_or_else(|| PathBuf::from(".libreghub")),
        "macos" => non_empty(home)
            .map(|dir| {
                PathBuf::from(dir)
                    .join("Library")
                    .join("Application Support")
                    .join("LibreGHub")
            })
            .unwrap_or_else(|| PathBuf::from(".libreghub")),
        _ => non_empty(xdg_data_home)
            .map(|dir| PathBuf::from(dir).join("libreghub"))
            .or_else(|| {
                non_empty(home).map(|dir| {
                    PathBuf::from(dir)
                        .join(".local")
                        .join("share")
                        .join("libreghub")
                })
            })
            .unwrap_or_else(|| PathBuf::from(".libreghub")),
    }
}

/// Returns the default LibreGHub data directory for the current host OS.
#[must_use]
pub fn default_libreghub_data_dir() -> PathBuf {
    let local_app_data = std::env::var_os("LOCALAPPDATA");
    let xdg_data_home = std::env::var_os("XDG_DATA_HOME");
    let home = std::env::var_os("HOME");
    resolve_data_dir(
        std::env::consts::OS,
        local_app_data.as_deref(),
        xdg_data_home.as_deref(),
        home.as_deref(),
    )
}

/// Returns the default directory for pre-write onboard profile backups.
#[must_use]
pub fn default_backups_dir() -> PathBuf {
    default_libreghub_data_dir().join("backups")
}

/// Returns the default path for the app-aware auto-switch configuration JSON file.
#[must_use]
pub fn default_auto_switch_path() -> PathBuf {
    default_libreghub_data_dir().join("auto-switch.json")
}

/// Returns the default directory for exported portable JSON profiles.
#[must_use]
pub fn default_profiles_export_dir() -> PathBuf {
    default_libreghub_data_dir().join("profiles")
}

/// Returns the default path for saved custom per-key RGB themes (`per_key_themes.json`).
#[must_use]
pub fn default_per_key_themes_path() -> PathBuf {
    default_libreghub_data_dir().join("per_key_themes.json")
}

/// Returns the default path for user application preferences (`preferences.json`).
#[must_use]
pub fn default_preferences_path() -> PathBuf {
    default_libreghub_data_dir().join("preferences.json")
}

/// Returns the default path for unlimited local software profiles (`software_profiles.json`).
#[must_use]
pub fn default_software_profiles_path() -> PathBuf {
    default_libreghub_data_dir().join("software_profiles.json")
}

/// Returns the default directory for exported OS audio DSP bridge configurations.
#[must_use]
pub fn default_audio_bridge_dir() -> PathBuf {
    default_libreghub_data_dir().join("audio-bridge")
}

fn non_empty(value: Option<&OsStr>) -> Option<&OsStr> {
    value.filter(|v| !v.is_empty())
}
