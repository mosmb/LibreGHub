//! Portable JSON profile export/import and onboard backup restore validation.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use domain::{DomainError, OnboardProfile, ProfileBackup};

use crate::path_safety::write_file_atomic;
use crate::{
    backup_from_json, parse_json, profile_from_json, profile_to_json, serialize_json, JsonValue,
};

/// Schema tag emitted for portable LibreGHub profile export envelopes.
pub const PROFILE_TRANSFER_SCHEMA: &str = "libreghub-profile-v1";
/// Maximum accepted size for imported portable profile or backup JSON documents (256 KiB).
pub const MAX_PROFILE_TRANSFER_BYTES: usize = 256 * 1024;

/// Serializes an [`OnboardProfile`] and its target `device_id` into a versioned JSON envelope.
#[must_use]
pub fn export_profile_to_json(device_id: &str, profile: &OnboardProfile) -> String {
    let envelope = JsonValue::Object(vec![
        (
            "schema".into(),
            JsonValue::String(PROFILE_TRANSFER_SCHEMA.into()),
        ),
        ("device_id".into(), JsonValue::String(device_id.into())),
        ("profile".into(), profile_to_json(profile)),
    ]);
    serialize_json(&envelope)
}

/// Parses a portable profile JSON envelope (`libreghub-profile-v1`) or raw [`ProfileBackup`] JSON.
pub fn import_profile_from_json(raw: &str) -> Result<(String, OnboardProfile), DomainError> {
    if raw.len() > MAX_PROFILE_TRANSFER_BYTES {
        return Err(DomainError::Storage(format!(
            "profile JSON exceeds maximum size of {MAX_PROFILE_TRANSFER_BYTES} bytes (got {})",
            raw.len()
        )));
    }
    let json = parse_json(raw)?;
    if let Some(schema_val) = json.get("schema") {
        let schema = schema_val.as_str().ok_or_else(|| {
            DomainError::Storage("profile 'schema' field must be a string".into())
        })?;
        if schema != PROFILE_TRANSFER_SCHEMA {
            return Err(DomainError::Storage(format!(
                "unsupported profile transfer schema '{schema}'; expected '{PROFILE_TRANSFER_SCHEMA}'"
            )));
        }
        let device_id = json
            .get("device_id")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| DomainError::Storage("missing non-empty 'device_id' string".into()))?
            .to_string();
        let profile_val = json
            .get("profile")
            .ok_or_else(|| DomainError::Storage("missing 'profile' object".into()))?;
        let profile = profile_from_json(profile_val)?;
        Ok((device_id, profile))
    } else {
        let backup = backup_from_json(&json)?;
        if backup.device_id.trim().is_empty() {
            return Err(DomainError::Storage(
                "backup JSON has empty 'device_id'".into(),
            ));
        }
        if backup.slot != backup.profile.slot {
            return Err(DomainError::Validation(format!(
                "backup slot {} does not match embedded profile slot {}",
                backup.slot, backup.profile.slot
            )));
        }
        Ok((backup.device_id, backup.profile))
    }
}

/// Atomically exports a portable profile envelope JSON file to `path`.
pub fn export_profile_to_file(
    path: &Path,
    device_id: &str,
    profile: &OnboardProfile,
) -> Result<(), DomainError> {
    if device_id.trim().is_empty() {
        return Err(DomainError::Validation(
            "device_id must not be empty when exporting a profile".into(),
        ));
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|err| DomainError::Storage(format!("create export dir failed: {err}")))?;
    }
    let encoded = export_profile_to_json(device_id, profile);
    write_file_atomic(path, encoded.as_bytes(), DomainError::Storage)
}

/// Imports a portable profile or backup JSON file with a strict 256 KiB read cap.
pub fn import_profile_from_file(path: &Path) -> Result<(String, OnboardProfile), DomainError> {
    let file = File::open(path)
        .map_err(|err| DomainError::Storage(format!("open profile file failed: {err}")))?;
    let mut buf = Vec::new();
    let limit = (MAX_PROFILE_TRANSFER_BYTES + 1) as u64;
    file.take(limit)
        .read_to_end(&mut buf)
        .map_err(|err| DomainError::Storage(format!("read profile file failed: {err}")))?;
    if buf.len() > MAX_PROFILE_TRANSFER_BYTES {
        return Err(DomainError::Storage(format!(
            "profile file exceeds maximum size of {MAX_PROFILE_TRANSFER_BYTES} bytes"
        )));
    }
    let raw = String::from_utf8(buf)
        .map_err(|_| DomainError::Storage("profile file is not valid UTF-8".into()))?;
    import_profile_from_json(&raw)
}

/// Validates that a stored [`ProfileBackup`] safely matches `expected_device_id` before restore.
pub fn validate_backup_for_restore(
    backup: &ProfileBackup,
    expected_device_id: &str,
) -> Result<OnboardProfile, DomainError> {
    if expected_device_id.trim().is_empty() {
        return Err(DomainError::Validation(
            "expected device_id must not be empty".into(),
        ));
    }
    if backup.device_id != expected_device_id {
        return Err(DomainError::Validation(format!(
            "backup device_id '{}' does not match target device '{expected_device_id}'",
            backup.device_id
        )));
    }
    if backup.slot != backup.profile.slot {
        return Err(DomainError::Validation(format!(
            "backup slot {} does not match profile slot {}",
            backup.slot, backup.profile.slot
        )));
    }
    if backup.profile.name.trim().is_empty() {
        return Err(DomainError::Validation(
            "backup profile name must not be empty".into(),
        ));
    }
    Ok(backup.profile.clone())
}
