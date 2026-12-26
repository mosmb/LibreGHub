//! Immutable backup snapshot captured before modifying onboard memory.

use crate::OnboardProfile;

/// Backup record persisted locally before any onboard profile write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileBackup {
    /// Device identifier matching [`crate::DeviceInfo::id`].
    pub device_id: String,
    /// Onboard slot index backed up.
    pub slot: u8,
    /// Unix epoch timestamp in seconds when the snapshot was captured.
    pub captured_at_epoch_secs: u64,
    /// Decoded onboard profile captured before modification.
    pub profile: OnboardProfile,
    /// Lowercase hex encoding of raw onboard bytes read from the device.
    pub raw_payload_hex: String,
}
