//! Atomic local JSON file-backed [`OnboardBackupStore`].

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use domain::{DomainError, OnboardBackupStore, ProfileBackup};

use crate::path_safety::{next_temp_path, sanitize_segment};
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

        let stem = format!("slot-{}-ts-{}", backup.slot, backup.captured_at_epoch_secs);
        let encoded = serialize_json(&backup_to_json(backup));
        let tmp_path = write_synced_temp_file(&dir, &stem, encoded.as_bytes())?;

        let mut seq: u64 = 0;
        let final_path = loop {
            let filename = format!("{stem}-{seq:04}.json");
            let candidate = dir.join(&filename);
            match fs::hard_link(&tmp_path, &candidate) {
                Ok(()) => {
                    let _ = fs::remove_file(&tmp_path);
                    break candidate;
                }
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {
                    seq = seq.saturating_add(1);
                }
                Err(err) => {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(DomainError::BackupFailed(format!(
                        "commit backup failed: {err}"
                    )));
                }
            }
        };

        sync_parent_dir(&dir)?;

        let readback = read_backup(&final_path).map_err(|err| {
            let _ = fs::remove_file(&final_path);
            DomainError::BackupFailed(format!("backup readback verification failed: {err}"))
        })?;
        if readback.device_id != backup.device_id
            || readback.slot != backup.slot
            || readback.captured_at_epoch_secs != backup.captured_at_epoch_secs
            || readback.raw_payload_hex != backup.raw_payload_hex
        {
            let _ = fs::remove_file(&final_path);
            return Err(DomainError::BackupFailed(
                "backup readback metadata or payload mismatch".into(),
            ));
        }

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

fn write_synced_temp_file(dir: &Path, stem: &str, bytes: &[u8]) -> Result<PathBuf, DomainError> {
    let tmp_path = next_temp_path(dir, stem);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .map_err(|err| DomainError::BackupFailed(format!("create temp file failed: {err}")))?;
    if let Err(err) = file
        .write_all(bytes)
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(DomainError::BackupFailed(format!(
            "write/sync temp file failed: {err}"
        )));
    }
    Ok(tmp_path)
}

#[cfg(unix)]
fn sync_parent_dir(dir: &Path) -> Result<(), DomainError> {
    fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|err| DomainError::BackupFailed(format!("sync backup dir failed: {err}")))
}

#[cfg(not(unix))]
fn sync_parent_dir(_dir: &Path) -> Result<(), DomainError> {
    Ok(())
}

fn read_backup(path: &Path) -> Result<ProfileBackup, DomainError> {
    let raw = fs::read_to_string(path)
        .map_err(|err| DomainError::Storage(format!("read backup failed: {err}")))?;
    let json = parse_json(&raw)?;
    backup_from_json(&json)
}
