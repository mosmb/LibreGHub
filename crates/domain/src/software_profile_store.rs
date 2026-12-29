//! Port trait for persisting unlimited local [`SoftwareProfile`] records.

use crate::{DomainError, SoftwareProfile};

/// Persistence abstraction for local software profiles.
pub trait SoftwareProfileStore {
    /// Loads and validates all stored software profiles.
    fn load_profiles(&self) -> Result<Vec<SoftwareProfile>, DomainError>;

    /// Atomically replaces the full list of stored software profiles.
    fn save_profiles(&mut self, profiles: &[SoftwareProfile]) -> Result<(), DomainError>;

    /// Validates and inserts or replaces a profile matching `profile.id`.
    fn upsert_profile(&mut self, profile: SoftwareProfile) -> Result<(), DomainError> {
        profile.validate()?;
        let mut profiles = self.load_profiles()?;
        if profile.is_persistent_default {
            for existing in &mut profiles {
                if existing.device_id == profile.device_id && existing.id != profile.id {
                    existing.is_persistent_default = false;
                }
            }
        }
        if let Some(existing) = profiles.iter_mut().find(|item| item.id == profile.id) {
            *existing = profile;
        } else {
            profiles.push(profile);
        }
        self.save_profiles(&profiles)
    }

    /// Removes the profile matching `id`, returning `true` if a profile was removed.
    fn remove_profile(&mut self, id: &str) -> Result<bool, DomainError> {
        let mut profiles = self.load_profiles()?;
        let before = profiles.len();
        profiles.retain(|item| item.id != id);
        if profiles.len() == before {
            return Ok(false);
        }
        self.save_profiles(&profiles)?;
        Ok(true)
    }

    /// Looks up a single profile by exact `id`.
    fn find_profile(&self, id: &str) -> Result<Option<SoftwareProfile>, DomainError> {
        Ok(self.load_profiles()?.into_iter().find(|p| p.id == id))
    }
}
