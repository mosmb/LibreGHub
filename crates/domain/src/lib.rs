//! Pure domain models, invariants, and ports for LibreGHub.

pub mod acoustic_dsp;
pub mod app_profile_rule;
pub mod assignment_action;
pub mod auto_power_off;
pub mod auto_switch_config;
pub mod auto_switch_store;
pub mod battery_alert;
pub mod battery_estimate;
pub mod battery_status;
pub mod bug_report;
pub mod button_action;
pub mod button_mapping;
pub mod charging_state;
pub mod connection_mode;
pub mod custom_per_key_theme;
pub mod device_capability;
pub mod device_info;
pub mod device_kind;
pub mod domain_error;
pub mod dpi_config;
pub mod dpi_stage;
pub mod extended_lighting;
pub mod fn_inversion;
pub mod full_import_report;
pub mod game_mode;
pub mod headset_eq;
pub mod import_report;
pub mod import_warning;
pub mod imported_profile;
pub mod key_led_color;
pub mod keyboard_layout;
pub mod lift_off_distance;
pub mod lighting_config;
pub mod lighting_effect;
pub mod lighting_sync;
pub mod macro_definition;
pub mod macro_step;
pub mod onboard_backup_store;
pub mod onboard_profile;
pub mod per_key_lighting;
pub mod per_key_preset;
pub mod polling_rate;
pub mod profile_backup;
pub mod profile_repository;
pub mod rgb_color;
pub mod semver;
pub mod sidetone_level;
pub mod smart_shift;
pub mod software_macro;
pub mod software_profile;
pub mod software_profile_store;
pub mod usb_id;

pub use acoustic_dsp::{AcousticDspPreset, STANDARD_EQ_FREQUENCIES_HZ};
pub use app_profile_rule::{normalize_process_name, AppProfileRule};
pub use assignment_action::{AssignmentAction, AssignmentBinding};
pub use auto_power_off::AutoPowerOffTimeout;
pub use auto_switch_config::AutoSwitchConfig;
pub use auto_switch_store::AutoSwitchStore;
pub use battery_alert::{BatteryAlertConfig, BatteryAlertEvent, BatteryAlertTracker};
pub use battery_estimate::{estimate_battery_hours, BatteryTimeEstimate};
pub use battery_status::BatteryStatus;
pub use bug_report::{
    redact_report_text, BugReport, BugReportCapabilities, BugReportDevice, BugReportFeature,
    BugReportOnboardDescription, REDACTED_TOKEN,
};
pub use button_action::ButtonAction;
pub use button_mapping::ButtonMapping;
pub use charging_state::ChargingState;
pub use connection_mode::ConnectionMode;
pub use custom_per_key_theme::CustomPerKeyTheme;
pub use device_capability::DeviceCapability;
pub use device_info::DeviceInfo;
pub use device_kind::DeviceKind;
pub use domain_error::DomainError;
pub use dpi_config::DpiConfig;
pub use dpi_stage::DpiStage;
pub use extended_lighting::{ExtendedLightingEffect, WaveDirection, ZoneLightingConfig};
pub use fn_inversion::FnInversionState;
pub use full_import_report::{FullImportReport, ImportedHeadsetEq, ImportedPerKeyLayout};
pub use game_mode::{
    GameModeConfig, GAME_MODE_ALL_KNOWN_MASK, GAME_MODE_CAPS_LOCK, GAME_MODE_INSERT,
    GAME_MODE_NUM_LOCK, GAME_MODE_SCROLL_LOCK, GAME_MODE_WINDOWS,
};
pub use headset_eq::{HeadsetEqBand, HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset};
pub use import_report::ImportReport;
pub use import_warning::{ImportWarning, ImportWarningCode};
pub use imported_profile::ImportedProfile;
pub use key_led_color::{
    expand_key_group, format_key_code, key_name, parse_key_code, parse_key_selector,
    tkl_matrix_keys, validate_key_code, KeyLedColor,
};
pub use keyboard_layout::KeyboardLayout;
pub use lift_off_distance::LiftOffDistance;
pub use lighting_config::LightingConfig;
pub use lighting_effect::LightingEffect;
pub use lighting_sync::{LightingSyncDeviceResult, LightingSyncOutcome, LightingSyncReport};
pub use macro_definition::MacroDefinition;
pub use macro_step::MacroStep;
pub use onboard_backup_store::OnboardBackupStore;
pub use onboard_profile::OnboardProfile;
pub use per_key_lighting::PerKeyLightingFrame;
pub use per_key_preset::PerKeyPreset;
pub use polling_rate::PollingRate;
pub use profile_backup::ProfileBackup;
pub use profile_repository::ProfileRepository;
pub use rgb_color::RgbColor;
pub use semver::{
    validate_release_url, PreReleaseId, SemVer, UpdateStatus, PINNED_RELEASES_TAG_PREFIX,
};
pub use sidetone_level::SidetoneLevel;
pub use smart_shift::{SmartShiftConfig, SmartShiftMode};
pub use software_macro::{MacroPlaybackMode, SoftwareMacro};
pub use software_profile::SoftwareProfile;
pub use software_profile_store::SoftwareProfileStore;
pub use usb_id::UsbId;
