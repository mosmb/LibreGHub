//! Lightweight presentation view model for the G HUB settings import preview modal.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{ImportReport, ImportWarningCode, ImportedProfile};

use crate::{BannerSeverity, SafetyBanner};

/// Factual warning message rendered when a sibling `settings.db-wal` file is detected.
const WAL_SIDECAR_FACTUAL_DETAIL: &str =
    "Sibling settings.db-wal file detected · uncheckpointed G HUB changes are not included while G HUB is open.";

/// Single row summarizing one imported profile inside the import preview modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreviewRow {
    /// Target device display name.
    pub device_name: String,
    /// Imported profile name.
    pub profile_name: String,
    /// Assigned zero-based onboard slot.
    pub slot: u8,
    /// Short summary badge (for example `4 DPI · 1000 Hz · 1 RGB · 2 Bindings`).
    pub summary_badge: String,
}

/// Complete themed preview model derived from an [`ImportReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreviewView {
    /// Short headline for the import modal header.
    pub headline: String,
    /// Source database path or label.
    pub source_label: String,
    /// Source file byte size reported by the importer.
    pub source_bytes: usize,
    /// Number of imported profiles.
    pub profile_count: usize,
    /// Number of skipped cards, rows, or entries.
    pub skipped_count: usize,
    /// Whether a sibling `-wal` file was detected.
    pub wal_detected: bool,
    /// Per-profile summary rows.
    pub rows: Vec<ImportPreviewRow>,
    /// Non-fatal warnings rendered using [`SafetyBanner`].
    pub warnings: Vec<SafetyBanner>,
    /// Overall status accent resolved from [`DesignTheme`].
    pub status_color: ColorToken,
}

impl ImportPreviewView {
    /// Maps an [`ImportReport`] and active [`DesignTheme`] into a preview view model.
    #[must_use]
    pub fn from_report(report: &ImportReport, theme: &DesignTheme) -> Self {
        let profile_count = report.profiles.len();
        let noun = if profile_count == 1 {
            "profile"
        } else {
            "profiles"
        };
        let headline = format!("Ready to import {profile_count} {noun}");

        let rows = report.profiles.iter().map(build_row).collect();
        let warnings = report
            .warnings
            .iter()
            .map(|warning| {
                let (severity, title, detail, accent_color) = match warning.code {
                    ImportWarningCode::WalSidecarPresent => (
                        BannerSeverity::Warning,
                        "Active G HUB session detected".to_string(),
                        WAL_SIDECAR_FACTUAL_DETAIL.to_string(),
                        theme.colors.warning,
                    ),
                    ImportWarningCode::UnsupportedFeatureCard => (
                        BannerSeverity::Info,
                        "Skipped unsupported feature".to_string(),
                        warning.message.clone(),
                        theme.colors.accent,
                    ),
                    ImportWarningCode::UnknownDeviceModel => (
                        BannerSeverity::Info,
                        "Unrecognized device model".to_string(),
                        warning.message.clone(),
                        theme.colors.accent,
                    ),
                    ImportWarningCode::SkippedInvalidEntry
                    | ImportWarningCode::InvalidProfileField => (
                        BannerSeverity::Warning,
                        "Partial setting skipped".to_string(),
                        warning.message.clone(),
                        theme.colors.warning,
                    ),
                };
                SafetyBanner {
                    severity,
                    title,
                    detail,
                    accent_color,
                }
            })
            .collect();

        let status_color = if report.wal_detected || report.has_warnings() {
            theme.colors.warning
        } else if profile_count > 0 {
            theme.colors.success
        } else {
            theme.colors.text_secondary
        };

        Self {
            headline,
            source_label: report.source_label.clone(),
            source_bytes: report.source_bytes,
            profile_count,
            skipped_count: report.skipped_count,
            wal_detected: report.wal_detected,
            rows,
            warnings,
            status_color,
        }
    }
}

fn build_row(item: &ImportedProfile) -> ImportPreviewRow {
    let mut parts = Vec::new();
    if let Some(dpi) = &item.profile.dpi {
        parts.push(format!("{} DPI", dpi.stages.len()));
    }
    if let Some(rate) = item.profile.polling_rate {
        parts.push(rate.to_string());
    }
    if !item.profile.lighting.is_empty() {
        parts.push(format!("{} RGB", item.profile.lighting.len()));
    }
    if !item.profile.button_mappings.is_empty() {
        parts.push(format!("{} Bindings", item.profile.button_mappings.len()));
    }
    let summary_badge = if parts.is_empty() {
        "Empty profile".to_string()
    } else {
        parts.join(" · ")
    };

    ImportPreviewRow {
        device_name: item.device_name.clone(),
        profile_name: item.profile.name.clone(),
        slot: item.profile.slot,
        summary_badge,
    }
}
