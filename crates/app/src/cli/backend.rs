//! Hardware-safe CLI backend trait with mock and live Windows HID++ 2.0 implementations.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use data::{
    default_auto_switch_path, default_backups_dir, default_per_key_themes_path,
    default_preferences_path, default_software_profiles_path, import_profile_from_file,
    validate_backup_for_restore, AppPreferences, FileAutoSwitchStore, FileBackupStore,
    FilePerKeyThemeStore, FilePreferencesStore, FileSoftwareProfileStore, InMemoryBackupStore,
};
use domain::{
    normalize_process_name, AppProfileRule, AutoPowerOffTimeout, AutoSwitchConfig, AutoSwitchStore,
    BatteryAlertConfig, BatteryStatus, ButtonAction, ButtonMapping, ConnectionMode,
    CustomPerKeyTheme, DeviceCapability, DeviceKind, DomainError, DpiConfig, DpiStage,
    ExtendedLightingEffect, FnInversionState, GameModeConfig, HeadsetEqConfig, LightingConfig,
    LightingEffect, LightingSyncDeviceResult, LightingSyncReport, MacroStep, OnboardBackupStore,
    OnboardProfile, PerKeyLightingFrame, PollingRate, ProfileBackup, SidetoneLevel,
    SmartShiftConfig, SmartShiftMode, SoftwareProfile, SoftwareProfileStore, UsbId, WaveDirection,
    ZoneLightingConfig,
};
use hid_windows::{redact_sensitive_text, sanitize_device_label, NativeHidTransport};
use hidpp::{
    codec::{
        dpi,
        equalizer::{EqGainPersistence, EqualizerDiagnostics},
        onboard_profiles,
        onboard_profiles::OnboardMode,
    },
    DeviceSession, FeatureId, HidTransport, MockTransport,
};

use crate::backup_scope::DeviceIdScopedBackupStore;
use crate::cli::args::{LodLevel, DEFAULT_RGB_BRIGHTNESS};
use crate::host_engine::{
    apply_auto_switch_rule_to_session, apply_software_profile_to_session, AppliedProfileSummary,
};

/// Read-only snapshot of a discovered peripheral exposed to CLI commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliDeviceSnapshot {
    /// Stable disambiguated device identifier.
    pub id: String,
    /// Sanitized display name.
    pub name: String,
    /// Peripheral category.
    pub kind: DeviceKind,
    /// Primary USB VID:PID.
    pub usb_id: UsbId,
    /// Active connection mode.
    pub connection_mode: ConnectionMode,
    /// Last read battery status, if available.
    pub battery: Option<BatteryStatus>,
    /// Last read active DPI stage, if available.
    pub dpi: Option<DpiStage>,
    /// Last read polling rate, if available.
    pub polling_rate: Option<PollingRate>,
    /// Active 1-based onboard profile slot, if available.
    pub active_profile_slot: Option<u8>,
    /// Total onboard profile slot count, if available.
    pub profile_count: Option<u8>,
    /// Last read headset sidetone level, if available.
    pub sidetone: Option<SidetoneLevel>,
    /// Last read keyboard Fn-key inversion state, if supported.
    pub fn_inversion: Option<bool>,
    /// Whether this device is locked in fail-closed read-only mode.
    pub read_only: bool,
    /// Redacted reason describing why writes are blocked.
    pub read_only_reason: Option<String>,
    /// Supported device capabilities.
    pub capabilities: Vec<DeviceCapability>,
}

impl CliDeviceSnapshot {
    /// Returns `true` when the device advertises `capability`.
    #[must_use]
    pub fn supports(&self, capability: DeviceCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}

/// Abstract backend backing `libreghub-cli` command execution.
pub trait CliBackend {
    /// Returns the execution mode label (`"mock"` or `"live"`).
    fn mode(&self) -> &str;

    /// Returns snapshots for all discovered peripherals.
    fn list_devices(&self) -> &[CliDeviceSnapshot];

    /// Reads fresh battery status for the device at `index`.
    fn read_battery(&mut self, index: usize) -> Result<Option<BatteryStatus>, DomainError>;

    /// Applies live sensor DPI (and optional `0x2202` LOD preset) to device at `index`.
    fn set_dpi(
        &mut self,
        index: usize,
        stage: DpiStage,
        lod: Option<LodLevel>,
    ) -> Result<(), DomainError>;

    /// Sets report/polling rate on device at `index`.
    fn set_polling_rate(&mut self, index: usize, rate: PollingRate) -> Result<(), DomainError>;

    /// Switches active onboard profile slot (1-based) without modifying flash contents.
    fn set_profile_slot(&mut self, index: usize, slot_one_based: u8) -> Result<(), DomainError>;

    /// Applies live RAM-only LIGHTSYNC RGB lighting and returns the applied [`LightingConfig`].
    fn set_lighting(
        &mut self,
        index: usize,
        effect: LightingEffect,
        brightness: Option<u8>,
        zone: Option<u8>,
    ) -> Result<LightingConfig, DomainError>;

    /// Sets headset microphone sidetone level on device at `index`.
    fn set_sidetone(&mut self, index: usize, level: SidetoneLevel) -> Result<(), DomainError>;

    /// Applies a live RAM-only `0x8081` per-key RGB lighting frame on device at `index`.
    fn set_per_key_lighting(
        &mut self,
        index: usize,
        frame: &PerKeyLightingFrame,
    ) -> Result<(), DomainError>;

    /// Reads hardware headset equalizer info and active band gains (`0x8310`).
    fn read_equalizer(&mut self, index: usize) -> Result<HeadsetEqConfig, DomainError>;

    /// Reads hardware headset equalizer capabilities, frequencies, RAM, and EEPROM gains (`0x8310`).
    fn read_equalizer_diagnostics(
        &mut self,
        index: usize,
    ) -> Result<EqualizerDiagnostics, DomainError>;

    /// Writes validated hardware headset equalizer band gains (`0x8310`) with adaptive `0x01` persistence.
    fn set_equalizer(&mut self, index: usize, config: &HeadsetEqConfig) -> Result<(), DomainError>;

    /// Writes validated hardware headset equalizer band gains with an explicit persistence mode and no fallback.
    fn set_equalizer_with_persistence(
        &mut self,
        index: usize,
        config: &HeadsetEqConfig,
        persistence: EqGainPersistence,
    ) -> Result<(), DomainError>;

    /// Sets headset auto-power-off inactivity timeout (`0x1F20` v2+).
    fn set_auto_power_off(
        &mut self,
        index: usize,
        timeout: AutoPowerOffTimeout,
    ) -> Result<(), DomainError>;

    /// Lists stored pre-write onboard profile backups (optionally filtered by `device_id`).
    fn list_backups(&self, device_id: Option<&str>) -> Result<Vec<ProfileBackup>, DomainError>;

    /// Restores the latest validated onboard backup for device at `index` safely.
    fn restore_backup(
        &mut self,
        index: usize,
        slot_one_based: Option<u8>,
    ) -> Result<(ProfileBackup, OnboardProfile), DomainError>;

    /// Reads the active onboard profile slot and profile payload (read-only).
    fn read_active_profile(&mut self, index: usize) -> Result<(u8, OnboardProfile), DomainError>;

    /// Imports a portable JSON profile into device at `index` safely with a pre-import backup.
    fn import_profile(
        &mut self,
        index: usize,
        path: &Path,
    ) -> Result<(ProfileBackup, OnboardProfile), DomainError>;

    /// Lists saved custom per-key RGB themes.
    fn list_themes(&self) -> Result<Vec<CustomPerKeyTheme>, DomainError>;

    /// Saves (or replaces) a validated custom per-key RGB theme.
    fn save_theme(&mut self, theme: CustomPerKeyTheme) -> Result<(), DomainError>;

    /// Binds a button/key action and optional inline macro sector via `0x8100` / `0x1B04`.
    fn set_button(
        &mut self,
        index: usize,
        control_id: u16,
        action: &ButtonAction,
        macro_steps: Option<&[MacroStep]>,
        macro_sector: Option<u16>,
    ) -> Result<Option<(ProfileBackup, u16)>, DomainError>;

    /// Replaces keyboard Game Mode disabled keys (`0x4522` or `0x4521`).
    fn set_game_mode(&mut self, index: usize, config: &GameModeConfig) -> Result<(), DomainError>;

    /// Reads keyboard Fn-key inversion state (`0x40A3`, `0x40A2`, or `0x40A0`).
    fn get_fn_inversion(
        &mut self,
        index: usize,
        host: Option<u8>,
    ) -> Result<FnInversionState, DomainError>;

    /// Sets keyboard Fn-key inversion state (`0x40A3`, `0x40A2`, or `0x40A0`).
    fn set_fn_inversion(
        &mut self,
        index: usize,
        inverted: bool,
        host: Option<u8>,
    ) -> Result<(), DomainError>;

    /// Applies `effect` across all connected writable RGB devices, skipping read-only/non-RGB (0 TX).
    fn sync_lighting_all(
        &mut self,
        effect: LightingEffect,
        brightness: Option<u8>,
    ) -> LightingSyncReport;

    /// Validates and updates low-battery alert configuration; returns whether persisted to disk.
    fn set_battery_alert(&mut self, config: BatteryAlertConfig) -> Result<bool, DomainError>;

    /// Returns the active low-battery alert configuration.
    fn battery_alert_config(&self) -> BatteryAlertConfig;

    /// Returns an explicit foreground process override for non-live backends.
    fn foreground_process_override(&self) -> Option<&str> {
        None
    }

    /// Evaluates auto-switch rules against `foreground_app`, skipping read-only devices (0 TX).
    fn apply_auto_switch(&mut self, foreground_app: Option<&str>) -> bool;

    /// Lists local software profiles.
    fn list_software_profiles(&self) -> Result<Vec<SoftwareProfile>, DomainError> {
        Ok(Vec::new())
    }

    /// Applies a local software profile (RAM/live) to device at `index`.
    fn apply_software_profile(
        &mut self,
        _index: usize,
        id: &str,
    ) -> Result<AppliedProfileSummary, DomainError> {
        Err(DomainError::Validation(format!(
            "software profile '{id}' not found"
        )))
    }

    /// Copies hardware-compatible settings from a local software profile into an onboard slot
    /// with mandatory pre-write backup and readback verification.
    fn copy_software_profile_to_onboard(
        &mut self,
        _index: usize,
        id: &str,
        _slot_one_based: u8,
    ) -> Result<(ProfileBackup, OnboardProfile), DomainError> {
        Err(DomainError::Validation(format!(
            "software profile '{id}' not found"
        )))
    }

    /// Sets optical sensor angle snapping (`0x2230`) on device at `index`.
    fn set_angle_snapping(&mut self, _index: usize, _enabled: bool) -> Result<(), DomainError> {
        Err(DomainError::UnsupportedFeature(
            "angle snapping (0x2230) unsupported by backend".into(),
        ))
    }

    /// Sets scroll wheel SmartShift configuration (`0x2110`/`0x2111`) on device at `index`.
    fn set_smart_shift(
        &mut self,
        _index: usize,
        _config: SmartShiftConfig,
    ) -> Result<(), DomainError> {
        Err(DomainError::UnsupportedFeature(
            "SmartShift (0x2110/0x2111) unsupported by backend".into(),
        ))
    }

    /// Applies an extended RAM-only zone lighting config (`0x8071`/`0x8070`) on device at `index`.
    fn set_zone_lighting(
        &mut self,
        _index: usize,
        _config: &ZoneLightingConfig,
    ) -> Result<(), DomainError> {
        Err(DomainError::UnsupportedFeature(
            "extended zone lighting unsupported by backend".into(),
        ))
    }
}

struct ManagedSession<T: HidTransport> {
    snapshot: CliDeviceSnapshot,
    session: DeviceSession<T>,
}

/// Session-backed CLI backend shared identically between mock and live transports.
pub struct SessionCliBackend<T: HidTransport> {
    mode: String,
    entries: Vec<ManagedSession<T>>,
    snapshots: Vec<CliDeviceSnapshot>,
    backup_store: Box<dyn OnboardBackupStore>,
    theme_store: Option<FilePerKeyThemeStore>,
    memory_themes: Vec<CustomPerKeyTheme>,
    software_profile_store: Option<FileSoftwareProfileStore>,
    memory_software_profiles: Vec<SoftwareProfile>,
    preferences_store: Option<FilePreferencesStore>,
    preferences: AppPreferences,
    auto_switch_config: AutoSwitchConfig,
    foreground_process_override: Option<String>,
}

/// Deterministic mock CLI backend backed by the built-in Logitech G trio.
pub type MockCliBackend = SessionCliBackend<MockTransport>;

/// Live cross-platform HID++ 2.0 CLI backend backed by [`NativeHidTransport`].
pub type LiveCliBackend = SessionCliBackend<NativeHidTransport>;

impl MockCliBackend {
    /// Creates a mock backend populated with the 3 priority V1 peripherals.
    #[must_use]
    pub fn new_mock() -> Self {
        let mut backend = Self::from_sessions(
            "mock",
            vec![
                DeviceSession::new(MockTransport::g_pro_x_lightspeed()),
                DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()),
                DeviceSession::new(MockTransport::g_pro_x_headset()),
            ],
        );
        if let Some(mouse) = backend.entries.first_mut() {
            if let Ok((raw, profile)) = mouse.session.read_onboard_profile(0) {
                let seed = ProfileBackup {
                    device_id: mouse.snapshot.id.clone(),
                    slot: 0,
                    captured_at_epoch_secs: 1_735_230_120,
                    profile,
                    raw_payload_hex: onboard_profiles::to_lower_hex(&raw),
                };
                let _ = backend.backup_store.save_backup(&seed);
            }
        }
        backend.memory_software_profiles = seed_mock_software_profiles();
        backend
    }

    /// Replaces the backing onboard backup store for deterministic tests.
    pub fn set_backup_store(&mut self, store: Box<dyn OnboardBackupStore>) {
        self.backup_store = store;
    }

    /// Configures a file-backed custom per-key RGB theme store (for tests or explicit paths).
    pub fn set_per_key_theme_store(&mut self, store: FilePerKeyThemeStore) {
        self.theme_store = Some(store);
    }

    /// Configures a file-backed preferences store (for tests).
    pub fn set_preferences_store(&mut self, store: FilePreferencesStore) {
        if let Ok(loaded) = store.load() {
            self.preferences = loaded;
        }
        self.preferences_store = Some(store);
    }

    /// Returns recorded HID++ request packets for the mock device at `index`.
    #[must_use]
    pub fn recorded_requests(&self, index: usize) -> Option<&[hidpp::HidppPacket]> {
        self.entries
            .get(index)
            .map(|e| e.session.transport().recorded_requests())
    }

    /// Clears recorded HID++ request packets for the mock device at `index`.
    pub fn clear_recorded_requests(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.session.transport_mut().clear_recorded_requests();
        }
    }
}

impl LiveCliBackend {
    /// Enumerates live USB HID++ 2.0 peripherals via [`NativeHidTransport`], failing closed read-only on errors.
    pub fn new_live() -> Result<Self, DomainError> {
        let collections = NativeHidTransport::enumerate_interfaces()?;
        let mut sessions = Vec::new();
        for collection in collections {
            let Ok(indices) = NativeHidTransport::probe_device_indices(&collection) else {
                continue;
            };
            for (dev_idx, _proto) in indices {
                if let Ok(transport) = NativeHidTransport::open(&collection, dev_idx) {
                    sessions.push(DeviceSession::new(transport));
                }
            }
        }
        let mut backend = Self::from_sessions_with_backup_store(
            "live",
            sessions,
            Box::new(FileBackupStore::new(default_backups_dir())),
        );
        backend.theme_store = Some(FilePerKeyThemeStore::new(default_per_key_themes_path()));
        backend.software_profile_store = Some(FileSoftwareProfileStore::new(
            default_software_profiles_path(),
        ));
        let prefs_store = FilePreferencesStore::new(default_preferences_path());
        backend.preferences = prefs_store.load().unwrap_or_default();
        backend.preferences_store = Some(prefs_store);
        backend.auto_switch_config = FileAutoSwitchStore::new(default_auto_switch_path())
            .load_config()
            .unwrap_or_default();
        Ok(backend)
    }
}

impl<T: HidTransport> SessionCliBackend<T> {
    /// Hydrates a list of [`DeviceSession`] instances with an in-memory backup store.
    #[must_use]
    pub fn from_sessions(mode: &str, sessions: Vec<DeviceSession<T>>) -> Self {
        Self::from_sessions_with_backup_store(mode, sessions, Box::new(InMemoryBackupStore::new()))
    }

    /// Hydrates a list of [`DeviceSession`] instances with an explicit backup store.
    #[must_use]
    pub fn from_sessions_with_backup_store(
        mode: &str,
        sessions: Vec<DeviceSession<T>>,
        backup_store: Box<dyn OnboardBackupStore>,
    ) -> Self {
        let mut entries = Vec::with_capacity(sessions.len());
        let mut snapshots = Vec::with_capacity(sessions.len());
        for session in sessions {
            let managed = hydrate_session(session, &snapshots);
            snapshots.push(managed.snapshot.clone());
            entries.push(managed);
        }
        Self {
            mode: mode.to_string(),
            entries,
            snapshots,
            backup_store,
            theme_store: None,
            memory_themes: Vec::new(),
            software_profile_store: None,
            memory_software_profiles: Vec::new(),
            preferences_store: None,
            preferences: AppPreferences::default(),
            auto_switch_config: AutoSwitchConfig::default(),
            foreground_process_override: None,
        }
    }

    /// Configures a file-backed custom per-key RGB theme store on any session backend.
    pub fn set_theme_store(&mut self, store: FilePerKeyThemeStore) {
        self.theme_store = Some(store);
    }

    /// Configures in-memory software profiles evaluated by CLI commands and `daemon --once`.
    pub fn set_software_profiles(&mut self, profiles: Vec<SoftwareProfile>) {
        self.memory_software_profiles = profiles;
    }

    /// Configures auto-switch rules evaluated by `daemon --once`.
    pub fn set_auto_switch_config(&mut self, config: AutoSwitchConfig) {
        self.auto_switch_config = config;
    }

    /// Configures a foreground process override for non-live `daemon --once` runs.
    pub fn set_foreground_process_override(&mut self, process_name: Option<String>) {
        self.foreground_process_override =
            process_name.map(|raw| normalize_process_name(&raw).unwrap_or(raw));
    }

    /// Returns immutable access to the underlying [`DeviceSession`] at `index`.
    #[must_use]
    pub fn session(&self, index: usize) -> Option<&DeviceSession<T>> {
        self.entries.get(index).map(|entry| &entry.session)
    }

    fn entry_mut(&mut self, index: usize) -> Result<&mut ManagedSession<T>, DomainError> {
        self.entries
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("device index {index} out of range")))
    }

    fn ensure_writable(entry: &ManagedSession<T>) -> Result<(), DomainError> {
        if entry.snapshot.read_only || entry.session.is_read_only() {
            let reason = entry
                .snapshot
                .read_only_reason
                .as_deref()
                .or_else(|| entry.session.read_only_reason())
                .unwrap_or("device is locked in read-only mode");
            return Err(DomainError::ReadOnlyMode {
                reason: redact_sensitive_text(reason),
            });
        }
        Ok(())
    }

    fn sync_snapshot(&mut self, index: usize) {
        if let (Some(entry), Some(snap)) = (self.entries.get(index), self.snapshots.get_mut(index))
        {
            *snap = entry.snapshot.clone();
        }
    }
}

impl<T: HidTransport> CliBackend for SessionCliBackend<T> {
    fn mode(&self) -> &str {
        &self.mode
    }

    fn list_devices(&self) -> &[CliDeviceSnapshot] {
        &self.snapshots
    }

    fn read_battery(&mut self, index: usize) -> Result<Option<BatteryStatus>, DomainError> {
        let entry = self.entry_mut(index)?;
        if !has_battery_feature(&entry.session) {
            return Ok(None);
        }
        let status = entry
            .session
            .read_battery()
            .map_err(sanitize_domain_error)?;
        entry.snapshot.battery = Some(status);
        self.sync_snapshot(index);
        Ok(Some(status))
    }

    fn set_dpi(
        &mut self,
        index: usize,
        stage: DpiStage,
        lod: Option<LodLevel>,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;

        if let Some(lod_level) = lod {
            let Some(idx) = entry
                .session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
            else {
                return Err(DomainError::UnsupportedFeature(
                    "--lod requires extended adjustable DPI feature (0x2202)".into(),
                ));
            };
            let caps = entry
                .session
                .read_dpi_capabilities()
                .map_err(sanitize_domain_error)?;
            if !caps.supports_lod {
                return Err(DomainError::UnsupportedFeature(
                    "sensor does not advertise lift-off distance (LOD) control".into(),
                ));
            }
            if stage.x != stage.y && !caps.supports_independent_y {
                return Err(DomainError::UnsupportedFeature(
                    "sensor does not advertise independent X/Y DPI".into(),
                ));
            }
            let dev_idx = entry.session.transport().device_index();
            let req = dpi::encode_set_dpi_2202(
                dev_idx,
                idx,
                0,
                stage,
                caps.supports_independent_y,
                Some(lod_level.as_wire_byte()),
            )?;
            entry
                .session
                .write_feature_checked(
                    FeatureId::EXTENDED_ADJUSTABLE_DPI,
                    req.report_id(),
                    req.function_id(),
                    req.payload(),
                )
                .map_err(sanitize_domain_error)?;
        } else {
            entry
                .session
                .set_dpi(stage)
                .map_err(sanitize_domain_error)?;
        }

        entry.snapshot.dpi = Some(stage);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_polling_rate(&mut self, index: usize, rate: PollingRate) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_polling_rate(rate)
            .map_err(sanitize_domain_error)?;
        entry.snapshot.polling_rate = Some(rate);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_profile_slot(&mut self, index: usize, slot_one_based: u8) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;

        if entry
            .session
            .features()
            .index_of(FeatureId::ONBOARD_PROFILES)
            .is_none()
        {
            return Err(DomainError::UnsupportedFeature(
                "device does not advertise onboard profiles (0x8100)".into(),
            ));
        }

        let slot_zero_based = slot_one_based
            .checked_sub(1)
            .ok_or_else(|| DomainError::Validation("profile slot must be in 1..=5".to_string()))?;
        let desc = entry
            .session
            .read_onboard_description()
            .map_err(sanitize_domain_error)?;
        if slot_zero_based >= desc.profile_count {
            return Err(DomainError::Validation(format!(
                "profile slot {slot_one_based} exceeds device profile count ({})",
                desc.profile_count
            )));
        }
        let sector = desc
            .validate_profile_sector(slot_zero_based)
            .map_err(sanitize_domain_error)?;

        let mode = entry
            .session
            .get_onboard_mode()
            .map_err(sanitize_domain_error)?;
        if mode != OnboardMode::Onboard {
            entry
                .session
                .set_onboard_mode(OnboardMode::Onboard)
                .map_err(sanitize_domain_error)?;
        }
        entry
            .session
            .set_current_profile_sector(sector)
            .map_err(sanitize_domain_error)?;

        entry.snapshot.active_profile_slot = Some(slot_one_based);
        entry.snapshot.profile_count = Some(desc.profile_count);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_lighting(
        &mut self,
        index: usize,
        effect: LightingEffect,
        brightness: Option<u8>,
        zone: Option<u8>,
    ) -> Result<LightingConfig, DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;

        let zone_id = match zone {
            Some(explicit) => explicit,
            None => entry
                .session
                .discover_lighting_zones()
                .map_err(sanitize_domain_error)?
                .first()
                .map_or(0, |z| z.zone_id),
        };
        let resolved_brightness = brightness.unwrap_or(if matches!(effect, LightingEffect::Off) {
            0
        } else {
            DEFAULT_RGB_BRIGHTNESS
        });
        let config = LightingConfig::new(zone_id, effect, resolved_brightness)?;
        entry
            .session
            .set_lighting(&config)
            .map_err(sanitize_domain_error)?;
        Ok(config)
    }

    fn set_sidetone(&mut self, index: usize, level: SidetoneLevel) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_sidetone(level)
            .map_err(sanitize_domain_error)?;
        entry.snapshot.sidetone = Some(level);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_per_key_lighting(
        &mut self,
        index: usize,
        frame: &PerKeyLightingFrame,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_per_key_lighting(frame)
            .map_err(sanitize_domain_error)?;
        Ok(())
    }

    fn read_equalizer(&mut self, index: usize) -> Result<HeadsetEqConfig, DomainError> {
        let entry = self.entry_mut(index)?;
        entry
            .session
            .read_equalizer()
            .map_err(sanitize_domain_error)
    }

    fn read_equalizer_diagnostics(
        &mut self,
        index: usize,
    ) -> Result<EqualizerDiagnostics, DomainError> {
        let entry = self.entry_mut(index)?;
        entry
            .session
            .read_equalizer_diagnostics()
            .map_err(sanitize_domain_error)
    }

    fn set_equalizer(&mut self, index: usize, config: &HeadsetEqConfig) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_equalizer(config)
            .map_err(sanitize_domain_error)
    }

    fn set_equalizer_with_persistence(
        &mut self,
        index: usize,
        config: &HeadsetEqConfig,
        persistence: EqGainPersistence,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_equalizer_with_persistence(config, persistence)
            .map_err(sanitize_domain_error)
    }

    fn set_auto_power_off(
        &mut self,
        index: usize,
        timeout: AutoPowerOffTimeout,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_auto_power_off(timeout)
            .map_err(sanitize_domain_error)
    }

    fn list_backups(&self, device_id: Option<&str>) -> Result<Vec<ProfileBackup>, DomainError> {
        if let Some(id) = device_id {
            return self
                .backup_store
                .list_backups(id)
                .map_err(sanitize_domain_error);
        }
        let mut all = Vec::new();
        for snap in &self.snapshots {
            if let Ok(mut list) = self.backup_store.list_backups(&snap.id) {
                all.append(&mut list);
            }
        }
        all.sort_by(|a, b| {
            b.captured_at_epoch_secs
                .cmp(&a.captured_at_epoch_secs)
                .then_with(|| a.device_id.cmp(&b.device_id))
                .then_with(|| a.slot.cmp(&b.slot))
        });
        Ok(all)
    }

    fn restore_backup(
        &mut self,
        index: usize,
        slot_one_based: Option<u8>,
    ) -> Result<(ProfileBackup, OnboardProfile), DomainError> {
        let ts = now_epoch_secs();
        let entry = self
            .entries
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("device index {index} out of range")))?;
        Self::ensure_writable(entry)?;
        let device_id = entry.snapshot.id.clone();
        let backups = self
            .backup_store
            .list_backups(&device_id)
            .map_err(sanitize_domain_error)?;
        let slot_filter = match slot_one_based {
            None => None,
            Some(0) => {
                return Err(DomainError::Validation(
                    "backup slot must be in 1..=5".to_string(),
                ));
            }
            Some(slot) => Some(slot - 1),
        };
        let profile_count = entry.snapshot.profile_count.unwrap_or(5);
        let candidate = backups
            .iter()
            .filter(|b| match slot_filter {
                None => b.slot < profile_count,
                Some(slot) => b.slot == slot,
            })
            .max_by_key(|b| b.captured_at_epoch_secs)
            .ok_or_else(|| {
                DomainError::Storage(match slot_one_based {
                    Some(slot) => format!("no backup found for '{device_id}' slot {slot}"),
                    None => format!("no backup found for '{device_id}'"),
                })
            })?;
        let profile =
            validate_backup_for_restore(candidate, &device_id).map_err(sanitize_domain_error)?;
        let mut scoped = DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &device_id);
        let mut safety_backup = entry
            .session
            .write_onboard_profile(&profile, &mut scoped, ts)
            .map_err(sanitize_domain_error)?;
        safety_backup.device_id = device_id;
        Ok((safety_backup, profile))
    }

    fn read_active_profile(&mut self, index: usize) -> Result<(u8, OnboardProfile), DomainError> {
        let entry = self.entry_mut(index)?;
        let slot = entry
            .snapshot
            .active_profile_slot
            .and_then(|s| s.checked_sub(1))
            .unwrap_or(0);
        let (_raw, profile) = entry
            .session
            .read_onboard_profile(slot)
            .map_err(sanitize_domain_error)?;
        Ok((slot, profile))
    }

    fn import_profile(
        &mut self,
        index: usize,
        path: &Path,
    ) -> Result<(ProfileBackup, OnboardProfile), DomainError> {
        let ts = now_epoch_secs();
        let entry = self
            .entries
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("device index {index} out of range")))?;
        Self::ensure_writable(entry)?;
        let (target_device_id, profile) =
            import_profile_from_file(path).map_err(sanitize_domain_error)?;
        let device_id = entry.snapshot.id.clone();
        if target_device_id != device_id {
            return Err(DomainError::Validation(format!(
                "profile targets device '{target_device_id}', expected '{device_id}'"
            )));
        }
        let mut scoped = DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &device_id);
        let mut safety_backup = entry
            .session
            .write_onboard_profile(&profile, &mut scoped, ts)
            .map_err(sanitize_domain_error)?;
        safety_backup.device_id = device_id;
        Ok((safety_backup, profile))
    }

    fn list_themes(&self) -> Result<Vec<CustomPerKeyTheme>, DomainError> {
        match &self.theme_store {
            Some(store) => store.load_themes().map_err(sanitize_domain_error),
            None => Ok(self.memory_themes.clone()),
        }
    }

    fn save_theme(&mut self, theme: CustomPerKeyTheme) -> Result<(), DomainError> {
        if let Some(store) = &mut self.theme_store {
            return store.upsert_theme(theme).map_err(sanitize_domain_error);
        }
        if let Some(existing) = self
            .memory_themes
            .iter_mut()
            .find(|item| item.name().eq_ignore_ascii_case(theme.name()))
        {
            *existing = theme;
        } else {
            self.memory_themes.push(theme);
        }
        Ok(())
    }

    fn set_button(
        &mut self,
        index: usize,
        control_id: u16,
        action: &ButtonAction,
        macro_steps: Option<&[MacroStep]>,
        macro_sector: Option<u16>,
    ) -> Result<Option<(ProfileBackup, u16)>, DomainError> {
        let ts = now_epoch_secs();
        let entry = self
            .entries
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("device index {index} out of range")))?;
        Self::ensure_writable(entry)?;
        let device_id = entry.snapshot.id.clone();

        let macro_result = if let Some(steps) = macro_steps {
            let desc = entry
                .session
                .read_onboard_description()
                .map_err(sanitize_domain_error)?;
            let target_sector = macro_sector.unwrap_or_else(|| u16::from(desc.profile_count) + 1);
            let mut scoped = DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &device_id);
            let mut backup = entry
                .session
                .write_onboard_macro_sector(target_sector, steps, &mut scoped, ts)
                .map_err(sanitize_domain_error)?;
            backup.device_id = device_id.clone();
            Some((backup, target_sector))
        } else {
            None
        };

        let mapping = ButtonMapping::new(control_id, action.clone(), false);
        let has_writable_onboard = entry
            .session
            .features()
            .index_of(FeatureId::ONBOARD_PROFILES)
            .is_some()
            && entry
                .session
                .read_onboard_description()
                .ok()
                .is_some_and(|d| d.is_writable_format());

        if has_writable_onboard && !matches!(action, ButtonAction::Default) {
            let active_slot = entry
                .snapshot
                .active_profile_slot
                .and_then(|s| s.checked_sub(1))
                .unwrap_or(0);
            let (_raw, mut profile) = entry
                .session
                .read_onboard_profile(active_slot)
                .map_err(sanitize_domain_error)?;
            if let Some(existing) = profile
                .button_mappings
                .iter_mut()
                .find(|m| m.control_id == control_id)
            {
                *existing = mapping;
            } else {
                profile.button_mappings.push(mapping);
            }
            let mut scoped = DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &device_id);
            entry
                .session
                .write_onboard_profile(&profile, &mut scoped, ts)
                .map_err(sanitize_domain_error)?;
        } else if entry
            .session
            .features()
            .index_of(FeatureId::REPROG_CONTROLS_V4)
            .is_some()
        {
            entry
                .session
                .set_button_mapping(&mapping)
                .map_err(sanitize_domain_error)?;
        } else if macro_result.is_none() {
            return Err(DomainError::UnsupportedFeature(
                "device does not advertise programmable buttons (0x8100 or 0x1B04)".into(),
            ));
        }

        Ok(macro_result)
    }

    fn set_game_mode(&mut self, index: usize, config: &GameModeConfig) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_game_mode(config)
            .map_err(sanitize_domain_error)
    }

    fn get_fn_inversion(
        &mut self,
        index: usize,
        host: Option<u8>,
    ) -> Result<FnInversionState, DomainError> {
        let entry = self.entry_mut(index)?;
        let state = entry
            .session
            .read_fn_inversion(host)
            .map_err(sanitize_domain_error)?;
        entry.snapshot.fn_inversion = Some(state.inverted);
        self.sync_snapshot(index);
        Ok(state)
    }

    fn set_fn_inversion(
        &mut self,
        index: usize,
        inverted: bool,
        host: Option<u8>,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_fn_inversion(inverted, host)
            .map_err(sanitize_domain_error)?;
        entry.snapshot.fn_inversion = Some(inverted);
        self.sync_snapshot(index);
        Ok(())
    }

    fn sync_lighting_all(
        &mut self,
        effect: LightingEffect,
        brightness: Option<u8>,
    ) -> LightingSyncReport {
        let resolved_brightness = brightness.unwrap_or(if matches!(effect, LightingEffect::Off) {
            0
        } else {
            DEFAULT_RGB_BRIGHTNESS
        });
        let mut results = Vec::with_capacity(self.entries.len());
        for entry in &mut self.entries {
            let id = entry.snapshot.id.clone();
            let name = entry.snapshot.name.clone();
            if entry.snapshot.read_only || entry.session.is_read_only() {
                results.push(LightingSyncDeviceResult::skipped(
                    id,
                    name,
                    "read-only mode",
                ));
                continue;
            }
            let has_rgb = entry
                .session
                .features()
                .index_of(FeatureId::RGB_EFFECTS)
                .is_some()
                || entry
                    .session
                    .features()
                    .index_of(FeatureId::COLOR_LEDS)
                    .is_some();
            if !entry.snapshot.supports(DeviceCapability::RgbLighting) || !has_rgb {
                results.push(LightingSyncDeviceResult::skipped(
                    id,
                    name,
                    "no RGB lighting support",
                ));
                continue;
            }
            let zone_id = entry
                .session
                .discover_lighting_zones()
                .ok()
                .and_then(|zones| zones.first().map(|z| z.zone_id))
                .unwrap_or(0);
            match LightingConfig::new(zone_id, effect, resolved_brightness) {
                Ok(config) => match entry.session.set_lighting(&config) {
                    Ok(()) => results.push(LightingSyncDeviceResult::synced(id, name)),
                    Err(err) => {
                        let clean = sanitize_domain_error(err);
                        results.push(LightingSyncDeviceResult::failed(
                            id,
                            name,
                            clean.to_string(),
                        ));
                    }
                },
                Err(err) => {
                    results.push(LightingSyncDeviceResult::failed(id, name, err.to_string()));
                }
            }
        }
        LightingSyncReport::from_results(results)
    }

    fn set_battery_alert(&mut self, config: BatteryAlertConfig) -> Result<bool, DomainError> {
        config.validate()?;
        self.preferences.battery_alert = config;
        if let Some(store) = &mut self.preferences_store {
            store.save(&self.preferences)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn battery_alert_config(&self) -> BatteryAlertConfig {
        self.preferences.battery_alert
    }

    fn foreground_process_override(&self) -> Option<&str> {
        self.foreground_process_override.as_deref()
    }

    fn apply_auto_switch(&mut self, foreground_app: Option<&str>) -> bool {
        if !self.auto_switch_config.enabled {
            return false;
        }
        let Some(proc_name) = foreground_app else {
            return false;
        };
        let matched: Vec<AppProfileRule> = self
            .auto_switch_config
            .matching_rules_for_process(proc_name)
            .into_iter()
            .cloned()
            .collect();
        if matched.is_empty() {
            return false;
        }
        let profiles = self.list_software_profiles().unwrap_or_default();
        let themes = self.list_themes().unwrap_or_default();

        let mut applied_any = false;
        for rule in &matched {
            for idx in 0..self.entries.len() {
                if rule.device_id != "*" && self.entries[idx].snapshot.id != rule.device_id {
                    continue;
                }
                if self.entries[idx].snapshot.read_only || self.entries[idx].session.is_read_only()
                {
                    continue;
                }
                if let Some(slot) = rule.target_slot {
                    if self.entries[idx]
                        .snapshot
                        .supports(DeviceCapability::OnboardProfiles)
                        && self.set_profile_slot(idx, slot.saturating_add(1)).is_ok()
                    {
                        applied_any = true;
                    }
                }
                if let Ok(summary) = apply_auto_switch_rule_to_session(
                    &mut self.entries[idx].session,
                    rule,
                    &profiles,
                    &themes,
                ) {
                    if summary.any_applied() {
                        let matched_profile = rule
                            .target_software_profile_id
                            .as_deref()
                            .and_then(|id| profiles.iter().find(|p| p.id == id));
                        if summary.dpi_applied {
                            if let Some(stage) = rule
                                .target_dpi
                                .or_else(|| matched_profile.and_then(|p| p.dpi.as_ref()?.current()))
                            {
                                self.entries[idx].snapshot.dpi = Some(stage);
                            }
                        }
                        if summary.polling_rate_applied {
                            if let Some(rate) = rule
                                .target_polling_rate
                                .or_else(|| matched_profile.and_then(|p| p.polling_rate))
                            {
                                self.entries[idx].snapshot.polling_rate = Some(rate);
                            }
                        }
                        self.sync_snapshot(idx);
                        applied_any = true;
                    }
                }
            }
        }
        applied_any
    }

    fn list_software_profiles(&self) -> Result<Vec<SoftwareProfile>, DomainError> {
        if let Some(store) = &self.software_profile_store {
            store.load_profiles().map_err(sanitize_domain_error)
        } else {
            Ok(self.memory_software_profiles.clone())
        }
    }

    fn apply_software_profile(
        &mut self,
        index: usize,
        id: &str,
    ) -> Result<AppliedProfileSummary, DomainError> {
        let profiles = self.list_software_profiles()?;
        let profile = profiles
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| DomainError::Validation(format!("software profile '{id}' not found")))?;
        let themes = self.list_themes().unwrap_or_default();
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        let summary = apply_software_profile_to_session(&mut entry.session, &profile, &themes)
            .map_err(sanitize_domain_error)?;
        if summary.dpi_applied {
            if let Some(stage) = profile.dpi.as_ref().and_then(|d| d.current()) {
                entry.snapshot.dpi = Some(stage);
            }
        }
        if summary.polling_rate_applied {
            entry.snapshot.polling_rate = profile.polling_rate;
        }
        self.sync_snapshot(index);
        Ok(summary)
    }

    fn copy_software_profile_to_onboard(
        &mut self,
        index: usize,
        id: &str,
        slot_one_based: u8,
    ) -> Result<(ProfileBackup, OnboardProfile), DomainError> {
        let slot_zero = slot_one_based
            .checked_sub(1)
            .ok_or_else(|| DomainError::Validation("profile slot must be in 1..=5".into()))?;
        let profiles = self.list_software_profiles()?;
        let profile = profiles
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| DomainError::Validation(format!("software profile '{id}' not found")))?;
        let entry = self
            .entries
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("device index {index} out of range")))?;
        if profile.device_id != entry.snapshot.id {
            return Err(DomainError::Validation(format!(
                "software profile '{id}' targets device '{}', expected '{}'",
                profile.device_id, entry.snapshot.id
            )));
        }
        let onboard = profile.to_onboard_profile(slot_zero)?;
        Self::ensure_writable(entry)?;
        let mut scoped_store =
            DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &entry.snapshot.id);
        let backup = entry
            .session
            .write_onboard_profile(&onboard, &mut scoped_store, now_epoch_secs())
            .map_err(sanitize_domain_error)?;
        let (_, verified) = entry
            .session
            .read_onboard_profile(slot_zero)
            .map_err(sanitize_domain_error)?;
        Ok((backup, verified))
    }

    fn set_angle_snapping(&mut self, index: usize, enabled: bool) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_angle_snapping(enabled)
            .map_err(sanitize_domain_error)
    }

    fn set_smart_shift(
        &mut self,
        index: usize,
        config: SmartShiftConfig,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_smart_shift(config)
            .map_err(sanitize_domain_error)
    }

    fn set_zone_lighting(
        &mut self,
        index: usize,
        config: &ZoneLightingConfig,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_zone_lighting(config)
            .map_err(sanitize_domain_error)
    }
}

fn seed_mock_software_profiles() -> Vec<SoftwareProfile> {
    let mut desktop = SoftwareProfile::new("desktop-default", "g-pro-x-lightspeed", "Desktop")
        .expect("valid desktop profile");
    desktop.is_persistent_default = true;
    desktop.dpi = DpiConfig::new(
        0,
        vec![
            DpiStage::symmetric(0, 800).expect("800"),
            DpiStage::symmetric(1, 1600).expect("1600"),
        ],
    )
    .ok();
    desktop.angle_snapping = Some(false);
    desktop.smart_shift = SmartShiftConfig::new(SmartShiftMode::Ratchet, 10).ok();
    desktop.polling_rate = Some(PollingRate::Hz1000);

    let mut fps = SoftwareProfile::new("fps-pro", "g-pro-x-lightspeed", "FPS Pro")
        .expect("valid fps profile");
    fps.dpi = DpiConfig::new(
        0,
        vec![
            DpiStage::symmetric(0, 400).expect("400"),
            DpiStage::symmetric(1, 800).expect("800"),
        ],
    )
    .ok();
    fps.dpi_shift_stage = Some(0);
    fps.angle_snapping = Some(false);
    fps.smart_shift = SmartShiftConfig::new(SmartShiftMode::Ratchet, 25).ok();
    fps.polling_rate = Some(PollingRate::Hz2000);

    let mut kb_wave = SoftwareProfile::new("wave-cyan", "g915-x-lightspeed-tkl", "Wave Cyan")
        .expect("valid wave profile");
    if let Ok(zone) = ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed_ms: 1500,
        },
        90,
        None,
    ) {
        kb_wave.lighting_zones.push(zone);
    }

    vec![desktop, fps, kb_wave]
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn hydrate_session<T: HidTransport>(
    mut session: DeviceSession<T>,
    existing: &[CliDeviceSnapshot],
) -> ManagedSession<T> {
    let discover_err = session.discover().err();
    let mut info = if discover_err.is_none() {
        session.identify_device()
    } else {
        session.device_info().clone()
    };
    info.id = disambiguate_id(&info.id, existing);
    let name = sanitize_device_label(&info.name);

    let (
        battery,
        dpi_stage,
        polling_rate,
        active_profile_slot,
        profile_count,
        sidetone,
        fn_inversion,
    ) = if discover_err.is_none() {
        let battery = has_battery_feature(&session)
            .then(|| session.read_battery().ok())
            .flatten();
        let dpi_stage = (session
            .features()
            .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
            .is_some()
            || session
                .features()
                .index_of(FeatureId::ADJUSTABLE_DPI)
                .is_some())
        .then(|| session.read_dpi().ok().and_then(|c| c.current()))
        .flatten();
        let polling_rate = (session
            .features()
            .index_of(FeatureId::EXTENDED_REPORT_RATE)
            .is_some()
            || session
                .features()
                .index_of(FeatureId::REPORT_RATE)
                .is_some())
        .then(|| session.read_polling_rate().ok())
        .flatten();
        let sidetone = session
            .features()
            .index_of(FeatureId::SIDETONE)
            .is_some()
            .then(|| session.read_sidetone().ok())
            .flatten();
        let fn_inversion = (session
            .features()
            .index_of(FeatureId::FN_INVERSION_MULTI_HOST)
            .is_some()
            || session
                .features()
                .index_of(FeatureId::NEW_FN_INVERSION)
                .is_some()
            || session
                .features()
                .index_of(FeatureId::FN_INVERSION)
                .is_some())
        .then(|| session.read_fn_inversion(None).ok().map(|s| s.inverted))
        .flatten();

        let (active_slot, prof_count) = if session
            .features()
            .index_of(FeatureId::ONBOARD_PROFILES)
            .is_some()
        {
            let count = session
                .read_onboard_description()
                .ok()
                .map(|d| d.profile_count);
            let active = session
                .get_current_profile_sector()
                .ok()
                .and_then(|sector| {
                    let slot_zero = ((sector & 0x00FF) as u8).checked_sub(1)?;
                    let slot_one = slot_zero.checked_add(1)?;
                    match count {
                        Some(c) if slot_one <= c => Some(slot_one),
                        None => Some(slot_one),
                        Some(_) => None,
                    }
                });
            (active, count)
        } else {
            (None, None)
        };

        (
            battery,
            dpi_stage,
            polling_rate,
            active_slot,
            prof_count,
            sidetone,
            fn_inversion,
        )
    } else {
        (None, None, None, None, None, None, None)
    };

    let read_only_reason = session
        .read_only_reason()
        .map(redact_sensitive_text)
        .or_else(|| discover_err.map(|e| redact_sensitive_text(&e.to_string())));
    let read_only = read_only_reason.is_some();

    let snapshot = CliDeviceSnapshot {
        id: info.id,
        name,
        kind: info.kind,
        usb_id: info.usb_id,
        connection_mode: info.connection_mode,
        battery,
        dpi: dpi_stage,
        polling_rate,
        active_profile_slot,
        profile_count,
        sidetone,
        fn_inversion,
        read_only,
        read_only_reason,
        capabilities: info.capabilities,
    };

    ManagedSession { snapshot, session }
}

fn has_battery_feature<T: HidTransport>(session: &DeviceSession<T>) -> bool {
    let features = session.features();
    features.index_of(FeatureId::UNIFIED_BATTERY).is_some()
        || features.index_of(FeatureId::BATTERY_VOLTAGE).is_some()
        || features.index_of(FeatureId::BATTERY_STATUS).is_some()
        || features.index_of(FeatureId::ADC_MEASUREMENT).is_some()
}

fn disambiguate_id(base_id: &str, existing: &[CliDeviceSnapshot]) -> String {
    if !existing.iter().any(|d| d.id == base_id) {
        return base_id.to_string();
    }
    let mut suffix = 2u32;
    loop {
        let candidate = format!("{base_id}-{suffix}");
        if !existing.iter().any(|d| d.id == candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn sanitize_domain_error(err: DomainError) -> DomainError {
    match err {
        DomainError::Validation(msg) => DomainError::Validation(redact_sensitive_text(&msg)),
        DomainError::UnsupportedFeature(msg) => {
            DomainError::UnsupportedFeature(redact_sensitive_text(&msg))
        }
        DomainError::InvalidPacketLength { expected, actual } => {
            DomainError::InvalidPacketLength { expected, actual }
        }
        DomainError::InvalidPacket(msg) => DomainError::InvalidPacket(redact_sensitive_text(&msg)),
        DomainError::Protocol { code, message } => DomainError::Protocol {
            code,
            message: redact_sensitive_text(&message),
        },
        DomainError::ReadOnlyMode { reason } => DomainError::ReadOnlyMode {
            reason: redact_sensitive_text(&reason),
        },
        DomainError::BackupFailed(msg) => DomainError::BackupFailed(redact_sensitive_text(&msg)),
        DomainError::Storage(msg) => DomainError::Storage(redact_sensitive_text(&msg)),
        DomainError::Transport(msg) => DomainError::Transport(redact_sensitive_text(&msg)),
    }
}
