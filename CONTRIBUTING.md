# Contributing to LibreGHub

Thank you for helping build an open-source, native Rust replacement for Logitech G HUB on Windows, macOS, and Linux. LibreGHub is Pre-V1 (`v0.6.0`), so documentation, device compatibility reports, packaging improvements, protocol notes, and clean pull requests all help move the project toward `v1.0.0`.

Read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before participating and [SECURITY.md](SECURITY.md) before investigating hardware protocol behavior.

## Local-first workflow and no CI minutes

LibreGHub does not use GitHub Actions or any hosted CI runner. Never add files under `.github/workflows/`. Every check runs locally on your machine through `./scripts/pr-check.sh`.

## Making a change

1. Fork the repository and create a branch from the latest `main`.
2. Keep the branch focused on one clear change.
3. Run `./scripts/pr-check.sh` from the repository root and confirm it exits with code `0`.
4. Commit with a clear Conventional Commits message in the form `type(scope): subject`.
5. Rebase on `origin/main` before opening your pull request so history stays linear.
6. Open a pull request using the checklist in [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md).

Do not push directly to `main`. Write all repository files, code, docs, and commit messages in English.

## Pull request expectations

- Include exact verification output from `./scripts/pr-check.sh` in the pull request description.
- Label performance, memory, and latency targets as targets unless you include reproducible measurements from real runs.
- Respect the clean crate boundaries described in [AGENTS.md](AGENTS.md) once the Rust workspace lands.
- Do not add firmware update commands, DFU flashing code, telemetry, or cloud account integrations.
- Do not commit secrets, personal device serial numbers, or raw capture files containing host metadata.

## Submitting Logitech G device information safely

To help prioritize peripheral support, fill out the [device support form](https://github.com/mosmb/LibreGHub/issues/new?template=device_support.yml). Include:

- Exact Logitech G model name (for example, `G PRO X SUPERLIGHT 2`).
- USB vendor ID and product ID in hex (for example, `046D:C547`).
- Connection modes you use (USB wired, LIGHTSPEED wireless receiver, or Bluetooth).
- Features you need (DPI stages, polling rate up to 8 kHz, onboard profiles, buttons, macros, LIGHTSYNC RGB, or battery status).

Follow these safety rules when gathering device details:

1. Never send firmware update or DFU commands while inspecting a device.
2. Remove serial numbers, account names, and host identifiers before pasting any output into an issue.
3. Read-only descriptors (VID, PID, interface list, and HID++ feature IDs) are safe to share.

If you find a bug or want to suggest a feature, use the [bug report form](https://github.com/mosmb/LibreGHub/issues/new?template=bug_report.yml) or the [feature request form](https://github.com/mosmb/LibreGHub/issues/new?template=feature_request.yml).

## Related documents

- [README.md](README.md) covers project scope, roadmap, and architecture.
- [AGENTS.md](AGENTS.md) documents engineering rules and invariants.
- [SECURITY.md](SECURITY.md) covers vulnerability reporting and hardware safety.
- [CHANGELOG.md](CHANGELOG.md) tracks unreleased and future changes.
