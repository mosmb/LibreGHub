//! Structured non-fatal warning produced while importing G HUB settings.

use std::fmt;

/// Category of non-fatal warning surfaced during settings import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportWarningCode {
    /// A sibling `-wal` file exists beside `settings.db` (recent changes may be uncheckpointed).
    WalSidecarPresent,
    /// A card uses a V2-only or unrecognized feature (such as Blue VO!CE or DTS).
    UnsupportedFeatureCard,
    /// An entry or older snapshot row was skipped because it could not be imported safely.
    SkippedInvalidEntry,
    /// Device model metadata did not match a built-in catalog entry.
    UnknownDeviceModel,
    /// An individual profile field failed validation and was omitted.
    InvalidProfileField,
}

impl fmt::Display for ImportWarningCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::WalSidecarPresent => "wal_sidecar_present",
            Self::UnsupportedFeatureCard => "unsupported_feature_card",
            Self::SkippedInvalidEntry => "skipped_invalid_entry",
            Self::UnknownDeviceModel => "unknown_device_model",
            Self::InvalidProfileField => "invalid_profile_field",
        };
        f.write_str(label)
    }
}

/// Non-fatal diagnostic item returned alongside imported profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportWarning {
    /// Machine-readable warning classification.
    pub code: ImportWarningCode,
    /// Human-readable description suitable for the import preview modal.
    pub message: String,
    /// Optional source identifier (card ID, profile name, or file path).
    pub context: Option<String>,
}

impl ImportWarning {
    /// Constructs a new import warning.
    #[must_use]
    pub fn new(
        code: ImportWarningCode,
        message: impl Into<String>,
        context: Option<String>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            context,
        }
    }

    /// Creates a warning indicating a sibling SQLite write-ahead log file was detected.
    #[must_use]
    pub fn wal_sidecar(wal_path: String) -> Self {
        Self::new(
            ImportWarningCode::WalSidecarPresent,
            "Detected sibling settings.db-wal file; close Logitech G HUB so recent changes are checkpointed before importing.",
            Some(wal_path),
        )
    }

    /// Creates a warning for a skipped V2-only or unrecognized G HUB card.
    #[must_use]
    pub fn unsupported_card(attribute: &str, card_id: Option<String>) -> Self {
        Self::new(
            ImportWarningCode::UnsupportedFeatureCard,
            format!("Skipped unsupported or V2-only card '{attribute}'."),
            card_id,
        )
    }

    /// Creates a warning for an invalid or skipped entry.
    #[must_use]
    pub fn skipped_entry(message: impl Into<String>, context: Option<String>) -> Self {
        Self::new(ImportWarningCode::SkippedInvalidEntry, message, context)
    }

    /// Creates a warning for an unrecognized device model identifier.
    #[must_use]
    pub fn unknown_device(model: &str) -> Self {
        Self::new(
            ImportWarningCode::UnknownDeviceModel,
            format!("Imported profile for unrecognized device model '{model}'."),
            Some(model.to_string()),
        )
    }

    /// Creates a warning for a profile field that failed domain validation.
    #[must_use]
    pub fn invalid_field(message: impl Into<String>, context: Option<String>) -> Self {
        Self::new(ImportWarningCode::InvalidProfileField, message, context)
    }
}
