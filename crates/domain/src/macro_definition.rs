//! Validated macro definition bound to programmable buttons or keys.

use crate::{DomainError, MacroStep};

/// A named sequence of keyboard, mouse, and delay steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroDefinition {
    /// Stable local macro identifier.
    pub id: String,
    /// Human-readable macro name.
    pub name: String,
    /// Ordered macro steps.
    pub steps: Vec<MacroStep>,
}

impl MacroDefinition {
    /// Maximum number of steps permitted in a single macro.
    pub const MAX_STEPS: usize = 256;

    /// Creates a validated macro definition.
    pub fn new(id: String, name: String, steps: Vec<MacroStep>) -> Result<Self, DomainError> {
        if id.trim().is_empty() {
            return Err(DomainError::Validation("macro id must not be empty".into()));
        }
        if name.trim().is_empty() {
            return Err(DomainError::Validation(
                "macro name must not be empty".into(),
            ));
        }
        if steps.len() > Self::MAX_STEPS {
            return Err(DomainError::Validation(format!(
                "macro step count {} exceeds maximum {}",
                steps.len(),
                Self::MAX_STEPS
            )));
        }
        Ok(Self { id, name, steps })
    }
}
