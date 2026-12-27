# CLI control (`libreghub-cli`)

`libreghub-cli` lets users and automation tools (PowerShell, Stream Deck, AutoHotkey) inspect connected Logitech G peripherals and adjust DPI, polling rate, onboard profile slot, global RGB, per-key `0x8081` RGB, and headset sidetone with human-readable or `--json` output and structured exit codes.

## Sub-features

- `cli-meta` reports help text and version `0.3.0` (`-h`/`--help`, `-V`/`--version`).
- `cli-list` lists discovered peripherals, kinds, USB IDs, and capabilities.
- `cli-battery` reports battery percentage and charging state for wireless devices.
- `cli-set-dpi` applies symmetric or asymmetric `XxY` DPI (`50..=32000`) with optional `--lod low|medium|high`.
- `cli-set-polling` sets polling rate (`125|250|500|1000|2000|4000|8000` Hz).
- `cli-set-profile` switches the active onboard profile slot (`1..=5`) without flash writes.
- `cli-set-rgb` applies RAM-only LIGHTSYNC RGB effects (`off`, `static`, `breathing`, `cycle`, or `#RRGGBB`) with optional `--period`, `--brightness`, and `--zone`.
- `cli-set-sidetone` sets headset microphone sidetone (`0..=100`).
- `cli-set-keys` applies RAM-only `0x8081` per-key RGB presets (`off`, `fps`, `moba`, `arrows`), `--base`, `--accent`, `--brightness`, and `KEY=#RRGGBB` overrides (groups `WASD`, `ZQSD`, `ARROWS`, `FKEYS`, `MODIFIERS`, or raw `0xNN`).
- `cli-lot-b-eq-and-auto-off` reads/writes `0x8310` hardware EQ (`get-eq`, `set-eq --preset flat|bass|fps|voice | --gains <b0,b1,...> | <b0,b1,...>` including negative dB strings) and `0x1F20` v2+ auto-power-off (`set-auto-off <0..=255|never>`).
- `cli-lot-b-backups-and-profiles` lists backups (`backups`), restores safely with a pre-restore backup (`restore-backup [--slot <1..=5>]`), and exports/imports portable JSON envelopes (`export-profile <path>`, `import-profile <path>`).
- `cli-device-select` selects a target device with `--device <id|substring|kind|1-based-index>` and fails cleanly on ambiguity.
- `cli-safety-exit-codes` emits exit code `0` (ok), `1` (device/runtime/read-only error), or `2` (usage/validation error) with JSON error envelopes when `--json` is passed, and blocks writes with zero TX in read-only mode.
- `cli-live-usb` (`verified-unreachable` on macOS) drives physical Logitech G devices without `--mock`. Prerequisite: Windows 10/11 x64 host with physical Logitech G USB HID++ 2.0 peripheral(s) attached.

## How to get to it (user POV)

- Run `libreghub-cli [GLOBAL FLAGS] <COMMAND> [ARGS]` from a terminal or automation script.
- On macOS without hardware, pass `--mock` to exercise the built-in simulated Logitech G trio (mouse, keyboard, headset).
- On Windows with hardware, omit `--mock` to target live USB HID++ 2.0 interfaces.

## Driving it with verify-libreghub

Preconditions:

- `Doctor` in [SKILL.md](../SKILL.md) passed in the target worktree.
- `$PROOF_DIR` exists at `/data/OpenBot/Shared/forge/verify/<run-id>/`.
- No physical Logitech G USB device is required when `--mock` is passed.

- **Version and help.** Check CLI identity and documented commands. Run `mac cargo run --quiet --bin libreghub-cli -- --version` and `mac cargo run --quiet --bin libreghub-cli -- --help`. Exit code is `0`; stdout reports `libreghub-cli 0.3.0` and lists all 15 commands plus exit codes `0`, `1`, and `2`.
- **List mock devices.** Inspect the simulated trio. Run `mac cargo run --quiet --bin libreghub-cli -- --mock list --json > "$PROOF_DIR/cli-list.json"`. Exit code is `0`; JSON has `"ok": true` and 3 devices (mouse, keyboard, headset).
- **Read battery.** Query battery state. Run `mac cargo run --quiet --bin libreghub-cli -- --mock battery --json > "$PROOF_DIR/cli-battery.json"`. Exit code is `0`; JSON has `"ok": true` and battery fields for the discovered devices.
- **Mouse DPI, polling, and profile slot.** Drive mouse controls. Run `mac cargo run --quiet --bin libreghub-cli -- --mock set-dpi 1600x1200 --json`, `mac cargo run --quiet --bin libreghub-cli -- --mock set-polling 4000 --json`, and `mac cargo run --quiet --bin libreghub-cli -- --mock --device mouse set-profile 2 --json`. Each exits `0` with `"ok": true`.
- **Global RGB and headset sidetone.** Drive lighting and headset controls. Run `mac cargo run --quiet --bin libreghub-cli -- --mock set-rgb breathing "#00FF88" --period 2600 --brightness 80 --json` and `mac cargo run --quiet --bin libreghub-cli -- --mock set-sidetone 60 --json`. Each exits `0` with `"ok": true`.
- **Per-key RGB presets and overrides.** Drive `0x8081` RAM-only per-key lighting. Run `mac cargo run --quiet --bin libreghub-cli -- --mock set-keys --preset fps --json > "$PROOF_DIR/cli-set-keys-fps.json"` and `mac cargo run --quiet --bin libreghub-cli -- --mock set-keys ZQSD=#00FFAA ESC=#FF2244 --base "#101420" --json`. Each exits `0` with `"ok": true`.
- **Usage error exit code (`2`).** Trigger argument validation. Run `mac cargo run --quiet --bin libreghub-cli -- --json set-dpi 99999 > "$PROOF_DIR/cli-usage-error.json"; echo "exit=$?"`. Exit code is `2`; stdout contains a JSON error envelope with `"ok": false`.
- **Integration test safety suite.** Prove read-only 0-TX gating, LOD/asymmetric DPI rejection, ambiguity errors, and serial redaction. Run `mac cargo test -p app --test cli_tests`. Exit code is `0` with all tests in `cli_tests` passing.
- **Live USB invocation (hardware-dependent check).** Omit `--mock` on a host with attached Logitech G hardware. On macOS, `NativeHidTransport` dispatches to `IOKit` (returning 0 devices when no Logitech hardware is attached); physical USB control remains `verified-unreachable` without attached Logitech G hardware.

## Gotchas

- Quote hex colors starting with `#` in POSIX shells and PowerShell (for example `"#00FF88"`), or `#` may be treated as a comment token.
- `--mock` creates a fresh simulated device trio per invocation, so a `set-dpi` write does not persist into a subsequent `libreghub-cli --mock list` call. Persistence and wire state are asserted inside `cli_tests` and `libreghub-probe --self-test`.
- Global flags (`--mock`, `--json`, `--device`) work before or after the subcommand, except `--` stops flag parsing.
- `set-dpi --lod` is rejected with zero write TX on `0x2201`-only sensors or `0x2202` sensors lacking LOD capability.
- `set-keys` requires at least `--preset` or one `KEY=#RRGGBB` override; passing only `--base` or `--brightness` exits `2`.
- Passing `--mock` on macOS proves argument parsing, formatting, routing, and mock transport behavior — never mark `cli-live-usb` verified from a `--mock` run.
