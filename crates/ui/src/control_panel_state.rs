//! Control panel presentation state for the selected peripheral.

use core_designsystem::DesignTheme;
use domain::{
    AutoPowerOffTimeout, ButtonMapping, CustomPerKeyTheme, DeviceCapability, DeviceInfo,
    DeviceKind, DomainError, DpiConfig, DpiStage, FnInversionState, GameModeConfig,
    HeadsetEqConfig, HeadsetEqPreset, KeyLedColor, LiftOffDistance, LightingConfig, LightingEffect,
    MacroStep, OnboardProfile, PerKeyLightingFrame, PerKeyPreset, PollingRate, ProfileBackup,
    RgbColor, SidetoneLevel, GAME_MODE_CAPS_LOCK, GAME_MODE_INSERT, GAME_MODE_NUM_LOCK,
    GAME_MODE_SCROLL_LOCK, GAME_MODE_WINDOWS,
};

use crate::{BackupHistoryViewState, BannerSeverity, CommitBarState, SafetyBanner, V2ScopeNotice};

/// Editable presentation state backing the Workbench device controls pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlPanelState {
    /// Selected device identifier.
    pub device_id: Option<String>,
    /// Selected device hardware category.
    pub device_kind: Option<DeviceKind>,
    /// Discovered onboard memory profile slots.
    pub slots: Vec<OnboardProfile>,
    /// Currently selected zero-based onboard slot index.
    pub active_slot: u8,
    /// Selected mouse DPI configuration if supported.
    pub dpi: Option<DpiConfig>,
    /// Selected polling rate if supported.
    pub polling_rate: Option<PollingRate>,
    /// Configured lighting zones if supported.
    pub lighting: Vec<LightingConfig>,
    /// Configured button or key remappings for the active profile.
    pub button_mappings: Vec<ButtonMapping>,
    /// Headset sidetone level if supported.
    pub sidetone: Option<SidetoneLevel>,
    /// Whether the device exposes onboard flash profile slots.
    pub supports_onboard_profiles: bool,
    /// Whether the device declares DPI configuration support.
    pub supports_dpi: bool,
    /// Whether `0x2202` advertises independent X/Y DPI axes.
    pub supports_independent_xy: bool,
    /// Whether `0x2202` advertises sensor lift-off distance (`LOD`) tuning.
    pub supports_lod: bool,
    /// Whether independent X/Y DPI editing is currently enabled in the UI.
    pub independent_xy_enabled: bool,
    /// Active sensor lift-off distance preset when supported.
    pub lod: Option<LiftOffDistance>,
    /// Whether the device declares polling rate configuration support.
    pub supports_polling_rate: bool,
    /// Whether `2 kHz`–`8 kHz` polling rates are supported by the device.
    pub high_speed_polling_supported: bool,
    /// Whether the device declares RGB/LIGHTSYNC lighting support.
    pub supports_rgb_lighting: bool,
    /// Whether the device declares `0x8081` per-key RGB lighting support.
    pub supports_per_key_rgb: bool,
    /// Currently active `0x8081` per-key RGB layout preset.
    pub per_key_preset: PerKeyPreset,
    /// Whether interactive per-key RGB paint mode is active on the schematic.
    pub per_key_paint_mode: bool,
    /// Active swatch color used when painting individual keycaps.
    pub per_key_paint_color: RgbColor,
    /// Painted per-key RGB color entries applied in paint mode or loaded from a custom theme.
    pub per_key_painted: Vec<KeyLedColor>,
    /// Loaded user-authored custom per-key RGB themes.
    pub custom_themes: Vec<CustomPerKeyTheme>,
    /// Currently selected custom per-key RGB theme name, if active.
    pub selected_custom_theme: Option<String>,
    /// Whether the device declares Game Mode (`0x4521` or `0x4522`) support.
    pub supports_game_mode: bool,
    /// Current Game Mode disabled key mask and/or HID usage set.
    pub game_mode: GameModeConfig,
    /// Whether the device declares Fn-key inversion (`0x40A0`, `0x40A2`, or `0x40A3`) support.
    pub supports_fn_inversion: bool,
    /// Current Fn-key inversion state when hydrated.
    pub fn_inversion: Option<FnInversionState>,
    /// Draft macro bytecode steps staged in the Workbench macro editor.
    pub macro_steps: Vec<MacroStep>,
    /// Target onboard macro sector index for `macro_format_id == 1` devices.
    pub macro_sector: u16,
    /// Whether the device declares native USB HID headset sidetone support.
    pub supports_sidetone: bool,
    /// Whether the device declares hardware headset equalizer support (`0x8310`).
    pub supports_headset_eq: bool,
    /// Active hardware headset equalizer configuration when hydrated.
    pub headset_eq: Option<HeadsetEqConfig>,
    /// Currently selected built-in headset EQ preset, if matching one.
    pub headset_eq_preset: Option<HeadsetEqPreset>,
    /// Whether the device declares auto-power-off timeout support (`0x1F20` v2+).
    pub supports_auto_power_off: bool,
    /// Active headset auto-power-off timeout when hydrated.
    pub auto_power_off: Option<AutoPowerOffTimeout>,
    /// Available onboard profile backup history and restore gate.
    pub backup_history: BackupHistoryViewState,
    /// Whether hardware writes are fail-closed into read-only mode.
    pub is_read_only: bool,
    /// Reason describing why writes are locked in read-only mode.
    pub read_only_reason: Option<String>,
    /// Whether local edits differ from the last committed state.
    pub is_dirty: bool,
    /// Last backup timestamp/filename label displayed in the commit bar.
    pub last_backup_label: Option<String>,
    /// Concise summary of the latest multi-device LIGHTSYNC RGB sync pass.
    pub last_lighting_sync_summary: Option<String>,
    /// Persistent bottom commit bar state.
    pub commit_bar: CommitBarState,
    /// Optional factual notice for capabilities deferred to V2 (for example headsets).
    pub v2_notice: Option<V2ScopeNotice>,
    /// Optional safety notice displayed above editable controls.
    pub safety_banner: Option<SafetyBanner>,
    committed_slots: Vec<OnboardProfile>,
    committed_active_slot: u8,
    committed_dpi: Option<DpiConfig>,
    committed_lod: Option<LiftOffDistance>,
    committed_polling_rate: Option<PollingRate>,
    committed_lighting: Vec<LightingConfig>,
    committed_button_mappings: Vec<ButtonMapping>,
    committed_sidetone: Option<SidetoneLevel>,
    committed_headset_eq: Option<HeadsetEqConfig>,
    committed_auto_power_off: Option<AutoPowerOffTimeout>,
}

impl ControlPanelState {
    /// Constructs a control panel initialized from device metadata and discovered state.
    #[must_use]
    pub fn from_device(
        info: &DeviceInfo,
        slots: Vec<OnboardProfile>,
        active_slot: u8,
        sidetone: Option<SidetoneLevel>,
        read_only_reason: Option<String>,
        theme: &DesignTheme,
    ) -> Self {
        let supports_onboard_profiles = info.supports(DeviceCapability::OnboardProfiles);
        let supports_dpi = info.supports(DeviceCapability::Dpi);
        let supports_polling_rate = info.supports(DeviceCapability::PollingRate);
        let high_speed_polling_supported = info.supports(DeviceCapability::HighSpeedPolling);
        let supports_rgb_lighting = info.supports(DeviceCapability::RgbLighting);
        let supports_per_key_rgb = info.supports(DeviceCapability::PerKeyRgb);
        let supports_game_mode = info.supports(DeviceCapability::GameMode);
        let supports_fn_inversion = info.supports(DeviceCapability::FnInversion);
        let supports_sidetone = info.supports(DeviceCapability::HeadsetSidetone);
        let supports_headset_eq = info.supports(DeviceCapability::HeadsetEqualizer);
        let supports_auto_power_off = info.supports(DeviceCapability::HeadsetAutoPowerOff);
        let effective_reason = read_only_reason.or_else(|| info.read_only_reason.clone());
        let is_read_only = effective_reason.is_some();

        let resolved_slot = slots
            .iter()
            .find(|profile| profile.slot == active_slot)
            .or_else(|| slots.first());
        let resolved_slot_index = resolved_slot.map_or(active_slot, |profile| profile.slot);

        let dpi = resolved_slot.and_then(|profile| profile.dpi.clone());
        let polling_rate = resolved_slot.and_then(|profile| profile.polling_rate);
        let lighting = resolved_slot
            .map(|profile| profile.lighting.clone())
            .unwrap_or_default();
        let button_mappings = resolved_slot
            .map(|profile| profile.button_mappings.clone())
            .unwrap_or_default();

        let safety_banner = effective_reason
            .as_deref()
            .map(|reason| SafetyBanner::read_only(reason, theme));
        let commit_bar = match &effective_reason {
            Some(reason) => CommitBarState::WriteLocked {
                reason: reason.clone(),
            },
            None if supports_onboard_profiles => CommitBarState::Synced,
            None => CommitBarState::DirectWrite,
        };
        let v2_notice = (info.kind == DeviceKind::Headset).then(V2ScopeNotice::headset_audio);

        Self {
            device_id: Some(info.id.clone()),
            device_kind: Some(info.kind),
            committed_slots: slots.clone(),
            committed_active_slot: resolved_slot_index,
            committed_dpi: dpi.clone(),
            committed_lod: None,
            committed_polling_rate: polling_rate,
            committed_lighting: lighting.clone(),
            committed_button_mappings: button_mappings.clone(),
            committed_sidetone: sidetone,
            committed_headset_eq: None,
            committed_auto_power_off: None,
            slots,
            active_slot: resolved_slot_index,
            dpi,
            polling_rate,
            lighting,
            button_mappings,
            sidetone,
            supports_onboard_profiles,
            supports_dpi,
            supports_independent_xy: false,
            supports_lod: false,
            independent_xy_enabled: false,
            lod: None,
            supports_polling_rate,
            high_speed_polling_supported,
            supports_rgb_lighting,
            supports_per_key_rgb,
            per_key_preset: PerKeyPreset::Off,
            per_key_paint_mode: false,
            per_key_paint_color: RgbColor::new(56, 189, 248),
            per_key_painted: Vec::new(),
            custom_themes: Vec::new(),
            selected_custom_theme: None,
            supports_game_mode,
            game_mode: GameModeConfig::off(),
            supports_fn_inversion,
            fn_inversion: None,
            macro_steps: Vec::new(),
            macro_sector: 6,
            supports_sidetone,
            supports_headset_eq,
            headset_eq: None,
            headset_eq_preset: None,
            supports_auto_power_off,
            auto_power_off: None,
            backup_history: BackupHistoryViewState {
                entries: Vec::new(),
                can_restore: !is_read_only && supports_onboard_profiles,
                status_message: None,
            },
            is_read_only,
            read_only_reason: effective_reason,
            is_dirty: false,
            last_backup_label: None,
            last_lighting_sync_summary: None,
            commit_bar,
            v2_notice,
            safety_banner,
        }
    }

    /// Returns polling rates permitted by the device's declared capabilities.
    #[must_use]
    pub fn available_polling_rates(&self) -> Vec<PollingRate> {
        if !self.supports_polling_rate {
            return Vec::new();
        }
        let mut rates = vec![
            PollingRate::Hz125,
            PollingRate::Hz250,
            PollingRate::Hz500,
            PollingRate::Hz1000,
        ];
        if self.high_speed_polling_supported {
            rates.push(PollingRate::Hz2000);
            rates.push(PollingRate::Hz4000);
            rates.push(PollingRate::Hz8000);
        }
        rates
    }

    /// Returns the currently active onboard profile slot if loaded.
    #[must_use]
    pub fn active_profile(&self) -> Option<&OnboardProfile> {
        self.slots
            .iter()
            .find(|profile| profile.slot == self.active_slot)
    }

    /// Returns the last committed snapshot of the active onboard profile slot, if loaded.
    #[must_use]
    pub fn committed_active_profile(&self) -> Option<&OnboardProfile> {
        self.committed_slots
            .iter()
            .find(|profile| profile.slot == self.active_slot)
    }

    /// Locks the panel into read-only safety mode and disables all mutations.
    pub fn set_read_only(&mut self, reason: impl Into<String>, theme: &DesignTheme) {
        let reason = reason.into();
        self.is_read_only = true;
        self.read_only_reason = Some(reason.clone());
        self.backup_history.can_restore = false;
        self.safety_banner = Some(SafetyBanner::read_only(reason.clone(), theme));
        self.commit_bar = CommitBarState::WriteLocked { reason };
    }

    /// Hydrates discovered `0x2202` extended sensor capabilities and current LOD.
    pub fn hydrate_extended_dpi(
        &mut self,
        supports_independent_y: bool,
        supports_lod: bool,
        lod: Option<LiftOffDistance>,
    ) {
        self.supports_independent_xy = supports_independent_y;
        self.supports_lod = supports_lod;
        self.lod = if supports_lod { lod } else { None };
        self.committed_lod = self.lod;
        if supports_independent_y {
            self.independent_xy_enabled = self
                .dpi
                .as_ref()
                .and_then(DpiConfig::current)
                .is_some_and(|stage| stage.x != stage.y);
        } else {
            self.independent_xy_enabled = false;
        }
    }

    /// Enables or disables independent X/Y DPI editing when writable and supported.
    pub fn set_independent_xy_enabled(&mut self, enabled: bool) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if enabled && !self.supports_independent_xy {
            return Err(DomainError::UnsupportedFeature(
                "sensor does not advertise independent X/Y DPI".to_string(),
            ));
        }
        self.independent_xy_enabled = enabled;
        if !enabled {
            if let Some(dpi) = self.dpi.clone() {
                let mut changed = false;
                let synced_stages: Vec<DpiStage> = dpi
                    .stages
                    .iter()
                    .map(|stage| {
                        if stage.x != stage.y {
                            changed = true;
                        }
                        DpiStage {
                            index: stage.index,
                            x: stage.x,
                            y: stage.x,
                        }
                    })
                    .collect();
                if changed {
                    let updated = DpiConfig::new(dpi.active_stage, synced_stages)?;
                    self.dpi = Some(updated.clone());
                    if let Some(slot) = self.active_slot_mut() {
                        slot.dpi = Some(updated);
                    }
                    self.recompute_dirty_state();
                }
            }
        }
        Ok(())
    }

    /// Updates sensor lift-off distance when writable and supported by `0x2202`.
    pub fn set_lod(&mut self, lod: LiftOffDistance) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_lod {
            return Err(DomainError::UnsupportedFeature(
                "sensor does not advertise lift-off distance (LOD) control".to_string(),
            ));
        }
        self.lod = Some(lod);
        self.recompute_dirty_state();
        Ok(())
    }

    /// Hydrates hardware headset equalizer state discovered from `0x8310`.
    pub fn hydrate_headset_eq(&mut self, config: HeadsetEqConfig) {
        self.supports_headset_eq = true;
        self.headset_eq_preset = detect_eq_preset(&config);
        self.headset_eq = Some(config.clone());
        self.committed_headset_eq = Some(config);
    }

    /// Updates a single hardware EQ band gain when writable and supported.
    pub fn set_headset_eq_band(&mut self, band_idx: usize, gain_db: i8) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_headset_eq {
            return Err(DomainError::UnsupportedFeature(
                "device does not support hardware headset EQ (0x8310)".to_string(),
            ));
        }
        let eq = self.headset_eq.as_mut().ok_or_else(|| {
            DomainError::UnsupportedFeature("headset EQ descriptor not hydrated".to_string())
        })?;
        eq.set_band(band_idx, gain_db)?;
        self.headset_eq_preset = detect_eq_preset(eq);
        if !self.supports_onboard_profiles {
            self.committed_headset_eq = self.headset_eq.clone();
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Applies a deterministic preset curve to the hydrated hardware EQ configuration.
    pub fn apply_headset_eq_preset(&mut self, preset: HeadsetEqPreset) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_headset_eq {
            return Err(DomainError::UnsupportedFeature(
                "device does not support hardware headset EQ (0x8310)".to_string(),
            ));
        }
        let eq = self.headset_eq.as_mut().ok_or_else(|| {
            DomainError::UnsupportedFeature("headset EQ descriptor not hydrated".to_string())
        })?;
        eq.apply_preset(preset);
        self.headset_eq_preset = Some(preset);
        if !self.supports_onboard_profiles {
            self.committed_headset_eq = self.headset_eq.clone();
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Hydrates headset auto-power-off timeout discovered from `0x1F20` v2+.
    pub fn hydrate_auto_power_off(&mut self, timeout: AutoPowerOffTimeout) {
        self.supports_auto_power_off = true;
        self.auto_power_off = Some(timeout);
        self.committed_auto_power_off = Some(timeout);
    }

    /// Updates headset auto-power-off timeout when writable and supported (`0x1F20` v2+).
    pub fn set_auto_power_off(&mut self, timeout: AutoPowerOffTimeout) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_auto_power_off {
            return Err(DomainError::UnsupportedFeature(
                "device does not support auto-power-off (0x1F20 v2+)".to_string(),
            ));
        }
        self.auto_power_off = Some(timeout);
        if !self.supports_onboard_profiles {
            self.committed_auto_power_off = Some(timeout);
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Replaces the displayed onboard backup history list.
    pub fn set_backup_entries(&mut self, backups: Vec<ProfileBackup>) {
        let can_restore = !self.is_read_only && self.supports_onboard_profiles;
        self.backup_history = BackupHistoryViewState::from_backups(&backups, can_restore);
    }

    /// Switches the active onboard memory slot when writable.
    pub fn select_slot(&mut self, slot: u8) -> Result<(), DomainError> {
        self.ensure_writable()?;
        let profile = self
            .slots
            .iter()
            .find(|profile| profile.slot == slot)
            .cloned()
            .ok_or_else(|| {
                DomainError::Validation(format!("onboard profile slot {slot} not found"))
            })?;

        self.active_slot = profile.slot;
        self.dpi = profile.dpi;
        self.independent_xy_enabled = self.supports_independent_xy
            && self
                .dpi
                .as_ref()
                .is_some_and(|d| d.stages.iter().any(|s| s.x != s.y));
        self.polling_rate = profile.polling_rate;
        self.lighting = profile.lighting;
        self.button_mappings = profile.button_mappings;
        self.recompute_dirty_state();
        Ok(())
    }

    /// Updates DPI configuration for the active profile when writable and supported.
    pub fn set_dpi(&mut self, dpi: DpiConfig) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_dpi {
            return Err(DomainError::UnsupportedFeature(
                "device does not support DPI configuration".to_string(),
            ));
        }
        let mut validated_stages = Vec::with_capacity(dpi.stages.len());
        for stage in &dpi.stages {
            let valid = DpiStage::new(stage.index, stage.x, stage.y)?;
            if validated_stages
                .iter()
                .any(|existing: &DpiStage| existing.index == valid.index)
            {
                return Err(DomainError::Validation(format!(
                    "duplicate DPI stage index {}",
                    valid.index
                )));
            }
            validated_stages.push(valid);
        }
        let validated = DpiConfig::new(dpi.active_stage, validated_stages)?;
        self.dpi = Some(validated.clone());
        if let Some(slot) = self.active_slot_mut() {
            slot.dpi = Some(validated);
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Selects an active DPI stage index within the current DPI configuration.
    pub fn set_active_dpi_stage(&mut self, stage_index: u8) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_dpi {
            return Err(DomainError::UnsupportedFeature(
                "device does not support DPI configuration".to_string(),
            ));
        }
        let current = self.dpi.clone().ok_or_else(|| {
            DomainError::UnsupportedFeature("device has no active DPI config".to_string())
        })?;
        let updated = DpiConfig::new(stage_index, current.stages)?;
        self.set_dpi(updated)
    }

    /// Updates polling rate when writable and supported by device capabilities.
    pub fn set_polling_rate(&mut self, rate: PollingRate) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_polling_rate {
            return Err(DomainError::UnsupportedFeature(
                "device does not support polling rate configuration".to_string(),
            ));
        }
        if rate.is_high_speed() && !self.high_speed_polling_supported {
            return Err(DomainError::UnsupportedFeature(format!(
                "polling rate {rate} requires HighSpeedPolling capability"
            )));
        }
        self.polling_rate = Some(rate);
        if let Some(slot) = self.active_slot_mut() {
            slot.polling_rate = Some(rate);
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Replaces lighting zone configurations for the active profile when writable and supported.
    pub fn set_lighting(&mut self, lighting: Vec<LightingConfig>) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_rgb_lighting {
            return Err(DomainError::UnsupportedFeature(
                "device does not support RGB lighting".to_string(),
            ));
        }
        let mut validated = Vec::with_capacity(lighting.len());
        for zone in &lighting {
            validated.push(LightingConfig::new(
                zone.zone_id,
                zone.effect,
                zone.brightness,
            )?);
        }
        self.lighting.clone_from(&validated);
        if let Some(slot) = self.active_slot_mut() {
            slot.lighting = validated;
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Toggles all lighting zones off or restores a static color at the provided brightness.
    pub fn toggle_rgb(
        &mut self,
        default_color: RgbColor,
        default_brightness: u8,
    ) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_rgb_lighting {
            return Err(DomainError::UnsupportedFeature(
                "device does not support RGB lighting".to_string(),
            ));
        }
        if self.lighting.is_empty() {
            return Err(DomainError::UnsupportedFeature(
                "device has no configurable lighting zones".to_string(),
            ));
        }
        let any_active = self
            .lighting
            .iter()
            .any(|zone| !matches!(zone.effect, LightingEffect::Off) && zone.brightness > 0);
        let mut updated = Vec::with_capacity(self.lighting.len());
        for zone in &self.lighting {
            let next = if any_active {
                LightingConfig::new(zone.zone_id, LightingEffect::Off, 0)?
            } else {
                LightingConfig::new(
                    zone.zone_id,
                    LightingEffect::Static {
                        color: default_color,
                    },
                    default_brightness,
                )?
            };
            updated.push(next);
        }
        self.set_lighting(updated)
    }

    /// Updates the active `0x8081` per-key RGB layout preset when writable and supported.
    pub fn set_per_key_preset(&mut self, preset: PerKeyPreset) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_per_key_rgb {
            return Err(DomainError::UnsupportedFeature(
                "device does not support per-key RGB (0x8081)".to_string(),
            ));
        }
        self.per_key_preset = preset;
        self.per_key_painted.clear();
        self.selected_custom_theme = None;
        Ok(())
    }

    /// Enables or disables interactive TKL keycap paint mode (`0x8081`).
    pub fn set_per_key_paint_mode(&mut self, enabled: bool) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_per_key_rgb {
            return Err(DomainError::UnsupportedFeature(
                "device does not support per-key RGB (0x8081)".to_string(),
            ));
        }
        self.per_key_paint_mode = enabled;
        Ok(())
    }

    /// Updates the active swatch color used by interactive per-key RGB painting.
    pub fn set_per_key_paint_color(&mut self, color: RgbColor) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_per_key_rgb {
            return Err(DomainError::UnsupportedFeature(
                "device does not support per-key RGB (0x8081)".to_string(),
            ));
        }
        self.per_key_paint_color = color;
        Ok(())
    }

    /// Paints a single physical USB HID key usage with the active paint swatch color.
    pub fn paint_key(&mut self, key_code: u8) -> Result<PerKeyLightingFrame, DomainError> {
        self.ensure_writable()?;
        if !self.supports_per_key_rgb {
            return Err(DomainError::UnsupportedFeature(
                "device does not support per-key RGB (0x8081)".to_string(),
            ));
        }
        let entry = KeyLedColor::new(key_code, self.per_key_paint_color)?;
        if let Some(existing) = self
            .per_key_painted
            .iter_mut()
            .find(|item| item.key_code == key_code)
        {
            *existing = entry;
        } else {
            if self.per_key_painted.len() >= CustomPerKeyTheme::MAX_KEYS {
                return Err(DomainError::Validation(format!(
                    "custom per-key theme key count {} exceeds maximum {}",
                    self.per_key_painted.len() + 1,
                    CustomPerKeyTheme::MAX_KEYS
                )));
            }
            self.per_key_painted.push(entry);
        }
        self.selected_custom_theme = None;
        self.per_key_preset = PerKeyPreset::Off;
        let brightness = self
            .lighting
            .first()
            .map(|zone| zone.brightness)
            .filter(|&b| b > 0)
            .unwrap_or(65);
        PerKeyLightingFrame::new(self.per_key_painted.clone(), brightness)
    }

    /// Replaces the in-memory list of saved custom per-key RGB themes.
    pub fn set_custom_themes(&mut self, themes: Vec<CustomPerKeyTheme>) {
        self.custom_themes = themes;
    }

    /// Saves the currently painted key colors as a validated custom theme and selects it.
    pub fn save_current_custom_theme(
        &mut self,
        name: String,
    ) -> Result<CustomPerKeyTheme, DomainError> {
        self.ensure_writable()?;
        if !self.supports_per_key_rgb {
            return Err(DomainError::UnsupportedFeature(
                "device does not support per-key RGB (0x8081)".to_string(),
            ));
        }
        let theme = CustomPerKeyTheme::new(name, self.per_key_painted.clone())?;
        if let Some(existing) = self
            .custom_themes
            .iter_mut()
            .find(|item| item.name().eq_ignore_ascii_case(theme.name()))
        {
            *existing = theme.clone();
        } else {
            self.custom_themes.push(theme.clone());
        }
        self.selected_custom_theme = Some(theme.name().to_string());
        Ok(theme)
    }

    /// Loads a saved custom theme into the painted preview state and returns its RAM-only frame.
    pub fn apply_custom_theme(&mut self, name: &str) -> Result<PerKeyLightingFrame, DomainError> {
        self.ensure_writable()?;
        if !self.supports_per_key_rgb {
            return Err(DomainError::UnsupportedFeature(
                "device does not support per-key RGB (0x8081)".to_string(),
            ));
        }
        let theme = self
            .custom_themes
            .iter()
            .find(|item| item.name().eq_ignore_ascii_case(name.trim()))
            .cloned()
            .ok_or_else(|| {
                DomainError::Validation(format!("custom per-key theme '{}' not found", name.trim()))
            })?;
        let brightness = self
            .lighting
            .first()
            .map(|zone| zone.brightness)
            .filter(|&b| b > 0)
            .unwrap_or(65);
        let frame = theme.to_frame(brightness)?;
        self.per_key_painted = theme.entries().to_vec();
        self.per_key_preset = PerKeyPreset::Off;
        self.selected_custom_theme = Some(theme.name().to_string());
        Ok(frame)
    }

    /// Hydrates keyboard Game Mode state discovered from `0x4521`.
    pub fn hydrate_game_mode(&mut self, config: GameModeConfig) {
        self.supports_game_mode = true;
        self.game_mode = config;
    }

    /// Updates keyboard Game Mode configuration when writable and supported.
    pub fn set_game_mode(&mut self, config: GameModeConfig) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_game_mode {
            return Err(DomainError::UnsupportedFeature(
                "device does not support Game Mode (0x4521/0x4522)".to_string(),
            ));
        }
        self.game_mode = config;
        Ok(())
    }

    /// Returns whether `usage` is disabled via either `0x4522` usages or its `0x4521` mask bit.
    #[must_use]
    pub fn is_game_mode_usage_disabled(&self, usage: u8) -> bool {
        if self.game_mode.disabled_usages().contains(&usage) {
            return true;
        }
        game_mode_mask_bit(usage).is_some_and(|bit| (self.game_mode.disabled_mask() & bit) != 0)
    }

    /// Toggles a single USB HID usage in the Game Mode disable set and returns the next config.
    pub fn toggle_game_mode_usage(&mut self, usage: u8) -> Result<GameModeConfig, DomainError> {
        self.ensure_writable()?;
        if !self.supports_game_mode {
            return Err(DomainError::UnsupportedFeature(
                "device does not support Game Mode (0x4521/0x4522)".to_string(),
            ));
        }
        if usage == 0x00 {
            return Err(DomainError::Validation(
                "game mode HID usage 0x00 is reserved and cannot be disabled".to_string(),
            ));
        }
        let mut mask = self.game_mode.disabled_mask();
        let mut usages = self.game_mode.disabled_usages().to_vec();
        let mask_bit = game_mode_mask_bit(usage);
        if self.is_game_mode_usage_disabled(usage) {
            usages.retain(|&item| item != usage);
            if let Some(bit) = mask_bit {
                mask &= !bit;
            }
        } else {
            if !usages.contains(&usage) {
                usages.push(usage);
            }
            if let Some(bit) = mask_bit {
                mask |= bit;
            }
        }
        let next = GameModeConfig::new(mask, usages)?;
        self.game_mode = next.clone();
        Ok(next)
    }

    /// Hydrates keyboard Fn-key inversion state discovered from `0x40A0..=0x40A3`.
    pub fn hydrate_fn_inversion(&mut self, state: FnInversionState) {
        self.supports_fn_inversion = true;
        self.fn_inversion = Some(state);
    }

    /// Updates keyboard Fn-key inversion toggle when writable and supported.
    pub fn set_fn_inversion(&mut self, inverted: bool) -> Result<FnInversionState, DomainError> {
        self.ensure_writable()?;
        if !self.supports_fn_inversion {
            return Err(DomainError::UnsupportedFeature(
                "device does not support Fn inversion (0x40A0/0x40A2/0x40A3)".to_string(),
            ));
        }
        let next = match self.fn_inversion {
            Some(mut current) => {
                current.inverted = inverted;
                current
            }
            None => FnInversionState::simple(inverted),
        };
        self.fn_inversion = Some(next);
        Ok(next)
    }

    /// Appends a step to the Workbench macro editor draft list when writable.
    pub fn add_macro_step(&mut self, step: MacroStep) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if self.macro_steps.len() >= 64 {
            return Err(DomainError::Validation(
                "macro editor draft reached 64-step limit".to_string(),
            ));
        }
        self.macro_steps.push(step);
        Ok(())
    }

    /// Clears all staged steps in the Workbench macro editor draft list when writable.
    pub fn clear_macro_steps(&mut self) -> Result<(), DomainError> {
        self.ensure_writable()?;
        self.macro_steps.clear();
        Ok(())
    }

    /// Inserts or replaces a button/key mapping for the active profile when writable.
    pub fn set_button_mapping(&mut self, mapping: ButtonMapping) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if let Some(existing) = self
            .button_mappings
            .iter_mut()
            .find(|entry| entry.control_id == mapping.control_id)
        {
            *existing = mapping;
        } else {
            self.button_mappings.push(mapping);
        }
        let updated = self.button_mappings.clone();
        if let Some(slot) = self.active_slot_mut() {
            slot.button_mappings = updated;
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Updates headset sidetone level when writable and supported.
    pub fn set_sidetone(&mut self, level: SidetoneLevel) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_sidetone {
            return Err(DomainError::UnsupportedFeature(
                "device does not support headset sidetone".to_string(),
            ));
        }
        self.sidetone = Some(level);
        if !self.supports_onboard_profiles {
            self.committed_sidetone = Some(level);
        }
        self.recompute_dirty_state();
        Ok(())
    }

    /// Discards pending local edits and restores the last committed state.
    pub fn revert(&mut self) {
        if !self.commit_bar.can_revert() {
            return;
        }
        self.slots.clone_from(&self.committed_slots);
        self.active_slot = self.committed_active_slot;
        self.dpi.clone_from(&self.committed_dpi);
        self.independent_xy_enabled = self.supports_independent_xy
            && self
                .dpi
                .as_ref()
                .is_some_and(|d| d.stages.iter().any(|s| s.x != s.y));
        self.lod = self.committed_lod;
        self.polling_rate = self.committed_polling_rate;
        self.lighting.clone_from(&self.committed_lighting);
        self.button_mappings
            .clone_from(&self.committed_button_mappings);
        self.sidetone = self.committed_sidetone;
        self.headset_eq.clone_from(&self.committed_headset_eq);
        self.headset_eq_preset = self.headset_eq.as_ref().and_then(detect_eq_preset);
        self.auto_power_off = self.committed_auto_power_off;
        self.is_dirty = false;
        if self
            .safety_banner
            .as_ref()
            .is_some_and(|banner| banner.severity == BannerSeverity::Error)
        {
            self.safety_banner = None;
        }
        self.commit_bar = self.resting_commit_bar();
    }

    /// Transitions the commit bar to `Writing` before running backup and HID++ writes.
    pub fn begin_write(&mut self) -> Result<(), DomainError> {
        self.ensure_writable()?;
        if !self.supports_onboard_profiles {
            return Err(DomainError::UnsupportedFeature(
                "device has no onboard profile slots".to_string(),
            ));
        }
        if !self.is_dirty {
            return Err(DomainError::Validation(
                "no pending onboard changes to write".to_string(),
            ));
        }
        self.commit_bar = CommitBarState::Writing;
        Ok(())
    }

    /// Marks the pending onboard write and pre-write backup as verified and committed.
    pub fn complete_write(&mut self, backup_label: impl Into<String>) {
        if self.is_read_only || !matches!(self.commit_bar, CommitBarState::Writing) {
            return;
        }
        let label = backup_label.into();
        self.committed_slots.clone_from(&self.slots);
        self.committed_active_slot = self.active_slot;
        self.committed_dpi.clone_from(&self.dpi);
        self.committed_lod = self.lod;
        self.committed_polling_rate = self.polling_rate;
        self.committed_lighting.clone_from(&self.lighting);
        self.committed_button_mappings
            .clone_from(&self.button_mappings);
        self.committed_sidetone = self.sidetone;
        self.committed_headset_eq.clone_from(&self.headset_eq);
        self.committed_auto_power_off = self.auto_power_off;
        self.is_dirty = false;
        self.last_backup_label = Some(label.clone());
        if self
            .safety_banner
            .as_ref()
            .is_some_and(|banner| banner.severity == BannerSeverity::Error)
        {
            self.safety_banner = None;
        }
        self.commit_bar = CommitBarState::Saved {
            backup_label: label,
        };
    }

    /// Updates the committed snapshot and clears `Dirty` after a direct hardware tray action.
    pub fn sync_committed_snapshot(&mut self) {
        if self.is_read_only || !matches!(self.commit_bar, CommitBarState::Dirty) {
            return;
        }
        self.committed_slots.clone_from(&self.slots);
        self.committed_active_slot = self.active_slot;
        self.committed_dpi.clone_from(&self.dpi);
        self.committed_lod = self.lod;
        self.committed_polling_rate = self.polling_rate;
        self.committed_lighting.clone_from(&self.lighting);
        self.committed_button_mappings
            .clone_from(&self.button_mappings);
        self.committed_sidetone = self.sidetone;
        self.committed_headset_eq.clone_from(&self.headset_eq);
        self.committed_auto_power_off = self.auto_power_off;
        self.is_dirty = false;
        self.commit_bar = self.resting_commit_bar();
    }

    /// Records a failed backup or write while preserving dirty edits for retry or revert.
    pub fn fail_write(&mut self, error: &DomainError, theme: &DesignTheme) {
        self.is_dirty = self.supports_onboard_profiles && !self.is_read_only;
        self.commit_bar = if self.is_read_only {
            CommitBarState::WriteLocked {
                reason: self
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "read-only safety lock active".to_string()),
            }
        } else if self.supports_onboard_profiles {
            CommitBarState::Dirty
        } else {
            CommitBarState::DirectWrite
        };
        if !self.is_read_only {
            self.safety_banner = Some(SafetyBanner {
                severity: BannerSeverity::Error,
                title: "Onboard write failed".to_string(),
                detail: error.to_string(),
                accent_color: theme.colors.danger,
            });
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
        if matches!(self.commit_bar, CommitBarState::Writing) {
            return Err(DomainError::Validation(
                "write already in progress".to_string(),
            ));
        }
        Ok(())
    }

    fn active_slot_mut(&mut self) -> Option<&mut OnboardProfile> {
        let active_slot = self.active_slot;
        self.slots
            .iter_mut()
            .find(|profile| profile.slot == active_slot)
    }

    fn resting_commit_bar(&self) -> CommitBarState {
        if self.is_read_only {
            CommitBarState::WriteLocked {
                reason: self
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "read-only safety lock active".to_string()),
            }
        } else if !self.supports_onboard_profiles {
            CommitBarState::DirectWrite
        } else {
            CommitBarState::Synced
        }
    }

    /// Updates displayed lighting state from a RAM-only multi-device sync without dirtying onboard edits.
    pub fn apply_synced_lighting(&mut self, config: LightingConfig) {
        if let Some(existing) = self
            .lighting
            .iter_mut()
            .find(|z| z.zone_id == config.zone_id)
        {
            *existing = config;
        } else if let Some(first) = self.lighting.first_mut() {
            *first = config;
        } else {
            self.lighting.push(config);
        }
        let updated = self.lighting.clone();
        self.committed_lighting.clone_from(&updated);
        if let Some(slot) = self.active_slot_mut() {
            slot.lighting.clone_from(&updated);
        }
        if let Some(committed_slot) = self
            .committed_slots
            .iter_mut()
            .find(|profile| profile.slot == self.active_slot)
        {
            committed_slot.lighting = updated;
        }
        self.recompute_dirty_state();
    }

    fn recompute_dirty_state(&mut self) {
        let dirty = self.slots != self.committed_slots
            || self.active_slot != self.committed_active_slot
            || self.dpi != self.committed_dpi
            || self.lod != self.committed_lod
            || self.polling_rate != self.committed_polling_rate
            || self.lighting != self.committed_lighting
            || self.button_mappings != self.committed_button_mappings
            || self.sidetone != self.committed_sidetone
            || self.headset_eq != self.committed_headset_eq
            || self.auto_power_off != self.committed_auto_power_off;

        self.is_dirty = dirty && self.supports_onboard_profiles;
        self.commit_bar = if self.is_read_only {
            CommitBarState::WriteLocked {
                reason: self
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "read-only safety lock active".to_string()),
            }
        } else if !self.supports_onboard_profiles {
            CommitBarState::DirectWrite
        } else if self.is_dirty {
            CommitBarState::Dirty
        } else {
            CommitBarState::Synced
        };
    }
}

impl Default for ControlPanelState {
    fn default() -> Self {
        Self {
            device_id: None,
            device_kind: None,
            slots: Vec::new(),
            active_slot: 0,
            dpi: None,
            polling_rate: None,
            lighting: Vec::new(),
            button_mappings: Vec::new(),
            sidetone: None,
            supports_onboard_profiles: false,
            supports_dpi: false,
            supports_independent_xy: false,
            supports_lod: false,
            independent_xy_enabled: false,
            lod: None,
            supports_polling_rate: false,
            high_speed_polling_supported: false,
            supports_rgb_lighting: false,
            supports_per_key_rgb: false,
            per_key_preset: PerKeyPreset::Off,
            per_key_paint_mode: false,
            per_key_paint_color: RgbColor::new(56, 189, 248),
            per_key_painted: Vec::new(),
            custom_themes: Vec::new(),
            selected_custom_theme: None,
            supports_game_mode: false,
            game_mode: GameModeConfig::off(),
            supports_fn_inversion: false,
            fn_inversion: None,
            macro_steps: Vec::new(),
            macro_sector: 6,
            supports_sidetone: false,
            supports_headset_eq: false,
            headset_eq: None,
            headset_eq_preset: None,
            supports_auto_power_off: false,
            auto_power_off: None,
            backup_history: BackupHistoryViewState::default(),
            is_read_only: false,
            read_only_reason: None,
            is_dirty: false,
            last_backup_label: None,
            last_lighting_sync_summary: None,
            commit_bar: CommitBarState::default(),
            v2_notice: None,
            safety_banner: None,
            committed_slots: Vec::new(),
            committed_active_slot: 0,
            committed_dpi: None,
            committed_lod: None,
            committed_polling_rate: None,
            committed_lighting: Vec::new(),
            committed_button_mappings: Vec::new(),
            committed_sidetone: None,
            committed_headset_eq: None,
            committed_auto_power_off: None,
        }
    }
}

fn detect_eq_preset(config: &HeadsetEqConfig) -> Option<HeadsetEqPreset> {
    HeadsetEqPreset::ALL
        .into_iter()
        .find(|preset| preset.gains_for(&config.info) == config.gains_db)
}

const fn game_mode_mask_bit(usage: u8) -> Option<u8> {
    match usage {
        0x39 => Some(GAME_MODE_CAPS_LOCK),
        0x53 => Some(GAME_MODE_NUM_LOCK),
        0x47 => Some(GAME_MODE_SCROLL_LOCK),
        0x49 => Some(GAME_MODE_INSERT),
        0xE3 | 0xE7 => Some(GAME_MODE_WINDOWS),
        _ => None,
    }
}
