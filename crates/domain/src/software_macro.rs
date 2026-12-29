//! Four-mode software macro model supporting G HUB playback semantics.

use crate::{DomainError, MacroDefinition, MacroStep};

/// Playback trigger behavior for a [`SoftwareMacro`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroPlaybackMode {
    /// Play the step sequence once per trigger press.
    NoRepeat,
    /// Repeat the step sequence continuously while the trigger stays held.
    RepeatWhileHolding,
    /// Start repeating on first press and stop on the next press.
    Toggle,
    /// Separate sequences executed on press, while held, and on release.
    Sequence {
        /// Steps run once when the trigger is pressed.
        press: Vec<MacroStep>,
        /// Steps looped while the trigger stays held.
        while_held: Vec<MacroStep>,
        /// Steps run once when the trigger is released.
        release: Vec<MacroStep>,
    },
}

impl MacroPlaybackMode {
    /// Returns the canonical lowercase mode tag.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::NoRepeat => "no_repeat",
            Self::RepeatWhileHolding => "repeat_while_holding",
            Self::Toggle => "toggle",
            Self::Sequence { .. } => "sequence",
        }
    }

    /// Total number of steps contained inside the mode payload (non-zero only for `Sequence`).
    #[must_use]
    pub fn sequence_step_count(&self) -> usize {
        match self {
            Self::Sequence {
                press,
                while_held,
                release,
            } => press.len() + while_held.len() + release.len(),
            Self::NoRepeat | Self::RepeatWhileHolding | Self::Toggle => 0,
        }
    }
}

/// Software-layer macro supporting all four G HUB playback modes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftwareMacro {
    /// Stable local macro identifier.
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Playback trigger mode.
    pub playback_mode: MacroPlaybackMode,
    /// Ordered step list used for `NoRepeat`, `RepeatWhileHolding`, and `Toggle`.
    pub steps: Vec<MacroStep>,
    /// Delay inserted between repeat iterations in milliseconds (`0..=60000`).
    pub repeat_delay_ms: u16,
}

impl SoftwareMacro {
    /// Maximum total steps permitted across a software macro.
    pub const MAX_STEPS: usize = 1024;
    /// Maximum repeat delay in milliseconds.
    pub const MAX_REPEAT_DELAY_MS: u16 = 60_000;
    /// Maximum UTF-8 byte length for macro IDs.
    pub const MAX_ID_LEN: usize = 64;
    /// Maximum UTF-8 byte length for macro display names.
    pub const MAX_NAME_LEN: usize = 64;

    /// Constructs a validated software macro.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        playback_mode: MacroPlaybackMode,
        steps: Vec<MacroStep>,
        repeat_delay_ms: u16,
    ) -> Result<Self, DomainError> {
        let mac = Self {
            id: id.into(),
            name: name.into(),
            playback_mode,
            steps,
            repeat_delay_ms,
        };
        mac.validate()?;
        Ok(mac)
    }

    /// Validates identifier, display name, step count, and delay bounds.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.trim().is_empty() || self.id.len() > Self::MAX_ID_LEN {
            return Err(DomainError::Validation(format!(
                "software macro id length must be 1..={}",
                Self::MAX_ID_LEN
            )));
        }
        if self.id.chars().any(char::is_control) {
            return Err(DomainError::Validation(
                "software macro id cannot contain control characters".into(),
            ));
        }
        if self.name.trim().is_empty() || self.name.len() > Self::MAX_NAME_LEN {
            return Err(DomainError::Validation(format!(
                "software macro name length must be 1..={}",
                Self::MAX_NAME_LEN
            )));
        }
        if self.name.chars().any(char::is_control) {
            return Err(DomainError::Validation(
                "software macro name cannot contain control characters".into(),
            ));
        }
        if self.repeat_delay_ms > Self::MAX_REPEAT_DELAY_MS {
            return Err(DomainError::Validation(format!(
                "software macro repeat_delay_ms {} exceeds maximum {}",
                self.repeat_delay_ms,
                Self::MAX_REPEAT_DELAY_MS
            )));
        }
        let total_steps = self
            .steps
            .len()
            .saturating_add(self.playback_mode.sequence_step_count());
        if total_steps > Self::MAX_STEPS {
            return Err(DomainError::Validation(format!(
                "software macro step count {total_steps} exceeds maximum {}",
                Self::MAX_STEPS
            )));
        }
        Ok(())
    }

    /// Flattens this software macro into an onboard [`MacroDefinition`] when within onboard limits.
    pub fn to_onboard_macro(&self) -> Result<MacroDefinition, DomainError> {
        self.validate()?;
        let flattened = match &self.playback_mode {
            MacroPlaybackMode::Sequence {
                press,
                while_held,
                release,
            } if self.steps.is_empty() => {
                let mut combined =
                    Vec::with_capacity(press.len() + while_held.len() + release.len());
                combined.extend_from_slice(press);
                combined.extend_from_slice(while_held);
                combined.extend_from_slice(release);
                combined
            }
            _ => self.steps.clone(),
        };
        MacroDefinition::new(self.id.clone(), self.name.clone(), flattened)
    }

    /// Upgrades an onboard [`MacroDefinition`] to a `NoRepeat` software macro.
    pub fn from_onboard_macro(def: &MacroDefinition) -> Result<Self, DomainError> {
        Self::new(
            def.id.clone(),
            def.name.clone(),
            MacroPlaybackMode::NoRepeat,
            def.steps.clone(),
            0,
        )
    }
}
