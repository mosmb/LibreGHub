//! Scoped [`OnboardBackupStore`] adapter normalizing backup `device_id` to canonical IDs.

use domain::{DomainError, OnboardBackupStore, ProfileBackup};

/// Wraps an [`OnboardBackupStore`] so backups written by [`hidpp::DeviceSession`] are stored
/// under the hydrated canonical device ID instead of a generic receiver-slot transport ID.
pub(crate) struct DeviceIdScopedBackupStore<'a> {
    inner: &'a mut dyn OnboardBackupStore,
    device_id: &'a str,
}

impl<'a> DeviceIdScopedBackupStore<'a> {
    pub(crate) fn new(inner: &'a mut dyn OnboardBackupStore, device_id: &'a str) -> Self {
        Self { inner, device_id }
    }
}

impl OnboardBackupStore for DeviceIdScopedBackupStore<'_> {
    fn save_backup(&mut self, backup: &ProfileBackup) -> Result<(), DomainError> {
        let mut remapped = backup.clone();
        remapped.device_id = self.device_id.to_string();
        self.inner.save_backup(&remapped)
    }

    fn list_backups(&self, device_id: &str) -> Result<Vec<ProfileBackup>, DomainError> {
        self.inner.list_backups(device_id)
    }

    fn latest_backup(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<ProfileBackup>, DomainError> {
        self.inner.latest_backup(device_id, slot)
    }
}
