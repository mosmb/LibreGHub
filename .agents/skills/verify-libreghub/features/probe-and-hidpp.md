# Probe and HID++ 2.0 protocol

`libreghub-probe` provides a strictly read-only diagnostic snapshot of Logitech HID++ 2.0 devices and executes the 16-scenario raw-wire virtual HID bus self-test suite validating protocol codecs, safety guards, CRC-16 onboard backups, cross-platform HID/X11 parsers, and fault recovery.

## Sub-features

- `probe-help` prints usage and exits `0` (`--help` / `-h`).
- `probe-mock` inspects the 3 built-in mock devices read-only in text or `--json` format.
- `probe-self-test` runs all 16 deterministic raw-wire virtual HID bus scenarios (text or `--json`), adding Scenario 15 (`lot-b-headset-eq-auto-off-hero2-and-backup-restore`) and Scenario 16 (`cross-platform-hid-descriptors-and-x11-protocol`).
- `probe-safety-guards` enforces zero DFU/firmware/bootloader IDs, read-only fallback on unrecognized features or corrupt CRCs, Bolt `0xC548` fail-closed behavior, and redaction of serial numbers and usernames.
- `probe-hidpp-tests` validates golden wire specs, protocol framing, and virtual bus collection deduplication via `cargo test`.
- `probe-live-usb` (`verified-unreachable` on macOS) opens physical Logitech (`0x046D`) `0xFF00`/`0xFF43` vendor HID collections via `hid-windows` (`CreateFileW`/`ReadFile`/`WriteFile`). Prerequisite: Windows 10/11 x64 host with physical Logitech G USB peripheral(s) attached.

## How to get to it (user POV)

- Run `libreghub-probe --self-test [--json]` to validate the full raw-wire protocol suite without hardware.
- Run `libreghub-probe --mock [--json]` to inspect simulated diagnostic output.
- On Windows with hardware, run `libreghub-probe [--json]` to generate a shareable, redacted read-only report for bug reports or device support issues.

## Driving it with verify-libreghub

Preconditions:

- `Doctor` in [SKILL.md](../SKILL.md) passed in the target worktree.
- `$PROOF_DIR` exists at `/data/OpenBot/Shared/forge/verify/<run-id>/`.

- **Run raw-wire self-test (JSON).** Execute all 16 scenarios against the virtual HID bus. Run `mac cargo run --quiet --bin libreghub-probe -- --self-test --json > "$PROOF_DIR/selftest.json"`. Exit code is `0`; JSON reports `"mode": "self-test"`, `"all_passed": true`, `"passed_count": 16`, and `"total_scenarios": 16` with non-zero `total_frames_exchanged` and `total_checks_passed`.
- **Run raw-wire self-test (text).** Verify human-readable output. Run `mac cargo run --quiet --bin libreghub-probe -- --self-test`. Exit code is `0`; prints 16 `[PASS]` lines.
- **Inspect mock probe report (JSON).** Verify redacted read-only device reporting. Run `mac cargo run --quiet --bin libreghub-probe -- --mock --json > "$PROOF_DIR/probe-mock.json"`. Exit code is `0`; JSON reports `"mode": "mock"`, `"read_only": true`, and 3 devices with feature tables and capability metadata.
- **Verify mutual exclusion.** Pass both flags. Run `mac cargo run --quiet --bin libreghub-probe -- --mock --self-test; echo "exit=$?"`. Exits non-zero with `Error: --mock and --self-test are mutually exclusive.` on stderr.
- **Run protocol and virtual bus unit tests.** Run `mac cargo test -p hidpp -p hid-windows && mac cargo test -p app --test selftest_tests`. Exit code is `0`; golden wire specs, protocol safety tests, virtual bus tests, and self-test integration tests all pass.
- **Live USB probe (Windows-only check).** On Windows 10/11 x64 with a Logitech G USB peripheral attached, run `libreghub-probe --json`. On macOS this path is `verified-unreachable`; `WindowsHidTransport::enumerate_interfaces()` returns an unsupported-platform error and reports `interfaces_found: 0`.

## Gotchas

- `--mock` and `--self-test` are mutually exclusive and fail immediately if combined.
- `libreghub-probe` is strictly read-only even against live hardware; it never writes onboard profiles or lighting.
- Static architecture and safety guards (no DFU/firmware feature IDs, `unsafe` restricted to `crates/hid-windows/src/win32_ffi.rs` and `crates/win32-shell/src/win32_gui.rs`) run inside `scripts/pr-check.sh`, not inside `libreghub-probe`.
- Passing the 14 `VirtualHidBus` scenarios proves wire framing, CRC checks, and state machines against simulated firmware, not physical USB timing or vendor firmware quirks on real Logitech G hardware. Never mark `probe-live-usb` verified on macOS.
