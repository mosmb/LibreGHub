//! Result report produced by importing settings from Logitech G HUB.

use crate::{ImportWarning, ImportedProfile};

/// Structured summary of a read-only settings import operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Display path or label identifying the source input.
    pub source_label: String,
    /// Validated profiles extracted from the source.
    pub profiles: Vec<ImportedProfile>,
    /// Non-fatal warnings encountered during import.
    pub warnings: Vec<ImportWarning>,
    /// Number of cards, rows, or entries skipped during import.
    pub skipped_count: usize,
    /// Whether a sibling `-wal` file was detected alongside the SQLite database.
    pub wal_detected: bool,
    /// Size in bytes of the extracted JSON payload.
    pub source_bytes: usize,
}

impl ImportReport {
    /// Returns `true` when at least one non-fatal warning was recorded.
    #[must_use]
    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }

    /// Returns the number of imported profiles.
    #[must_use]
    pub fn total_profiles(&self) -> usize {
        self.profiles.len()
    }
}
