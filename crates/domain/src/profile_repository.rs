//! Port for local persistence of user profiles.

use crate::{DomainError, OnboardProfile};

/// Persistence port for saving and loading device profiles locally.
pub trait ProfileRepository {
    /// Saves a profile locally for the specified device ID.
    fn save_profile(
        &mut self,
        device_id: &str,
        profile: &OnboardProfile,
    ) -> Result<(), DomainError>;

    /// Loads a previously saved profile for the given device ID and slot.
    fn load_profile(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<OnboardProfile>, DomainError>;

    /// Lists all locally stored profiles for the given device ID.
    fn list_profiles(&self, device_id: &str) -> Result<Vec<OnboardProfile>, DomainError>;
}
