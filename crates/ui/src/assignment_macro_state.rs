//! Primary/G-Shift assignment layer and 4-mode Software Macro builder state.

use domain::{DomainError, MacroPlaybackMode, MacroStep, SoftwareMacro, SoftwareProfile};

/// Editable button/key assignment layer in Mouse Studio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AssignmentLayer {
    /// Default click and key layer.
    #[default]
    Primary,
    /// Secondary layer active while holding a G-Shift trigger control.
    GShift,
}

impl AssignmentLayer {
    /// Ordered layers rendered in the segmented switch.
    pub const ALL: [Self; 2] = [Self::Primary, Self::GShift];

    /// Human-readable layer pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Primary => "Primary Layer",
            Self::GShift => "G-Shift Layer",
        }
    }

    /// Concise subtitle shown under the mouse schematic header.
    #[must_use]
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::Primary => "Default click layer",
            Self::GShift => "Active while holding G-Shift trigger",
        }
    }
}

/// Active lane targeted by step edits when a macro uses `MacroPlaybackMode::Sequence`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MacroSequenceLane {
    /// Lane 1: executed once when the trigger is pressed.
    #[default]
    Press,
    /// Lane 2: looped while the trigger stays held.
    WhileHeld,
    /// Lane 3: executed once when the trigger is released.
    Release,
}

impl MacroSequenceLane {
    /// Ordered lanes matching the 3-column Sequence editor.
    pub const ALL: [Self; 3] = [Self::Press, Self::WhileHeld, Self::Release];

    /// Human-readable lane kicker label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Press => "1. ON PRESS",
            Self::WhileHeld => "2. WHILE HELD",
            Self::Release => "3. ON RELEASE",
        }
    }
}

/// Discriminant selector for switching between the 4 macro playback modes cleanly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MacroPlaybackModeKind {
    /// Play once per trigger press.
    #[default]
    NoRepeat,
    /// Repeat continuously while held.
    RepeatWhileHolding,
    /// Start repeating on first press and stop on next press.
    Toggle,
    /// Three separate lanes: On Press, While Held, and On Release.
    Sequence,
}

impl MacroPlaybackModeKind {
    /// Ordered playback mode pills for the 4-Mode Macro Builder.
    pub const ALL: [Self; 4] = [
        Self::NoRepeat,
        Self::RepeatWhileHolding,
        Self::Toggle,
        Self::Sequence,
    ];

    /// Human-readable segmented pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoRepeat => "No Repeat",
            Self::RepeatWhileHolding => "While Held",
            Self::Toggle => "Toggle",
            Self::Sequence => "Sequence",
        }
    }
}

/// Pure presentation state for the 4-mode [`SoftwareMacro`] builder card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroBuilderState {
    /// Stable local macro identifier.
    pub id: String,
    /// Human-readable macro name.
    pub name: String,
    /// Active 4-mode playback configuration holding single-list or 3-lane steps.
    pub playback_mode: MacroPlaybackMode,
    /// Flat step list used for `NoRepeat`, `RepeatWhileHolding`, and `Toggle`.
    pub steps: Vec<MacroStep>,
    /// Delay between repeat iterations in milliseconds (`0..=60000`).
    pub repeat_delay_ms: u16,
    /// Active lane targeted by edits when `playback_mode` is `Sequence`.
    pub active_lane: MacroSequenceLane,
    /// Whether the macro builder is targeting Host Mode (unlimited length).
    pub host_mode: bool,
}

impl MacroBuilderState {
    /// Creates an empty `NoRepeat` macro builder draft.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, host_mode: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            playback_mode: MacroPlaybackMode::NoRepeat,
            steps: Vec::new(),
            repeat_delay_ms: 0,
            active_lane: MacroSequenceLane::Press,
            host_mode,
        }
    }

    /// Hydrates builder state from an existing [`SoftwareMacro`].
    #[must_use]
    pub fn from_macro(mac: &SoftwareMacro, host_mode: bool) -> Self {
        Self {
            id: mac.id.clone(),
            name: mac.name.clone(),
            playback_mode: mac.playback_mode.clone(),
            steps: mac.steps.clone(),
            repeat_delay_ms: mac.repeat_delay_ms,
            active_lane: MacroSequenceLane::Press,
            host_mode,
        }
    }

    /// Returns the active playback mode kind.
    #[must_use]
    pub const fn mode_kind(&self) -> MacroPlaybackModeKind {
        match &self.playback_mode {
            MacroPlaybackMode::NoRepeat => MacroPlaybackModeKind::NoRepeat,
            MacroPlaybackMode::RepeatWhileHolding => MacroPlaybackModeKind::RepeatWhileHolding,
            MacroPlaybackMode::Toggle => MacroPlaybackModeKind::Toggle,
            MacroPlaybackMode::Sequence { .. } => MacroPlaybackModeKind::Sequence,
        }
    }

    /// Returns total step count across flat steps or all 3 Sequence lanes.
    #[must_use]
    pub fn total_step_count(&self) -> usize {
        self.steps
            .len()
            .saturating_add(self.playback_mode.sequence_step_count())
    }

    /// Returns the steps inside the specified Sequence lane (empty when not in `Sequence` mode).
    #[must_use]
    pub fn lane_steps(&self, lane: MacroSequenceLane) -> &[MacroStep] {
        match (&self.playback_mode, lane) {
            (MacroPlaybackMode::Sequence { press, .. }, MacroSequenceLane::Press) => press,
            (MacroPlaybackMode::Sequence { while_held, .. }, MacroSequenceLane::WhileHeld) => {
                while_held
            }
            (MacroPlaybackMode::Sequence { release, .. }, MacroSequenceLane::Release) => release,
            _ => &[],
        }
    }

    /// Switches playback mode cleanly, moving flat steps into `Press` when entering `Sequence`.
    pub fn set_mode_kind(&mut self, kind: MacroPlaybackModeKind) {
        if self.mode_kind() == kind {
            return;
        }
        match kind {
            MacroPlaybackModeKind::NoRepeat => {
                self.flatten_sequence_if_needed();
                self.playback_mode = MacroPlaybackMode::NoRepeat;
            }
            MacroPlaybackModeKind::RepeatWhileHolding => {
                self.flatten_sequence_if_needed();
                self.playback_mode = MacroPlaybackMode::RepeatWhileHolding;
            }
            MacroPlaybackModeKind::Toggle => {
                self.flatten_sequence_if_needed();
                self.playback_mode = MacroPlaybackMode::Toggle;
            }
            MacroPlaybackModeKind::Sequence => {
                let press = std::mem::take(&mut self.steps);
                self.playback_mode = MacroPlaybackMode::Sequence {
                    press,
                    while_held: Vec::new(),
                    release: Vec::new(),
                };
                self.active_lane = MacroSequenceLane::Press;
            }
        }
    }

    /// Selects which Sequence lane receives subsequent step edits.
    pub fn select_lane(&mut self, lane: MacroSequenceLane) {
        self.active_lane = lane;
    }

    /// Appends a step to the active step list or active Sequence lane, enforcing `MAX_STEPS`.
    pub fn add_step(&mut self, step: MacroStep) -> Result<(), DomainError> {
        if self.total_step_count() >= SoftwareMacro::MAX_STEPS {
            return Err(DomainError::Validation(format!(
                "software macro step count cannot exceed {}",
                SoftwareMacro::MAX_STEPS
            )));
        }
        match &mut self.playback_mode {
            MacroPlaybackMode::Sequence {
                press,
                while_held,
                release,
            } => match self.active_lane {
                MacroSequenceLane::Press => press.push(step),
                MacroSequenceLane::WhileHeld => while_held.push(step),
                MacroSequenceLane::Release => release.push(step),
            },
            MacroPlaybackMode::NoRepeat
            | MacroPlaybackMode::RepeatWhileHolding
            | MacroPlaybackMode::Toggle => self.steps.push(step),
        }
        Ok(())
    }

    /// Removes the step at `index` from the active list or active Sequence lane.
    pub fn remove_step(&mut self, index: usize) -> Result<MacroStep, DomainError> {
        let target = self.active_steps_mut();
        if index >= target.len() {
            return Err(DomainError::Validation(format!(
                "macro step index {index} out of bounds"
            )));
        }
        Ok(target.remove(index))
    }

    /// Clears steps in the active flat list or the currently selected Sequence lane.
    pub fn clear_active_steps(&mut self) {
        self.active_steps_mut().clear();
    }

    /// Clears all steps across every lane and resets the flat list.
    pub fn clear_all_steps(&mut self) {
        self.steps.clear();
        if let MacroPlaybackMode::Sequence {
            press,
            while_held,
            release,
        } = &mut self.playback_mode
        {
            press.clear();
            while_held.clear();
            release.clear();
        }
    }

    /// Sets repeat delay clamped to `0..=60000` milliseconds.
    pub fn set_repeat_delay_ms(&mut self, delay_ms: u16) {
        self.repeat_delay_ms = delay_ms.min(SoftwareMacro::MAX_REPEAT_DELAY_MS);
    }

    /// Subtitle describing the builder target mode.
    #[must_use]
    pub fn subtitle_label(&self) -> String {
        if self.host_mode {
            format!("{} · Host Mode (unlimited length)", self.name)
        } else {
            format!("{} · Onboard Mode (compact flash slot)", self.name)
        }
    }

    /// Builds and validates a [`SoftwareMacro`] from the current draft.
    pub fn build_software_macro(&self) -> Result<SoftwareMacro, DomainError> {
        SoftwareMacro::new(
            self.id.clone(),
            self.name.clone(),
            self.playback_mode.clone(),
            self.steps.clone(),
            self.repeat_delay_ms,
        )
    }

    /// Validates and saves (insert or replace by ID) this macro into a [`SoftwareProfile`].
    pub fn save_into_profile(
        &self,
        profile: &mut SoftwareProfile,
    ) -> Result<SoftwareMacro, DomainError> {
        let built = self.build_software_macro()?;
        if let Some(existing) = profile
            .software_macros
            .iter_mut()
            .find(|m| m.id == built.id)
        {
            *existing = built.clone();
        } else {
            if profile.software_macros.len() >= SoftwareProfile::MAX_MACROS {
                return Err(DomainError::Validation(format!(
                    "software macro count exceeds maximum {}",
                    SoftwareProfile::MAX_MACROS
                )));
            }
            profile.software_macros.push(built.clone());
        }
        profile.validate()?;
        Ok(built)
    }

    fn active_steps_mut(&mut self) -> &mut Vec<MacroStep> {
        match &mut self.playback_mode {
            MacroPlaybackMode::Sequence {
                press,
                while_held,
                release,
            } => match self.active_lane {
                MacroSequenceLane::Press => press,
                MacroSequenceLane::WhileHeld => while_held,
                MacroSequenceLane::Release => release,
            },
            MacroPlaybackMode::NoRepeat
            | MacroPlaybackMode::RepeatWhileHolding
            | MacroPlaybackMode::Toggle => &mut self.steps,
        }
    }

    fn flatten_sequence_if_needed(&mut self) {
        if let MacroPlaybackMode::Sequence {
            press,
            while_held,
            release,
        } = &mut self.playback_mode
        {
            let mut combined = Vec::with_capacity(press.len() + while_held.len() + release.len());
            combined.append(press);
            combined.append(while_held);
            combined.append(release);
            self.steps = combined;
        }
    }
}
