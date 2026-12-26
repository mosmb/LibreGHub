//! In-memory [`AutoSwitchStore`] implementation for deterministic tests.

use domain::{AutoSwitchConfig, AutoSwitchStore, DomainError};

/// Stores auto-switch configuration in memory with optional save failure injection.
#[derive(Debug, Default)]
pub struct InMemoryAutoSwitchStore {
    config: AutoSwitchConfig,
    fail_next_save: Option<String>,
}

impl InMemoryAutoSwitchStore {
    /// Creates an in-memory store initialized with default settings and no rules.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an in-memory store initialized with the provided configuration.
    #[must_use]
    pub fn with_config(config: AutoSwitchConfig) -> Self {
        Self {
            config,
            fail_next_save: None,
        }
    }

    /// Configures the next `save_config` call to fail with the given message.
    pub fn fail_next_save_with(&mut self, reason: impl Into<String>) {
        self.fail_next_save = Some(reason.into());
    }

    /// Returns a reference to the currently stored configuration.
    #[must_use]
    pub fn current_config(&self) -> &AutoSwitchConfig {
        &self.config
    }
}

impl AutoSwitchStore for InMemoryAutoSwitchStore {
    fn load_config(&self) -> Result<AutoSwitchConfig, DomainError> {
        Ok(self.config.clone())
    }

    fn save_config(&mut self, config: &AutoSwitchConfig) -> Result<(), DomainError> {
        if let Some(reason) = self.fail_next_save.take() {
            return Err(DomainError::Storage(reason));
        }
        for rule in &config.rules {
            rule.validate()?;
        }
        self.config = config.clone();
        Ok(())
    }
}
