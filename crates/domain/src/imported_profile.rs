//! Imported onboard profile paired with resolved device metadata.

use crate::{DeviceKind, OnboardProfile};

/// A single profile imported from an external source such as Logitech G HUB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedProfile {
    /// Normalized LibreGHub device identifier (for example `g-pro-x-lightspeed`).
    pub device_id: String,
    /// Human-readable device product name.
    pub device_name: String,
    /// Recognized peripheral category when known.
    pub device_kind: Option<DeviceKind>,
    /// Original model or device signature string from the source file.
    pub source_model_id: Option<String>,
    /// Validated onboard profile configuration.
    pub profile: OnboardProfile,
}
