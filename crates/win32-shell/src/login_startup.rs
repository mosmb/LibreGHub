//! Cross-platform launch-at-login configuration generators, validators, and file helpers.
//!
//! Pure-Rust XML plist (macOS LaunchAgent) and XDG `.desktop` (Linux autostart) builders
//! are compiled and unit-tested on all operating systems. All operations are 100% safe Rust.

use std::path::{Path, PathBuf};

/// macOS `LaunchAgents` bundle label for LibreGHub.
pub const LAUNCH_AGENT_LABEL: &str = "io.libreghub.app";

/// macOS `LaunchAgents` bundle label for LibreGHub headless daemon mode.
pub const LAUNCH_AGENT_DAEMON_LABEL: &str = "io.libreghub.daemon";

/// macOS `LaunchAgents` filename.
pub const LAUNCH_AGENT_FILENAME: &str = "io.libreghub.app.plist";

/// macOS `LaunchAgents` filename for headless daemon mode.
pub const LAUNCH_AGENT_DAEMON_FILENAME: &str = "io.libreghub.daemon.plist";

/// Linux XDG autostart desktop entry filename.
pub const XDG_AUTOSTART_FILENAME: &str = "libreghub.desktop";

/// Linux systemd user unit filename for headless daemon mode.
pub const SYSTEMD_DAEMON_UNIT_FILENAME: &str = "libreghub.service";

/// Returns `~/Library/LaunchAgents/io.libreghub.app.plist` given the user's home directory.
#[must_use]
pub fn launch_agent_plist_path(home_dir: &Path) -> PathBuf {
    home_dir
        .join("Library")
        .join("LaunchAgents")
        .join(LAUNCH_AGENT_FILENAME)
}

/// Escapes special XML characters for safe embedding inside plist `<string>` values.
#[must_use]
pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// Generates a macOS `LaunchAgent` plist launching `exe_path` with `--minimized` at login.
///
/// Rejects empty, relative, or control-character-containing paths.
pub fn render_launch_agent_plist(exe_path: &str) -> Result<String, String> {
    render_plist_with_arg(
        LAUNCH_AGENT_LABEL,
        exe_path,
        "--minimized",
        "Interactive",
        false,
    )
}

/// Generates a macOS `LaunchAgent` plist launching `exe_path` in headless `--daemon` mode.
///
/// Rejects empty, relative, or control-character-containing paths.
pub fn render_macos_daemon_launch_agent_plist(exe_path: &str) -> Result<String, String> {
    render_plist_with_arg(
        LAUNCH_AGENT_DAEMON_LABEL,
        exe_path,
        "--daemon",
        "Background",
        true,
    )
}

fn render_plist_with_arg(
    label: &str,
    exe_path: &str,
    arg: &str,
    process_type: &str,
    keep_alive: bool,
) -> Result<String, String> {
    let trimmed = validate_unix_abs_exe_path(exe_path)?;
    let escaped = xml_escape(trimmed);
    let keep_alive_block = if keep_alive {
        "    <key>KeepAlive</key>\n    <true/>\n"
    } else {
        ""
    };
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{escaped}</string>
        <string>{arg}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
{keep_alive_block}    <key>ProcessType</key>
    <string>{process_type}</string>
</dict>
</plist>
"#
    ))
}

/// Generates a Linux systemd user service unit launching `exe_path --daemon`.
///
/// Rejects empty, relative, or control-character-containing paths.
pub fn render_linux_systemd_daemon_unit(exe_path: &str) -> Result<String, String> {
    let trimmed = validate_unix_abs_exe_path(exe_path)?;
    let exec_bin = escape_systemd_exec_arg(trimmed)?;
    Ok(format!(
        "[Unit]\n\
Description=LibreGHub headless daemon\n\
After=default.target\n\
\n\
[Service]\n\
Type=simple\n\
ExecStart={exec_bin} --daemon\n\
Restart=on-failure\n\
RestartSec=3\n\
\n\
[Install]\n\
WantedBy=default.target\n"
    ))
}

fn escape_systemd_exec_arg(arg: &str) -> Result<String, String> {
    if arg.is_empty() {
        return Err("systemd ExecStart argument must not be empty.".to_string());
    }
    if arg.chars().any(char::is_control) {
        return Err("systemd ExecStart argument contains control characters.".to_string());
    }
    let needs_quote = arg
        .chars()
        .any(|c| matches!(c, ' ' | '\t' | '"' | '\'' | '\\' | ';' | '$' | '*'));
    let mut out = String::with_capacity(arg.len() + 2);
    if needs_quote {
        out.push('"');
    }
    for ch in arg.chars() {
        match ch {
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            '\\' if needs_quote => out.push_str("\\\\"),
            '"' if needs_quote => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    if needs_quote {
        out.push('"');
    }
    Ok(out)
}

/// Checks whether a LaunchAgent plist file enables LibreGHub at login.
#[must_use]
pub fn is_valid_launch_agent_plist(contents: &str) -> bool {
    let has_label = contents.contains("<key>Label</key>")
        && contents.contains(&format!("<string>{LAUNCH_AGENT_LABEL}</string>"));
    let has_program_args = contents.contains("<key>ProgramArguments</key>")
        && contents.contains("<array>")
        && contents.contains("</array>");
    let run_at_load_true = contents
        .split("<key>RunAtLoad</key>")
        .nth(1)
        .is_some_and(|rest| {
            let trimmed = rest.trim_start();
            trimmed.starts_with("<true/>") || trimmed.starts_with("<true />")
        });
    let disabled_true = contents
        .split("<key>Disabled</key>")
        .nth(1)
        .is_some_and(|rest| {
            let trimmed = rest.trim_start();
            trimmed.starts_with("<true/>") || trimmed.starts_with("<true />")
        });

    contents.contains("<plist")
        && has_label
        && has_program_args
        && run_at_load_true
        && !disabled_true
}

/// Resolves `$XDG_CONFIG_HOME/autostart/libreghub.desktop`, falling back to
/// `$HOME/.config/autostart/libreghub.desktop` per the XDG Base Directory Specification.
#[must_use]
pub fn xdg_autostart_desktop_path(
    xdg_config_home: Option<&str>,
    home_dir: Option<&str>,
) -> Option<PathBuf> {
    let base = xdg_config_home
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.starts_with('/'))
        .map(PathBuf::from)
        .or_else(|| {
            home_dir
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.starts_with('/'))
                .map(|home| PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("autostart").join(XDG_AUTOSTART_FILENAME))
}

/// Escapes a single argument for the `Exec=` field of a freedesktop `.desktop` file.
pub fn escape_desktop_exec_arg(arg: &str) -> Result<String, String> {
    if arg.is_empty() {
        return Err("Desktop entry Exec argument must not be empty.".to_string());
    }
    if arg.chars().any(char::is_control) {
        return Err("Desktop entry Exec argument contains control characters.".to_string());
    }
    let mut out = String::with_capacity(arg.len() + 2);
    let needs_quote = arg.chars().any(|c| {
        matches!(
            c,
            ' ' | '\t'
                | '"'
                | '\''
                | '\\'
                | '>'
                | '<'
                | '~'
                | '|'
                | '&'
                | ';'
                | '$'
                | '*'
                | '?'
                | '#'
                | '('
                | ')'
                | '`'
        )
    });
    if needs_quote {
        out.push('"');
    }
    for ch in arg.chars() {
        match ch {
            '%' => out.push_str("%%"),
            '\\' if needs_quote => out.push_str("\\\\\\\\"),
            '"' | '`' | '$' if needs_quote => {
                out.push_str("\\\\");
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    if needs_quote {
        out.push('"');
    }
    Ok(out)
}

/// Generates a freedesktop XDG autostart `.desktop` entry launching `exe_path --minimized`.
///
/// Rejects empty, relative, or control-character-containing paths.
pub fn render_desktop_entry(exe_path: &str) -> Result<String, String> {
    let trimmed = validate_unix_abs_exe_path(exe_path)?;
    let exec_bin = escape_desktop_exec_arg(trimmed)?;
    Ok(format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.0\n\
Name=LibreGHub\n\
Comment=Native Logitech G peripheral controller\n\
Exec={exec_bin} --minimized\n\
Terminal=false\n\
Categories=Utility;HardwareSettings;\n\
X-GNOME-Autostart-enabled=true\n\
StartupNotify=false\n"
    ))
}

/// Checks whether a `.desktop` autostart entry enables LibreGHub at login.
#[must_use]
pub fn is_valid_desktop_entry(contents: &str) -> bool {
    let mut in_desktop_entry = false;
    let mut has_type_app = false;
    let mut has_exec = false;
    let mut hidden = false;
    let mut gnome_disabled = false;

    for raw in contents.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "Type" => has_type_app = val == "Application",
                "Exec" => has_exec = !val.is_empty(),
                "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
                "X-GNOME-Autostart-enabled" => gnome_disabled = val.eq_ignore_ascii_case("false"),
                _ => {}
            }
        }
    }

    has_type_app && has_exec && !hidden && !gnome_disabled
}

fn validate_unix_abs_exe_path(exe_path: &str) -> Result<&str, String> {
    let trimmed = exe_path.trim();
    if trimmed.is_empty() {
        return Err("Executable path must not be empty.".to_string());
    }
    if !trimmed.starts_with('/') {
        return Err("Executable path must be absolute.".to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Executable path contains forbidden control characters.".to_string());
    }
    if trimmed.ends_with('/') {
        return Err("Executable path must point to a file, not a directory.".to_string());
    }
    Ok(trimmed)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn write_file_atomic(path: &Path, contents: &str) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| {
        format!(
            "Startup file path has no parent directory: {}",
            path.display()
        )
    })?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    let tmp = parent.join(format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("startup"),
        std::process::id()
    ));
    std::fs::write(&tmp, contents.as_bytes()).map_err(|e| {
        format!(
            "Failed to write temporary startup file {}: {e}",
            tmp.display()
        )
    })?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Failed to install startup file {}: {e}", path.display())
    })
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn remove_file_if_exists(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "Failed to remove startup file {}: {e}",
            path.display()
        )),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn query_macos_login_startup() -> bool {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return false;
    };
    let path = launch_agent_plist_path(&home);
    std::fs::read_to_string(path)
        .map(|contents| is_valid_launch_agent_plist(&contents))
        .unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub(crate) fn set_macos_login_startup(enabled: bool) -> Result<(), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set.".to_string())?;
    let path = launch_agent_plist_path(&home);
    if !enabled {
        return remove_file_if_exists(&path);
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to determine current executable path: {e}"))?;
    let exe_str = exe
        .to_str()
        .ok_or_else(|| "Current executable path is not valid UTF-8.".to_string())?;
    let plist = render_launch_agent_plist(exe_str)?;
    write_file_atomic(&path, &plist)
}

#[cfg(target_os = "linux")]
pub(crate) fn query_linux_login_startup() -> bool {
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").ok();
    let Some(path) = xdg_autostart_desktop_path(xdg.as_deref(), home.as_deref()) else {
        return false;
    };
    std::fs::read_to_string(path)
        .map(|contents| is_valid_desktop_entry(&contents))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
pub(crate) fn set_linux_login_startup(enabled: bool) -> Result<(), String> {
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").ok();
    let path = xdg_autostart_desktop_path(xdg.as_deref(), home.as_deref()).ok_or_else(|| {
        "Neither XDG_CONFIG_HOME nor HOME is set to an absolute path.".to_string()
    })?;
    if !enabled {
        return remove_file_if_exists(&path);
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to determine current executable path: {e}"))?;
    let exe_str = exe
        .to_str()
        .ok_or_else(|| "Current executable path is not valid UTF-8.".to_string())?;
    let entry = render_desktop_entry(exe_str)?;
    write_file_atomic(&path, &entry)
}
