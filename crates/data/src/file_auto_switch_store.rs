//! Atomic local JSON file-backed [`AutoSwitchStore`].

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use domain::{AutoSwitchConfig, AutoSwitchStore, DomainError};

use crate::path_safety::write_file_atomic;
use crate::{deserialize_auto_switch_config, serialize_auto_switch_config};

/// Persists auto-switch configuration locally as a single atomically replaced JSON file.
#[derive(Debug, Clone)]
pub struct FileAutoSwitchStore {
    path: PathBuf,
}

impl FileAutoSwitchStore {
    /// Creates a new file-backed store targeting `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the path of the underlying JSON configuration file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl AutoSwitchStore for FileAutoSwitchStore {
    fn load_config(&self) -> Result<AutoSwitchConfig, DomainError> {
        match fs::read_to_string(&self.path) {
            Ok(raw) => deserialize_auto_switch_config(&raw),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(AutoSwitchConfig::default()),
            Err(err) => Err(DomainError::Storage(format!(
                "read auto-switch config failed: {err}"
            ))),
        }
    }

    fn save_config(&mut self, config: &AutoSwitchConfig) -> Result<(), DomainError> {
        for rule in &config.rules {
            rule.validate()?;
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    DomainError::Storage(format!("create auto-switch config dir failed: {err}"))
                })?;
            }
        }
        let encoded = serialize_auto_switch_config(config);
        write_file_atomic(&self.path, encoded.as_bytes(), DomainError::Storage)
    }
}
