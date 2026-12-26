//! Port for mandatory pre-write onboard memory profile backups.

use crate::{DomainError, ProfileBackup};

/// Persistence port invoked before every onboard memory write.
pub trait OnboardBackupStore {
    /// Saves a backup snapshot durably. Returning `Err` aborts the write.
    fn save_backup(&mut self, backup: &ProfileBackup) -> Result<(), DomainError>;

    /// Lists all backups stored for a given device ID.
    fn list_backups(&self, device_id: &str) -> Result<Vec<ProfileBackup>, DomainError>;

    /// Returns the most recent backup for a device slot, if present.
    fn latest_backup(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<ProfileBackup>, DomainError>;
}
