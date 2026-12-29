//! Full-payload [`SoftwareProfile`] auto-switch coordinator for daemon ticks.

use std::collections::BTreeMap;

use domain::{AppProfileRule, AutoSwitchConfig, CustomPerKeyTheme, DomainError, SoftwareProfile};
use hidpp::{DeviceSession, HidTransport};

use crate::host_engine::{
    apply_auto_switch_rule_to_session, apply_software_profile_to_session, AppliedProfileSummary,
};

/// Tracks active foreground application matches per device and restores desktop defaults on exit.
#[derive(Debug, Clone, Default)]
pub struct SoftwareProfileAutoSwitcher {
    config: AutoSwitchConfig,
    profiles: Vec<SoftwareProfile>,
    themes: Vec<CustomPerKeyTheme>,
    active_rules_by_device: BTreeMap<String, String>,
    active_profiles_by_device: BTreeMap<String, String>,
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
            active_rules_by_device: BTreeMap::new(),
            active_profiles_by_device: BTreeMap::new(),
        }
    }

    /// Returns the first active rule identifier across devices, if any.
    #[must_use]
    pub fn active_rule_id(&self) -> Option<&str> {
        self.active_rules_by_device
            .values()
            .next()
            .map(String::as_str)
    }

    /// Returns the active rule identifier for `device_id`, if matched.
    #[must_use]
    pub fn active_rule_for_device(&self, device_id: &str) -> Option<&str> {
        self.active_rules_by_device
            .get(device_id)
            .map(String::as_str)
    }

    /// Returns the first active software profile identifier across devices, if any.
    #[must_use]
    pub fn active_profile_id(&self) -> Option<&str> {
        self.active_profiles_by_device
            .values()
            .next()
            .map(String::as_str)
    }

    /// Returns all active rule identifiers keyed by device ID.
    #[must_use]
    pub fn active_rules(&self) -> &BTreeMap<String, String> {
        &self.active_rules_by_device
    }

    /// Evaluates `foreground_app` across all matching rules per target device.
    ///
    /// Restores each previously switched device's `is_persistent_default` software profile
    /// when focus leaves matching rules. Read-only sessions are skipped with zero USB TX and
    /// are never reported as applied switches.
    pub fn evaluate_and_apply<T: HidTransport>(
        &mut self,
        foreground_app: Option<&str>,
        sessions: &mut [(String, DeviceSession<T>)],
    ) -> Result<Vec<(String, AppliedProfileSummary)>, DomainError> {
        if !self.config.enabled {
            return Ok(Vec::new());
        }
        let matched_rules: Vec<AppProfileRule> = foreground_app
            .map(|app| {
                self.config
                    .matching_rules_for_process(app)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        let mut reports = Vec::new();
        for (device_id, session) in sessions.iter_mut() {
            let rule_for_device = matched_rules
                .iter()
                .find(|r| r.device_id == *device_id)
                .or_else(|| matched_rules.iter().find(|r| r.device_id == "*"));
            let next_rule_id = rule_for_device.map(|r| r.id.as_str());
            let prev_rule_id = self
                .active_rules_by_device
                .get(device_id)
                .map(String::as_str);
            if next_rule_id == prev_rule_id {
                continue;
            }

            if let Some(rule) = rule_for_device {
                let summary =
                    apply_auto_switch_rule_to_session(session, rule, &self.profiles, &self.themes)?;
                if summary.read_only_skipped {
                    self.active_rules_by_device.remove(device_id);
                    self.active_profiles_by_device.remove(device_id);
                    continue;
                }
                self.active_rules_by_device
                    .insert(device_id.clone(), rule.id.clone());
                if let Some(pid) = &rule.target_software_profile_id {
                    self.active_profiles_by_device
                        .insert(device_id.clone(), pid.clone());
                } else {
                    self.active_profiles_by_device.remove(device_id);
                }
                if summary.any_applied() {
                    reports.push((device_id.clone(), summary));
                }
            } else {
                self.active_rules_by_device.remove(device_id);
                self.active_profiles_by_device.remove(device_id);
                if self.config.restore_default_on_exit {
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
                        if summary.any_applied() {
                            reports.push((device_id.clone(), summary));
                        }
                    }
                }
            }
        }
        Ok(reports)
    }
}
