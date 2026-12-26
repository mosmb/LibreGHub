//! Local JSON persistence for LibreGHub profiles and onboard backups.

pub mod auto_switch_json;
pub mod file_auto_switch_store;
pub mod file_backup_store;
pub mod file_profile_repository;
pub mod ghub_import;
pub mod in_memory_auto_switch_store;
pub mod in_memory_backup_store;
pub mod json_parser;
pub mod json_serializer;
pub mod json_value;
pub(crate) mod path_safety;
pub mod profile_json;

pub use auto_switch_json::{deserialize_auto_switch_config, serialize_auto_switch_config};
pub use file_auto_switch_store::FileAutoSwitchStore;
pub use file_backup_store::FileBackupStore;
pub use file_profile_repository::FileProfileRepository;
pub use ghub_import::{default_ghub_settings_db_path, import_settings_db, import_settings_json};
pub use in_memory_auto_switch_store::InMemoryAutoSwitchStore;
pub use in_memory_backup_store::InMemoryBackupStore;
pub use json_parser::parse_json;
pub use json_serializer::serialize_json;
pub use json_value::JsonValue;
pub use profile_json::{backup_from_json, backup_to_json, profile_from_json, profile_to_json};
