//! Atomic local JSON file store for [`AppPreferences`] (`preferences.json`).

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

use domain::DomainError;

use crate::path_safety::write_file_atomic;
use crate::{deserialize_app_preferences, serialize_app_preferences, AppPreferences};

/// Maximum accepted byte size for `preferences.json` (256 KiB).
pub const MAX_PREFERENCES_BYTES: u64 = 262_144;

/// Persists LibreGHub preferences locally as an atomically replaced JSON file.
#[derive(Debug, Clone)]
pub struct FilePreferencesStore {
    path: PathBuf,
}

impl FilePreferencesStore {
    /// Creates a new preferences store targeting `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the path of the underlying JSON preferences file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads and validates saved preferences; returns defaults when the file does not exist.
    pub fn load(&self) -> Result<AppPreferences, DomainError> {
        validate_store_path(&self.path)?;
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(AppPreferences::default()),
            Err(err) => {
                return Err(DomainError::Storage(format!(
                    "open preferences failed: {err}"
                )));
            }
        };
        let metadata = file
            .metadata()
            .map_err(|err| DomainError::Storage(format!("stat preferences failed: {err}")))?;
        if !metadata.is_file() {
            return Err(DomainError::Storage(
                "preferences path is not a regular file".into(),
            ));
        }
        let mut buf = Vec::new();
        file.take(MAX_PREFERENCES_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|err| DomainError::Storage(format!("read preferences failed: {err}")))?;
        if buf.len() as u64 > MAX_PREFERENCES_BYTES {
            return Err(DomainError::Storage(format!(
                "preferences file exceeds maximum {MAX_PREFERENCES_BYTES} bytes"
            )));
        }
        let raw = String::from_utf8(buf).map_err(|err| {
            DomainError::Storage(format!("preferences file is not valid UTF-8: {err}"))
        })?;
        deserialize_app_preferences(&raw)
    }

    /// Atomically writes validated preferences to disk.
    pub fn save(&mut self, prefs: &AppPreferences) -> Result<(), DomainError> {
        validate_store_path(&self.path)?;
        prefs.validate()?;
        let encoded = serialize_app_preferences(prefs);
        if encoded.len() as u64 > MAX_PREFERENCES_BYTES {
            return Err(DomainError::Storage(format!(
                "encoded preferences ({} bytes) exceed maximum {MAX_PREFERENCES_BYTES} bytes",
                encoded.len()
            )));
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    DomainError::Storage(format!("create preferences dir failed: {err}"))
                })?;
            }
        }
        write_file_atomic(&self.path, encoded.as_bytes(), DomainError::Storage)
    }
}

fn validate_store_path(path: &Path) -> Result<(), DomainError> {
    if path.as_os_str().is_empty() {
        return Err(DomainError::Validation(
            "preferences path must not be empty".into(),
        ));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(DomainError::Validation(
            "preferences path must not contain parent traversal ('..')".into(),
        ));
    }
    Ok(())
}
