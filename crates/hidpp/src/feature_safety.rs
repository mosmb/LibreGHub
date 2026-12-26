//! Fail-closed allow-list policy for HID++ 2.0 feature reads and writes.

use domain::DomainError;

use crate::FeatureId;

/// Enforces that only explicitly audited V1 feature IDs may be accessed or written.
///
/// Any unrecognized feature ID (including undocumented or update-related IDs)
/// fails closed and triggers read-only mode.
pub struct FeatureSafetyPolicy;

impl FeatureSafetyPolicy {
    /// Returns `true` when the feature ID is explicitly allow-listed for reading.
    #[must_use]
    pub const fn is_readable(id: FeatureId) -> bool {
        matches!(
            id,
            FeatureId::ROOT
                | FeatureId::FEATURE_SET
                | FeatureId::DEVICE_FW_VERSION
                | FeatureId::DEVICE_NAME
                | FeatureId::BATTERY_STATUS
                | FeatureId::BATTERY_VOLTAGE
                | FeatureId::UNIFIED_BATTERY
                | FeatureId::REPROG_CONTROLS_V4
                | FeatureId::ADC_MEASUREMENT
                | FeatureId::ADJUSTABLE_DPI
                | FeatureId::EXTENDED_ADJUSTABLE_DPI
                | FeatureId::REPORT_RATE
                | FeatureId::EXTENDED_REPORT_RATE
                | FeatureId::COLOR_LEDS
                | FeatureId::RGB_EFFECTS
                | FeatureId::PER_KEY_LIGHTING
                | FeatureId::ONBOARD_PROFILES
                | FeatureId::SIDETONE
        )
    }

    /// Returns `true` when the feature ID is explicitly allow-listed for writing.
    #[must_use]
    pub const fn is_writable(id: FeatureId) -> bool {
        matches!(
            id,
            FeatureId::REPROG_CONTROLS_V4
                | FeatureId::ADJUSTABLE_DPI
                | FeatureId::EXTENDED_ADJUSTABLE_DPI
                | FeatureId::REPORT_RATE
                | FeatureId::EXTENDED_REPORT_RATE
                | FeatureId::COLOR_LEDS
                | FeatureId::RGB_EFFECTS
                | FeatureId::PER_KEY_LIGHTING
                | FeatureId::ONBOARD_PROFILES
                | FeatureId::SIDETONE
        )
    }

    /// Verifies that a feature ID may be written; returns [`DomainError::ReadOnlyMode`] otherwise.
    pub fn require_writable(id: FeatureId) -> Result<(), DomainError> {
        if Self::is_writable(id) {
            Ok(())
        } else {
            Err(DomainError::ReadOnlyMode {
                reason: format!("feature {id} is not allow-listed for writes"),
            })
        }
    }
}
