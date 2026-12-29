//! Nocturne v1.0 parity event handlers and builders extending [`WorkbenchController`].

use data::{
    import_settings_db_full, import_settings_json_full, AudioBridgeExporter,
    AudioBridgeTarget as DataBridgeTarget,
};
use domain::{
    estimate_battery_hours, AcousticDspPreset, AppProfileRule, AssignmentBinding,
    CustomPerKeyTheme, DeviceKind, DomainError, DpiStage, FullImportReport, HeadsetEqConfig,
    HeadsetEqInfo, HeadsetEqPreset, ImportedHeadsetEq, ImportedPerKeyLayout, KeyLedColor,
    LightingConfig, LightingEffect, MacroPlaybackMode, MacroStep, PollingRate, RgbColor,
    SmartShiftConfig, SoftwareMacro, SoftwareProfile,
};
use hidpp::{
    codec::{gkey::MkeyBank, onboard_profiles::OnboardMode},
    FeatureId,
};
use ui::{
    AudioBridgeTarget, BannerSeverity, BatteryBadgeView, CommitBarState, ExpandedImportModalState,
    FullPayloadRuleEditorState, ImportAssetCategory, KeyboardMBank, OperatingMode, SafetyBanner,
};
use win32_shell::{ShellAction, ShellRect};

use crate::workbench::controller::{
    format_utc_hhmm, now_epoch_secs, ActiveDrag, ManagedDevice, WorkbenchController,
};
use crate::workbench::layout::{ButtonActionPreset, HitTarget, TKL_KEYS};

/// Builds the single-location top-bar [`BatteryBadgeView`] with hours-remaining formatting.
#[must_use]
pub fn battery_badge_for_device(
    dev: &ManagedDevice,
    ctrl: &WorkbenchController,
) -> BatteryBadgeView {
    let rgb_active = dev
        .panel
        .lighting
        .first()
        .is_some_and(|cfg| !matches!(cfg.effect, LightingEffect::Off) && cfg.brightness > 0);
    let estimate = dev.battery.as_ref().and_then(|status| {
        estimate_battery_hours(dev.summary.kind, status, dev.panel.polling_rate, rgb_active)
    });
    BatteryBadgeView::from_status(dev.battery, estimate, &ctrl.theme)
}

/// Maps UI [`AudioBridgeTarget`] to the data-layer [`DataBridgeTarget`].
#[must_use]
pub const fn to_data_bridge_target(target: AudioBridgeTarget) -> DataBridgeTarget {
    match target {
        AudioBridgeTarget::EqualizerApo => DataBridgeTarget::EqualizerApo,
        AudioBridgeTarget::PipeWire => DataBridgeTarget::PipeWire,
        AudioBridgeTarget::CoreAudio => DataBridgeTarget::CoreAudioAu,
    }
}

/// Maps a [`ButtonActionPreset`] to the domain `HitTarget` dispatch cleanly for v1.0 parity.
impl WorkbenchController {
    /// Returns the human-readable active operating mode label for the bottom status bar.
    #[must_use]
    pub fn active_operating_mode(&self) -> OperatingMode {
        self.active_device()
            .map_or(OperatingMode::Host, |d| d.parity.profile_bar.operating_mode)
    }

    /// Shows a brief corner toast notification matching Nocturne v1.0.
    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.saved_toast = Some(msg.into());
        self.toast_ticks_remaining = 45;
    }

    /// Populates [`Self::expanded_import_modal`] and [`Self::full_import_report`] for mock previews.
    pub fn open_expanded_import_mock(&mut self) {
        let ro = self.has_any_read_only();
        let ro_reason = self
            .devices
            .iter()
            .find_map(|d| d.panel.read_only_reason.clone());
        let full = build_mock_full_import_report(&self.default_import_path);
        self.expanded_import_modal = Some(ExpandedImportModalState::from_full_report(
            &full, ro, ro_reason,
        ));
        self.import_report = Some(full.report.clone());
        self.full_import_report = Some(full);
    }

    /// Parses a G HUB `settings.db` or JSON export into the expanded 5-category modal state.
    pub fn load_expanded_import_path(
        &mut self,
        path: &std::path::Path,
    ) -> Result<FullImportReport, DomainError> {
        let ro = self.has_any_read_only();
        let ro_reason = self
            .devices
            .iter()
            .find_map(|d| d.panel.read_only_reason.clone());
        let is_json = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
        let res = if is_json {
            std::fs::read_to_string(path)
                .map_err(|e| DomainError::Storage(format!("read {}: {e}", path.display())))
                .and_then(|raw| import_settings_json_full(&raw))
        } else {
            import_settings_db_full(path)
        };
        match res {
            Ok(full) => {
                self.expanded_import_modal = Some(ExpandedImportModalState::from_full_report(
                    &full, ro, ro_reason,
                ));
                self.full_import_report = Some(full.clone());
                Ok(full)
            }
            Err(err) => {
                self.expanded_import_modal = None;
                self.full_import_report = None;
                Err(err)
            }
        }
    }

    /// Executes the expanded 5-category import modal into local Software Profiles (0 flash writes).
    pub fn execute_expanded_import(&mut self) -> usize {
        let Some(modal_items) = self
            .expanded_import_modal
            .as_ref()
            .filter(|m| m.can_import())
            .map(|m| (m.selected_count(), m.items.clone()))
        else {
            return 0;
        };
        let (selected_count, items) = modal_items;
        let mut profiles_imported = 0usize;
        if let Some(full) = self.full_import_report.clone() {
            let mut cat_offsets = [0usize; 5];
            for item in &items {
                let offset_slot = match item.category {
                    ImportAssetCategory::Profiles => &mut cat_offsets[0],
                    ImportAssetCategory::Macros => &mut cat_offsets[1],
                    ImportAssetCategory::PerKeyRgb => &mut cat_offsets[2],
                    ImportAssetCategory::HeadsetEq => &mut cat_offsets[3],
                    ImportAssetCategory::AppRules => &mut cat_offsets[4],
                    ImportAssetCategory::All => continue,
                };
                let local_idx = *offset_slot;
                *offset_slot += 1;
                if !item.selected {
                    continue;
                }
                match item.category {
                    ImportAssetCategory::Profiles => {
                        if let Some(src) = full.report.profiles.get(local_idx) {
                            if let Some(dev) = self
                                .devices
                                .iter_mut()
                                .find(|d| d.summary.id == src.device_id)
                            {
                                let new_id = dev.parity.next_profile_id("imported");
                                if let Ok(mut sp) =
                                    SoftwareProfile::new(&new_id, &src.device_id, &src.profile.name)
                                {
                                    sp.dpi = src.profile.dpi.clone();
                                    sp.polling_rate = src.profile.polling_rate;
                                    sp.primary_assignments = src
                                        .profile
                                        .button_mappings
                                        .iter()
                                        .filter_map(|bm| {
                                            AssignmentBinding::new(
                                                bm.control_id,
                                                domain::AssignmentAction::from_button_action(
                                                    &bm.action,
                                                ),
                                            )
                                            .ok()
                                        })
                                        .collect();
                                    dev.parity.software_profiles.push(sp);
                                    let _ = dev
                                        .parity
                                        .profile_bar
                                        .create_profile(&new_id, &src.profile.name);
                                    profiles_imported += 1;
                                }
                            }
                        }
                    }
                    ImportAssetCategory::Macros => {
                        if let Some(mac) = full.macros.get(local_idx) {
                            if let Some(dev) = self.active_device_mut() {
                                if let Some(sp) = dev.parity.active_software_profile_mut() {
                                    if let Some(existing) =
                                        sp.software_macros.iter_mut().find(|m| m.id == mac.id)
                                    {
                                        *existing = mac.clone();
                                    } else {
                                        sp.software_macros.push(mac.clone());
                                    }
                                }
                            }
                        }
                    }
                    ImportAssetCategory::PerKeyRgb => {
                        if let Some(layout) = full.per_key_layouts.get(local_idx) {
                            let _ = self.upsert_custom_per_key_theme(layout.theme.clone());
                        }
                    }
                    ImportAssetCategory::HeadsetEq => {
                        if let Some(eq_item) = full.headset_eqs.get(local_idx) {
                            let target_idx = eq_item
                                .device_id
                                .as_deref()
                                .and_then(|hint| {
                                    let lower = hint.to_ascii_lowercase();
                                    self.devices.iter().position(|d| {
                                        d.summary.id.eq_ignore_ascii_case(hint)
                                            || d.summary.name.to_ascii_lowercase().contains(&lower)
                                    })
                                })
                                .or_else(|| {
                                    self.devices
                                        .iter()
                                        .position(|d| d.summary.kind == DeviceKind::Headset)
                                })
                                .or_else(|| {
                                    self.selected_device_id.as_deref().and_then(|id| {
                                        self.devices.iter().position(|d| d.summary.id == id)
                                    })
                                });
                            if let Some(idx) = target_idx {
                                let dev = &mut self.devices[idx];
                                if let Some(eq) = eq_item.eq.clone() {
                                    dev.panel.hydrate_headset_eq(eq.clone());
                                    if let Some(sp) = dev.parity.active_software_profile_mut() {
                                        sp.headset_eq = Some(eq);
                                    }
                                }
                                if let Some(dsp) = eq_item.acoustic_dsp.clone() {
                                    dev.parity.mic_dsp.preset = dsp.clone();
                                    if let Some(sp) = dev.parity.active_software_profile_mut() {
                                        sp.acoustic_dsp = Some(dsp);
                                    }
                                }
                            }
                        }
                    }
                    ImportAssetCategory::AppRules => {
                        if let Some(rule) = full.auto_switch_rules.get(local_idx) {
                            let _ = self.upsert_auto_switch_rule(rule.clone());
                        }
                    }
                    ImportAssetCategory::All => {}
                }
            }
        }
        self.expanded_import_modal = None;
        self.import_modal = None;
        self.show_toast(format!(
            "Imported {selected_count} item(s) locally · {profiles_imported} profile(s) added · 0 flash writes"
        ));
        selected_count
    }

    /// Exports the active headset's Mic & Voice DSP preset via [`AudioBridgeExporter`].
    pub fn export_active_audio_bridge(
        &mut self,
    ) -> Result<std::path::PathBuf, domain::DomainError> {
        let export_dir = self.audio_bridge_export_dir.clone();
        let theme = self.theme;
        let (preset, target) = {
            let Some(dev) = self.active_device() else {
                return Err(domain::DomainError::Validation(
                    "no active device selected".to_string(),
                ));
            };
            (
                dev.parity.mic_dsp.preset.clone(),
                dev.parity.mic_dsp.bridge_target,
            )
        };
        let data_target = to_data_bridge_target(target);
        match AudioBridgeExporter::export_to_dir(&preset, &export_dir, data_target) {
            Ok(written_path) => {
                let fname = written_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_else(|| data_target.default_filename())
                    .to_string();
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.mic_dsp.mark_exported(fname.clone());
                    if !dev.panel.is_read_only {
                        dev.panel.safety_banner = None;
                    }
                }
                self.show_toast(format!("Exported {fname} · 0 kernel drivers"));
                Ok(written_path)
            }
            Err(err) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.panel.safety_banner = Some(SafetyBanner {
                        severity: BannerSeverity::Error,
                        title: "Audio bridge export failed".to_string(),
                        detail: err.to_string(),
                        accent_color: theme.colors.danger,
                    });
                }
                Err(err)
            }
        }
    }

    /// Applies an action preset to either the Hardware Primary layer or the software G-Shift layer.
    pub fn apply_mouse_action_preset_v1(&mut self, preset: ButtonActionPreset) {
        let control_id = self.selected_mouse_zone.control_id();
        let Some(dev) = self.active_device_mut() else {
            return;
        };
        let action = preset.to_assignment_action();
        dev.parity.set_layer_binding(control_id, action.clone());
        let layer = dev.parity.assignment_layer;
        if let Some(sp) = dev.parity.active_software_profile_mut() {
            let list = match layer {
                ui::AssignmentLayer::Primary => &mut sp.primary_assignments,
                ui::AssignmentLayer::GShift => &mut sp.gshift_assignments,
            };
            if let Some(existing) = list.iter_mut().find(|b| b.control_id == control_id) {
                existing.action = action;
            } else if let Ok(binding) = AssignmentBinding::new(control_id, action) {
                list.push(binding);
            }
        }
        if layer == ui::AssignmentLayer::Primary
            && dev.parity.profile_bar.operating_mode == OperatingMode::Onboard
        {
            let _ = dev.panel.set_button_mapping(domain::ButtonMapping {
                control_id,
                action: preset.to_action(),
                diverted: false,
            });
        }
    }

    /// Handles all Nocturne v1.0 additive [`HitTarget`] variants.
    pub(crate) fn apply_parity_hit_target(&mut self, target: HitTarget) -> ShellAction {
        match target {
            HitTarget::ToggleProfilePopover => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.profile_bar.toggle_popover();
                }
                ShellAction::Redraw
            }
            HitTarget::SelectSoftwareProfile(id) => {
                if let Some(dev) = self.active_device_mut() {
                    if dev.parity.profile_bar.select_profile(&id).is_ok() {
                        if let Some(sp) = dev.parity.active_software_profile().cloned() {
                            if let Some(dpi) = sp.dpi {
                                let max_dpi =
                                    dev.parity.dpi_editor.as_ref().map_or(32_000, |e| e.max_dpi);
                                dev.parity.dpi_editor = ui::DpiStageEditorState::new(
                                    dpi.clone(),
                                    max_dpi,
                                    sp.dpi_shift_stage,
                                )
                                .ok();
                            }
                            if let Some(snapping) = sp.angle_snapping {
                                dev.parity.advanced_sensor.angle_snapping = Some(snapping);
                            }
                            if let Some(ss) = sp.smart_shift {
                                dev.parity.advanced_sensor.smart_shift = Some(ss);
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::CreateSoftwareProfile => {
                if let Some(dev) = self.active_device_mut() {
                    let id = dev.parity.next_profile_id("profile");
                    let count = dev.parity.software_profiles.len() + 1;
                    let name = format!("Profile {count}");
                    let dev_id = dev.summary.id.clone();
                    if let Ok(sp) = SoftwareProfile::new(&id, &dev_id, &name) {
                        dev.parity.software_profiles.push(sp);
                        let _ = dev.parity.profile_bar.create_profile(&id, &name);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::DuplicateSoftwareProfile => {
                if let Some(dev) = self.active_device_mut() {
                    if let Some(active) = dev.parity.active_software_profile().cloned() {
                        let new_id = dev.parity.next_profile_id("copy");
                        let new_name = format!("{} Copy", active.name);
                        let mut cloned = active;
                        cloned.id = new_id.clone();
                        cloned.name = new_name.clone();
                        cloned.is_persistent_default = false;
                        dev.parity.software_profiles.push(cloned);
                        let _ = dev
                            .parity
                            .profile_bar
                            .duplicate_active_profile(&new_id, &new_name);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::TogglePersistentDefaultProfile => {
                if let Some(dev) = self.active_device_mut() {
                    if let Ok(is_default) = dev.parity.profile_bar.toggle_persistent_default() {
                        let active_id = dev.parity.profile_bar.active_profile_id.clone();
                        for sp in &mut dev.parity.software_profiles {
                            sp.is_persistent_default =
                                is_default && active_id.as_deref() == Some(sp.id.as_str());
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::DeleteSoftwareProfile => {
                if let Some(dev) = self.active_device_mut() {
                    if let Ok(removed_id) = dev.parity.profile_bar.delete_active_profile() {
                        dev.parity.software_profiles.retain(|p| p.id != removed_id);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SetOperatingMode(mode) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev.parity.profile_bar.set_operating_mode(mode).is_ok() {
                        dev.parity.macro_builder.host_mode = mode == OperatingMode::Host;
                        if !dev.panel.is_read_only
                            && dev.backend_has_feature(FeatureId::ONBOARD_PROFILES)
                        {
                            let hw_mode = match mode {
                                OperatingMode::Host => OnboardMode::Host,
                                OperatingMode::Onboard => OnboardMode::Onboard,
                            };
                            match dev.backend_set_onboard_mode(hw_mode) {
                                Ok(()) => dev.panel.safety_banner = None,
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "Operating mode switch failed".to_string(),
                                        detail: err.to_string(),
                                        accent_color: theme.colors.danger,
                                    });
                                }
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SyncProfileToOnboard => {
                let theme = self.theme;
                let Some((profile_name, active_slot, onboard_res, editor_dpi)) =
                    self.active_device().and_then(|dev| {
                        if !dev.parity.profile_bar.can_sync_to_onboard() || dev.panel.is_read_only {
                            return None;
                        }
                        let sp = dev.parity.active_software_profile()?;
                        let slot = dev.panel.active_slot;
                        let editor_dpi = dev.parity.dpi_editor.as_ref().map(|e| e.config.clone());
                        let mut merged = sp.clone();
                        if let Some(dpi) = editor_dpi.clone() {
                            merged.dpi = Some(dpi);
                        }
                        if merged.primary_assignments.is_empty()
                            && !dev.parity.primary_bindings.is_empty()
                        {
                            merged.primary_assignments = dev.parity.primary_bindings.clone();
                        }
                        Some((
                            sp.name.clone(),
                            slot,
                            merged.to_onboard_profile(slot),
                            editor_dpi,
                        ))
                    })
                else {
                    return ShellAction::Redraw;
                };
                let onboard = match onboard_res {
                    Ok(profile) => profile,
                    Err(err) => {
                        if let Some(dev) = self.active_device_mut() {
                            dev.panel.safety_banner = Some(SafetyBanner {
                                severity: BannerSeverity::Error,
                                title: "Onboard sync failed".to_string(),
                                detail: err.to_string(),
                                accent_color: theme.colors.danger,
                            });
                        }
                        return ShellAction::Redraw;
                    }
                };
                let slot_one_based = active_slot + 1;
                if let Some(dev) = self.active_device_mut() {
                    if let Some(slot_entry) =
                        dev.panel.slots.iter_mut().find(|s| s.slot == active_slot)
                    {
                        slot_entry.name = profile_name.clone();
                    }
                    if let Some(dpi) = onboard.dpi.clone().or(editor_dpi) {
                        let _ = dev.panel.set_dpi(dpi);
                    }
                    if let Some(rate) = onboard.polling_rate {
                        let _ = dev.panel.set_polling_rate(rate);
                    }
                    if !onboard.lighting.is_empty() {
                        let _ = dev.panel.set_lighting(onboard.lighting.clone());
                    }
                    for mapping in onboard.button_mappings {
                        let _ = dev.panel.set_button_mapping(mapping);
                    }
                    if dev.panel.supports_onboard_profiles
                        && !dev.panel.is_read_only
                        && !dev.panel.is_dirty
                    {
                        dev.panel.is_dirty = true;
                        dev.panel.commit_bar = CommitBarState::Dirty;
                    }
                }
                if self.commit_active_onboard_checked().is_ok() {
                    let hhmm = format_utc_hhmm(now_epoch_secs());
                    if let Some(dev) = self.active_device_mut() {
                        dev.parity.profile_bar.record_sync_success(
                            &profile_name,
                            slot_one_based,
                            &hhmm,
                        );
                    }
                    self.show_toast(format!(
                        "Synced \"{profile_name}\" to Onboard Slot {slot_one_based} · Verified backup saved"
                    ));
                }
                ShellAction::Redraw
            }
            HitTarget::AddDpiStage => {
                if let Some(dev) = self.active_device_mut() {
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        let next_dpi = ed
                            .current_stage()
                            .map_or(1600, |s| (s.x.saturating_add(400)).min(ed.max_dpi));
                        if ed.add_stage(next_dpi).is_ok() {
                            let updated = ed.config.clone();
                            if let Some(sp) = dev.parity.active_software_profile_mut() {
                                sp.dpi = Some(updated.clone());
                            }
                            let _ = dev.panel.set_dpi(updated);
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::RemoveDpiStage => {
                if let Some(dev) = self.active_device_mut() {
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        if ed.remove_selected_stage().is_ok() {
                            let updated = ed.config.clone();
                            let shift = ed.dpi_shift_stage;
                            if let Some(sp) = dev.parity.active_software_profile_mut() {
                                sp.dpi = Some(updated.clone());
                                sp.dpi_shift_stage = shift;
                            }
                            let _ = dev.panel.set_dpi(updated);
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::MarkDefaultDpiStage => {
                if let Some(dev) = self.active_device_mut() {
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        let _ = ed.mark_default_stage(ed.selected_stage);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::MarkDpiShiftStage => {
                if let Some(dev) = self.active_device_mut() {
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        if ed.mark_dpi_shift_stage(ed.selected_stage).is_ok() {
                            let shift = ed.dpi_shift_stage;
                            if let Some(sp) = dev.parity.active_software_profile_mut() {
                                sp.dpi_shift_stage = shift;
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::ToggleAngleSnapping => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if let Ok(enabled) = dev.parity.advanced_sensor.toggle_angle_snapping() {
                        if let Some(sp) = dev.parity.active_software_profile_mut() {
                            sp.angle_snapping = Some(enabled);
                        }
                        if !dev.panel.is_read_only
                            && dev.backend_has_feature(FeatureId::ANGLE_SNAPPING)
                        {
                            match dev.backend_set_angle_snapping(enabled) {
                                Ok(()) => dev.panel.safety_banner = None,
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "Angle snapping update failed".to_string(),
                                        detail: err.to_string(),
                                        accent_color: theme.colors.danger,
                                    });
                                }
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectSmartShiftMode(mode) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev
                        .parity
                        .advanced_sensor
                        .set_smart_shift_mode(mode)
                        .is_ok()
                    {
                        if let Some(cfg) = dev.parity.advanced_sensor.smart_shift {
                            if let Some(sp) = dev.parity.active_software_profile_mut() {
                                sp.smart_shift = Some(cfg);
                            }
                            if !dev.panel.is_read_only
                                && (dev.backend_has_feature(FeatureId::SMART_SHIFT_ENHANCED)
                                    || dev.backend_has_feature(FeatureId::SMART_SHIFT))
                            {
                                match dev.backend_set_smart_shift(cfg) {
                                    Ok(()) => dev.panel.safety_banner = None,
                                    Err(err) => {
                                        dev.panel.safety_banner = Some(SafetyBanner {
                                            severity: BannerSeverity::Error,
                                            title: "SmartShift update failed".to_string(),
                                            detail: err.to_string(),
                                            accent_color: theme.colors.danger,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SmartShiftThresholdSlider { track } => {
                self.set_smart_shift_drag(track);
                ShellAction::Redraw
            }
            HitTarget::SelectAssignmentLayer(layer) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.assignment_layer = layer;
                }
                ShellAction::Redraw
            }
            HitTarget::SelectMacroPlaybackMode(kind) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.macro_builder.set_mode_kind(kind);
                }
                ShellAction::Redraw
            }
            HitTarget::SelectMacroSequenceLane(lane) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.macro_builder.select_lane(lane);
                }
                ShellAction::Redraw
            }
            HitTarget::SaveSoftwareMacro => {
                let saved_name = if let Some(dev) = self.active_device_mut() {
                    let builder = dev.parity.macro_builder.clone();
                    if let Some(profile) = dev.parity.active_software_profile_mut() {
                        builder.save_into_profile(profile).ok().map(|m| m.name)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(name) = saved_name {
                    self.show_toast(format!("Saved macro \"{name}\" to active Software Profile"));
                }
                ShellAction::Redraw
            }
            HitTarget::SelectExtendedLightingEffect(choice) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.effect = choice;
                    let zone_id = dev.panel.lighting.first().map_or(0, |z| z.zone_id);
                    let legacy_effect = match choice {
                        ui::ExtendedLightingEffectChoice::Static => LightingEffect::Static {
                            color: dev.parity.keyboard.color,
                        },
                        ui::ExtendedLightingEffectChoice::Breathing => LightingEffect::Breathing {
                            color: dev.parity.keyboard.color,
                            period_ms: dev.parity.keyboard.speed_ms,
                        },
                        ui::ExtendedLightingEffectChoice::Cycle => LightingEffect::ColorCycle {
                            period_ms: dev.parity.keyboard.speed_ms,
                        },
                        ui::ExtendedLightingEffectChoice::Off => LightingEffect::Off,
                        _ => LightingEffect::Static {
                            color: dev.parity.keyboard.color,
                        },
                    };
                    let b = if choice == ui::ExtendedLightingEffectChoice::Off {
                        0
                    } else {
                        dev.parity.keyboard.brightness
                    };
                    if let Ok(cfg) = LightingConfig::new(zone_id, legacy_effect, b) {
                        let _ = dev.panel.set_lighting(vec![cfg]);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectWaveDirection(dir) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.wave_direction = dir;
                }
                ShellAction::Redraw
            }
            HitTarget::SelectStarlightSwatch(idx) => {
                if let Some(&token) = core_designsystem::ColorPalette::LIGHTSYNC_SWATCHES.get(idx) {
                    if let Some(dev) = self.active_device_mut() {
                        dev.parity.keyboard.star_color = RgbColor::new(token.r, token.g, token.b);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectLightingZone(zone) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.zone = zone;
                    let _ = dev
                        .panel
                        .set_per_key_paint_mode(zone == ui::LightingZoneTarget::PerKeyPaint);
                }
                ShellAction::Redraw
            }
            HitTarget::SelectInactivityDim(timeout) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.inactivity_dim = timeout;
                }
                ShellAction::Redraw
            }
            HitTarget::SelectKeyboardLayout(layout) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.layout = layout;
                }
                ShellAction::Redraw
            }
            HitTarget::SelectKeyboardMBank(bank) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev.parity.keyboard.set_m_bank(bank).is_ok()
                        && !dev.panel.is_read_only
                        && dev.backend_has_feature(FeatureId::MKEYS)
                    {
                        let hw_bank = match bank {
                            KeyboardMBank::M1 => MkeyBank::M1,
                            KeyboardMBank::M2 => MkeyBank::M2,
                            KeyboardMBank::M3 => MkeyBank::M3,
                        };
                        match dev.backend_set_mkey_leds(hw_bank) {
                            Ok(()) => dev.panel.safety_banner = None,
                            Err(err) => {
                                dev.panel.safety_banner = Some(SafetyBanner {
                                    severity: BannerSeverity::Error,
                                    title: "Macro bank LED update failed".to_string(),
                                    detail: err.to_string(),
                                    accent_color: theme.colors.danger,
                                });
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectKeyboardInteractionMode(mode) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.interaction_mode = mode;
                }
                ShellAction::Redraw
            }
            HitTarget::ToggleMicDspCard => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.mic_dsp.toggle_expanded();
                }
                ShellAction::Redraw
            }
            HitTarget::SelectMicDspPreset(preset) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.mic_dsp.select_preset(preset);
                }
                ShellAction::Redraw
            }
            HitTarget::MicDspGainSlider { track } => {
                self.set_mic_dsp_drag(0, track);
                ShellAction::Redraw
            }
            HitTarget::MicDspHighPassSlider { track } => {
                self.set_mic_dsp_drag(1, track);
                ShellAction::Redraw
            }
            HitTarget::MicDspNoiseGateSlider { track } => {
                self.set_mic_dsp_drag(2, track);
                ShellAction::Redraw
            }
            HitTarget::MicDspCompressorSlider { track } => {
                self.set_mic_dsp_drag(3, track);
                ShellAction::Redraw
            }
            HitTarget::MicDspDeEsserSlider { track } => {
                self.set_mic_dsp_drag(4, track);
                ShellAction::Redraw
            }
            HitTarget::SelectAudioBridgeTarget(target) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.mic_dsp.set_bridge_target(target);
                }
                ShellAction::Redraw
            }
            HitTarget::ExportAudioBridgeConfig => {
                let _ = self.export_active_audio_bridge();
                ShellAction::Redraw
            }
            HitTarget::ToggleOsdNotification => {
                self.osd_notifications_enabled = !self.osd_notifications_enabled;
                ShellAction::Redraw
            }
            HitTarget::AddAutoSwitchRule => {
                let seq = self.next_rule_seq;
                self.next_rule_seq = self.next_rule_seq.saturating_add(1);
                let id = format!("rule-{seq}");
                let mut draft = FullPayloadRuleEditorState::new_draft(
                    &id,
                    format!("game{seq}.exe"),
                    format!("Game Rule {seq}"),
                    "*",
                );
                draft.target_software_profile_id = Some("fps-competitive".to_string());
                draft.target_per_key_theme = Some("WASD Mint".to_string());
                draft.target_eq_preset = Some(HeadsetEqPreset::FpsFootsteps);
                draft.target_game_mode = true;
                if let Ok(rule) = draft.build_rule() {
                    let _ = self.upsert_auto_switch_rule(rule);
                }
                self.editing_rule = Some(draft);
                ShellAction::Redraw
            }
            HitTarget::EditAutoSwitchRule(rule_id) => {
                let closing = self
                    .editing_rule
                    .as_ref()
                    .is_some_and(|ed| ed.rule_id == rule_id);
                if closing {
                    self.editing_rule = None;
                } else if let Some(rule) = self
                    .auto_switch_config
                    .rules
                    .iter()
                    .find(|r| r.id == rule_id)
                {
                    self.editing_rule = Some(FullPayloadRuleEditorState::from_rule(rule));
                }
                ShellAction::Redraw
            }
            HitTarget::SaveAutoSwitchRule(_rule_id) => {
                if let Some(editor) = self.editing_rule.clone() {
                    if let Ok(rule) = editor.build_rule() {
                        let name = rule.display_name.clone();
                        let _ = self.upsert_auto_switch_rule(rule);
                        self.editing_rule = None;
                        self.show_toast(format!("Saved rule for {name}"));
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::DeleteAutoSwitchRule(rule_id) => {
                let _ = self.remove_auto_switch_rule(&rule_id);
                if self
                    .editing_rule
                    .as_ref()
                    .is_some_and(|ed| ed.rule_id == rule_id)
                {
                    self.editing_rule = None;
                }
                ShellAction::Redraw
            }
            HitTarget::CycleRuleProfile => {
                let options = self.available_profile_names();
                if let Some(ed) = self.editing_rule.as_mut() {
                    let cur = ed.target_software_profile_id.as_deref().unwrap_or("");
                    let next_idx = options
                        .iter()
                        .position(|(id, _)| id == cur)
                        .map_or(0, |i| (i + 1) % (options.len() + 1));
                    ed.target_software_profile_id = options.get(next_idx).map(|(id, _)| id.clone());
                }
                ShellAction::Redraw
            }
            HitTarget::CycleRuleTheme => {
                let themes = ["WASD Mint", "ZQSD Sky", "Stream Amber"];
                if let Some(ed) = self.editing_rule.as_mut() {
                    let cur = ed.target_per_key_theme.as_deref().unwrap_or("");
                    let next_idx = themes
                        .iter()
                        .position(|t| *t == cur)
                        .map_or(0, |i| (i + 1) % (themes.len() + 1));
                    ed.target_per_key_theme = themes.get(next_idx).map(|s| (*s).to_string());
                }
                ShellAction::Redraw
            }
            HitTarget::CycleRuleEq => {
                let eqs = [
                    Some(HeadsetEqPreset::FpsFootsteps),
                    Some(HeadsetEqPreset::VoiceClarity),
                    Some(HeadsetEqPreset::BassBoost),
                    Some(HeadsetEqPreset::Flat),
                    None,
                ];
                if let Some(ed) = self.editing_rule.as_mut() {
                    let next_idx = eqs
                        .iter()
                        .position(|e| *e == ed.target_eq_preset)
                        .map_or(0, |i| (i + 1) % eqs.len());
                    ed.target_eq_preset = eqs[next_idx];
                }
                ShellAction::Redraw
            }
            HitTarget::ToggleRuleGameMode => {
                if let Some(ed) = self.editing_rule.as_mut() {
                    ed.target_game_mode = !ed.target_game_mode;
                }
                ShellAction::Redraw
            }
            HitTarget::SelectImportCategory(cat) => {
                if let Some(modal) = self.expanded_import_modal.as_mut() {
                    modal.select_category(cat);
                    self.import_scroll_offset = 0;
                }
                ShellAction::Redraw
            }
            _ => ShellAction::None,
        }
    }

    /// Collects available `(profile_id, profile_name)` choices across connected devices.
    #[must_use]
    pub fn available_profile_names(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for dev in &self.devices {
            for sp in &dev.parity.software_profiles {
                if !out.iter().any(|(id, _)| id == &sp.id) {
                    out.push((sp.id.clone(), sp.name.clone()));
                }
            }
        }
        out
    }

    /// Resolves a software profile ID to its human-readable name.
    #[must_use]
    pub fn resolve_profile_name(&self, id: &str) -> Option<String> {
        for dev in &self.devices {
            if let Some(sp) = dev.parity.software_profiles.iter().find(|p| p.id == id) {
                return Some(sp.name.clone());
            }
        }
        None
    }

    pub(crate) fn set_smart_shift_drag(&mut self, track: ShellRect) {
        self.active_drag = Some(ActiveDrag::SmartShiftThreshold {
            x: track.x,
            w: track.w,
        });
    }

    pub(crate) fn set_mic_dsp_drag(&mut self, param: u8, track: ShellRect) {
        self.active_drag = Some(match param {
            0 => ActiveDrag::MicDspGain {
                x: track.x,
                w: track.w,
            },
            1 => ActiveDrag::MicDspHighPass {
                x: track.x,
                w: track.w,
            },
            2 => ActiveDrag::MicDspNoiseGate {
                x: track.x,
                w: track.w,
            },
            3 => ActiveDrag::MicDspCompressor {
                x: track.x,
                w: track.w,
            },
            _ => ActiveDrag::MicDspDeEsser {
                x: track.x,
                w: track.w,
            },
        });
    }

    /// Updates SmartShift or Mic DSP slider state from a horizontal drag ratio (`0.0..=1.0`).
    pub(crate) fn apply_parity_drag(&mut self, drag: ActiveDrag, ratio: f32) -> bool {
        let theme = self.theme;
        let r = ratio.clamp(0.0, 1.0);
        let Some(dev) = self.active_device_mut() else {
            return false;
        };
        match drag {
            ActiveDrag::SmartShiftThreshold { .. } => {
                let min = f32::from(SmartShiftConfig::MIN_THRESHOLD);
                let max = f32::from(SmartShiftConfig::MAX_THRESHOLD);
                let val = (min + r * (max - min)).round() as u8;
                let prev = dev
                    .parity
                    .advanced_sensor
                    .smart_shift
                    .map(|c| c.auto_disengage_threshold);
                if dev
                    .parity
                    .advanced_sensor
                    .set_smart_shift_threshold(val)
                    .is_ok()
                {
                    if let Some(cfg) = dev.parity.advanced_sensor.smart_shift {
                        if let Some(sp) = dev.parity.active_software_profile_mut() {
                            sp.smart_shift = Some(cfg);
                        }
                        if prev != Some(val)
                            && !dev.panel.is_read_only
                            && (dev.backend_has_feature(FeatureId::SMART_SHIFT_ENHANCED)
                                || dev.backend_has_feature(FeatureId::SMART_SHIFT))
                        {
                            match dev.backend_set_smart_shift(cfg) {
                                Ok(()) => dev.panel.safety_banner = None,
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "SmartShift threshold update failed".to_string(),
                                        detail: err.to_string(),
                                        accent_color: theme.colors.danger,
                                    });
                                }
                            }
                        }
                    }
                }
                true
            }
            ActiveDrag::MicDspGain { .. } => {
                let val = (-12.0 + r * 24.0).round() as i8;
                dev.parity.mic_dsp.set_mic_gain_db(val);
                true
            }
            ActiveDrag::MicDspHighPass { .. } => {
                let val = ((r * 250.0 / 5.0).round() as u16) * 5;
                dev.parity.mic_dsp.set_high_pass_hz(val);
                true
            }
            ActiveDrag::MicDspNoiseGate { .. } => {
                let val = (-80.0 + ((r * 80.0 / 2.0).round() * 2.0)) as i8;
                dev.parity.mic_dsp.set_noise_gate_db(val);
                true
            }
            ActiveDrag::MicDspCompressor { .. } => {
                let val = (1.0 + r * 9.0).round() as u8;
                dev.parity.mic_dsp.set_compressor_ratio(val);
                true
            }
            ActiveDrag::MicDspDeEsser { .. } => {
                let val = ((r * 100.0 / 5.0).round() as u8) * 5;
                dev.parity.mic_dsp.set_de_esser_level(val);
                true
            }
            _ => false,
        }
    }

    /// Handles live TKL click in either `Remap Keys` or `Custom Game Mode Picker` mode.
    pub(crate) fn handle_tkl_click_parity(&mut self, idx: usize) -> bool {
        let Some(spec) = TKL_KEYS.get(idx) else {
            return false;
        };
        let on_keys_tab = matches!(
            &self.route,
            ui::Route::DeviceStudio {
                tab: ui::StudioTab::KeyboardKeys,
                ..
            }
        );
        if !on_keys_tab {
            return false;
        }
        let Some(dev) = self.active_device_mut() else {
            return false;
        };
        if dev.parity.keyboard.interaction_mode != ui::KeyboardInteractionMode::CustomGameModePicker
        {
            return false;
        }
        let Some(usage) = crate::workbench::layout::tkl_control_to_hid_usage(spec.control_id)
        else {
            return true;
        };
        let _ = dev.parity.keyboard.toggle_game_mode_key(usage);
        let synced = dev.parity.keyboard.game_mode.clone();
        if dev.backend_has_game_mode() {
            let _ = dev.panel.set_game_mode(synced);
        }
        true
    }
}

impl ManagedDevice {
    pub(crate) fn backend_has_game_mode(&self) -> bool {
        self.panel.supports_game_mode
    }
}

/// Builds a rich deterministic mock [`domain::FullImportReport`] showcasing all 5 categories.
#[must_use]
pub fn build_mock_full_import_report(source_path: &str) -> domain::FullImportReport {
    let mut mouse_profile = domain::OnboardProfile::new(0, "FPS Competitive".to_string());
    mouse_profile.dpi = Some(
        domain::DpiConfig::new(
            2,
            vec![
                DpiStage::symmetric(0, 400).expect("valid"),
                DpiStage::symmetric(1, 800).expect("valid"),
                DpiStage::symmetric(2, 1600).expect("valid"),
                DpiStage::symmetric(3, 3200).expect("valid"),
            ],
        )
        .expect("valid"),
    );
    mouse_profile.polling_rate = Some(PollingRate::Hz1000);

    let mut kb_profile = domain::OnboardProfile::new(0, "G915 X Tactile Main".to_string());
    if let Ok(cfg) = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(127, 212, 255),
        },
        75,
    ) {
        kb_profile.lighting.push(cfg);
    }

    let report = domain::ImportReport {
        source_label: source_path.to_string(),
        wal_detected: false,
        profiles: vec![
            domain::ImportedProfile {
                device_id: "g-pro-x-lightspeed".to_string(),
                device_name: "G PRO X LIGHTSPEED".to_string(),
                device_kind: Some(domain::DeviceKind::Mouse),
                source_model_id: None,
                profile: mouse_profile,
            },
            domain::ImportedProfile {
                device_id: "g915-x-lightspeed-tkl".to_string(),
                device_name: "G915 X LIGHTSPEED TKL".to_string(),
                device_kind: Some(domain::DeviceKind::Keyboard),
                source_model_id: None,
                profile: kb_profile,
            },
        ],
        warnings: Vec::new(),
        skipped_count: 0,
        source_bytes: 0,
    };

    let macros = vec![SoftwareMacro::new(
        "rapid-ping",
        "Rapid Ping",
        MacroPlaybackMode::Sequence {
            press: vec![MacroStep::KeyDown(0xE0), MacroStep::KeyDown(0x10)],
            while_held: vec![MacroStep::DelayMs(250), MacroStep::KeyDown(0x10)],
            release: vec![MacroStep::KeyUp(0x10), MacroStep::KeyUp(0xE0)],
        },
        Vec::new(),
        0,
    )
    .expect("valid macro")];

    let keys: Vec<KeyLedColor> = [0x1Au8, 0x04, 0x16, 0x07]
        .into_iter()
        .filter_map(|code| KeyLedColor::new(code, RgbColor::new(86, 230, 165)).ok())
        .collect();
    let per_key_theme =
        CustomPerKeyTheme::new("WASD / ZQSD Competitive".to_string(), keys).expect("valid");
    let per_key_layouts = vec![ImportedPerKeyLayout {
        device_id: Some("G915 X LIGHTSPEED TKL".to_string()),
        theme: per_key_theme,
    }];

    let eq_info =
        HeadsetEqInfo::new(5, -12, 12, vec![114, 398, 1000, 5000, 10_000]).expect("valid");
    let eq_cfg = HeadsetEqConfig::new(eq_info, vec![-2, 1, 3, 6, 4]).expect("valid");
    let headset_eqs = vec![ImportedHeadsetEq {
        device_id: Some("G PRO X Headset".to_string()),
        name: "FPS Footsteps + Broadcaster Voice DSP".to_string(),
        eq: Some(eq_cfg),
        acoustic_dsp: Some(AcousticDspPreset::broadcaster()),
    }];

    let mut rule = AppProfileRule::new(
        "cs2-rule",
        "cs2.exe",
        "Counter-Strike 2",
        "g-pro-x-lightspeed",
        Some(1),
        DpiStage::symmetric(1, 400).ok(),
        Some(PollingRate::Hz2000),
        None,
        true,
    )
    .expect("valid rule");
    rule.target_software_profile_id = Some("FPS Competitive".to_string());
    rule.target_per_key_theme = Some("WASD Mint".to_string());
    rule.target_eq_preset = Some(HeadsetEqPreset::FpsFootsteps);
    rule.target_game_mode = Some(true);

    domain::FullImportReport {
        report,
        macros,
        per_key_layouts,
        headset_eqs,
        auto_switch_rules: vec![rule],
    }
}
