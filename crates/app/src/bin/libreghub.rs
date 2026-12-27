//! Standalone LibreGHub desktop application binary (`libreghub.exe`).
//!
//! Zero external crate dependencies, zero firmware update commands, zero network calls.
//! Supports live Windows HID++ 2.0 discovery, `--mock` interactive mode, headless `--daemon`
//! mode, systemd user unit printing/installation, and `--render-preview <dir>` PNG generation.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::env;
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use app::{
    clamp_poll_ms, install_linux_systemd_daemon_unit, render_all_previews, ControllerDaemonHost,
    DaemonRunner, WorkbenchController, DEFAULT_DAEMON_POLL_MS,
};
use win32_shell::login_startup::render_linux_systemd_daemon_unit;
use win32_shell::{run_shell, ShellConfig};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut use_mock = false;
    let mut start_minimized = false;
    let mut daemon_mode = false;
    let mut daemon_once = false;
    let mut poll_ms = DEFAULT_DAEMON_POLL_MS;
    let mut print_systemd = false;
    let mut install_systemd = false;
    let mut preview_dir: Option<String> = None;

    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "--mock" => use_mock = true,
            "--minimized" => start_minimized = true,
            "--daemon" => daemon_mode = true,
            "--once" => daemon_once = true,
            "--print-systemd-unit" => print_systemd = true,
            "--install-systemd" => install_systemd = true,
            "--poll-ms" => {
                let Some(raw) = args.get(idx + 1) else {
                    eprintln!("Error: --poll-ms requires a numeric millisecond value.");
                    return ExitCode::FAILURE;
                };
                match raw.parse::<u64>() {
                    Ok(val) => poll_ms = clamp_poll_ms(val),
                    Err(_) => {
                        eprintln!("Error: invalid --poll-ms value '{raw}'.");
                        return ExitCode::FAILURE;
                    }
                }
                idx += 1;
            }
            "--render-preview" => {
                let Some(dir) = args.get(idx + 1) else {
                    eprintln!("Error: --render-preview requires a directory argument.");
                    return ExitCode::FAILURE;
                };
                preview_dir = Some(dir.clone());
                idx += 1;
            }
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                print_help();
                return ExitCode::FAILURE;
            }
        }
        idx += 1;
    }

    if print_systemd {
        let exe_path = current_exe_string();
        match render_linux_systemd_daemon_unit(&exe_path) {
            Ok(unit) => {
                print!("{unit}");
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("Failed to render systemd unit: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if install_systemd {
        let exe_path = current_exe_string();
        match install_linux_systemd_daemon_unit(&exe_path) {
            Ok(path) => {
                println!("{}", path.display());
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("Failed to install systemd unit: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(dir) = preview_dir {
        match render_all_previews(Path::new(&dir)) {
            Ok(paths) => {
                for p in paths {
                    println!("{}", p.display());
                }
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("Failed to render previews: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if daemon_mode {
        let host = if use_mock {
            ControllerDaemonHost::new_mock()
        } else {
            ControllerDaemonHost::new_live()
        };
        let mut runner = DaemonRunner::new(host);
        if daemon_once {
            let report = runner.tick();
            println!(
                "daemon tick complete: devices_checked={} auto_switch={} hotplug_rescan={} alerts={}",
                report.devices_checked,
                report.auto_switch_applied,
                report.hotplug_rescan_triggered,
                report.alerts_emitted.len()
            );
            return ExitCode::SUCCESS;
        }
        let sleep_dur = Duration::from_millis(poll_ms);
        loop {
            let _ = runner.tick();
            thread::sleep(sleep_dur);
        }
    }

    if daemon_once {
        eprintln!("Error: --once requires --daemon.");
        return ExitCode::FAILURE;
    }

    let mut controller = if use_mock {
        WorkbenchController::new_mock()
    } else {
        WorkbenchController::new_live()
    };

    let shell_config = ShellConfig {
        start_minimized,
        ..ShellConfig::default()
    };
    match run_shell(shell_config, &mut controller) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn current_exe_string() -> String {
    env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(str::to_string))
        .unwrap_or_else(|| "/usr/local/bin/libreghub".to_string())
}

fn print_help() {
    println!(
        "LibreGHub v{} — native Logitech G HUB alternative (Pre-V1)",
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "Usage: libreghub [--mock] [--minimized] [--daemon [--once] [--poll-ms <100..=5000>]] [--print-systemd-unit] [--install-systemd] [--render-preview <dir>] [--help]"
    );
}
