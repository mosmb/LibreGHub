# LibreGHub verification map

This directory is the maintained source for verifying the user-facing, CLI, Workbench, data import, protocol, and cross-platform behavior of LibreGHub (`v0.3.0`). Read this index before driving the app, then follow the matching feature file as the recipe.

## Baseline preconditions

- Work in an isolated git worktree under `/data/OpenBot/Shared/worktrees/libreghub/<branch>`, never `~/workspace/LibreGHub`.
- Run all Cargo, Rust, and MinGW commands on the macOS host via `mac ...`.
- Confirm `Doctor` in [SKILL.md](../SKILL.md) passes (`cargo`, `rustup`, `x86_64-pc-windows-gnu`, `x86_64-w64-mingw32-objdump`, and `libreghub-cli --version` reporting `0.3.0`).
- Create a disposable scratch directory (`$SCRATCH_DIR`) and a persistent proof directory (`/data/OpenBot/Shared/forge/verify/<run-id>/`).
- Never expect live USB HID enumeration, Win32 windows, registry startup keys, or foreground window hooks to execute on macOS; those surfaces are marked with their Windows 10/11 x64 and/or physical-hardware prerequisites.

## Driving conventions

- Start every recipe from the baseline build unless its preconditions say otherwise.
- Treat every command and flag as literal. Keep quoted colors and selectors unchanged.
- Use `--mock` for `libreghub-cli` and `libreghub-probe` on macOS, and `--json` for structured assertions.
- Record stdout, stderr, and exit code for every CLI proof.
- Do not delete proof artifacts in `/data/OpenBot/Shared/forge/verify/<run-id>/` during cleanup.

## Proof and skip reporting

- Capture both the command/action and the observable output, not only a final pass summary.
- CLI proof includes exact command, stdout, stderr, and exit code (`0`, `1`, or `2`).
- Protocol proof includes `selftest.json` with scenario counts, frames exchanged, and checks passed.
- Workbench preview proof includes all 7 rendered PNG files in `previews/` with non-zero byte counts.
- Report every Windows-only or physical-hardware sub-feature as `verified-unreachable` on macOS with the exact prerequisite (Windows 10/11 x64 host and/or physical Logitech G USB peripheral). Do not report a skipped live surface as verified through `--mock` or unit tests.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the user-visible behavior. It then uses exactly four H2 sections in this order.

1. `Sub-features` lists short IDs with one line for each behavior.
2. `How to get to it (user POV)` lists every user entry point.
3. `Driving it with verify-libreghub` starts with `Preconditions:` and uses labeled bullets that pair each user action with an exact command and observable result.
4. `Gotchas` lists traps that can waste or invalidate a verification run.

## Features

- [CLI control (`libreghub-cli`)](./cli-control.md) covers `list`, `battery`, `set-dpi`, `set-polling`, `set-profile`, `set-rgb`, `set-sidetone`, `set-keys`, `get-eq`, `set-eq`, `set-auto-off`, `backups`, `restore-backup`, `export-profile`, `import-profile`, device selection, JSON/exit codes, and mock safety checks. Live USB control requires Windows/macOS/Linux + physical Logitech G hardware.
- [Probe and HID++ 2.0 protocol](./probe-and-hidpp.md) covers `libreghub-probe` (`--mock`, `--self-test`, `--self-test --json`), all 16 raw-wire virtual HID bus scenarios, and hardware safety guards. Live USB probing requires Windows/macOS/Linux + physical Logitech G hardware.
- [Workbench UI and previews](./workbench-ui.md) covers headless PNG rendering (`--render-preview`, 7 PNGs including 200% DPI) and Workbench controller tests (commit bar, read-only lock, tray quick actions, `0x8081` presets, automation card). Live Win32 rendering requires Windows 10/11 x64.
- [G HUB import and local storage](./ghub-import-and-storage.md) covers read-only `settings.db` SQLite import, 26-model matching, atomic profile/backup persistence, and auto-switch JSON storage. The native `GetOpenFileNameW` dialog and default `%LOCALAPPDATA%\LGHUB\settings.db` lookup require Windows 10/11 x64.
- [Windows shell and physical hardware](./windows-shell-and-hardware.md) covers the macOS-reachable `x86_64-pc-windows-gnu` cross-compile and zero-MinGW-DLL import audit, and catalogs all `verified-unreachable` Windows-only and physical Logitech G USB surfaces with their exact prerequisites.
