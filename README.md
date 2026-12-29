<div align="center">

# LibreGHub

**Native Rust alternative to Logitech G HUB for Windows, macOS, and Linux.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/language-Rust-orange.svg)](Cargo.toml)
[![Platforms: Windows | macOS | Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-0078D4.svg)](#installation)
[![Release: v0.7.0](https://img.shields.io/badge/release-v0.7.0%20%28Pre--V1%29-yellow.svg)](https://github.com/mosmb/LibreGHub/releases)
[![Telemetry: Zero](https://img.shields.io/badge/telemetry-zero-2ea44f.svg)](#hardware-safety)

[Features](#features) · [Screenshots](#screenshots) · [Installation](#installation) · [CLI](#cli-and-daemon) · [Supported Hardware](#supported-hardware) · [Hardware Safety](#hardware-safety) · [Benchmarks](#benchmarks)

<br>

<img src="docs/screenshots/home.png" alt="LibreGHub Home screen with the G PRO X LIGHTSPEED hero card, 3-column connected gear shelf, and quick actions" width="100%">

</div>

LibreGHub talks directly to Logitech G mice, keyboards, and headsets over USB HID++ 2.0. It configures onboard memory profiles, DPI stages, polling rates up to 8 kHz, button remaps, macros, LIGHTSYNC and per-key `0x8081` RGB lighting, hardware headset EQ (`0x8310`), auto-power-off (`0x1F20` v2+), sidetone (`0x8300`), and battery readouts with zero accounts, zero cloud sync, and zero telemetry.

## Why LibreGHub

Logitech G users often want direct hardware control without running a multi-process desktop suite or signing into an account. LibreGHub compiles to small, zero-external-crate native binaries for Windows, macOS, and Linux.

| Attribute | LibreGHub | Logitech G HUB |
| --- | --- | --- |
| Implementation | Native Rust, zero external crates | Web-based desktop suite |
| Idle memory (`--mock`) | ~15 MiB GUI, ~1.5 to 8 MiB daemon | ~281 MiB across 4 processes |
| Install size (Windows) | 13.4 MiB (3 binaries) | 648.14 MiB |
| Account and cloud sync | None | Optional account, cloud sync included |
| Telemetry | Zero by design | Included with opt-out settings |
| Background services | Single app, optional tray, or headless `--daemon` | Multiple background services and updaters |
| Device protocol | Direct USB HID++ 2.0 | Proprietary stack |
| Firmware updates | Permanently excluded for safety | Built in |
| G HUB profile import | Read-only `settings.db` import | Native |
| License | MIT | Proprietary |

See [Benchmarks](#benchmarks) for exact `v0.6.0` Windows 11, macOS, and Linux measurements and reproduction commands.

## Screenshots

All screenshots below were rendered directly from LibreGHub `v0.7.0` (Nocturne UI) via `libreghub --render-preview`.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/mouse-sensitivity.png" alt="Mouse Studio showing onboard DPI stages, polling rate selector up to 8 kHz, collapsible Advanced Sensor controls, and the floating Save to Device bar" width="100%">
      <br>
      <strong>Mouse Studio.</strong> Onboard DPI stages, polling rates up to 8 kHz, collapsible Advanced Sensor (independent X/Y and lift-off distance), and a floating Save to Device bar with auto-backup.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/keyboard-lighting.png" alt="Keyboard Studio showing the interactive TKL per-key RGB layout, color swatches, brightness slider, and quick key zone presets" width="100%">
      <br>
      <strong>Keyboard Studio.</strong> Interactive TKL per-key RGB preview, Paint Keys mode, human-readable color presets, brightness slider, quick key zones (FPS, MOBA, Arrows and Modifiers), and saved themes.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/headset-eq.png" alt="Headset Studio showing the Acoustic Monitor, sidetone slider, and 5-band hardware EQ sliders with Flat, Bass, FPS, and Voice presets" width="100%">
      <br>
      <strong>Headset Studio.</strong> Acoustic Monitor, sidetone slider, Auto Sleep status, and 5-band hardware EQ (dynamically adapts to 10-band headsets) with Flat, Bass, FPS, and Voice presets.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/automation.png" alt="Automation view showing Automatic Profile Switching rules for games and apps plus Sync All Lighting controls" width="100%">
      <br>
      <strong>Automation.</strong> Per-game and per-app profile switching rules and one-click Sync All Lighting across every writable RGB peripheral.
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/tray-popover.png" alt="System Tray popover with quick DPI and profile pills, keyboard Lights On toggle, headset readout, and Open, Import, and Quit buttons" width="340">
  <br>
  <strong>System Tray popover.</strong> Quick mouse DPI and profile switching, keyboard <strong>Lights On</strong> / <strong>Lights Off</strong> toggle, headset status, and G HUB import access without opening the main window.
</p>

## Features

- **Mice.** Onboard memory profiles (1-click backup restore and portable JSON export/import), DPI stages, independent X/Y DPI and lift-off distance (`0x2202`), polling rates up to 8 kHz (`0x8060`/`0x8061`), button remapping (`0x1B04`), and inline macro steps written to `macro_format_id == 1` sectors (`0x8100`) with pre-write backups.
- **Keyboards.** LIGHTSYNC zones (`0x8070`/`0x8071`), RAM-only per-key RGB (`0x8081`) with interactive TKL Paint Keys mode and saved custom themes (`per_key_themes.json`), Game Mode key blocking (`0x4521`/`0x4522`), and Fn-key inversion (`0x40A0`/`0x40A2`/`0x40A3`).
- **Headsets.** Hardware EQ (`0x8310`) with dynamic 5-band and 10-band sliders and Flat, Bass, FPS, and Voice presets, sidetone (`0x8300`), and auto-power-off (`0x1F20` v2+ with fail-closed zero-TX protection on v1).
- **Nocturne desktop UI and system tray.** Collapsible icon rail, Quick Find (`/` or `Ctrl+K`), per-app auto-switch rules, multi-device Sync All Lighting, low-battery alerts (`OFF`, `10%`, `15%`, `20%`), collapsed Hardware Diagnostics drawer with anonymized bug report export, optional manual update check (`Check Now`), Start at Login, USB hot-plug rescan, and a System Tray popover.
- **Read-only G HUB migration.** Local SQLite B-tree parser that imports compatible profiles from Logitech G HUB `settings.db` without modifying the original database.
- **Scriptable CLI and headless daemon.** `libreghub-cli` covers 24 commands with `--json` output and `--mock` mode. `libreghub --daemon` runs auto-switch, debounced USB hot-plug polling, and battery alerts without a GUI window, and exports a systemd user unit on Linux.

## Installation

Download prebuilt `v0.7.0` binaries and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/mosmb/LibreGHub/releases).

To try the UI or CLI immediately without attached Logitech G hardware, pass `--mock`:

```sh
libreghub --mock
libreghub-cli --mock list --json
```

### Windows 10 and 11

Download the release `.exe` binaries (`libreghub.exe`, `libreghub-cli.exe`, `libreghub-probe.exe`, zero extra runtime DLLs) or run the zero-admin PowerShell installer:

```powershell
./packaging/windows/install.ps1 -CreateShortcut
```

`install.ps1` verifies SHA-256 checksums, adds LibreGHub to your user `PATH`, and supports `-LocalDir <dir>` and `-Uninstall`. **Start at Login** writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

### macOS (Apple Silicon)

Assemble or download `LibreGHub-0.7.0-macos-arm64.dmg` from Releases, or install with the Homebrew formula at `packaging/homebrew/libreghub.rb`.

Grant **Input Monitoring** permission to LibreGHub (or your terminal when running `libreghub-cli` or `libreghub-probe`) under **System Settings > Privacy & Security > Input Monitoring** so `IOKit` can open HID++ vendor interfaces. **Start at Login** manages `~/Library/LaunchAgents/io.libreghub.app.plist`.

### Linux (`x86_64` and `aarch64`)

Install from a `.deb` package, AppDir, Homebrew formula, or run the local install script:

```sh
./packaging/linux/install.sh --with-systemd
```

Install [`packaging/linux/99-libreghub.rules`](packaging/linux/99-libreghub.rules) so your user can access Logitech `hidraw` devices without `root`:

```sh
sudo cp packaging/linux/99-libreghub.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

**Start at Login** manages `$XDG_CONFIG_HOME/autostart/libreghub.desktop`.

<details>
<summary>All packaging manifests and local packager scripts</summary>

Manifests and installers under `packaging/` target `v0.7.0` and pin to `v0.7.0` release `SHA256SUMS.txt`.

| Platform | Method | Command or artifact |
| --- | --- | --- |
| Windows | Winget manifest | `packaging/winget/mosmb.LibreGHub.yaml` (`portable`, x64) |
| Windows | Scoop manifest | `packaging/scoop/libreghub.json` (`libreghub`, `libreghub-cli`, `libreghub-probe`) |
| Windows | PowerShell (no admin) | `./packaging/windows/install.ps1` (`-LocalDir <dir>`, `-CreateShortcut`, `-Uninstall`) |
| macOS | `.app` and `.dmg` | `./scripts/package-macos-app.sh <bin-dir> <out-dir> 0.7.0` |
| macOS / Linux | Homebrew formula | `packaging/homebrew/libreghub.rb` (macOS ARM64, Linux `x86_64` and `aarch64`) |
| Linux | Debian `.deb` | `./scripts/package-linux-deb.sh <bin-dir> amd64 <out-dir> 0.7.0` (includes udev rules and `.desktop`) |
| Linux | AppDir | `./scripts/package-linux-appdir.sh <bin-dir> <out-dir> 0.7.0` (ready for `appimagetool`) |
| Linux | Shell script | `./packaging/linux/install.sh` (`--local-dir <dir>`, `--with-systemd`, `--uninstall`) |

</details>

## CLI and daemon

`libreghub-cli` automates supported peripherals from PowerShell, Bash, Stream Deck, or AutoHotkey with structured text or `--json` output. Pass `--mock` to test any command without USB hardware.

Per-key RGB writes use HID++ 2.0 `PerKeyLightingV2` (`0x8081`) in volatile RAM only, with zero `0x8100` flash writes, a `0x8071` software control pre-flight when present, and zero TX in read-only mode. Built-in presets use layout-independent physical HID keycodes (`off`, `fps`, `moba`, `arrows`). Group aliases (`WASD`, `ZQSD`, `ARROWS`, `FKEYS`, `MODIFIERS`), single key names, and raw `0xNN` codes layer on top of `--preset` or `--base`.

```sh
# Inspect devices and battery levels as JSON
libreghub-cli list --json
libreghub-cli battery --json

# Mouse DPI (with optional LOD), polling rate, button bindings, macros, and onboard slot
libreghub-cli set-dpi 1600x1200 --lod high
libreghub-cli set-polling 4000
libreghub-cli --device mouse set-profile 2
libreghub-cli --device mouse set-button g5 dpi-shift
libreghub-cli --device mouse set-button g4 key:ctrl+c --macro "key:0x04,delay:50,key-up:0x04" --sector 6

# Keyboard lighting, 0x8081 per-key RGB, saved themes, Game Mode, and Fn inversion
libreghub-cli set-rgb breathing "#00FF88" --period 2600 --brightness 80
libreghub-cli set-keys --preset fps
libreghub-cli set-keys --preset moba --accent "#FF3B5C" --base "#10121C" --brightness 80
libreghub-cli set-keys WASD=#00FFAA ESC=#FF2244 --base "#101420" --save-theme "Arena"
libreghub-cli list-themes --json
libreghub-cli set-keys --theme "Arena"
libreghub-cli --device keyboard set-gamemode --disable win,menu,caps
libreghub-cli --device keyboard set-gamemode --enable-all
libreghub-cli --device keyboard set-fn-inversion on
libreghub-cli --device keyboard get-fn-inversion --json

# Headset sidetone, hardware EQ (0x8310), and auto-power-off (0x1F20 v2+)
libreghub-cli set-sidetone 60
libreghub-cli get-eq --json
libreghub-cli set-eq --preset fps
libreghub-cli set-eq -2,0,2,4,2
libreghub-cli set-auto-off 30
libreghub-cli set-auto-off never

# Onboard profile backups and portable JSON export/import
libreghub-cli backups --json
libreghub-cli --device mouse restore-backup --slot 1
libreghub-cli --device mouse export-profile mouse-profile.json
libreghub-cli --device mouse import-profile mouse-profile.json

# Multi-device lighting sync, low-battery alerts, and headless daemon
libreghub-cli sync-rgb "#38BDF8" --mode solid --brightness 75 --json
libreghub-cli set-battery-alert 15 --json
libreghub-cli daemon --once --mock --json
libreghub --daemon --poll-ms 250
libreghub --print-systemd-unit

# Anonymized hardware bug report and strict opt-in manual update check
libreghub-probe --bug-report --mock
libreghub-cli check-update --mock --json
```

## Supported hardware

LibreGHub catalogs **26 verified Logitech G models**: **14 mice**, **7 keyboards**, and **5 headsets**, plus **9 shared LIGHTSPEED receivers** (`0xC539`, `0xC53A`, `0xC53D`, `0xC53F`, `0xC541`, `0xC545`, `0xC547`, `0xC54B`, `0xC54D`). Uncataloged receivers such as Unifying (`0xC52B`) and Bolt (`0xC548`) stay fail-closed read-only.

USB PIDs, receiver PIDs, and WPIDs match `libratbag`, `Solaar`, `OpenRGB`, and `HeadsetControl`. Protocol exchanges are validated against official HID++ 2.0 specifications and raw-wire virtual bus simulation (`21/21` scenarios); physical USB verification across OSes is ongoing.

<details>
<summary>View all 26 supported models (PIDs, WPIDs, and receivers)</summary>

#### Mice (14)

| Model | Wired / Primary PID | Aliases | WPID | Receivers | Connections |
| --- | --- | --- | --- | --- | --- |
| G PRO X LIGHTSPEED | `0xC094` | - | `4093` | `0xC547`, `0xC54D` | Wired USB, LIGHTSPEED |
| G PRO X SUPERLIGHT 2 | `0xC09B` | - | `40A9` | `0xC54D`, `0xC547` | Wired USB, LIGHTSPEED |
| G PRO Wireless | `0xC088` | - | `4079` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 X PLUS | `0xC095` | - | `4099` | `0xC547`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 X LIGHTSPEED | `0xC098` | - | `409F` | `0xC547`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 X | `0xC099` | - | - | - | Wired USB |
| G502 LIGHTSPEED | `0xC08D` | - | `407F` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 HERO | `0xC08B` | - | - | - | Wired USB |
| G305 LIGHTSPEED | `0xC53F` | - | `4074` | `0xC53F` | LIGHTSPEED |
| G303 Shroud Edition | `0xC097` | - | - | `0xC547` | Wired USB, LIGHTSPEED |
| G703 HERO LIGHTSPEED | `0xC090` | `0xC087` | `4086`, `4070` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G903 HERO LIGHTSPEED | `0xC091` | `0xC086` | `4087`, `4067` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G203 LIGHTSYNC | `0xC092` | `0xC09D`, `0xC084` | - | - | Wired USB |
| G403 HERO | `0xC08F` | - | - | - | Wired USB |

#### Keyboards (7)

| Model | Wired / Primary PID | WPID | Receivers | Connections |
| --- | --- | --- | --- | --- |
| G915 X LIGHTSPEED TKL | `0xC357` | `40B6` | `0xC547`, `0xC54B` | Wired USB, LIGHTSPEED, Bluetooth |
| G915 X LIGHTSPEED | `0xC356` | `40B5` | `0xC547`, `0xC54B` | Wired USB, LIGHTSPEED, Bluetooth |
| G915 TKL LIGHTSPEED | `0xC343` | `408E` | `0xC545`, `0xC547` | Wired USB, LIGHTSPEED, Bluetooth |
| G915 LIGHTSPEED | `0xC33E` | - | `0xC541`, `0xC547` | Wired USB, LIGHTSPEED, Bluetooth |
| G515 LIGHTSPEED TKL | `0xC355` | `40B4` | `0xC547` | Wired USB, LIGHTSPEED, Bluetooth |
| G815 RGB Mechanical | `0xC33F` | - | - | Wired USB |
| G PRO Keyboard | `0xC339` | - | - | Wired USB |

#### Headsets (5)

| Model | Wired / Primary PID | Aliases | Dongles | Mode |
| --- | --- | --- | --- | --- |
| G PRO X | `0x0AAA` | `0x0AA7` | `0x0ABA` | Read/write (sidetone and status) |
| G733 LIGHTSPEED | `0x0AB5` | `0x0AFE`, `0x0B1F` | `0x0AB5`, `0x0AFE`, `0x0B1F` | Read/write (sidetone, RGB, and status) |
| G535 LIGHTSPEED | `0x0AC4` | - | `0x0AC4` | Read/write (sidetone and status) |
| G935 Wireless | `0x0A87` | - | `0x0A87` | Read/write (sidetone, RGB, and status) |
| G PRO X 2 LIGHTSPEED | `0x0AF7` | - | `0x0AF7` | Read-only (Centurion pending) |

</details>

## Hardware safety

Malformed USB writes can damage peripherals. LibreGHub enforces four permanent invariants across every crate:

1. No firmware update or DFU flashing commands exist in the repository (enforced by static guards in `scripts/pr-check.sh`).
2. Strict HID++ 2.0 feature discovery and packet-length validation run before every write.
3. Onboard memory profiles are read and backed up automatically before modifications are written.
4. Unrecognized feature IDs fail closed. The app stays read-only if protocol verification fails.

See [SECURITY.md](SECURITY.md) for the full hardware safety policy and private vulnerability reporting steps.

## Benchmarks

On Windows 11, LibreGHub `v0.6.0` uses **15.09 MiB** working set in GUI mode and **8.34 MiB** in `--daemon` mode, compared with **280.84 MiB** across 4 Logitech G HUB `2026.8` processes. All `v0.6.0` measurements below ran in `--mock` mode (`0` errors); `--live` physical USB hardware latencies remain pending.

### Windows 11 side-by-side (`v0.6.0` vs G HUB `2026.8`)

Captured with [`scripts/bench-windows.ps1`](scripts/bench-windows.ps1) (`-BinDir . -Markdown`, default `--mock` mode, `IdleSeconds=2`, `Runs=5`) on `Microsoft Windows 11 Professionnel` (10.0.26300.0), `AMD Ryzen 7 9800X3D 8-Core Processor` (16 logical cores).

| Metric | LibreGHub | Logitech G HUB |
| --- | --- | --- |
| Version | `libreghub-cli 0.6.0` | `2026.8` |
| Install size (binaries / Program Files) | 13.4 MiB (app 4.29, cli 4.67, probe 4.44) | 648.14 MiB |
| User data directory (`%LOCALAPPDATA%\LGHUB`) | n/a | 12.21 MiB |
| Idle daemon memory (2 s) | 8.34 MiB WS / 1.54 MiB Private (4 threads) | 280.84 MiB WS / 267.39 MiB Private (4 procs) |
| Idle GUI memory (2 s) | 15.09 MiB WS / 2.14 MiB Private (4 threads) | 280.84 MiB WS / 267.39 MiB Private (4 procs) |
| CLI `list --json` latency | 8.277 ms median (min 8.036, max 11.266, n=5, errors=0) | n/a |
| `probe --self-test` latency | 18.403 ms median (min 15.742, max 31.072, n=5, errors=0, 21/21 scenarios) | n/a |
| `--render-preview` latency | 1007.619 ms median (min 1006.049, max 1011.465, n=5, errors=0, 7 PNGs) | n/a |

Logitech G HUB memory sums all running `lghub*` and `logi_lamparray*` processes (4 processes), so the same total appears against both LibreGHub idle rows.

<details>
<summary>macOS ARM64, Linux aarch64, release binary sizes, and reproduction commands (`v0.6.0`)</summary>

Captured with [`scripts/bench.sh`](scripts/bench.sh) (`--runs 5 --idle-secs 1`, `--mock` mode, `0` errors) on `v0.6.0` release binaries.

#### Runtime measurements (macOS ARM64 and Linux `aarch64`)

| Metric | macOS `arm64` (`Apple M1 Pro`, Darwin `27.2.0`) | Linux `aarch64` (`musl` static, kernel `7.2.12`) | Notes |
| --- | --- | --- | --- |
| Idle `--daemon` memory (1 s) | **1.94 MiB `phys_footprint`** (`7.44 MiB` RSS) | **1.44 MiB `VmRSS`** (`1.44 MiB` `VmHWM`) | `1` thread, `0.0%` CPU |
| CLI `list --json` latency | **5.73 ms** median (`5.47` to `5.85 ms`) | **0.44 ms** median (`0.41` to `1.03 ms`) | `5` runs, `0` errors, `3` devices, `1.92 MiB` macOS peak footprint |
| `probe --self-test --json` | **9.46 ms** median (`9.21` to `11.42 ms`) | **4.25 ms** median (`4.18` to `4.82 ms`) | `5` runs, `0` errors, `21/21` scenarios, `1,513` frames, `315` checks |
| `--render-preview` (7 PNGs) | **208.16 ms** median (`204.72` to `212.00 ms`) | **202.12 ms** median (`201.23` to `218.20 ms`) | `5` runs, `0` errors, `19.73 MiB` total output |

macOS CLI and `self-test` medians sit about 5 ms higher than static Linux `musl` because of per-process dynamic loader (`dyld`) and code-signature startup cost. Subtracting that fixed spawn cost yields about 4 ms of protocol work on both platforms. On macOS, `phys_footprint` (`footprint` / Activity Monitor) excludes shared `dyld` cache pages included in `ps` RSS.

Run context: macOS host load average `[2.51, 3.47, 4.07]` (10 cores); Linux container load average `[0.14, 0.13, 0.12]` (10 cores). Physical USB hardware latencies (`--live`) have not been benchmarked yet.

#### Release binary sizes (`v0.6.0`)

| Target | `libreghub` | `libreghub-cli` | `libreghub-probe` | Combined total |
| --- | --- | --- | --- | --- |
| macOS `arm64` | `2.04 MiB` (`2,136,432` B) | `1.69 MiB` (`1,771,232` B) | `2.84 MiB` (`2,981,216` B) | `6.57 MiB` |
| Linux `aarch64` (`musl` static) | `2.55 MiB` (`2,671,048` B) | `2.18 MiB` (`2,282,064` B) | `3.34 MiB` (`3,498,136` B) | `8.06 MiB` |
| Linux `x86_64` (`musl` static) | `2.66 MiB` (`2,784,832` B) | `2.27 MiB` (`2,376,088` B) | `3.59 MiB` (`3,765,384` B) | `8.51 MiB` |
| Windows `x86_64` (zero extra MinGW DLLs) | `4.29 MiB` (`4,499,527` B) | `4.67 MiB` (`4,900,734` B) | `4.44 MiB` (`4,651,473` B) | `13.40 MiB` |

#### Reproduce benchmarks

macOS and Linux ([`scripts/bench.sh`](scripts/bench.sh)):

```sh
./scripts/bench.sh --bin-dir <dir-with-v0.6.0-binaries> --runs 10 --idle-secs 2 --markdown
./scripts/bench.sh --bin-dir target/release --runs 10 --idle-secs 2 --json
./scripts/bench.sh --bin-dir target/release --live --runs 5
```

Windows 10 and 11 PowerShell 5.1 / 7+ ([`scripts/bench-windows.ps1`](scripts/bench-windows.ps1)):

```powershell
.\scripts\bench-windows.ps1 -BinDir . -Markdown
.\scripts\bench-windows.ps1 -BinDir . -Json
.\scripts\bench-windows.ps1 -BinDir . -Live -Runs 10
```

</details>

## Architecture and building from source

The Rust workspace separates UI, domain rules, persistence, and USB protocol code into 8 crates with strict dependency direction. Crate roots (`lib.rs`) only declare and re-export modules, and each domain type lives in its own file.

```mermaid
flowchart LR
    app["app (Nocturne UI, CLI, Probe, Daemon)"] --> ui["ui (view models)"]
    app --> ds["core-designsystem (Nocturne tokens)"]
    app --> data["data (storage and settings.db import)"]
    app --> hidwin["hid-windows (Win32 / IOKit / hidraw HID)"]
    app --> hidpp["hidpp (HID++ 2.0 protocol)"]
    app --> win32["win32-shell (Win32 / AppKit / X11 shell)"]
    hidwin --> hidpp
    hidwin --> domain["domain (core types and rules)"]
    ui --> ds
    ui --> domain
    data --> domain
    hidpp --> domain
```

- `domain`: pure models and invariants for devices, DPI, polling rates, lighting, profiles, macros, and headset sidetone.
- `hidpp`: HID++ 2.0 feature discovery, exact packet validation, read-before-write backups, priority device catalog, and deterministic mock transport.
- `hid-windows`: isolated native cross-platform USB HID transport (`NativeHidTransport` for Win32, macOS `IOKit`, and Linux `hidraw`/`sysfs`; `unsafe` confined to `win32_ffi.rs`, `macos_iokit.rs`, and `linux_hidraw.rs`).
- `win32-shell`: isolated native cross-platform desktop shell (Win32 GUI/tray, macOS AppKit/LaunchAgent, and safe pure-Rust Linux X11/XDG autostart; `unsafe` confined to `win32_gui.rs` and `macos_cocoa.rs`).
- `data`: pure-Rust local JSON profile, backup, preference, and per-key theme persistence plus the read-only G HUB `settings.db` importer.
- `core-designsystem`: Nocturne design tokens, theme, typography, spacing, radius, motion, and elevation (domain-free).
- `ui`: presentation view models, pending-changes commit bar, Quick Find, import modal, tray popover, and safety banners assembled from `domain` and `core-designsystem`.
- `app`: composition root containing the pure-Rust Nocturne renderer, interactive vector schematics, headless PNG preview generator (`--render-preview`, 15 screenshots), diagnostic CLI (`libreghub-probe`), scriptable CLI (`libreghub-cli`), headless daemon, and standalone `libreghub` binary.

### Build from source

```sh
cargo build --release --target x86_64-pc-windows-gnu --bin libreghub --bin libreghub-probe --bin libreghub-cli
cargo build --target x86_64-unknown-linux-musl --bins
cargo build --target aarch64-unknown-linux-musl --bins
cargo run --bin libreghub -- --render-preview ./previews
```

### Local verification

LibreGHub uses no GitHub Actions or paid CI minutes. Run all checks locally with:

```sh
./scripts/pr-check.sh
```

`scripts/pr-check.sh` checks required files, confirms `.github/workflows` does not exist, validates issue templates, packaging manifests, and benchmark scripts, verifies internal markdown links, enforces crate boundaries, thin `lib.rs`/`mod.rs` roots, the 5-file `unsafe` allow-list, and DFU static guards, and runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (host, Windows, and Linux `musl`), `cargo test --workspace`, `libreghub-probe --self-test` (`21/21` virtual HID bus scenarios), and `libreghub-cli` smoke checks.

To run the raw-wire self-test directly:

```sh
cargo run --quiet --bin libreghub-probe -- --self-test
cargo run --quiet --bin libreghub-probe -- --self-test --json
```

## Project status and scope

LibreGHub is Pre-V1 (`v0.7.0`) and under active development. Protocol codecs, CLI actions, and Nocturne UI flows are verified against raw-wire HID++ 2.0 virtual hardware tests (`21/21` scenarios); physical USB hardware verification across Windows, macOS, and Linux is ongoing.

- **Deferred to V2+.** Software APO mic FX and Blue VO!CE (requires a signed Windows APO driver or Equalizer APO bridge), and additional peripheral classes after V1 ships.
- **Permanently out of scope.** Firmware updates and DFU flashing, cloud accounts and telemetry, proprietary DTS Headphone:X 2.0 codecs, and racing wheels (G29, G923 force feedback).

## Contributing

Contributions are welcome. Read these guides before opening a pull request or issue:

- [CONTRIBUTING.md](CONTRIBUTING.md): local-first workflow, pull request rules, and how to submit device info safely.
- [AGENTS.md](AGENTS.md): architecture boundaries, safety rules, and verification commands.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): community expectations.
- [SECURITY.md](SECURITY.md): vulnerability reporting and hardware safety invariants.
- [CHANGELOG.md](CHANGELOG.md): release history and upcoming changes.

Use the repository issue templates to report problems or request hardware support:

- [Device support request](https://github.com/mosmb/LibreGHub/issues/new?template=device_support.yml)
- [Bug report](https://github.com/mosmb/LibreGHub/issues/new?template=bug_report.yml)
- [Feature request](https://github.com/mosmb/LibreGHub/issues/new?template=feature_request.yml)

## Disclaimer

LibreGHub is an unofficial community project. It is not affiliated with, sponsored by, or endorsed by Logitech. Logitech, Logitech G, G HUB, LIGHTSPEED, and LIGHTSYNC are trademarks or registered trademarks of Logitech.

## License

LibreGHub is licensed under the [MIT License](LICENSE).
