//! High-level read-only entrypoints for importing Logitech G HUB settings.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use domain::{DomainError, ImportReport, ImportWarning};

use crate::ghub_import::ghub_mapper::map_ghub_json;
use crate::ghub_import::sqlite_reader::read_data_rows;
use crate::parse_json;

/// Returns the default Logitech G HUB `settings.db` path on Windows when `LOCALAPPDATA` is set.
#[must_use]
pub fn default_ghub_settings_db_path() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    if local_app_data.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(local_app_data)
            .join("LGHUB")
            .join("settings.db"),
    )
}

/// Imports Logitech G HUB settings strictly read-only from a SQLite 3 `settings.db` file.
pub fn import_settings_db(path: &Path) -> Result<ImportReport, DomainError> {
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

    let mut report = import_settings_json_with_label(raw_json, path.display().to_string())?;
    report.wal_detected = wal_detected;
    if older_row_count > 0 {
        report.skipped_count += older_row_count;
        report.warnings.insert(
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
        report.warnings.insert(
            0,
            ImportWarning::wal_sidecar(wal_path.display().to_string()),
        );
    }
    Ok(report)
}

/// Imports Logitech G HUB settings directly from an extracted UTF-8 JSON document.
pub fn import_settings_json(raw: &str) -> Result<ImportReport, DomainError> {
    import_settings_json_with_label(raw, "<json>".into())
}

fn import_settings_json_with_label(
    raw: &str,
    source_label: String,
) -> Result<ImportReport, DomainError> {
    let value = parse_json(raw)?;
    Ok(map_ghub_json(&value, source_label, raw.len()))
}

fn sibling_wal_path(db_path: &Path) -> PathBuf {
    let mut os = OsString::from(db_path.as_os_str());
    os.push("-wal");
    PathBuf::from(os)
}
