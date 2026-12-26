//! Standalone LibreGHub desktop application binary (`libreghub.exe`).
//!
//! Zero external crate dependencies, zero firmware update commands, zero network calls.
//! Supports live Windows HID++ 2.0 discovery, `--mock` interactive mode, and
//! `--render-preview <dir>` headless PNG generation.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::env;
use std::path::Path;
use std::process::ExitCode;

use app::{render_all_previews, WorkbenchController};
use win32_shell::{run_shell, ShellConfig};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut use_mock = false;
    let mut start_minimized = false;
    let mut preview_dir: Option<String> = None;

    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "--mock" => use_mock = true,
            "--minimized" => start_minimized = true,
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

fn print_help() {
    println!(
        "LibreGHub v{} — native Windows Logitech G HUB alternative (Pre-V1)",
        env!("CARGO_PKG_VERSION")
    );
    println!("Usage: libreghub [--mock] [--minimized] [--render-preview <dir>] [--help]");
}
