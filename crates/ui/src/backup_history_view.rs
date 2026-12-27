//! Presentation state for onboard profile backup history and 1-click restore.

use domain::ProfileBackup;

/// Read-only display row for a single pre-write onboard profile backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupEntryView {
    /// Zero-based onboard slot index captured in this backup.
    pub slot: u8,
    /// Unix epoch timestamp in seconds when the snapshot was saved.
    pub captured_at_epoch_secs: u64,
    /// Captured onboard profile display name.
    pub profile_name: String,
    /// Compact summary of key settings stored inside the backup.
    pub summary_label: String,
}

impl BackupEntryView {
    /// Projects a domain [`ProfileBackup`] into a display row.
    #[must_use]
    pub fn from_backup(backup: &ProfileBackup) -> Self {
        let mut parts = Vec::new();
        if let Some(dpi) = &backup.profile.dpi {
            if let Some(current) = dpi.current() {
                if current.x == current.y {
                    parts.push(format!("{} DPI", current.x));
                } else {
                    parts.push(format!("{}/{} DPI", current.x, current.y));
                }
            }
        }
        if let Some(rate) = backup.profile.polling_rate {
            parts.push(rate.to_string());
        }
        if !backup.profile.lighting.is_empty() {
            parts.push(format!("{} RGB", backup.profile.lighting.len()));
        }
        let summary_label = if parts.is_empty() {
            format!("Slot {}", u16::from(backup.slot) + 1)
        } else {
            parts.join(" · ")
        };

        Self {
            slot: backup.slot,
            captured_at_epoch_secs: backup.captured_at_epoch_secs,
            profile_name: backup.profile.name.clone(),
            summary_label,
        }
    }
}

/// View state listing available pre-write backups for the active peripheral.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupHistoryViewState {
    /// Backups ordered newest-first.
    pub entries: Vec<BackupEntryView>,
    /// Whether 1-click restore is permitted on the current device session.
    pub can_restore: bool,
    /// Optional status message shown after restore attempts or when empty.
    pub status_message: Option<String>,
}

impl BackupHistoryViewState {
    /// Builds a newest-first backup history view state.
    #[must_use]
    pub fn from_backups(backups: &[ProfileBackup], can_restore: bool) -> Self {
        let mut sorted: Vec<&ProfileBackup> = backups.iter().collect();
        sorted.sort_by(|a, b| {
            b.captured_at_epoch_secs
                .cmp(&a.captured_at_epoch_secs)
                .then_with(|| a.slot.cmp(&b.slot))
        });
        let entries = sorted
            .into_iter()
            .map(BackupEntryView::from_backup)
            .collect();
        Self {
            entries,
            can_restore,
            status_message: None,
        }
    }
}
