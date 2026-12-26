//! Scriptable, zero-dependency CLI binary (`libreghub-cli` / `libreghub-cli.exe`).
//!
//! Always built as a console subsystem executable so PowerShell, Stream Deck, and
//! AutoHotkey callers receive clean stdout/stderr output and structured exit codes:
//! `0` = ok, `1` = device/runtime/read-only error, `2` = usage/validation error.

use std::env;
use std::process::ExitCode;

use app::cli::run_cli_args;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let output = run_cli_args(&args);
    if !output.stdout.is_empty() {
        print!("{}", output.stdout);
    }
    if !output.stderr.is_empty() {
        eprint!("{}", output.stderr);
    }
    ExitCode::from(output.exit_code)
}
