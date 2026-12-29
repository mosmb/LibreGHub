//! Single entry discovered via `IFeatureSet` (`0x0001`).

use crate::FeatureId;

/// `IFeatureSet` flag marking an engineering/hidden feature (`0x20`).
pub const FEATURE_FLAG_ENG_HIDDEN: u8 = 0x20;

/// `IFeatureSet` flag marking an obsolete feature (`0x80`).
pub const FEATURE_FLAG_OBSOLETE: u8 = 0x80;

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

impl FeatureEntry {
    /// Returns `true` when the device marks this feature as engineering/hidden (`0x20`).
    #[must_use]
    pub const fn is_eng_hidden(self) -> bool {
        (self.flags & FEATURE_FLAG_ENG_HIDDEN) != 0
    }

    /// Returns `true` when the device marks this feature as obsolete (`0x80`).
    #[must_use]
    pub const fn is_obsolete(self) -> bool {
        (self.flags & FEATURE_FLAG_OBSOLETE) != 0
    }

    /// Returns `true` when `feature_type` flags forbid writes (`eng_hidden` or `obsolete`).
    #[must_use]
    pub const fn is_write_blocked(self) -> bool {
        self.is_eng_hidden() || self.is_obsolete()
    }
}
