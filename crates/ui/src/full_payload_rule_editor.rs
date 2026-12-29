//! Inline expandable full-payload auto-switch rule editor state.

use domain::{AppProfileRule, DomainError, DpiStage, HeadsetEqPreset, LightingConfig, PollingRate};

/// Draft editor state for full-payload Automation auto-switch rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullPayloadRuleEditorState {
    /// Rule identifier slug.
    pub rule_id: String,
    /// Executable basename (for example `"cs2.exe"`).
    pub process_name: String,
    /// Human-readable display label.
    pub display_name: String,
    /// Target device slug or `"*"`.
    pub device_id: String,
    /// Optional onboard profile slot override (`0..=4`).
    pub target_slot: Option<u8>,
    /// Optional DPI stage override.
    pub target_dpi: Option<DpiStage>,
    /// Optional polling rate override.
    pub target_polling_rate: Option<PollingRate>,
    /// Optional RGB lighting zone override.
    pub target_lighting: Option<LightingConfig>,
    /// Selected local software profile ID (`None` = keep current).
    pub target_software_profile_id: Option<String>,
    /// Selected per-key RGB theme name (`None` = keep current).
    pub target_per_key_theme: Option<String>,
    /// Selected headset EQ preset (`None` = keep current).
    pub target_eq_preset: Option<HeadsetEqPreset>,
    /// Whether to activate the Custom Game Mode blocklist on launch.
    pub target_game_mode: bool,
    /// Whether the rule participates in foreground matching.
    pub enabled: bool,
}

impl FullPayloadRuleEditorState {
    /// Hydrates an inline editor from an existing [`AppProfileRule`].
    #[must_use]
    pub fn from_rule(rule: &AppProfileRule) -> Self {
        Self {
            rule_id: rule.id.clone(),
            process_name: rule.process_name.clone(),
            display_name: rule.display_name.clone(),
            device_id: rule.device_id.clone(),
            target_slot: rule.target_slot,
            target_dpi: rule.target_dpi,
            target_polling_rate: rule.target_polling_rate,
            target_lighting: rule.target_lighting,
            target_software_profile_id: rule.target_software_profile_id.clone(),
            target_per_key_theme: rule.target_per_key_theme.clone(),
            target_eq_preset: rule.target_eq_preset,
            target_game_mode: rule.target_game_mode.unwrap_or(false),
            enabled: rule.enabled,
        }
    }

    /// Creates a new inline rule editor draft with default enabled state.
    #[must_use]
    pub fn new_draft(
        rule_id: impl Into<String>,
        process_name: impl Into<String>,
        display_name: impl Into<String>,
        device_id: impl Into<String>,
    ) -> Self {
        Self {
            rule_id: rule_id.into(),
            process_name: process_name.into(),
            display_name: display_name.into(),
            device_id: device_id.into(),
            target_slot: None,
            target_dpi: None,
            target_polling_rate: None,
            target_lighting: None,
            target_software_profile_id: None,
            target_per_key_theme: None,
            target_eq_preset: None,
            target_game_mode: false,
            enabled: true,
        }
    }

    /// Factual compact payload badge (for example `"FPS Competitive · WASD Mint · FPS EQ"`).
    #[must_use]
    pub fn payload_summary(&self, profile_name: Option<&str>) -> String {
        format_full_payload_parts(
            profile_name.or(self.target_software_profile_id.as_deref()),
            self.target_per_key_theme.as_deref(),
            self.target_eq_preset,
            self.target_game_mode,
        )
    }

    /// Builds and validates a full-payload [`AppProfileRule`].
    pub fn build_rule(&self) -> Result<AppProfileRule, DomainError> {
        let target_per_key_theme = self
            .target_per_key_theme
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let rule = AppProfileRule {
            id: self.rule_id.clone(),
            process_name: domain::normalize_process_name(&self.process_name)?,
            display_name: self.display_name.clone(),
            device_id: self.device_id.clone(),
            target_slot: self.target_slot,
            target_dpi: self.target_dpi,
            target_polling_rate: self.target_polling_rate,
            target_lighting: self.target_lighting,
            target_software_profile_id: self.target_software_profile_id.clone(),
            target_per_key_theme,
            target_eq_preset: self.target_eq_preset,
            target_game_mode: self.target_game_mode.then_some(true),
            enabled: self.enabled,
        };
        rule.validate()?;
        Ok(rule)
    }
}

/// Formats a compact factual full-payload badge for an [`AppProfileRule`].
#[must_use]
pub fn full_payload_rule_summary(rule: &AppProfileRule, profile_name: Option<&str>) -> String {
    format_full_payload_parts(
        profile_name.or(rule.target_software_profile_id.as_deref()),
        rule.target_per_key_theme.as_deref(),
        rule.target_eq_preset,
        rule.target_game_mode.unwrap_or(false),
    )
}

fn format_full_payload_parts(
    profile_label: Option<&str>,
    per_key_theme: Option<&str>,
    eq_preset: Option<HeadsetEqPreset>,
    game_mode: bool,
) -> String {
    let mut parts = Vec::with_capacity(4);
    if let Some(name) = profile_label.filter(|s| !s.trim().is_empty()) {
        parts.push(name.trim().to_string());
    }
    if let Some(theme) = per_key_theme.filter(|s| !s.trim().is_empty()) {
        parts.push(theme.trim().to_string());
    }
    if let Some(preset) = eq_preset {
        let short = match preset {
            HeadsetEqPreset::Flat => "Flat EQ",
            HeadsetEqPreset::BassBoost => "Bass EQ",
            HeadsetEqPreset::FpsFootsteps => "FPS EQ",
            HeadsetEqPreset::VoiceClarity => "Voice EQ",
        };
        parts.push(short.to_string());
    }
    if game_mode {
        parts.push("Game Mode".to_string());
    }
    if parts.is_empty() {
        "Keep current".to_string()
    } else {
        parts.join(" · ")
    }
}
