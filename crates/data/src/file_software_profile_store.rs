//! Atomic, path-traversal-hardened local file store for [`SoftwareProfile`] records.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

use domain::{DomainError, SoftwareProfile, SoftwareProfileStore};

use crate::path_safety::write_file_atomic;
use crate::{deserialize_software_profiles, serialize_software_profiles};

/// Maximum accepted byte size for `software_profiles.json` (4 MiB).
pub const MAX_SOFTWARE_PROFILES_BYTES: u64 = 4_194_304;

/// Persists unlimited local software profiles as a single atomically replaced JSON file.
#[derive(Debug, Clone)]
pub struct FileSoftwareProfileStore {
    path: PathBuf,
}

impl FileSoftwareProfileStore {
    /// Creates a new file-backed software profile store targeting `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the path of the underlying JSON store file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl SoftwareProfileStore for FileSoftwareProfileStore {
    fn load_profiles(&self) -> Result<Vec<SoftwareProfile>, DomainError> {
        validate_store_path(&self.path)?;
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => {
                return Err(DomainError::Storage(format!(
                    "open software profiles failed: {err}"
                )));
            }
        };
        let metadata = file
            .metadata()
            .map_err(|err| DomainError::Storage(format!("stat software profiles failed: {err}")))?;
        if !metadata.is_file() {
            return Err(DomainError::Storage(
                "software profiles path is not a regular file".into(),
            ));
        }
        let mut buf = Vec::new();
        file.take(MAX_SOFTWARE_PROFILES_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|err| DomainError::Storage(format!("read software profiles failed: {err}")))?;
        if buf.len() as u64 > MAX_SOFTWARE_PROFILES_BYTES {
            return Err(DomainError::Storage(format!(
                "software profiles file exceeds maximum {MAX_SOFTWARE_PROFILES_BYTES} bytes"
            )));
        }
        let raw = String::from_utf8(buf).map_err(|err| {
            DomainError::Storage(format!("software profiles file is not valid UTF-8: {err}"))
        })?;
        deserialize_software_profiles(&raw)
    }

    fn save_profiles(&mut self, profiles: &[SoftwareProfile]) -> Result<(), DomainError> {
        validate_store_path(&self.path)?;
        let mut seen = HashSet::with_capacity(profiles.len());
        for profile in profiles {
            profile.validate()?;
            if !seen.insert(profile.id.as_str()) {
                return Err(DomainError::Validation(format!(
                    "duplicate software profile id '{}'",
                    profile.id
                )));
            }
        }
        let encoded = serialize_software_profiles(profiles);
        if encoded.len() as u64 > MAX_SOFTWARE_PROFILES_BYTES {
            return Err(DomainError::Storage(format!(
                "encoded software profiles ({} bytes) exceed maximum {MAX_SOFTWARE_PROFILES_BYTES} bytes",
                encoded.len()
            )));
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    DomainError::Storage(format!("create software profiles dir failed: {err}"))
                })?;
            }
        }
        write_file_atomic(&self.path, encoded.as_bytes(), DomainError::Storage)
    }
}

fn validate_store_path(path: &Path) -> Result<(), DomainError> {
    if path.as_os_str().is_empty() {
        return Err(DomainError::Validation(
            "software profiles path must not be empty".into(),
        ));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(DomainError::Validation(
            "software profiles path must not contain parent traversal ('..')".into(),
        ));
    }
    Ok(())
}
