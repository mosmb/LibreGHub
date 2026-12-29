//! In-memory [`SoftwareProfileStore`] double for deterministic tests.

use std::collections::HashSet;

use domain::{DomainError, SoftwareProfile, SoftwareProfileStore};

/// Stores software profiles in memory with optional failure injection.
#[derive(Debug, Clone, Default)]
pub struct InMemorySoftwareProfileStore {
    profiles: Vec<SoftwareProfile>,
    next_save_error: Option<String>,
}

impl InMemorySoftwareProfileStore {
    /// Creates an empty in-memory store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a store pre-seeded with `profiles`.
    #[must_use]
    pub fn with_profiles(profiles: Vec<SoftwareProfile>) -> Self {
        Self {
            profiles,
            next_save_error: None,
        }
    }

    /// Causes the next `save_profiles` call to fail with a storage error.
    pub fn fail_next_save_with(&mut self, message: impl Into<String>) {
        self.next_save_error = Some(message.into());
    }

    /// Returns a slice of the currently stored profiles.
    #[must_use]
    pub fn current_profiles(&self) -> &[SoftwareProfile] {
        &self.profiles
    }
}

impl SoftwareProfileStore for InMemorySoftwareProfileStore {
    fn load_profiles(&self) -> Result<Vec<SoftwareProfile>, DomainError> {
        Ok(self.profiles.clone())
    }

    fn save_profiles(&mut self, profiles: &[SoftwareProfile]) -> Result<(), DomainError> {
        if let Some(msg) = self.next_save_error.take() {
            return Err(DomainError::Storage(msg));
        }
        let mut seen = HashSet::with_capacity(profiles.len());
        for profile in profiles {
            profile.validate()?;
            if !seen.insert(profile.id.as_str()) {
                return Err(DomainError::Validation(format!(
                    "duplicate software profile id '{}'",
                    profile.id
                )));
            }
        }
        self.profiles = profiles.to_vec();
        Ok(())
    }
}
