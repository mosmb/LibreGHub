//! High-level read-only entrypoints for importing Logitech G HUB settings.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use domain::{DomainError, FullImportReport, ImportReport, ImportWarning};

use crate::ghub_import::ghub_mapper::{map_ghub_json, map_ghub_json_full};
use crate::ghub_import::sqlite_reader::read_data_rows;
use crate::parse_json;

/// Resolves Logitech G HUB's default `settings.db` location for the given OS and environment.
#[must_use]
pub fn resolve_ghub_settings_db_path(
    os: &str,
    local_app_data: Option<&OsStr>,
    home: Option<&OsStr>,
) -> Option<PathBuf> {
    match os {
        "windows" => local_app_data
            .filter(|v| !v.is_empty())
            .map(|dir| PathBuf::from(dir).join("LGHUB").join("settings.db")),
        "macos" => home.filter(|v| !v.is_empty()).map(|dir| {
            PathBuf::from(dir)
                .join("Library")
                .join("Application Support")
                .join("LGHUB")
                .join("settings.db")
        }),
        _ => None,
    }
}

/// Returns the default Logitech G HUB `settings.db` path on Windows and macOS when available.
#[must_use]
pub fn default_ghub_settings_db_path() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA");
    let home = std::env::var_os("HOME");
    resolve_ghub_settings_db_path(
        std::env::consts::OS,
        local_app_data.as_deref(),
        home.as_deref(),
    )
}

/// Imports Logitech G HUB settings strictly read-only from a SQLite 3 `settings.db` file.
pub fn import_settings_db(path: &Path) -> Result<ImportReport, DomainError> {
    Ok(import_settings_db_full(path)?.report)
}

/// Imports the full parity bundle (profiles, macros, per-key RGB, EQ, auto-switch rules) read-only.
pub fn import_settings_db_full(path: &Path) -> Result<FullImportReport, DomainError> {
    let wal_path = sibling_wal_path(path);
    let wal_detected = wal_path.try_exists().unwrap_or(false);

    let mut rows = read_data_rows(path)?;
    if rows.is_empty() {
        return Err(DomainError::Storage(
            "DATA table contains no non-null FILE payload".into(),
        ));
    }

    rows.sort_by_key(|row| row.rowid);
    let older_row_count = rows.len().saturating_sub(1);
    let latest = rows
        .pop()
        .ok_or_else(|| DomainError::Storage("DATA table contains no FILE payload".into()))?;

    let raw_json = std::str::from_utf8(&latest.payload)
        .map_err(|_| DomainError::Storage("DATA.FILE payload is not valid UTF-8 JSON".into()))?;

    let mut bundle = import_settings_json_full_with_label(raw_json, path.display().to_string())?;
    bundle.report.wal_detected = wal_detected;
    if older_row_count > 0 {
        bundle.report.skipped_count += older_row_count;
        bundle.report.warnings.insert(
            0,
            ImportWarning::skipped_entry(
                format!(
                    "Skipped {older_row_count} older snapshot row(s) in DATA table; imported latest rowid {}.",
                    latest.rowid
                ),
                Some(path.display().to_string()),
            ),
        );
    }
    if wal_detected {
        bundle.report.warnings.insert(
            0,
            ImportWarning::wal_sidecar(wal_path.display().to_string()),
        );
    }
    Ok(bundle)
}

/// Imports Logitech G HUB settings directly from an extracted UTF-8 JSON document.
pub fn import_settings_json(raw: &str) -> Result<ImportReport, DomainError> {
    let value = parse_json(raw)?;
    Ok(map_ghub_json(&value, "<json>".into(), raw.len()))
}

/// Imports the full parity bundle directly from an extracted UTF-8 JSON document.
pub fn import_settings_json_full(raw: &str) -> Result<FullImportReport, DomainError> {
    import_settings_json_full_with_label(raw, "<json>".into())
}

fn import_settings_json_full_with_label(
    raw: &str,
    source_label: String,
) -> Result<FullImportReport, DomainError> {
    let value = parse_json(raw)?;
    Ok(map_ghub_json_full(&value, source_label, raw.len()))
}

fn sibling_wal_path(db_path: &Path) -> PathBuf {
    let mut os = OsString::from(db_path.as_os_str());
    os.push("-wal");
    PathBuf::from(os)
}
