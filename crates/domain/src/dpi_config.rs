//! Collection of DPI stages and the active stage index.

use crate::{DomainError, DpiStage};

/// Validated DPI profile configuration for a mouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiConfig {
    /// Zero-based active stage index within `stages`.
    pub active_stage: u8,
    /// Ordered DPI stages (`1..=5`).
    pub stages: Vec<DpiStage>,
}

impl DpiConfig {
    /// Maximum number of DPI stages allowed in a single profile.
    pub const MAX_STAGES: usize = 5;

    /// Constructs a validated DPI configuration.
    pub fn new(active_stage: u8, stages: Vec<DpiStage>) -> Result<Self, DomainError> {
        if stages.is_empty() || stages.len() > Self::MAX_STAGES {
            return Err(DomainError::Validation(format!(
                "DPI stage count {} must be between 1 and {}",
                stages.len(),
                Self::MAX_STAGES
            )));
        }
        if !stages.iter().any(|stage| stage.index == active_stage) {
            return Err(DomainError::Validation(format!(
                "active DPI stage {active_stage} is not present in stages"
            )));
        }
        Ok(Self {
            active_stage,
            stages,
        })
    }

    /// Returns the currently active DPI stage.
    #[must_use]
    pub fn current(&self) -> Option<DpiStage> {
        self.stages
            .iter()
            .copied()
            .find(|stage| stage.index == self.active_stage)
    }
}
