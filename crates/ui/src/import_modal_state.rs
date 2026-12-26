//! Interactive state machine for the read-only G HUB `settings.db` import modal.

use core_designsystem::DesignTheme;
use domain::{DomainError, ImportReport};

use crate::{BannerSeverity, ImportPreviewView, SafetyBanner};

/// Lifecycle phase of the G HUB import modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportModalPhase {
    /// No `settings.db` file was found at the default path.
    NoFileFound {
        /// Checked default path displayed to the user.
        default_path: String,
    },
    /// Report parsed successfully and ready for selection.
    PreviewReady,
    /// Pre-import backups and profile persistence are running.
    Importing,
    /// Import finished after pre-import backups completed.
    Complete {
        /// Number of profiles imported.
        imported_count: usize,
        /// Backup path or label saved prior to importing.
        backup_label: String,
    },
    /// File read, parse, or pre-import backup failed while leaving `settings.db` untouched.
    Error {
        /// Exact typed error message.
        message: String,
    },
}

/// Modal state wrapping [`ImportPreviewView`] with selection and safety-lock gating.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportModalState {
    /// Current lifecycle phase.
    pub phase: ImportModalPhase,
    /// Parsed preview view when a report was loaded.
    pub preview: Option<ImportPreviewView>,
    /// Per-row selection mask aligned with `preview.rows`.
    pub selected_rows: Vec<bool>,
    /// Whether global read-only safety mode blocks import writes.
    pub is_read_only: bool,
    /// Optional reason why writes are locked.
    pub read_only_reason: Option<String>,
    /// Optional error banner displayed inside the modal.
    pub error_banner: Option<SafetyBanner>,
}

impl ImportModalState {
    /// Creates an empty modal state when no default `settings.db` was detected.
    #[must_use]
    pub fn no_file_found(
        default_path: impl Into<String>,
        is_read_only: bool,
        read_only_reason: Option<String>,
    ) -> Self {
        Self {
            phase: ImportModalPhase::NoFileFound {
                default_path: default_path.into(),
            },
            preview: None,
            selected_rows: Vec::new(),
            is_read_only,
            read_only_reason,
            error_banner: None,
        }
    }

    /// Creates a preview-ready modal state with all supported rows selected by default.
    #[must_use]
    pub fn from_report(
        report: &ImportReport,
        theme: &DesignTheme,
        is_read_only: bool,
        read_only_reason: Option<String>,
    ) -> Self {
        let preview = ImportPreviewView::from_report(report, theme);
        let selected_rows = vec![true; preview.rows.len()];
        Self {
            phase: ImportModalPhase::PreviewReady,
            preview: Some(preview),
            selected_rows,
            is_read_only,
            read_only_reason,
            error_banner: None,
        }
    }

    /// Creates an error modal state from a typed [`DomainError`].
    #[must_use]
    pub fn from_error(
        error: &DomainError,
        theme: &DesignTheme,
        is_read_only: bool,
        read_only_reason: Option<String>,
    ) -> Self {
        let message = error.to_string();
        let error_banner = Some(SafetyBanner {
            severity: BannerSeverity::Error,
            title: "Could not read G HUB settings.db".to_string(),
            detail: message.clone(),
            accent_color: theme.colors.danger,
        });
        Self {
            phase: ImportModalPhase::Error { message },
            preview: None,
            selected_rows: Vec::new(),
            is_read_only,
            read_only_reason,
            error_banner,
        }
    }

    /// Returns the number of checked rows in the preview checklist.
    #[must_use]
    pub fn selected_count(&self) -> usize {
        self.selected_rows.iter().filter(|&&flag| flag).count()
    }

    /// Returns the indices of all currently checked rows.
    #[must_use]
    pub fn selected_indices(&self) -> Vec<usize> {
        self.selected_rows
            .iter()
            .enumerate()
            .filter_map(|(idx, &checked)| checked.then_some(idx))
            .collect()
    }

    /// Returns `true` when the primary import action is enabled.
    #[must_use]
    pub fn can_import(&self) -> bool {
        matches!(self.phase, ImportModalPhase::PreviewReady)
            && !self.is_read_only
            && self.selected_count() > 0
    }

    /// Toggles the checked state for a single preview row.
    pub fn toggle_row(&mut self, index: usize) -> Result<(), DomainError> {
        self.ensure_writable()?;
        self.ensure_preview_ready()?;
        let current = *self
            .selected_rows
            .get(index)
            .ok_or_else(|| DomainError::Validation(format!("import row {index} out of bounds")))?;
        self.set_row_selected(index, !current)
    }

    /// Sets the checked state for a single preview row when writable.
    pub fn set_row_selected(&mut self, index: usize, selected: bool) -> Result<(), DomainError> {
        self.ensure_writable()?;
        self.ensure_preview_ready()?;
        let slot = self
            .selected_rows
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("import row {index} out of bounds")))?;
        *slot = selected;
        Ok(())
    }

    /// Sets the checked state for all preview rows when writable.
    pub fn set_all_selected(&mut self, selected: bool) -> Result<(), DomainError> {
        self.ensure_writable()?;
        self.ensure_preview_ready()?;
        self.selected_rows.fill(selected);
        Ok(())
    }

    /// Validates preconditions and transitions the modal into `Importing`.
    pub fn begin_import(&mut self) -> Result<Vec<usize>, DomainError> {
        self.ensure_writable()?;
        self.ensure_preview_ready()?;
        let indices = self.selected_indices();
        if indices.is_empty() {
            return Err(DomainError::Validation(
                "no profiles selected for import".to_string(),
            ));
        }
        self.error_banner = None;
        self.phase = ImportModalPhase::Importing;
        Ok(indices)
    }

    /// Marks the import as complete after pre-import backups succeed.
    pub fn complete_import(&mut self, imported_count: usize, backup_label: impl Into<String>) {
        self.error_banner = None;
        self.phase = ImportModalPhase::Complete {
            imported_count,
            backup_label: backup_label.into(),
        };
    }

    /// Records a pre-import backup or save failure while keeping the preview and selection intact.
    pub fn fail_import(&mut self, error: &DomainError, theme: &DesignTheme) {
        let message = error.to_string();
        self.error_banner = Some(SafetyBanner {
            severity: BannerSeverity::Error,
            title: "Import aborted · settings.db untouched".to_string(),
            detail: message.clone(),
            accent_color: theme.colors.danger,
        });
        if self.preview.is_some() {
            self.phase = ImportModalPhase::PreviewReady;
        } else {
            self.phase = ImportModalPhase::Error { message };
        }
    }

    /// Returns the factual footer copy matching the current modal state.
    #[must_use]
    pub fn footer_message(&self) -> String {
        if self.is_read_only {
            "Import writes locked in read-only safety mode".to_string()
        } else if let ImportModalPhase::Complete {
            imported_count,
            backup_label,
        } = &self.phase
        {
            let noun = if *imported_count == 1 {
                "profile"
            } else {
                "profiles"
            };
            format!(
                "Imported {imported_count} {noun} locally · Pre-import backup saved to {backup_label}"
            )
        } else {
            "G HUB settings.db is never modified · Existing onboard slots backed up first"
                .to_string()
        }
    }

    /// Returns the factual primary button label for the import modal footer.
    #[must_use]
    pub fn primary_cta_label(&self) -> String {
        match self.phase {
            ImportModalPhase::NoFileFound { .. } => "Choose settings.db...".to_string(),
            ImportModalPhase::Error { .. } => "Choose another file...".to_string(),
            ImportModalPhase::Complete { .. } => "Open Devices".to_string(),
            ImportModalPhase::Importing => "Backing up & importing...".to_string(),
            ImportModalPhase::PreviewReady => {
                let count = self.selected_count();
                if count == 1 {
                    "Import 1 profile".to_string()
                } else {
                    format!("Import {count} profiles")
                }
            }
        }
    }

    fn ensure_preview_ready(&self) -> Result<(), DomainError> {
        if !matches!(self.phase, ImportModalPhase::PreviewReady) {
            return Err(DomainError::Validation(
                "import modal is not ready to modify selection".to_string(),
            ));
        }
        Ok(())
    }

    fn ensure_writable(&self) -> Result<(), DomainError> {
        if self.is_read_only {
            return Err(DomainError::ReadOnlyMode {
                reason: self
                    .read_only_reason
                    .clone()
                    .unwrap_or_else(|| "read-only safety lock active".to_string()),
            });
        }
        Ok(())
    }
}
