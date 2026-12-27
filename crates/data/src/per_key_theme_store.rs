//! Atomic local JSON file store for user-authored [`CustomPerKeyTheme`] presets.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

use domain::{CustomPerKeyTheme, DomainError};

use crate::path_safety::write_file_atomic;
use crate::{deserialize_per_key_themes, serialize_per_key_themes};

/// Maximum accepted byte size for `per_key_themes.json` (1 MiB).
pub const MAX_PER_KEY_THEMES_BYTES: u64 = 1_048_576;

/// Persists custom per-key RGB themes as a single atomically replaced JSON file.
#[derive(Debug, Clone)]
pub struct FilePerKeyThemeStore {
    path: PathBuf,
}

impl FilePerKeyThemeStore {
    /// Creates a new file-backed theme store targeting `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the path of the underlying JSON theme store file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads and validates all saved custom per-key themes; returns empty when absent.
    pub fn load_themes(&self) -> Result<Vec<CustomPerKeyTheme>, DomainError> {
        validate_store_path(&self.path)?;
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => {
                return Err(DomainError::Storage(format!(
                    "open per-key themes failed: {err}"
                )));
            }
        };
        let metadata = file
            .metadata()
            .map_err(|err| DomainError::Storage(format!("stat per-key themes failed: {err}")))?;
        if !metadata.is_file() {
            return Err(DomainError::Storage(
                "per-key themes path is not a regular file".into(),
            ));
        }
        let mut buf = Vec::new();
        file.take(MAX_PER_KEY_THEMES_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|err| DomainError::Storage(format!("read per-key themes failed: {err}")))?;
        if buf.len() as u64 > MAX_PER_KEY_THEMES_BYTES {
            return Err(DomainError::Storage(format!(
                "per-key themes file exceeds maximum {MAX_PER_KEY_THEMES_BYTES} bytes"
            )));
        }
        let raw = String::from_utf8(buf).map_err(|err| {
            DomainError::Storage(format!("per-key themes file is not valid UTF-8: {err}"))
        })?;
        deserialize_per_key_themes(&raw)
    }

    /// Atomically writes a validated list of custom per-key themes to disk.
    pub fn save_themes(&mut self, themes: &[CustomPerKeyTheme]) -> Result<(), DomainError> {
        validate_store_path(&self.path)?;
        let mut seen = std::collections::HashSet::with_capacity(themes.len());
        for theme in themes {
            let key = theme.name().to_ascii_lowercase();
            if !seen.insert(key) {
                return Err(DomainError::Validation(format!(
                    "duplicate custom per-key theme name '{}'",
                    theme.name()
                )));
            }
        }
        let encoded = serialize_per_key_themes(themes);
        if encoded.len() as u64 > MAX_PER_KEY_THEMES_BYTES {
            return Err(DomainError::Storage(format!(
                "encoded per-key themes ({} bytes) exceed maximum {MAX_PER_KEY_THEMES_BYTES} bytes",
                encoded.len()
            )));
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    DomainError::Storage(format!("create per-key themes dir failed: {err}"))
                })?;
            }
        }
        write_file_atomic(&self.path, encoded.as_bytes(), DomainError::Storage)
    }

    /// Inserts or replaces a custom theme by case-insensitive name and saves atomically.
    pub fn upsert_theme(&mut self, theme: CustomPerKeyTheme) -> Result<(), DomainError> {
        let mut themes = self.load_themes()?;
        if let Some(existing) = themes
            .iter_mut()
            .find(|item| item.name().eq_ignore_ascii_case(theme.name()))
        {
            *existing = theme;
        } else {
            themes.push(theme);
        }
        self.save_themes(&themes)
    }

    /// Removes a custom theme by case-insensitive name, returning `true` if removed.
    pub fn remove_theme(&mut self, name: &str) -> Result<bool, DomainError> {
        let mut themes = self.load_themes()?;
        let before = themes.len();
        themes.retain(|item| !item.name().eq_ignore_ascii_case(name.trim()));
        if themes.len() == before {
            return Ok(false);
        }
        self.save_themes(&themes)?;
        Ok(true)
    }

    /// Looks up a saved custom theme by case-insensitive name.
    pub fn find_theme(&self, name: &str) -> Result<Option<CustomPerKeyTheme>, DomainError> {
        let needle = name.trim();
        let themes = self.load_themes()?;
        Ok(themes
            .into_iter()
            .find(|item| item.name().eq_ignore_ascii_case(needle)))
    }
}

fn validate_store_path(path: &Path) -> Result<(), DomainError> {
    if path.as_os_str().is_empty() {
        return Err(DomainError::Validation(
            "per-key themes path must not be empty".into(),
        ));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(DomainError::Validation(
            "per-key themes path must not contain parent traversal ('..')".into(),
        ));
    }
    Ok(())
}
