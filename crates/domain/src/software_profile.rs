//! Unlimited local software profile model with onboard conversion helpers.

use std::collections::HashSet;

use crate::{
    AcousticDspPreset, AssignmentBinding, DomainError, DpiConfig, DpiStage, FnInversionState,
    GameModeConfig, HeadsetEqConfig, KeyboardLayout, OnboardProfile, PollingRate, SmartShiftConfig,
    SoftwareMacro, ZoneLightingConfig,
};

/// Full software-layer profile persisted locally per device without onboard slot caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftwareProfile {
    /// Stable safe identifier slug.
    pub id: String,
    /// Target LibreGHub device slug.
    pub device_id: String,
    /// Human-readable profile name.
    pub name: String,
    /// Whether this profile acts as the persistent default when no app rule matches.
    pub is_persistent_default: bool,
    /// Optional mouse DPI configuration.
    pub dpi: Option<DpiConfig>,
    /// Optional DPI-shift stage index referencing a stage inside `dpi`.
    pub dpi_shift_stage: Option<u8>,
    /// Optional mouse sensor angle-snapping toggle.
    pub angle_snapping: Option<bool>,
    /// Optional dual-mode scroll wheel SmartShift configuration.
    pub smart_shift: Option<SmartShiftConfig>,
    /// Optional USB/LIGHTSPEED polling rate.
    pub polling_rate: Option<PollingRate>,
    /// Extended multi-zone lighting configurations.
    pub lighting_zones: Vec<ZoneLightingConfig>,
    /// Optional custom per-key RGB theme name.
    pub per_key_theme: Option<String>,
    /// Physical keyboard layout associated with this profile.
    pub keyboard_layout: KeyboardLayout,
    /// Optional keyboard Game Mode disabled-key configuration.
    pub game_mode: Option<GameModeConfig>,
    /// Optional keyboard Fn-key inversion state.
    pub fn_inversion: Option<FnInversionState>,
    /// Optional hardware headset equalizer configuration.
    pub headset_eq: Option<HeadsetEqConfig>,
    /// Optional software Acoustic / Mic DSP preset.
    pub acoustic_dsp: Option<AcousticDspPreset>,
    /// Primary layer button/key bindings.
    pub primary_assignments: Vec<AssignmentBinding>,
    /// Secondary G-Shift layer button/key bindings.
    pub gshift_assignments: Vec<AssignmentBinding>,
    /// Software macros (supporting all four G HUB playback modes).
    pub software_macros: Vec<SoftwareMacro>,
}

impl SoftwareProfile {
    /// Maximum UTF-8 byte length for profile IDs and device IDs.
    pub const MAX_ID_LEN: usize = 64;
    /// Maximum UTF-8 byte length for profile names.
    pub const MAX_NAME_LEN: usize = 64;
    /// Maximum number of lighting zones per profile.
    pub const MAX_ZONES: usize = 32;
    /// Maximum number of assignment bindings per layer.
    pub const MAX_ASSIGNMENTS: usize = 256;
    /// Maximum number of software macros stored per profile.
    pub const MAX_MACROS: usize = 256;

    /// Constructs a minimal validated software profile.
    pub fn new(
        id: impl Into<String>,
        device_id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let profile = Self {
            id: id.into(),
            device_id: device_id.into(),
            name: name.into().trim().to_string(),
            is_persistent_default: false,
            dpi: None,
            dpi_shift_stage: None,
            angle_snapping: None,
            smart_shift: None,
            polling_rate: None,
            lighting_zones: Vec::new(),
            per_key_theme: None,
            keyboard_layout: KeyboardLayout::default(),
            game_mode: None,
            fn_inversion: None,
            headset_eq: None,
            acoustic_dsp: None,
            primary_assignments: Vec::new(),
            gshift_assignments: Vec::new(),
            software_macros: Vec::new(),
        };
        profile.validate()?;
        Ok(profile)
    }

    /// Validates all profile fields and cross-field invariants.
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_slug(&self.id, "software profile id", true)?;
        validate_slug(&self.device_id, "software profile device_id", false)?;

        if self.name.trim().is_empty() || self.name.len() > Self::MAX_NAME_LEN {
            return Err(DomainError::Validation(format!(
                "software profile name length must be 1..={}",
                Self::MAX_NAME_LEN
            )));
        }
        if self.name.chars().any(char::is_control) {
            return Err(DomainError::Validation(
                "software profile name cannot contain control characters".into(),
            ));
        }

        if let Some(dpi) = &self.dpi {
            for stage in &dpi.stages {
                DpiStage::new(stage.index, stage.x, stage.y)?;
            }
            DpiConfig::new(dpi.active_stage, dpi.stages.clone())?;
        }
        if let Some(shift_idx) = self.dpi_shift_stage {
            let valid = self
                .dpi
                .as_ref()
                .is_some_and(|cfg| cfg.stages.iter().any(|s| s.index == shift_idx));
            if !valid {
                return Err(DomainError::Validation(format!(
                    "dpi_shift_stage {shift_idx} does not reference a stage present in dpi config"
                )));
            }
        }
        if let Some(smart_shift) = &self.smart_shift {
            smart_shift.validate()?;
        }
        if self.lighting_zones.len() > Self::MAX_ZONES {
            return Err(DomainError::Validation(format!(
                "lighting zone count {} exceeds maximum {}",
                self.lighting_zones.len(),
                Self::MAX_ZONES
            )));
        }
        for zone in &self.lighting_zones {
            zone.validate()?;
        }
        if let Some(theme) = &self.per_key_theme {
            if theme.trim().is_empty() || theme.len() > 64 || theme.chars().any(char::is_control) {
                return Err(DomainError::Validation(
                    "per_key_theme name must be 1..=64 printable characters".into(),
                ));
            }
        }
        if let Some(game_mode) = &self.game_mode {
            GameModeConfig::new(
                game_mode.disabled_mask(),
                game_mode.disabled_usages().to_vec(),
            )?;
        }
        if let Some(eq) = &self.headset_eq {
            HeadsetEqConfig::new(eq.info.clone(), eq.gains_db.clone())?;
        }
        if let Some(dsp) = &self.acoustic_dsp {
            dsp.validate()?;
        }
        if self.primary_assignments.len() > Self::MAX_ASSIGNMENTS {
            return Err(DomainError::Validation(format!(
                "primary_assignments count {} exceeds maximum {}",
                self.primary_assignments.len(),
                Self::MAX_ASSIGNMENTS
            )));
        }
        if self.gshift_assignments.len() > Self::MAX_ASSIGNMENTS {
            return Err(DomainError::Validation(format!(
                "gshift_assignments count {} exceeds maximum {}",
                self.gshift_assignments.len(),
                Self::MAX_ASSIGNMENTS
            )));
        }
        for binding in self
            .primary_assignments
            .iter()
            .chain(self.gshift_assignments.iter())
        {
            binding.validate()?;
        }
        if self.software_macros.len() > Self::MAX_MACROS {
            return Err(DomainError::Validation(format!(
                "software_macros count {} exceeds maximum {}",
                self.software_macros.len(),
                Self::MAX_MACROS
            )));
        }
        let mut seen_macro_ids = HashSet::with_capacity(self.software_macros.len());
        for mac in &self.software_macros {
            mac.validate()?;
            if !seen_macro_ids.insert(mac.id.as_str()) {
                return Err(DomainError::Validation(format!(
                    "duplicate software macro id '{}' in profile '{}'",
                    mac.id, self.id
                )));
            }
        }
        Ok(())
    }

    /// Converts hardware-representable fields into an [`OnboardProfile`] for the given `slot`.
    ///
    /// Software-only effects, G-Shift bindings, launch/text actions, and DSP presets are omitted.
    pub fn to_onboard_profile(&self, slot: u8) -> Result<OnboardProfile, DomainError> {
        self.validate()?;
        let lighting = self
            .lighting_zones
            .iter()
            .filter_map(ZoneLightingConfig::to_basic_lighting)
            .collect();
        let button_mappings = self
            .primary_assignments
            .iter()
            .filter_map(AssignmentBinding::to_button_mapping)
            .collect();
        let macros = self
            .software_macros
            .iter()
            .filter_map(|m| m.to_onboard_macro().ok())
            .collect();
        Ok(OnboardProfile {
            slot,
            name: self.name.clone(),
            enabled: true,
            dpi: self.dpi.clone(),
            polling_rate: self.polling_rate,
            lighting,
            button_mappings,
            macros,
        })
    }

    /// Imports an [`OnboardProfile`] snapshot into a local software profile.
    pub fn from_onboard_profile(
        id: impl Into<String>,
        device_id: impl Into<String>,
        onboard: &OnboardProfile,
    ) -> Result<Self, DomainError> {
        let mut profile = Self::new(id, device_id, onboard.name.clone())?;
        profile.dpi = onboard.dpi.clone();
        profile.polling_rate = onboard.polling_rate;
        profile.lighting_zones = onboard
            .lighting
            .iter()
            .map(ZoneLightingConfig::from_basic_lighting)
            .collect();
        profile.primary_assignments = onboard
            .button_mappings
            .iter()
            .map(AssignmentBinding::from_button_mapping)
            .collect();
        profile.software_macros = onboard
            .macros
            .iter()
            .filter_map(|m| SoftwareMacro::from_onboard_macro(m).ok())
            .collect();
        profile.validate()?;
        Ok(profile)
    }
}

fn validate_slug(value: &str, field: &str, allow_dot: bool) -> Result<(), DomainError> {
    let ok = !value.is_empty()
        && value.len() <= SoftwareProfile::MAX_ID_LEN
        && value != "."
        && !value.contains("..")
        && value.bytes().all(|b| {
            b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || (allow_dot && b == b'.')
        });
    if !ok {
        return Err(DomainError::Validation(format!(
            "invalid {field} '{value}'"
        )));
    }
    Ok(())
}
