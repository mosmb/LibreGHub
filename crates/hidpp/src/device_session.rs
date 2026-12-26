//! High-level hardware-safe HID++ 2.0 device session controller.

use domain::{
    BatteryStatus, ButtonMapping, DeviceInfo, DomainError, DpiConfig, DpiStage, LightingConfig,
    OnboardBackupStore, OnboardProfile, PollingRate, ProfileBackup, SidetoneLevel,
};

use crate::codec::{
    battery, controls, device_name, dpi, lighting, onboard_profiles, polling_rate, root, sidetone,
};
use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{
    FeatureId, FeatureSafetyPolicy, FeatureTable, HidTransport, HidppPacket, ProtocolVersion,
    ReportId,
};

const PING_TOKEN: u8 = 0x5A;

/// Hardware-safe controller wrapping a [`HidTransport`] with discovery and guardrails.
pub struct DeviceSession<T: HidTransport> {
    transport: T,
    protocol_version: Option<ProtocolVersion>,
    features: FeatureTable,
    read_only_reason: Option<String>,
}

impl<T: HidTransport> DeviceSession<T> {
    /// Creates a new session prior to discovery.
    #[must_use]
    pub fn new(transport: T) -> Self {
        let initial_ro = transport.device_info().read_only_reason.clone();
        Self {
            transport,
            protocol_version: None,
            features: FeatureTable::new(),
            read_only_reason: initial_ro,
        }
    }

    /// Returns device metadata from the underlying transport.
    #[must_use]
    pub fn device_info(&self) -> &DeviceInfo {
        self.transport.device_info()
    }

    /// Returns a reference to the underlying transport.
    #[must_use]
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Returns a mutable reference to the underlying transport.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Returns the discovered HID++ protocol version, if verified.
    #[must_use]
    pub const fn protocol_version(&self) -> Option<ProtocolVersion> {
        self.protocol_version
    }

    /// Returns the discovered feature table.
    #[must_use]
    pub const fn features(&self) -> &FeatureTable {
        &self.features
    }

    /// Returns `true` when writes are disabled (fail-closed read-only mode).
    #[must_use]
    pub fn is_read_only(&self) -> bool {
        self.read_only_reason.is_some()
    }

    /// Returns the reason the session is in read-only mode, if locked.
    #[must_use]
    pub fn read_only_reason(&self) -> Option<&str> {
        self.read_only_reason.as_deref()
    }

    /// Verifies HID++ 2.0 protocol support and discovers all advertised features.
    ///
    /// Feature entries and protocol version are committed atomically only after
    /// full discovery succeeds. Any failure clears partial state and latches the
    /// session into fail-closed read-only mode.
    pub fn discover(&mut self) -> Result<&FeatureTable, DomainError> {
        match self.discover_inner() {
            Ok((version, features)) => {
                self.protocol_version = Some(version);
                self.features = features;
                Ok(&self.features)
            }
            Err(err) => {
                self.protocol_version = None;
                self.features = FeatureTable::new();
                if self.read_only_reason.is_none() {
                    let reason = match &err {
                        DomainError::ReadOnlyMode { reason } => reason.clone(),
                        other => format!("discovery failed: {other}"),
                    };
                    self.latch_read_only(reason);
                }
                Err(err)
            }
        }
    }

    fn discover_inner(&mut self) -> Result<(ProtocolVersion, FeatureTable), DomainError> {
        let dev_idx = self.transport.device_index();
        let ping_req = root::encode_ping(dev_idx, PING_TOKEN)?;
        let ping_resp = self.exchange_checked(&ping_req)?;
        let version = root::decode_ping(&ping_resp, PING_TOKEN)?;
        if !version.supports_hidpp20() {
            let reason = format!(
                "unsupported HID++ protocol {}.{}; staying read-only",
                version.major, version.minor
            );
            return Err(DomainError::ReadOnlyMode { reason });
        }

        let fset_req = root::encode_get_feature(dev_idx, FeatureId::FEATURE_SET)?;
        let fset_resp = self.exchange_checked(&fset_req)?;
        let (fset_idx, _, _) = root::decode_get_feature(&fset_resp)?;
        if fset_idx == 0 {
            let reason = "device did not expose IFeatureSet (0x0001)".to_string();
            return Err(DomainError::ReadOnlyMode { reason });
        }

        let count_req = root::encode_get_feature_count(dev_idx, fset_idx)?;
        let count_resp = self.exchange_checked(&count_req)?;
        let count = root::decode_get_feature_count(&count_resp)?;

        let mut features = FeatureTable::new();
        for idx in 1..=count {
            let id_req = root::encode_get_feature_id(dev_idx, fset_idx, idx)?;
            let id_resp = self.exchange_checked(&id_req)?;
            let entry = root::decode_get_feature_id(idx, &id_resp)?;
            features.insert(entry);
        }

        Ok((version, features))
    }

    /// Reads the marketing device name via `0x0005`.
    pub fn read_device_name(&mut self) -> Result<String, DomainError> {
        let idx = self.require_feature_index(FeatureId::DEVICE_NAME)?;
        let dev_idx = self.transport.device_index();
        let len_resp = self.exchange_checked(&device_name::encode_get_count(dev_idx, idx)?)?;
        let total_len = usize::from(device_name::decode_get_count(&len_resp)?);
        let mut bytes = Vec::with_capacity(total_len);
        let mut offset = 0usize;
        while offset < total_len {
            let offset_u8 = u8::try_from(offset)
                .map_err(|_| DomainError::InvalidPacket("device name offset overflow".into()))?;
            let chunk_resp = self.exchange_checked(&device_name::encode_get_name_chunk(
                dev_idx, idx, offset_u8,
            )?)?;
            let chunk = device_name::decode_name_chunk(&chunk_resp, total_len - offset)?;
            if chunk.is_empty() {
                break;
            }
            offset += chunk.len();
            bytes.extend_from_slice(&chunk);
        }
        String::from_utf8(bytes)
            .map_err(|_| DomainError::InvalidPacket("device name is not valid UTF-8".into()))
    }

    /// Reads battery status via `0x1004` (`UnifiedBattery`) or `0x1000` (`BatteryStatus`).
    pub fn read_battery(&mut self) -> Result<BatteryStatus, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::UNIFIED_BATTERY) {
            let resp = self.exchange_checked(&battery::encode_get_status_1004(dev_idx, idx)?)?;
            return battery::decode_status_1004(&resp);
        }
        if let Some(idx) = self.features.index_of(FeatureId::BATTERY_STATUS) {
            let resp = self.exchange_checked(&battery::encode_get_status_1000(dev_idx, idx)?)?;
            return battery::decode_status_1000(&resp);
        }
        Err(DomainError::UnsupportedFeature(
            "no battery status feature discovered".into(),
        ))
    }

    /// Reads mouse DPI via `0x2202` (preferred) or `0x2201`.
    pub fn read_dpi(&mut self) -> Result<DpiConfig, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI) {
            let resp = self.exchange_checked(&dpi::encode_get_dpi_2202(dev_idx, idx, 0)?)?;
            return dpi::decode_dpi_2202(&resp);
        }
        if let Some(idx) = self.features.index_of(FeatureId::ADJUSTABLE_DPI) {
            let resp = self.exchange_checked(&dpi::encode_get_dpi_2201(dev_idx, idx, 0)?)?;
            let stage = dpi::decode_dpi_2201(&resp, 0)?;
            return DpiConfig::new(0, vec![stage]);
        }
        Err(DomainError::UnsupportedFeature(
            "no adjustable DPI feature discovered".into(),
        ))
    }

    /// Sets mouse DPI via `0x2202` (supports independent X/Y) or `0x2201`.
    pub fn set_dpi(&mut self, stage: DpiStage) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self
            .features
            .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
            .is_some()
        {
            let idx = self.require_writable_feature_index(FeatureId::EXTENDED_ADJUSTABLE_DPI)?;
            let req = dpi::encode_set_dpi_2202(dev_idx, idx, 0, stage)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        if self.features.index_of(FeatureId::ADJUSTABLE_DPI).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::ADJUSTABLE_DPI)?;
            if stage.x != stage.y {
                return Err(DomainError::UnsupportedFeature(
                    "independent X/Y DPI requires 0x2202".into(),
                ));
            }
            let req = dpi::encode_set_dpi_2201(dev_idx, idx, 0, stage.x)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        Err(DomainError::UnsupportedFeature(
            "no adjustable DPI feature discovered".into(),
        ))
    }

    /// Reads polling rate via `0x8061` (preferred, up to 8 kHz) or `0x8060`.
    pub fn read_polling_rate(&mut self) -> Result<PollingRate, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::EXTENDED_REPORT_RATE) {
            let resp = self.exchange_checked(&polling_rate::encode_get_rate_8061(dev_idx, idx)?)?;
            return polling_rate::decode_rate_8061(&resp);
        }
        if let Some(idx) = self.features.index_of(FeatureId::REPORT_RATE) {
            let resp = self.exchange_checked(&polling_rate::encode_get_rate_8060(dev_idx, idx)?)?;
            return polling_rate::decode_rate_8060(&resp);
        }
        Err(DomainError::UnsupportedFeature(
            "no report rate feature discovered".into(),
        ))
    }

    /// Sets polling rate up to 8 kHz (`0x8061`) or 1 kHz (`0x8060`).
    pub fn set_polling_rate(&mut self, rate: PollingRate) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self
            .features
            .index_of(FeatureId::EXTENDED_REPORT_RATE)
            .is_some()
        {
            let idx = self.require_writable_feature_index(FeatureId::EXTENDED_REPORT_RATE)?;
            let req = polling_rate::encode_set_rate_8061(dev_idx, idx, rate)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        if self.features.index_of(FeatureId::REPORT_RATE).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::REPORT_RATE)?;
            let req = polling_rate::encode_set_rate_8060(dev_idx, idx, rate)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        Err(DomainError::UnsupportedFeature(
            "no report rate feature discovered".into(),
        ))
    }

    /// Reads an onboard profile slot and its raw wire snapshot via `0x8100`.
    pub fn read_onboard_profile(
        &mut self,
        slot: u8,
    ) -> Result<(Vec<u8>, OnboardProfile), DomainError> {
        let idx = self.require_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let req = onboard_profiles::encode_read_slot(dev_idx, idx, slot)?;
        let resp = self.exchange_checked(&req)?;
        onboard_profiles::decode_slot(slot, &resp)
    }

    /// Reads and backs up the existing onboard slot BEFORE writing the updated profile.
    ///
    /// If backup persistence fails, this method aborts immediately and sends zero write frames.
    pub fn write_onboard_profile(
        &mut self,
        profile: &OnboardProfile,
        backup_store: &mut dyn OnboardBackupStore,
        captured_at_epoch_secs: u64,
    ) -> Result<ProfileBackup, DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let (raw_bytes, previous_profile) = self.read_onboard_profile(profile.slot)?;

        let backup = ProfileBackup {
            device_id: self.transport.device_info().id.clone(),
            slot: profile.slot,
            captured_at_epoch_secs,
            profile: previous_profile,
            raw_payload_hex: onboard_profiles::to_lower_hex(&raw_bytes),
        };
        backup_store.save_backup(&backup)?;

        let dev_idx = self.transport.device_index();
        let write_req = onboard_profiles::encode_write_slot(dev_idx, idx, profile)?;
        let write_resp = self.exchange_checked(&write_req)?;
        write_resp.check_error()?;
        Ok(backup)
    }

    /// Remaps a single programmable button or key via `0x1B04`.
    pub fn set_button_mapping(&mut self, mapping: &ButtonMapping) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::REPROG_CONTROLS_V4)?;
        let dev_idx = self.transport.device_index();
        let req = controls::encode_set_mapping(dev_idx, idx, mapping)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Configures LIGHTSYNC RGB lighting via `0x8071` (preferred) or `0x8070`.
    pub fn set_lighting(&mut self, config: &LightingConfig) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self.features.index_of(FeatureId::RGB_EFFECTS).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::RGB_EFFECTS)?;
            let req = lighting::encode_set_lighting(dev_idx, idx, config)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        if self.features.index_of(FeatureId::COLOR_LEDS).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::COLOR_LEDS)?;
            let req = lighting::encode_set_lighting(dev_idx, idx, config)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        Err(DomainError::UnsupportedFeature(
            "no LIGHTSYNC RGB feature discovered".into(),
        ))
    }

    /// Reads native headset sidetone level via `0x8300`.
    pub fn read_sidetone(&mut self) -> Result<SidetoneLevel, DomainError> {
        let idx = self.require_feature_index(FeatureId::SIDETONE)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&sidetone::encode_get_sidetone(dev_idx, idx)?)?;
        sidetone::decode_sidetone(&resp)
    }

    /// Sets native headset sidetone level via `0x8300`.
    pub fn set_sidetone(&mut self, level: SidetoneLevel) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::SIDETONE)?;
        let dev_idx = self.transport.device_index();
        let req = sidetone::encode_set_sidetone(dev_idx, idx, level)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Safety-gated write entrypoint for validating arbitrary feature IDs.
    ///
    /// Unrecognized or non-allow-listed feature IDs always fail closed, latch the
    /// session into read-only mode, and emit zero packets.
    /// `ONBOARD_PROFILES` (`0x8100`) is explicitly rejected here so callers must
    /// go through [`Self::write_onboard_profile`], which enforces read-and-backup first.
    pub fn write_feature_checked(
        &mut self,
        feature_id: FeatureId,
        report_id: ReportId,
        function_id: u8,
        params: &[u8],
    ) -> Result<HidppPacket, DomainError> {
        if feature_id == FeatureId::ONBOARD_PROFILES {
            return Err(DomainError::ReadOnlyMode {
                reason: "ONBOARD_PROFILES (0x8100) writes must use write_onboard_profile to enforce pre-write backup".into(),
            });
        }
        let idx = self.require_writable_feature_index(feature_id)?;
        let packet = HidppPacket::new(
            report_id,
            self.transport.device_index(),
            idx,
            function_id,
            DEFAULT_SOFTWARE_ID,
            params,
        )?;
        let resp = self.exchange_checked(&packet)?;
        resp.check_error()?;
        Ok(resp)
    }

    fn require_feature_index(&self, feature_id: FeatureId) -> Result<u8, DomainError> {
        if !FeatureSafetyPolicy::is_readable(feature_id) {
            return Err(DomainError::ReadOnlyMode {
                reason: format!("feature {feature_id} is not allow-listed"),
            });
        }
        self.features
            .index_of(feature_id)
            .ok_or_else(|| DomainError::UnsupportedFeature(format!("feature {feature_id} absent")))
    }

    fn ensure_writable_session(&mut self) -> Result<(), DomainError> {
        if let Some(reason) = &self.read_only_reason {
            return Err(DomainError::ReadOnlyMode {
                reason: reason.clone(),
            });
        }
        if self.protocol_version.is_none() {
            let reason = "HID++ 2.0 protocol verification has not run".to_string();
            self.latch_read_only(reason.clone());
            return Err(DomainError::ReadOnlyMode { reason });
        }
        Ok(())
    }

    fn require_writable_feature_index(&mut self, feature_id: FeatureId) -> Result<u8, DomainError> {
        self.ensure_writable_session()?;
        if let Err(err) = FeatureSafetyPolicy::require_writable(feature_id) {
            self.latch_read_only(format!(
                "blocked write to unrecognized feature {feature_id}"
            ));
            return Err(err);
        }
        self.features.index_of(feature_id).ok_or_else(|| {
            DomainError::UnsupportedFeature(format!("feature {feature_id} not discovered"))
        })
    }

    fn exchange_checked(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let wire = request.to_bytes();
        let validated_req = HidppPacket::from_bytes(&wire)?;
        let response = self.transport.exchange(&validated_req)?;
        let resp_wire = response.to_bytes();
        HidppPacket::from_bytes(&resp_wire)
    }

    fn latch_read_only(&mut self, reason: String) {
        self.read_only_reason = Some(reason);
    }
}
