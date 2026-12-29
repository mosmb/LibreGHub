//! Additive full-fidelity import bundle extracted from Logitech G HUB `settings.db`.

use crate::{
    AcousticDspPreset, AppProfileRule, CustomPerKeyTheme, HeadsetEqConfig, ImportReport,
    SoftwareMacro,
};

/// Imported custom per-key RGB theme associated with a source profile/device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPerKeyLayout {
    /// Target device slug when matched.
    pub device_id: Option<String>,
    /// Validated per-key RGB theme.
    pub theme: CustomPerKeyTheme,
}

/// Imported headset equalizer / acoustic preset associated with a source profile/device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedHeadsetEq {
    /// Target device slug when matched.
    pub device_id: Option<String>,
    /// Human-readable preset or profile name.
    pub name: String,
    /// Validated hardware equalizer configuration when band gains are present.
    pub eq: Option<HeadsetEqConfig>,
    /// Validated software Acoustic DSP preset when mic/voice settings are present.
    pub acoustic_dsp: Option<AcousticDspPreset>,
}

/// Complete G HUB import result wrapping the legacy [`ImportReport`] with parity assets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullImportReport {
    /// Backwards-compatible profile import report.
    pub report: ImportReport,
    /// Imported software macros (all four playback modes).
    pub macros: Vec<SoftwareMacro>,
    /// Imported custom per-key RGB layouts.
    pub per_key_layouts: Vec<ImportedPerKeyLayout>,
    /// Imported headset equalizer and acoustic DSP presets.
    pub headset_eqs: Vec<ImportedHeadsetEq>,
    /// Synthesized auto-switch rules derived from G HUB `applications` and `profiles`.
    pub auto_switch_rules: Vec<AppProfileRule>,
}
