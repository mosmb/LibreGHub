//! Onboard memory profile stored inside a Logitech G peripheral.

use crate::{ButtonMapping, DpiConfig, LightingConfig, MacroDefinition, PollingRate};

/// Configuration snapshot stored in one onboard memory slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardProfile {
    /// Zero-based onboard profile slot index.
    pub slot: u8,
    /// Display name for the profile.
    pub name: String,
    /// Whether this profile slot is enabled on device.
    pub enabled: bool,
    /// Optional mouse DPI configuration.
    pub dpi: Option<DpiConfig>,
    /// Optional polling rate configuration.
    pub polling_rate: Option<PollingRate>,
    /// Optional lighting zone configurations.
    pub lighting: Vec<LightingConfig>,
    /// Optional button or key remappings.
    pub button_mappings: Vec<ButtonMapping>,
    /// Optional macro definitions referenced by button mappings.
    pub macros: Vec<MacroDefinition>,
}

impl OnboardProfile {
    /// Creates a basic enabled profile for the given slot and name.
    #[must_use]
    pub fn new(slot: u8, name: String) -> Self {
        Self {
            slot,
            name,
            enabled: true,
            dpi: None,
            polling_rate: None,
            lighting: Vec::new(),
            button_mappings: Vec::new(),
            macros: Vec::new(),
        }
    }
}
