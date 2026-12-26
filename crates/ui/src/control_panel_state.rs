//! Control panel presentation state for the selected peripheral.

use domain::{DpiConfig, LightingConfig, PollingRate, SidetoneLevel};

use crate::SafetyBanner;

/// Editable presentation state backing future native desktop views.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ControlPanelState {
    /// Selected mouse DPI configuration if supported.
    pub dpi: Option<DpiConfig>,
    /// Selected polling rate if supported.
    pub polling_rate: Option<PollingRate>,
    /// Configured lighting zones if supported.
    pub lighting: Vec<LightingConfig>,
    /// Headset sidetone level if supported.
    pub sidetone: Option<SidetoneLevel>,
    /// Optional safety notice displayed above editable controls.
    pub safety_banner: Option<SafetyBanner>,
}
