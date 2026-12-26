//! Atomic local JSON file-backed [`ProfileRepository`].

use std::fs;
use std::path::{Path, PathBuf};

use domain::{DomainError, OnboardProfile, ProfileRepository};

use crate::{parse_json, profile_from_json, profile_to_json, serialize_json};

/// Persists device profiles locally as JSON files under a root directory.
#[derive(Debug, Clone)]
pub struct FileProfileRepository {
    root_dir: PathBuf,
}

impl FileProfileRepository {
    /// Creates a new profile repository rooted at `root_dir`.
    #[must_use]
    pub fn new(root_dir: impl Into<PathBuf>) -> Self {
        Self {
            root_dir: root_dir.into(),
        }
    }

    fn device_dir(&self, device_id: &str) -> Result<PathBuf, DomainError> {
        let valid = !device_id.is_empty()
            && device_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !valid {
            return Err(DomainError::Validation(format!(
                "invalid device id segment '{device_id}'"
            )));
        }
        Ok(self.root_dir.join(device_id))
    }
}

impl ProfileRepository for FileProfileRepository {
    fn save_profile(
        &mut self,
        device_id: &str,
        profile: &OnboardProfile,
    ) -> Result<(), DomainError> {
        let dir = self.device_dir(device_id)?;
        fs::create_dir_all(&dir)
            .map_err(|err| DomainError::Storage(format!("create profile dir failed: {err}")))?;

        let filename = format!("profile-slot-{}.json", profile.slot);
        let final_path = dir.join(&filename);
        let tmp_path = dir.join(format!("{filename}.tmp"));
        let encoded = serialize_json(&profile_to_json(profile));

        fs::write(&tmp_path, encoded.as_bytes())
            .map_err(|err| DomainError::Storage(format!("write temp profile failed: {err}")))?;
        fs::rename(&tmp_path, &final_path)
            .map_err(|err| DomainError::Storage(format!("commit profile failed: {err}")))?;
        Ok(())
    }

    fn load_profile(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<OnboardProfile>, DomainError> {
        let path = self
            .device_dir(device_id)?
            .join(format!("profile-slot-{slot}.json"));
        if !path.exists() {
            return Ok(None);
        }
        read_profile(&path).map(Some)
    }

    fn list_profiles(&self, device_id: &str) -> Result<Vec<OnboardProfile>, DomainError> {
        let dir = self.device_dir(device_id)?;
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|err| DomainError::Storage(format!("read profile dir failed: {err}")))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        entries.sort();

        entries.iter().map(|path| read_profile(path)).collect()
    }
}

fn read_profile(path: &Path) -> Result<OnboardProfile, DomainError> {
    let raw = fs::read_to_string(path)
        .map_err(|err| DomainError::Storage(format!("read profile failed: {err}")))?;
    let json = parse_json(&raw)?;
    profile_from_json(&json)
}
