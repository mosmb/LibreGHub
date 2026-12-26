//! Hardware-safe CLI backend trait with mock and live Windows HID++ 2.0 implementations.

use domain::{
    BatteryStatus, ConnectionMode, DeviceCapability, DeviceKind, DomainError, DpiStage,
    LightingConfig, LightingEffect, PerKeyLightingFrame, PollingRate, SidetoneLevel, UsbId,
};
use hid_windows::{redact_sensitive_text, sanitize_device_label, WindowsHidTransport};
use hidpp::{
    codec::{dpi, onboard_profiles::OnboardMode},
    DeviceSession, FeatureId, HidTransport, MockTransport,
};

use crate::cli::args::{LodLevel, DEFAULT_RGB_BRIGHTNESS};

/// Read-only snapshot of a discovered peripheral exposed to CLI commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliDeviceSnapshot {
    /// Stable disambiguated device identifier.
    pub id: String,
    /// Sanitized display name.
    pub name: String,
    /// Peripheral category.
    pub kind: DeviceKind,
    /// Primary USB VID:PID.
    pub usb_id: UsbId,
    /// Active connection mode.
    pub connection_mode: ConnectionMode,
    /// Last read battery status, if available.
    pub battery: Option<BatteryStatus>,
    /// Last read active DPI stage, if available.
    pub dpi: Option<DpiStage>,
    /// Last read polling rate, if available.
    pub polling_rate: Option<PollingRate>,
    /// Active 1-based onboard profile slot, if available.
    pub active_profile_slot: Option<u8>,
    /// Total onboard profile slot count, if available.
    pub profile_count: Option<u8>,
    /// Last read headset sidetone level, if available.
    pub sidetone: Option<SidetoneLevel>,
    /// Whether this device is locked in fail-closed read-only mode.
    pub read_only: bool,
    /// Redacted reason describing why writes are blocked.
    pub read_only_reason: Option<String>,
    /// Supported device capabilities.
    pub capabilities: Vec<DeviceCapability>,
}

impl CliDeviceSnapshot {
    /// Returns `true` when the device advertises `capability`.
    #[must_use]
    pub fn supports(&self, capability: DeviceCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}

/// Abstract backend backing `libreghub-cli` command execution.
pub trait CliBackend {
    /// Returns the execution mode label (`"mock"` or `"live"`).
    fn mode(&self) -> &str;

    /// Returns snapshots for all discovered peripherals.
    fn list_devices(&self) -> &[CliDeviceSnapshot];

    /// Reads fresh battery status for the device at `index`.
    fn read_battery(&mut self, index: usize) -> Result<Option<BatteryStatus>, DomainError>;

    /// Applies live sensor DPI (and optional `0x2202` LOD preset) to device at `index`.
    fn set_dpi(
        &mut self,
        index: usize,
        stage: DpiStage,
        lod: Option<LodLevel>,
    ) -> Result<(), DomainError>;

    /// Sets report/polling rate on device at `index`.
    fn set_polling_rate(&mut self, index: usize, rate: PollingRate) -> Result<(), DomainError>;

    /// Switches active onboard profile slot (1-based) without modifying flash contents.
    fn set_profile_slot(&mut self, index: usize, slot_one_based: u8) -> Result<(), DomainError>;

    /// Applies live RAM-only LIGHTSYNC RGB lighting and returns the applied [`LightingConfig`].
    fn set_lighting(
        &mut self,
        index: usize,
        effect: LightingEffect,
        brightness: Option<u8>,
        zone: Option<u8>,
    ) -> Result<LightingConfig, DomainError>;

    /// Sets headset microphone sidetone level on device at `index`.
    fn set_sidetone(&mut self, index: usize, level: SidetoneLevel) -> Result<(), DomainError>;

    /// Applies a live RAM-only `0x8081` per-key RGB lighting frame on device at `index`.
    fn set_per_key_lighting(
        &mut self,
        index: usize,
        frame: &PerKeyLightingFrame,
    ) -> Result<(), DomainError>;
}

struct ManagedSession<T: HidTransport> {
    snapshot: CliDeviceSnapshot,
    session: DeviceSession<T>,
}

/// Session-backed CLI backend shared identically between mock and live transports.
pub struct SessionCliBackend<T: HidTransport> {
    mode: String,
    entries: Vec<ManagedSession<T>>,
    snapshots: Vec<CliDeviceSnapshot>,
}

/// Deterministic mock CLI backend backed by the built-in Logitech G trio.
pub type MockCliBackend = SessionCliBackend<MockTransport>;

/// Live Windows HID++ 2.0 CLI backend backed by [`WindowsHidTransport`].
pub type LiveCliBackend = SessionCliBackend<WindowsHidTransport>;

impl MockCliBackend {
    /// Creates a mock backend populated with the 3 priority V1 peripherals.
    #[must_use]
    pub fn new_mock() -> Self {
        Self::from_sessions(
            "mock",
            vec![
                DeviceSession::new(MockTransport::g_pro_x_lightspeed()),
                DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()),
                DeviceSession::new(MockTransport::g_pro_x_headset()),
            ],
        )
    }

    /// Returns recorded HID++ request packets for the mock device at `index`.
    #[must_use]
    pub fn recorded_requests(&self, index: usize) -> Option<&[hidpp::HidppPacket]> {
        self.entries
            .get(index)
            .map(|e| e.session.transport().recorded_requests())
    }

    /// Clears recorded HID++ request packets for the mock device at `index`.
    pub fn clear_recorded_requests(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.session.transport_mut().clear_recorded_requests();
        }
    }
}

impl LiveCliBackend {
    /// Enumerates live Windows USB HID++ 2.0 peripherals, failing closed read-only on errors.
    pub fn new_live() -> Result<Self, DomainError> {
        let collections = WindowsHidTransport::enumerate_interfaces()?;
        let mut sessions = Vec::new();
        for collection in collections {
            let Ok(indices) = WindowsHidTransport::probe_device_indices(&collection) else {
                continue;
            };
            for (dev_idx, _proto) in indices {
                if let Ok(transport) = WindowsHidTransport::open(&collection, dev_idx) {
                    sessions.push(DeviceSession::new(transport));
                }
            }
        }
        Ok(Self::from_sessions("live", sessions))
    }
}

impl<T: HidTransport> SessionCliBackend<T> {
    /// Hydrates a list of [`DeviceSession`] instances through the safe discovery path.
    #[must_use]
    pub fn from_sessions(mode: &str, sessions: Vec<DeviceSession<T>>) -> Self {
        let mut entries = Vec::with_capacity(sessions.len());
        let mut snapshots = Vec::with_capacity(sessions.len());
        for session in sessions {
            let managed = hydrate_session(session, &snapshots);
            snapshots.push(managed.snapshot.clone());
            entries.push(managed);
        }
        Self {
            mode: mode.to_string(),
            entries,
            snapshots,
        }
    }

    fn entry_mut(&mut self, index: usize) -> Result<&mut ManagedSession<T>, DomainError> {
        self.entries
            .get_mut(index)
            .ok_or_else(|| DomainError::Validation(format!("device index {index} out of range")))
    }

    fn ensure_writable(entry: &ManagedSession<T>) -> Result<(), DomainError> {
        if entry.snapshot.read_only || entry.session.is_read_only() {
            let reason = entry
                .snapshot
                .read_only_reason
                .as_deref()
                .or_else(|| entry.session.read_only_reason())
                .unwrap_or("device is locked in read-only mode");
            return Err(DomainError::ReadOnlyMode {
                reason: redact_sensitive_text(reason),
            });
        }
        Ok(())
    }

    fn sync_snapshot(&mut self, index: usize) {
        if let (Some(entry), Some(snap)) = (self.entries.get(index), self.snapshots.get_mut(index))
        {
            *snap = entry.snapshot.clone();
        }
    }
}

impl<T: HidTransport> CliBackend for SessionCliBackend<T> {
    fn mode(&self) -> &str {
        &self.mode
    }

    fn list_devices(&self) -> &[CliDeviceSnapshot] {
        &self.snapshots
    }

    fn read_battery(&mut self, index: usize) -> Result<Option<BatteryStatus>, DomainError> {
        let entry = self.entry_mut(index)?;
        if !has_battery_feature(&entry.session) {
            return Ok(None);
        }
        let status = entry
            .session
            .read_battery()
            .map_err(sanitize_domain_error)?;
        entry.snapshot.battery = Some(status);
        self.sync_snapshot(index);
        Ok(Some(status))
    }

    fn set_dpi(
        &mut self,
        index: usize,
        stage: DpiStage,
        lod: Option<LodLevel>,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;

        if let Some(lod_level) = lod {
            let Some(idx) = entry
                .session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
            else {
                return Err(DomainError::UnsupportedFeature(
                    "--lod requires extended adjustable DPI feature (0x2202)".into(),
                ));
            };
            let caps = entry
                .session
                .read_dpi_capabilities()
                .map_err(sanitize_domain_error)?;
            if !caps.supports_lod {
                return Err(DomainError::UnsupportedFeature(
                    "sensor does not advertise lift-off distance (LOD) control".into(),
                ));
            }
            if stage.x != stage.y && !caps.supports_independent_y {
                return Err(DomainError::UnsupportedFeature(
                    "sensor does not advertise independent X/Y DPI".into(),
                ));
            }
            let dev_idx = entry.session.transport().device_index();
            let req = dpi::encode_set_dpi_2202(
                dev_idx,
                idx,
                0,
                stage,
                caps.supports_independent_y,
                Some(lod_level.as_wire_byte()),
            )?;
            entry
                .session
                .write_feature_checked(
                    FeatureId::EXTENDED_ADJUSTABLE_DPI,
                    req.report_id(),
                    req.function_id(),
                    req.payload(),
                )
                .map_err(sanitize_domain_error)?;
        } else {
            entry
                .session
                .set_dpi(stage)
                .map_err(sanitize_domain_error)?;
        }

        entry.snapshot.dpi = Some(stage);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_polling_rate(&mut self, index: usize, rate: PollingRate) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_polling_rate(rate)
            .map_err(sanitize_domain_error)?;
        entry.snapshot.polling_rate = Some(rate);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_profile_slot(&mut self, index: usize, slot_one_based: u8) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;

        if entry
            .session
            .features()
            .index_of(FeatureId::ONBOARD_PROFILES)
            .is_none()
        {
            return Err(DomainError::UnsupportedFeature(
                "device does not advertise onboard profiles (0x8100)".into(),
            ));
        }

        let slot_zero_based = slot_one_based
            .checked_sub(1)
            .ok_or_else(|| DomainError::Validation("profile slot must be in 1..=5".to_string()))?;
        let desc = entry
            .session
            .read_onboard_description()
            .map_err(sanitize_domain_error)?;
        if slot_zero_based >= desc.profile_count {
            return Err(DomainError::Validation(format!(
                "profile slot {slot_one_based} exceeds device profile count ({})",
                desc.profile_count
            )));
        }
        let sector = desc
            .validate_profile_sector(slot_zero_based)
            .map_err(sanitize_domain_error)?;

        let mode = entry
            .session
            .get_onboard_mode()
            .map_err(sanitize_domain_error)?;
        if mode != OnboardMode::Onboard {
            entry
                .session
                .set_onboard_mode(OnboardMode::Onboard)
                .map_err(sanitize_domain_error)?;
        }
        entry
            .session
            .set_current_profile_sector(sector)
            .map_err(sanitize_domain_error)?;

        entry.snapshot.active_profile_slot = Some(slot_one_based);
        entry.snapshot.profile_count = Some(desc.profile_count);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_lighting(
        &mut self,
        index: usize,
        effect: LightingEffect,
        brightness: Option<u8>,
        zone: Option<u8>,
    ) -> Result<LightingConfig, DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;

        let zone_id = match zone {
            Some(explicit) => explicit,
            None => entry
                .session
                .discover_lighting_zones()
                .map_err(sanitize_domain_error)?
                .first()
                .map_or(0, |z| z.zone_id),
        };
        let resolved_brightness = brightness.unwrap_or(if matches!(effect, LightingEffect::Off) {
            0
        } else {
            DEFAULT_RGB_BRIGHTNESS
        });
        let config = LightingConfig::new(zone_id, effect, resolved_brightness)?;
        entry
            .session
            .set_lighting(&config)
            .map_err(sanitize_domain_error)?;
        Ok(config)
    }

    fn set_sidetone(&mut self, index: usize, level: SidetoneLevel) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_sidetone(level)
            .map_err(sanitize_domain_error)?;
        entry.snapshot.sidetone = Some(level);
        self.sync_snapshot(index);
        Ok(())
    }

    fn set_per_key_lighting(
        &mut self,
        index: usize,
        frame: &PerKeyLightingFrame,
    ) -> Result<(), DomainError> {
        let entry = self.entry_mut(index)?;
        Self::ensure_writable(entry)?;
        entry
            .session
            .set_per_key_lighting(frame)
            .map_err(sanitize_domain_error)?;
        Ok(())
    }
}

fn hydrate_session<T: HidTransport>(
    mut session: DeviceSession<T>,
    existing: &[CliDeviceSnapshot],
) -> ManagedSession<T> {
    let discover_err = session.discover().err();
    let mut info = if discover_err.is_none() {
        session.identify_device()
    } else {
        session.device_info().clone()
    };
    info.id = disambiguate_id(&info.id, existing);
    let name = sanitize_device_label(&info.name);

    let (battery, dpi_stage, polling_rate, active_profile_slot, profile_count, sidetone) =
        if discover_err.is_none() {
            let battery = has_battery_feature(&session)
                .then(|| session.read_battery().ok())
                .flatten();
            let dpi_stage = (session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some()
                || session
                    .features()
                    .index_of(FeatureId::ADJUSTABLE_DPI)
                    .is_some())
            .then(|| session.read_dpi().ok().and_then(|c| c.current()))
            .flatten();
            let polling_rate = (session
                .features()
                .index_of(FeatureId::EXTENDED_REPORT_RATE)
                .is_some()
                || session
                    .features()
                    .index_of(FeatureId::REPORT_RATE)
                    .is_some())
            .then(|| session.read_polling_rate().ok())
            .flatten();
            let sidetone = session
                .features()
                .index_of(FeatureId::SIDETONE)
                .is_some()
                .then(|| session.read_sidetone().ok())
                .flatten();

            let (active_slot, prof_count) = if session
                .features()
                .index_of(FeatureId::ONBOARD_PROFILES)
                .is_some()
            {
                let count = session
                    .read_onboard_description()
                    .ok()
                    .map(|d| d.profile_count);
                let active = session
                    .get_current_profile_sector()
                    .ok()
                    .and_then(|sector| {
                        let slot_zero = ((sector & 0x00FF) as u8).checked_sub(1)?;
                        let slot_one = slot_zero.checked_add(1)?;
                        match count {
                            Some(c) if slot_one <= c => Some(slot_one),
                            None => Some(slot_one),
                            Some(_) => None,
                        }
                    });
                (active, count)
            } else {
                (None, None)
            };

            (
                battery,
                dpi_stage,
                polling_rate,
                active_slot,
                prof_count,
                sidetone,
            )
        } else {
            (None, None, None, None, None, None)
        };

    let read_only_reason = session
        .read_only_reason()
        .map(redact_sensitive_text)
        .or_else(|| discover_err.map(|e| redact_sensitive_text(&e.to_string())));
    let read_only = read_only_reason.is_some();

    let snapshot = CliDeviceSnapshot {
        id: info.id,
        name,
        kind: info.kind,
        usb_id: info.usb_id,
        connection_mode: info.connection_mode,
        battery,
        dpi: dpi_stage,
        polling_rate,
        active_profile_slot,
        profile_count,
        sidetone,
        read_only,
        read_only_reason,
        capabilities: info.capabilities,
    };

    ManagedSession { snapshot, session }
}

fn has_battery_feature<T: HidTransport>(session: &DeviceSession<T>) -> bool {
    let features = session.features();
    features.index_of(FeatureId::UNIFIED_BATTERY).is_some()
        || features.index_of(FeatureId::BATTERY_VOLTAGE).is_some()
        || features.index_of(FeatureId::BATTERY_STATUS).is_some()
        || features.index_of(FeatureId::ADC_MEASUREMENT).is_some()
}

fn disambiguate_id(base_id: &str, existing: &[CliDeviceSnapshot]) -> String {
    if !existing.iter().any(|d| d.id == base_id) {
        return base_id.to_string();
    }
    let mut suffix = 2u32;
    loop {
        let candidate = format!("{base_id}-{suffix}");
        if !existing.iter().any(|d| d.id == candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn sanitize_domain_error(err: DomainError) -> DomainError {
    match err {
        DomainError::Validation(msg) => DomainError::Validation(redact_sensitive_text(&msg)),
        DomainError::UnsupportedFeature(msg) => {
            DomainError::UnsupportedFeature(redact_sensitive_text(&msg))
        }
        DomainError::InvalidPacketLength { expected, actual } => {
            DomainError::InvalidPacketLength { expected, actual }
        }
        DomainError::InvalidPacket(msg) => DomainError::InvalidPacket(redact_sensitive_text(&msg)),
        DomainError::Protocol { code, message } => DomainError::Protocol {
            code,
            message: redact_sensitive_text(&message),
        },
        DomainError::ReadOnlyMode { reason } => DomainError::ReadOnlyMode {
            reason: redact_sensitive_text(&reason),
        },
        DomainError::BackupFailed(msg) => DomainError::BackupFailed(redact_sensitive_text(&msg)),
        DomainError::Storage(msg) => DomainError::Storage(redact_sensitive_text(&msg)),
        DomainError::Transport(msg) => DomainError::Transport(redact_sensitive_text(&msg)),
    }
}
