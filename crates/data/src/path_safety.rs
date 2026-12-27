//! Safe path segment validation and unique atomic file helpers for local storage.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use domain::DomainError;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Validates a single directory/file name segment against traversal and Windows reserved names.
pub(crate) fn sanitize_segment(segment: &str) -> Result<(), DomainError> {
    let valid_chars = !segment.is_empty()
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid_chars || is_windows_reserved_name(segment) {
        return Err(DomainError::Validation(format!(
            "invalid device id segment '{segment}'"
        )));
    }
    Ok(())
}

/// Returns a process-unique temporary file path in `dir`.
pub(crate) fn next_temp_path(dir: &Path, stem: &str) -> PathBuf {
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("{stem}.{pid}.{seq}.tmp"))
}

/// Writes `bytes` to a unique temp file in `dir` and returns the temp file path.
///
/// The caller owns committing (via rename or hard_link) and removing the temp file on failure.
pub(crate) fn write_temp_file<F>(
    dir: &Path,
    stem: &str,
    bytes: &[u8],
    map_err: F,
) -> Result<PathBuf, DomainError>
where
    F: Fn(String) -> DomainError,
{
    let tmp_path = next_temp_path(dir, stem);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .map_err(|err| map_err(format!("create temp file failed: {err}")))?;
    if let Err(err) = file.write_all(bytes).and_then(|()| file.flush()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(map_err(format!("write temp file failed: {err}")));
    }
    Ok(tmp_path)
}

/// Atomically replaces `final_path` with `bytes`, cleaning up the temp file on any error.
pub fn write_file_atomic<F>(final_path: &Path, bytes: &[u8], map_err: F) -> Result<(), DomainError>
where
    F: Fn(String) -> DomainError,
{
    let parent = final_path
        .parent()
        .ok_or_else(|| map_err("target path has no parent directory".into()))?;
    let dir = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let stem = final_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("tmp");
    let tmp_path = write_temp_file(dir, stem, bytes, &map_err)?;
    if let Err(err) = fs::rename(&tmp_path, final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(map_err(format!("commit file failed: {err}")));
    }
    Ok(())
}

fn is_windows_reserved_name(segment: &str) -> bool {
    let upper = segment.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || is_numbered_device(&upper, "COM")
        || is_numbered_device(&upper, "LPT")
}

fn is_numbered_device(upper: &str, prefix: &str) -> bool {
    upper.strip_prefix(prefix).is_some_and(|rest| {
        rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() && rest.as_bytes()[0] != b'0'
    })
}
