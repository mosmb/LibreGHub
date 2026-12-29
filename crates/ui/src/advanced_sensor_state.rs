//! Collapsible Mouse `Advanced Sensor & Scroll` disclosure state.

use domain::{DomainError, LiftOffDistance, SmartShiftConfig, SmartShiftMode};

/// Presentation state for optional Angle Snapping, SmartShift scroll, and LOD controls.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdvancedSensorState {
    /// Whether the disclosure card is expanded (collapsed by default per Nocturne v1.0).
    pub expanded: bool,
    /// Angle Snapping state (`None` when unsupported by the connected mouse).
    pub angle_snapping: Option<bool>,
    /// SmartShift wheel mode and threshold (`None` when unsupported).
    pub smart_shift: Option<SmartShiftConfig>,
    /// Lift-off distance preset (`None` when unsupported).
    pub lod: Option<LiftOffDistance>,
}

impl AdvancedSensorState {
    /// Returns `true` when at least one advanced capability is advertised.
    #[must_use]
    pub const fn has_any_capability(&self) -> bool {
        self.angle_snapping.is_some() || self.smart_shift.is_some() || self.lod.is_some()
    }

    /// Toggles disclosure expansion state.
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Sets Angle Snapping when supported by the connected mouse.
    pub fn set_angle_snapping(&mut self, enabled: bool) -> Result<(), DomainError> {
        if self.angle_snapping.is_none() {
            return Err(DomainError::UnsupportedFeature(
                "angle snapping".to_string(),
            ));
        }
        self.angle_snapping = Some(enabled);
        Ok(())
    }

    /// Toggles Angle Snapping when supported by the connected mouse.
    pub fn toggle_angle_snapping(&mut self) -> Result<bool, DomainError> {
        let Some(current) = self.angle_snapping else {
            return Err(DomainError::UnsupportedFeature(
                "angle snapping".to_string(),
            ));
        };
        let next = !current;
        self.angle_snapping = Some(next);
        Ok(next)
    }

    /// Sets the SmartShift scroll wheel mode when supported.
    pub fn set_smart_shift_mode(&mut self, mode: SmartShiftMode) -> Result<(), DomainError> {
        let Some(cfg) = self.smart_shift.as_mut() else {
            return Err(DomainError::UnsupportedFeature("SmartShift".to_string()));
        };
        cfg.mode = mode;
        Ok(())
    }

    /// Updates the SmartShift auto-disengage threshold, clamped to `1..=255`.
    pub fn set_smart_shift_threshold(&mut self, threshold: u8) -> Result<u8, DomainError> {
        let Some(cfg) = self.smart_shift.as_mut() else {
            return Err(DomainError::UnsupportedFeature("SmartShift".to_string()));
        };
        let clamped = threshold.clamp(
            SmartShiftConfig::MIN_THRESHOLD,
            SmartShiftConfig::MAX_THRESHOLD,
        );
        cfg.auto_disengage_threshold = clamped;
        Ok(clamped)
    }

    /// Updates the sensor lift-off distance preset when supported.
    pub fn set_lod(&mut self, lod: LiftOffDistance) -> Result<(), DomainError> {
        if self.lod.is_none() {
            return Err(DomainError::UnsupportedFeature(
                "lift-off distance".to_string(),
            ));
        }
        self.lod = Some(lod);
        Ok(())
    }

    /// Factual collapsed summary subtitle omitting every unsupported capability.
    #[must_use]
    pub fn collapsed_summary(&self) -> String {
        let mut parts = Vec::with_capacity(3);
        if let Some(enabled) = self.angle_snapping {
            let state = if enabled { "On" } else { "Off" };
            parts.push(format!("Angle Snapping ({state})"));
        }
        if let Some(cfg) = self.smart_shift {
            let mode = match cfg.mode {
                SmartShiftMode::Ratchet => "Ratchet",
                SmartShiftMode::FreeSpin => "Free-Spin",
            };
            parts.push(format!(
                "SmartShift {mode} ({})",
                cfg.auto_disengage_threshold
            ));
        }
        if let Some(lod) = self.lod {
            let label = match lod {
                LiftOffDistance::Low => "Low",
                LiftOffDistance::Medium => "Medium",
                LiftOffDistance::High => "High",
            };
            parts.push(format!("LOD {label}"));
        }
        parts.join(" · ")
    }
}
