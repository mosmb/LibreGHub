//! Studio Inline Strip state for local software profiles and Host/Onboard mode switching.

use core_designsystem::DesignTheme;
use domain::{DomainError, SoftwareProfile};

use crate::{BannerSeverity, SafetyBanner};

/// Active execution mode for a device studio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    /// Local unlimited software profiles applied dynamically by the host runtime.
    #[default]
    Host,
    /// Hardware onboard flash slots stored directly on the peripheral.
    Onboard,
}

impl OperatingMode {
    /// All operating modes in segmented-control order.
    pub const ALL: [Self; 2] = [Self::Host, Self::Onboard];

    /// Segmented control label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Host => "Host Mode",
            Self::Onboard => "Onboard Mode",
        }
    }

    /// Global bottom status bar mode suffix.
    #[must_use]
    pub const fn status_bar_label(self) -> &'static str {
        match self {
            Self::Host => "HOST MODE",
            Self::Onboard => "ONBOARD MODE",
        }
    }
}

/// Lightweight local [`SoftwareProfile`] entry displayed inside the Inline Strip popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummaryItem {
    /// Stable profile identifier.
    pub id: String,
    /// Human-readable profile name.
    pub name: String,
    /// Whether this profile is pinned as the persistent default.
    pub is_persistent_default: bool,
}

impl ProfileSummaryItem {
    /// Constructs a summary row from a full [`SoftwareProfile`].
    #[must_use]
    pub fn from_profile(profile: &SoftwareProfile) -> Self {
        Self {
            id: profile.id.clone(),
            name: profile.name.clone(),
            is_persistent_default: profile.is_persistent_default,
        }
    }
}

/// Presentation state for the Studio Header `Inline Strip` profile and mode bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioProfileBarState {
    /// All saved local software profiles for the active device.
    pub profiles: Vec<ProfileSummaryItem>,
    /// Currently selected local software profile ID.
    pub active_profile_id: Option<String>,
    /// Active operating mode (`Host` stays writable even when flash is read-only).
    pub operating_mode: OperatingMode,
    /// Whether the anchored profile dropdown popover is currently open.
    pub popover_open: bool,
    /// Last verified backup time label (`HH:MM`) when a sync has succeeded.
    pub last_backup_time_label: Option<String>,
    /// Whether onboard raw-flash writes are fail-closed into read-only protection.
    pub is_flash_read_only: bool,
    /// Optional reason describing why onboard flash writes are locked.
    pub flash_read_only_reason: Option<String>,
    /// Latest factual confirmation toast text after syncing to onboard memory.
    pub status_toast: Option<String>,
}

impl Default for StudioProfileBarState {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            active_profile_id: None,
            operating_mode: OperatingMode::Host,
            popover_open: false,
            last_backup_time_label: None,
            is_flash_read_only: false,
            flash_read_only_reason: None,
            status_toast: None,
        }
    }
}

impl StudioProfileBarState {
    /// Safety badge label paired with the fail-closed flash read-only banner.
    pub const ZERO_BRICK_GUARD_BADGE: &'static str = "Zero-Brick Guard";

    /// Factual banner detail shown when onboard flash is fail-closed read-only.
    pub const FLASH_READ_ONLY_BANNER_DETAIL: &'static str =
        "Onboard flash read-only protection active · Host Mode software profiles remain 100% active with zero flash writes.";

    /// Builds bar state from saved local [`SoftwareProfile`] entries.
    #[must_use]
    pub fn from_software_profiles(
        profiles: &[SoftwareProfile],
        active_id: Option<&str>,
        is_flash_read_only: bool,
        flash_read_only_reason: Option<String>,
    ) -> Self {
        let summaries: Vec<ProfileSummaryItem> = profiles
            .iter()
            .map(ProfileSummaryItem::from_profile)
            .collect();
        let active_profile_id = active_id
            .filter(|id| summaries.iter().any(|p| p.id == *id))
            .map(str::to_string)
            .or_else(|| {
                summaries
                    .iter()
                    .find(|p| p.is_persistent_default)
                    .or_else(|| summaries.first())
                    .map(|p| p.id.clone())
            });
        Self {
            profiles: summaries,
            active_profile_id,
            operating_mode: OperatingMode::Host,
            popover_open: false,
            last_backup_time_label: None,
            is_flash_read_only,
            flash_read_only_reason,
            status_toast: None,
        }
    }

    /// Returns the active profile summary entry, if present.
    #[must_use]
    pub fn active_profile(&self) -> Option<&ProfileSummaryItem> {
        let id = self.active_profile_id.as_deref()?;
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Formatted trigger pill text (`"[★ ]<Active Profile Name> ▾"`).
    #[must_use]
    pub fn active_profile_label(&self) -> String {
        match self.active_profile() {
            Some(p) if p.is_persistent_default => format!("★ {} ▾", p.name),
            Some(p) => format!("{} ▾", p.name),
            None => "No Profile ▾".to_string(),
        }
    }

    /// Returns `true` when switching to Onboard Mode is permitted.
    #[must_use]
    pub const fn can_select_onboard_mode(&self) -> bool {
        !self.is_flash_read_only
    }

    /// Returns `true` when `Sync to Onboard` can execute.
    #[must_use]
    pub const fn can_sync_to_onboard(&self) -> bool {
        !self.is_flash_read_only && self.active_profile_id.is_some()
    }

    /// Returns `true` when the active local profile can be deleted (`profiles.len() > 1`).
    #[must_use]
    pub fn can_delete_active_profile(&self) -> bool {
        self.profiles.len() > 1 && self.active_profile_id.is_some()
    }

    /// Returns `true` when Host Mode software profile edits are allowed (always `true`).
    #[must_use]
    pub const fn is_host_mode_writable(&self) -> bool {
        true
    }

    /// Label for the primary sync action pill.
    #[must_use]
    pub const fn sync_cta_label(&self) -> &'static str {
        if self.is_flash_read_only {
            "Flash Locked (Host Active)"
        } else {
            "Sync to Onboard"
        }
    }

    /// Factual backup/safety pill label shown beside `Sync to Onboard`.
    #[must_use]
    pub fn backup_badge_label(&self) -> String {
        if self.is_flash_read_only {
            "● 0 flash writes".to_string()
        } else if let Some(time) = &self.last_backup_time_label {
            format!("● Auto-backup {time}")
        } else {
            "● Auto-backup ready".to_string()
        }
    }

    /// Label for the default-pin action inside the profile popover.
    #[must_use]
    pub fn toggle_default_label(&self) -> &'static str {
        if self
            .active_profile()
            .is_some_and(|p| p.is_persistent_default)
        {
            "★ Persistent Default"
        } else {
            "☆ Set Default"
        }
    }

    /// Builds the `Zero-Brick Guard` amber banner when onboard flash is read-only.
    #[must_use]
    pub fn zero_brick_banner(&self, theme: &DesignTheme) -> Option<SafetyBanner> {
        if !self.is_flash_read_only {
            return None;
        }
        Some(SafetyBanner {
            severity: BannerSeverity::Warning,
            title: Self::ZERO_BRICK_GUARD_BADGE.to_string(),
            detail: Self::FLASH_READ_ONLY_BANNER_DETAIL.to_string(),
            accent_color: theme.colors.warning,
        })
    }

    /// Toggles the anchored profile popover.
    pub fn toggle_popover(&mut self) {
        self.popover_open = !self.popover_open;
    }

    /// Closes the anchored profile popover.
    pub fn close_popover(&mut self) {
        self.popover_open = false;
    }

    /// Updates onboard flash read-only protection, forcing `Host` mode when locked.
    pub fn set_flash_read_only(&mut self, read_only: bool, reason: Option<String>) {
        self.is_flash_read_only = read_only;
        self.flash_read_only_reason = if read_only { reason } else { None };
        if read_only && self.operating_mode == OperatingMode::Onboard {
            self.operating_mode = OperatingMode::Host;
        }
    }

    /// Switches operating mode, rejecting `Onboard` when onboard flash is fail-closed read-only.
    pub fn set_operating_mode(&mut self, mode: OperatingMode) -> Result<(), DomainError> {
        if mode == OperatingMode::Onboard && self.is_flash_read_only {
            return Err(DomainError::ReadOnlyMode {
                reason: self
                    .flash_read_only_reason
                    .clone()
                    .unwrap_or_else(|| Self::FLASH_READ_ONLY_BANNER_DETAIL.to_string()),
            });
        }
        self.operating_mode = mode;
        Ok(())
    }

    /// Switches the active local software profile and closes the popover.
    pub fn select_profile(&mut self, id: &str) -> Result<(), DomainError> {
        if !self.profiles.iter().any(|p| p.id == id) {
            return Err(DomainError::Validation(format!(
                "software profile '{id}' not found"
            )));
        }
        self.active_profile_id = Some(id.to_string());
        self.popover_open = false;
        Ok(())
    }

    /// Adds a new local software profile and makes it active.
    pub fn create_profile(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<(), DomainError> {
        let id = id.into();
        let name = name.into().trim().to_string();
        if id.trim().is_empty() || name.is_empty() {
            return Err(DomainError::Validation(
                "profile id and name must be non-empty".to_string(),
            ));
        }
        if self.profiles.iter().any(|p| p.id == id) {
            return Err(DomainError::Validation(format!(
                "software profile '{id}' already exists"
            )));
        }
        let is_first = self.profiles.is_empty();
        self.profiles.push(ProfileSummaryItem {
            id: id.clone(),
            name,
            is_persistent_default: is_first,
        });
        self.active_profile_id = Some(id);
        self.popover_open = false;
        Ok(())
    }

    /// Duplicates the currently active profile as a new non-default local profile.
    pub fn duplicate_active_profile(
        &mut self,
        new_id: impl Into<String>,
        new_name: impl Into<String>,
    ) -> Result<(), DomainError> {
        if self.active_profile().is_none() {
            return Err(DomainError::Validation(
                "no active profile to duplicate".to_string(),
            ));
        }
        let new_id = new_id.into();
        let new_name = new_name.into().trim().to_string();
        if new_id.trim().is_empty() || new_name.is_empty() {
            return Err(DomainError::Validation(
                "duplicate profile id and name must be non-empty".to_string(),
            ));
        }
        if self.profiles.iter().any(|p| p.id == new_id) {
            return Err(DomainError::Validation(format!(
                "software profile '{new_id}' already exists"
            )));
        }
        self.profiles.push(ProfileSummaryItem {
            id: new_id.clone(),
            name: new_name,
            is_persistent_default: false,
        });
        self.active_profile_id = Some(new_id);
        self.popover_open = false;
        Ok(())
    }

    /// Toggles the persistent default flag on the active profile (exclusively).
    pub fn toggle_persistent_default(&mut self) -> Result<bool, DomainError> {
        let Some(active_id) = self.active_profile_id.clone() else {
            return Err(DomainError::Validation(
                "no active profile selected".to_string(),
            ));
        };
        let currently_default = self
            .profiles
            .iter()
            .find(|p| p.id == active_id)
            .map(|p| p.is_persistent_default)
            .ok_or_else(|| DomainError::Validation("active profile missing".to_string()))?;
        let next = !currently_default;
        for item in &mut self.profiles {
            if item.id == active_id {
                item.is_persistent_default = next;
            } else if next {
                item.is_persistent_default = false;
            }
        }
        Ok(next)
    }

    /// Deletes the active local profile when at least two profiles exist.
    pub fn delete_active_profile(&mut self) -> Result<String, DomainError> {
        if self.profiles.len() <= 1 {
            return Err(DomainError::Validation(
                "cannot delete the last remaining software profile".to_string(),
            ));
        }
        let Some(active_id) = self.active_profile_id.clone() else {
            return Err(DomainError::Validation(
                "no active profile selected".to_string(),
            ));
        };
        let Some(pos) = self.profiles.iter().position(|p| p.id == active_id) else {
            return Err(DomainError::Validation(
                "active profile missing".to_string(),
            ));
        };
        let removed = self.profiles.remove(pos);
        if removed.is_persistent_default {
            if let Some(first) = self.profiles.first_mut() {
                first.is_persistent_default = true;
            }
        }
        let next_idx = pos.min(self.profiles.len() - 1);
        self.active_profile_id = Some(self.profiles[next_idx].id.clone());
        self.popover_open = false;
        Ok(removed.id)
    }

    /// Records a verified onboard sync, updating backup time label and confirmation toast.
    pub fn record_sync_success(
        &mut self,
        profile_name: &str,
        slot: u8,
        backup_hhmm: impl Into<String>,
    ) {
        self.last_backup_time_label = Some(backup_hhmm.into());
        self.status_toast = Some(format!(
            "Synced \"{profile_name}\" to Onboard Slot {slot} · Verified backup saved"
        ));
    }

    /// Clears the active confirmation toast.
    pub fn clear_toast(&mut self) {
        self.status_toast = None;
    }
}
