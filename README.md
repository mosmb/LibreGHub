<div align="center">

# LibreGHub

**Native Rust alternative to Logitech G HUB for Windows, macOS, and Linux.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/language-Rust-orange.svg)](Cargo.toml)
[![Platforms: Windows | macOS | Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-0078D4.svg)](#installation)
[![Release: v1.0.0](https://img.shields.io/badge/release-v1.0.0-brightgreen.svg)](https://github.com/mosmb/LibreGHub/releases)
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
| Idle memory (`--mock`) | ~1.97 MiB `phys_footprint` (`7.42 MiB` RSS) daemon | ~281 MiB across 4 processes |
| Install size (Windows) | **4.65 MiB** (3 binaries, zero extra DLLs) | 648.14 MiB |
| Account and cloud sync | None | Optional account, cloud sync included |
| Telemetry | Zero by design | Included with opt-out settings |
| Background services | Single app, optional tray, or headless `--daemon` | Multiple background services and updaters |
| Device protocol | Direct USB HID++ 2.0 | Proprietary stack |
| Firmware updates | Permanently excluded for safety | Built in |
| G HUB profile import | Read-only `settings.db` import | Native |
| License | MIT | Proprietary |

See [Benchmarks](#benchmarks) for exact `v1.0.0` macOS ARM64 measurements, Windows release binary sizes, and reproduction commands.

## Screenshots

All screenshots below were rendered directly from LibreGHub `v1.0.0` (Nocturne UI · Inline Strip) via `libreghub --render-preview`.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/mouse-sensitivity.png" alt="Mouse Studio showing the Inline Strip profile and Host/Onboard mode bar, battery hours remaining, multi-stage DPI editor with Default and DPI Shift markers, polling rates up to 8 kHz, and collapsible Advanced Sensor & Scroll" width="100%">
      <br>
      <strong>Mouse Studio · Sensitivity.</strong> Profile &amp; Host/Onboard Inline Strip, battery hours remaining, 1–5 DPI stages with Default and DPI Shift tags, polling rates up to 8 kHz, and collapsible Advanced Sensor &amp; Scroll (Angle Snapping, SmartShift, Independent X/Y, LOD).
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/mouse-assignments.png" alt="Mouse Studio showing Primary and G-Shift layer switch, interactive mouse schematic, System action category, and 4-Mode Macro Builder with 3-lane Sequence editor" width="100%">
      <br>
      <strong>Mouse Studio · Assignments &amp; Macros.</strong> Primary / G-Shift layer switch, 6 action categories including System, and a 4-Mode Macro Builder (No Repeat, While Held, Toggle, and 3-lane Sequence).
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/keyboard-lighting.png" alt="Keyboard Studio showing 9-effect LIGHTSYNC selector, Wave direction, ANSI/ISO/AZERTY/QWERTZ toggle, Per-Zone Target, Inactivity Dim Timer, and Quick Key Zones" width="100%">
      <br>
      <strong>Keyboard Studio.</strong> 9-effect LIGHTSYNC preview, synced ANSI/ISO/AZERTY/QWERTZ keycap legends, Paint Keys mode, Per-Zone Target, Inactivity Dim timer, Quick Key Zones, and Custom Game Mode Picker with M1–M3 banks.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/headset-eq.png" alt="Headset Studio showing Acoustic Monitor, sidetone slider, 5-band hardware EQ, and collapsible Mic & Voice DSP with Open Audio Bridge export" width="100%">
      <br>
      <strong>Headset Studio.</strong> Acoustic Monitor, sidetone, dynamic 5/10-band hardware EQ, and collapsible Mic &amp; Voice DSP (5 presets, 5 sliders) with 1-click export to Equalizer APO, PipeWire, or CoreAudio (zero kernel drivers).
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshots/automation.png" alt="Automation view showing Automatic Profile Switching, OSD toggle, full-payload rules, and Sync All Lighting" width="100%">
      <br>
      <strong>Automation.</strong> Full-payload app-switching rules (Software Profile, Per-Key RGB theme, Headset EQ, Game Mode), inline rule editor, OSD switch notification toggle, and Sync All Lighting.
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshots/ghub-import.png" alt="Expanded G HUB settings.db Import modal with 5 summary tiles, category filter pills, and selectable asset checklist" width="100%">
      <br>
      <strong>Expanded G HUB Import.</strong> Read-only local migration across 5 categories (Profiles, Macros, Per-Key RGB, Headset EQ, App Rules) with category filter pills and zero flash writes until you sync.
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/tray-popover.png" alt="System Tray popover with quick DPI and profile pills, keyboard Lights On toggle, headset readout, and Open, Import, and Quit buttons" width="340">
  <br>
  <strong>System Tray popover.</strong> Quick mouse DPI and profile switching, keyboard <strong>Lights On</strong> / <strong>Lights Off</strong> toggle, headset status, and G HUB import access without opening the main window.
</p>

## Features

- **Nocturne `Inline Strip` profiles & modes.** Unlimited local Software Profiles (`+ New`, `Duplicate`, `★ Persistent Default`, `Delete`), 1-click `Host Mode | Onboard Mode` toggle, `Sync to Onboard` with verified pre-write backup & rollback, and `Zero-Brick Guard` amber read-only flash protection (keeping `Host Mode` 100% writable with zero flash writes).
- **Mice.** Multi-stage DPI editor (`1..=5` stages, `Default` and `DPI Shift` markers), independent X/Y DPI and lift-off distance (`0x2202`), Angle Snapping (`0x2230`), SmartShift scroll (`0x2110`/`0x2111` Ratchet/Free-Spin + threshold `1..=255`), polling rates up to 8 kHz (`0x8060`/`0x8061`), `Primary | G-Shift` assignment layers with `System` category, and `4-Mode Macro Builder` (`No Repeat`, `While Held`, `Toggle`, 3-lane `Sequence`).
- **Keyboards.** Extended 9-effect LIGHTSYNC (`Static`, `Breathing`, `Cycle`, `Wave` + direction, `Starlight`, `Ripple`, `Screen Sampler`, `Audio Visualizer`, `Off`), Per-Zone Target, Inactivity Dim timer, RAM-only per-key RGB (`0x8081`) with Paint Keys and saved custom themes, synced `ANSI | ISO | AZERTY | QWERTZ` TKL legends, `M1 | M2 | M3` macro banks (`0x8020`), visual `Custom Game Mode Picker` (`0x4521`/`0x4522`), and Fn-key inversion (`0x40A0`/`0x40A2`/`0x40A3`).
- **Headsets.** Dynamic 5-band and 10-band hardware EQ (`0x8310`), sidetone (`0x8300`), auto-power-off (`0x1F20` v2+), and collapsible `Mic & Voice DSP` (5 presets, 5 validated sliders) with 1-click atomic export to Equalizer APO, PipeWire, or CoreAudio (zero kernel audio drivers).
- **Automation, diagnostics & tray.** Full-payload app-switching rules with inline editor, OSD switch notification toggle, multi-device Sync All Lighting, Quick Find (`/` or `Ctrl+K`), low-battery hours-remaining badge & alerts, collapsed Hardware Diagnostics drawer with anonymized bug report export, manual opt-in update check, Start at Login, USB hot-plug rescan, and a System Tray popover.
- **Expanded read-only G HUB migration.** Local SQLite B-tree parser importing Profiles, 4-mode Macros, Per-Key RGB layouts, Headset EQ / Mic DSP presets, and App Rules from Logitech G HUB `settings.db` without modifying the original database.
- **Scriptable CLI and headless daemon.** `libreghub-cli` covers 24 commands with `--json` output and `--mock` mode. `libreghub --daemon` runs auto-switch, debounced USB hot-plug polling, and battery alerts without a GUI window, and exports a systemd user unit on Linux.

## Installation

Download prebuilt `v1.0.0` binaries and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/mosmb/LibreGHub/releases).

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

Assemble or download `LibreGHub-1.0.0-macos-arm64.dmg` from Releases, or install with the Homebrew formula at `packaging/homebrew/libreghub.rb`.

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

Manifests and installers under `packaging/` target `v1.0.0` and pin to `v1.0.0` release `SHA256SUMS.txt`.

| Platform | Method | Command or artifact |
| --- | --- | --- |
| Windows | Winget manifest | `packaging/winget/mosmb.LibreGHub.yaml` (`portable`, x64) |
| Windows | Scoop manifest | `packaging/scoop/libreghub.json` (`libreghub`, `libreghub-cli`, `libreghub-probe`) |
| Windows | PowerShell (no admin) | `./packaging/windows/install.ps1` (`-LocalDir <dir>`, `-CreateShortcut`, `-Uninstall`) |
| macOS | `.app` and `.dmg` | `./scripts/package-macos-app.sh <bin-dir> <out-dir> 1.0.0` |
| macOS / Linux | Homebrew formula | `packaging/homebrew/libreghub.rb` (macOS ARM64, Linux `x86_64` and `aarch64`) |
| Linux | Debian `.deb` | `./scripts/package-linux-deb.sh <bin-dir> amd64 <out-dir> 1.0.0` (includes udev rules and `.desktop`) |
| Linux | AppDir | `./scripts/package-linux-appdir.sh <bin-dir> <out-dir> 1.0.0` (ready for `appimagetool`) |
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

USB PIDs, receiver PIDs, and WPIDs match `libratbag`, `Solaar`, `OpenRGB`, and `HeadsetControl`. Protocol exchanges are validated against official HID++ 2.0 specifications and raw-wire virtual bus simulation (`34/34` scenarios); physical USB verification across OSes is ongoing.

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
<summary>macOS ARM64 benchmarks, release binary sizes, and reproduction commands (v1.0.0)</summary>

Captured with [`scripts/bench.sh`](scripts/bench.sh) (`--runs 5 --idle-secs 1`, `--mock` mode, `0` errors) on `v1.0.0` release binaries (`Apple M1 Pro`, 10 cores, kernel `27.2.0`, load `[1.75, 1.93, 1.96]`).

#### Runtime measurements (macOS ARM64)

| Metric | Value | Details |
| --- | --- | --- |
| Idle `--daemon` memory (1 s) | **1.97 MiB `phys_footprint`** (`7.42 MiB` RSS) | `1` thread, `0.6%` CPU (`~142x` lower than G HUB ~281 MiB) |
| CLI `list --json` latency | **5.04 ms** median | min `5.01 ms`, max `5.10 ms` (`5` runs, `0` errors, `3` devices, `1.98 MiB` peak footprint) |
| `probe --self-test` latency | **16.06 ms** median | min `12.14 ms`, max `209.71 ms` (`5` runs, `0` errors, `34/34` scenarios, `2,299` frames) |
| `--render-preview` (15 PNGs) | **53.58 ms** median (**3.57 ms/frame**) | min `50.67 ms`, max `56.18 ms` (`5` runs, `0` errors, `63.24 MiB` total output) |

#### Release binary sizes (`v1.0.0`)

| Target | `libreghub` | `libreghub-cli` | `libreghub-probe` | Combined total | vs G HUB (`648.14 MiB`) |
| --- | --- | --- | --- | --- | --- |
| macOS `arm64` | `1.29 MiB` (`1,353,456` B) | `0.99 MiB` (`1,036,336` B) | `1.75 MiB` (`1,831,200` B) | **`4.03 MiB`** (`4,220,992` B) | **`161.0x` smaller** |
| Windows `x86_64` (zero extra MinGW DLLs) | `1.50 MiB` (`1,570,816` B) | `1.12 MiB` (`1,169,920` B) | `2.03 MiB` (`2,130,432` B) | **`4.65 MiB`** (`4,871,168` B) | **`139.5x` smaller** |

Physical USB hardware latencies (`--live`) have not been benchmarked yet.

#### Reproduce benchmarks

macOS and Linux ([`scripts/bench.sh`](scripts/bench.sh)):

```sh
./scripts/bench.sh --bin-dir <dir-with-v1.0.0-binaries> --runs 10 --idle-secs 2 --markdown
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

`scripts/pr-check.sh` checks required files, confirms `.github/workflows` does not exist, validates issue templates, packaging manifests, and benchmark scripts, verifies internal markdown links, enforces crate boundaries, thin `lib.rs`/`mod.rs` roots, the 5-file `unsafe` allow-list, and DFU static guards, and runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (host, Windows, and Linux `musl`), `cargo test --workspace`, `libreghub-probe --self-test` (`34/34` virtual HID bus scenarios), and `libreghub-cli` smoke checks.

To run the raw-wire self-test directly:

```sh
cargo run --quiet --bin libreghub-probe -- --self-test
cargo run --quiet --bin libreghub-probe -- --self-test --json
```

## Project status and scope

LibreGHub `v1.0.0` delivers full safe G HUB feature parity across mice, keyboards, headsets, automation, and read-only `settings.db` migration. Protocol codecs, CLI actions, and Nocturne UI flows are verified against raw-wire HID++ 2.0 virtual hardware tests (`34/34` scenarios); physical USB hardware validation across Windows, macOS, and Linux remains ongoing.

- **Zero kernel audio drivers.** Mic & Voice DSP exports validated local configs for Equalizer APO (Windows), PipeWire (Linux), and CoreAudio AudioUnits (macOS) rather than shipping a signed kernel driver.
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
