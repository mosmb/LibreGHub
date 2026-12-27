# Workbench UI and previews

The pure-Rust Workbench UI renders device controls, interactive vector schematics, read-only safety banners, the G HUB import modal, tray popover, automation auto-switch card, and `0x8081` per-key RGB presets, and exports 7 deterministic headless PNG screenshots via `--render-preview <dir>`.

## Sub-features

- `wb-render-preview` writes all 7 Workbench PNG previews (`mouse.png`, `keyboard.png`, `headset.png`, `readonly.png`, `import-modal.png`, `tray-popover.png`, `mouse-200dpi.png`) headlessly with zero windowing system required.
- `wb-device-controls` switches across mouse, keyboard, and headset views, enforces DPI slider dragging up to 25600 DPI with non-ellipsis numeric readouts, renders `LINK X/Y` + split Y slider + `LOD` pills on `0x2202` mice, renders `HARDWARE EQ (0x8310)` preset/band controls and `AUTO POWER OFF (0x1F20)` pills on headsets, renders `Restore Latest` / `Export JSON` / `Import JSON` on onboard cards, and clips scrolled control hit-testing to the controls pane.
- `wb-safety-and-backup` enforces backup-before-write and revert, locks all write controls in read-only mode, writes valid CRC sectors on format-3 mice, and skips flash writes on format-4 keyboards and Host-mode DPI sync.
- `wb-tray-and-automation` tests tray popover quick actions, battery refresh ticks, dynamic tray badge selection (lowest battery), foreground auto-switch dedup/restore/read-only blocking, automation card hit-testing, and startup menu toggle state.
- `wb-live-win32-window` (`verified-unreachable` on macOS) renders the interactive Win32 GDI/DWM window, ClearType text, and tray popover via `win32-shell`. Prerequisite: Windows 10/11 x64 host with desktop session.

## How to get to it (user POV)

- Run `libreghub --render-preview <dir>` to generate all 7 verification PNGs headlessly on macOS or Windows.
- On Windows, run `libreghub.exe` (or `libreghub.exe --mock` / `--minimized`) to open the interactive desktop window and system tray icon.

## Driving it with verify-libreghub

Preconditions:

- `Doctor` in [SKILL.md](../SKILL.md) passed in the target worktree.
- `$SCRATCH_DIR` and `$PROOF_DIR` exist.

- **Render all 7 headless previews.** Invoke the real binary entrypoint. Run `mac cargo run --quiet --bin libreghub -- --render-preview "$SCRATCH_DIR/previews" && mkdir -p "$PROOF_DIR/previews" && cp "$SCRATCH_DIR/previews/"*.png "$PROOF_DIR/previews/" && ls -lh "$PROOF_DIR/previews/"`. Exit code is `0`; prints all 7 file paths (`mouse.png`, `keyboard.png`, `headset.png`, `readonly.png`, `import-modal.png`, `tray-popover.png`, `mouse-200dpi.png`), each non-empty.
- **Run Workbench controller and view-model tests.** Run `mac cargo test -p app --test workbench_tests -p ui --test view_models`. Exit code is `0`; covers backup-before-write, read-only lock, device switching, 200% DPI layout, scrolled hit clipping, Path A/B write isolation, auto-switch dedup/restore, tray badge, and automation card hits.
- **Verify missing `--render-preview` argument fails cleanly.** Run `mac cargo run --quiet --bin libreghub -- --render-preview; echo "exit=$?"`. Exits non-zero with `Error: --render-preview requires a directory argument.` on stderr.
- **Live Win32 desktop shell (Windows-only check).** Launch `libreghub.exe --mock` on Windows 10/11 x64 and verify window rendering, DPI scaling, tray popover, and mouse/keyboard interaction. On macOS this path is `verified-unreachable`; running `libreghub --mock` without `--render-preview` fails with an unsupported-platform error from `win32-shell`.

## Gotchas

- Always write preview PNGs to `$SCRATCH_DIR/previews` (under `/data/OpenBot/Shared/`, not `/tmp`, so both the Linux container and macOS `mac` commands see the same files) and copy desired proof PNGs to `$PROOF_DIR/previews`; never write PNGs inside the repo working tree.
- Do not confuse `--render-preview` PNGs with live Windows GDI/DWM window verification: `--render-preview` rasterizes with the built-in pure-Rust vector font and framebuffer, whereas Windows uses native ClearType/DWM windowing (`win32_gui.rs`).
- `mouse-200dpi.png` renders at `dpi_scale: 2.0` (`1040x1460` logical canvas) to catch stacked layout panics and clipping.
