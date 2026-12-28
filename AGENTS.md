# AGENTS.md

Instructions for AI coding agents and automated contributors working in `mosmb/LibreGHub`.

## Project overview

LibreGHub is a Pre-V1 (`v0.7.0`), native Rust open-source replacement for Logitech G HUB across Windows, macOS, and Linux. It talks directly to Logitech G mice, keyboards, and headsets over USB HID++ 2.0 with no account, no cloud sync, and no telemetry.

Do not invent fake benchmark results or claim unverified physical-hardware tests passed. Label unmeasured goals clearly as design targets.

## Architecture boundaries

The Rust workspace enforces strict layered dependencies:

- `ui -> domain <- data`
- `hidpp -> domain`
- `core-designsystem` holds design tokens, theme, typography, motion, and reusable domain-free UI components.
- `app` is the composition root that wires concrete transports and storage into `ui`.
- Keep one primary domain type or responsibility per file.
- Crate roots (`lib.rs`) export modules only. Do not place logic in crate roots.

## Hardware safety invariants

These rules are non-negotiable:

1. Never implement, expose, or call firmware update, bootloader, or DFU flashing commands.
2. Validate HID++ 2.0 feature discovery and exact packet lengths before every write.
3. Read and back up onboard memory profiles locally before writing changes.
4. Refuse writes to unrecognized feature IDs and fall back to read-only mode when verification fails.

## Verification

Run the local check script before committing or opening a pull request:

```sh
./scripts/pr-check.sh
```

`scripts/pr-check.sh` runs fast local validation (required files, absence of `.github/workflows`, YAML issue templates, packaging manifests/scripts, relative markdown links, crate boundary and hardware-safety static guards, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `libreghub-probe --self-test`, and `libreghub-cli` smoke checks).

## Git and pull request rules

- Never create `.github/workflows/` or any GitHub Actions file. All verification runs locally.
- Never push directly to `main` and never merge your own pull request.
- Open pull requests as drafts unless explicitly instructed otherwise.
- Integrate pull requests with merge commits (`gh pr merge <n> --merge --delete-branch --match-head-commit <sha>`) so merged branches prune cleanly.
- Use Conventional Commits: `type(scope): subject`.
- Write all repository files, comments, docs, and commit messages in English.
- Keep claims honest and include the trademark disclaimer wherever the project is introduced.
