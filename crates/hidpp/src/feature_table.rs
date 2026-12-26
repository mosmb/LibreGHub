//! Discovered feature table mapping 16-bit feature IDs to dynamic indices.

use std::collections::BTreeMap;

use crate::{FeatureEntry, FeatureId};

/// Session-scoped map of HID++ 2.0 features discovered on a device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeatureTable {
    by_id: BTreeMap<FeatureId, FeatureEntry>,
    by_index: BTreeMap<u8, FeatureEntry>,
}

impl FeatureTable {
    /// Creates an empty feature table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a discovered feature entry.
    pub fn insert(&mut self, entry: FeatureEntry) {
        self.by_id.insert(entry.feature_id, entry);
        self.by_index.insert(entry.index, entry);
    }

    /// Looks up a feature entry by its 16-bit feature ID.
    #[must_use]
    pub fn get(&self, id: FeatureId) -> Option<FeatureEntry> {
        self.by_id.get(&id).copied()
    }

    /// Looks up the dynamic feature index for a feature ID.
    #[must_use]
    pub fn index_of(&self, id: FeatureId) -> Option<u8> {
        self.by_id.get(&id).map(|entry| entry.index)
    }

    /// Looks up a feature entry by its dynamic table index.
    #[must_use]
    pub fn get_by_index(&self, index: u8) -> Option<FeatureEntry> {
        self.by_index.get(&index).copied()
    }

    /// Returns the number of discovered features.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Returns `true` when no features have been discovered yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Iterates over all discovered feature entries ordered by feature ID.
    pub fn iter(&self) -> impl Iterator<Item = &FeatureEntry> {
        self.by_id.values()
    }
}
