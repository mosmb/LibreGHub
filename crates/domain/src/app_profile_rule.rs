//! Per-application auto-switch profile rule and process-name normalization.

use crate::{DomainError, DpiStage, LightingConfig, PollingRate};

/// Maps a normalized executable basename to hardware overrides on a target device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppProfileRule {
    /// Non-empty safe rule identifier slug.
    pub id: String,
    /// Normalized lowercase executable basename (for example `"cs2.exe"`).
    pub process_name: String,
    /// Human-readable application label shown in the UI.
    pub display_name: String,
    /// Target device slug, or `"*"` to match any connected device.
    pub device_id: String,
    /// Optional onboard profile slot override (`0..=4`).
    pub target_slot: Option<u8>,
    /// Optional DPI stage override.
    pub target_dpi: Option<DpiStage>,
    /// Optional polling rate override.
    pub target_polling_rate: Option<PollingRate>,
    /// Optional RGB lighting zone override.
    pub target_lighting: Option<LightingConfig>,
    /// Whether this rule participates in foreground matching.
    pub enabled: bool,
}

impl AppProfileRule {
    /// Maximum allowed length in bytes for a normalized executable basename.
    pub const MAX_PROCESS_NAME_LEN: usize = 128;
    /// Maximum allowed onboard profile slot index (`0..=4`).
    pub const MAX_TARGET_SLOT: u8 = 4;

    /// Constructs a normalized, validated application profile rule.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        process_name: &str,
        display_name: impl Into<String>,
        device_id: impl Into<String>,
        target_slot: Option<u8>,
        target_dpi: Option<DpiStage>,
        target_polling_rate: Option<PollingRate>,
        target_lighting: Option<LightingConfig>,
        enabled: bool,
    ) -> Result<Self, DomainError> {
        let rule = Self {
            id: id.into(),
            process_name: normalize_process_name(process_name)?,
            display_name: display_name.into(),
            device_id: device_id.into(),
            target_slot,
            target_dpi,
            target_polling_rate,
            target_lighting,
            enabled,
        };
        rule.validate()?;
        Ok(rule)
    }

    /// Validates all invariants on this rule, including bounds on public fields.
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_rule_id(&self.id)?;

        let normalized = normalize_process_name(&self.process_name)?;
        if normalized != self.process_name {
            return Err(DomainError::Validation(format!(
                "process_name '{}' must be normalized as '{normalized}'",
                self.process_name
            )));
        }

        if self.display_name.chars().any(char::is_control) {
            return Err(DomainError::Validation(
                "display_name cannot contain control characters".into(),
            ));
        }

        validate_device_id(&self.device_id)?;

        if let Some(slot) = self.target_slot {
            if slot > Self::MAX_TARGET_SLOT {
                return Err(DomainError::Validation(format!(
                    "target_slot {slot} exceeds maximum {}",
                    Self::MAX_TARGET_SLOT
                )));
            }
        }

        if let Some(stage) = self.target_dpi {
            DpiStage::new(stage.index, stage.x, stage.y)?;
        }

        if let Some(lighting) = self.target_lighting {
            LightingConfig::new(lighting.zone_id, lighting.effect, lighting.brightness)?;
        }

        if self.target_slot.is_none()
            && self.target_dpi.is_none()
            && self.target_polling_rate.is_none()
            && self.target_lighting.is_none()
        {
            return Err(DomainError::Validation(
                "auto-switch rule must specify at least one target action".into(),
            ));
        }

        Ok(())
    }
}

/// Extracts and lowercases an executable basename, rejecting unsafe inputs.
pub fn normalize_process_name(raw: &str) -> Result<String, DomainError> {
    if raw.chars().any(char::is_control) {
        return Err(DomainError::Validation(
            "process name cannot contain control characters".into(),
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Validation(
            "process name cannot be empty".into(),
        ));
    }
    if trimmed.split(['\\', '/']).any(|seg| seg == "..") {
        return Err(DomainError::Validation(
            "process name cannot contain '..' path segments".into(),
        ));
    }

    let basename = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim();
    if basename.is_empty() || basename == "." || basename == ".." {
        return Err(DomainError::Validation(
            "process name basename cannot be empty".into(),
        ));
    }
    if basename.contains(':') {
        return Err(DomainError::Validation(
            "process name basename cannot contain ':'".into(),
        ));
    }

    let normalized = basename.to_lowercase();
    if normalized.len() > AppProfileRule::MAX_PROCESS_NAME_LEN {
        return Err(DomainError::Validation(format!(
            "process name exceeds maximum length of {} bytes",
            AppProfileRule::MAX_PROCESS_NAME_LEN
        )));
    }

    Ok(normalized)
}

fn validate_rule_id(id: &str) -> Result<(), DomainError> {
    let valid = !id.is_empty()
        && id != "."
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.');
    if !valid {
        return Err(DomainError::Validation(format!(
            "invalid auto-switch rule id '{id}'"
        )));
    }
    Ok(())
}

fn validate_device_id(device_id: &str) -> Result<(), DomainError> {
    if device_id == "*" {
        return Ok(());
    }
    let valid = !device_id.is_empty()
        && device_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return Err(DomainError::Validation(format!(
            "invalid auto-switch target device id '{device_id}'"
        )));
    }
    Ok(())
}
