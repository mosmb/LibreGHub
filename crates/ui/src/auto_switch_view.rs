//! Presentation state models for per-application auto-switch rules and status.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{AppProfileRule, AutoSwitchConfig, LightingConfig, LightingEffect};

use crate::{full_payload_rule_summary, human_color_name};

/// View model for a single auto-switch rule row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoSwitchRuleView {
    /// Stable rule identifier.
    pub id: String,
    /// Display name for the application.
    pub display_name: String,
    /// Normalized lowercase executable basename.
    pub process_name: String,
    /// Target device slug, or `"*"` for all connected devices.
    pub device_id: String,
    /// Compact summary of target overrides (for example `"Slot 2 · 800 DPI · 2000 Hz"`).
    pub summary_label: String,
    /// Whether this rule is enabled.
    pub enabled: bool,
    /// Whether this rule is currently matched and active.
    pub is_active: bool,
    /// Status badge color token from the active theme.
    pub badge_color: ColorToken,
}

/// Complete presentation state for the auto-switch control section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoSwitchViewState {
    /// Master auto-switch toggle state.
    pub enabled: bool,
    /// Whether defaults are restored when the matched application loses focus or exits.
    pub restore_default_on_exit: bool,
    /// Whether LibreGHub is configured to launch at Windows sign-in.
    pub start_with_windows: bool,
    /// Whether corner On-Screen Display (OSD) switch notifications are enabled.
    pub osd_enabled: bool,
    /// Most recently observed foreground executable basename, if any.
    pub foreground_process: Option<String>,
    /// Active matched rule identifier when enabled and matching an enabled rule.
    pub active_rule_id: Option<String>,
    /// Header status summary label.
    pub status_label: String,
    /// Header status accent color token from the active theme.
    pub status_color: ColorToken,
    /// Ordered rule view rows.
    pub rules: Vec<AutoSwitchRuleView>,
}

impl AutoSwitchViewState {
    /// Builds an [`AutoSwitchViewState`] from domain configuration and live foreground state.
    #[must_use]
    pub fn from_config(
        config: &AutoSwitchConfig,
        foreground_process: Option<&str>,
        active_rule_id: Option<&str>,
        start_with_windows: bool,
        theme: &DesignTheme,
    ) -> Self {
        let active_rule = if config.enabled {
            active_rule_id.and_then(|id| {
                config
                    .rules
                    .iter()
                    .find(|rule| rule.enabled && rule.id == id)
            })
        } else {
            None
        };

        let (status_label, status_color) = if !config.enabled {
            ("Auto-switch paused".to_string(), theme.colors.text_tertiary)
        } else if let Some(rule) = active_rule {
            let label = if rule.display_name.trim().is_empty() {
                rule.process_name.as_str()
            } else {
                rule.display_name.as_str()
            };
            (format!("Active: {label}"), theme.colors.success)
        } else {
            ("Watching foreground app".to_string(), theme.colors.accent)
        };

        let resolved_active_id = active_rule.map(|rule| rule.id.clone());

        let rules = config
            .rules
            .iter()
            .map(|rule| {
                let is_active =
                    rule.enabled && resolved_active_id.as_deref() == Some(rule.id.as_str());
                let badge_color = if is_active {
                    theme.colors.success
                } else if config.enabled && rule.enabled {
                    theme.colors.accent
                } else {
                    theme.colors.text_tertiary
                };
                AutoSwitchRuleView {
                    id: rule.id.clone(),
                    display_name: rule.display_name.clone(),
                    process_name: rule.process_name.clone(),
                    device_id: rule.device_id.clone(),
                    summary_label: format_rule_summary(rule),
                    enabled: rule.enabled,
                    is_active,
                    badge_color,
                }
            })
            .collect();

        Self {
            enabled: config.enabled,
            restore_default_on_exit: config.restore_default_on_exit,
            start_with_windows,
            osd_enabled: false,
            foreground_process: foreground_process.map(str::to_string),
            active_rule_id: resolved_active_id,
            status_label,
            status_color,
            rules,
        }
    }

    /// Builder setting whether corner OSD switch notifications are enabled.
    #[must_use]
    pub const fn with_osd_enabled(mut self, enabled: bool) -> Self {
        self.osd_enabled = enabled;
        self
    }

    /// Updates the OSD switch notification preference.
    pub fn set_osd_enabled(&mut self, enabled: bool) {
        self.osd_enabled = enabled;
    }

    /// Toggles the OSD switch notification preference and returns the new value.
    pub fn toggle_osd(&mut self) -> bool {
        self.osd_enabled = !self.osd_enabled;
        self.osd_enabled
    }
}

fn format_rule_summary(rule: &AppProfileRule) -> String {
    let mut parts = Vec::with_capacity(4);
    if let Some(slot) = rule.target_slot {
        parts.push(format!("Slot {}", u16::from(slot) + 1));
    }
    if let Some(dpi) = rule.target_dpi {
        if dpi.x == dpi.y {
            parts.push(format!("{} DPI", dpi.x));
        } else {
            parts.push(format!("{}×{} DPI", dpi.x, dpi.y));
        }
    }
    if let Some(rate) = rule.target_polling_rate {
        parts.push(rate.to_string());
    }
    if let Some(lighting) = rule.target_lighting {
        parts.push(format_lighting_summary(lighting));
    }
    if rule.target_software_profile_id.is_some()
        || rule.target_per_key_theme.is_some()
        || rule.target_eq_preset.is_some()
        || rule.target_game_mode == Some(true)
    {
        parts.push(full_payload_rule_summary(rule, None));
    }
    parts.join(" · ")
}

fn format_lighting_summary(lighting: LightingConfig) -> String {
    match lighting.effect {
        LightingEffect::Off => "RGB Off".to_string(),
        LightingEffect::Static { color } => format!("RGB {}", human_color_name(color)),
        LightingEffect::Breathing { color, .. } => {
            format!("RGB Breathing {}", human_color_name(color))
        }
        LightingEffect::ColorCycle { .. } => "RGB Cycle".to_string(),
    }
}
