# Changelog

All notable changes to LibreGHub will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Releases are published on GitHub Releases (`v0.1.0` through `v1.0.0`).

## [1.0.0] - 2026-12-29

### Added

- **Full safe Logitech G HUB feature parity in Nocturne UI (`Inline Strip`):**
  - Top-bar single-location battery hours-remaining badge (`● 87% · ~61 h` / charging / USB status).
  - Studio Header `Inline Strip` directly beneath Studio tabs with local unlimited Software Profile dropdown & popover (`+ New`, `Duplicate`, `★ Persistent Default`, `Delete`), `Host Mode | Onboard Mode` segmented toggle, `Sync to Onboard` CTA with auto-backup timestamp badge, and `Zero-Brick Guard` amber banner on fail-closed raw-flash devices (keeping `Host Mode` 100% writable with zero flash writes).
  - Mouse Studio: multi-stage DPI editor (`1..=5` stages, `+ Add Stage`, `− Remove`, `Default` and `DPI Shift` markers), collapsible `Advanced Sensor & Scroll` (`Angle Snapping`, `SmartShift` `Ratchet | Free-Spin` + threshold slider, Independent X/Y DPI, LOD), `Primary Layer | G-Shift Layer` assignment switch with `System` category, and `4-Mode Macro Builder` (`No Repeat`, `While Held`, `Toggle`, and 3-lane `Sequence`).
  - Keyboard Studio: extended 9-effect LIGHTSYNC selector (`Static`, `Breathing`, `Cycle`, `Wave` + direction, `Starlight` + star color, `Ripple`, `Screen Sampler`, `Audio Visualizer`, `Off`), Per-Zone Target selector, Inactivity Dim timer, synced `ANSI | ISO | AZERTY | QWERTZ` TKL legends, `M1 | M2 | M3` macro banks, and visual `Custom Game Mode Picker` with removable amber blocklist chips and `Enable All`.
  - Headset Studio: collapsible `Mic & Voice DSP` card with 5 presets (`Broadcaster`, `Studio Warm`, `Radio`, `FPS Footsteps`, `Flat`), 5 validated sliders (`Mic Gain`, `High-Pass Filter`, `Noise Gate`, `Compressor Ratio`, `De-Esser`), OS `AudioBridgeTarget` selector, and 1-click atomic export to Equalizer APO / PipeWire / CoreAudio (zero kernel audio drivers).
  - Automation & Expanded G HUB Import: `On-Screen Switch Notification (OSD)` toggle, `+ Add Rule` and inline expandable full-payload rule editor (Software Profile, Per-Key RGB theme, Headset EQ, Game Mode), and expanded 5-category G HUB `settings.db` Import modal (`Profiles`, `Macros`, `Per-Key RGB`, `Headset EQ`, `App Rules`) with category filter pills.
  - Added vector glyph strokes in the headless preview renderer for `~`, `−`, `▾`, `▴`, `★`/`☆`, `◎`, and `↵`, eliminated top-bar subtitle monospace mismatch, and tightened vertical rhythm across Keyboard and Headset Studios so controls fit comfortably at `1280×800`.
  - Updated lossless `docs/screenshots/*.png` including new `mouse-assignments.png` and `ghub-import.png` showcases.
- **Version `1.0.0` release prep:**
  - Bumped workspace, `Cargo.lock`, `scripts/pr-check.sh`, `packaging/` manifests/installers, `SECURITY.md`, `CONTRIBUTING.md`, `AGENTS.md`, and `README.md` to `v1.0.0`.
  - Verified `34/34` raw-wire HID++ 2.0 virtual bus self-test scenarios and fresh `v1.0.0` benchmarks.

### Removed

- Removed dead legacy Mouse/Keyboard renderer functions from `studio_renderer.rs` and unused mock report helper from `controller.rs` (~2,200 lines deleted).

## [0.7.0] - 2026-12-28

### Added

- **Nocturne UI v2 redesign (PR #35, PR #36):**
  - OpenNOW-inspired Nocturne dark design system in `crates/core-designsystem` with updated `ColorPalette::dark()`, `RadiusTokens`, `TypographyTokens` (`>= 12 px` primary scale), `LIGHTSYNC_SWATCH_NAMES`, `TRAY_SURFACE_ALPHA = 245`, and WCAG contrast assertions.
  - Collapsible left icon rail (`72 px` / `224 px`), `64 px` top bar with search pill, `40 px` bottom status bar, `1320 px` content cap, and `960 px` TKL aspect lock.
  - Hero Home showcase with 3-column connected gear shelf, Quick Actions, and empty state.
  - Tabbed Mouse, Keyboard, and Headset Studios with dynamic 5-band and 10-band vertical Hardware EQ sliders, Paint Keys, Game Mode strikethrough, Fn inversion, collapsible Advanced Sensor controls, and Profiles management.
  - OpenNOW-inspired Automation and Settings views with a collapsed `Hardware Diagnostics` drawer wired to real anonymized bug report export.
  - Global Quick Find overlay (`/` and `Ctrl+K`) with multi-token filtering and keyboard navigation, plus `Ctrl+B` sidebar toggle and `Ctrl+,` Settings shortcut.
  - Floating pending-changes bar with commit/revert actions and saved toast confirmation on writable onboard commits.
  - Updated read-only G HUB `settings.db` Import modal with `Browse...` file picker and background text scrim.
  - Nocturne System Tray popover with explicit keyboard lights toggle switch (`Lights On` / `Lights Off`) and device readiness badges.
  - Expanded `--render-preview` to generate 15 Nocturne PNG previews across `1280x800`, `1920x1080`, 10-band EQ, Quick Find, Import modal, Tray, Read-Only, and Empty states.
- **Cross-platform keyboard & text input (PR #35):**
  - Extended `ShellEvent::KeyDown` with `ctrl: bool` and added `ShellEvent::TextInput { ch }` across Windows (`win32_gui.rs`), macOS (`macos_cocoa.rs`), and Linux (`linux_x11.rs`) with AZERTY/AltGr-safe handling and zero raw keycode VK collisions.

### Removed

- Removed all V2/placeholder scope notices (`V2ScopeNotice`, `ControlPanelState::v2_notice`, and V2 mock import warnings) and replaced primary-UI hex jargon with human-readable LIGHTSYNC color names.

### Changed

- Workspace version bumped from `0.6.1` to `0.7.0` across `Cargo.toml`, `Cargo.lock`, `scripts/pr-check.sh`, packaging manifests/installers, and top-level status docs.

## [0.6.1] - 2026-12-28

### Fixed

- **Device deduplication & wired USB transport detection (PR #32):**
  - Eliminated 7x device duplication on direct USB peripherals and single-device receivers by deduplicating echoed device indices during probe enumeration (`crates/hid-windows`).
  - Reported accurate active `ConnectionMode` for wired USB headsets such as PRO X instead of misclassifying active transport mode (`crates/hidpp`).
- **Windows 11 UI readability, layout & scrolling (PR #33):**
  - Sharpened Windows 11 Fluent 2 typography legibility and calibrated pill/button widths with zero `...` truncation (including wrapped key remap preset rows and dynamically sized macro labels).
  - Added independent pointer-aware scrolling for the left device rail and right controls column with a pinned footer and wide-window layout bounds.
  - Resolved headset schematic header overlap, increased Hardware EQ slider visibility, and restored TKL keycap legends.
- **Windows benchmark harness & real figures (PR #31):**
  - Updated `scripts/bench-windows.ps1` to wait for GUI `libreghub.exe` via `Start-Process -Wait`, added a static guard in `scripts/pr-check.sh`, and published measured Windows 11 `v0.6.0` vs Logitech G HUB `2026.8` benchmark figures in `README.md`.

### Changed

- Workspace version bumped from `0.6.0` to `0.6.1` across `Cargo.toml`, `scripts/pr-check.sh`, packaging manifests/installers, and top-level status docs (packaging SHA-256 values retain prior `v0.6.0` hashes until `v0.6.1` release artifacts are tagged).

## [0.6.0] - 2026-12-27 (Lot F packaging)

### Added

- **1-click packaging, installers & package manager manifests (`packaging/`, `scripts/package-*.sh`):**
  - Windows: Winget `1.6.0` manifests (`packaging/winget/`), Scoop manifest with `autoupdate` (`packaging/scoop/libreghub.json`), and zero-admin PowerShell installer/uninstaller supporting `-LocalDir`, SHA-256 verification, user `PATH`, and optional Start Menu shortcut (`packaging/windows/install.ps1`).
  - macOS: `packaging/macos/Info.plist`, Homebrew formula (`packaging/homebrew/libreghub.rb`), and `scripts/package-macos-app.sh` assembling `LibreGHub.app` and `LibreGHub-<version>-macos-<arch>.dmg` (with `--app-only` and `plutil -lint`).
  - Linux: `packaging/linux/libreghub.desktop`, `packaging/linux/install.sh` (supporting `--local-dir`, `--with-systemd`, SHA-256 verification, udev rule install, and `--uninstall`), portable `ar`+`tar` Debian packager (`scripts/package-linux-deb.sh`), and AppDir stager (`scripts/package-linux-appdir.sh`).
  - Preserved `packaging/linux/99-libreghub.rules` at its canonical path.
- **Automated packaging validation in `scripts/pr-check.sh`:** validates Winget YAML, Scoop JSON, `Info.plist` XML (`plutil -lint` on macOS), `.desktop` entry, `install.ps1` safety checks, Homebrew formula syntax (`ruby -c` when available), and `bash -n` / `set -euo pipefail` / zero-`eval` checks across all packaging shell scripts.
- Workspace version bumped from `0.5.0` to `0.6.0`; `README.md` updated with the 1-click install table and Lot F CLI docs (`--bug-report` and `check-update`).

## [0.5.0] - 2026-12-27 (Lot E ready)

### Added

- **Lot E end-to-end wiring** across `ui`, Workbench GUI, headless daemon mode, `libreghub-cli`, and raw-wire self-test suite (`20/20` scenarios):
  - Multi-device LIGHTSYNC RGB sync: `SYNC ALL RGB` action in Workbench and `libreghub-cli sync-rgb <color|off> [--mode solid|breathing|cycle|off] [--brightness 0..=100] [--json]` fanning out across all writable RGB peripherals while skipping read-only and non-RGB devices with 0 TX and 0 onboard flash writes.
  - Low-battery native alerts & preferences persistence: `BatteryAlertConfig`/`BatteryAlertTracker` persisted in `preferences.json` via `FilePreferencesStore`, `OFF | 10% | 15% | 20%` pills in Workbench `AUTOMATION & STARTUP`, `libreghub-cli set-battery-alert <off|5..=50> [--json]`, and injectable notifier sink ensuring zero host notifications during tests.
  - Headless daemon mode (`crates/app/src/daemon/`): `DaemonRunner<H: DaemonHost>` coordinating foreground auto-switch, 400 ms debounced USB hot-plug polling, and 60 s battery alert checks; exposed via `libreghub --daemon [--once] [--poll-ms <ms>] [--mock]`, `--print-systemd-unit`, `--install-systemd`, and `libreghub-cli daemon --once [--mock] [--json]`.
  - Self-test Scenario 19 (`multi-device-lightsync-sync-and-ro-isolation`) and Scenario 20 (`headless-daemon-hotplug-and-battery-alert-hysteresis`).
  - Workspace version bumped from `0.4.0` to `0.5.0`.

## [0.4.0] - 2026-12-27 (Lot D ready)

### Added

- **Lot D end-to-end wiring** across `data`, `ui`, Workbench GUI, `libreghub-cli`, `libreghub-probe`, and raw-wire self-test suite (`18/18` scenarios):
  - Onboard button bindings & macro bytecode (`0x8100`): rich Workbench action preset pills (`DEF`, `DPI`, `SHIFT`, `PROF`, `PLAY`, `MUTE`, `C+C`, `C+V`, `F13`, `PTT`, `OFF` / `A+TAB` / `MACRO`), inline macro step editor writing `macro_format_id == 1` sectors with mandatory pre-write backup, and `libreghub-cli set-button <index|cid> <action> [--macro <steps>] [--sector <n>]`.
  - Keyboard Game Mode (`0x4521` / `0x4522`) and Fn-key inversion (`0x40A0` / `0x40A2` / `0x40A3`): compact `GAME MODE & FN` card in Workbench (`WIN KEY`, `MENU`, `CAPS`, `INS`, `TAB`, `ALL ON`, `FN LOCK`), `libreghub-cli set-gamemode`, `set-fn-inversion`, `get-fn-inversion`, `fn_inversion` field in `list --json`, and strictly read-only reporting in `libreghub-probe`.
  - Interactive per-key RGB painter & saved custom themes (`0x8081`): atomic `FilePerKeyThemeStore` (`per_key_themes.json` in LibreGHub app data dir), `PAINT` mode toggle + swatch painter + `SAVE THEME` + custom theme pills in Workbench, live keycap color rendering on the TKL schematic, and `libreghub-cli set-keys --theme <name> / --save-theme <name>` + `list-themes` (`themes`).
  - Self-test Scenario 17 (`onboard-buttons-and-macro-bytecode-8100`) and Scenario 18 (`gamemode-fn-inversion-and-custom-per-key-themes`) with read-only 0-TX and 0-flash-write verification.

## [0.3.0] - 2026-12-27

### Added

- **Lot B end-to-end wiring** across Workbench GUI, `libreghub-cli`, `libreghub-probe`, and raw-wire self-test suite (`16/16` scenarios):
  - Hardware headset EQ (`0x8310`): preset pills (`FLAT`, `BASS`, `FPS`, `VOICE`), interactive signed dB band controls (`64Hz..16kHz`), `get-eq` / `set-eq (--preset | --gains | <b0,b1,...>)` CLI commands (supporting negative gain strings), read-only probe reporting, and 5-band / 10-band virtual firmware emulation.
  - Headset auto-power-off (`0x1F20` v2+): `OFF`/`5m`/`15m`/`30m` UI pills, `set-auto-off <0..=255|never>` CLI command, read-only probe reporting, and fail-closed `0x1F20` v1 zero-TX guard.
  - HERO 2 extended DPI (`0x2202`): `LINK X/Y` toggle pill, split Y DPI slider, and `LOW`/`MED`/`HIGH` lift-off distance (`LOD`) pills wired to `set_dpi_with_lod`.
  - Onboard backup restore & portable JSON profiles: 1-click `Restore Latest` button (validating device/slot and writing via `write_onboard_profile` so a pre-restore safety backup is always captured), `Export JSON` / `Import JSON` actions, and `backups`, `restore-backup [--slot <1..=5>]`, `export-profile <path>`, `import-profile <path>` CLI commands.
- **Cross-platform native HID & desktop shell wiring** (`NativeHidTransport`, `default_libreghub_data_dir()`, `default_backups_dir()`, `default_auto_switch_path()`, `default_profiles_export_dir()`, `query_start_at_login()`, `set_start_at_login()`):
  - Windows (`Win32`), macOS (`IOKit` + `AppKit` + `LaunchAgent` plist), and Linux (`hidraw`/`sysfs` + safe pure-Rust `X11` + XDG `.desktop` autostart) with platform-aware `Start with Windows` / `Start at Login` label.
  - Self-test Scenario 15 (`lot-b-headset-eq-auto-off-hero2-and-backup-restore`) and Scenario 16 (`cross-platform-hid-descriptors-and-x11-protocol`).
  - Workspace version bumped from `0.2.0` to `0.3.0`.

## [Unreleased]

### Added

- **Cross-platform performance benchmark suite (`scripts/bench.sh`, `scripts/bench-windows.ps1`) & `v0.6.0` metrics:**
  - `scripts/bench.sh` (macOS & Linux): measures binary sizes, idle `--daemon` memory (`VmRSS`/`VmHWM`/`Threads` via `/proc/<pid>/status` on Linux; `RSS`, threads, and `phys_footprint` via `ps` + `footprint` on macOS), CLI `list --json` latency (plus macOS `/usr/bin/time -l` peak footprint), `libreghub-probe --self-test --json` latency, `--render-preview` latency, and optional macOS Logitech G HUB detection. Supports `--bin-dir`, `--runs`, `--idle-secs`, `--live`, `--markdown`, and `--json`.
  - `scripts/bench-windows.ps1` (Windows 10/11, PowerShell 5.1 & 7+): read-only side-by-side comparison measuring Logitech G HUB (`lghub.exe` version, `Program Files` / `%LOCALAPPDATA%` disk usage, active Working Set / Private Memory / process count) against LibreGHub binary sizes, idle `--daemon` and live GUI memory, CLI/self-test/`--render-preview` latencies, with `-Markdown` and `-Json` output.
  - `scripts/pr-check.sh`: added `scripts/bench.sh` and `scripts/bench-windows.ps1` to `required_files`, shell safety checks on `scripts/bench.sh`, and PowerShell static/delimiter validation on `scripts/bench-windows.ps1`.
  - `README.md`: added **Measured performance (`v0.6.0`)** with verified macOS `arm64`, Linux `aarch64` (`musl`), and multi-target release binary sizes; kept Windows GUI/daemon RAM and Logitech G HUB numbers explicitly pending a Windows host run.

- Standalone native Windows desktop application `libreghub.exe` (`crates/app/src/bin/libreghub.rs`) implementing the native Workbench UI with zero external crate dependencies, GUI subsystem on Windows release, live `hid-windows` discovery, `--mock` mode, and headless `--render-preview <dir>` PNG export (7 screenshots).
- Isolated native Win32 desktop shell crate (`crates/win32-shell`) with all Win32/GDI `unsafe` confined strictly to `win32_gui.rs`, RAII handle guards, Per-Monitor DPI v2, `DWMWA_USE_IMMUTABLE_DARK_MODE`, top-down `CreateDIBSection` + ClearType `DrawTextW`, System Tray icon/popover/context menu, `GetOpenFileNameW` picker, `K32GetProcessMemoryInfo`, and `SPI_GETCLIENTAREAANIMATION` reduced-motion support.
- Pure-Rust Workbench 2D anti-aliased renderer, vector hardware schematics (G PRO X LIGHTSPEED mouse, G915 X LIGHTSPEED TKL keycap matrix with live LIGHTSYNC RGB, G PRO X headset acoustic waves), vector stroke font, and uncompressed PNG encoder (`crates/app/src/workbench/`).
- Isolated native Windows HID++ transport crate (`crates/hid-windows`) with zero external dependencies, all Win32 FFI `unsafe` code confined to `win32_ffi.rs` with RAII handle guards and overlapped I/O cancellation timeouts, pure-Rust collection filtering (`VID 0x046D`, `UsagePage 0xFF00`/`0xFF43`), report-length padding/slicing, device-index probing, and sanitization helpers.
- Read-only diagnostic CLI `libreghub-probe` (`crates/app/src/bin/libreghub-probe.rs`) supporting `--mock` and `--json`, cross-compilable to a standalone Windows `libreghub-probe.exe` via `.cargo/config.toml` and `mingw-w64`.
- Scoped `unsafe` allowlist (only `crates/hid-windows/src/win32_ffi.rs`), `hid-windows` crate boundary rules, and optional `x86_64-pc-windows-gnu` clippy check in `scripts/pr-check.sh`.
- Pure-Rust strictly read-only Logitech G HUB `settings.db` importer (`data::ghub_import`) with SQLite 3 B-tree and multi-page overflow chain decoding, sibling `-wal` warning detection, V1 device mapping, `ImportReport` domain models, and `ImportPreviewView` UI model.
- Rust workspace (`domain`, `hidpp`, `data`, `core-designsystem`, `ui`, `app`) with zero external dependencies and `#![forbid(unsafe_code)]` enforced via workspace lints.
- HID++ 2.0 protocol engine with strict 7/20/64-byte frame validation, `IRoot`/`IFeatureSet` discovery, codecs for DPI (`0x2201`/`0x2202`), polling rate up to 8 kHz (`0x8060`/`0x8061`), onboard profiles (`0x8100`) with mandatory pre-write backup, button remapping (`0x1B04`), LIGHTSYNC RGB (`0x8070`/`0x8071`), battery status (`0x1000`/`0x1004`), device name (`0x0005`), and headset sidetone (`0x8300`).
- Built-in device catalog and deterministic mock HID++ 2.0 transport fixtures for Logitech G PRO X LIGHTSPEED, G915 X LIGHTSPEED TKL, and G PRO X headset.
- Pure-Rust local JSON codec, atomic file-backed profile/backup stores, and in-memory backup store with failure injection.
- Automated crate-boundary, thin `lib.rs`/`mod.rs`, and static DFU/unsafe checks in `scripts/pr-check.sh`.
- Flagship `README.md` covering Pre-V1 status, comparison targets against Logitech G HUB, feature roadmap, hardware safety pledge, planned architecture diagram, and trademark disclaimer.
- Community and governance documents: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `AGENTS.md`, and `.gitignore`.
- Structured GitHub issue forms (`bug_report.yml`, `device_support.yml`, `feature_request.yml`, `config.yml`) and `.github/PULL_REQUEST_TEMPLATE.md` with no GitHub Actions workflows.
- Local verification script `scripts/pr-check.sh` checking required files, absence of `.github/workflows`, YAML issue templates, relative markdown links, and future Cargo checks when `Cargo.toml` exists.
