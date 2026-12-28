# LibreGHub

![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Language: Rust](https://img.shields.io/badge/language-Rust-orange.svg)
![Platforms: Windows | macOS | Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-0078D4.svg)
![Status: Pre-V1 v0.6.1](https://img.shields.io/badge/status-v0.6.1%20%28Pre--V1%29-yellow.svg)

LibreGHub is an open-source, native Rust Logitech G HUB alternative for Windows, macOS, and Linux. It communicates directly with Logitech G mice, keyboards, and headsets over USB HID++ 2.0 to configure onboard memory profiles (with 1-click backup restore and portable JSON export/import), DPI stages (including HERO 2 independent X/Y and lift-off distance), polling rates up to 8 kHz, button remapping, macros, LIGHTSYNC & per-key `0x8081` RGB lighting, hardware headset EQ (`0x8310`), auto-power-off (`0x1F20` v2+), sidetone (`0x8300`), and battery status without an account, cloud sync, or telemetry.

> **Project status:** LibreGHub is Pre-V1 (`v0.6.1`) and under active development. Release binaries for Windows x64, macOS ARM64, and Linux (`x86_64` / `aarch64`) are published on [GitHub Releases](https://github.com/mosmb/LibreGHub/releases). Protocol and UI flows are validated against raw-wire HID++ 2.0 virtual hardware tests (`21/21` scenarios); physical USB hardware verification across Windows, macOS, and Linux is ongoing.

## Why LibreGHub

Many Logitech G users want direct control over hardware settings without running a heavy desktop suite, creating an account, or enabling analytics. LibreGHub targets small, local-first native binaries for Windows, macOS, and Linux built around direct HID++ 2.0 communication.

| Attribute | LibreGHub | Logitech G HUB |
| --- | --- | --- |
| Implementation | Native Rust (zero external crates) | Web-based desktop suite |
| Idle memory usage | Windows 11 (`--mock`, 2 s): `8.34 MiB` WS / `1.54 MiB` Private (`--daemon`), `15.09 MiB` WS / `2.14 MiB` Private (GUI); Linux `1.44 MiB` `VmRSS` / macOS `1.94 MiB` `phys_footprint` (`--daemon`) | `280.84 MiB` WS / `267.39 MiB` Private (`2026.8`, `4` procs) |
| Account requirement | None | Optional for some features, prompted for others |
| Cloud sync | None by design | Supported |
| Telemetry | Zero by design | Included with opt-out settings |
| Background services | Single app, optional system tray, or headless `--daemon` | Multiple background services and updaters |
| Device protocol | Direct USB HID++ 2.0 | Proprietary stack |
| Firmware updates | Permanently excluded for hardware safety | Built in |
| G HUB profile import | Read-only `settings.db` import | Native |
| License | MIT open-source | Proprietary |

All `v0.6.0` figures below (Windows 11 side-by-side vs G HUB `2026.8`, macOS and Linux `--daemon`, CLI/self-test/render latencies, and release binary sizes) were measured in `--mock` mode; `--live` physical USB hardware latencies remain pending.

## Measured performance (`v0.6.0`)

macOS and Linux figures below were captured with [`scripts/bench.sh`](scripts/bench.sh) (`--runs 5 --idle-secs 1`, `--mock` mode, `0` errors) on `v0.6.0` release binaries; Windows figures used [`scripts/bench-windows.ps1`](scripts/bench-windows.ps1).

### Runtime measurements (macOS ARM64 & Linux `aarch64`)

| Metric | macOS `arm64` (`Apple M1 Pro`, Darwin `27.2.0`) | Linux `aarch64` (`musl` static, kernel `7.2.12`) | Notes |
| --- | --- | --- | --- |
| Idle `--daemon` memory (1 s) | **1.94 MiB `phys_footprint`** (`7.44 MiB` RSS) | **1.44 MiB `VmRSS`** (`1.44 MiB` `VmHWM`) | `1` thread, `0.0%` CPU |
| CLI `list --json` latency | **5.73 ms** median (`5.47–5.85 ms`) | **0.44 ms** median (`0.41–1.03 ms`) | `5` runs, `0` errors, `3` devices, `1.92 MiB` macOS peak footprint |
| `probe --self-test --json` | **9.46 ms** median (`9.21–11.42 ms`) | **4.25 ms** median (`4.18–4.82 ms`) | `5` runs, `0` errors, `21/21` scenarios, `1,513` frames, `315` checks |
| `--render-preview` (7 PNGs) | **208.16 ms** median (`204.72–212.00 ms`) | **202.12 ms** median (`201.23–218.20 ms`) | `5` runs, `0` errors, `19.73 MiB` total output |

macOS CLI and `self-test` medians sit ~5 ms higher than static Linux `musl` because of per-process dynamic loader (`dyld`) and code-signature startup overhead; subtracting that fixed spawn cost yields ~4 ms of protocol work on both platforms. On macOS, `phys_footprint` (`footprint` / Activity Monitor) excludes shared `dyld` cache pages included in `ps` RSS.

Run context: macOS host load average `[2.51, 3.47, 4.07]` (10 cores); Linux container load average `[0.14, 0.13, 0.12]` (10 cores). Physical USB hardware latencies (`--live`) have not been benchmarked yet.

### Release binary sizes (`v0.6.0`)

| Target | `libreghub` | `libreghub-cli` | `libreghub-probe` | Combined total |
| --- | --- | --- | --- | --- |
| macOS `arm64` | `2.04 MiB` (`2,136,432` B) | `1.69 MiB` (`1,771,232` B) | `2.84 MiB` (`2,981,216` B) | `6.57 MiB` |
| Linux `aarch64` (`musl` static) | `2.55 MiB` (`2,671,048` B) | `2.18 MiB` (`2,282,064` B) | `3.34 MiB` (`3,498,136` B) | `8.06 MiB` |
| Linux `x86_64` (`musl` static) | `2.66 MiB` (`2,784,832` B) | `2.27 MiB` (`2,376,088` B) | `3.59 MiB` (`3,765,384` B) | `8.51 MiB` |
| Windows `x86_64` (zero extra MinGW DLLs) | `4.29 MiB` (`4,499,527` B) | `4.67 MiB` (`4,900,734` B) | `4.44 MiB` (`4,651,473` B) | `13.40 MiB` |

### Windows side-by-side comparison (Logitech G HUB vs LibreGHub)

Captured with [`scripts/bench-windows.ps1`](scripts/bench-windows.ps1) (`-BinDir . -Markdown`, default `--mock` mode, `IdleSeconds=2`, `Runs=5`).

Host: `Microsoft Windows 11 Professionnel` (10.0.26300.0), `AMD Ryzen 7 9800X3D 8-Core Processor` (16 logical cores).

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

Logitech G HUB memory sums all running `lghub*` and `logi_lamparray*` processes (`4` processes), so the same total appears against both LibreGHub idle rows. All LibreGHub timings above ran in `--mock` mode (`0` errors); `--live` physical USB hardware latencies remain pending a physical USB run.

### Reproduce benchmarks

macOS / Linux ([`scripts/bench.sh`](scripts/bench.sh)):

```sh
./scripts/bench.sh --bin-dir <dir-with-v0.6.0-binaries> --runs 10 --idle-secs 2 --markdown
./scripts/bench.sh --bin-dir target/release --runs 10 --idle-secs 2 --json
./scripts/bench.sh --bin-dir target/release --live --runs 5
```

Windows 10/11 PowerShell 5.1 / 7+ ([`scripts/bench-windows.ps1`](scripts/bench-windows.ps1)):

```powershell
.\scripts\bench-windows.ps1 -BinDir . -Markdown
.\scripts\bench-windows.ps1 -BinDir . -Json
.\scripts\bench-windows.ps1 -BinDir . -Live -Runs 10
```

## Feature roadmap

LibreGHub ships in milestones. Features outside the V1 scope wait until the core mouse and keyboard workflow works reliably on real Windows hardware.

| Scope | Feature | Status | Notes |
| --- | --- | --- | --- |
| V1 | HID++ 2.0 protocol engine and mock transport | In repo | Verified codecs (`0x0003`, `0x0005`, `0x1000`/`0x1001`/`0x1004`/`0x1F20` v2+ auto-power-off, `0x2201`/`0x2202` X/Y DPI & LOD, `0x8060`/`0x8061`, `0x8070`/`0x8071` dynamic effect discovery, `0x8081` RAM-only per-key RGB, `0x8100` CRC-16 sector backup & format allow-list, `0x1B04`, `0x8300` sidetone, `0x8310` hardware EQ) and cross-platform native USB HID transport (Win32 / macOS IOKit / Linux `hidraw`); physical hardware smoke test pending |
| V1 | DPI stages, independent X/Y, LOD & polling up to 8 kHz | In repo | `LINK X/Y` toggle, split Y slider, and `LOW/MED/HIGH` LOD pills for `0x2202` sensors |
| V1 | Onboard memory profiles & backup restore | In repo | Automatic backup before every write, 1-click `Restore Latest`, and portable JSON export/import (`libreghub-profile-v1`) |
| V1 | Button remapping and macros | In repo | Rich Workbench presets (mouse/media/DPI/profile/combos/disabled), inline macro step editor writing `macro_format_id == 1` sectors (`0x8100`) with pre-write backup, and `libreghub-cli set-button` |
| V1 | Keyboard Game Mode & Fn inversion | In repo | `0x4521`/`0x4522` key blocking (`WIN`, `MENU`, `CAPS`, `INS`, `TAB`) and `0x40A0`/`0x40A2`/`0x40A3` Fn lock in Workbench, `libreghub-cli`, and read-only `libreghub-probe` |
| V1 | LIGHTSYNC RGB lighting | In repo | `0x8070`/`0x8071` zones, `0x8081` RAM-only per-key RGB presets (`OFF`, `FPS`, `MOBA`, `ARROWS`), interactive TKL keycap paint mode, and saved custom themes (`per_key_themes.json`) |
| V1 | Battery status readout | In repo | Wireless LIGHTSPEED and Bluetooth devices |
| V1 | Hardware headset EQ (`0x8310`) & auto-power-off (`0x1F20` v2+) | In repo | Presets (`FLAT`, `BASS`, `FPS`, `VOICE`), signed dB band controls, `OFF`/`5m`/`15m`/`30m` timeouts; `0x1F20` v1 fails closed with 0 TX |
| V1 | G HUB `settings.db` importer | In repo | Read-only local SQLite parser |
| V1 | Cross-platform desktop app & tray (`Windows` / `macOS` / `Linux`) | In repo | Win32 GUI/tray, macOS AppKit menu bar/LaunchAgent, Linux pure-Rust X11/XDG autostart, `--mock`, `--minimized`, Start at Login toggle, USB hot-plug rescan, per-app auto-switch rules, dynamic battery tray badge, and `--render-preview` |
| V2+ | Software APO mic FX / Blue VO!CE | Deferred | Requires a signed Windows APO driver or Equalizer APO bridge |
| V2+ | Additional peripheral classes | Deferred | Evaluated after V1 ships |
| Never | Firmware updates and DFU flashing | Out of scope | Excluded permanently for hardware safety |
| Never | Cloud accounts and telemetry | Out of scope | Excluded permanently by design |
| Never | Proprietary DTS Headphone:X 2.0 codecs | Out of scope | Non-redistributable license |
| Never | Racing wheels (G29, G923 force feedback) | Out of scope | Separate protocol and hardware focus |

## Hardware catalog (26 verified Logitech G models)

USB PIDs, receiver PIDs, and WPIDs below are verified against `libratbag`, `Solaar`, `OpenRGB`, and `HeadsetControl`. Protocol support is verified against official HID++ 2.0 specifications and wire-level simulation; physical Windows hardware confirmation is in progress.

### Mice (14)

| Model | Wired / Primary PID | Aliases | WPID | Receivers | Connections |
| --- | --- | --- | --- | --- | --- |
| G PRO X LIGHTSPEED | `0xC094` | — | `4093` | `0xC547`, `0xC54D` | Wired USB, LIGHTSPEED |
| G PRO X SUPERLIGHT 2 | `0xC09B` | — | `40A9` | `0xC54D`, `0xC547` | Wired USB, LIGHTSPEED |
| G PRO Wireless | `0xC088` | — | `4079` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 X PLUS | `0xC095` | — | `4099` | `0xC547`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 X LIGHTSPEED | `0xC098` | — | `409F` | `0xC547`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 X | `0xC099` | — | — | — | Wired USB |
| G502 LIGHTSPEED | `0xC08D` | — | `407F` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G502 HERO | `0xC08B` | — | — | — | Wired USB |
| G305 LIGHTSPEED | `0xC53F` | — | `4074` | `0xC53F` | LIGHTSPEED |
| G303 Shroud Edition | `0xC097` | — | — | `0xC547` | Wired USB, LIGHTSPEED |
| G703 HERO LIGHTSPEED | `0xC090` | `0xC087` | `4086`, `4070` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G903 HERO LIGHTSPEED | `0xC091` | `0xC086` | `4087`, `4067` | `0xC539`, `0xC53A` | Wired USB, LIGHTSPEED |
| G203 LIGHTSYNC | `0xC092` | `0xC09D`, `0xC084` | — | — | Wired USB |
| G403 HERO | `0xC08F` | — | — | — | Wired USB |

### Keyboards (7)

| Model | Wired / Primary PID | WPID | Receivers | Connections |
| --- | --- | --- | --- | --- |
| G915 X LIGHTSPEED TKL | `0xC357` | `40B6` | `0xC547`, `0xC54B` | Wired USB, LIGHTSPEED, Bluetooth |
| G915 X LIGHTSPEED | `0xC356` | `40B5` | `0xC547`, `0xC54B` | Wired USB, LIGHTSPEED, Bluetooth |
| G915 TKL LIGHTSPEED | `0xC343` | `408E` | `0xC545`, `0xC547` | Wired USB, LIGHTSPEED, Bluetooth |
| G915 LIGHTSPEED | `0xC33E` | — | `0xC541`, `0xC547` | Wired USB, LIGHTSPEED, Bluetooth |
| G515 LIGHTSPEED TKL | `0xC355` | `40B4` | `0xC547` | Wired USB, LIGHTSPEED, Bluetooth |
| G815 RGB Mechanical | `0xC33F` | — | — | Wired USB |
| G PRO Keyboard | `0xC339` | — | — | Wired USB |

### Headsets (5)

| Model | Wired / Primary PID | Aliases | Dongles | Mode |
| --- | --- | --- | --- | --- |
| G PRO X | `0x0AAA` | `0x0AA7` | `0x0ABA` | Read/write (sidetone & status) |
| G733 LIGHTSPEED | `0x0AB5` | `0x0AFE`, `0x0B1F` | `0x0AB5`, `0x0AFE`, `0x0B1F` | Read/write (sidetone, RGB & status) |
| G535 LIGHTSPEED | `0x0AC4` | — | `0x0AC4` | Read/write (sidetone & status) |
| G935 Wireless | `0x0A87` | — | `0x0A87` | Read/write (sidetone, RGB & status) |
| G PRO X 2 LIGHTSPEED | `0x0AF7` | — | `0x0AF7` | Read-only (Centurion pending) |

Verified shared LIGHTSPEED receivers: `0xC539`, `0xC53A`, `0xC53D`, `0xC53F`, `0xC541`, `0xC545`, `0xC547`, `0xC54B`, `0xC54D`. Uncataloged receiver PIDs (such as `0xC52B` Unifying and `0xC548` Bolt) remain fail-closed read-only.

## Hardware safety pledge

Bad USB writes can brick peripherals. LibreGHub enforces four permanent invariants across every layer:

- No firmware update or DFU flashing commands exist in the codebase.
- Strict HID++ 2.0 feature discovery and packet-length validation run before every write.
- Onboard memory profiles are read and backed up automatically before modifications are written.
- Unrecognized feature IDs fail closed. The app stays read-only if protocol verification fails.

See [SECURITY.md](SECURITY.md) for the full hardware safety policy and vulnerability reporting steps.

## Architecture

The Rust workspace separates UI, domain rules, persistence, and USB protocol code into small crates with strict dependency direction. Crate roots (`lib.rs`) only declare and re-export modules, and each domain type lives in its own file.

```mermaid
flowchart LR
    app["app (Workbench, CLI, Probe & Daemon)"] --> ui["ui (view models)"]
    app --> ds["core-designsystem (tokens)"]
    app --> data["data (storage & settings.db import)"]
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

Workspace crates:

- `domain`: pure models and invariants for devices, DPI, polling rates, lighting, profiles, macros, and headset sidetone.
- `hidpp`: HID++ 2.0 feature discovery, exact packet validation, read-before-write backups, priority device catalog, and deterministic mock transport.
- `hid-windows`: isolated native cross-platform USB HID transport (`NativeHidTransport` dispatching to Win32, macOS `IOKit`, and Linux `hidraw`/`sysfs`; `unsafe` strictly confined to `win32_ffi.rs`, `macos_iokit.rs`, and `linux_hidraw.rs`).
- `win32-shell`: isolated native cross-platform desktop shell (Win32 GUI/tray, macOS AppKit/LaunchAgent, and 100% safe pure-Rust Linux X11/XDG autostart; `unsafe` strictly confined to `win32_gui.rs` and `macos_cocoa.rs`).
- `data`: pure-Rust local JSON profile/backup persistence and read-only Logitech G HUB `settings.db` importer.
- `core-designsystem`: Workbench Fluent 2 design tokens, theme, typography, spacing, radius, motion, and elevation (domain-free).
- `ui`: presentation view models, commit bar state machine, import modal state, tray popover view, and safety banners assembled from `domain` and `core-designsystem`.
- `app`: composition root containing the pure-Rust Workbench renderer, interactive vector schematics, headless PNG preview generator (`--render-preview`), diagnostic CLI (`libreghub-probe`), scriptable CLI (`libreghub-cli`), and standalone `libreghub.exe` binary.

### Scriptable CLI (`libreghub-cli`) and `0x8081` per-key RGB

`libreghub-cli` automates supported peripherals from PowerShell, Stream Deck, or AutoHotkey with structured text or `--json` output (use `--mock` to test without USB hardware). Per-key RGB writes use HID++ 2.0 `PerKeyLightingV2` (`0x8081`) in volatile RAM only (zero `0x8100` flash writes, `0x8071` software control pre-flight when present, blocked with zero TX in read-only mode).

```powershell
# Inspect devices and battery levels as JSON
libreghub-cli list --json
libreghub-cli battery --json

# Mouse DPI (with optional LOD), polling rate, and onboard slot switch
libreghub-cli set-dpi 1600x1200 --lod high
libreghub-cli set-polling 4000
libreghub-cli --device mouse set-profile 2

# Global RGB, headset sidetone, hardware EQ (0x8310), and auto-power-off (0x1F20 v2+)
libreghub-cli set-rgb breathing "#00FF88" --period 2600 --brightness 80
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

# 0x8081 per-key RGB presets, overrides, and saved custom themes
libreghub-cli set-keys --preset fps
libreghub-cli set-keys --preset moba --accent "#FF3B5C" --base "#10121C" --brightness 80
libreghub-cli set-keys WASD=#00FFAA ESC=#FF2244 --base "#101420" --save-theme "Arena"
libreghub-cli list-themes --json
libreghub-cli set-keys --theme "Arena"

# Lot D: Onboard button bindings/macros (0x8100), Game Mode (0x4521/0x4522), Fn inversion (0x40A0..0x40A3)
libreghub-cli --device mouse set-button g5 dpi-shift
libreghub-cli --device mouse set-button g4 key:ctrl+c --macro "key:0x04,delay:50,key-up:0x04" --sector 6
libreghub-cli --device keyboard set-gamemode --disable win,menu,caps
libreghub-cli --device keyboard set-gamemode --enable-all
libreghub-cli --device keyboard set-fn-inversion on
libreghub-cli --device keyboard get-fn-inversion --json

# Lot E: Multi-device LIGHTSYNC RGB sync, low-battery alerts & headless daemon
libreghub-cli sync-rgb "#38BDF8" --mode solid --brightness 75 --json
libreghub-cli set-battery-alert 15 --json
libreghub-cli daemon --once --mock --json
libreghub --daemon --poll-ms 250
libreghub --print-systemd-unit

# Lot F: Anonymized hardware bug report & strict opt-in manual update check
libreghub-probe --bug-report --mock
libreghub-cli check-update --mock --json
```

Built-in presets use layout-independent physical HID keycodes (`off`, `fps`, `moba`, `arrows`). Group aliases (`WASD`, `ZQSD`, `ARROWS`, `FKEYS`, `MODIFIERS`) and single key names or raw `0xNN` codes layer on top of any `--preset` or `--base` color (last assignment wins).

### 1-Click Installation & Package Managers

Manifests and installers live under `packaging/` for Windows, macOS, and Linux (targeting `v0.6.1`; SHA-256 values retain prior `v0.6.0` hashes until `v0.6.1` release `SHA256SUMS.txt` is tagged).

| Platform | Method | Command / Artifact |
| --- | --- | --- |
| Windows | Winget (manifest) | `packaging/winget/mosmb.LibreGHub.yaml` (`portable`, x64) |
| Windows | Scoop (manifest) | `packaging/scoop/libreghub.json` (`libreghub`, `libreghub-cli`, `libreghub-probe`) |
| Windows | PowerShell (no admin) | `./packaging/windows/install.ps1` (supports `-LocalDir <dir>`, `-CreateShortcut`, `-Uninstall`) |
| macOS | `.app` / `.dmg` | `./scripts/package-macos-app.sh <bin-dir> <out-dir> 0.6.1` (builds `LibreGHub-0.6.1-macos-arm64.dmg`) |
| macOS / Linux | Homebrew (formula) | `packaging/homebrew/libreghub.rb` (macOS ARM64, Linux x86_64 & ARM64) |
| Linux | Debian `.deb` | `./scripts/package-linux-deb.sh <bin-dir> amd64 <out-dir> 0.6.1` (portable `ar` + `tar`, includes udev rules & `.desktop`) |
| Linux | AppDir | `./scripts/package-linux-appdir.sh <bin-dir> <out-dir> 0.6.1` (ready for `appimagetool`) |
| Linux | 1-click shell script | `./packaging/linux/install.sh` (supports `--local-dir <dir>`, `--with-systemd`, `--uninstall`) |

### Platform setup (Windows, macOS, Linux)

- **Windows 10/11:** Run `libreghub.exe` (zero extra runtime DLLs) or `libreghub-cli.exe` / `libreghub-probe.exe`. Optional `Start with Windows` writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- **macOS:** Grant **Input Monitoring** permission to LibreGHub (or your terminal when using `libreghub-cli` / `libreghub-probe`) in *System Settings → Privacy & Security → Input Monitoring* so `IOKit` can open HID++ vendor interfaces. `Start at Login` manages `~/Library/LaunchAgents/io.libreghub.app.plist`.
- **Linux:** Install [`packaging/linux/99-libreghub.rules`](packaging/linux/99-libreghub.rules) into `/etc/udev/rules.d/99-libreghub.rules` so your user can access Logitech `hidraw` devices without `root`:

```sh
sudo cp packaging/linux/99-libreghub.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

`Start at Login` manages `$XDG_CONFIG_HOME/autostart/libreghub.desktop`.

### Building binaries (Windows, macOS, Linux musl)

```sh
cargo build --release --target x86_64-pc-windows-gnu --bin libreghub --bin libreghub-probe --bin libreghub-cli
cargo build --target x86_64-unknown-linux-musl --bins
cargo build --target aarch64-unknown-linux-musl --bins
cargo run --bin libreghub -- --render-preview /tmp/libreghub-preview
```

## Local verification

LibreGHub uses no GitHub Actions or paid CI minutes. Run all checks locally with:

```sh
./scripts/pr-check.sh
```

`scripts/pr-check.sh` validates required repository files, confirms `.github/workflows` does not exist, validates `.github/ISSUE_TEMPLATE/*.yml`, validates packaging manifests (Winget, Scoop, `Info.plist`, `.desktop`, `install.ps1`, Homebrew formula syntax, and `bash -n` on packaging scripts), validates benchmark scripts (`scripts/bench.sh` and `scripts/bench-windows.ps1`), checks relative markdown links in repository documentation, enforces crate architecture boundaries and hardware safety static guards, and runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (host + Windows + Linux musl), `cargo test --workspace`, `libreghub-probe --self-test` (raw-wire virtual HID bus validation scenarios), and `libreghub-cli` `--mock list --json` / `--version` (`0.6.1`) checks.

To run the raw-wire self-test directly (with optional machine-readable JSON):

```sh
cargo run --quiet --bin libreghub-probe -- --self-test
cargo run --quiet --bin libreghub-probe -- --self-test --json
```

## Contributing and device support

Contributions are welcome. Read these guides before opening a pull request or filing an issue:

- [CONTRIBUTING.md](CONTRIBUTING.md) explains the local-first workflow, pull request rules, and how to submit device info safely.
- [AGENTS.md](AGENTS.md) summarizes architecture boundaries, safety rules, and verification commands for automated contributors.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) sets community expectations.
- [SECURITY.md](SECURITY.md) covers vulnerability reporting and hardware safety invariants.
- [CHANGELOG.md](CHANGELOG.md) tracks changes under `[Unreleased]`.

To report a problem or request support for a Logitech G peripheral, use the structured forms in this repository:

- [Device support form](https://github.com/mosmb/LibreGHub/issues/new?template=device_support.yml)
- [Bug report form](https://github.com/mosmb/LibreGHub/issues/new?template=bug_report.yml)
- [Feature request form](https://github.com/mosmb/LibreGHub/issues/new?template=feature_request.yml)

## Disclaimer

LibreGHub is an unofficial community project. It is not affiliated with, sponsored by, or endorsed by Logitech. Logitech, Logitech G, G HUB, LIGHTSPEED, and LIGHTSYNC are trademarks or registered trademarks of Logitech.

## License

LibreGHub is licensed under the [MIT License](LICENSE).
