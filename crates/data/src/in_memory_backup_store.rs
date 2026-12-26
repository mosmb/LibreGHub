//! In-memory [`OnboardBackupStore`] implementation for deterministic tests and smoke runs.

use domain::{DomainError, OnboardBackupStore, ProfileBackup};

/// Stores onboard profile backups in memory with optional failure injection.
#[derive(Debug, Default)]
pub struct InMemoryBackupStore {
    backups: Vec<ProfileBackup>,
    fail_next_save: Option<String>,
}

impl InMemoryBackupStore {
    /// Creates an empty in-memory backup store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures the next `save_backup` call to fail with the given message.
    pub fn fail_next_save_with(&mut self, reason: impl Into<String>) {
        self.fail_next_save = Some(reason.into());
    }

    /// Returns all captured backups across devices.
    #[must_use]
    pub fn all_backups(&self) -> &[ProfileBackup] {
        &self.backups
    }
}

impl OnboardBackupStore for InMemoryBackupStore {
    fn save_backup(&mut self, backup: &ProfileBackup) -> Result<(), DomainError> {
        if let Some(reason) = self.fail_next_save.take() {
            return Err(DomainError::BackupFailed(reason));
        }
        self.backups.push(backup.clone());
        Ok(())
    }

    fn list_backups(&self, device_id: &str) -> Result<Vec<ProfileBackup>, DomainError> {
        Ok(self
            .backups
            .iter()
            .filter(|b| b.device_id == device_id)
            .cloned()
            .collect())
    }

    fn latest_backup(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<ProfileBackup>, DomainError> {
        Ok(self
            .backups
            .iter()
            .rev()
            .find(|b| b.device_id == device_id && b.slot == slot)
            .cloned())
    }
}
