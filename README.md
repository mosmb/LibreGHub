# LibreGHub

![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Language: Rust](https://img.shields.io/badge/language-Rust-orange.svg)
![Target: Windows 10/11](https://img.shields.io/badge/target-Windows%2010%2F11-0078D4.svg)
![Status: Pre-V1](https://img.shields.io/badge/status-Pre--V1%20%28WIP%29-yellow.svg)

LibreGHub is an open-source, native Rust Logitech G HUB alternative for Windows. It communicates directly with Logitech G mice and keyboards over USB HID++ 2.0 to configure onboard memory profiles, DPI stages, polling rates up to 8 kHz, button remapping, macros, LIGHTSYNC RGB lighting, and battery status without an account, cloud sync, or telemetry.

> **Project status:** LibreGHub is Pre-V1 and under active development. No compiled Windows release binaries exist yet. The Rust workspace, HID++ 2.0 core engine, deterministic mock transport, and architecture safety checks are in place; the `settings.db` importer and native Windows UI come next.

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
| V1 | HID++ 2.0 protocol engine and mock transport | Planned | Core discovery, validation, and deterministic tests |
| V1 | DPI stages and polling rate up to 8 kHz | Planned | For supported Logitech G mice |
| V1 | Onboard memory profiles | Planned | Automatic backup before every write |
| V1 | Button remapping and macros | Planned | Stored locally or in supported onboard slots |
| V1 | LIGHTSYNC RGB lighting | Planned | For supported Logitech G mice and keyboards |
| V1 | Battery status readout | Planned | Wireless LIGHTSPEED and Bluetooth devices |
| V1 | G HUB `settings.db` importer | Planned | Read-only local SQLite parser |
| V1 | Native Windows desktop app and system tray | Planned | Target milestone `v0.1.0` |
| V2+ | Headset and microphone EQ / Blue VO!CE | Deferred | Requires a signed Windows APO driver or Equalizer APO bridge |
| V2+ | Additional peripheral classes | Deferred | Evaluated after V1 ships |
| Never | Firmware updates and DFU flashing | Out of scope | Excluded permanently for hardware safety |
| Never | Cloud accounts and telemetry | Out of scope | Excluded permanently by design |
| Never | Proprietary DTS Headphone:X 2.0 codecs | Out of scope | Non-redistributable license |
| Never | Racing wheels (G29, G923 force feedback) | Out of scope | Separate protocol and hardware focus |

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
    app["app (composition root)"] --> ui["ui (desktop screens and tray)"]
    app --> ds["core-designsystem (tokens and components)"]
    app --> data["data (storage and settings.db import)"]
    app --> hidpp["hidpp (HID++ 2.0 protocol and transport)"]
    ui --> ds
    ui --> domain["domain (core types and rules)"]
    data --> domain
    hidpp --> domain
```

Workspace crates:

- `domain`: pure models and invariants for devices, DPI, polling rates, lighting, profiles, macros, and headset sidetone.
- `hidpp`: HID++ 2.0 feature discovery, exact packet validation, read-before-write backups, priority device catalog, and deterministic mock transport.
- `data`: pure-Rust local JSON profile/backup persistence (read-only Logitech G HUB `settings.db` import comes next).
- `core-designsystem`: design tokens, theme, typography, spacing, radius, motion, and elevation (domain-free).
- `ui`: presentation state models and safety banners assembled from `domain` and `core-designsystem`.
- `app`: composition root wiring all layers into a smoke binary over the mock transport.

## Local verification

LibreGHub uses no GitHub Actions or paid CI minutes. Run all checks locally with:

```sh
./scripts/pr-check.sh
```

`scripts/pr-check.sh` validates required repository files, confirms `.github/workflows` does not exist, validates `.github/ISSUE_TEMPLATE/*.yml`, checks relative markdown links in repository documentation, enforces crate architecture boundaries and hardware safety static guards, and runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.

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
