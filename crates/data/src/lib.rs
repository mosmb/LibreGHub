//! Local JSON persistence for LibreGHub profiles and onboard backups.

pub mod app_preferences;
pub mod audio_bridge;
pub mod auto_switch_json;
pub mod file_auto_switch_store;
pub mod file_backup_store;
pub mod file_preferences_store;
pub mod file_profile_repository;
pub mod file_software_profile_store;
pub mod ghub_import;
pub mod in_memory_auto_switch_store;
pub mod in_memory_backup_store;
pub mod in_memory_software_profile_store;
pub mod json_parser;
pub mod json_serializer;
pub mod json_value;
pub mod path_safety;
pub mod per_key_theme_json;
pub mod per_key_theme_store;
pub mod platform_paths;
pub mod preferences_json;
pub mod profile_json;
pub mod profile_transfer;
pub mod software_profile_json;

pub use app_preferences::AppPreferences;
pub use audio_bridge::{AudioBridgeExporter, AudioBridgeTarget};
pub use auto_switch_json::{deserialize_auto_switch_config, serialize_auto_switch_config};
pub use file_auto_switch_store::FileAutoSwitchStore;
pub use file_backup_store::FileBackupStore;
pub use file_preferences_store::{FilePreferencesStore, MAX_PREFERENCES_BYTES};
pub use file_profile_repository::FileProfileRepository;
pub use file_software_profile_store::{FileSoftwareProfileStore, MAX_SOFTWARE_PROFILES_BYTES};
pub use ghub_import::{
    default_ghub_settings_db_path, import_settings_db, import_settings_db_full,
    import_settings_json, import_settings_json_full,
};
pub use in_memory_auto_switch_store::InMemoryAutoSwitchStore;
pub use in_memory_backup_store::InMemoryBackupStore;
pub use in_memory_software_profile_store::InMemorySoftwareProfileStore;
pub use json_parser::parse_json;
pub use json_serializer::serialize_json;
pub use json_value::JsonValue;
pub use path_safety::write_file_atomic;
pub use per_key_theme_json::{deserialize_per_key_themes, serialize_per_key_themes};
pub use per_key_theme_store::{FilePerKeyThemeStore, MAX_PER_KEY_THEMES_BYTES};
pub use platform_paths::{
    default_audio_bridge_dir, default_auto_switch_path, default_backups_dir,
    default_libreghub_data_dir, default_per_key_themes_path, default_preferences_path,
    default_profiles_export_dir, default_software_profiles_path, resolve_data_dir,
};
pub use preferences_json::{deserialize_app_preferences, serialize_app_preferences};
pub use profile_json::{backup_from_json, backup_to_json, profile_from_json, profile_to_json};
pub use profile_transfer::{
    export_profile_to_file, export_profile_to_json, import_profile_from_file,
    import_profile_from_json, validate_backup_for_restore, MAX_PROFILE_TRANSFER_BYTES,
    PROFILE_TRANSFER_SCHEMA,
};
pub use software_profile_json::{
    deserialize_software_profiles, serialize_software_profiles, software_profile_from_json,
    software_profile_to_json, SOFTWARE_PROFILES_SCHEMA_VERSION,
};
