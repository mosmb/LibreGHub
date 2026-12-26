//! Configuration aggregate for per-application automatic profile switching.

use std::collections::HashSet;

use crate::{normalize_process_name, AppProfileRule, DomainError};

/// Persisted auto-switch settings and ordered list of application rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoSwitchConfig {
    /// Master switch enabling foreground process matching.
    pub enabled: bool,
    /// Whether to restore default hardware settings when a matched app loses focus or exits.
    pub restore_default_on_exit: bool,
    /// Ordered list of application profile rules.
    pub rules: Vec<AppProfileRule>,
}

impl Default for AutoSwitchConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            restore_default_on_exit: true,
            rules: Vec::new(),
        }
    }
}

impl AutoSwitchConfig {
    /// Validates every rule and rejects duplicate rule identifiers.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut seen_ids = HashSet::with_capacity(self.rules.len());
        for rule in &self.rules {
            rule.validate()?;
            if !seen_ids.insert(rule.id.as_str()) {
                return Err(DomainError::Validation(format!(
                    "duplicate auto-switch rule id '{}'",
                    rule.id
                )));
            }
        }
        Ok(())
    }

    /// Returns all enabled rules matching `process_name` in declaration order.
    #[must_use]
    pub fn matching_rules_for_process(&self, process_name: &str) -> Vec<&AppProfileRule> {
        if !self.enabled {
            return Vec::new();
        }
        let Ok(normalized) = normalize_process_name(process_name) else {
            return Vec::new();
        };
        self.rules
            .iter()
            .filter(|rule| rule.enabled && rule.process_name == normalized)
            .collect()
    }

    /// Validates and inserts `rule`, replacing any existing rule with the same `id`.
    pub fn upsert_rule(&mut self, rule: AppProfileRule) -> Result<(), DomainError> {
        rule.validate()?;
        if let Some(existing) = self.rules.iter_mut().find(|item| item.id == rule.id) {
            *existing = rule;
        } else {
            self.rules.push(rule);
        }
        Ok(())
    }

    /// Removes the rule with the given `id`, returning `true` if a rule was removed.
    pub fn remove_rule(&mut self, id: &str) -> bool {
        let before = self.rules.len();
        self.rules.retain(|rule| rule.id != id);
        self.rules.len() != before
    }

    /// Toggles `enabled` on the rule with the given `id`, returning `true` if found.
    pub fn toggle_rule(&mut self, id: &str) -> bool {
        if let Some(rule) = self.rules.iter_mut().find(|item| item.id == id) {
            rule.enabled = !rule.enabled;
            return true;
        }
        false
    }
}
