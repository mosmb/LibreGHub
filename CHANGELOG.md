# Changelog

All notable changes to LibreGHub will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

No release binaries exist yet. LibreGHub is Pre-V1.

## [Unreleased]

### Added

- Flagship `README.md` covering Pre-V1 status, comparison targets against Logitech G HUB, feature roadmap, hardware safety pledge, planned architecture diagram, and trademark disclaimer.
- Community and governance documents: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `AGENTS.md`, and `.gitignore`.
- Structured GitHub issue forms (`bug_report.yml`, `device_support.yml`, `feature_request.yml`, `config.yml`) and `.github/PULL_REQUEST_TEMPLATE.md` with no GitHub Actions workflows.
- Local verification script `scripts/pr-check.sh` checking required files, absence of `.github/workflows`, YAML issue templates, relative markdown links, and future Cargo checks when `Cargo.toml` exists.
