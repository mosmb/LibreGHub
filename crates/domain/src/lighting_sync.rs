//! Multi-device LIGHTSYNC synchronization outcome models.

/// Outcome of attempting to sync lighting to a single connected device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingSyncOutcome {
    /// Lighting configuration was written successfully.
    Synced,
    /// Device was intentionally skipped (e.g. read-only mode or no RGB capability).
    Skipped {
        /// Reason the device was skipped.
        reason: String,
    },
    /// Writing the lighting configuration failed.
    Failed {
        /// Short diagnostic error message.
        error: String,
    },
}

/// Per-device result entry inside a [`LightingSyncReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingSyncDeviceResult {
    /// Stable device identifier.
    pub device_id: String,
    /// Human-readable device name.
    pub device_name: String,
    /// Sync outcome for this device.
    pub outcome: LightingSyncOutcome,
}

impl LightingSyncDeviceResult {
    /// Creates a successful sync entry for a device.
    #[must_use]
    pub fn synced(device_id: impl Into<String>, device_name: impl Into<String>) -> Self {
        Self {
            device_id: device_id.into(),
            device_name: device_name.into(),
            outcome: LightingSyncOutcome::Synced,
        }
    }

    /// Creates a skipped entry for a device with a reason.
    #[must_use]
    pub fn skipped(
        device_id: impl Into<String>,
        device_name: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            device_id: device_id.into(),
            device_name: device_name.into(),
            outcome: LightingSyncOutcome::Skipped {
                reason: reason.into(),
            },
        }
    }

    /// Creates a failed entry for a device with an error message.
    #[must_use]
    pub fn failed(
        device_id: impl Into<String>,
        device_name: impl Into<String>,
        error: impl Into<String>,
    ) -> Self {
        Self {
            device_id: device_id.into(),
            device_name: device_name.into(),
            outcome: LightingSyncOutcome::Failed {
                error: error.into(),
            },
        }
    }
}

/// Aggregated report for a multi-device LIGHTSYNC synchronization pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LightingSyncReport {
    /// Ordered per-device sync results.
    pub results: Vec<LightingSyncDeviceResult>,
}

impl LightingSyncReport {
    /// Builds a report from per-device sync results.
    #[must_use]
    pub fn from_results(results: Vec<LightingSyncDeviceResult>) -> Self {
        Self { results }
    }

    /// Returns the number of devices that were synced successfully.
    #[must_use]
    pub fn synced_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| matches!(r.outcome, LightingSyncOutcome::Synced))
            .count()
    }

    /// Returns the number of devices that were skipped.
    #[must_use]
    pub fn skipped_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| matches!(r.outcome, LightingSyncOutcome::Skipped { .. }))
            .count()
    }

    /// Returns the number of devices that failed to sync.
    #[must_use]
    pub fn failed_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| matches!(r.outcome, LightingSyncOutcome::Failed { .. }))
            .count()
    }

    /// Returns `true` when at least one device failed.
    #[must_use]
    pub fn has_failures(&self) -> bool {
        self.failed_count() > 0
    }

    /// Returns `true` when all attempted devices succeeded with none skipped or failed.
    #[must_use]
    pub fn is_all_synced(&self) -> bool {
        !self.results.is_empty()
            && self
                .results
                .iter()
                .all(|r| matches!(r.outcome, LightingSyncOutcome::Synced))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_counts_synced_skipped_and_failed_devices() {
        let empty = LightingSyncReport::default();
        assert_eq!(empty.synced_count(), 0);
        assert_eq!(empty.skipped_count(), 0);
        assert_eq!(empty.failed_count(), 0);
        assert!(!empty.has_failures());
        assert!(!empty.is_all_synced());

        let report = LightingSyncReport::from_results(vec![
            LightingSyncDeviceResult::synced("mouse-1", "G PRO X"),
            LightingSyncDeviceResult::synced("kb-1", "G915 X TKL"),
            LightingSyncDeviceResult::skipped("headset-1", "G PRO X Headset", "no RGB support"),
            LightingSyncDeviceResult::failed("mouse-2", "Backup Mouse", "transport timeout"),
        ]);
        assert_eq!(report.synced_count(), 2);
        assert_eq!(report.skipped_count(), 1);
        assert_eq!(report.failed_count(), 1);
        assert!(report.has_failures());
        assert!(!report.is_all_synced());

        let clean = LightingSyncReport::from_results(vec![
            LightingSyncDeviceResult::synced("mouse-1", "G PRO X"),
            LightingSyncDeviceResult::synced("kb-1", "G915 X TKL"),
        ]);
        assert!(clean.is_all_synced());
        assert!(!clean.has_failures());
    }
}
