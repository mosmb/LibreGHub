# G HUB import and local storage

The `data` crate provides a strictly read-only SQLite 3 importer for Logitech G HUB `settings.db` files, a 26-model device matcher, atomic local JSON profile/backup persistence, and atomic JSON persistence for per-app auto-switch rules.

## Sub-features

- `data-ghub-import` parses real SQLite 3 `settings.db` files read-only (single-page BLOB, multi-page overflow chains, interior B-tree multi-row selection of latest rowid, 4096/8192 page sizes, TEXT/reordered columns).
- `data-ghub-wal-and-safety` detects sibling `-wal` sidecar files without modifying them, rejects corrupt/truncated/missing-table/cyclic-overflow/oversized-allocation/`WITHOUT ROWID` databases, and rejects duplicate cell pointers or shared overflow pages.
- `data-device-matcher` resolves all 26 cataloged Logitech G models without overlap.
- `data-profile-backup-storage` round-trips profiles and backups as atomic JSON, preserves multiple backups within the same second, and rejects path traversal and corrupt JSON.
- `data-auto-switch-storage` validates process basenames and rules, round-trips auto-switch JSON strictly, defaults cleanly when missing, persists atomically, and rejects corrupt JSON.
- `data-win-file-dialog` (`verified-unreachable` on macOS) opens the native Windows `GetOpenFileNameW` file picker and resolves `%LOCALAPPDATA%\LGHUB\settings.db`. Prerequisite: Windows 10/11 x64 host (plus an existing G HUB `settings.db` for real-file import).

## How to get to it (user POV)

- In the Windows Workbench UI or tray menu, open the Import modal to pick a G HUB `settings.db` or JSON file via the native file dialog.
- On macOS, verify the importer, device matcher, and atomic storage engines directly via `cargo test -p data`.

## Driving it with verify-libreghub

Preconditions:

- `Doctor` in [SKILL.md](../SKILL.md) passed in the target worktree.
- `sqlite3` is available on the macOS host for the real SQLite database tests inside `ghub_import`.

- **Run G HUB import integration suite.** Run `mac cargo test -p data --test ghub_import`. Exit code is `0`; exercises real SQLite 3 databases, overflow pages, interior B-trees, WAL detection, malicious/corrupt DB rejection, JSON float parsing, and 26-model catalog matching.
- **Run profile and backup storage suite.** Run `mac cargo test -p data --test storage_roundtrip`. Exit code is `0`; verifies atomic writes, same-second backup preservation, path-traversal rejection, and RFC 8259 JSON escaping.
- **Run auto-switch storage suite.** Run `mac cargo test -p data --test auto_switch_storage`. Exit code is `0`; verifies process basename normalization, rule validation, strict JSON round-trip, and atomic persistence.
- **Windows file dialog & default path (Windows-only check).** On Windows 10/11 x64 with Logitech G HUB installed (or a fixture `settings.db`), open the Import modal and choose the file via `GetOpenFileNameW`. On macOS this UI entry point is `verified-unreachable`.

## Gotchas

- `ghub_import` is strictly read-only and warns when a `-wal` sidecar exists; it does not checkpoint or mutate the source database.
- `default_ghub_settings_db_path()` reads `LOCALAPPDATA` (`%LOCALAPPDATA%\LGHUB\settings.db`), which is unset in standard macOS shells.
- All `data` tests create and clean up unique temporary directories; do not commit fixture `.db` files into the repo.
