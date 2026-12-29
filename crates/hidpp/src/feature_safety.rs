//! Fail-closed allow-list policy for HID++ 2.0 feature reads and writes.

use domain::DomainError;

use crate::FeatureId;

/// Enforces that only explicitly audited V1 feature IDs may be accessed or written.
///
/// Any unrecognized feature ID (including undocumented or update-related IDs)
/// fails closed and triggers read-only mode.
pub struct FeatureSafetyPolicy;

impl FeatureSafetyPolicy {
    /// Returns `true` for explicitly forbidden DFU, bootloader, engineering, hidden,
    /// or reset HID++ 2.0 feature ID ranges (`0x00C0..=0x00D9`, `0x1800..=0x18FF`,
    /// `0x1E00..=0x1EFF`).
    #[must_use]
    pub const fn is_explicitly_forbidden(id: FeatureId) -> bool {
        matches!(id.raw(), 0x00C0..=0x00D9 | 0x1800..=0x18FF | 0x1E00..=0x1EFF)
    }

    /// Returns `true` when the feature ID is explicitly allow-listed for reading.
    #[must_use]
    pub const fn is_readable(id: FeatureId) -> bool {
        if Self::is_explicitly_forbidden(id) {
            return false;
        }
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
                | FeatureId::SMART_SHIFT
                | FeatureId::SMART_SHIFT_ENHANCED
                | FeatureId::ADJUSTABLE_DPI
                | FeatureId::EXTENDED_ADJUSTABLE_DPI
                | FeatureId::ANGLE_SNAPPING
                | FeatureId::FN_INVERSION
                | FeatureId::NEW_FN_INVERSION
                | FeatureId::FN_INVERSION_MULTI_HOST
                | FeatureId::DISABLE_KEYS
                | FeatureId::DISABLE_KEYS_BY_USAGE
                | FeatureId::GKEY
                | FeatureId::MKEYS
                | FeatureId::REPORT_RATE
                | FeatureId::EXTENDED_REPORT_RATE
                | FeatureId::COLOR_LEDS
                | FeatureId::RGB_EFFECTS
                | FeatureId::PER_KEY_LIGHTING
                | FeatureId::MODE_STATUS
                | FeatureId::ONBOARD_PROFILES
                | FeatureId::SIDETONE
                | FeatureId::EQUALIZER
        )
    }

    /// Returns `true` when the feature ID is explicitly allow-listed for writing.
    ///
    /// `ADC_MEASUREMENT` (`0x1F20`) writes are additionally version-gated to `version >= 2`
    /// inside `DeviceSession::set_auto_power_off` so v0/v1 firmware fails closed with zero TX.
    #[must_use]
    pub const fn is_writable(id: FeatureId) -> bool {
        if Self::is_explicitly_forbidden(id) {
            return false;
        }
        matches!(
            id,
            FeatureId::REPROG_CONTROLS_V4
                | FeatureId::ADC_MEASUREMENT
                | FeatureId::SMART_SHIFT
                | FeatureId::SMART_SHIFT_ENHANCED
                | FeatureId::ADJUSTABLE_DPI
                | FeatureId::EXTENDED_ADJUSTABLE_DPI
                | FeatureId::ANGLE_SNAPPING
                | FeatureId::FN_INVERSION
                | FeatureId::NEW_FN_INVERSION
                | FeatureId::FN_INVERSION_MULTI_HOST
                | FeatureId::DISABLE_KEYS
                | FeatureId::DISABLE_KEYS_BY_USAGE
                | FeatureId::GKEY
                | FeatureId::MKEYS
                | FeatureId::REPORT_RATE
                | FeatureId::EXTENDED_REPORT_RATE
                | FeatureId::COLOR_LEDS
                | FeatureId::RGB_EFFECTS
                | FeatureId::PER_KEY_LIGHTING
                | FeatureId::ONBOARD_PROFILES
                | FeatureId::SIDETONE
                | FeatureId::EQUALIZER
        )
    }

    /// Verifies that a feature ID may be read; returns [`DomainError::ReadOnlyMode`] otherwise.
    pub fn require_readable(id: FeatureId) -> Result<(), DomainError> {
        if Self::is_explicitly_forbidden(id) {
            return Err(DomainError::ReadOnlyMode {
                reason: format!("feature {id} is in a forbidden DFU/engineering/hidden range"),
            });
        }
        if Self::is_readable(id) {
            Ok(())
        } else {
            Err(DomainError::ReadOnlyMode {
                reason: format!("feature {id} is not allow-listed"),
            })
        }
    }

    /// Verifies that a feature ID may be written; returns [`DomainError::ReadOnlyMode`] otherwise.
    pub fn require_writable(id: FeatureId) -> Result<(), DomainError> {
        if Self::is_explicitly_forbidden(id) {
            return Err(DomainError::ReadOnlyMode {
                reason: format!("feature {id} is in a forbidden DFU/engineering/hidden range"),
            });
        }
        if Self::is_writable(id) {
            Ok(())
        } else {
            Err(DomainError::ReadOnlyMode {
                reason: format!("feature {id} is not allow-listed for writes"),
            })
        }
    }
}
