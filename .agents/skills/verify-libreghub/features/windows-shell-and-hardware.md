# Windows shell and physical hardware

LibreGHub cross-compiles standalone Windows PE32+ x86-64 binaries from macOS with zero MinGW runtime DLL dependencies. The live Win32 OS integrations and physical Logitech G USB HID++ 2.0 I/O are hosted exclusively in `win32-shell` (`win32_gui.rs`) and `hid-windows` (`win32_ffi.rs`) and require a real Windows 10/11 x64 host and physical peripherals for live verification.

## Sub-features

- `win-cross-compile` cross-compiles `libreghub.exe`, `libreghub-probe.exe`, and `libreghub-cli.exe` for `x86_64-pc-windows-gnu` release target on macOS.
- `win-zero-mingw-dlls` confirms via `x86_64-w64-mingw32-objdump -p` that all three `.exe` binaries import only standard Windows system DLLs (no `libgcc`, `libstdc++`, or `libwinpthread` DLLs).
- `win-shell-helpers` unit-tests pure-Rust ergonomics helpers (`normalize_process_basename`, `format_startup_command`, `format_tray_tooltip`, `render_tray_icon_rgba`) across all OSes.
- `win-live-gui-tray` (`verified-unreachable` on macOS) runs the native Win32 GDI/DWM window, `Shell_NotifyIconW` tray icon/dynamic battery badge, and popover menu. Prerequisite: Windows 10/11 x64 desktop session.
- `win-foreground-hook` (`verified-unreachable` on macOS) monitors active application switches via `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` for per-app auto-switch rules. Prerequisite: Windows 10/11 x64 desktop session.
- `win-usb-hotplug` (`verified-unreachable` on macOS) rescans devices on `WM_DEVICECHANGE` via `RegisterDeviceNotificationW` (400 ms debounce). Prerequisite: Windows 10/11 x64 host with USB HID plug/unplug access.
- `win-startup-registry` (`verified-unreachable` on macOS) toggles the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registry startup value (`"<exe>" --minimized`). Prerequisite: Windows 10/11 x64 host.
- `win-file-dialog` (`verified-unreachable` on macOS) opens `GetOpenFileNameW` for selecting G HUB `settings.db` or JSON files. Prerequisite: Windows 10/11 x64 desktop session.
- `win-physical-hidpp` (`verified-unreachable` on macOS) communicates with real Logitech G USB/LIGHTSPEED/headset hardware via `CreateFileW`/`ReadFile`/`WriteFile` overlapped I/O. Prerequisite: Windows 10/11 x64 host + physical Logitech G peripheral(s) (V1 target set: G PRO X LIGHTSPEED, G915 X LIGHTSPEED TKL, G PRO X headset).

## How to get to it (user POV)

- On macOS, cross-compile the Windows `.exe` binaries and inspect their PE import tables to verify deployability without external DLLs.
- On Windows 10/11 x64, launch `libreghub.exe` (optionally `--minimized` via the startup registry entry), plug/unplug Logitech G peripherals, switch foreground apps, open the tray popover, and run `libreghub-probe` / `libreghub-cli` without `--mock`.

## Driving it with verify-libreghub

Preconditions:

- `Doctor` in [SKILL.md](../SKILL.md) passed, including `x86_64-pc-windows-gnu` and `x86_64-w64-mingw32-objdump`.
- `$PROOF_DIR` exists at `/data/OpenBot/Shared/forge/verify/<run-id>/`.

- **Run pure-Rust Win32 shell helper tests.** Run `mac cargo test -p win32-shell --test shell_ergonomics_tests`. Exit code is `0`; covers basename normalization, startup command quoting/safety, UTF-16 tooltip truncation, and tray icon RGBA badge rendering.
- **Cross-compile Windows release binaries.** Run `mac cargo build --release --target x86_64-pc-windows-gnu --bin libreghub --bin libreghub-probe --bin libreghub-cli`. Exit code is `0`; produces `target/x86_64-pc-windows-gnu/release/{libreghub,libreghub-probe,libreghub-cli}.exe`.
- **Audit PE32+ DLL imports.** Run `mac bash -lc 'set -euo pipefail; for b in libreghub.exe libreghub-probe.exe libreghub-cli.exe; do echo "=== $b ==="; x86_64-w64-mingw32-objdump -p "target/x86_64-pc-windows-gnu/release/$b" | grep "DLL Name:"; done' > "$PROOF_DIR/objdump-imports.txt" && cat "$PROOF_DIR/objdump-imports.txt"`. Exit code is `0`; lists only Windows system DLLs (zero `libgcc*`, `libstdc++*`, `libwinpthread*`, or `msvcrt`-incompatible MinGW runtime DLLs).
- **Windows-only live OS & hardware checks (`verified-unreachable` on macOS).** During `maintain-verification-skill` runs on macOS, mark `win-live-gui-tray`, `win-foreground-hook`, `win-usb-hotplug`, `win-startup-registry`, `win-file-dialog`, and `win-physical-hidpp` as `verified-unreachable` with the prerequisites listed above. Never claim they passed via `--mock`, `VirtualHidBus`, or cross-compile alone.

## Gotchas

- `crates/hid-windows/src/{win32_ffi,linux_hidraw,macos_iokit}.rs` and `crates/win32-shell/src/{win32_gui,macos_cocoa}.rs` are the only files allowed by `scripts/pr-check.sh` to contain `unsafe`. `linux_x11.rs` and `login_startup.rs` remain 100% safe Rust.
- `libreghub.exe` uses `windows_subsystem = "windows"` in release builds; `libreghub-cli.exe` and `libreghub-probe.exe` are console subsystem executables so stdout/stderr/exit codes work in PowerShell.
- Cross-compilation (`cargo clippy --target x86_64-pc-windows-gnu` and `cargo build --release --target x86_64-pc-windows-gnu`) proves compilation and DLL imports only; it does not verify Win32 runtime message routing, GDI rendering, registry permissions, or physical HID++ 2.0 packet exchanges.
- When running on real Windows hardware later, always start with `libreghub-probe --json` (read-only) before running any write subcommand or committing onboard profile edits.
