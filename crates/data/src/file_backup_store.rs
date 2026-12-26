//! Atomic local JSON file-backed [`OnboardBackupStore`].

use std::fs;
use std::path::{Path, PathBuf};

use domain::{DomainError, OnboardBackupStore, ProfileBackup};

use crate::{backup_from_json, backup_to_json, parse_json, serialize_json};

/// Persists onboard memory backups as local JSON files under a root directory.
#[derive(Debug, Clone)]
pub struct FileBackupStore {
    root_dir: PathBuf,
}

impl FileBackupStore {
    /// Creates a new backup store rooted at `root_dir`.
    #[must_use]
    pub fn new(root_dir: impl Into<PathBuf>) -> Self {
        Self {
            root_dir: root_dir.into(),
        }
    }

    fn device_dir(&self, device_id: &str) -> Result<PathBuf, DomainError> {
        sanitize_segment(device_id)?;
        Ok(self.root_dir.join(device_id))
    }
}

impl OnboardBackupStore for FileBackupStore {
    fn save_backup(&mut self, backup: &ProfileBackup) -> Result<(), DomainError> {
        let dir = self.device_dir(&backup.device_id)?;
        fs::create_dir_all(&dir)
            .map_err(|err| DomainError::BackupFailed(format!("create dir failed: {err}")))?;

        let filename = format!(
            "slot-{}-ts-{}.json",
            backup.slot, backup.captured_at_epoch_secs
        );
        let final_path = dir.join(&filename);
        let tmp_path = dir.join(format!("{filename}.tmp"));
        let encoded = serialize_json(&backup_to_json(backup));

        fs::write(&tmp_path, encoded.as_bytes())
            .map_err(|err| DomainError::BackupFailed(format!("write temp backup failed: {err}")))?;
        fs::rename(&tmp_path, &final_path)
            .map_err(|err| DomainError::BackupFailed(format!("commit backup failed: {err}")))?;
        Ok(())
    }

    fn list_backups(&self, device_id: &str) -> Result<Vec<ProfileBackup>, DomainError> {
        let dir = self.device_dir(device_id)?;
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|err| DomainError::Storage(format!("read backup dir failed: {err}")))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        entries.sort();

        entries.iter().map(|path| read_backup(path)).collect()
    }

    fn latest_backup(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<ProfileBackup>, DomainError> {
        let mut matching: Vec<ProfileBackup> = self
            .list_backups(device_id)?
            .into_iter()
            .filter(|b| b.slot == slot)
            .collect();
        matching.sort_by_key(|b| b.captured_at_epoch_secs);
        Ok(matching.pop())
    }
}

fn read_backup(path: &Path) -> Result<ProfileBackup, DomainError> {
    let raw = fs::read_to_string(path)
        .map_err(|err| DomainError::Storage(format!("read backup failed: {err}")))?;
    let json = parse_json(&raw)?;
    backup_from_json(&json)
}

fn sanitize_segment(segment: &str) -> Result<(), DomainError> {
    let valid = !segment.is_empty()
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return Err(DomainError::Validation(format!(
            "invalid device id segment '{segment}'"
        )));
    }
    Ok(())
}
