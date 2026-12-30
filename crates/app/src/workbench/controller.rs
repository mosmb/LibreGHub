//! Application controller wiring `hid-windows`, `hidpp`, `data`, `ui`, and `win32-shell`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use core_designsystem::{ColorPalette, DesignTheme};
use data::{
    default_auto_switch_path, default_backups_dir, default_ghub_settings_db_path,
    default_libreghub_data_dir, default_per_key_themes_path, default_preferences_path,
    default_profiles_export_dir, export_profile_to_file, import_profile_from_file,
    validate_backup_for_restore, AppPreferences, FileAutoSwitchStore, FileBackupStore,
    FilePerKeyThemeStore, FilePreferencesStore, InMemoryAutoSwitchStore, InMemoryBackupStore,
};
use domain::{
    normalize_process_name, AppProfileRule, AutoPowerOffTimeout, AutoSwitchConfig, AutoSwitchStore,
    BatteryAlertConfig, BatteryAlertEvent, BatteryAlertTracker, BatteryStatus, ButtonAction,
    ButtonMapping, ChargingState, CustomPerKeyTheme, DeviceCapability, DeviceKind, DomainError,
    DpiConfig, DpiStage, GameModeConfig, HeadsetEqConfig, HeadsetEqPreset, ImportReport,
    LiftOffDistance, LightingConfig, LightingEffect, LightingSyncDeviceResult, LightingSyncReport,
    MacroStep, OnboardBackupStore, OnboardProfile, PerKeyLightingFrame, PerKeyPreset, PollingRate,
    ProfileBackup, RgbColor, SidetoneLevel, SmartShiftConfig, UpdateStatus,
};
use hid_windows::{NativeHidTransport, VirtualHidTransport};
use hidpp::{
    codec::{
        dpi::{ExtendedDpiCapabilities, ExtendedDpiState},
        gkey::MkeyBank,
        onboard_profiles::{self, OnboardMode, OnboardProfilesDescription},
    },
    DeviceSession, FeatureId, HidTransport, MockTransport,
};
use ui::{
    ActionCategory, AppViewState, AutoSwitchViewState, BannerSeverity, ControlPanelState,
    DeviceSummaryView, ImportModalPhase, ImportModalState, QuickFindState, QuickFindTarget, Route,
    SafetyBanner, StudioTab, TrayPopoverView,
};
use win32_shell::{
    pick_open_file, query_start_at_login, send_desktop_notification, set_start_at_login,
    tray_badge::format_tray_tooltip, HostMetrics, RenderedFrame, ShellAction, ShellCallbacks,
    ShellEvent, TrayBadgeState, WindowKind,
};

use crate::backup_scope::DeviceIdScopedBackupStore;
use crate::bug_report::{
    collect_live_bug_report, collect_mock_bug_report, format_bug_report_markdown,
    host_redaction_secrets, write_bug_report_atomic,
};
use crate::selftest::VirtualReceiverFirmware;
use crate::update_check::{
    current_package_version, CurlUpdateChecker, MockUpdateChecker, UpdateChecker,
};
use crate::workbench::canvas::to_shell_color;
use crate::workbench::controller_parity::build_mock_full_import_report;
use crate::workbench::layout::{
    default_tkl_key_index, hit_test, tkl_control_to_hid_usage, HitRegion, HitTarget, MouseZone,
    ScrollBounds, DPI_SLIDER_MAX, TKL_KEYS,
};
use crate::workbench::parity_state::DeviceParityState;
use crate::workbench::renderer;

/// Concrete transport backing one discovered peripheral entry.
enum DeviceBackend {
    Mock(Box<DeviceSession<MockTransport>>),
    Live(Box<DeviceSession<NativeHidTransport>>),
    Virtual(Box<DeviceSession<VirtualHidTransport<VirtualReceiverFirmware>>>),
}

impl DeviceBackend {
    fn read_battery(&mut self) -> Result<BatteryStatus, DomainError> {
        match self {
            Self::Mock(s) => s.read_battery(),
            Self::Live(s) => s.read_battery(),
            Self::Virtual(s) => s.read_battery(),
        }
    }

    fn read_onboard_profile(&mut self, slot: u8) -> Result<(Vec<u8>, OnboardProfile), DomainError> {
        match self {
            Self::Mock(s) => s.read_onboard_profile(slot),
            Self::Live(s) => s.read_onboard_profile(slot),
            Self::Virtual(s) => s.read_onboard_profile(slot),
        }
    }

    fn write_onboard_profile(
        &mut self,
        profile: &OnboardProfile,
        backup_store: &mut dyn OnboardBackupStore,
        captured_at_epoch_secs: u64,
    ) -> Result<ProfileBackup, DomainError> {
        match self {
            Self::Mock(s) => s.write_onboard_profile(profile, backup_store, captured_at_epoch_secs),
            Self::Live(s) => s.write_onboard_profile(profile, backup_store, captured_at_epoch_secs),
            Self::Virtual(s) => {
                s.write_onboard_profile(profile, backup_store, captured_at_epoch_secs)
            }
        }
    }

    #[allow(dead_code)]
    fn read_dpi_capabilities(&mut self) -> Result<ExtendedDpiCapabilities, DomainError> {
        match self {
            Self::Mock(s) => s.read_dpi_capabilities(),
            Self::Live(s) => s.read_dpi_capabilities(),
            Self::Virtual(s) => s.read_dpi_capabilities(),
        }
    }

    #[allow(dead_code)]
    fn read_dpi_state(&mut self) -> Result<ExtendedDpiState, DomainError> {
        match self {
            Self::Mock(s) => s.read_dpi_state(),
            Self::Live(s) => s.read_dpi_state(),
            Self::Virtual(s) => s.read_dpi_state(),
        }
    }

    fn set_dpi(&mut self, stage: DpiStage) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_dpi(stage),
            Self::Live(s) => s.set_dpi(stage),
            Self::Virtual(s) => s.set_dpi(stage),
        }
    }

    fn set_dpi_with_lod(
        &mut self,
        stage: DpiStage,
        lod: Option<LiftOffDistance>,
    ) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_dpi_with_lod(stage, lod),
            Self::Live(s) => s.set_dpi_with_lod(stage, lod),
            Self::Virtual(s) => s.set_dpi_with_lod(stage, lod),
        }
    }

    fn set_polling_rate(&mut self, rate: PollingRate) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_polling_rate(rate),
            Self::Live(s) => s.set_polling_rate(rate),
            Self::Virtual(s) => s.set_polling_rate(rate),
        }
    }

    fn set_sidetone(&mut self, level: SidetoneLevel) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_sidetone(level),
            Self::Live(s) => s.set_sidetone(level),
            Self::Virtual(s) => s.set_sidetone(level),
        }
    }

    #[allow(dead_code)]
    fn read_equalizer(&mut self) -> Result<HeadsetEqConfig, DomainError> {
        match self {
            Self::Mock(s) => s.read_equalizer(),
            Self::Live(s) => s.read_equalizer(),
            Self::Virtual(s) => s.read_equalizer(),
        }
    }

    fn set_equalizer_live(&mut self, config: &HeadsetEqConfig) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_equalizer_live(config),
            Self::Live(s) => s.set_equalizer_live(config),
            Self::Virtual(s) => s.set_equalizer_live(config),
        }
    }

    fn set_equalizer(&mut self, config: &HeadsetEqConfig) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_equalizer(config),
            Self::Live(s) => s.set_equalizer(config),
            Self::Virtual(s) => s.set_equalizer(config),
        }
    }

    #[allow(dead_code)]
    fn read_auto_power_off(&mut self) -> Result<AutoPowerOffTimeout, DomainError> {
        match self {
            Self::Mock(s) => s.read_auto_power_off(),
            Self::Live(s) => s.read_auto_power_off(),
            Self::Virtual(s) => s.read_auto_power_off(),
        }
    }

    fn set_auto_power_off(&mut self, timeout: AutoPowerOffTimeout) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_auto_power_off(timeout),
            Self::Live(s) => s.set_auto_power_off(timeout),
            Self::Virtual(s) => s.set_auto_power_off(timeout),
        }
    }

    fn set_lighting(&mut self, config: &LightingConfig) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_lighting(config),
            Self::Live(s) => s.set_lighting(config),
            Self::Virtual(s) => s.set_lighting(config),
        }
    }

    fn set_per_key_lighting(&mut self, frame: &PerKeyLightingFrame) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_per_key_lighting(frame),
            Self::Live(s) => s.set_per_key_lighting(frame),
            Self::Virtual(s) => s.set_per_key_lighting(frame),
        }
    }

    fn set_button_mapping(&mut self, mapping: &ButtonMapping) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_button_mapping(mapping),
            Self::Live(s) => s.set_button_mapping(mapping),
            Self::Virtual(s) => s.set_button_mapping(mapping),
        }
    }

    fn write_onboard_macro_sector(
        &mut self,
        sector: u16,
        steps: &[MacroStep],
        backup_store: &mut dyn OnboardBackupStore,
        captured_at_epoch_secs: u64,
    ) -> Result<ProfileBackup, DomainError> {
        match self {
            Self::Mock(s) => {
                s.write_onboard_macro_sector(sector, steps, backup_store, captured_at_epoch_secs)
            }
            Self::Live(s) => {
                s.write_onboard_macro_sector(sector, steps, backup_store, captured_at_epoch_secs)
            }
            Self::Virtual(s) => {
                s.write_onboard_macro_sector(sector, steps, backup_store, captured_at_epoch_secs)
            }
        }
    }

    fn set_game_mode(&mut self, config: &GameModeConfig) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_game_mode(config),
            Self::Live(s) => s.set_game_mode(config),
            Self::Virtual(s) => s.set_game_mode(config),
        }
    }

    fn set_fn_inversion(
        &mut self,
        inverted: bool,
        host_index: Option<u8>,
    ) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_fn_inversion(inverted, host_index),
            Self::Live(s) => s.set_fn_inversion(inverted, host_index),
            Self::Virtual(s) => s.set_fn_inversion(inverted, host_index),
        }
    }

    fn get_current_profile_sector(&mut self) -> Result<u16, DomainError> {
        match self {
            Self::Mock(s) => s.get_current_profile_sector(),
            Self::Live(s) => s.get_current_profile_sector(),
            Self::Virtual(s) => s.get_current_profile_sector(),
        }
    }

    fn set_current_profile_sector(&mut self, sector: u16) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_current_profile_sector(sector),
            Self::Live(s) => s.set_current_profile_sector(sector),
            Self::Virtual(s) => s.set_current_profile_sector(sector),
        }
    }

    fn set_current_dpi_index(&mut self, index: u8) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_current_dpi_index(index),
            Self::Live(s) => s.set_current_dpi_index(index),
            Self::Virtual(s) => s.set_current_dpi_index(index),
        }
    }

    fn read_onboard_description(&mut self) -> Result<OnboardProfilesDescription, DomainError> {
        match self {
            Self::Mock(s) => s.read_onboard_description(),
            Self::Live(s) => s.read_onboard_description(),
            Self::Virtual(s) => s.read_onboard_description(),
        }
    }

    fn get_onboard_mode(&mut self) -> Result<OnboardMode, DomainError> {
        match self {
            Self::Mock(s) => s.get_onboard_mode(),
            Self::Live(s) => s.get_onboard_mode(),
            Self::Virtual(s) => s.get_onboard_mode(),
        }
    }

    fn set_onboard_mode(&mut self, mode: OnboardMode) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_onboard_mode(mode),
            Self::Live(s) => s.set_onboard_mode(mode),
            Self::Virtual(s) => s.set_onboard_mode(mode),
        }
    }

    #[allow(dead_code)]
    fn read_angle_snapping(&mut self) -> Result<bool, DomainError> {
        match self {
            Self::Mock(s) => s.read_angle_snapping(),
            Self::Live(s) => s.read_angle_snapping(),
            Self::Virtual(s) => s.read_angle_snapping(),
        }
    }

    fn set_angle_snapping(&mut self, enabled: bool) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_angle_snapping(enabled),
            Self::Live(s) => s.set_angle_snapping(enabled),
            Self::Virtual(s) => s.set_angle_snapping(enabled),
        }
    }

    #[allow(dead_code)]
    fn read_smart_shift(&mut self) -> Result<SmartShiftConfig, DomainError> {
        match self {
            Self::Mock(s) => s.read_smart_shift(),
            Self::Live(s) => s.read_smart_shift(),
            Self::Virtual(s) => s.read_smart_shift(),
        }
    }

    fn set_smart_shift(&mut self, config: SmartShiftConfig) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_smart_shift(config),
            Self::Live(s) => s.set_smart_shift(config),
            Self::Virtual(s) => s.set_smart_shift(config),
        }
    }

    #[allow(dead_code)]
    fn read_mkey_count(&mut self) -> Result<u8, DomainError> {
        match self {
            Self::Mock(s) => s.read_mkey_count(),
            Self::Live(s) => s.read_mkey_count(),
            Self::Virtual(s) => s.read_mkey_count(),
        }
    }

    fn set_mkey_leds(&mut self, bank: MkeyBank) -> Result<(), DomainError> {
        match self {
            Self::Mock(s) => s.set_mkey_leds(bank),
            Self::Live(s) => s.set_mkey_leds(bank),
            Self::Virtual(s) => s.set_mkey_leds(bank),
        }
    }

    fn has_feature(&self, id: FeatureId) -> bool {
        match self {
            Self::Mock(s) => s.features().index_of(id).is_some(),
            Self::Live(s) => s.features().index_of(id).is_some(),
            Self::Virtual(s) => s.features().index_of(id).is_some(),
        }
    }

    fn has_battery_feature(&self) -> bool {
        self.has_feature(FeatureId::UNIFIED_BATTERY)
            || self.has_feature(FeatureId::BATTERY_VOLTAGE)
            || self.has_feature(FeatureId::BATTERY_STATUS)
            || self.has_feature(FeatureId::ADC_MEASUREMENT)
    }

    fn recorded_mock_requests(&self) -> Option<&[hidpp::HidppPacket]> {
        match self {
            Self::Mock(s) => Some(s.transport().recorded_requests()),
            Self::Live(_) | Self::Virtual(_) => None,
        }
    }

    fn clear_mock_requests(&mut self) {
        if let Self::Mock(s) = self {
            s.transport_mut().clear_recorded_requests();
        }
    }

    fn virtual_transport(&self) -> Option<&VirtualHidTransport<VirtualReceiverFirmware>> {
        match self {
            Self::Virtual(s) => Some(s.transport()),
            Self::Mock(_) | Self::Live(_) => None,
        }
    }

    fn virtual_transport_mut(
        &mut self,
    ) -> Option<&mut VirtualHidTransport<VirtualReceiverFirmware>> {
        match self {
            Self::Virtual(s) => Some(s.transport_mut()),
            Self::Mock(_) | Self::Live(_) => None,
        }
    }
}

/// Discovered peripheral paired with its live UI summary and editable control panel.
pub struct ManagedDevice {
    /// Device summary shown in left rail and tray popover.
    pub summary: DeviceSummaryView,
    /// Full editable control panel state for this device.
    pub panel: ControlPanelState,
    /// Last polled battery telemetry for exact percentage and charging badge reporting.
    pub battery: Option<BatteryStatus>,
    /// Protocol guard label rendered under the schematic.
    pub protocol_guard_label: String,
    /// Hardware identity pill displayed in the workspace header.
    pub identity_pill: String,
    /// Cohesive Nocturne v1.0 parity presentation and software-profile state.
    pub parity: DeviceParityState,
    backend: DeviceBackend,
}

impl ManagedDevice {
    pub(crate) fn backend_has_feature(&self, id: FeatureId) -> bool {
        self.backend.has_feature(id)
    }

    pub(crate) fn backend_set_angle_snapping(&mut self, enabled: bool) -> Result<(), DomainError> {
        self.backend.set_angle_snapping(enabled)
    }

    pub(crate) fn backend_set_smart_shift(
        &mut self,
        config: SmartShiftConfig,
    ) -> Result<(), DomainError> {
        self.backend.set_smart_shift(config)
    }

    pub(crate) fn backend_set_onboard_mode(
        &mut self,
        mode: OnboardMode,
    ) -> Result<(), DomainError> {
        self.backend.set_onboard_mode(mode)
    }

    pub(crate) fn backend_set_mkey_leds(&mut self, bank: MkeyBank) -> Result<(), DomainError> {
        self.backend.set_mkey_leds(bank)
    }
}

#[derive(Debug, Clone)]
struct AutoSwitchBaseline {
    device_id: String,
    slot: Option<u8>,
    dpi: Option<DpiConfig>,
    polling_rate: Option<PollingRate>,
    lighting: Vec<LightingConfig>,
}

/// Drag state for continuous sliders (horizontal DPI/brightness/sidetone, vertical EQ).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ActiveDrag {
    Dpi { x: f32, w: f32 },
    DpiY { x: f32, w: f32 },
    Brightness { x: f32, w: f32 },
    Sidetone { x: f32, w: f32 },
    SmartShiftThreshold { x: f32, w: f32 },
    MicDspGain { x: f32, w: f32 },
    MicDspHighPass { x: f32, w: f32 },
    MicDspNoiseGate { x: f32, w: f32 },
    MicDspCompressor { x: f32, w: f32 },
    MicDspDeEsser { x: f32, w: f32 },
    HeadsetEqBand { band_index: usize, y: f32, h: f32 },
}

/// Injectable desktop notification sink used by [`WorkbenchController`] for testing and live runs.
pub type NotificationSink = Box<dyn FnMut(&str, &str) -> Result<(), String>>;

/// Top-level Workbench controller implementing [`ShellCallbacks`].
pub struct WorkbenchController {
    /// Active dark Nocturne theme.
    pub theme: DesignTheme,
    /// Connected/mocked peripherals.
    pub devices: Vec<ManagedDevice>,
    /// Active top-level shell route.
    pub route: Route,
    /// Featured device index inside the Home Hero showcase card.
    pub hero_device_index: usize,
    /// Whether the left navigation rail is expanded (`224 px`) instead of collapsed (`72 px`).
    pub rail_expanded: bool,
    /// Active global Quick Find overlay state, if open.
    pub quick_find: Option<QuickFindState>,
    /// Whether Mouse `Advanced Sensor` progressive disclosure is expanded.
    pub advanced_sensor_expanded: bool,
    /// Whether Settings `Hardware Diagnostics` drawer is expanded.
    pub diagnostics_expanded: bool,
    /// Selected action preset filter category in button/key studios.
    pub selected_action_category: ActionCategory,
    /// Transient bottom-right confirmation toast shown after a successful device save.
    pub saved_toast: Option<String>,
    pub(crate) toast_ticks_remaining: u8,
    /// Currently selected device ID.
    pub selected_device_id: Option<String>,
    /// Selected zone on the mouse blueprint schematic.
    pub selected_mouse_zone: MouseZone,
    /// Selected key index in [`TKL_KEYS`].
    pub selected_key_index: usize,
    /// Open G HUB `settings.db` import modal state, if visible.
    pub import_modal: Option<ImportModalState>,
    /// Expanded 5-category G HUB import modal state, if visible.
    pub expanded_import_modal: Option<ui::ExpandedImportModalState>,
    /// Last parsed G HUB import report backing the active modal.
    pub import_report: Option<ImportReport>,
    /// Last parsed full 5-category G HUB import report.
    pub full_import_report: Option<domain::FullImportReport>,
    /// Whether corner OSD switch notifications are enabled on Automation.
    pub osd_notifications_enabled: bool,
    /// Inline full-payload auto-switch rule currently being edited, if any.
    pub editing_rule: Option<ui::FullPayloadRuleEditorState>,
    /// Directory receiving Open Audio Bridge filter exports (`0` kernel drivers).
    pub audio_bridge_export_dir: PathBuf,
    /// Sequence counter for newly added auto-switch rules.
    pub(crate) next_rule_seq: u32,
    /// Default path inspected when opening the Import modal.
    pub default_import_path: String,
    /// Scroll offset (logical pixels) for the left device rail.
    pub rail_scroll_y: f32,
    /// Scroll offset (logical pixels) for the controls pane.
    pub controls_scroll_y: f32,
    /// Cached viewport rects and dynamic scroll ceilings from the latest main render.
    scroll_bounds: Cell<ScrollBounds>,
    /// Animation phase (`0.0..1.0`) for Breathing/ColorCycle/acoustic previews.
    pub animation_phase: f32,
    /// Whether this controller uses mock devices (`--mock` or `--render-preview`).
    pub is_mock: bool,
    /// Whether to draw simulated window caption glyphs (for headless PNG previews).
    pub draw_caption_buttons: bool,
    /// Persisted per-application auto-switch configuration and rule list.
    pub auto_switch_config: AutoSwitchConfig,
    /// Most recently observed foreground executable basename.
    pub foreground_process: Option<String>,
    /// Identifier of the currently active matched auto-switch rule.
    pub active_auto_rule_id: Option<String>,
    /// Whether LibreGHub is configured to start minimized with Windows.
    pub start_with_windows: bool,
    /// Auto-switch configuration persistence store.
    auto_switch_store: Box<dyn AutoSwitchStore>,
    /// Full set of currently applied auto-switch rules for exact dedup.
    active_matched_rules: Vec<AppProfileRule>,
    /// Pre-switch hardware state captured lazily per targeted device.
    pre_switch_baselines: Vec<AutoSwitchBaseline>,
    /// Default directory used for portable JSON profile exports.
    pub profiles_export_dir: PathBuf,
    /// Default directory used for anonymized diagnostic bug report exports.
    pub diagnostics_export_dir: PathBuf,
    /// Global error banner shown when no writable device owns the failure.
    pub shell_error_banner: Option<SafetyBanner>,
    /// Row scroll offset inside the G HUB import modal preview list.
    pub import_scroll_offset: usize,
    /// Backup storage enforcing pre-write snapshots.
    backup_store: Box<dyn OnboardBackupStore>,
    /// Optional file-backed custom per-key RGB theme store.
    per_key_theme_store: Option<FilePerKeyThemeStore>,
    /// Cached custom per-key RGB themes loaded from storage or saved in-session.
    custom_per_key_themes: Vec<CustomPerKeyTheme>,
    /// Persisted application preferences (`preferences.json`).
    pub preferences: AppPreferences,
    /// Optional file-backed preferences store (`None` in mock/test mode).
    preferences_store: Option<FilePreferencesStore>,
    /// Per-device low-battery alert hysteresis tracker.
    battery_alert_tracker: BatteryAlertTracker,
    /// Optional summary of the most recent multi-device LIGHTSYNC sync pass.
    pub last_lighting_sync_summary: Option<String>,
    /// Result of the most recent manual opt-in update check (`None` until requested).
    pub update_status: Option<UpdateStatus>,
    /// Injectable manual update checker (never called automatically or in the background).
    update_checker: Box<dyn UpdateChecker>,
    /// Optional custom notifier override; `None` records in mock mode or sends natively in live mode.
    notifier: Option<NotificationSink>,
    /// Notifications recorded when running in mock mode with no custom notifier.
    pub recorded_notifications: Vec<(String, String)>,
    /// Last rendered hit regions for the main window.
    main_hits: Vec<HitRegion>,
    /// Last rendered hit regions for the tray popover.
    popover_hits: Vec<HitRegion>,
    /// Active pointer slider drag, if any.
    pub(crate) active_drag: Option<ActiveDrag>,
}

impl WorkbenchController {
    /// Creates a deterministic mock controller with the 3 priority V1 devices.
    #[must_use]
    pub fn new_mock() -> Self {
        let theme = DesignTheme::dark_default();
        let auto_switch_config = seed_mock_auto_switch_config();
        let auto_switch_store = InMemoryAutoSwitchStore::with_config(auto_switch_config.clone());
        let mut controller = Self {
            theme,
            devices: Vec::new(),
            route: Route::Home,
            hero_device_index: 0,
            rail_expanded: false,
            quick_find: None,
            advanced_sensor_expanded: false,
            diagnostics_expanded: false,
            selected_action_category: ActionCategory::Standard,
            saved_toast: None,
            toast_ticks_remaining: 0,
            selected_device_id: None,
            selected_mouse_zone: MouseZone::G5,
            selected_key_index: default_tkl_key_index(),
            import_modal: None,
            expanded_import_modal: None,
            import_report: None,
            full_import_report: None,
            osd_notifications_enabled: true,
            editing_rule: None,
            audio_bridge_export_dir: default_libreghub_data_dir().join("audio-bridge"),
            next_rule_seq: 1,
            default_import_path: r"%LOCALAPPDATA%\LGHUB\settings.db".to_string(),
            rail_scroll_y: 0.0,
            controls_scroll_y: 0.0,
            scroll_bounds: Cell::new(ScrollBounds::default()),
            animation_phase: 0.25,
            is_mock: true,
            draw_caption_buttons: false,
            auto_switch_config,
            foreground_process: None,
            active_auto_rule_id: None,
            start_with_windows: false,
            auto_switch_store: Box::new(auto_switch_store),
            active_matched_rules: Vec::new(),
            pre_switch_baselines: Vec::new(),
            profiles_export_dir: default_profiles_export_dir(),
            diagnostics_export_dir: default_libreghub_data_dir().join("diagnostics"),
            shell_error_banner: None,
            import_scroll_offset: 0,
            backup_store: Box::new(InMemoryBackupStore::new()),
            per_key_theme_store: None,
            custom_per_key_themes: Vec::new(),
            preferences: AppPreferences::default(),
            preferences_store: None,
            battery_alert_tracker: BatteryAlertTracker::new(),
            last_lighting_sync_summary: None,
            update_status: None,
            update_checker: Box::new(MockUpdateChecker::up_to_date(&current_package_version())),
            notifier: None,
            recorded_notifications: Vec::new(),
            main_hits: Vec::new(),
            popover_hits: Vec::new(),
            active_drag: None,
        };
        controller.load_mock_devices();
        controller
    }

    /// Creates a live cross-platform controller using [`NativeHidTransport`] and OS data paths.
    #[must_use]
    pub fn new_live() -> Self {
        let theme = DesignTheme::dark_default();
        let backup_dir = default_backups_dir();
        let auto_switch_store = FileAutoSwitchStore::new(default_auto_switch_path());
        let auto_switch_config = auto_switch_store.load_config().unwrap_or_default();
        let theme_store = FilePerKeyThemeStore::new(default_per_key_themes_path());
        let custom_per_key_themes = theme_store.load_themes().unwrap_or_default();
        let preferences_store = FilePreferencesStore::new(default_preferences_path());
        let preferences = preferences_store.load().unwrap_or_default();
        let default_import = default_ghub_settings_db_path().map_or_else(
            || r"%LOCALAPPDATA%\LGHUB\settings.db".to_string(),
            |p| p.display().to_string(),
        );

        let mut controller = Self {
            theme,
            devices: Vec::new(),
            route: Route::Home,
            hero_device_index: 0,
            rail_expanded: false,
            quick_find: None,
            advanced_sensor_expanded: false,
            diagnostics_expanded: false,
            selected_action_category: ActionCategory::Standard,
            saved_toast: None,
            toast_ticks_remaining: 0,
            selected_device_id: None,
            selected_mouse_zone: MouseZone::G5,
            selected_key_index: default_tkl_key_index(),
            import_modal: None,
            expanded_import_modal: None,
            import_report: None,
            full_import_report: None,
            osd_notifications_enabled: true,
            editing_rule: None,
            audio_bridge_export_dir: default_libreghub_data_dir().join("audio-bridge"),
            next_rule_seq: 1,
            default_import_path: default_import,
            rail_scroll_y: 0.0,
            controls_scroll_y: 0.0,
            scroll_bounds: Cell::new(ScrollBounds::default()),
            animation_phase: 0.0,
            is_mock: false,
            draw_caption_buttons: false,
            auto_switch_config,
            foreground_process: None,
            active_auto_rule_id: None,
            start_with_windows: query_start_at_login(),
            auto_switch_store: Box::new(auto_switch_store),
            active_matched_rules: Vec::new(),
            pre_switch_baselines: Vec::new(),
            profiles_export_dir: default_profiles_export_dir(),
            diagnostics_export_dir: default_libreghub_data_dir().join("diagnostics"),
            shell_error_banner: None,
            import_scroll_offset: 0,
            backup_store: Box::new(FileBackupStore::new(backup_dir)),
            per_key_theme_store: Some(theme_store),
            custom_per_key_themes,
            preferences,
            preferences_store: Some(preferences_store),
            battery_alert_tracker: BatteryAlertTracker::new(),
            last_lighting_sync_summary: None,
            update_status: None,
            update_checker: Box::new(CurlUpdateChecker),
            notifier: None,
            recorded_notifications: Vec::new(),
            main_hits: Vec::new(),
            popover_hits: Vec::new(),
            active_drag: None,
        };
        controller.rescan_live_devices();
        controller
    }

    /// Loads the 3 priority V1 deterministic mock peripherals with multi-slot profiles.
    pub fn load_mock_devices(&mut self) {
        self.devices.clear();

        let mut mouse_session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
        let _ = mouse_session.discover();
        let mouse_battery = mouse_session.read_battery().ok();
        let mouse_info = mouse_session.device_info().clone();
        let mouse_slots = vec![
            build_mock_mouse_slot(0, "Desktop / Work", 800, PollingRate::Hz1000),
            build_mock_mouse_slot(1, "FPS Low Sens", 400, PollingRate::Hz2000),
            build_mock_mouse_slot(2, "Precision Aim", 1600, PollingRate::Hz4000),
        ];
        let mut mouse_panel = ControlPanelState::from_device(
            &mouse_info,
            mouse_slots.clone(),
            0,
            None,
            mouse_session.read_only_reason().map(str::to_string),
            &self.theme,
        );
        if let Ok(caps) = mouse_session.read_dpi_capabilities() {
            let lod = mouse_session
                .read_dpi_state()
                .ok()
                .and_then(|st| LiftOffDistance::from_wire_byte(st.lod).ok());
            mouse_panel.hydrate_extended_dpi(caps.supports_independent_y, caps.supports_lod, lod);
        }
        let mouse_profile_count = mouse_session
            .read_onboard_description()
            .ok()
            .map(|desc| {
                mouse_panel.macro_sector = u16::from(desc.profile_count) + 1;
                desc.profile_count
            })
            .unwrap_or(5);
        let seed_hex = mouse_session
            .read_onboard_profile(0)
            .ok()
            .map(|(raw, _)| onboard_profiles::to_lower_hex(&raw))
            .unwrap_or_default();
        let seed_backup = ProfileBackup {
            device_id: mouse_info.id.clone(),
            slot: 0,
            captured_at_epoch_secs: 1_735_230_120,
            profile: mouse_slots[0].clone(),
            raw_payload_hex: seed_hex,
        };
        let _ = self.backup_store.save_backup(&seed_backup);
        mouse_panel.set_backup_entries(filter_profile_backups(
            self.backup_store
                .list_backups(&mouse_info.id)
                .unwrap_or_default(),
            mouse_profile_count,
        ));
        mouse_panel.last_backup_label = Some("slot-0-ts-1735230120.json".to_string());
        let mouse_summary = DeviceSummaryView::from_device(
            &mouse_info,
            mouse_battery,
            mouse_session.is_read_only(),
            &self.theme,
        );
        let mouse_parity = DeviceParityState::for_device(
            &mouse_info.id,
            mouse_info.kind,
            mouse_panel.dpi.as_ref(),
            mouse_panel.supports_lod,
            mouse_panel.lod,
            mouse_session.is_read_only(),
            mouse_session.read_only_reason().map(str::to_string),
            true,
        );
        self.devices.push(ManagedDevice {
            summary: mouse_summary,
            panel: mouse_panel,
            battery: mouse_battery,
            protocol_guard_label: "HID++ 2.0 packet length checked".to_string(),
            identity_pill: format_identity_pill(&mouse_info.usb_id.to_string(), 0xFF),
            parity: mouse_parity,
            backend: DeviceBackend::Mock(Box::new(mouse_session)),
        });

        let mut kb_session = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
        let _ = kb_session.discover();
        let kb_battery = kb_session.read_battery().ok();
        let kb_info = kb_session.device_info().clone();
        let kb_slots = vec![
            build_mock_keyboard_slot(
                0,
                "Memory 1",
                LightingEffect::Static {
                    color: RgbColor::new(127, 212, 255),
                },
                65,
            ),
            build_mock_keyboard_slot(
                1,
                "Memory 2",
                LightingEffect::Breathing {
                    color: RgbColor::new(86, 230, 165),
                    period_ms: 2600,
                },
                80,
            ),
            build_mock_keyboard_slot(
                2,
                "Memory 3",
                LightingEffect::ColorCycle { period_ms: 5000 },
                55,
            ),
        ];
        let mut kb_panel = ControlPanelState::from_device(
            &kb_info,
            kb_slots,
            0,
            None,
            kb_session.read_only_reason().map(str::to_string),
            &self.theme,
        );
        if kb_session
            .features()
            .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
            .is_some()
            || kb_session
                .features()
                .index_of(FeatureId::DISABLE_KEYS)
                .is_some()
        {
            let initial_gm = kb_session
                .read_game_mode()
                .unwrap_or_else(|_| GameModeConfig::off());
            kb_panel.hydrate_game_mode(initial_gm);
        }
        if let Ok(state) = kb_session.read_fn_inversion(None) {
            kb_panel.hydrate_fn_inversion(state);
        }
        if let Ok(desc) = kb_session.read_onboard_description() {
            kb_panel.macro_sector = u16::from(desc.profile_count) + 1;
        }
        kb_panel.set_custom_themes(self.custom_per_key_themes.clone());
        let kb_summary = DeviceSummaryView::from_device(
            &kb_info,
            kb_battery,
            kb_session.is_read_only(),
            &self.theme,
        );
        let kb_parity = DeviceParityState::for_device(
            &kb_info.id,
            kb_info.kind,
            None,
            false,
            None,
            kb_session.is_read_only(),
            kb_session.read_only_reason().map(str::to_string),
            true,
        );
        self.devices.push(ManagedDevice {
            summary: kb_summary,
            panel: kb_panel,
            battery: kb_battery,
            protocol_guard_label: "HID++ 2.0 packet length checked".to_string(),
            identity_pill: format_identity_pill(&kb_info.usb_id.to_string(), 0xFF),
            parity: kb_parity,
            backend: DeviceBackend::Mock(Box::new(kb_session)),
        });

        let mut hs_session = DeviceSession::new(MockTransport::g_pro_x_headset());
        let _ = hs_session.discover();
        let hs_battery = hs_session.read_battery().ok();
        let hs_sidetone = hs_session
            .read_sidetone()
            .ok()
            .or_else(|| SidetoneLevel::new(40).ok());
        let hs_info = hs_session.device_info().clone();
        let mut hs_panel = ControlPanelState::from_device(
            &hs_info,
            Vec::new(),
            0,
            hs_sidetone,
            hs_session.read_only_reason().map(str::to_string),
            &self.theme,
        );
        if let Ok(eq) = hs_session.read_equalizer() {
            hs_panel.hydrate_headset_eq(eq);
        }
        if let Ok(timeout) = hs_session.read_auto_power_off() {
            hs_panel.hydrate_auto_power_off(timeout);
        }
        let hs_summary = DeviceSummaryView::from_device(
            &hs_info,
            hs_battery,
            hs_session.is_read_only(),
            &self.theme,
        )
        .with_sidetone(hs_sidetone);
        let hs_parity = DeviceParityState::for_device(
            &hs_info.id,
            hs_info.kind,
            None,
            false,
            None,
            hs_session.is_read_only(),
            hs_session.read_only_reason().map(str::to_string),
            true,
        );
        self.devices.push(ManagedDevice {
            summary: hs_summary,
            panel: hs_panel,
            battery: hs_battery,
            protocol_guard_label: "HID++ 2.0 packet length checked".to_string(),
            identity_pill: format_identity_pill(&hs_info.usb_id.to_string(), 0xFF),
            parity: hs_parity,
            backend: DeviceBackend::Mock(Box::new(hs_session)),
        });

        self.selected_device_id = self.devices.first().map(|d| d.summary.id.clone());
    }

    /// Hydrates a [`MockTransport`] session through the exact live discovery path.
    pub fn add_hydrated_mock_session(&mut self, session: DeviceSession<MockTransport>) {
        let managed = build_managed_device_from_session(
            session,
            &self.devices,
            self.backup_store.as_ref(),
            &self.custom_per_key_themes,
            &self.theme,
            |s| DeviceBackend::Mock(Box::new(s)),
        );
        self.devices.push(managed);
        if self.selected_device_id.is_none() {
            self.selected_device_id = self.devices.first().map(|d| d.summary.id.clone());
        }
    }

    pub(crate) fn add_hydrated_virtual_session(
        &mut self,
        session: DeviceSession<VirtualHidTransport<VirtualReceiverFirmware>>,
    ) {
        let managed = build_managed_device_from_session(
            session,
            &self.devices,
            self.backup_store.as_ref(),
            &self.custom_per_key_themes,
            &self.theme,
            |s| DeviceBackend::Virtual(Box::new(s)),
        );
        self.devices.push(managed);
        if self.selected_device_id.is_none() {
            self.selected_device_id = self.devices.first().map(|d| d.summary.id.clone());
        }
    }

    /// Replaces the backing onboard profile backup store and refreshes displayed history.
    pub fn set_backup_store(&mut self, store: Box<dyn OnboardBackupStore>) {
        self.backup_store = store;
        let ids: Vec<String> = self.devices.iter().map(|d| d.summary.id.clone()).collect();
        for id in ids {
            self.refresh_backup_history(&id);
        }
    }

    /// Configures a file-backed custom per-key RGB theme store and syncs loaded themes.
    pub fn set_per_key_theme_store(&mut self, store: FilePerKeyThemeStore) {
        let loaded = store.load_themes().unwrap_or_default();
        self.per_key_theme_store = Some(store);
        self.custom_per_key_themes = loaded.clone();
        for dev in &mut self.devices {
            if dev.panel.supports_per_key_rgb {
                dev.panel.set_custom_themes(loaded.clone());
            }
        }
    }

    /// Saves the active keyboard's painted per-key RGB map as a named custom theme.
    pub fn save_current_per_key_theme(
        &mut self,
        name: String,
    ) -> Result<CustomPerKeyTheme, DomainError> {
        let theme = {
            let Some(dev) = self.active_device_mut() else {
                return Err(DomainError::Validation("no active device selected".into()));
            };
            dev.panel.save_current_custom_theme(name)?
        };
        self.upsert_custom_per_key_theme(theme.clone())?;
        Ok(theme)
    }

    pub(crate) fn upsert_custom_per_key_theme(
        &mut self,
        theme: CustomPerKeyTheme,
    ) -> Result<(), DomainError> {
        if let Some(store) = &mut self.per_key_theme_store {
            store.upsert_theme(theme.clone())?;
        }
        if let Some(existing) = self
            .custom_per_key_themes
            .iter_mut()
            .find(|item| item.name().eq_ignore_ascii_case(theme.name()))
        {
            *existing = theme;
        } else {
            self.custom_per_key_themes.push(theme);
        }
        let synced = self.custom_per_key_themes.clone();
        for dev in &mut self.devices {
            if dev.panel.supports_per_key_rgb {
                dev.panel.set_custom_themes(synced.clone());
            }
        }
        Ok(())
    }

    /// Applies a saved custom per-key RGB theme to the active keyboard (RAM-only `0x8081`).
    pub fn apply_custom_per_key_theme(&mut self, name: &str) -> Result<(), DomainError> {
        let theme = self.theme;
        let Some(dev) = self.active_device_mut() else {
            return Err(DomainError::Validation("no active device selected".into()));
        };
        let frame = dev.panel.apply_custom_theme(name)?;
        if dev.backend.has_feature(FeatureId::PER_KEY_LIGHTING) {
            if let Err(err) = dev.backend.set_per_key_lighting(&frame) {
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Per-key theme apply failed".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
                return Err(err);
            }
        }
        if !dev.panel.is_read_only {
            dev.panel.safety_banner = None;
        }
        Ok(())
    }

    /// Writes the active device's draft macro steps to its onboard macro sector with backup.
    pub fn save_active_macro_sector(&mut self) -> Result<(), DomainError> {
        let theme = self.theme;
        let ts = now_epoch_secs();
        let Some(selected_id) = self.selected_device_id.clone() else {
            return Err(DomainError::Validation("no active device selected".into()));
        };
        let Some(dev) = self
            .devices
            .iter_mut()
            .find(|d| d.summary.id == selected_id)
        else {
            return Err(DomainError::Validation("active device not found".into()));
        };
        if dev.panel.is_read_only {
            return Err(DomainError::ReadOnlyMode {
                reason: dev
                    .panel
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "device is locked in read-only mode".into()),
            });
        }
        let profile_count = if dev.backend.has_feature(FeatureId::ONBOARD_PROFILES) {
            dev.backend
                .read_onboard_description()
                .ok()
                .map(|d| d.profile_count)
                .unwrap_or(5)
        } else {
            5
        };
        let sector = if dev.backend.has_feature(FeatureId::ONBOARD_PROFILES) {
            dev.backend
                .read_onboard_description()
                .ok()
                .map(|d| u16::from(d.profile_count) + 1)
                .unwrap_or(dev.panel.macro_sector)
        } else {
            dev.panel.macro_sector
        };
        dev.panel.macro_sector = sector;
        let steps = dev.panel.macro_steps.clone();
        let result = {
            let mut scoped =
                DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &selected_id);
            dev.backend
                .write_onboard_macro_sector(sector, &steps, &mut scoped, ts)
        };
        match result {
            Ok(backup) => {
                let label = format!(
                    "macro-s{}-ts-{}.json",
                    sector, backup.captured_at_epoch_secs
                );
                dev.panel.last_backup_label = Some(label);
                if let Ok(list) = self.backup_store.list_backups(&selected_id) {
                    dev.panel
                        .set_backup_entries(filter_profile_backups(list, profile_count));
                }
                dev.panel.backup_history.status_message =
                    Some(format!("Macro saved to sector {sector}"));
                if !dev.panel.is_read_only {
                    dev.panel.safety_banner = None;
                }
                Ok(())
            }
            Err(err) => {
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Macro write failed".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
                Err(err)
            }
        }
    }

    /// Refreshes displayed onboard backup entries for `device_id`.
    pub fn refresh_backup_history(&mut self, device_id: &str) {
        let entries = self
            .backup_store
            .list_backups(device_id)
            .unwrap_or_default();
        if let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) {
            let profile_count = device_profile_count(&mut dev.backend);
            dev.panel
                .set_backup_entries(filter_profile_backups(entries, profile_count));
        }
    }

    pub(crate) fn virtual_transport(
        &self,
        device_id: &str,
    ) -> Option<&VirtualHidTransport<VirtualReceiverFirmware>> {
        self.devices
            .iter()
            .find(|d| d.summary.id == device_id)
            .and_then(|d| d.backend.virtual_transport())
    }

    pub(crate) fn virtual_transport_mut(
        &mut self,
        device_id: &str,
    ) -> Option<&mut VirtualHidTransport<VirtualReceiverFirmware>> {
        self.devices
            .iter_mut()
            .find(|d| d.summary.id == device_id)
            .and_then(|d| d.backend.virtual_transport_mut())
    }

    /// Replaces the backing auto-switch persistence store.
    pub fn set_auto_switch_store(&mut self, store: Box<dyn AutoSwitchStore>) {
        self.auto_switch_store = store;
    }

    /// Replaces the mock battery reading on a device for deterministic refresh tests.
    pub fn set_mock_battery_status(&mut self, device_id: &str, status: Option<BatteryStatus>) {
        if let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) {
            if let DeviceBackend::Mock(session) = &mut dev.backend {
                session.transport_mut().state_mut().battery = status;
                session.transport_mut().state_mut().battery_voltage_mv = None;
            }
        }
    }

    /// Returns the view model for the Automation & Startup card.
    #[must_use]
    pub fn auto_switch_view_state(&self) -> AutoSwitchViewState {
        AutoSwitchViewState::from_config(
            &self.auto_switch_config,
            self.foreground_process.as_deref(),
            self.active_auto_rule_id.as_deref(),
            self.start_with_windows,
            &self.theme,
        )
    }

    /// Enables or disables automatic per-app profile switching and persists the change.
    pub fn set_auto_switch_enabled(&mut self, enabled: bool) {
        self.auto_switch_config.enabled = enabled;
        self.persist_auto_switch_config();
        if !enabled {
            let had_active = self.active_auto_rule_id.take().is_some()
                || !self.active_matched_rules.is_empty()
                || !self.pre_switch_baselines.is_empty();
            self.active_matched_rules.clear();
            if had_active {
                if self.auto_switch_config.restore_default_on_exit {
                    self.restore_all_baselines();
                } else {
                    self.pre_switch_baselines.clear();
                }
            }
        } else if self.foreground_process.is_some() {
            let _ = self.evaluate_auto_switch();
        }
    }

    /// Validates, inserts or updates an auto-switch rule, persists it, and re-evaluates.
    pub fn upsert_auto_switch_rule(&mut self, rule: AppProfileRule) -> Result<(), DomainError> {
        self.auto_switch_config.upsert_rule(rule)?;
        self.persist_auto_switch_config();
        let _ = self.evaluate_auto_switch();
        Ok(())
    }

    /// Toggles an auto-switch rule's `enabled` state, persists it, and re-evaluates.
    pub fn toggle_auto_switch_rule(&mut self, id: &str) -> bool {
        if !self.auto_switch_config.toggle_rule(id) {
            return false;
        }
        self.persist_auto_switch_config();
        let _ = self.evaluate_auto_switch();
        true
    }

    /// Removes an auto-switch rule by ID, persists it, and re-evaluates.
    pub fn remove_auto_switch_rule(&mut self, id: &str) -> bool {
        if !self.auto_switch_config.remove_rule(id) {
            return false;
        }
        self.persist_auto_switch_config();
        let _ = self.evaluate_auto_switch();
        true
    }

    /// Toggles launch at sign-in via platform startup hooks on live sessions or directly in mock mode.
    pub fn toggle_start_with_windows(&mut self) {
        let next = !self.start_with_windows;
        if self.is_mock {
            self.start_with_windows = next;
            return;
        }
        match set_start_at_login(next) {
            Ok(()) => self.start_with_windows = next,
            Err(msg) => {
                let danger = self.theme.colors.danger;
                if let Some(dev) = self.active_device_mut() {
                    if !dev.panel.is_read_only {
                        dev.panel.safety_banner = Some(SafetyBanner {
                            severity: BannerSeverity::Error,
                            title: "Startup setting failed".to_string(),
                            detail: msg,
                            accent_color: danger,
                        });
                    }
                }
            }
        }
    }

    /// Configures a file-backed preferences store (for tests or explicit paths).
    pub fn set_preferences_store(&mut self, store: FilePreferencesStore) {
        if let Ok(loaded) = store.load() {
            self.preferences = loaded;
        }
        self.preferences_store = Some(store);
    }

    /// Replaces the desktop notification sink (never pops host alerts in tests).
    pub fn set_notifier(&mut self, sink: NotificationSink) {
        self.notifier = Some(sink);
    }

    /// Updates and persists the low-battery alert configuration.
    pub fn set_battery_alert_config(
        &mut self,
        config: BatteryAlertConfig,
    ) -> Result<(), DomainError> {
        config.validate()?;
        self.preferences.battery_alert = config;
        if let Some(store) = &mut self.preferences_store {
            store.save(&self.preferences)?;
        }
        Ok(())
    }

    /// Evaluates current battery telemetry through [`BatteryAlertTracker`] and dispatches alerts.
    pub fn evaluate_battery_alerts(&mut self) -> Vec<BatteryAlertEvent> {
        let cfg = self.preferences.battery_alert;
        let readings: Vec<(String, String, BatteryStatus)> = self
            .devices
            .iter()
            .filter_map(|dev| {
                dev.battery
                    .map(|status| (dev.summary.id.clone(), dev.summary.name.clone(), status))
            })
            .collect();
        let mut emitted = Vec::new();
        for (id, name, status) in readings {
            if let Some(event) = self
                .battery_alert_tracker
                .evaluate(&id, &name, status, &cfg)
            {
                let title = "LibreGHub — Low Battery";
                let body = format!("{} is at {}% battery.", event.device_name, event.percentage);
                let _ = self.emit_notification(title, &body);
                emitted.push(event);
            }
        }
        emitted
    }

    /// Returns current cached battery readings for daemon polling.
    #[must_use]
    pub fn battery_readings(&self) -> Vec<(String, String, BatteryStatus)> {
        self.devices
            .iter()
            .filter_map(|dev| {
                dev.battery
                    .map(|status| (dev.summary.id.clone(), dev.summary.name.clone(), status))
            })
            .collect()
    }

    /// Updates the observed foreground process name and evaluates auto-switch rules.
    pub fn update_foreground_process(&mut self, process_name: Option<&str>) -> bool {
        self.foreground_process = process_name.and_then(|raw| normalize_process_name(raw).ok());
        self.evaluate_auto_switch()
    }

    /// Rescans connected live devices and reconciles selection and auto-switch baselines
    /// without eagerly re-evaluating auto-switch rules against a stale foreground process.
    pub fn rescan_for_hotplug(&mut self) {
        if self.is_mock {
            return;
        }
        let prev_selected = self.selected_device_id.clone();
        self.rescan_live_devices();
        self.reconcile_after_hotplug(prev_selected.as_deref());
    }

    /// Reconciles selection, prunes disconnected baselines, and clears cached rule matches.
    pub fn reconcile_after_hotplug(&mut self, prev_selected: Option<&str>) {
        if let Some(prev_id) = prev_selected {
            if self.devices.iter().any(|d| d.summary.id == prev_id) {
                self.selected_device_id = Some(prev_id.to_string());
            }
        }
        self.pre_switch_baselines.retain(|baseline| {
            self.devices
                .iter()
                .any(|d| d.summary.id == baseline.device_id)
        });
        self.active_matched_rules.clear();
        self.active_auto_rule_id = None;
    }

    /// Synchronizes the active device's current LIGHTSYNC RGB settings across all writable RGB devices.
    ///
    /// Strictly skips read-only devices (0 TX) and non-RGB devices (0 TX), and performs zero flash writes.
    pub fn sync_lighting_all_devices(&mut self) -> LightingSyncReport {
        let theme = self.theme;
        let source = self
            .active_device()
            .and_then(|dev| dev.panel.lighting.first().copied())
            .or_else(|| {
                self.devices
                    .iter()
                    .find_map(|dev| dev.panel.lighting.first().copied())
            });
        let Some(source_cfg) = source else {
            let report = LightingSyncReport::default();
            let summary = "No active LIGHTSYNC RGB settings to sync".to_string();
            self.last_lighting_sync_summary = Some(summary.clone());
            if let Some(dev) = self.active_device_mut() {
                dev.panel.last_lighting_sync_summary = Some(summary.clone());
                if !dev.panel.is_read_only {
                    dev.panel.safety_banner = Some(SafetyBanner {
                        severity: BannerSeverity::Warning,
                        title: "LIGHTSYNC Sync".to_string(),
                        detail: summary,
                        accent_color: theme.colors.warning,
                    });
                }
            }
            return report;
        };

        let mut results = Vec::with_capacity(self.devices.len());
        for dev in &mut self.devices {
            let id = dev.summary.id.clone();
            let name = dev.summary.name.clone();
            if dev.panel.is_read_only || dev.summary.is_read_only {
                results.push(LightingSyncDeviceResult::skipped(
                    id,
                    name,
                    "read-only mode",
                ));
                continue;
            }
            let has_rgb_feature = dev.backend.has_feature(FeatureId::RGB_EFFECTS)
                || dev.backend.has_feature(FeatureId::COLOR_LEDS);
            if !dev.panel.supports_rgb_lighting || !has_rgb_feature {
                results.push(LightingSyncDeviceResult::skipped(
                    id,
                    name,
                    "no RGB lighting support",
                ));
                continue;
            }
            let zone_id = dev.panel.lighting.first().map_or(0, |z| z.zone_id);
            match LightingConfig::new(zone_id, source_cfg.effect, source_cfg.brightness) {
                Ok(target_cfg) => match dev.backend.set_lighting(&target_cfg) {
                    Ok(()) => {
                        dev.panel.apply_synced_lighting(target_cfg);
                        results.push(LightingSyncDeviceResult::synced(id, name));
                    }
                    Err(err) => {
                        results.push(LightingSyncDeviceResult::failed(id, name, err.to_string()));
                    }
                },
                Err(err) => {
                    results.push(LightingSyncDeviceResult::failed(id, name, err.to_string()));
                }
            }
        }

        let report = LightingSyncReport::from_results(results);
        let synced = report.synced_count();
        let skipped = report.skipped_count();
        let failed = report.failed_count();
        let summary = if failed > 0 {
            format!("Synced LIGHTSYNC RGB across {synced} device(s) ({skipped} skipped, {failed} failed)")
        } else if skipped > 0 {
            format!("Synced LIGHTSYNC RGB across {synced} device(s) ({skipped} skipped)")
        } else {
            format!("Synced LIGHTSYNC RGB across {synced} device(s)")
        };
        let (severity, accent_color) = if failed > 0 {
            (BannerSeverity::Error, theme.colors.danger)
        } else if synced == 0 {
            (BannerSeverity::Warning, theme.colors.warning)
        } else {
            (BannerSeverity::Info, theme.colors.success)
        };
        self.last_lighting_sync_summary = Some(summary.clone());
        if let Some(dev) = self.active_device_mut() {
            dev.panel.last_lighting_sync_summary = Some(summary.clone());
            if !dev.panel.is_read_only {
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity,
                    title: "LIGHTSYNC Sync".to_string(),
                    detail: summary,
                    accent_color,
                });
            }
        }
        report
    }

    fn emit_notification(&mut self, title: &str, body: &str) -> Result<(), String> {
        if let Some(sink) = &mut self.notifier {
            return sink(title, body);
        }
        if self.is_mock {
            self.recorded_notifications
                .push((title.to_string(), body.to_string()));
            return Ok(());
        }
        send_desktop_notification(title, body)
    }

    /// Polls live battery status across all battery-capable devices, returning `true` if any changed.
    pub fn refresh_live_batteries(&mut self) -> bool {
        let theme = self.theme;
        let mut changed = false;
        for dev in &mut self.devices {
            if !dev.backend.has_battery_feature() {
                continue;
            }
            if let Ok(status) = dev.backend.read_battery() {
                if dev.battery != Some(status) {
                    dev.battery = Some(status);
                    apply_battery_to_summary(&mut dev.summary, status, &theme);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Evaluates auto-switch rules against `foreground_process`, with dedup, restore, and read-only guards.
    pub fn evaluate_auto_switch(&mut self) -> bool {
        if !self.auto_switch_config.enabled {
            return false;
        }
        let matched: Vec<AppProfileRule> = self
            .foreground_process
            .as_deref()
            .map(|proc_name| {
                self.auto_switch_config
                    .matching_rules_for_process(proc_name)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        if !matched.is_empty() {
            if self.active_matched_rules == matched {
                return false;
            }
            let targeted_ids: Vec<String> = self
                .devices
                .iter()
                .filter(|dev| {
                    !dev.panel.is_read_only
                        && !dev.summary.is_read_only
                        && matched
                            .iter()
                            .any(|rule| rule.device_id == "*" || rule.device_id == dev.summary.id)
                })
                .map(|dev| dev.summary.id.clone())
                .collect();

            if !self.pre_switch_baselines.is_empty() {
                let theme = self.theme;
                if self.auto_switch_config.restore_default_on_exit {
                    for baseline in &self.pre_switch_baselines {
                        if let Some(dev) = self
                            .devices
                            .iter_mut()
                            .find(|d| d.summary.id == baseline.device_id)
                        {
                            if !dev.panel.is_read_only && !dev.summary.is_read_only {
                                restore_device_baseline(dev, baseline, &theme);
                            }
                        }
                    }
                }
                self.pre_switch_baselines
                    .retain(|baseline| targeted_ids.contains(&baseline.device_id));
            }

            self.capture_missing_baselines(&targeted_ids);

            let theme = self.theme;
            for rule in &matched {
                for dev in &mut self.devices {
                    if rule.device_id != "*" && dev.summary.id != rule.device_id {
                        continue;
                    }
                    if dev.panel.is_read_only || dev.summary.is_read_only {
                        continue;
                    }
                    apply_rule_to_device(dev, rule, &theme);
                }
            }
            self.active_auto_rule_id = matched.first().map(|rule| rule.id.clone());
            self.active_matched_rules = matched;
            return true;
        }

        let had_active = self.active_auto_rule_id.take().is_some()
            || !self.active_matched_rules.is_empty()
            || !self.pre_switch_baselines.is_empty();
        self.active_matched_rules.clear();
        if had_active {
            if self.auto_switch_config.restore_default_on_exit {
                self.restore_all_baselines();
            } else {
                self.pre_switch_baselines.clear();
            }
            return true;
        }
        false
    }

    fn persist_auto_switch_config(&mut self) {
        let danger = self.theme.colors.danger;
        if let Err(err) = self.auto_switch_store.save_config(&self.auto_switch_config) {
            if let Some(dev) = self.active_device_mut() {
                if !dev.panel.is_read_only {
                    dev.panel.safety_banner = Some(SafetyBanner {
                        severity: BannerSeverity::Error,
                        title: "Auto-switch save failed".to_string(),
                        detail: err.to_string(),
                        accent_color: danger,
                    });
                }
            }
        }
    }

    fn capture_missing_baselines(&mut self, targeted_ids: &[String]) {
        for dev in &self.devices {
            if !targeted_ids.iter().any(|id| id == &dev.summary.id) {
                continue;
            }
            if dev.panel.is_read_only || dev.summary.is_read_only {
                continue;
            }
            if self
                .pre_switch_baselines
                .iter()
                .any(|b| b.device_id == dev.summary.id)
            {
                continue;
            }
            self.pre_switch_baselines.push(AutoSwitchBaseline {
                device_id: dev.summary.id.clone(),
                slot: Some(dev.panel.active_slot),
                dpi: dev.panel.dpi.clone(),
                polling_rate: dev.panel.polling_rate,
                lighting: dev.panel.lighting.clone(),
            });
        }
    }

    fn restore_all_baselines(&mut self) {
        let baselines = std::mem::take(&mut self.pre_switch_baselines);
        let theme = self.theme;
        for baseline in baselines {
            let Some(dev) = self
                .devices
                .iter_mut()
                .find(|d| d.summary.id == baseline.device_id)
            else {
                continue;
            };
            if dev.panel.is_read_only || dev.summary.is_read_only {
                continue;
            }
            restore_device_baseline(dev, &baseline, &theme);
        }
    }

    /// Returns recorded HID++ requests for a mock-backed device, if available.
    #[must_use]
    pub fn mock_recorded_requests(&self, device_id: &str) -> Option<&[hidpp::HidppPacket]> {
        self.devices
            .iter()
            .find(|d| d.summary.id == device_id)
            .and_then(|d| d.backend.recorded_mock_requests())
    }

    /// Clears recorded HID++ requests for a mock-backed device.
    pub fn clear_mock_recorded_requests(&mut self, device_id: &str) {
        if let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) {
            dev.backend.clear_mock_requests();
        }
    }

    /// Enumerates real USB HID++ 2.0 devices via [`NativeHidTransport`], failing closed read-only on errors.
    pub fn rescan_live_devices(&mut self) {
        self.devices.clear();
        let Ok(collections) = NativeHidTransport::enumerate_interfaces() else {
            self.selected_device_id = None;
            return;
        };

        for collection in collections {
            let Ok(indices) = NativeHidTransport::probe_device_indices(&collection) else {
                continue;
            };
            for (dev_idx, _proto) in indices {
                let Ok(transport) = NativeHidTransport::open(&collection, dev_idx) else {
                    continue;
                };
                let session = DeviceSession::new(transport);
                let managed = build_managed_device_from_session(
                    session,
                    &self.devices,
                    self.backup_store.as_ref(),
                    &self.custom_per_key_themes,
                    &self.theme,
                    |s| DeviceBackend::Live(Box::new(s)),
                );
                self.devices.push(managed);
            }
        }
        self.selected_device_id = self.devices.first().map(|d| d.summary.id.clone());
    }

    /// Returns the currently selected managed device, if any.
    #[must_use]
    pub fn active_device(&self) -> Option<&ManagedDevice> {
        let id = self.selected_device_id.as_deref()?;
        self.devices.iter().find(|d| d.summary.id == id)
    }

    /// Returns mutable access to the currently selected managed device.
    pub fn active_device_mut(&mut self) -> Option<&mut ManagedDevice> {
        let id = self.selected_device_id.clone()?;
        self.devices.iter_mut().find(|d| d.summary.id == id)
    }

    /// Returns `true` when any connected device is in fail-closed read-only safety lock.
    #[must_use]
    pub fn has_any_read_only(&self) -> bool {
        self.devices
            .iter()
            .any(|d| d.panel.is_read_only || d.summary.is_read_only)
    }

    /// Builds an [`AppViewState`] snapshot of the current controller state.
    #[must_use]
    pub fn app_view_state(&self) -> AppViewState {
        let devices = self.devices.iter().map(|d| d.summary.clone()).collect();
        let active_panel = self
            .active_device()
            .map(|d| d.panel.clone())
            .unwrap_or_default();
        AppViewState {
            theme: self.theme,
            devices,
            selected_device_id: self.selected_device_id.clone(),
            active_panel,
            battery_alert: self.preferences.battery_alert,
            last_lighting_sync_summary: self.last_lighting_sync_summary.clone(),
            update_status: self.update_status.clone(),
        }
    }

    /// Replaces the manual update checker implementation (used by tests).
    pub fn set_update_checker(&mut self, checker: Box<dyn UpdateChecker>) {
        self.update_checker = checker;
    }

    /// Performs a single explicit opt-in update check without touching HID or overwriting read-only banners.
    pub fn check_for_updates(&mut self) -> UpdateStatus {
        let current = current_package_version();
        let status = self.update_checker.check_latest(&current);
        self.update_status = Some(status.clone());
        status
    }

    /// Builds a [`TrayPopoverView`] covering every connected device.
    #[must_use]
    pub fn tray_popover_view(&self, memory_mb: Option<f32>) -> TrayPopoverView {
        let app_state = self.app_view_state();
        let panels: Vec<(&str, &ControlPanelState)> = self
            .devices
            .iter()
            .map(|d| (d.summary.id.as_str(), &d.panel))
            .collect();
        TrayPopoverView::from_app_state_with_panels(&app_state, &panels, memory_mb)
    }

    /// Forces the currently selected device into fail-closed read-only safety mode.
    pub fn lock_active_read_only(&mut self, reason: impl Into<String>) {
        let reason = reason.into();
        let theme = self.theme;
        if let Some(dev) = self.active_device_mut() {
            dev.panel.set_read_only(reason.clone(), &theme);
            dev.summary.is_read_only = true;
            dev.summary.metric_label = "Read-only".to_string();
            dev.summary.status_color = theme.colors.read_only;
            dev.protocol_guard_label = format_fail_closed_guard(&reason);
            dev.parity
                .profile_bar
                .set_flash_read_only(true, Some(reason));
        }
    }

    /// Returns the cached viewport geometry and dynamic scroll bounds from the last main render.
    #[must_use]
    pub fn scroll_bounds(&self) -> ScrollBounds {
        self.scroll_bounds.get()
    }

    /// Updates cached viewport geometry and dynamic scroll bounds after rendering.
    pub fn set_scroll_bounds(&self, bounds: ScrollBounds) {
        self.scroll_bounds.set(bounds);
    }

    fn clear_per_key_paint_mode(&mut self) {
        for dev in &mut self.devices {
            dev.panel.per_key_paint_mode = false;
        }
    }

    /// Selects a device by ID and resets controls pane scrolling.
    pub fn select_device(&mut self, device_id: &str) {
        if let Some(pos) = self.devices.iter().position(|d| d.summary.id == device_id) {
            let changed = self.selected_device_id.as_deref() != Some(device_id);
            let kind = self.devices[pos].summary.kind;
            self.selected_device_id = Some(device_id.to_string());
            self.hero_device_index = pos;
            self.controls_scroll_y = 0.0;
            if changed {
                self.clear_per_key_paint_mode();
            }
            if self.route.is_device_studio() {
                self.route = Route::device_studio_for(device_id.to_string(), kind);
            }
        }
    }

    /// Navigates to a top-level shell route and resets scroll position.
    pub fn navigate(&mut self, route: Route) {
        let keep_paint = matches!(
            (&self.route, &route),
            (
                Route::DeviceStudio {
                    device_id: cur_id,
                    tab: StudioTab::KeyboardLighting,
                },
                Route::DeviceStudio {
                    device_id: next_id,
                    tab: StudioTab::KeyboardLighting,
                },
            ) if cur_id == next_id
        );
        if !keep_paint {
            self.clear_per_key_paint_mode();
        }
        if let Route::DeviceStudio { device_id, .. } = &route {
            if let Some(pos) = self.devices.iter().position(|d| d.summary.id == *device_id) {
                self.selected_device_id = Some(device_id.clone());
                self.hero_device_index = pos;
            }
        }
        self.route = route;
        self.controls_scroll_y = 0.0;
        self.active_drag = None;
    }

    /// Opens the global Quick Find overlay indexed over current devices and supported tabs.
    pub fn open_quick_find(&mut self) {
        let entries: Vec<(&DeviceSummaryView, Option<&ControlPanelState>)> = self
            .devices
            .iter()
            .map(|d| (&d.summary, Some(&d.panel)))
            .collect();
        self.quick_find = Some(QuickFindState::build_index(&entries));
    }

    /// Closes the global Quick Find overlay.
    pub fn close_quick_find(&mut self) {
        self.quick_find = None;
    }

    /// Executes the Quick Find item at `visible_index` inside the current filtered list.
    pub fn execute_quick_find_at(&mut self, visible_index: usize) {
        let target = self.quick_find.as_ref().and_then(|qf| {
            qf.filtered_items()
                .get(visible_index)
                .map(|i| i.target.clone())
        });
        self.quick_find = None;
        if let Some(target) = target {
            self.apply_quick_find_target(target);
        }
    }

    fn apply_quick_find_target(&mut self, target: QuickFindTarget) {
        match target {
            QuickFindTarget::OpenRoute(route) => self.navigate(route),
            QuickFindTarget::OpenImportModal => self.open_import_modal(),
            QuickFindTarget::SyncAllLighting => {
                let _ = self.sync_lighting_all_devices();
            }
            QuickFindTarget::ToggleAutoSwitch => {
                self.set_auto_switch_enabled(!self.auto_switch_config.enabled);
            }
            QuickFindTarget::ExpandAdvancedSensor(device_id) => {
                self.advanced_sensor_expanded = true;
                self.navigate(Route::DeviceStudio {
                    device_id,
                    tab: StudioTab::MouseSensitivity,
                });
            }
        }
    }

    /// Runs the Hero showcase card's secondary quick action (cycle DPI / toggle lights / cycle EQ).
    pub fn run_hero_quick_action(&mut self, device_id: &str) {
        let theme = self.theme;
        let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) else {
            return;
        };
        if dev.panel.is_read_only {
            return;
        }
        match dev.summary.kind {
            DeviceKind::Mouse => {
                if let Some(dpi) = &dev.panel.dpi {
                    let count = dpi.stages.len();
                    if count > 1 {
                        let cur_pos = dpi
                            .stages
                            .iter()
                            .position(|s| s.index == dpi.active_stage)
                            .unwrap_or(0);
                        let next_idx = dpi.stages[(cur_pos + 1) % count].index;
                        if dev.panel.set_active_dpi_stage(next_idx).is_ok() {
                            sync_dpi_stage_live(dev, next_idx, &theme);
                        }
                    }
                }
            }
            DeviceKind::Keyboard => {
                if dev
                    .panel
                    .toggle_rgb(RgbColor::new(127, 212, 255), 75)
                    .is_ok()
                {
                    sync_lighting_live(dev, &theme);
                }
            }
            DeviceKind::Headset if dev.panel.supports_headset_eq => {
                let order = [
                    HeadsetEqPreset::Flat,
                    HeadsetEqPreset::BassBoost,
                    HeadsetEqPreset::FpsFootsteps,
                    HeadsetEqPreset::VoiceClarity,
                ];
                let next = match dev.panel.headset_eq_preset {
                    Some(cur) => {
                        let idx = order.iter().position(|p| *p == cur).unwrap_or(0);
                        order[(idx + 1) % order.len()]
                    }
                    None => HeadsetEqPreset::FpsFootsteps,
                };
                if dev.panel.apply_headset_eq_preset(next).is_ok() {
                    if dev.backend.has_feature(FeatureId::EQUALIZER) {
                        if let Some(eq) = dev.panel.headset_eq.clone() {
                            match dev.backend.set_equalizer(&eq) {
                                Ok(()) => {
                                    if !dev.panel.is_read_only {
                                        dev.panel.safety_banner = None;
                                    }
                                    dev.panel.sync_committed_snapshot();
                                }
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "Headset EQ update failed".to_string(),
                                        detail: err.to_string(),
                                        accent_color: theme.colors.danger,
                                    });
                                }
                            }
                        }
                    } else {
                        dev.panel.sync_committed_snapshot();
                    }
                }
            }
            DeviceKind::Headset => {}
        }
    }

    /// Collects a strictly read-only anonymized bug report and writes it atomically to `path`.
    pub fn export_bug_report_to(&self, path: &Path) -> Result<PathBuf, DomainError> {
        let secrets = host_redaction_secrets();
        let extra_secrets: Vec<&str> = secrets.iter().map(String::as_str).collect();
        let report = if self.is_mock {
            collect_mock_bug_report(&extra_secrets)
        } else {
            collect_live_bug_report(&extra_secrets)
        };
        let markdown = format_bug_report_markdown(&report);
        write_bug_report_atomic(path, &markdown)?;
        Ok(path.to_path_buf())
    }

    /// Exports an anonymized diagnostics report into `diagnostics_export_dir` and updates toast or error banner.
    pub fn export_bug_report(&mut self) -> Result<PathBuf, DomainError> {
        let filename = format!("libreghub-bug-report-{}.md", now_epoch_secs());
        let path = self.diagnostics_export_dir.join(&filename);
        let result = (|| -> Result<PathBuf, DomainError> {
            if self
                .diagnostics_export_dir
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err(DomainError::Validation(
                    "bug report output path must not contain '..' traversal".into(),
                ));
            }
            std::fs::create_dir_all(&self.diagnostics_export_dir).map_err(|err| {
                DomainError::Storage(format!("create diagnostics directory failed: {err}"))
            })?;
            self.export_bug_report_to(&path)
        })();
        match result {
            Ok(written) => {
                self.shell_error_banner = None;
                self.saved_toast = Some(format!("Diagnostics report saved: {filename}"));
                self.toast_ticks_remaining = 45;
                Ok(written)
            }
            Err(err) => {
                let banner = SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Diagnostics export failed".to_string(),
                    detail: err.to_string(),
                    accent_color: self.theme.colors.danger,
                };
                self.saved_toast = None;
                self.toast_ticks_remaining = 0;
                if let Some(dev) = self.active_device_mut() {
                    if !dev.panel.is_read_only {
                        dev.panel.safety_banner = Some(banner);
                    } else {
                        self.shell_error_banner = Some(banner);
                    }
                } else {
                    self.shell_error_banner = Some(banner);
                }
                Err(err)
            }
        }
    }

    /// Opens the G HUB `settings.db` import modal, loading the default path if present.
    pub fn open_import_modal(&mut self) {
        self.import_scroll_offset = 0;
        let ro = self.has_any_read_only();
        let ro_reason = self
            .devices
            .iter()
            .find_map(|d| d.panel.read_only_reason.clone());
        if self.is_mock {
            let full = build_mock_full_import_report(&self.default_import_path);
            self.expanded_import_modal = Some(ui::ExpandedImportModalState::from_full_report(
                &full,
                ro,
                ro_reason.clone(),
            ));
            self.import_modal = Some(ImportModalState::from_report(
                &full.report,
                &self.theme,
                ro,
                ro_reason,
            ));
            self.import_report = Some(full.report.clone());
            self.full_import_report = Some(full);
            return;
        }
        if let Some(path) = default_ghub_settings_db_path() {
            if path.is_file() {
                self.load_import_path(&path);
                return;
            }
            self.default_import_path = path.display().to_string();
        }
        self.import_report = None;
        self.import_modal = Some(ImportModalState::no_file_found(
            self.default_import_path.clone(),
            ro,
            ro_reason,
        ));
    }

    /// Parses a G HUB `settings.db` (or JSON export) strictly read-only into the Import modal.
    pub fn load_import_path(&mut self, path: &std::path::Path) {
        let ro = self.has_any_read_only();
        let ro_reason = self
            .devices
            .iter()
            .find_map(|d| d.panel.read_only_reason.clone());
        match self.load_expanded_import_path(path) {
            Ok(full) => {
                self.import_modal = Some(ImportModalState::from_report(
                    &full.report,
                    &self.theme,
                    ro,
                    ro_reason,
                ));
                self.import_report = Some(full.report);
            }
            Err(err) => {
                self.import_report = None;
                self.import_modal = Some(ImportModalState::from_error(
                    &err,
                    &self.theme,
                    ro,
                    ro_reason,
                ));
            }
        }
    }

    /// Executes selected imports after saving pre-import backups for every affected onboard slot.
    pub fn execute_import(&mut self) {
        let indices = match self.import_modal.as_mut() {
            Some(modal) if matches!(modal.phase, ImportModalPhase::Complete { .. }) => {
                self.import_modal = None;
                return;
            }
            Some(modal) => match modal.begin_import() {
                Ok(idxs) => idxs,
                Err(_) => return,
            },
            None => return,
        };

        let Some(report) = self.import_report.clone() else {
            return;
        };

        let ts = now_epoch_secs();
        let mut last_backup = format!("import-ts-{ts}.json");

        for &idx in &indices {
            let Some(imported) = report.profiles.get(idx) else {
                continue;
            };
            let existing = self
                .devices
                .iter_mut()
                .find(|d| d.summary.id == imported.device_id);
            let backup_profile = if let Some(dev) = existing {
                if let Ok((raw, prev)) = dev.backend.read_onboard_profile(imported.profile.slot) {
                    ProfileBackup {
                        device_id: dev.summary.id.clone(),
                        slot: imported.profile.slot,
                        captured_at_epoch_secs: ts,
                        profile: prev,
                        raw_payload_hex: onboard_profiles::to_lower_hex(&raw),
                    }
                } else {
                    ProfileBackup {
                        device_id: imported.device_id.clone(),
                        slot: imported.profile.slot,
                        captured_at_epoch_secs: ts,
                        profile: imported.profile.clone(),
                        raw_payload_hex: String::new(),
                    }
                }
            } else {
                ProfileBackup {
                    device_id: imported.device_id.clone(),
                    slot: imported.profile.slot,
                    captured_at_epoch_secs: ts,
                    profile: imported.profile.clone(),
                    raw_payload_hex: String::new(),
                }
            };
            if let Err(err) = self.backup_store.save_backup(&backup_profile) {
                if let Some(modal) = self.import_modal.as_mut() {
                    modal.fail_import(&err, &self.theme);
                }
                return;
            }
            last_backup = format!("slot-{}-ts-{ts}.json", imported.profile.slot);
        }

        let mut applied = 0usize;
        for &idx in &indices {
            let Some(imported) = report.profiles.get(idx) else {
                continue;
            };
            if let Some(dev) = self
                .devices
                .iter_mut()
                .find(|d| d.summary.id == imported.device_id)
            {
                if let Some(slot) = dev
                    .panel
                    .slots
                    .iter_mut()
                    .find(|s| s.slot == imported.profile.slot)
                {
                    *slot = imported.profile.clone();
                } else {
                    dev.panel.slots.push(imported.profile.clone());
                }
                let _ = dev.panel.select_slot(imported.profile.slot);
                dev.panel.last_backup_label = Some(last_backup.clone());
                applied += 1;
            }
        }
        if let Some(modal) = self.import_modal.as_mut() {
            modal.complete_import(applied.max(indices.len()), last_backup);
        }
    }

    /// Commits pending edits for the active device, enforcing pre-write backup before any write frame.
    pub fn commit_active_onboard(&mut self) {
        let _ = self.commit_active_onboard_checked();
    }

    pub(crate) fn commit_active_onboard_checked(&mut self) -> Result<(), DomainError> {
        let theme = self.theme;
        let ts = now_epoch_secs();
        let Some(selected_id) = self.selected_device_id.as_deref() else {
            return Err(DomainError::Validation(
                "no active device selected".to_string(),
            ));
        };
        let Some(dev) = self
            .devices
            .iter_mut()
            .find(|d| d.summary.id == selected_id)
        else {
            return Err(DomainError::Validation(
                "active device not found".to_string(),
            ));
        };
        let Some(profile) = dev.panel.active_profile().cloned() else {
            return Err(DomainError::UnsupportedFeature(
                "device has no active onboard profile slot".to_string(),
            ));
        };
        let prev_profile = dev.panel.committed_active_profile().cloned();
        if let Err(err) = dev.panel.begin_write() {
            if !dev.panel.is_read_only {
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Onboard sync failed".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
            }
            return Err(err);
        }

        let dpi_changed = match prev_profile.as_ref() {
            Some(p) => p.dpi != profile.dpi,
            None => true,
        };
        let rate_changed = match prev_profile.as_ref() {
            Some(p) => p.polling_rate != profile.polling_rate,
            None => true,
        };
        let lighting_changed = match prev_profile.as_ref() {
            Some(p) => p.lighting != profile.lighting,
            None => true,
        };
        let pending_lod = dev.panel.lod;
        let has_ext_dpi = dev.backend.has_feature(FeatureId::EXTENDED_ADJUSTABLE_DPI);

        let onboard_desc = if dev.backend.has_feature(FeatureId::ONBOARD_PROFILES) {
            dev.backend.read_onboard_description().ok()
        } else {
            None
        };
        let writable_onboard = onboard_desc
            .as_ref()
            .is_some_and(OnboardProfilesDescription::is_writable_format);
        let has_dpi = dev.backend.has_feature(FeatureId::EXTENDED_ADJUSTABLE_DPI)
            || dev.backend.has_feature(FeatureId::ADJUSTABLE_DPI);
        let has_rate = dev.backend.has_feature(FeatureId::EXTENDED_REPORT_RATE)
            || dev.backend.has_feature(FeatureId::REPORT_RATE);
        let has_lighting = dev.backend.has_feature(FeatureId::RGB_EFFECTS)
            || dev.backend.has_feature(FeatureId::COLOR_LEDS);

        if writable_onboard {
            let dev_id = dev.summary.id.clone();
            let write_result = {
                let mut scoped =
                    DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &dev_id);
                dev.backend.write_onboard_profile(&profile, &mut scoped, ts)
            };
            match write_result {
                Ok(mut backup) => {
                    backup.device_id = dev_id.clone();
                    let label = format!(
                        "slot-{}-ts-{}.json",
                        backup.slot, backup.captured_at_epoch_secs
                    );
                    dev.panel.last_backup_label = Some(label.clone());

                    match dev.backend.get_onboard_mode() {
                        Ok(OnboardMode::Host) => {
                            if has_dpi && dpi_changed {
                                if let Some(stage) =
                                    profile.dpi.as_ref().and_then(DpiConfig::current)
                                {
                                    let res = if has_ext_dpi && dev.panel.supports_lod {
                                        dev.backend.set_dpi_with_lod(stage, pending_lod)
                                    } else {
                                        dev.backend.set_dpi(stage)
                                    };
                                    if let Err(err) = res {
                                        dev.panel.fail_write(&err, &theme);
                                        return Err(err);
                                    }
                                }
                            }
                            if has_rate && rate_changed {
                                if let Some(rate) = profile.polling_rate {
                                    if !rate.is_high_speed() {
                                        if let Err(err) = dev.backend.set_polling_rate(rate) {
                                            dev.panel.fail_write(&err, &theme);
                                            return Err(err);
                                        }
                                    }
                                }
                            }
                        }
                        Ok(OnboardMode::Onboard) => {
                            let target_sector = onboard_desc
                                .as_ref()
                                .and_then(|d| d.validate_profile_sector(profile.slot).ok());
                            let active_sector = dev.backend.get_current_profile_sector().ok();
                            if let Some(sector) = target_sector {
                                if active_sector == Some(sector) {
                                    if let Err(err) = dev.backend.set_current_profile_sector(sector)
                                    {
                                        dev.panel.fail_write(&err, &theme);
                                        return Err(err);
                                    }
                                    if let Some(dpi) = &profile.dpi {
                                        match dev.backend.set_current_dpi_index(dpi.active_stage) {
                                            Ok(()) | Err(DomainError::UnsupportedFeature(_)) => {}
                                            Err(err) => {
                                                dev.panel.fail_write(&err, &theme);
                                                return Err(err);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Err(_) => {}
                    }

                    if has_lighting && lighting_changed && !profile.lighting.is_empty() {
                        for cfg in &profile.lighting {
                            if let Err(err) = dev.backend.set_lighting(cfg) {
                                dev.panel.fail_write(&err, &theme);
                                return Err(err);
                            }
                        }
                    }

                    dev.panel.complete_write(label);
                    let dev_id = dev.summary.id.clone();
                    let short_name = dev
                        .summary
                        .name
                        .strip_prefix("Logitech ")
                        .unwrap_or(&dev.summary.name)
                        .to_string();
                    let profile_count = onboard_desc.as_ref().map_or(5, |d| d.profile_count);
                    if let Ok(list) = self.backup_store.list_backups(&dev_id) {
                        dev.panel
                            .set_backup_entries(filter_profile_backups(list, profile_count));
                    }
                    self.saved_toast = Some(format!("Saved to {short_name} · Backup created"));
                    self.toast_ticks_remaining = 45;
                    return Ok(());
                }
                Err(err) => {
                    dev.panel.fail_write(&err, &theme);
                    return Err(err);
                }
            }
        }

        let raw_payload_hex = if dev.backend.has_feature(FeatureId::ONBOARD_PROFILES) {
            dev.backend
                .read_onboard_profile(profile.slot)
                .ok()
                .map(|(raw, _)| onboard_profiles::to_lower_hex(&raw))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let backup = ProfileBackup {
            device_id: dev.summary.id.clone(),
            slot: profile.slot,
            captured_at_epoch_secs: ts,
            profile: prev_profile.clone().unwrap_or_else(|| profile.clone()),
            raw_payload_hex,
        };
        if let Err(err) = self.backup_store.save_backup(&backup) {
            dev.panel.fail_write(&err, &theme);
            return Err(err);
        }
        let label = format!("slot-{}-ts-{ts}.json", backup.slot);
        dev.panel.last_backup_label = Some(label.clone());

        if has_dpi && dpi_changed {
            if let Some(stage) = profile.dpi.as_ref().and_then(DpiConfig::current) {
                let res = if has_ext_dpi && dev.panel.supports_lod {
                    dev.backend.set_dpi_with_lod(stage, pending_lod)
                } else {
                    dev.backend.set_dpi(stage)
                };
                if let Err(err) = res {
                    dev.panel.fail_write(&err, &theme);
                    return Err(err);
                }
            }
        }

        if has_rate && rate_changed {
            if let Some(rate) = profile.polling_rate {
                if let Err(err) = dev.backend.set_polling_rate(rate) {
                    dev.panel.fail_write(&err, &theme);
                    return Err(err);
                }
            }
        }

        if has_lighting && lighting_changed && !profile.lighting.is_empty() {
            for cfg in &profile.lighting {
                if let Err(err) = dev.backend.set_lighting(cfg) {
                    dev.panel.fail_write(&err, &theme);
                    return Err(err);
                }
            }
        }

        if dev.backend.has_feature(FeatureId::REPROG_CONTROLS_V4) {
            for mapping in &profile.button_mappings {
                let changed = match prev_profile.as_ref() {
                    Some(p) => !p.button_mappings.contains(mapping),
                    None => true,
                };
                if changed {
                    if let Err(err) = dev.backend.set_button_mapping(mapping) {
                        let surfaced = match (&onboard_desc, &err) {
                            (Some(desc), DomainError::UnsupportedFeature(_))
                                if !desc.is_writable_format() =>
                            {
                                DomainError::UnsupportedFeature(format!(
                                    "onboard profile format {} is read-only; this binding requires diversion or a writable 0x8100 format",
                                    desc.profile_format_id
                                ))
                            }
                            _ => err,
                        };
                        dev.panel.fail_write(&surfaced, &theme);
                        return Err(surfaced);
                    }
                }
            }
        }

        dev.panel.complete_write(label);
        let dev_id = dev.summary.id.clone();
        let short_name = dev
            .summary
            .name
            .strip_prefix("Logitech ")
            .unwrap_or(&dev.summary.name)
            .to_string();
        let profile_count = onboard_desc.as_ref().map_or(5, |d| d.profile_count);
        if let Ok(list) = self.backup_store.list_backups(&dev_id) {
            dev.panel
                .set_backup_entries(filter_profile_backups(list, profile_count));
        }
        self.saved_toast = Some(format!("Saved to {short_name} · Backup created"));
        self.toast_ticks_remaining = 45;
        Ok(())
    }

    /// Restores the latest validated backup for the active device via `write_onboard_profile`.
    ///
    /// Always checks read-only state first (0 TX), validates device/slot matching via
    /// [`validate_backup_for_restore`], and takes a pre-restore safety backup before flashing.
    pub fn restore_latest_backup(&mut self) {
        let theme = self.theme;
        let ts = now_epoch_secs();
        let Some(selected_id) = self.selected_device_id.clone() else {
            return;
        };
        let backups = match self.backup_store.list_backups(&selected_id) {
            Ok(list) => list,
            Err(err) => {
                if let Some(dev) = self.active_device_mut() {
                    dev.panel.backup_history.status_message =
                        Some(format!("Restore failed: {err}"));
                }
                return;
            }
        };
        let Some(dev) = self
            .devices
            .iter_mut()
            .find(|d| d.summary.id == selected_id)
        else {
            return;
        };
        if dev.panel.is_read_only || !dev.panel.backup_history.can_restore {
            return;
        }
        let profile_count = device_profile_count(&mut dev.backend);
        let Some(latest) = backups
            .iter()
            .filter(|b| b.slot < profile_count)
            .max_by_key(|b| b.captured_at_epoch_secs)
        else {
            dev.panel.backup_history.status_message = Some("No backups available".to_string());
            return;
        };
        let validated_profile = match validate_backup_for_restore(latest, &selected_id) {
            Ok(p) => p,
            Err(err) => {
                dev.panel.backup_history.status_message = Some(err.to_string());
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Backup restore rejected".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
                return;
            }
        };
        let write_result = {
            let mut scoped =
                DeviceIdScopedBackupStore::new(self.backup_store.as_mut(), &selected_id);
            dev.backend
                .write_onboard_profile(&validated_profile, &mut scoped, ts)
        };
        match write_result {
            Ok(mut safety_backup) => {
                safety_backup.device_id = selected_id.clone();
                if let Some(slot) = dev
                    .panel
                    .slots
                    .iter_mut()
                    .find(|s| s.slot == validated_profile.slot)
                {
                    *slot = validated_profile.clone();
                } else {
                    dev.panel.slots.push(validated_profile.clone());
                }
                let _ = dev.panel.select_slot(validated_profile.slot);
                dev.panel.sync_committed_snapshot();
                let label = format!(
                    "slot-{}-ts-{}.json",
                    safety_backup.slot, safety_backup.captured_at_epoch_secs
                );
                dev.panel.last_backup_label = Some(label);
                if let Ok(updated_list) = self.backup_store.list_backups(&selected_id) {
                    dev.panel
                        .set_backup_entries(filter_profile_backups(updated_list, profile_count));
                }
                dev.panel.backup_history.status_message = Some(format!(
                    "Restored slot {} (pre-restore backup saved)",
                    validated_profile.slot + 1
                ));
                if !dev.panel.is_read_only {
                    dev.panel.safety_banner = None;
                }
            }
            Err(err) => {
                dev.panel.backup_history.status_message = Some(format!("Restore failed: {err}"));
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Backup restore failed".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
            }
        }
    }

    /// Exports the currently selected device's active onboard profile as a portable JSON file.
    pub fn export_active_profile_to(&mut self, path: &Path) -> Result<(), DomainError> {
        let theme = self.theme;
        let Some(dev) = self.active_device_mut() else {
            return Err(DomainError::Validation("no device selected".into()));
        };
        let Some(profile) = dev.panel.active_profile().cloned() else {
            return Err(DomainError::UnsupportedFeature(
                "active device has no onboard profile to export".into(),
            ));
        };
        if let Err(err) = export_profile_to_file(path, &dev.summary.id, &profile) {
            dev.panel.backup_history.status_message = Some(format!("Export failed: {err}"));
            if !dev.panel.is_read_only {
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Profile export failed".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
            }
            return Err(err);
        }
        let file_label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("profile.json");
        dev.panel.backup_history.status_message = Some(format!("Exported {file_label}"));
        if !dev.panel.is_read_only {
            dev.panel.safety_banner = Some(SafetyBanner {
                severity: BannerSeverity::Info,
                title: "Profile exported".to_string(),
                detail: path.display().to_string(),
                accent_color: theme.colors.accent,
            });
        }
        Ok(())
    }

    /// Imports a portable JSON profile envelope (or backup JSON) into the active device as dirty edits.
    ///
    /// Never writes flash directly and fails closed with zero TX on read-only devices.
    pub fn import_profile_json_from(&mut self, path: &Path) -> Result<(), DomainError> {
        let theme = self.theme;
        let Some(dev) = self.active_device_mut() else {
            return Err(DomainError::Validation("no device selected".into()));
        };
        if dev.panel.is_read_only {
            return Err(DomainError::ReadOnlyMode {
                reason: dev
                    .panel
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "device is locked in read-only mode".into()),
            });
        }
        let (device_id, profile) = match import_profile_from_file(path) {
            Ok(parsed) => parsed,
            Err(err) => {
                dev.panel.backup_history.status_message = Some(format!("Import failed: {err}"));
                dev.panel.safety_banner = Some(SafetyBanner {
                    severity: BannerSeverity::Error,
                    title: "Profile import failed".to_string(),
                    detail: err.to_string(),
                    accent_color: theme.colors.danger,
                });
                return Err(err);
            }
        };
        if device_id != dev.summary.id {
            let err = DomainError::Validation(format!(
                "profile targets device '{device_id}', expected '{}'",
                dev.summary.id
            ));
            dev.panel.backup_history.status_message = Some(err.to_string());
            dev.panel.safety_banner = Some(SafetyBanner {
                severity: BannerSeverity::Error,
                title: "Profile import rejected".to_string(),
                detail: err.to_string(),
                accent_color: theme.colors.danger,
            });
            return Err(err);
        }
        let target_slot = profile.slot;
        if let Some(slot) = dev.panel.slots.iter_mut().find(|s| s.slot == target_slot) {
            *slot = profile;
        } else {
            dev.panel.slots.push(profile);
        }
        dev.panel.select_slot(target_slot)?;
        dev.panel.backup_history.status_message = Some(format!(
            "Staged import for slot {} (click Backup & Write)",
            target_slot + 1
        ));
        dev.panel.safety_banner = None;
        Ok(())
    }

    /// Handles a resolved [`HitTarget`] from pointer input.
    fn apply_hit_target(&mut self, target: HitTarget) -> ShellAction {
        match target {
            HitTarget::NoOp => ShellAction::None,
            HitTarget::OpenImportModal => {
                self.open_import_modal();
                ShellAction::Redraw
            }
            HitTarget::ToggleSidebar => {
                self.rail_expanded = !self.rail_expanded;
                ShellAction::Redraw
            }
            HitTarget::Navigate(route) => {
                self.navigate(route);
                ShellAction::Redraw
            }
            HitTarget::SelectHeroDevice(idx) => {
                if !self.devices.is_empty() {
                    self.hero_device_index = idx.min(self.devices.len() - 1);
                }
                ShellAction::Redraw
            }
            HitTarget::HeroQuickAction(id) => {
                self.run_hero_quick_action(&id);
                ShellAction::Redraw
            }
            HitTarget::SelectStudioTab(tab) => {
                if !matches!(tab, StudioTab::KeyboardLighting) {
                    self.clear_per_key_paint_mode();
                }
                if let Route::DeviceStudio { device_id, .. } = self.route.clone() {
                    self.route = Route::DeviceStudio { device_id, tab };
                    self.controls_scroll_y = 0.0;
                }
                ShellAction::Redraw
            }
            HitTarget::ToggleAdvancedSensor => {
                self.advanced_sensor_expanded = !self.advanced_sensor_expanded;
                ShellAction::Redraw
            }
            HitTarget::SelectActionCategory(cat) => {
                self.selected_action_category = cat;
                ShellAction::Redraw
            }
            HitTarget::OpenQuickFind => {
                if self.quick_find.is_none() {
                    self.open_quick_find();
                }
                ShellAction::Redraw
            }
            HitTarget::CloseQuickFind => {
                self.close_quick_find();
                ShellAction::Redraw
            }
            HitTarget::ExecuteQuickFindHit(idx) => {
                self.execute_quick_find_at(idx);
                ShellAction::Redraw
            }
            HitTarget::ToggleHardwareDiagnostics => {
                self.diagnostics_expanded = !self.diagnostics_expanded;
                ShellAction::Redraw
            }
            HitTarget::ExportBugReport => {
                let _ = self.export_bug_report();
                ShellAction::Redraw
            }
            HitTarget::MinimizeToTray => ShellAction::HideMain,
            HitTarget::SelectDevice(id) => {
                self.select_device(&id);
                ShellAction::Redraw
            }
            HitTarget::SelectSlot(slot) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev.panel.select_slot(slot).is_ok() {
                        let _ = sync_selected_slot(dev, slot, &theme);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectDpiStage(stage_idx) => {
                if let Some(dev) = self.active_device_mut() {
                    let _ = dev.panel.set_active_dpi_stage(stage_idx);
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        let _ = ed.select_stage(stage_idx);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SetActiveDpiPreset(preset_dpi) => {
                if let Some(dev) = self.active_device_mut() {
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        let _ = ed.set_selected_stage_dpi(preset_dpi, None);
                    }
                    if !dev.panel.is_read_only {
                        let independent = dev.panel.independent_xy_enabled;
                        if let Some(mut dpi) = dev.panel.dpi.clone() {
                            let active = dpi.active_stage;
                            if let Some(stage) = dpi.stages.iter_mut().find(|s| s.index == active) {
                                stage.x = preset_dpi;
                                if !independent {
                                    stage.y = preset_dpi;
                                }
                            }
                            let _ = dev.panel.set_dpi(dpi);
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::DpiSlider { track } => {
                self.active_drag = Some(ActiveDrag::Dpi {
                    x: track.x,
                    w: track.w,
                });
                ShellAction::Redraw
            }
            HitTarget::ToggleLinkXy => {
                if let Some(dev) = self.active_device_mut() {
                    let next = !dev.panel.independent_xy_enabled;
                    let _ = dev.panel.set_independent_xy_enabled(next);
                }
                ShellAction::Redraw
            }
            HitTarget::DpiYSlider { track } => {
                self.active_drag = Some(ActiveDrag::DpiY {
                    x: track.x,
                    w: track.w,
                });
                ShellAction::Redraw
            }
            HitTarget::SelectLod(lod) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    let was_dirty = dev.panel.is_dirty;
                    let prev_lod = dev.panel.lod;
                    if dev.panel.set_lod(lod).is_ok() {
                        dev.parity.advanced_sensor.lod = Some(lod);
                        if dev.backend.has_feature(FeatureId::EXTENDED_ADJUSTABLE_DPI) {
                            if let Some(stage) = dev.panel.dpi.as_ref().and_then(DpiConfig::current)
                            {
                                match dev.backend.set_dpi_with_lod(stage, Some(lod)) {
                                    Ok(()) => {
                                        if !dev.panel.is_read_only {
                                            dev.panel.safety_banner = None;
                                        }
                                        if !was_dirty {
                                            dev.panel.sync_committed_snapshot();
                                        }
                                    }
                                    Err(err) => {
                                        if was_dirty {
                                            dev.panel.lod = prev_lod;
                                            dev.parity.advanced_sensor.lod = prev_lod;
                                        } else {
                                            dev.panel.revert();
                                            dev.parity.advanced_sensor.lod = dev.panel.lod;
                                        }
                                        dev.panel.safety_banner = Some(SafetyBanner {
                                            severity: BannerSeverity::Error,
                                            title: "LOD update failed".to_string(),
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
            HitTarget::SelectPollingRate(rate) => {
                if let Some(dev) = self.active_device_mut() {
                    let _ = dev.panel.set_polling_rate(rate);
                }
                ShellAction::Redraw
            }
            HitTarget::RestoreLatestBackup => {
                self.restore_latest_backup();
                ShellAction::Redraw
            }
            HitTarget::ExportProfileJson => {
                if let Some(dev) = self.active_device() {
                    let slot = dev.panel.active_slot + 1;
                    let file_name = format!("{}-slot-{slot}.json", dev.summary.id);
                    let path = self.profiles_export_dir.join(file_name);
                    let _ = self.export_active_profile_to(&path);
                }
                ShellAction::Redraw
            }
            HitTarget::ImportProfileJson => {
                if !self.active_device().is_some_and(|d| d.panel.is_read_only) {
                    if let Some(path) = pick_open_file("Import LibreGHub Profile JSON") {
                        let _ = self.import_profile_json_from(Path::new(&path));
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectHeadsetEqPreset(preset) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev.panel.apply_headset_eq_preset(preset).is_ok()
                        && dev.backend.has_feature(FeatureId::EQUALIZER)
                    {
                        if let Some(eq) = dev.panel.headset_eq.clone() {
                            match dev.backend.set_equalizer(&eq) {
                                Ok(()) => {
                                    if !dev.panel.is_read_only {
                                        dev.panel.safety_banner = None;
                                    }
                                    dev.panel.sync_committed_snapshot();
                                }
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "Headset EQ update failed".to_string(),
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
            HitTarget::HeadsetEqBandSlider { band_index, track } => {
                self.active_drag = Some(ActiveDrag::HeadsetEqBand {
                    band_index,
                    y: track.y,
                    h: track.h,
                });
                ShellAction::Redraw
            }
            HitTarget::SelectAutoPowerOff(timeout) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev.panel.set_auto_power_off(timeout).is_ok()
                        && dev.backend.has_feature(FeatureId::ADC_MEASUREMENT)
                    {
                        match dev.backend.set_auto_power_off(timeout) {
                            Ok(()) => {
                                if !dev.panel.is_read_only {
                                    dev.panel.safety_banner = None;
                                }
                            }
                            Err(err) => {
                                dev.panel.safety_banner = Some(SafetyBanner {
                                    severity: BannerSeverity::Error,
                                    title: "Auto-power-off update failed".to_string(),
                                    detail: err.to_string(),
                                    accent_color: theme.colors.danger,
                                });
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectMouseZone(zone) => {
                self.selected_mouse_zone = zone;
                ShellAction::Redraw
            }
            HitTarget::SelectMouseActionPreset(preset) => {
                self.apply_mouse_action_preset_v1(preset);
                let control_id = self.selected_mouse_zone.control_id();
                if let Some(dev) = self.active_device_mut() {
                    if dev.parity.assignment_layer == ui::AssignmentLayer::Primary {
                        let _ = dev.panel.set_button_mapping(ButtonMapping {
                            control_id,
                            action: preset.to_action(),
                            diverted: false,
                        });
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::AddMacroStep(step) => {
                if let Some(dev) = self.active_device_mut() {
                    let _ = dev.parity.macro_builder.add_step(step);
                    let _ = dev.panel.add_macro_step(step);
                }
                ShellAction::Redraw
            }
            HitTarget::ClearMacroSteps => {
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.macro_builder.clear_active_steps();
                    let _ = dev.panel.clear_macro_steps();
                }
                ShellAction::Redraw
            }
            HitTarget::SaveMacroSector => {
                let _ = self.save_active_macro_sector();
                ShellAction::Redraw
            }
            HitTarget::SelectTklKey(idx) => {
                if self.handle_tkl_click_parity(idx) {
                    return ShellAction::Redraw;
                }
                if idx < TKL_KEYS.len() {
                    self.selected_key_index = idx;
                    let on_lighting_tab = matches!(
                        &self.route,
                        Route::DeviceStudio {
                            tab: StudioTab::KeyboardLighting,
                            ..
                        }
                    );
                    let theme = self.theme;
                    let control_id = TKL_KEYS[idx].control_id;
                    if on_lighting_tab {
                        if let Some(dev) = self.active_device_mut() {
                            if dev.panel.per_key_paint_mode
                                && !dev.panel.is_read_only
                                && dev.panel.supports_per_key_rgb
                            {
                                if let Some(usage) = tkl_control_to_hid_usage(control_id) {
                                    if let Ok(frame) = dev.panel.paint_key(usage) {
                                        if dev.backend.has_feature(FeatureId::PER_KEY_LIGHTING) {
                                            if let Err(err) =
                                                dev.backend.set_per_key_lighting(&frame)
                                            {
                                                dev.panel.safety_banner = Some(SafetyBanner {
                                                    severity: BannerSeverity::Error,
                                                    title: "Per-key RGB paint failed".to_string(),
                                                    detail: err.to_string(),
                                                    accent_color: theme.colors.danger,
                                                });
                                            } else if !dev.panel.is_read_only {
                                                dev.panel.safety_banner = None;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectLightingMode(mode) => {
                if let Some(dev) = self.active_device_mut() {
                    let zone_id = dev.panel.lighting.first().map_or(0, |z| z.zone_id);
                    let base_color = current_lighting_color(&dev.panel.lighting);
                    let brightness = dev
                        .panel
                        .lighting
                        .first()
                        .map_or(65, |z| z.brightness)
                        .max(if mode == 3 { 0 } else { 50 });
                    let effect = match mode {
                        0 => LightingEffect::Static { color: base_color },
                        1 => LightingEffect::Breathing {
                            color: base_color,
                            period_ms: 2600,
                        },
                        2 => LightingEffect::ColorCycle { period_ms: 5000 },
                        _ => LightingEffect::Off,
                    };
                    let b = if matches!(effect, LightingEffect::Off) {
                        0
                    } else {
                        brightness
                    };
                    if let Ok(cfg) = LightingConfig::new(zone_id, effect, b) {
                        let _ = dev.panel.set_lighting(vec![cfg]);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectPerKeyPreset(preset) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    if dev.panel.is_read_only || !dev.panel.supports_per_key_rgb {
                        return ShellAction::Redraw;
                    }
                    if !dev.backend.has_feature(FeatureId::PER_KEY_LIGHTING) {
                        return ShellAction::Redraw;
                    }
                    let accent = current_lighting_color(&dev.panel.lighting);
                    let base = if preset == PerKeyPreset::Off {
                        RgbColor::new(0, 0, 0)
                    } else {
                        RgbColor::new(0x10, 0x14, 0x20)
                    };
                    let brightness = if preset == PerKeyPreset::Off {
                        0
                    } else {
                        dev.panel
                            .lighting
                            .first()
                            .map(|z| z.brightness)
                            .filter(|&b| b > 0)
                            .unwrap_or(65)
                    };
                    match PerKeyLightingFrame::from_preset(preset, accent, base, brightness) {
                        Ok(frame) => match dev.backend.set_per_key_lighting(&frame) {
                            Ok(()) => {
                                let _ = dev.panel.set_per_key_preset(preset);
                                if !dev.panel.is_read_only {
                                    dev.panel.safety_banner = None;
                                }
                            }
                            Err(err) => {
                                dev.panel.safety_banner = Some(SafetyBanner {
                                    severity: BannerSeverity::Error,
                                    title: "Per-key RGB update failed".to_string(),
                                    detail: err.to_string(),
                                    accent_color: theme.colors.danger,
                                });
                            }
                        },
                        Err(err) => {
                            dev.panel.safety_banner = Some(SafetyBanner {
                                severity: BannerSeverity::Error,
                                title: "Per-key RGB update failed".to_string(),
                                detail: err.to_string(),
                                accent_color: theme.colors.danger,
                            });
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::TogglePerKeyPaintMode => {
                if let Some(dev) = self.active_device_mut() {
                    let next = !dev.panel.per_key_paint_mode;
                    let _ = dev.panel.set_per_key_paint_mode(next);
                }
                ShellAction::Redraw
            }
            HitTarget::SaveCustomPerKeyTheme => {
                let next_name = self
                    .active_device()
                    .map(|dev| {
                        let mut n = 1usize;
                        loop {
                            let candidate = format!("Custom {n}");
                            let exists = dev
                                .panel
                                .custom_themes
                                .iter()
                                .any(|t| t.name().eq_ignore_ascii_case(&candidate))
                                || self
                                    .custom_per_key_themes
                                    .iter()
                                    .any(|t| t.name().eq_ignore_ascii_case(&candidate));
                            if !exists {
                                return candidate;
                            }
                            n += 1;
                        }
                    })
                    .unwrap_or_else(|| "Custom 1".to_string());
                if let Err(err) = self.save_current_per_key_theme(next_name) {
                    let theme = self.theme;
                    if let Some(dev) = self.active_device_mut() {
                        dev.panel.safety_banner = Some(SafetyBanner {
                            severity: BannerSeverity::Error,
                            title: "Per-key theme save failed".to_string(),
                            detail: err.to_string(),
                            accent_color: theme.colors.danger,
                        });
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectCustomPerKeyTheme(name) => {
                let _ = self.apply_custom_per_key_theme(&name);
                ShellAction::Redraw
            }
            HitTarget::ToggleGameModeKey(usage) => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    let _ = dev.parity.keyboard.toggle_game_mode_key(usage);
                    let prev = dev.panel.game_mode.clone();
                    if let Ok(next) = dev.panel.toggle_game_mode_usage(usage) {
                        if dev.backend.has_feature(FeatureId::DISABLE_KEYS_BY_USAGE)
                            || dev.backend.has_feature(FeatureId::DISABLE_KEYS)
                        {
                            if let Err(err) = dev.backend.set_game_mode(&next) {
                                let _ = dev.panel.set_game_mode(prev);
                                dev.panel.safety_banner = Some(SafetyBanner {
                                    severity: BannerSeverity::Error,
                                    title: "Game Mode update failed".to_string(),
                                    detail: err.to_string(),
                                    accent_color: theme.colors.danger,
                                });
                            } else if !dev.panel.is_read_only {
                                dev.panel.safety_banner = None;
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::EnableAllGameModeKeys => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.enable_all_game_mode_keys();
                    let prev = dev.panel.game_mode.clone();
                    let next = GameModeConfig::off();
                    if dev.panel.set_game_mode(next.clone()).is_ok()
                        && (dev.backend.has_feature(FeatureId::DISABLE_KEYS_BY_USAGE)
                            || dev.backend.has_feature(FeatureId::DISABLE_KEYS))
                    {
                        if let Err(err) = dev.backend.set_game_mode(&next) {
                            let _ = dev.panel.set_game_mode(prev);
                            dev.panel.safety_banner = Some(SafetyBanner {
                                severity: BannerSeverity::Error,
                                title: "Game Mode reset failed".to_string(),
                                detail: err.to_string(),
                                accent_color: theme.colors.danger,
                            });
                        } else if !dev.panel.is_read_only {
                            dev.panel.safety_banner = None;
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::ToggleFnInversion => {
                let theme = self.theme;
                if let Some(dev) = self.active_device_mut() {
                    let next = !dev.panel.fn_inversion.is_some_and(|s| s.inverted);
                    if dev.panel.set_fn_inversion(next).is_ok()
                        && (dev.backend.has_feature(FeatureId::FN_INVERSION_MULTI_HOST)
                            || dev.backend.has_feature(FeatureId::NEW_FN_INVERSION)
                            || dev.backend.has_feature(FeatureId::FN_INVERSION))
                    {
                        if let Err(err) = dev.backend.set_fn_inversion(next, None) {
                            let _ = dev.panel.set_fn_inversion(!next);
                            dev.panel.safety_banner = Some(SafetyBanner {
                                severity: BannerSeverity::Error,
                                title: "Fn inversion update failed".to_string(),
                                detail: err.to_string(),
                                accent_color: theme.colors.danger,
                            });
                        } else if !dev.panel.is_read_only {
                            dev.panel.safety_banner = None;
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::SelectLightingSwatch(idx) => {
                let swatches = ColorPalette::LIGHTSYNC_SWATCHES;
                if let Some(&token) = swatches.get(idx) {
                    let color = RgbColor::new(token.r, token.g, token.b);
                    if let Some(dev) = self.active_device_mut() {
                        dev.parity.keyboard.color = color;
                        if dev.panel.per_key_paint_mode && dev.panel.supports_per_key_rgb {
                            let _ = dev.panel.set_per_key_paint_color(color);
                        } else {
                            let prev = dev.panel.lighting.first().copied();
                            let zone_id = prev.map_or(0, |z| z.zone_id);
                            let brightness =
                                prev.map(|z| z.brightness).filter(|&b| b > 0).unwrap_or(65);
                            let effect = match prev.map(|z| z.effect) {
                                Some(LightingEffect::Breathing { period_ms, .. }) => {
                                    LightingEffect::Breathing { color, period_ms }
                                }
                                _ => LightingEffect::Static { color },
                            };
                            if let Ok(cfg) = LightingConfig::new(zone_id, effect, brightness) {
                                let _ = dev.panel.set_lighting(vec![cfg]);
                            }
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::BrightnessSlider { track } => {
                self.active_drag = Some(ActiveDrag::Brightness {
                    x: track.x,
                    w: track.w,
                });
                ShellAction::Redraw
            }
            HitTarget::SelectKeyActionPreset(preset) => {
                let Some(key_spec) = TKL_KEYS.get(self.selected_key_index) else {
                    return ShellAction::None;
                };
                if let Some(dev) = self.active_device_mut() {
                    let _ = dev.panel.set_button_mapping(ButtonMapping {
                        control_id: key_spec.control_id,
                        action: preset.to_action(),
                        diverted: false,
                    });
                }
                ShellAction::Redraw
            }
            HitTarget::SidetoneSlider { track } => {
                self.active_drag = Some(ActiveDrag::Sidetone {
                    x: track.x,
                    w: track.w,
                });
                ShellAction::Redraw
            }
            HitTarget::RevertChanges => {
                if let Some(dev) = self.active_device_mut() {
                    dev.panel.revert();
                }
                ShellAction::Redraw
            }
            HitTarget::CommitOnboard => {
                self.commit_active_onboard();
                ShellAction::Redraw
            }
            HitTarget::RescanDevices => {
                if self.is_mock {
                    self.load_mock_devices();
                } else {
                    self.rescan_live_devices();
                }
                ShellAction::Redraw
            }
            HitTarget::CloseImportModal => {
                self.import_modal = None;
                self.expanded_import_modal = None;
                self.import_scroll_offset = 0;
                ShellAction::Redraw
            }
            HitTarget::BrowseImportFile => ShellAction::OpenFilePicker,
            HitTarget::ToggleImportRow(idx) => {
                if let Some(modal) = self.expanded_import_modal.as_mut() {
                    let _ = modal.toggle_item(idx);
                }
                if let Some(modal) = self.import_modal.as_mut() {
                    let _ = modal.toggle_row(idx);
                }
                ShellAction::Redraw
            }
            HitTarget::ExecuteImport => {
                if self.expanded_import_modal.is_some() {
                    self.execute_expanded_import();
                    return ShellAction::Redraw;
                }
                if matches!(
                    self.import_modal.as_ref().map(|m| &m.phase),
                    Some(ImportModalPhase::NoFileFound { .. } | ImportModalPhase::Error { .. })
                ) {
                    return ShellAction::OpenFilePicker;
                }
                self.execute_import();
                ShellAction::Redraw
            }
            HitTarget::TraySelectDpi {
                device_id,
                stage_index,
            } => {
                let theme = self.theme;
                if let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) {
                    if dev.panel.set_active_dpi_stage(stage_index).is_ok()
                        && !dev.panel.is_read_only
                    {
                        sync_dpi_stage_live(dev, stage_index, &theme);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::TraySelectSlot { device_id, slot } => {
                let theme = self.theme;
                if let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) {
                    if dev.panel.select_slot(slot).is_ok() && sync_selected_slot(dev, slot, &theme)
                    {
                        dev.panel.sync_committed_snapshot();
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::TrayToggleRgb { device_id } => {
                let theme = self.theme;
                if let Some(dev) = self.devices.iter_mut().find(|d| d.summary.id == device_id) {
                    if dev
                        .panel
                        .toggle_rgb(RgbColor::new(127, 212, 255), 65)
                        .is_ok()
                    {
                        sync_lighting_live(dev, &theme);
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::TrayOpenMain => ShellAction::ShowMain,
            HitTarget::TrayOpenImport => {
                self.open_import_modal();
                ShellAction::ShowMain
            }
            HitTarget::TrayQuit => ShellAction::Quit,
            HitTarget::ToggleAutoSwitch => {
                self.set_auto_switch_enabled(!self.auto_switch_config.enabled);
                ShellAction::Redraw
            }
            HitTarget::ToggleAutoSwitchRule(id) => {
                let _ = self.toggle_auto_switch_rule(&id);
                ShellAction::Redraw
            }
            HitTarget::ToggleStartWithWindows => {
                self.toggle_start_with_windows();
                ShellAction::Redraw
            }
            HitTarget::SyncLightingAllDevices => {
                let _ = self.sync_lighting_all_devices();
                ShellAction::Redraw
            }
            HitTarget::SelectBatteryAlertThreshold(threshold) => {
                let next = match threshold {
                    None => BatteryAlertConfig::new(
                        false,
                        self.preferences.battery_alert.threshold_percent,
                    ),
                    Some(pct) => BatteryAlertConfig::new(true, pct),
                };
                if let Err(err) = self.set_battery_alert_config(next) {
                    let theme = self.theme;
                    if let Some(dev) = self.active_device_mut() {
                        if !dev.panel.is_read_only {
                            dev.panel.safety_banner = Some(SafetyBanner {
                                severity: BannerSeverity::Error,
                                title: "Battery alert update failed".to_string(),
                                detail: err.to_string(),
                                accent_color: theme.colors.danger,
                            });
                        }
                    }
                }
                ShellAction::Redraw
            }
            HitTarget::CheckForUpdates => {
                let _ = self.check_for_updates();
                ShellAction::Redraw
            }
            other => self.apply_parity_hit_target(other),
        }
    }

    fn apply_drag_position(&mut self, px: f32, py: f32) -> bool {
        let Some(drag) = self.active_drag else {
            return false;
        };
        if let ActiveDrag::HeadsetEqBand { band_index, y, h } = drag {
            let ratio = ((py - y) / h.max(1.0)).clamp(0.0, 1.0);
            let theme = self.theme;
            if let Some(dev) = self.active_device_mut() {
                let target_gain = dev.panel.headset_eq.as_ref().map(|eq| {
                    let min_db = f32::from(eq.info.db_min.min(-1));
                    let max_db = f32::from(eq.info.db_max.max(1));
                    let raw = max_db - ratio * (max_db - min_db);
                    eq.info.clamp_gain(raw.round() as i8)
                });
                if let Some(gain_db) = target_gain {
                    if dev
                        .panel
                        .headset_eq
                        .as_ref()
                        .and_then(|eq| eq.gains_db.get(band_index).copied())
                        == Some(gain_db)
                    {
                        return false;
                    }
                    if dev.panel.set_headset_eq_band(band_index, gain_db).is_ok()
                        && dev.backend.has_feature(FeatureId::EQUALIZER)
                    {
                        if let Some(eq) = dev.panel.headset_eq.clone() {
                            match dev.backend.set_equalizer_live(&eq) {
                                Ok(()) => {
                                    if !dev.panel.is_read_only {
                                        dev.panel.safety_banner = None;
                                    }
                                }
                                Err(err)
                                    if hidpp::codec::equalizer::is_eq_param_rejection(&err) => {}
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "Headset EQ update failed".to_string(),
                                        detail: err.to_string(),
                                        accent_color: theme.colors.danger,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            return true;
        }
        let (x, w) = match drag {
            ActiveDrag::Dpi { x, w }
            | ActiveDrag::DpiY { x, w }
            | ActiveDrag::Brightness { x, w }
            | ActiveDrag::Sidetone { x, w }
            | ActiveDrag::SmartShiftThreshold { x, w }
            | ActiveDrag::MicDspGain { x, w }
            | ActiveDrag::MicDspHighPass { x, w }
            | ActiveDrag::MicDspNoiseGate { x, w }
            | ActiveDrag::MicDspCompressor { x, w }
            | ActiveDrag::MicDspDeEsser { x, w } => (x, w),
            ActiveDrag::HeadsetEqBand { .. } => return false,
        };
        let ratio = ((px - x) / w.max(1.0)).clamp(0.0, 1.0);
        match drag {
            ActiveDrag::Dpi { .. } => {
                if let Some(dev) = self.active_device_mut() {
                    let max_dpi = dev
                        .parity
                        .dpi_editor
                        .as_ref()
                        .map_or(DPI_SLIDER_MAX, |ed| ed.max_dpi);
                    let min = f32::from(DpiStage::MIN_DPI);
                    let max = f32::from(max_dpi);
                    let raw = min + ratio * (max - min);
                    let stepped =
                        ((raw / 50.0).round() as u16 * 50).clamp(DpiStage::MIN_DPI, max_dpi);
                    let independent = dev.panel.independent_xy_enabled;
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        let target_y = if independent {
                            ed.current_stage().map_or(stepped, |s| s.y)
                        } else {
                            stepped
                        };
                        if ed.set_selected_stage_dpi(stepped, Some(target_y)).is_ok() {
                            ed.config.active_stage = ed.selected_stage;
                            let updated = ed.config.clone();
                            if let Some(sp) = dev.parity.active_software_profile_mut() {
                                sp.dpi = Some(updated.clone());
                            }
                            if !dev.panel.is_read_only {
                                let _ = dev.panel.set_dpi(updated);
                            }
                        }
                    } else if let Some(mut dpi) = dev.panel.dpi.clone() {
                        let active = dpi.active_stage;
                        if let Some(stage) = dpi.stages.iter_mut().find(|s| s.index == active) {
                            stage.x = stepped;
                            if !independent {
                                stage.y = stepped;
                            }
                        }
                        if let Some(sp) = dev.parity.active_software_profile_mut() {
                            sp.dpi = Some(dpi.clone());
                        }
                        let _ = dev.panel.set_dpi(dpi);
                    }
                }
            }
            ActiveDrag::DpiY { .. } => {
                if let Some(dev) = self.active_device_mut() {
                    let max_dpi = dev
                        .parity
                        .dpi_editor
                        .as_ref()
                        .map_or(DPI_SLIDER_MAX, |ed| ed.max_dpi);
                    let min = f32::from(DpiStage::MIN_DPI);
                    let max = f32::from(max_dpi);
                    let raw = min + ratio * (max - min);
                    let stepped =
                        ((raw / 50.0).round() as u16 * 50).clamp(DpiStage::MIN_DPI, max_dpi);
                    if let Some(ed) = dev.parity.dpi_editor.as_mut() {
                        let current_x = ed.current_stage().map_or(stepped, |s| s.x);
                        if ed.set_selected_stage_dpi(current_x, Some(stepped)).is_ok() {
                            ed.config.active_stage = ed.selected_stage;
                            let updated = ed.config.clone();
                            if let Some(sp) = dev.parity.active_software_profile_mut() {
                                sp.dpi = Some(updated.clone());
                            }
                            if !dev.panel.is_read_only {
                                let _ = dev.panel.set_dpi(updated);
                            }
                        }
                    } else if let Some(mut dpi) = dev.panel.dpi.clone() {
                        let active = dpi.active_stage;
                        if let Some(stage) = dpi.stages.iter_mut().find(|s| s.index == active) {
                            stage.y = stepped;
                        }
                        if let Some(sp) = dev.parity.active_software_profile_mut() {
                            sp.dpi = Some(dpi.clone());
                        }
                        let _ = dev.panel.set_dpi(dpi);
                    }
                }
            }
            ActiveDrag::Brightness { .. } => {
                let pct = ((ratio * 20.0).round() as u8 * 5).min(100);
                if let Some(dev) = self.active_device_mut() {
                    dev.parity.keyboard.set_brightness(pct);
                    let prev = dev.panel.lighting.first().copied();
                    let zone_id = prev.map_or(0, |z| z.zone_id);
                    let effect = prev
                        .map(|z| z.effect)
                        .filter(|e| !matches!(e, LightingEffect::Off))
                        .unwrap_or(LightingEffect::Static {
                            color: RgbColor::new(127, 212, 255),
                        });
                    if let Ok(cfg) = LightingConfig::new(zone_id, effect, pct) {
                        let _ = dev.panel.set_lighting(vec![cfg]);
                    }
                }
            }
            ActiveDrag::Sidetone { .. } => {
                let theme = self.theme;
                let pct = ((ratio * 20.0).round() as u8 * 5).min(100);
                if let Ok(level) = SidetoneLevel::new(pct) {
                    if let Some(dev) = self.active_device_mut() {
                        if dev.panel.sidetone == Some(level) {
                            return false;
                        }
                        if dev.panel.set_sidetone(level).is_ok() {
                            match dev.backend.set_sidetone(level) {
                                Ok(()) => {
                                    if !dev.panel.is_read_only {
                                        dev.panel.safety_banner = None;
                                    }
                                    if dev.summary.battery_label.is_none()
                                        && !dev.summary.is_read_only
                                    {
                                        dev.summary.metric_label = format!("Sidetone {pct}%");
                                    }
                                }
                                Err(err) => {
                                    dev.panel.safety_banner = Some(SafetyBanner {
                                        severity: BannerSeverity::Error,
                                        title: "Sidetone update failed".to_string(),
                                        detail: err.to_string(),
                                        accent_color: theme.colors.danger,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            ActiveDrag::SmartShiftThreshold { .. }
            | ActiveDrag::MicDspGain { .. }
            | ActiveDrag::MicDspHighPass { .. }
            | ActiveDrag::MicDspNoiseGate { .. }
            | ActiveDrag::MicDspCompressor { .. }
            | ActiveDrag::MicDspDeEsser { .. } => {
                return self.apply_parity_drag(drag, ratio);
            }
            ActiveDrag::HeadsetEqBand { .. } => return false,
        }
        true
    }
}

impl ShellCallbacks for WorkbenchController {
    fn render_main(&mut self, width: u32, height: u32, metrics: HostMetrics) -> RenderedFrame {
        let (frame, hits) = renderer::render_main_window(self, width, height, metrics);
        let bounds = self.scroll_bounds.get();
        self.rail_scroll_y = self.rail_scroll_y.clamp(0.0, bounds.rail_max_scroll);
        self.controls_scroll_y = self
            .controls_scroll_y
            .clamp(0.0, bounds.controls_max_scroll);
        self.main_hits = hits;
        frame
    }

    fn render_popover(&mut self, width: u32, height: u32, metrics: HostMetrics) -> RenderedFrame {
        let (frame, hits) = renderer::render_tray_popover(self, width, height, metrics);
        self.popover_hits = hits;
        frame
    }

    fn handle_event(&mut self, event: ShellEvent) -> ShellAction {
        match event {
            ShellEvent::PointerDown { window, x, y } => {
                let regions = match window {
                    WindowKind::Main => &self.main_hits,
                    WindowKind::TrayPopover => &self.popover_hits,
                };
                let Some(region) = hit_test(regions, x, y).cloned() else {
                    return ShellAction::None;
                };
                if !region.enabled {
                    return ShellAction::None;
                }
                let action = self.apply_hit_target(region.target);
                if self.active_drag.is_some() {
                    let _ = self.apply_drag_position(x, y);
                }
                action
            }
            ShellEvent::PointerMove { x, y, .. } => {
                if self.apply_drag_position(x, y) {
                    ShellAction::Redraw
                } else {
                    ShellAction::None
                }
            }
            ShellEvent::PointerUp { .. } => {
                let ended_drag = self.active_drag.take();
                if matches!(ended_drag, Some(ActiveDrag::HeadsetEqBand { .. })) {
                    let theme = self.theme;
                    if let Some(dev) = self.active_device_mut() {
                        if dev.backend.has_feature(FeatureId::EQUALIZER) {
                            if let Some(eq) = dev.panel.headset_eq.clone() {
                                match dev.backend.set_equalizer(&eq) {
                                    Ok(()) => {
                                        if !dev.panel.is_read_only {
                                            dev.panel.safety_banner = None;
                                        }
                                        dev.panel.sync_committed_snapshot();
                                    }
                                    Err(err) => {
                                        dev.panel.safety_banner = Some(SafetyBanner {
                                            severity: BannerSeverity::Error,
                                            title: "Headset EQ update failed".to_string(),
                                            detail: err.to_string(),
                                            accent_color: theme.colors.danger,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    return ShellAction::Redraw;
                }
                ShellAction::None
            }
            ShellEvent::Wheel {
                window: WindowKind::Main,
                x,
                y,
                delta_y,
            } => {
                if self.quick_find.is_some() {
                    return ShellAction::None;
                }
                if let Some(modal) = &self.import_modal {
                    let total_rows = modal.preview.as_ref().map_or(0, |p| p.rows.len());
                    let max_offset = total_rows.saturating_sub(4);
                    if delta_y < 0.0 {
                        self.import_scroll_offset = (self.import_scroll_offset + 1).min(max_offset);
                    } else if delta_y > 0.0 {
                        self.import_scroll_offset = self.import_scroll_offset.saturating_sub(1);
                    }
                    return ShellAction::Redraw;
                }
                let bounds = self.scroll_bounds.get();
                if bounds.rail_rect.contains(x, y) {
                    self.rail_scroll_y =
                        (self.rail_scroll_y - delta_y).clamp(0.0, bounds.rail_max_scroll);
                } else {
                    self.controls_scroll_y =
                        (self.controls_scroll_y - delta_y).clamp(0.0, bounds.controls_max_scroll);
                }
                ShellAction::Redraw
            }
            ShellEvent::KeyDown { vk: 0x1B, .. } => {
                if self.quick_find.is_some() {
                    self.close_quick_find();
                    ShellAction::Redraw
                } else if self.import_modal.is_some() {
                    self.import_modal = None;
                    ShellAction::Redraw
                } else if !matches!(self.route, Route::Home) {
                    self.navigate(Route::Home);
                    ShellAction::Redraw
                } else {
                    ShellAction::HidePopover
                }
            }
            ShellEvent::KeyDown { vk, ctrl } => {
                if ctrl && (vk == u32::from(b'K') || vk == u32::from(b'k')) {
                    if self.quick_find.is_some() {
                        self.close_quick_find();
                    } else {
                        self.open_quick_find();
                    }
                    return ShellAction::Redraw;
                }
                if ctrl && (vk == u32::from(b'B') || vk == u32::from(b'b')) {
                    self.rail_expanded = !self.rail_expanded;
                    return ShellAction::Redraw;
                }
                if ctrl && vk == 0xBC {
                    self.navigate(Route::Settings);
                    return ShellAction::Redraw;
                }
                if let Some(qf) = &mut self.quick_find {
                    match vk {
                        0x26 => {
                            qf.move_selection(-1);
                            ShellAction::Redraw
                        }
                        0x28 => {
                            qf.move_selection(1);
                            ShellAction::Redraw
                        }
                        0x08 => {
                            qf.pop_char();
                            ShellAction::Redraw
                        }
                        0x0D => {
                            let idx = qf.selected_index;
                            self.execute_quick_find_at(idx);
                            ShellAction::Redraw
                        }
                        _ => ShellAction::None,
                    }
                } else if matches!(self.route, Route::Home) && !self.devices.is_empty() {
                    match vk {
                        0x25 => {
                            let len = self.devices.len();
                            self.hero_device_index = (self.hero_device_index + len - 1) % len;
                            ShellAction::Redraw
                        }
                        0x27 => {
                            let len = self.devices.len();
                            self.hero_device_index = (self.hero_device_index + 1) % len;
                            ShellAction::Redraw
                        }
                        0x0D => {
                            let idx = self.hero_device_index.min(self.devices.len() - 1);
                            let dev = &self.devices[idx];
                            let route =
                                Route::device_studio_for(dev.summary.id.clone(), dev.summary.kind);
                            self.navigate(route);
                            ShellAction::Redraw
                        }
                        _ => ShellAction::None,
                    }
                } else {
                    ShellAction::None
                }
            }
            ShellEvent::TextInput { ch } => {
                if let Some(qf) = &mut self.quick_find {
                    if !ch.is_control() {
                        qf.push_char(ch);
                        return ShellAction::Redraw;
                    }
                    ShellAction::None
                } else if ch == '/' && self.import_modal.is_none() {
                    self.open_quick_find();
                    ShellAction::Redraw
                } else {
                    ShellAction::None
                }
            }
            ShellEvent::Resize { .. } => ShellAction::Redraw,
            ShellEvent::TrayLeftClick => ShellAction::TogglePopover,
            ShellEvent::TrayMenuOpen => ShellAction::ShowMain,
            ShellEvent::TrayMenuImport => {
                self.open_import_modal();
                ShellAction::ShowMain
            }
            ShellEvent::TrayMenuQuit => ShellAction::Quit,
            ShellEvent::WindowClose => ShellAction::Quit,
            ShellEvent::TimerTick => {
                let mut redraw = false;
                if self.toast_ticks_remaining > 0 {
                    self.toast_ticks_remaining -= 1;
                    if self.toast_ticks_remaining == 0 {
                        self.saved_toast = None;
                        redraw = true;
                    }
                }
                let has_anim = self.active_device().is_some_and(|d| {
                    matches!(
                        d.panel.lighting.first().map(|z| z.effect),
                        Some(LightingEffect::Breathing { .. } | LightingEffect::ColorCycle { .. })
                    ) || d.panel.device_kind == Some(DeviceKind::Headset)
                });
                if has_anim {
                    self.animation_phase = (self.animation_phase + 0.02) % 1.0;
                    redraw = true;
                }
                if redraw {
                    ShellAction::Redraw
                } else {
                    ShellAction::None
                }
            }
            ShellEvent::FocusLostPopover => ShellAction::HidePopover,
            ShellEvent::ForegroundAppChanged { process_name } => {
                let _ = self.update_foreground_process(process_name.as_deref());
                ShellAction::Redraw
            }
            ShellEvent::UsbTopologyChanged => {
                self.rescan_for_hotplug();
                let _ = self.evaluate_auto_switch();
                ShellAction::Redraw
            }
            ShellEvent::BatteryRefreshTick => {
                let changed = self.refresh_live_batteries();
                let alerted = !self.evaluate_battery_alerts().is_empty();
                if changed || alerted {
                    ShellAction::Redraw
                } else {
                    ShellAction::None
                }
            }
            ShellEvent::TrayMenuToggleStartup => {
                self.toggle_start_with_windows();
                ShellAction::Redraw
            }
            ShellEvent::Wheel {
                window: WindowKind::TrayPopover,
                ..
            } => ShellAction::None,
        }
    }

    fn tray_badge_state(&self) -> TrayBadgeState {
        let primary = self
            .devices
            .iter()
            .filter_map(|d| d.battery)
            .min_by_key(|b| b.percentage);
        let battery_percent = primary.map(|b| b.percentage);
        let is_charging = primary.is_some_and(|b| {
            matches!(
                b.charging_state,
                ChargingState::Charging | ChargingState::AlmostFull | ChargingState::SlowRecharge
            )
        });
        let accent_token = if is_charging {
            self.theme.colors.accent
        } else if let Some(pct) = battery_percent {
            if pct <= 15 {
                self.theme.colors.danger
            } else if pct <= 30 {
                self.theme.colors.warning
            } else {
                self.theme.colors.success
            }
        } else {
            self.theme.colors.accent
        };
        let raw_tooltip = if self.devices.is_empty() {
            "LibreGHub · No devices connected".to_string()
        } else {
            let mut segments = Vec::new();
            for dev in &self.devices {
                if let Some(bat) = dev.battery {
                    let short = dev
                        .summary
                        .name
                        .strip_prefix("Logitech ")
                        .unwrap_or(&dev.summary.name);
                    if matches!(
                        bat.charging_state,
                        ChargingState::Charging
                            | ChargingState::AlmostFull
                            | ChargingState::SlowRecharge
                    ) {
                        segments.push(format!(" · {short} {}% (charging)", bat.percentage));
                    } else {
                        segments.push(format!(" · {short} {}%", bat.percentage));
                    }
                }
            }
            if segments.is_empty() {
                format!("LibreGHub · {} device(s)", self.devices.len())
            } else {
                format!("LibreGHub{}", segments.join(""))
            }
        };
        TrayBadgeState {
            battery_percent,
            is_charging,
            is_read_only: self.has_any_read_only(),
            accent_color: to_shell_color(accent_token),
            tooltip: format_tray_tooltip(&raw_tooltip),
        }
    }

    fn startup_enabled(&self) -> bool {
        self.start_with_windows
    }

    fn file_selected(&mut self, path: Option<String>) -> ShellAction {
        if let Some(p) = path {
            self.load_import_path(&PathBuf::from(p));
        }
        ShellAction::Redraw
    }

    fn desired_popover_height(&self) -> u32 {
        renderer::desired_tray_height(self)
    }
}

fn sync_dpi_stage_live(dev: &mut ManagedDevice, stage_index: u8, theme: &DesignTheme) {
    let res = if dev.backend.has_feature(FeatureId::ONBOARD_PROFILES)
        && matches!(dev.backend.get_onboard_mode(), Ok(OnboardMode::Onboard))
    {
        dev.backend.set_current_dpi_index(stage_index)
    } else if dev.backend.has_feature(FeatureId::EXTENDED_ADJUSTABLE_DPI)
        || dev.backend.has_feature(FeatureId::ADJUSTABLE_DPI)
    {
        if let Some(stage) = dev.panel.dpi.as_ref().and_then(DpiConfig::current) {
            dev.backend.set_dpi(stage)
        } else {
            Ok(())
        }
    } else {
        Ok(())
    };
    match res {
        Ok(()) | Err(DomainError::UnsupportedFeature(_)) => {
            if !dev.panel.is_read_only {
                dev.panel.safety_banner = None;
            }
            dev.panel.sync_committed_snapshot();
        }
        Err(err) => {
            dev.panel.safety_banner = Some(SafetyBanner {
                severity: BannerSeverity::Error,
                title: "DPI update failed".to_string(),
                detail: err.to_string(),
                accent_color: theme.colors.danger,
            });
        }
    }
}

fn sync_lighting_live(dev: &mut ManagedDevice, theme: &DesignTheme) {
    let configs: Vec<LightingConfig> = dev.panel.lighting.clone();
    let mut failed = None;
    for cfg in &configs {
        if let Err(err) = dev.backend.set_lighting(cfg) {
            failed = Some(err);
            break;
        }
    }
    match failed {
        None => {
            if !dev.panel.is_read_only {
                dev.panel.safety_banner = None;
            }
            dev.panel.sync_committed_snapshot();
        }
        Some(err) => {
            dev.panel.safety_banner = Some(SafetyBanner {
                severity: BannerSeverity::Error,
                title: "Lighting update failed".to_string(),
                detail: err.to_string(),
                accent_color: theme.colors.danger,
            });
        }
    }
}

fn current_lighting_color(lighting: &[LightingConfig]) -> RgbColor {
    match lighting.first().map(|z| z.effect) {
        Some(LightingEffect::Static { color } | LightingEffect::Breathing { color, .. }) => color,
        _ => RgbColor::new(127, 212, 255),
    }
}

/// Formats a clean uppercase hardware identity pill (`USB 046D:0AAA`), appending `· Slot N`
/// only for multi-device receiver slots (`0x01..=0x06`).
#[must_use]
pub fn format_identity_pill(usb_id: &str, dev_idx: u8) -> String {
    let upper = usb_id.to_ascii_uppercase();
    if (0x01..=0x06).contains(&dev_idx) {
        format!("USB {upper} · Slot {dev_idx}")
    } else {
        format!("USB {upper}")
    }
}

/// Human-readable label for a [`ButtonAction`].
#[must_use]
pub fn format_button_action(action: Option<&ButtonAction>) -> String {
    match action {
        None | Some(ButtonAction::Default) => "Default".to_string(),
        Some(ButtonAction::Disabled) => "Disabled".to_string(),
        Some(ButtonAction::MouseButton(btn)) => format!("Mouse Button {btn}"),
        Some(ButtonAction::KeyCombo { modifiers, usage }) => {
            format!("Key Combo (0x{modifiers:02X}+0x{usage:02X})")
        }
        Some(ButtonAction::ConsumerControl(usage)) => format!("Media (0x{usage:04X})"),
        Some(ButtonAction::MacroRef(name)) => format!("Macro: {name}"),
        Some(ButtonAction::DpiCycle) => "DPI Cycle".to_string(),
        Some(ButtonAction::DpiShift) => "DPI Shift".to_string(),
        Some(ButtonAction::DpiUp) => "DPI Up".to_string(),
        Some(ButtonAction::DpiDown) => "DPI Down".to_string(),
        Some(ButtonAction::ProfileCycle) => "Profile Cycle".to_string(),
    }
}

fn build_mock_mouse_slot(
    slot: u8,
    name: &str,
    active_dpi: u16,
    rate: PollingRate,
) -> OnboardProfile {
    let stages = vec![
        DpiStage::symmetric(0, 400).unwrap_or(DpiStage {
            index: 0,
            x: 400,
            y: 400,
        }),
        DpiStage::symmetric(1, active_dpi).unwrap_or(DpiStage {
            index: 1,
            x: 800,
            y: 800,
        }),
        DpiStage::symmetric(2, 1600).unwrap_or(DpiStage {
            index: 2,
            x: 1600,
            y: 1600,
        }),
        DpiStage::symmetric(3, 3200).unwrap_or(DpiStage {
            index: 3,
            x: 3200,
            y: 3200,
        }),
    ];
    let mut profile = OnboardProfile::new(slot, name.to_string());
    profile.dpi = DpiConfig::new(1, stages).ok();
    profile.polling_rate = Some(rate);
    profile.button_mappings = vec![ButtonMapping {
        control_id: MouseZone::G5.control_id(),
        action: ButtonAction::DpiCycle,
        diverted: false,
    }];
    profile
}

fn build_mock_keyboard_slot(
    slot: u8,
    name: &str,
    effect: LightingEffect,
    brightness: u8,
) -> OnboardProfile {
    let mut profile = OnboardProfile::new(slot, name.to_string());
    if let Ok(cfg) = LightingConfig::new(0, effect, brightness) {
        profile.lighting.push(cfg);
    }
    profile.button_mappings = vec![
        ButtonMapping {
            control_id: 0x0102,
            action: ButtonAction::MacroRef("Build".to_string()),
            diverted: false,
        },
        ButtonMapping {
            control_id: 0x0124,
            action: ButtonAction::KeyCombo {
                modifiers: 0x01,
                usage: 0x1A,
            },
            diverted: false,
        },
    ];
    profile
}

fn sync_selected_slot(dev: &mut ManagedDevice, slot: u8, theme: &DesignTheme) -> bool {
    if dev.panel.is_read_only {
        return false;
    }
    if !dev.backend.has_feature(FeatureId::ONBOARD_PROFILES) {
        return true;
    }
    if !matches!(dev.backend.get_onboard_mode(), Ok(OnboardMode::Onboard)) {
        return true;
    }
    let Some(sector) = dev
        .backend
        .read_onboard_description()
        .ok()
        .and_then(|d| d.validate_profile_sector(slot).ok())
    else {
        return true;
    };
    match dev.backend.set_current_profile_sector(sector) {
        Ok(()) => {
            if !dev.panel.is_read_only {
                dev.panel.safety_banner = None;
            }
            true
        }
        Err(DomainError::UnsupportedFeature(_)) => true,
        Err(err) => {
            dev.panel.safety_banner = Some(SafetyBanner {
                severity: BannerSeverity::Error,
                title: "Profile switch failed".to_string(),
                detail: err.to_string(),
                accent_color: theme.colors.danger,
            });
            false
        }
    }
}

fn disambiguate_device_id(base_id: &str, existing: &[ManagedDevice]) -> String {
    if !existing.iter().any(|d| d.summary.id == base_id) {
        return base_id.to_string();
    }
    let mut suffix = 2u32;
    loop {
        let candidate = format!("{base_id}-{suffix}");
        if !existing.iter().any(|d| d.summary.id == candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn build_managed_device_from_session<T: HidTransport>(
    mut session: DeviceSession<T>,
    existing: &[ManagedDevice],
    backup_store: &dyn OnboardBackupStore,
    custom_themes: &[CustomPerKeyTheme],
    theme: &DesignTheme,
    wrap_backend: impl FnOnce(DeviceSession<T>) -> DeviceBackend,
) -> ManagedDevice {
    let dev_idx = session.transport().device_index();
    let discover_err = session.discover().err();
    let mut info = if discover_err.is_none() {
        session.identify_device()
    } else {
        session.device_info().clone()
    };
    info.id = disambiguate_device_id(&info.id, existing);

    let (battery, sidetone, slots, active_slot, ext_dpi, headset_eq, auto_power_off) =
        if discover_err.is_none() {
            let battery = session.read_battery().ok();
            let sidetone = if session.features().index_of(FeatureId::SIDETONE).is_some() {
                session.read_sidetone().ok()
            } else {
                None
            };
            let ext_dpi = if session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some()
            {
                session.read_dpi_capabilities().ok().map(|caps| {
                    let lod = session
                        .read_dpi_state()
                        .ok()
                        .and_then(|st| LiftOffDistance::from_wire_byte(st.lod).ok());
                    (caps.supports_independent_y, caps.supports_lod, lod)
                })
            } else {
                None
            };
            let headset_eq = if session.features().index_of(FeatureId::EQUALIZER).is_some() {
                session.read_equalizer().ok()
            } else {
                None
            };
            let auto_power_off = if session
                .features()
                .get(FeatureId::ADC_MEASUREMENT)
                .is_some_and(|e| {
                    e.version >= hidpp::codec::auto_power_off::MIN_AUTO_POWER_OFF_VERSION
                }) {
                session.read_auto_power_off().ok()
            } else {
                None
            };
            let live_dpi = if session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some()
                || session
                    .features()
                    .index_of(FeatureId::ADJUSTABLE_DPI)
                    .is_some()
            {
                session.read_dpi().ok()
            } else {
                None
            };
            let live_rate = if session
                .features()
                .index_of(FeatureId::EXTENDED_REPORT_RATE)
                .is_some()
                || session
                    .features()
                    .index_of(FeatureId::REPORT_RATE)
                    .is_some()
            {
                session.read_polling_rate().ok()
            } else {
                None
            };
            let lighting_zones = if session
                .features()
                .index_of(FeatureId::RGB_EFFECTS)
                .is_some()
                || session.features().index_of(FeatureId::COLOR_LEDS).is_some()
            {
                session.discover_lighting_zones().ok()
            } else {
                None
            };
            let default_zone_id = lighting_zones
                .as_ref()
                .and_then(|zones| zones.first())
                .map_or(0, |z| z.zone_id);
            let default_lighting = info.supports(DeviceCapability::RgbLighting).then(|| {
                LightingConfig::new(
                    default_zone_id,
                    LightingEffect::Static {
                        color: RgbColor::new(127, 212, 255),
                    },
                    65,
                )
                .ok()
            });

            let mut slots = Vec::new();
            let mut active_slot = 0u8;
            if session
                .features()
                .index_of(FeatureId::ONBOARD_PROFILES)
                .is_some()
            {
                if let Ok(desc) = session.read_onboard_description() {
                    for slot_idx in 0..desc.profile_count.min(5) {
                        if let Ok((_raw, profile)) = session.read_onboard_profile(slot_idx) {
                            slots.push(profile);
                        }
                    }
                }
                if !slots.is_empty() {
                    if let Ok(sector) = session.get_current_profile_sector() {
                        active_slot = ((sector & 0x00FF) as u8)
                            .checked_sub(1)
                            .filter(|desired| slots.iter().any(|s| s.slot == *desired))
                            .unwrap_or(slots[0].slot);
                    } else {
                        active_slot = slots[0].slot;
                    }
                }
            }

            if slots.is_empty()
                && (info.supports(DeviceCapability::Dpi)
                    || info.supports(DeviceCapability::PollingRate)
                    || info.supports(DeviceCapability::RgbLighting)
                    || info.supports(DeviceCapability::ProgrammableControls))
            {
                let mut live_profile = OnboardProfile::new(0, "Live Profile".to_string());
                live_profile.dpi = live_dpi;
                live_profile.polling_rate = live_rate;
                if let Some(Some(cfg)) = default_lighting {
                    live_profile.lighting.push(cfg);
                }
                slots.push(live_profile);
                active_slot = 0;
            } else {
                for slot in &mut slots {
                    if slot.dpi.is_none() && slot.slot == active_slot {
                        slot.dpi.clone_from(&live_dpi);
                    }
                    if slot.polling_rate.is_none() && slot.slot == active_slot {
                        slot.polling_rate = live_rate;
                    }
                    if slot.lighting.is_empty() {
                        if let Some(Some(cfg)) = default_lighting {
                            slot.lighting.push(cfg);
                        }
                    }
                }
            }

            (
                battery,
                sidetone,
                slots,
                active_slot,
                ext_dpi,
                headset_eq,
                auto_power_off,
            )
        } else {
            (None, None, Vec::new(), 0, None, None, None)
        };

    let ro_reason = session
        .read_only_reason()
        .map(str::to_string)
        .or_else(|| discover_err.as_ref().map(ToString::to_string));
    let protocol_guard_label = if let Some(reason) = &ro_reason {
        format_fail_closed_guard(reason)
    } else if let Some(ver) = session.protocol_version() {
        format!("HID++ {}.{} verified", ver.major, ver.minor)
    } else {
        "HID++ 2.0 packet length checked".to_string()
    };
    let is_read_only = ro_reason.is_some();
    let identity_pill = format_identity_pill(&info.usb_id.to_string(), dev_idx);
    let mut panel =
        ControlPanelState::from_device(&info, slots, active_slot, sidetone, ro_reason, theme);
    if let Some((ind_y, supports_lod, lod)) = ext_dpi {
        panel.hydrate_extended_dpi(ind_y, supports_lod, lod);
    }
    if let Some(eq) = headset_eq {
        panel.hydrate_headset_eq(eq);
    }
    if let Some(timeout) = auto_power_off {
        panel.hydrate_auto_power_off(timeout);
    }
    if session
        .features()
        .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
        .is_some()
        || session
            .features()
            .index_of(FeatureId::DISABLE_KEYS)
            .is_some()
    {
        let gm = session
            .read_game_mode()
            .unwrap_or_else(|_| GameModeConfig::off());
        panel.hydrate_game_mode(gm);
    }
    if session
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
            .is_some()
    {
        if let Ok(state) = session.read_fn_inversion(None) {
            panel.hydrate_fn_inversion(state);
        }
    }
    let mut onboard_profile_count = 5u8;
    if session
        .features()
        .index_of(FeatureId::ONBOARD_PROFILES)
        .is_some()
    {
        if let Ok(desc) = session.read_onboard_description() {
            onboard_profile_count = desc.profile_count;
            panel.macro_sector = u16::from(desc.profile_count) + 1;
        }
    }
    if panel.supports_per_key_rgb {
        panel.set_custom_themes(custom_themes.to_vec());
    }
    if let Ok(backups) = backup_store.list_backups(&info.id) {
        panel.set_backup_entries(filter_profile_backups(backups, onboard_profile_count));
    }
    let summary =
        DeviceSummaryView::from_device(&info, battery, is_read_only, theme).with_sidetone(sidetone);
    let angle_snapping = if discover_err.is_none()
        && session
            .features()
            .index_of(FeatureId::ANGLE_SNAPPING)
            .is_some()
    {
        session.read_angle_snapping().ok()
    } else {
        None
    };
    let smart_shift = if discover_err.is_none()
        && (session
            .features()
            .index_of(FeatureId::SMART_SHIFT_ENHANCED)
            .is_some()
            || session
                .features()
                .index_of(FeatureId::SMART_SHIFT)
                .is_some())
    {
        session.read_smart_shift().ok()
    } else {
        None
    };
    let supports_m_keys = discover_err.is_none()
        && session.features().index_of(FeatureId::MKEYS).is_some()
        && session.read_mkey_count().map_or(true, |count| count > 0);
    let initial_onboard_mode = if discover_err.is_none()
        && !is_read_only
        && session
            .features()
            .index_of(FeatureId::ONBOARD_PROFILES)
            .is_some()
    {
        session.get_onboard_mode().ok()
    } else {
        None
    };
    let mut parity = DeviceParityState::for_device(
        &info.id,
        info.kind,
        panel.dpi.as_ref(),
        panel.supports_lod,
        panel.lod,
        is_read_only,
        panel.read_only_reason.clone(),
        false,
    );
    parity.advanced_sensor.angle_snapping = angle_snapping;
    parity.advanced_sensor.smart_shift = smart_shift;
    parity.keyboard.supports_m_keys = supports_m_keys;
    if let Some(first) = parity.software_profiles.first_mut() {
        first.angle_snapping = angle_snapping;
        first.smart_shift = smart_shift;
    }
    if let Some(mode) = initial_onboard_mode {
        let ui_mode = match mode {
            OnboardMode::Host => ui::OperatingMode::Host,
            OnboardMode::Onboard => ui::OperatingMode::Onboard,
        };
        let _ = parity.profile_bar.set_operating_mode(ui_mode);
        parity.macro_builder.host_mode = ui_mode == ui::OperatingMode::Host;
    }

    ManagedDevice {
        summary,
        panel,
        battery,
        protocol_guard_label,
        identity_pill,
        parity,
        backend: wrap_backend(session),
    }
}

fn filter_profile_backups(backups: Vec<ProfileBackup>, profile_count: u8) -> Vec<ProfileBackup> {
    backups
        .into_iter()
        .filter(|b| b.slot < profile_count)
        .collect()
}

fn device_profile_count(backend: &mut DeviceBackend) -> u8 {
    if backend.has_feature(FeatureId::ONBOARD_PROFILES) {
        backend
            .read_onboard_description()
            .ok()
            .map_or(5, |d| d.profile_count)
    } else {
        5
    }
}

fn format_fail_closed_guard(reason: &str) -> String {
    if let Some(hex) = extract_feature_hex(reason) {
        format!("Fail-closed ({hex})")
    } else {
        "Fail-closed (HID++ unverified)".to_string()
    }
}

fn extract_feature_hex(reason: &str) -> Option<&str> {
    let bytes = reason.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
            let start = i + 2;
            let mut end = start;
            while end < bytes.len() && end - start < 4 && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end > start {
                return Some(&reason[i..end]);
            }
        }
        i += 1;
    }
    None
}

fn seed_mock_auto_switch_config() -> AutoSwitchConfig {
    let mut config = AutoSwitchConfig::default();
    if let Ok(mut cs2) = AppProfileRule::new(
        "cs2",
        "cs2.exe",
        "Counter-Strike 2",
        "g-pro-x-lightspeed",
        Some(1),
        DpiStage::symmetric(1, 400).ok(),
        Some(PollingRate::Hz2000),
        None,
        true,
    ) {
        cs2.target_software_profile_id = Some("fps-competitive".to_string());
        cs2.target_per_key_theme = Some("WASD Mint".to_string());
        cs2.target_eq_preset = Some(HeadsetEqPreset::FpsFootsteps);
        cs2.target_game_mode = Some(true);
        let _ = config.upsert_rule(cs2);
    }
    if let Ok(mut obs) = AppProfileRule::new(
        "obs",
        "obs64.exe",
        "OBS Studio",
        "g-pro-x-lightspeed",
        Some(0),
        DpiStage::symmetric(1, 800).ok(),
        Some(PollingRate::Hz1000),
        None,
        true,
    ) {
        obs.target_software_profile_id = Some("streaming-studio".to_string());
        obs.target_per_key_theme = Some("Stream Amber".to_string());
        obs.target_eq_preset = Some(HeadsetEqPreset::VoiceClarity);
        let _ = config.upsert_rule(obs);
    }
    if let Ok(mut vscode) = AppProfileRule::new(
        "vscode",
        "code.exe",
        "VS Code",
        "g-pro-x-lightspeed",
        Some(0),
        DpiStage::symmetric(1, 800).ok(),
        Some(PollingRate::Hz1000),
        None,
        true,
    ) {
        vscode.target_software_profile_id = Some("desktop-quiet".to_string());
        let _ = config.upsert_rule(vscode);
    }
    config
}

fn apply_battery_to_summary(
    summary: &mut DeviceSummaryView,
    status: BatteryStatus,
    theme: &DesignTheme,
) {
    let label = match status.charging_state {
        ChargingState::Discharging => format!("{}%", status.percentage),
        ChargingState::Charging | ChargingState::SlowRecharge => {
            format!("{}% · Charging", status.percentage)
        }
        ChargingState::AlmostFull => format!("{}% · Almost full", status.percentage),
        ChargingState::Full => format!("{}% · Full", status.percentage),
        ChargingState::Error => format!("{}% · Fault", status.percentage),
    };
    let color = if status.percentage <= 15 {
        theme.colors.danger
    } else if status.percentage <= 30 {
        theme.colors.warning
    } else {
        theme.colors.success
    };
    summary.battery_percentage = Some(status.percentage);
    summary.battery_label = Some(label.clone());
    summary.battery_color = Some(color);
    if !summary.is_read_only {
        summary.metric_label = label;
        summary.status_color = color;
    }
}

fn apply_stage_to_panel(dev: &mut ManagedDevice, stage: DpiStage) -> bool {
    let next_cfg = if let Some(mut cfg) = dev.panel.dpi.clone() {
        if let Some(existing) = cfg.stages.iter_mut().find(|s| s.index == stage.index) {
            *existing = stage;
        } else {
            cfg.stages.push(stage);
        }
        cfg.active_stage = stage.index;
        DpiConfig::new(cfg.active_stage, cfg.stages)
    } else {
        DpiConfig::new(stage.index, vec![stage])
    };
    match next_cfg {
        Ok(cfg) => dev.panel.set_dpi(cfg).is_ok(),
        Err(_) => false,
    }
}

fn set_auto_switch_error_banner(
    dev: &mut ManagedDevice,
    title: &str,
    err: &DomainError,
    theme: &DesignTheme,
) {
    if !dev.panel.is_read_only {
        dev.panel.safety_banner = Some(SafetyBanner {
            severity: BannerSeverity::Error,
            title: title.to_string(),
            detail: err.to_string(),
            accent_color: theme.colors.danger,
        });
    }
}

fn apply_rule_to_device(dev: &mut ManagedDevice, rule: &AppProfileRule, theme: &DesignTheme) {
    if dev.panel.is_read_only || dev.summary.is_read_only {
        return;
    }
    let was_dirty = dev.panel.is_dirty;
    let has_dpi = dev.backend.has_feature(FeatureId::EXTENDED_ADJUSTABLE_DPI)
        || dev.backend.has_feature(FeatureId::ADJUSTABLE_DPI);
    let has_rate = dev.backend.has_feature(FeatureId::EXTENDED_REPORT_RATE)
        || dev.backend.has_feature(FeatureId::REPORT_RATE);
    let has_lighting = dev.backend.has_feature(FeatureId::RGB_EFFECTS)
        || dev.backend.has_feature(FeatureId::COLOR_LEDS);

    if let Some(slot) = rule.target_slot {
        if dev.panel.select_slot(slot).is_ok() {
            let _ = sync_selected_slot(dev, slot, theme);
        }
    }
    if let Some(stage) = rule.target_dpi {
        if apply_stage_to_panel(dev, stage) && has_dpi {
            if let Err(err) = dev.backend.set_dpi(stage) {
                set_auto_switch_error_banner(dev, "Auto-switch DPI failed", &err, theme);
            }
        }
    }
    if let Some(rate) = rule.target_polling_rate {
        if dev.panel.set_polling_rate(rate).is_ok() && has_rate {
            if let Err(err) = dev.backend.set_polling_rate(rate) {
                set_auto_switch_error_banner(dev, "Auto-switch polling failed", &err, theme);
            }
        }
    }
    if let Some(cfg) = rule.target_lighting {
        if dev.panel.set_lighting(vec![cfg]).is_ok() && has_lighting {
            if let Err(err) = dev.backend.set_lighting(&cfg) {
                set_auto_switch_error_banner(dev, "Auto-switch lighting failed", &err, theme);
            }
        }
    }
    if !was_dirty {
        dev.panel.sync_committed_snapshot();
    }
}

fn restore_device_baseline(
    dev: &mut ManagedDevice,
    baseline: &AutoSwitchBaseline,
    theme: &DesignTheme,
) {
    if dev.panel.is_read_only || dev.summary.is_read_only {
        return;
    }
    let was_dirty = dev.panel.is_dirty;
    let has_dpi = dev.backend.has_feature(FeatureId::EXTENDED_ADJUSTABLE_DPI)
        || dev.backend.has_feature(FeatureId::ADJUSTABLE_DPI);
    let has_rate = dev.backend.has_feature(FeatureId::EXTENDED_REPORT_RATE)
        || dev.backend.has_feature(FeatureId::REPORT_RATE);
    let has_lighting = dev.backend.has_feature(FeatureId::RGB_EFFECTS)
        || dev.backend.has_feature(FeatureId::COLOR_LEDS);

    if let Some(slot) = baseline.slot {
        if dev.panel.select_slot(slot).is_ok() {
            let _ = sync_selected_slot(dev, slot, theme);
        }
    }
    if let Some(dpi_cfg) = &baseline.dpi {
        if dev.panel.set_dpi(dpi_cfg.clone()).is_ok() && has_dpi {
            if let Some(stage) = dpi_cfg.current() {
                if let Err(err) = dev.backend.set_dpi(stage) {
                    set_auto_switch_error_banner(
                        dev,
                        "Auto-switch DPI restore failed",
                        &err,
                        theme,
                    );
                }
            }
        }
    }
    if let Some(rate) = baseline.polling_rate {
        if dev.panel.set_polling_rate(rate).is_ok() && has_rate {
            if let Err(err) = dev.backend.set_polling_rate(rate) {
                set_auto_switch_error_banner(
                    dev,
                    "Auto-switch polling restore failed",
                    &err,
                    theme,
                );
            }
        }
    }
    if !baseline.lighting.is_empty()
        && dev.panel.set_lighting(baseline.lighting.clone()).is_ok()
        && has_lighting
    {
        for cfg in &baseline.lighting {
            if let Err(err) = dev.backend.set_lighting(cfg) {
                set_auto_switch_error_banner(
                    dev,
                    "Auto-switch lighting restore failed",
                    &err,
                    theme,
                );
            }
        }
    }
    if !was_dirty {
        dev.panel.sync_committed_snapshot();
    }
}

pub(crate) fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn format_utc_hhmm(epoch_secs: u64) -> String {
    let day_secs = epoch_secs % 86_400;
    let hour = day_secs / 3_600;
    let minute = (day_secs % 3_600) / 60;
    format!("{hour:02}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{execute_cli, parse_args, SessionCliBackend, EXIT_OK};
    use crate::selftest::profiles;
    use domain::UsbId;
    use hid_windows::{VirtualHidBus, VirtualUsbDevice};

    #[test]
    fn receiver_backup_device_id_scoped_to_canonical_id_for_workbench_and_cli() {
        let mut bus = VirtualHidBus::new();
        bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
            UsbId::logitech(0xC54D),
            0xDEAD_C54D,
        ));
        let iface = &bus.enumerate_interfaces()[0];

        let mut rx = VirtualReceiverFirmware::lightspeed_20b();
        rx.attach_slot(0x01, profiles::g_pro_x_superlight_2());
        let transport = VirtualHidTransport::open(iface, 0x01, rx).expect("open virtual rx");
        let transport_id = transport.device_info().id.clone();

        let mut controller = WorkbenchController::new_mock();
        controller.devices.clear();
        controller.selected_device_id = None;
        controller.set_backup_store(Box::new(InMemoryBackupStore::new()));
        controller.add_hydrated_virtual_session(DeviceSession::new(transport));

        let canonical_id = controller
            .active_device()
            .expect("hydrated sl2")
            .summary
            .id
            .clone();
        assert_ne!(
            canonical_id, transport_id,
            "test requires receiver transport id to differ from canonical device id"
        );

        controller
            .active_device_mut()
            .unwrap()
            .panel
            .set_polling_rate(PollingRate::Hz4000)
            .expect("4kHz supported");
        controller.commit_active_onboard();

        let after_commit = controller.active_device().expect("sl2");
        assert!(!after_commit.panel.is_dirty);
        assert_eq!(after_commit.panel.backup_history.entries.len(), 1);
        assert!(after_commit.panel.backup_history.can_restore);

        controller.restore_latest_backup();
        let after_restore = controller.active_device().expect("sl2");
        assert!(
            after_restore.panel.backup_history.entries.len() >= 2,
            "restore must save pre-restore safety backup under canonical id"
        );
        assert!(
            after_restore
                .panel
                .backup_history
                .status_message
                .as_deref()
                .is_some_and(|m| m.contains("Restored slot 1")),
            "unexpected status message: {:?}",
            after_restore.panel.backup_history.status_message
        );

        let mut rx_cli = VirtualReceiverFirmware::lightspeed_20b();
        rx_cli.attach_slot(0x01, profiles::g_pro_x_superlight_2());
        let cli_transport = VirtualHidTransport::open(iface, 0x01, rx_cli).expect("open cli rx");
        let mut cli_session = DeviceSession::new(cli_transport);
        cli_session.discover().expect("discover");
        let (raw, prof) = cli_session.read_onboard_profile(0).expect("read slot 0");
        let cli_seed = ProfileBackup {
            device_id: canonical_id.clone(),
            slot: 0,
            captured_at_epoch_secs: 1_735_230_120,
            profile: prof,
            raw_payload_hex: onboard_profiles::to_lower_hex(&raw),
        };
        let mut cli_store = InMemoryBackupStore::new();
        cli_store.save_backup(&cli_seed).expect("seed backup");
        let mut cli_backend = SessionCliBackend::from_sessions_with_backup_store(
            "virtual",
            vec![cli_session],
            Box::new(cli_store),
        );

        let list_out = execute_cli(
            &parse_args(&["backups", "--json"]).unwrap(),
            &mut cli_backend,
        );
        assert_eq!(list_out.exit_code, EXIT_OK);
        assert!(list_out.stdout.contains(&canonical_id));

        let restore_out = execute_cli(
            &parse_args(&["restore-backup", "--slot", "1", "--json"]).unwrap(),
            &mut cli_backend,
        );
        assert_eq!(restore_out.exit_code, EXIT_OK, "{}", restore_out.stdout);
        let list_after = execute_cli(
            &parse_args(&["backups", "--json"]).unwrap(),
            &mut cli_backend,
        );
        let parsed = data::parse_json(&list_after.stdout).expect("valid backups json");
        let count = parsed
            .get("backups")
            .and_then(data::JsonValue::as_array)
            .map(<[data::JsonValue]>::len);
        assert_eq!(count, Some(2));
    }
}
