---
name: verify-libreghub
description: "Verify LibreGHub (native Rust Logitech G HUB alternative, v0.3.0) across CLI, raw-wire HID++ 2.0 virtual bus self-tests, headless Workbench PNG previews, read-only G HUB import/storage tests, and Windows/Linux cross-compile checks. Reach for this whenever proving LibreGHub changes on macOS/Linux or auditing platform-only and physical-hardware coverage."
---

# Verify LibreGHub

LibreGHub is a native Rust open-source replacement for Logitech G HUB targeting Windows 10/11, macOS, and Linux over USB HID++ 2.0. On macOS, verification drives the real Rust workspace binaries (`libreghub-cli`, `libreghub-probe`, `libreghub`), the 16-scenario raw-wire virtual HID bus suite, pure-Rust unit/integration tests, and the `x86_64-pc-windows-gnu` and `x86_64`/`aarch64-unknown-linux-musl` cross-compiles. Live desktop UI/tray, foreground window hooks, USB hot-plug events, login startup hooks, and physical Logitech G USB hardware are explicitly flagged in [the feature map](./features/README.md).

## Launch

OpenBot runs in a Linux container while Rust, `cargo`, `rustup`, and `mingw-w64` live on the macOS host. Run every build, test, and binary command with `mac` from a shared worktree under `~/OpenBot/Shared` (for example `/data/OpenBot/Shared/worktrees/libreghub/<branch>`).

LibreGHub has no long-lived server on macOS. Launching means building the host workspace binaries once (and cross-compiling Windows binaries when verifying release artifacts), then creating a fresh run directory for proof artifacts and a separate disposable scratch directory for temporary previews or test outputs.

```sh
cd /data/OpenBot/Shared/worktrees/libreghub/<branch>
RUN_ID="libreghub-verify-skill"
PROOF_DIR="/data/OpenBot/Shared/forge/verify/${RUN_ID}"
SCRATCH_DIR="/data/OpenBot/Shared/forge/verify/.scratch-${RUN_ID}-$$"
mkdir -p "$PROOF_DIR" "$SCRATCH_DIR"

mac cargo build --workspace --bins
```

Ready state: `cargo build --workspace --bins` exits `0` and produces host binaries under `target/debug/` (`libreghub`, `libreghub-cli`, `libreghub-probe`).

For the full repository gate (required before opening or merging a PR):

```sh
mac ./scripts/pr-check.sh
```

Note: `mac` only rewrites the working directory and standalone arguments starting with `/data/OpenBot/Shared` (or `/data/workspace`) to the macOS host — it does not rewrite `/data/...` paths embedded inside `mac bash -lc '...'` strings or `--flag=/data/...` arguments. `/tmp` is not shared between the Linux container and macOS, so always place `SCRATCH_DIR` under `/data/OpenBot/Shared/` and pass paths as standalone arguments.

`libreghub-cli` and `libreghub-probe` are short-lived CLI processes; run each command directly in its own invocation. Do not launch `libreghub` without `--render-preview <dir>` on macOS because `win32-shell` returns an unsupported-platform error outside Windows.

## Doctor

Run this read-only check before the first drive, after any unexpected failure, or when switching worktrees:

```sh
cd /data/OpenBot/Shared/worktrees/libreghub/<branch>
git rev-parse --show-toplevel && git rev-parse --short HEAD && git status --short
mac bash -lc 'which cargo rustup x86_64-w64-mingw32-objdump && cargo --version && rustup target list --installed'
mac cargo run --quiet --bin libreghub-cli -- --version
mac ./target/debug/libreghub-probe --help | head -n 3
```

Healthy result:
- Worktree path matches the target branch, not `~/workspace/LibreGHub`.
- `cargo`, `rustup`, and `x86_64-w64-mingw32-objdump` resolve; `x86_64-pc-windows-gnu` is listed under installed targets.
- `libreghub-cli --version` prints `libreghub-cli 0.3.0` (matching `Cargo.toml` workspace version).
- `libreghub-probe --help` prints usage and exits `0`.

If `target/debug/libreghub-probe` is missing, re-run Launch. Do not drive a stale binary from an earlier commit without rebuilding after source changes.

## Drive

Read [the feature map](./features/README.md) before selecting recipes. Start from the feature file matching the surface under test:

- **Scriptable CLI (`libreghub-cli`):** [cli-control.md](./features/cli-control.md) — `list`, `battery`, `set-dpi`, `set-polling`, `set-profile`, `set-rgb`, `set-sidetone`, `set-keys`, `get-eq`, `set-eq`, `set-auto-off`, `backups`, `restore-backup`, `export-profile`, `import-profile`, `--mock`, `--json`, `--device`, and exit codes `0`/`1`/`2`.
- **Probe & raw-wire HID++ 2.0:** [probe-and-hidpp.md](./features/probe-and-hidpp.md) — `libreghub-probe --mock`, `--self-test`, `--self-test --json` (16 virtual HID bus scenarios), DFU/CRC/Bolt/read-only safety guards, and physical USB prerequisites.
- **Workbench UI & previews:** [workbench-ui.md](./features/workbench-ui.md) — `libreghub --render-preview <dir>` (7 PNGs including 200% DPI) and `cargo test -p app --test workbench_tests`.
- **G HUB import & local storage:** [ghub-import-and-storage.md](./features/ghub-import-and-storage.md) — `ghub_import`, `storage_roundtrip`, and `auto_switch_storage` integration suites.
- **Windows shell & physical hardware:** [windows-shell-and-hardware.md](./features/windows-shell-and-hardware.md) — `x86_64-pc-windows-gnu` release cross-compile and `objdump` zero-MinGW-DLL audit, plus explicit Windows 10/11 x64 and physical Logitech G USB prerequisites.

Driving rules:
- Use `--mock` for `libreghub-cli` and `libreghub-probe` on macOS. Never expect live USB discovery on macOS.
- Use `--json` for machine-checkable CLI and `--self-test` assertions; inspect stdout, stderr, and exit code together.
- Verify read-only and safety invariants by confirming zero write TX counts in `--self-test` and `cli_tests` rather than trusting error strings alone.
- Keep Windows-only live GUI/tray, `SetWinEventHook`, `WM_DEVICECHANGE`, `HKCU\...\Run`, `GetOpenFileNameW`, and physical HID++ 2.0 USB surfaces reported as `verified-unreachable` on macOS with their concrete prerequisite from the feature file. Never fake them with mocks.

## Evidence

Save proof artifacts under `/data/OpenBot/Shared/forge/verify/<run-id>/` (outside the repository working tree so nothing untracked enters git). Capture both the command invoked and the observable result:

- **Full repo gate:** save `pr-check.log` containing the complete output and exit status of `mac ./scripts/pr-check.sh`.
- **Self-test & probe:** save `selftest.json` (from `libreghub-probe --self-test --json`) and `probe-mock.json` (from `libreghub-probe --mock --json`). Confirm `"all_passed": true` and `"passed_count": 16`.
- **CLI actions:** save exact stdout, stderr, and exit code (for example `cli-list.json`, `cli-set-keys-fps.json`, `cli-usage-error.json` verifying exit code `2`).
- **Workbench previews:** copy the 7 rendered PNGs from `$SCRATCH_DIR/previews/` to `$PROOF_DIR/previews/` (`mouse.png`, `keyboard.png`, `headset.png`, `readonly.png`, `import-modal.png`, `tray-popover.png`, `mouse-200dpi.png`) and record non-zero byte sizes.
- **Windows cross-compile:** when proving Windows release artifacts, save `objdump-imports.txt` showing DLL imports for `libreghub.exe`, `libreghub-probe.exe`, and `libreghub-cli.exe` (zero `libgcc`/`libstdc++`/`libwinpthread` MinGW runtime DLLs).
- **Skip reporting:** for any Windows-only or physical-hardware sub-feature, log the attempted command (if applicable) and the unmet OS/hardware prerequisite.

Proof standards:
- Exercise the real CLI/binary entry points, not internal Rust helper mocks, whenever a binary exposes the path.
- Verify read-only dry runs and safety rejections actually skip writes (for example `total_write_commands == 0` / zero flash writes in self-test scenarios and `cli_tests`).
- Never store real device serial numbers or host usernames in shared proof files.

## Cleanup

No background daemon is spawned by macOS verification. Tear down only the scratch directory created by this run and never delete `$PROOF_DIR`:

```sh
rm -rf "$SCRATCH_DIR"
ls -lh "$PROOF_DIR"
```

After cleanup, verify the proof files still exist in `/data/OpenBot/Shared/forge/verify/<run-id>/` and that `git status --short` in the worktree is clean (or contains only intended PR edits). If an earlier iteration failed before finishing, still run `rm -rf "$SCRATCH_DIR"` so temporary PNGs or build scratch outputs do not pile up.

## Helpers

This skill ships no extra helper scripts. It drives the repository's existing executable script and workspace binaries directly:

- `scripts/pr-check.sh` — full repository, architecture boundary, `unsafe`/DFU safety guard, `cargo fmt`, `cargo clippy` (host + `x86_64-pc-windows-gnu`), `cargo test --workspace`, `libreghub-probe --self-test`, and `libreghub-cli` smoke checks (`mac ./scripts/pr-check.sh`).
- `libreghub-probe` — read-only diagnostic CLI and 14-scenario raw-wire self-test (`mac cargo run --quiet --bin libreghub-probe -- --self-test --json`).
- `libreghub-cli` — scriptable CLI (`mac cargo run --quiet --bin libreghub-cli -- --mock list --json`).
- `libreghub` — desktop binary with headless PNG preview renderer (`mac cargo run --quiet --bin libreghub -- --render-preview <dir>`).

For periodic upkeep of this skill and its feature map as LibreGHub evolves, run `/maintain-verification-skill` against `.agents/skills/verify-libreghub/`.
