# LibreGHub

![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Language: Rust](https://img.shields.io/badge/language-Rust-orange.svg)
![Target: Windows 10/11](https://img.shields.io/badge/target-Windows%2010%2F11-0078D4.svg)
![Status: Pre-V1](https://img.shields.io/badge/status-Pre--V1%20%28WIP%29-yellow.svg)

LibreGHub is an open-source, native Rust Logitech G HUB alternative for Windows. It communicates directly with Logitech G mice and keyboards over USB HID++ 2.0 to configure onboard memory profiles, DPI stages, polling rates up to 8 kHz, button remapping, macros, LIGHTSYNC RGB lighting, and battery status without an account, cloud sync, or telemetry.

> **Project status:** LibreGHub is Pre-V1 and under active development. No official released binaries exist yet; the workspace cross-compiles locally to a standalone Windows GUI binary (`libreghub.exe`) and headless preview renderer (`--render-preview`) for verification prior to hardware testing on Windows 10/11.

## Why LibreGHub

Many Logitech G users want direct control over hardware settings without running a heavy desktop suite, creating an account, or enabling analytics. LibreGHub targets a small, local-first Windows binary built around direct HID++ 2.0 communication.

| Attribute | LibreGHub | Logitech G HUB |
| --- | --- | --- |
| Implementation | Native Rust (planned) | Web-based desktop suite |
| Idle memory usage | Design target: under 30 MB (not yet measured) | Varies by version and active modules |
| Account requirement | None | Optional for some features, prompted for others |
| Cloud sync | None by design | Supported |
| Telemetry | Zero by design | Included with opt-out settings |
| Background services | Single app and optional system tray process (planned) | Multiple background services and updaters |
| Device protocol | Direct USB HID++ 2.0 | Proprietary stack |
| Firmware updates | Permanently excluded for hardware safety | Built in |
| G HUB profile import | Planned read-only `settings.db` import | Native |
| License | MIT open-source | Proprietary |

All LibreGHub resource and latency figures are design targets, not measured benchmarks. Published measurements will appear after the Windows application compiles and runs against real hardware.

## Feature roadmap

LibreGHub ships in milestones. Features outside the V1 scope wait until the core mouse and keyboard workflow works reliably on real Windows hardware.

| Scope | Feature | Status | Notes |
| --- | --- | --- | --- |
| V1 | HID++ 2.0 protocol engine and mock transport | In repo | Verified codecs (`0x0003`, `0x0005`, `0x1000`/`0x1001`/`0x1004`/`0x1F20`, `0x2201`/`0x2202`, `0x8060`/`0x8061`, `0x8070`/`0x8071` dynamic effect discovery, `0x8081` RAM-only per-key RGB, `0x8100` CRC-16 sector backup & format allow-list, `0x1B04`, `0x8300`) and deduplicated Windows split-collection USB HID transport; hardware smoke test pending |
| V1 | DPI stages and polling rate up to 8 kHz | In repo | Hardware verification on Windows pending |
| V1 | Onboard memory profiles | In repo | Automatic backup before every write |
| V1 | Button remapping and macros | In repo | Stored locally or in supported onboard slots |
| V1 | LIGHTSYNC RGB lighting | In repo | `0x8070`/`0x8071` zones plus `0x8081` RAM-only per-key RGB presets (`OFF`, `FPS`, `MOBA`, `ARROWS`) in Workbench and CLI; hardware verification on Windows pending |
| V1 | Battery status readout | In repo | Wireless LIGHTSPEED and Bluetooth devices |
| V1 | G HUB `settings.db` importer | In repo | Read-only local SQLite parser |
| V1 | Native Windows desktop app and system tray | In repo | Workbench UI, tray popover, `--mock`, `--minimized`, Start with Windows toggle, USB hot-plug rescan, per-app auto-switch rules, dynamic battery tray badge, and `--render-preview` |
| V2+ | Headset and microphone EQ / Blue VO!CE | Deferred | Requires a signed Windows APO driver or Equalizer APO bridge |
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
    app["app (Workbench & libreghub.exe)"] --> ui["ui (view models)"]
    app --> ds["core-designsystem (tokens)"]
    app --> data["data (storage & settings.db import)"]
    app --> hidwin["hid-windows (Win32 HID transport)"]
    app --> hidpp["hidpp (HID++ 2.0 protocol)"]
    app --> win32["win32-shell (Win32 window & tray)"]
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
- `hid-windows`: isolated native Windows USB HID transport (`unsafe` strictly confined to `win32_ffi.rs`).
- `win32-shell`: isolated native Windows window, DIB/ClearType surface, System Tray popover, and `GetOpenFileNameW` dialog shell (`unsafe` strictly confined to `win32_gui.rs`).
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

# Global RGB, headset sidetone, and 0x8081 per-key RGB presets/overrides
libreghub-cli set-rgb breathing "#00FF88" --period 2600 --brightness 80
libreghub-cli set-sidetone 60
libreghub-cli set-keys --preset fps
libreghub-cli set-keys --preset moba --accent "#FF3B5C" --base "#10121C" --brightness 80
libreghub-cli set-keys WASD=#00FFAA ESC=#FF2244 --base "#101420"
libreghub-cli set-keys ZQSD=#00FFAA 0x2C=#FFFFFF
```

Built-in presets use layout-independent physical HID keycodes (`off`, `fps`, `moba`, `arrows`). Group aliases (`WASD`, `ZQSD`, `ARROWS`, `FKEYS`, `MODIFIERS`) and single key names or raw `0xNN` codes layer on top of any `--preset` or `--base` color (last assignment wins).

### Building `libreghub.exe` (cross-compile from macOS with `mingw-w64`)

```sh
cargo build --release --target x86_64-pc-windows-gnu --bin libreghub --bin libreghub-probe --bin libreghub-cli
cargo run --bin libreghub -- --render-preview /tmp/libreghub-preview
```

## Local verification

LibreGHub uses no GitHub Actions or paid CI minutes. Run all checks locally with:

```sh
./scripts/pr-check.sh
```

`scripts/pr-check.sh` validates required repository files, confirms `.github/workflows` does not exist, validates `.github/ISSUE_TEMPLATE/*.yml`, checks relative markdown links in repository documentation, enforces crate architecture boundaries and hardware safety static guards, and runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `libreghub-probe --self-test` (all 14 raw-wire virtual HID bus validation scenarios), and `libreghub-cli` `--mock list --json` / `--version` (`0.2.0`) checks.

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
