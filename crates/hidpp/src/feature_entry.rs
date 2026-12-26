//! Single entry discovered via `IFeatureSet` (`0x0001`).

use crate::FeatureId;

/// Metadata for a single discovered HID++ 2.0 feature slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureEntry {
    /// Dynamic feature table index on the device.
    pub index: u8,
    /// 16-bit HID++ feature identifier.
    pub feature_id: FeatureId,
    /// Raw feature flags byte (obsolete/hidden/internal).
    pub flags: u8,
    /// Feature version reported by the device.
    pub version: u8,
}
