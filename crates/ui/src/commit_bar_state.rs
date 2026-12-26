//! Explicit state machine for the persistent bottom commit bar.

use core_designsystem::{ColorToken, DesignTheme};

/// Lifecycle state of the bottom commit bar across onboard and direct-write devices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CommitBarState {
    /// Local edits match onboard memory.
    #[default]
    Synced,
    /// Uncommitted edits exist and require pre-write backup before writing.
    Dirty,
    /// Pre-write backup and HID++ write are currently running.
    Writing,
    /// Pre-write backup succeeded and onboard memory write was verified.
    Saved {
        /// Backup filename or path written before modifying onboard memory.
        backup_label: String,
    },
    /// Device is fail-closed into read-only safety mode; all writes are disabled.
    WriteLocked {
        /// Factual reason writes are locked.
        reason: String,
    },
    /// Device has no onboard flash profile slots; supported writes apply directly.
    DirectWrite,
}

impl CommitBarState {
    /// Returns the factual primary button label for this commit bar state.
    #[must_use]
    pub fn primary_button_label(&self) -> &'static str {
        match self {
            Self::Synced | Self::Saved { .. } => "Synced to Device",
            Self::Dirty => "Backup & Write Onboard",
            Self::Writing => "Backing up & writing...",
            Self::WriteLocked { .. } => "Write locked",
            Self::DirectWrite => "Direct USB HID",
        }
    }

    /// Returns `true` when the primary backup-and-write action can be triggered.
    #[must_use]
    pub fn can_write(&self) -> bool {
        matches!(self, Self::Dirty)
    }

    /// Returns `true` when pending edits can be reverted.
    #[must_use]
    pub fn can_revert(&self) -> bool {
        matches!(self, Self::Dirty)
    }

    /// Returns the factual status copy displayed on the left side of the commit bar.
    #[must_use]
    pub fn status_message(&self, last_backup_label: Option<&str>) -> String {
        match self {
            Self::Synced => match last_backup_label {
                Some(backup) => format!("Last backup {backup}"),
                None => "Onboard memory synced · auto-backup runs before next write".to_string(),
            },
            Self::Dirty => match last_backup_label {
                Some(backup) => format!("Pre-write auto-backup queued → {backup}"),
                None => "Pre-write auto-backup queued".to_string(),
            },
            Self::Writing => "Backing up onboard memory & writing changes...".to_string(),
            Self::Saved { backup_label } => {
                format!("Backup saved ({backup_label}) & onboard memory verified")
            }
            Self::WriteLocked { reason } => format!("Writes locked · {reason}"),
            Self::DirectWrite => "Direct USB HID write · no onboard flash memory".to_string(),
        }
    }

    /// Resolves the semantic indicator dot color for this commit bar state.
    #[must_use]
    pub fn accent_color(&self, theme: &DesignTheme) -> ColorToken {
        match self {
            Self::Synced | Self::Saved { .. } | Self::DirectWrite => theme.colors.success,
            Self::Dirty | Self::Writing => theme.colors.accent,
            Self::WriteLocked { .. } => theme.colors.read_only,
        }
    }
}
