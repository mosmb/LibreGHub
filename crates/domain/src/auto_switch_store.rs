//! Port for local persistence of auto-switch rules and settings.

use crate::{AutoSwitchConfig, DomainError};

/// Persistence port for loading and saving [`AutoSwitchConfig`].
pub trait AutoSwitchStore {
    /// Loads the persisted auto-switch configuration, or defaults when absent.
    fn load_config(&self) -> Result<AutoSwitchConfig, DomainError>;

    /// Validates and persists the auto-switch configuration.
    fn save_config(&mut self, config: &AutoSwitchConfig) -> Result<(), DomainError>;
}
