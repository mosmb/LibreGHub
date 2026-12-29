//! Expanded 5-category G HUB `settings.db` import modal state model.

use domain::{DomainError, FullImportReport, MacroPlaybackMode};

use crate::full_payload_rule_summary;

/// Category filter pill inside the expanded G HUB import modal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ImportAssetCategory {
    /// Show every imported asset category.
    #[default]
    All,
    /// Device profiles (DPI, polling, lighting, assignments).
    Profiles,
    /// 4-mode software macros.
    Macros,
    /// Custom per-key RGB lighting themes.
    PerKeyRgb,
    /// Headset equalizer and acoustic DSP presets.
    HeadsetEq,
    /// Foreground application auto-switch rules.
    AppRules,
}

impl ImportAssetCategory {
    /// Ordered filter pills matching the Nocturne v1.0 Import Modal.
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Profiles,
        Self::Macros,
        Self::PerKeyRgb,
        Self::HeadsetEq,
        Self::AppRules,
    ];

    /// Human-readable pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Profiles => "Profiles",
            Self::Macros => "Macros",
            Self::PerKeyRgb => "Per-Key RGB",
            Self::HeadsetEq => "EQ",
            Self::AppRules => "App Rules",
        }
    }
}

/// Selectable row representing one importable asset from [`FullImportReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedImportItem {
    /// Stable row index within `ExpandedImportModalState::items`.
    pub index: usize,
    /// Asset category used by the 5-tile summary strip and filter pills.
    pub category: ImportAssetCategory,
    /// Human-readable item title.
    pub title: String,
    /// Concise factual description of the asset payload.
    pub summary: String,
    /// Target device display label.
    pub device_label: String,
    /// Whether this item is checked for import.
    pub selected: bool,
}

/// Expanded 5-category G HUB import modal state built from [`FullImportReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedImportModalState {
    /// Source database path or label displayed in the modal bar.
    pub source_label: String,
    /// Whether a sibling `settings.db-wal` file was detected.
    pub wal_detected: bool,
    /// Active category filter pill.
    pub active_category: ImportAssetCategory,
    /// Total imported profiles count.
    pub profile_count: usize,
    /// Total imported software macros count.
    pub macro_count: usize,
    /// Total imported custom per-key RGB themes count.
    pub per_key_rgb_count: usize,
    /// Total imported headset EQ / acoustic DSP entries count.
    pub headset_eq_count: usize,
    /// Total synthesized auto-switch rules count.
    pub app_rule_count: usize,
    /// Flattened selectable asset checklist.
    pub items: Vec<ExpandedImportItem>,
    /// Whether read-only safety locks block executing the import.
    pub is_read_only: bool,
    /// Optional reason describing why import execution is locked.
    pub read_only_reason: Option<String>,
}

impl ExpandedImportModalState {
    /// Constructs a preview-ready expanded modal state with every asset selected by default.
    #[must_use]
    pub fn from_full_report(
        full: &FullImportReport,
        is_read_only: bool,
        read_only_reason: Option<String>,
    ) -> Self {
        let mut items = Vec::with_capacity(
            full.report.profiles.len()
                + full.macros.len()
                + full.per_key_layouts.len()
                + full.headset_eqs.len()
                + full.auto_switch_rules.len(),
        );

        for item in &full.report.profiles {
            let mut parts = Vec::new();
            if let Some(dpi) = &item.profile.dpi {
                parts.push(format!("{} DPI stages", dpi.stages.len()));
            }
            if let Some(rate) = item.profile.polling_rate {
                parts.push(rate.to_string());
            }
            if !item.profile.lighting.is_empty() {
                parts.push(format!("{} lighting zones", item.profile.lighting.len()));
            }
            if !item.profile.button_mappings.is_empty() {
                parts.push(format!("{} bindings", item.profile.button_mappings.len()));
            }
            let summary = if parts.is_empty() {
                "Empty profile".to_string()
            } else {
                parts.join(" · ")
            };
            items.push(ExpandedImportItem {
                index: items.len(),
                category: ImportAssetCategory::Profiles,
                title: item.profile.name.clone(),
                summary,
                device_label: item.device_name.clone(),
                selected: true,
            });
        }

        for mac in &full.macros {
            let mode = match &mac.playback_mode {
                MacroPlaybackMode::NoRepeat => "No Repeat",
                MacroPlaybackMode::RepeatWhileHolding => "While Held",
                MacroPlaybackMode::Toggle => "Toggle",
                MacroPlaybackMode::Sequence { .. } => "Sequence",
            };
            let steps = mac
                .steps
                .len()
                .saturating_add(mac.playback_mode.sequence_step_count());
            let step_noun = if steps == 1 { "step" } else { "steps" };
            items.push(ExpandedImportItem {
                index: items.len(),
                category: ImportAssetCategory::Macros,
                title: mac.name.clone(),
                summary: format!("{mode} · {steps} {step_noun}"),
                device_label: "All devices".to_string(),
                selected: true,
            });
        }

        for layout in &full.per_key_layouts {
            let key_count = layout.theme.len();
            let noun = if key_count == 1 {
                "key LED"
            } else {
                "key LEDs"
            };
            items.push(ExpandedImportItem {
                index: items.len(),
                category: ImportAssetCategory::PerKeyRgb,
                title: layout.theme.name().to_string(),
                summary: format!("{key_count} {noun} mapped"),
                device_label: layout
                    .device_id
                    .clone()
                    .unwrap_or_else(|| "Keyboard".to_string()),
                selected: true,
            });
        }

        for eq_item in &full.headset_eqs {
            let mut parts = Vec::new();
            if let Some(eq) = &eq_item.eq {
                parts.push(format!("{}-band EQ", eq.info.band_count));
            }
            if let Some(dsp) = &eq_item.acoustic_dsp {
                parts.push(format!("Mic Gate {} dB", dsp.noise_gate_db));
                parts.push(format!("High-Pass {} Hz", dsp.high_pass_hz));
            }
            let summary = if parts.is_empty() {
                "Headset audio preset".to_string()
            } else {
                parts.join(" · ")
            };
            items.push(ExpandedImportItem {
                index: items.len(),
                category: ImportAssetCategory::HeadsetEq,
                title: eq_item.name.clone(),
                summary,
                device_label: eq_item
                    .device_id
                    .clone()
                    .unwrap_or_else(|| "Headset".to_string()),
                selected: true,
            });
        }

        for rule in &full.auto_switch_rules {
            let title = if rule.display_name.trim().is_empty() {
                rule.process_name.clone()
            } else {
                rule.display_name.clone()
            };
            items.push(ExpandedImportItem {
                index: items.len(),
                category: ImportAssetCategory::AppRules,
                title,
                summary: full_payload_rule_summary(rule, None),
                device_label: rule.device_id.clone(),
                selected: true,
            });
        }

        Self {
            source_label: full.report.source_label.clone(),
            wal_detected: full.report.wal_detected,
            active_category: ImportAssetCategory::All,
            profile_count: full.report.profiles.len(),
            macro_count: full.macros.len(),
            per_key_rgb_count: full.per_key_layouts.len(),
            headset_eq_count: full.headset_eqs.len(),
            app_rule_count: full.auto_switch_rules.len(),
            items,
            is_read_only,
            read_only_reason,
        }
    }

    /// Switches the active category filter pill.
    pub fn select_category(&mut self, category: ImportAssetCategory) {
        self.active_category = category;
    }

    /// Returns items matching the active category filter.
    #[must_use]
    pub fn visible_items(&self) -> Vec<&ExpandedImportItem> {
        if self.active_category == ImportAssetCategory::All {
            return self.items.iter().collect();
        }
        self.items
            .iter()
            .filter(|item| item.category == self.active_category)
            .collect()
    }

    /// Returns the total count of selected items across all categories.
    #[must_use]
    pub fn selected_count(&self) -> usize {
        self.items.iter().filter(|item| item.selected).count()
    }

    /// Returns the count for a specific category tile.
    #[must_use]
    pub fn count_for(&self, category: ImportAssetCategory) -> usize {
        match category {
            ImportAssetCategory::All => self.items.len(),
            ImportAssetCategory::Profiles => self.profile_count,
            ImportAssetCategory::Macros => self.macro_count,
            ImportAssetCategory::PerKeyRgb => self.per_key_rgb_count,
            ImportAssetCategory::HeadsetEq => self.headset_eq_count,
            ImportAssetCategory::AppRules => self.app_rule_count,
        }
    }

    /// Toggles selection state for one item by global index.
    pub fn toggle_item(&mut self, index: usize) -> Result<bool, DomainError> {
        self.ensure_writable()?;
        let item = self
            .items
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("import item {index} out of bounds")))?;
        item.selected = !item.selected;
        Ok(item.selected)
    }

    /// Sets selection state for all items currently visible under `active_category`.
    pub fn set_visible_selected(&mut self, selected: bool) -> Result<(), DomainError> {
        self.ensure_writable()?;
        let cat = self.active_category;
        for item in &mut self.items {
            if cat == ImportAssetCategory::All || item.category == cat {
                item.selected = selected;
            }
        }
        Ok(())
    }

    /// Returns `true` when the primary import button is enabled.
    #[must_use]
    pub fn can_import(&self) -> bool {
        !self.is_read_only && self.selected_count() > 0
    }

    /// Primary footer CTA text (`"Import <N> Selected Items"`).
    #[must_use]
    pub fn cta_label(&self) -> String {
        let count = self.selected_count();
        if count == 1 {
            "Import 1 Selected Item".to_string()
        } else {
            format!("Import {count} Selected Items")
        }
    }

    /// Factual footer safety message.
    #[must_use]
    pub fn footer_message(&self) -> &'static str {
        if self.is_read_only {
            "Import writes locked in read-only safety mode"
        } else {
            "Imported into local Software Profiles · Zero onboard flash writes until you sync"
        }
    }

    fn ensure_writable(&self) -> Result<(), DomainError> {
        if self.is_read_only {
            return Err(DomainError::ReadOnlyMode {
                reason: self
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "read-only safety lock active".to_string()),
            });
        }
        Ok(())
    }
}
