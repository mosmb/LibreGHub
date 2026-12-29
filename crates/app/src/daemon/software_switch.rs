//! Full-payload [`SoftwareProfile`] auto-switch coordinator for daemon ticks.

use domain::{AppProfileRule, AutoSwitchConfig, CustomPerKeyTheme, DomainError, SoftwareProfile};
use hidpp::{DeviceSession, HidTransport};

use crate::host_engine::{
    apply_auto_switch_rule_to_session, apply_software_profile_to_session, AppliedProfileSummary,
};

/// Tracks active foreground application matches and restores desktop defaults on exit.
#[derive(Debug, Clone, Default)]
pub struct SoftwareProfileAutoSwitcher {
    config: AutoSwitchConfig,
    profiles: Vec<SoftwareProfile>,
    themes: Vec<CustomPerKeyTheme>,
    active_rule_id: Option<String>,
    active_profile_id: Option<String>,
}

impl SoftwareProfileAutoSwitcher {
    /// Creates an auto-switcher configured with rules, local profiles, and per-key themes.
    #[must_use]
    pub fn new(
        config: AutoSwitchConfig,
        profiles: Vec<SoftwareProfile>,
        themes: Vec<CustomPerKeyTheme>,
    ) -> Self {
        Self {
            config,
            profiles,
            themes,
            active_rule_id: None,
            active_profile_id: None,
        }
    }

    /// Returns the currently active rule identifier, if matched.
    #[must_use]
    pub fn active_rule_id(&self) -> Option<&str> {
        self.active_rule_id.as_deref()
    }

    /// Returns the currently active software profile identifier, if any.
    #[must_use]
    pub fn active_profile_id(&self) -> Option<&str> {
        self.active_profile_id.as_deref()
    }

    /// Evaluates `foreground_app` and applies matching full-payload overrides to `sessions`.
    ///
    /// Restores the device's `is_persistent_default` software profile when focus leaves all
    /// matching rules. Read-only sessions are skipped with zero USB TX.
    pub fn evaluate_and_apply<T: HidTransport>(
        &mut self,
        foreground_app: Option<&str>,
        sessions: &mut [(String, DeviceSession<T>)],
    ) -> Result<Vec<(String, AppliedProfileSummary)>, DomainError> {
        if !self.config.enabled {
            return Ok(Vec::new());
        }
        let matched = foreground_app.and_then(|app| {
            self.config
                .matching_rules_for_process(app)
                .into_iter()
                .next()
        });
        let next_rule_id = matched.map(|r| r.id.clone());
        if next_rule_id == self.active_rule_id {
            return Ok(Vec::new());
        }

        let mut reports = Vec::new();
        if let Some(rule) = matched.cloned() {
            for (device_id, session) in sessions.iter_mut() {
                if !rule_targets_device(&rule, device_id) {
                    continue;
                }
                let summary = apply_auto_switch_rule_to_session(
                    session,
                    &rule,
                    &self.profiles,
                    &self.themes,
                )?;
                reports.push((device_id.clone(), summary));
            }
            self.active_profile_id = rule.target_software_profile_id.clone();
            self.active_rule_id = Some(rule.id);
        } else {
            if self.config.restore_default_on_exit {
                for (device_id, session) in sessions.iter_mut() {
                    if let Some(default_profile) = self
                        .profiles
                        .iter()
                        .find(|p| p.device_id == *device_id && p.is_persistent_default)
                    {
                        let summary = apply_software_profile_to_session(
                            session,
                            default_profile,
                            &self.themes,
                        )?;
                        reports.push((device_id.clone(), summary));
                    }
                }
            }
            self.active_rule_id = None;
            self.active_profile_id = None;
        }
        Ok(reports)
    }
}

fn rule_targets_device(rule: &AppProfileRule, device_id: &str) -> bool {
    rule.device_id == "*" || rule.device_id == device_id
}
