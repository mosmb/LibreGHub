//! Multi-stage DPI editor state (`1..=5` stages) with Default and DPI Shift markers.

use domain::{DomainError, DpiConfig, DpiStage};

/// Pure presentation state for editing mouse DPI stages (`1..=5`), Default, and DPI Shift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiStageEditorState {
    /// Validated DPI stage collection (`1..=5`).
    pub config: DpiConfig,
    /// Stage index currently targeted by the slider and action buttons.
    pub selected_stage: u8,
    /// Stage index marked as the default stage.
    pub default_stage: u8,
    /// Optional stage index designated as the DPI Shift sniper stage.
    pub dpi_shift_stage: Option<u8>,
    /// Upper sensor DPI bound clamped to `DpiStage::MIN_DPI..=DpiStage::MAX_DPI`.
    pub max_dpi: u16,
}

impl DpiStageEditorState {
    /// Builds an editor state from an existing [`DpiConfig`] and device sensor maximum DPI.
    pub fn new(
        config: DpiConfig,
        max_dpi: u16,
        dpi_shift_stage: Option<u8>,
    ) -> Result<Self, DomainError> {
        let clamped_max = max_dpi.clamp(DpiStage::MIN_DPI, DpiStage::MAX_DPI);
        if config.stages.is_empty() || config.stages.len() > DpiConfig::MAX_STAGES {
            return Err(DomainError::Validation(format!(
                "DPI stage count {} must be between 1 and {}",
                config.stages.len(),
                DpiConfig::MAX_STAGES
            )));
        }
        let mut seen = [false; (DpiStage::MAX_INDEX as usize) + 1];
        for stage in &config.stages {
            DpiStage::new(stage.index, stage.x, stage.y)?;
            let slot = usize::from(stage.index);
            if seen[slot] {
                return Err(DomainError::Validation(format!(
                    "duplicate DPI stage index {}",
                    stage.index
                )));
            }
            seen[slot] = true;
        }
        let Some(active_pos) = config
            .stages
            .iter()
            .position(|s| s.index == config.active_stage)
        else {
            return Err(DomainError::Validation(format!(
                "active DPI stage {} is not present in DPI stages",
                config.active_stage
            )));
        };
        let normalized_shift = match dpi_shift_stage {
            Some(shift) => {
                let Some(pos) = config.stages.iter().position(|s| s.index == shift) else {
                    return Err(DomainError::Validation(format!(
                        "dpi_shift_stage {shift} is not present in DPI stages"
                    )));
                };
                Some(pos as u8)
            }
            None => None,
        };
        let normalized_stages = config
            .stages
            .into_iter()
            .enumerate()
            .map(|(idx, stage)| DpiStage::new(idx as u8, stage.x, stage.y))
            .collect::<Result<Vec<_>, _>>()?;
        let normalized_active = active_pos as u8;
        let normalized_config = DpiConfig::new(normalized_active, normalized_stages)?;
        Ok(Self {
            config: normalized_config,
            selected_stage: normalized_active,
            default_stage: normalized_active,
            dpi_shift_stage: normalized_shift,
            max_dpi: clamped_max,
        })
    }

    /// Returns `true` when another DPI stage can be added (`< 5`).
    #[must_use]
    pub fn can_add_stage(&self) -> bool {
        self.config.stages.len() < DpiConfig::MAX_STAGES
    }

    /// Returns `true` when the selected DPI stage can be removed (`> 1`).
    #[must_use]
    pub fn can_remove_stage(&self) -> bool {
        self.config.stages.len() > 1
    }

    /// Returns the currently selected stage snapshot.
    #[must_use]
    pub fn current_stage(&self) -> Option<DpiStage> {
        self.config
            .stages
            .iter()
            .copied()
            .find(|s| s.index == self.selected_stage)
    }

    /// Clamps a raw DPI value into `50..=max_dpi`.
    #[must_use]
    pub fn clamp_dpi(&self, value: u16) -> u16 {
        value.clamp(DpiStage::MIN_DPI, self.max_dpi)
    }

    /// Selects an existing DPI stage by zero-based index.
    pub fn select_stage(&mut self, index: u8) -> Result<(), DomainError> {
        if !self.config.stages.iter().any(|s| s.index == index) {
            return Err(DomainError::Validation(format!(
                "DPI stage {index} does not exist"
            )));
        }
        self.selected_stage = index;
        self.config.active_stage = index;
        Ok(())
    }

    /// Adds a new DPI stage (clamped to `50..=max_dpi`) up to the 5-stage limit.
    pub fn add_stage(&mut self, dpi: u16) -> Result<u8, DomainError> {
        if !self.can_add_stage() {
            return Err(DomainError::Validation(format!(
                "cannot add more than {} DPI stages",
                DpiConfig::MAX_STAGES
            )));
        }
        let next_index = self.config.stages.len() as u8;
        let clamped = self.clamp_dpi(dpi);
        let stage = DpiStage::symmetric(next_index, clamped)?;
        self.config.stages.push(stage);
        self.selected_stage = next_index;
        self.config.active_stage = next_index;
        Ok(next_index)
    }

    /// Removes the selected stage (down to 1 minimum) and re-indexes remaining stages cleanly.
    pub fn remove_selected_stage(&mut self) -> Result<u8, DomainError> {
        if !self.can_remove_stage() {
            return Err(DomainError::Validation(
                "at least 1 DPI stage must remain".to_string(),
            ));
        }
        let Some(pos) = self
            .config
            .stages
            .iter()
            .position(|s| s.index == self.selected_stage)
        else {
            return Err(DomainError::Validation(format!(
                "selected DPI stage {} does not exist",
                self.selected_stage
            )));
        };
        let removed_index = self.config.stages.remove(pos).index;
        for (new_idx, stage) in self.config.stages.iter_mut().enumerate() {
            stage.index = new_idx as u8;
        }
        let new_len = self.config.stages.len() as u8;
        let next_selected = pos.min(self.config.stages.len() - 1) as u8;
        self.selected_stage = next_selected;
        self.config.active_stage = next_selected;

        self.default_stage = if self.default_stage == removed_index {
            next_selected
        } else if self.default_stage > removed_index {
            self.default_stage.saturating_sub(1).min(new_len - 1)
        } else {
            self.default_stage.min(new_len - 1)
        };

        self.dpi_shift_stage = self.dpi_shift_stage.and_then(|shift| {
            if shift == removed_index {
                None
            } else if shift > removed_index {
                Some(shift.saturating_sub(1).min(new_len - 1))
            } else {
                Some(shift.min(new_len - 1))
            }
        });

        Ok(removed_index)
    }

    /// Updates the selected stage's X (and optional Y) DPI, clamped to `50..=max_dpi`.
    pub fn set_selected_stage_dpi(
        &mut self,
        x: u16,
        y: Option<u16>,
    ) -> Result<DpiStage, DomainError> {
        let clamped_x = self.clamp_dpi(x);
        let clamped_y = self.clamp_dpi(y.unwrap_or(clamped_x));
        let Some(stage) = self
            .config
            .stages
            .iter_mut()
            .find(|s| s.index == self.selected_stage)
        else {
            return Err(DomainError::Validation(format!(
                "selected DPI stage {} does not exist",
                self.selected_stage
            )));
        };
        let updated = DpiStage::new(stage.index, clamped_x, clamped_y)?;
        *stage = updated;
        Ok(updated)
    }

    /// Marks the given stage as the default DPI stage.
    pub fn mark_default_stage(&mut self, index: u8) -> Result<(), DomainError> {
        if !self.config.stages.iter().any(|s| s.index == index) {
            return Err(DomainError::Validation(format!(
                "DPI stage {index} does not exist"
            )));
        }
        self.default_stage = index;
        Ok(())
    }

    /// Designates the given stage as the DPI Shift sniper stage.
    pub fn mark_dpi_shift_stage(&mut self, index: u8) -> Result<(), DomainError> {
        if !self.config.stages.iter().any(|s| s.index == index) {
            return Err(DomainError::Validation(format!(
                "DPI stage {index} does not exist"
            )));
        }
        self.dpi_shift_stage = Some(index);
        Ok(())
    }

    /// Clears the DPI Shift stage assignment.
    pub fn clear_dpi_shift_stage(&mut self) {
        self.dpi_shift_stage = None;
    }

    /// Header label (`"DPI Stages (3 of 5)"`).
    #[must_use]
    pub fn stage_count_label(&self) -> String {
        format!(
            "DPI Stages ({} of {})",
            self.config.stages.len(),
            DpiConfig::MAX_STAGES
        )
    }

    /// Formats the selected stage readout (`"1600 DPI"` or `"1600×1200 DPI"`).
    #[must_use]
    pub fn selected_dpi_label(&self) -> String {
        match self.current_stage() {
            Some(stage) if stage.x == stage.y => format!("{} DPI", stage.x),
            Some(stage) => format!("{}×{} DPI", stage.x, stage.y),
            None => "—".to_string(),
        }
    }

    /// Left Sensor Preview pill text (`"● Stage 3 · 1600 DPI · 1000 Hz"`).
    #[must_use]
    pub fn preview_pill_label(&self, polling_label: &str) -> String {
        let stage_num = u16::from(self.selected_stage) + 1;
        format!(
            "● Stage {stage_num} · {} · {polling_label}",
            self.selected_dpi_label()
        )
    }
}
