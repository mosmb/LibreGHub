//! High-level hardware-safe HID++ 2.0 device session controller.

use domain::{
    AutoPowerOffTimeout, BatteryStatus, ButtonMapping, ConnectionMode, DeviceCapability,
    DeviceInfo, DeviceKind, DomainError, DpiConfig, DpiStage, FnInversionState, GameModeConfig,
    HeadsetEqConfig, HeadsetEqInfo, LiftOffDistance, LightingConfig, MacroStep, OnboardBackupStore,
    OnboardProfile, PerKeyLightingFrame, PollingRate, ProfileBackup, SidetoneLevel,
    SmartShiftConfig, ZoneLightingConfig,
};

use crate::codec::device_info::DeviceHardwareIdentity;
use crate::codec::device_name::HidppDeviceType;
use crate::codec::disable_keys::GameModeCapabilities;
use crate::codec::dpi::{ExtendedDpiCapabilities, ExtendedDpiState};
use crate::codec::equalizer::{
    is_eq_param_rejection, EqGainLocation, EqGainPersistence, EqInfoHeader, EqualizerDiagnostics,
};
use crate::codec::gkey::MkeyBank;
use crate::codec::lighting::{LightingEffectInfo, LightingZoneInfo};
use crate::codec::mode_status::ModeStatus;
use crate::codec::onboard_profiles::{OnboardMode, OnboardProfilesDescription};
use crate::codec::{
    angle_snapping, auto_power_off, battery, controls, device_info, device_name, disable_keys, dpi,
    equalizer, fn_inversion, gkey, lighting, mode_status, onboard_macros, onboard_profiles,
    per_key_lighting, polling_rate, root, sidetone, smart_shift,
};
use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{
    DeviceCatalog, FeatureId, FeatureSafetyPolicy, FeatureTable, HidTransport, HidppPacket,
    ProtocolVersion, ReportId,
};

const PING_TOKEN: u8 = 0x5A;
const ONBOARD_READ_CHUNK: usize = 16;

/// Hardware-safe controller wrapping a [`HidTransport`] with discovery and guardrails.
pub struct DeviceSession<T: HidTransport> {
    transport: T,
    protocol_version: Option<ProtocolVersion>,
    features: FeatureTable,
    read_only_reason: Option<String>,
    lighting_zones: Option<Vec<LightingZoneInfo>>,
    dpi_capabilities: Option<ExtendedDpiCapabilities>,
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
            lighting_zones: None,
            dpi_capabilities: None,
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
        self.lighting_zones = None;
        self.dpi_capabilities = None;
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
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        String::from_utf8(bytes)
            .map_err(|_| DomainError::InvalidPacket("device name is not valid UTF-8".into()))
    }

    /// Reads the HID++ 2.0 device type enum via `0x0005` fn `2`.
    pub fn read_device_type(&mut self) -> Result<HidppDeviceType, DomainError> {
        let idx = self.require_feature_index(FeatureId::DEVICE_NAME)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&device_name::encode_get_device_type(dev_idx, idx)?)?;
        device_name::decode_device_type(&resp)
    }

    /// Reads non-PII hardware identity via `0x0003` fn `0` (discarding `unitId`).
    pub fn read_hardware_identity(&mut self) -> Result<DeviceHardwareIdentity, DomainError> {
        let idx = self.require_feature_index(FeatureId::DEVICE_FW_VERSION)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&device_info::encode_get_device_info(dev_idx, idx)?)?;
        device_info::decode_get_device_info(&resp)
    }

    /// Builds an accurate live [`DeviceInfo`] from `0x0005`, `0x0003`, and the discovered
    /// [`FeatureTable`].
    pub fn identify_device(&mut self) -> DeviceInfo {
        let base = self.transport.device_info().clone();
        let dev_idx = self.transport.device_index();

        let name = self
            .read_device_name()
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| base.name.clone());

        let has_dpi_feature = self.features.index_of(FeatureId::ADJUSTABLE_DPI).is_some()
            || self
                .features
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some();
        let has_headset_feature = self.features.index_of(FeatureId::SIDETONE).is_some()
            || self.features.index_of(FeatureId::EQUALIZER).is_some()
            || self.features.index_of(FeatureId::ADC_MEASUREMENT).is_some();
        let lower_name = name.to_ascii_lowercase();
        let kind = self
            .read_device_type()
            .ok()
            .and_then(HidppDeviceType::to_device_kind)
            .or(if has_dpi_feature {
                Some(DeviceKind::Mouse)
            } else if has_headset_feature {
                Some(DeviceKind::Headset)
            } else {
                None
            })
            .unwrap_or_else(|| {
                if lower_name.contains("headset")
                    || lower_name.contains("g733")
                    || lower_name.contains("g535")
                    || lower_name.contains("g935")
                    || (lower_name.contains("pro x 2") && !lower_name.contains("superlight"))
                {
                    DeviceKind::Headset
                } else {
                    base.kind
                }
            });

        let hw = self.read_hardware_identity().ok();
        let mut supported_connections = hw
            .as_ref()
            .map(DeviceHardwareIdentity::supported_connections)
            .filter(|modes| !modes.is_empty())
            .unwrap_or_else(|| base.supported_connections.clone());
        let connection_mode = classify_active_connection_mode(dev_idx, &base, hw.as_ref());
        if !supported_connections.contains(&connection_mode) {
            supported_connections.push(connection_mode);
        }

        let capabilities = if self.features.is_empty() {
            base.capabilities.clone()
        } else {
            derive_capabilities(&self.features)
        };

        let catalog_match = match_catalog_identity(
            &name,
            kind,
            hw.as_ref().map(|h| h.model_id_hex.as_str()),
            base.usb_id,
        );
        if let Some(reason) = catalog_match
            .as_ref()
            .and_then(|entry| entry.read_only_reason.clone())
        {
            if self.read_only_reason.is_none() {
                self.latch_read_only(reason);
            }
        }
        let id = catalog_match.as_ref().map_or_else(
            || {
                let label = if name.trim().is_empty() {
                    hw.as_ref().map_or("device", |h| h.model_id_hex.as_str())
                } else {
                    name.as_str()
                };
                format!(
                    "{}-{:04x}-{:04x}-idx{:02x}",
                    sanitize_slug(label),
                    base.usb_id.vid,
                    base.usb_id.pid,
                    dev_idx
                )
            },
            |entry| entry.id.clone(),
        );
        let receiver_ids = catalog_match.map_or(base.receiver_ids, |entry| entry.receiver_ids);

        DeviceInfo {
            id,
            name,
            kind,
            usb_id: base.usb_id,
            receiver_ids,
            connection_mode,
            supported_connections,
            capabilities,
            read_only_reason: self.read_only_reason.clone(),
        }
    }

    /// Reads battery status via `0x1004`, `0x1001`, `0x1000`, or `0x1F20` (in that order).
    pub fn read_battery(&mut self) -> Result<BatteryStatus, DomainError> {
        self.read_battery_with_source().map(|(_, status)| status)
    }

    /// Reads battery status and returns the specific HID++ feature ID that supplied it.
    pub fn read_battery_with_source(&mut self) -> Result<(FeatureId, BatteryStatus), DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::UNIFIED_BATTERY) {
            let resp = self.exchange_checked(&battery::encode_get_status_1004(dev_idx, idx)?)?;
            return Ok((
                FeatureId::UNIFIED_BATTERY,
                battery::decode_status_1004(&resp)?,
            ));
        }
        if let Some(idx) = self.features.index_of(FeatureId::BATTERY_VOLTAGE) {
            let resp = self.exchange_checked(&battery::encode_get_voltage_1001(dev_idx, idx)?)?;
            return Ok((
                FeatureId::BATTERY_VOLTAGE,
                battery::decode_voltage_1001(&resp)?,
            ));
        }
        if let Some(idx) = self.features.index_of(FeatureId::BATTERY_STATUS) {
            let resp = self.exchange_checked(&battery::encode_get_status_1000(dev_idx, idx)?)?;
            return Ok((
                FeatureId::BATTERY_STATUS,
                battery::decode_status_1000(&resp)?,
            ));
        }
        if let Some(idx) = self.features.index_of(FeatureId::ADC_MEASUREMENT) {
            let resp = self.exchange_checked(&battery::encode_get_adc_1f20(dev_idx, idx)?)?;
            return Ok((FeatureId::ADC_MEASUREMENT, battery::decode_adc_1f20(&resp)?));
        }
        Err(DomainError::UnsupportedFeature(
            "no battery status feature discovered".into(),
        ))
    }

    /// Queries extended sensor capabilities via `0x2202` fn `1`.
    pub fn read_dpi_capabilities(&mut self) -> Result<ExtendedDpiCapabilities, DomainError> {
        if let Some(caps) = self.dpi_capabilities {
            return Ok(caps);
        }
        let idx = self.require_feature_index(FeatureId::EXTENDED_ADJUSTABLE_DPI)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&dpi::encode_get_capabilities_2202(dev_idx, idx, 0)?)?;
        let caps = dpi::decode_capabilities_2202(&resp)?;
        self.dpi_capabilities = Some(caps);
        Ok(caps)
    }

    /// Reads mouse DPI via `0x2202` (preferred) or `0x2201`.
    pub fn read_dpi(&mut self) -> Result<DpiConfig, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI) {
            let resp = self.exchange_checked(&dpi::encode_get_dpi_2202(dev_idx, idx, 0)?)?;
            let state = dpi::decode_dpi_state_2202(&resp)?;
            let y = if state.y == 0 { state.x } else { state.y };
            let stage = DpiStage::new(0, state.x, y)?;
            return DpiConfig::new(0, vec![stage]);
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

    /// Reads full extended sensor state (X/Y DPI, defaults, and LOD) via `0x2202` fn `5`.
    pub fn read_dpi_state(&mut self) -> Result<ExtendedDpiState, DomainError> {
        let idx = self.require_feature_index(FeatureId::EXTENDED_ADJUSTABLE_DPI)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&dpi::encode_get_dpi_2202(dev_idx, idx, 0)?)?;
        dpi::decode_dpi_state_2202(&resp)
    }

    /// Sets mouse DPI and optional lift-off distance via `0x2202`.
    ///
    /// Rejects independent X/Y DPI when unsupported, rejects explicit `lod` when unsupported,
    /// and preserves the current device LOD when `lod` is `None`.
    pub fn set_dpi_with_lod(
        &mut self,
        stage: DpiStage,
        lod: Option<LiftOffDistance>,
    ) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        let idx = self.require_writable_feature_index(FeatureId::EXTENDED_ADJUSTABLE_DPI)?;
        let caps = self.read_dpi_capabilities()?;
        if stage.x != stage.y && !caps.supports_independent_y {
            return Err(DomainError::UnsupportedFeature(
                "sensor does not advertise independent X/Y DPI".into(),
            ));
        }
        if lod.is_some() && !caps.supports_lod {
            return Err(DomainError::UnsupportedFeature(
                "sensor does not advertise lift-off distance (LOD) control".into(),
            ));
        }
        let lod_byte = if caps.supports_lod {
            match lod {
                Some(explicit) => Some(explicit.as_wire_byte()),
                None => {
                    let state = self.read_dpi_state()?;
                    if state.lod == 0 {
                        return Err(DomainError::Validation(
                            "device reported zero LOD while advertising LOD support; refusing unsafe write"
                                .into(),
                        ));
                    }
                    Some(state.lod)
                }
            }
        } else {
            None
        };
        let req = dpi::encode_set_dpi_2202(
            dev_idx,
            idx,
            0,
            stage,
            caps.supports_independent_y,
            lod_byte,
        )?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Sets mouse DPI via `0x2202` (preserving current LOD byte when supported) or `0x2201`.
    pub fn set_dpi(&mut self, stage: DpiStage) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self
            .features
            .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
            .is_some()
        {
            return self.set_dpi_with_lod(stage, None);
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

    /// Reads the list of supported polling rates via `0x8061` fn `1` or `0x8060` fn `0`.
    pub fn read_supported_polling_rates(&mut self) -> Result<Vec<PollingRate>, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::EXTENDED_REPORT_RATE) {
            let resp =
                self.exchange_checked(&polling_rate::encode_get_rate_list_8061(dev_idx, idx)?)?;
            return polling_rate::decode_rate_list_8061(&resp);
        }
        if let Some(idx) = self.features.index_of(FeatureId::REPORT_RATE) {
            let resp =
                self.exchange_checked(&polling_rate::encode_get_rate_list_8060(dev_idx, idx)?)?;
            return polling_rate::decode_rate_list_8060(&resp);
        }
        Err(DomainError::UnsupportedFeature(
            "no report rate feature discovered".into(),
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

    /// Sets polling rate after verifying the device advertises support for `rate`.
    pub fn set_polling_rate(&mut self, rate: PollingRate) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self
            .features
            .index_of(FeatureId::EXTENDED_REPORT_RATE)
            .is_some()
        {
            let idx = self.require_writable_feature_index(FeatureId::EXTENDED_REPORT_RATE)?;
            let list_resp =
                self.exchange_checked(&polling_rate::encode_get_rate_list_8061(dev_idx, idx)?)?;
            let supported = polling_rate::decode_rate_list_8061(&list_resp)?;
            if !supported.contains(&rate) {
                return Err(DomainError::UnsupportedFeature(format!(
                    "device does not advertise polling rate {rate}"
                )));
            }
            let req = polling_rate::encode_set_rate_8061(dev_idx, idx, rate)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        if self.features.index_of(FeatureId::REPORT_RATE).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::REPORT_RATE)?;
            if rate.is_high_speed() {
                return Err(DomainError::UnsupportedFeature(format!(
                    "{rate} requires extended report rate feature 0x8061"
                )));
            }
            let list_resp =
                self.exchange_checked(&polling_rate::encode_get_rate_list_8060(dev_idx, idx)?)?;
            let supported = polling_rate::decode_rate_list_8060(&list_resp)?;
            if !supported.contains(&rate) {
                return Err(DomainError::UnsupportedFeature(format!(
                    "device does not advertise polling rate {rate}"
                )));
            }
            let req = polling_rate::encode_set_rate_8060(dev_idx, idx, rate)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        Err(DomainError::UnsupportedFeature(
            "no report rate feature discovered".into(),
        ))
    }

    /// Reads the onboard profiles hardware description via `0x8100` fn `0`.
    pub fn read_onboard_description(&mut self) -> Result<OnboardProfilesDescription, DomainError> {
        let idx = self.require_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp =
            self.exchange_checked(&onboard_profiles::encode_get_description(dev_idx, idx)?)?;
        onboard_profiles::decode_description(&resp)
    }

    /// Reads the current onboard mode (`Onboard` or `Host`) via `0x8100` fn `2`.
    pub fn get_onboard_mode(&mut self) -> Result<OnboardMode, DomainError> {
        let idx = self.require_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp =
            self.exchange_checked(&onboard_profiles::encode_get_onboard_mode(dev_idx, idx)?)?;
        onboard_profiles::decode_onboard_mode(&resp)
    }

    /// Sets the onboard operating mode (`Onboard` or `Host`) via `0x8100` fn `1`.
    pub fn set_onboard_mode(&mut self, mode: OnboardMode) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&onboard_profiles::encode_set_onboard_mode(
            dev_idx, idx, mode,
        )?)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads the active onboard profile sector via `0x8100` fn `4`.
    pub fn get_current_profile_sector(&mut self) -> Result<u16, DomainError> {
        let idx = self.require_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp =
            self.exchange_checked(&onboard_profiles::encode_get_current_profile(dev_idx, idx)?)?;
        onboard_profiles::decode_current_profile(&resp)
    }

    /// Sets the active onboard profile sector via `0x8100` fn `3`.
    pub fn set_current_profile_sector(&mut self, sector: u16) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&onboard_profiles::encode_set_current_profile(
            dev_idx, idx, sector,
        )?)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads the active DPI stage index in onboard mode via `0x8100` fn `0x0B`.
    pub fn get_current_dpi_index(&mut self) -> Result<u8, DomainError> {
        let idx = self.require_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&onboard_profiles::encode_get_current_dpi_index(
            dev_idx, idx,
        )?)?;
        onboard_profiles::decode_current_dpi_index(&resp)
    }

    /// Sets the active DPI stage index in onboard mode via `0x8100` fn `0x0C`.
    pub fn set_current_dpi_index(&mut self, dpi_index: u8) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&onboard_profiles::encode_set_current_dpi_index(
            dev_idx, idx, dpi_index,
        )?)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads a full onboard flash sector via chunked `0x8100` fn `5` (`memoryRead`) requests.
    ///
    /// Clamps the final request offset to `sector_size - 16` when the remaining tail is
    /// smaller than 16 bytes, matching real Logitech firmware requirements.
    pub fn read_onboard_sector(
        &mut self,
        sector: u16,
        sector_size: u16,
    ) -> Result<Vec<u8>, DomainError> {
        if !(onboard_profiles::MIN_READ_SECTOR_SIZE..=onboard_profiles::MAX_SECTOR_SIZE)
            .contains(&sector_size)
        {
            return Err(DomainError::Validation(format!(
                "invalid onboard sector size {sector_size}"
            )));
        }
        let idx = self.require_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let dev_idx = self.transport.device_index();
        let total = usize::from(sector_size);
        let mut out = Vec::with_capacity(total);
        let mut offset = 0usize;
        while offset < total {
            let remaining = total - offset;
            if remaining < ONBOARD_READ_CHUNK {
                let clamped_offset = (total - ONBOARD_READ_CHUNK) as u16;
                let resp = self.exchange_checked(&onboard_profiles::encode_memory_read(
                    dev_idx,
                    idx,
                    sector,
                    clamped_offset,
                )?)?;
                let chunk = onboard_profiles::decode_memory_read_chunk(&resp)?;
                let start = ONBOARD_READ_CHUNK - remaining;
                out.extend_from_slice(&chunk[start..]);
                break;
            }
            let resp = self.exchange_checked(&onboard_profiles::encode_memory_read(
                dev_idx,
                idx,
                sector,
                offset as u16,
            )?)?;
            let chunk = onboard_profiles::decode_memory_read_chunk(&resp)?;
            out.extend_from_slice(&chunk);
            offset += ONBOARD_READ_CHUNK;
        }
        Ok(out)
    }

    /// Reads an onboard profile slot and its raw flash sector snapshot via `0x8100`.
    pub fn read_onboard_profile(
        &mut self,
        slot: u8,
    ) -> Result<(Vec<u8>, OnboardProfile), DomainError> {
        let desc = self.read_onboard_description()?;
        if !desc.is_readable_sector_size() {
            return Err(DomainError::ReadOnlyMode {
                reason: format!(
                    "onboard sector size {} outside safe bounds",
                    desc.sector_size
                ),
            });
        }
        let sector = desc.validate_profile_sector(slot)?;
        let raw = self.read_onboard_sector(sector, desc.sector_size)?;
        let profile = onboard_profiles::decode_profile_sector(slot, desc, &raw);
        Ok((raw, profile))
    }

    /// Reads, validates, and backs up the existing onboard sector BEFORE writing changes.
    ///
    /// Fails closed with [`DomainError::ReadOnlyMode`] and zero write frames if the device's
    /// `profile_format_id` is not allow-listed, `memory_model_id != 1`, counts are zero,
    /// the sector size is out of bounds, or the existing sector fails CRC-16/CCITT-FALSE.
    pub fn write_onboard_profile(
        &mut self,
        profile: &OnboardProfile,
        backup_store: &mut dyn OnboardBackupStore,
        captured_at_epoch_secs: u64,
    ) -> Result<ProfileBackup, DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let desc = self.read_onboard_description()?;
        if !desc.is_writable_format() {
            return Err(DomainError::ReadOnlyMode {
                reason: format!(
                    "onboard profile format {} (memory_model={}, sector_size={}) is not in the verified writable allow-list",
                    desc.profile_format_id, desc.memory_model_id, desc.sector_size
                ),
            });
        }
        let sector = desc.validate_profile_sector(profile.slot)?;

        let existing_raw = self.read_onboard_sector(sector, desc.sector_size)?;
        if !onboard_profiles::verify_sector_crc(&existing_raw) {
            return Err(DomainError::ReadOnlyMode {
                reason: "existing onboard profile sector CRC-16/CCITT-FALSE verification failed"
                    .to_string(),
            });
        }

        let high_speed_rate = match profile.polling_rate {
            Some(rate) if rate.is_high_speed() => {
                let supported = self.read_supported_polling_rates()?;
                if !supported.contains(&rate) {
                    return Err(DomainError::UnsupportedFeature(format!(
                        "device does not advertise polling rate {rate}"
                    )));
                }
                Some(rate)
            }
            _ => None,
        };

        let previous_profile =
            onboard_profiles::decode_profile_sector(profile.slot, desc, &existing_raw);
        let backup = ProfileBackup {
            device_id: self.transport.device_info().id.clone(),
            slot: profile.slot,
            captured_at_epoch_secs,
            profile: previous_profile,
            raw_payload_hex: onboard_profiles::to_lower_hex(&existing_raw),
        };
        backup_store.save_backup(&backup)?;

        let patched = onboard_profiles::patch_profile_sector(desc, &existing_raw, profile)?;
        self.write_onboard_sector_verified(idx, sector, &existing_raw, &patched, false)?;

        if let Some(rate) = high_speed_rate {
            self.set_polling_rate(rate)?;
        }
        Ok(backup)
    }

    /// Reads and validates a `macro_format_id == 1` onboard macro sector via `0x8100`.
    pub fn read_onboard_macro(&mut self, sector: u16) -> Result<Vec<MacroStep>, DomainError> {
        let desc = self.read_onboard_description()?;
        onboard_macros::validate_macro_sector_read(desc, sector)?;
        let raw = self.read_onboard_sector(sector, desc.sector_size)?;
        onboard_macros::decode_macro_sector(desc, &raw)
    }

    /// Validates, backs up, and writes a `macro_format_id == 1` onboard macro sector via `0x8100`.
    ///
    /// Fails closed with [`DomainError::ReadOnlyMode`] and zero write frames when the session
    /// is read-only, the device uses an unsupported `macro_format_id`, or an existing non-erased
    /// sector fails CRC-16/CCITT-FALSE verification.
    pub fn write_onboard_macro_sector(
        &mut self,
        sector: u16,
        steps: &[MacroStep],
        backup_store: &mut dyn OnboardBackupStore,
        captured_at_epoch_secs: u64,
    ) -> Result<ProfileBackup, DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ONBOARD_PROFILES)?;
        let desc = self.read_onboard_description()?;
        onboard_macros::validate_macro_sector_write(desc, sector)?;
        let encoded = onboard_macros::encode_macro_sector(desc, steps)?;

        let existing_raw = self.read_onboard_sector(sector, desc.sector_size)?;
        if !onboard_macros::is_erased_sector(&existing_raw)
            && !onboard_profiles::verify_sector_crc(&existing_raw)
        {
            return Err(DomainError::ReadOnlyMode {
                reason: "existing onboard macro sector CRC-16/CCITT-FALSE verification failed"
                    .to_string(),
            });
        }

        let backup = ProfileBackup {
            device_id: self.transport.device_info().id.clone(),
            slot: sector as u8,
            captured_at_epoch_secs,
            profile: OnboardProfile::new(sector as u8, format!("Macro Sector {sector}")),
            raw_payload_hex: onboard_profiles::to_lower_hex(&existing_raw),
        };
        backup_store.save_backup(&backup)?;
        self.write_onboard_sector_verified(idx, sector, &existing_raw, &encoded, true)?;
        Ok(backup)
    }

    fn write_onboard_sector_verified(
        &mut self,
        idx: u8,
        sector: u16,
        existing_raw: &[u8],
        target: &[u8],
        allow_erased_existing: bool,
    ) -> Result<(), DomainError> {
        let sector_size = u16::try_from(target.len())
            .map_err(|_| DomainError::Validation("onboard sector length exceeds u16".into()))?;
        if let Err(write_err) = self.write_onboard_sector_bytes(idx, sector, target) {
            match self.read_onboard_sector(sector, sector_size) {
                Ok(after) if after == existing_raw => {}
                Ok(_) => {
                    self.latch_read_only(format!(
                        "onboard sector 0x{sector:04X} contents changed after aborted write"
                    ));
                }
                Err(read_err) => {
                    self.latch_read_only(format!(
                        "onboard sector 0x{sector:04X} readback failed after aborted write: {read_err}"
                    ));
                }
            }
            return Err(write_err);
        }

        let readback = match self.read_onboard_sector(sector, sector_size) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.latch_read_only(format!(
                    "onboard sector 0x{sector:04X} readback failed after write: {err}"
                ));
                return Err(DomainError::Transport(format!(
                    "post-write readback failed on onboard sector 0x{sector:04X}: {err}"
                )));
            }
        };
        if readback == target && onboard_profiles::verify_sector_crc(&readback) {
            return Ok(());
        }

        if let Err(rollback_err) = self.write_onboard_sector_bytes(idx, sector, existing_raw) {
            self.latch_read_only(format!(
                "onboard sector 0x{sector:04X} rollback write failed: {rollback_err}"
            ));
            return Err(DomainError::Transport(format!(
                "post-write readback mismatch on onboard sector 0x{sector:04X} and rollback write failed: {rollback_err}"
            )));
        }

        let rollback_readback = match self.read_onboard_sector(sector, sector_size) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.latch_read_only(format!(
                    "onboard sector 0x{sector:04X} rollback readback failed: {err}"
                ));
                return Err(DomainError::Transport(format!(
                    "post-write readback mismatch on onboard sector 0x{sector:04X} and rollback readback failed: {err}"
                )));
            }
        };
        let rollback_crc_ok = onboard_profiles::verify_sector_crc(&rollback_readback)
            || (allow_erased_existing && onboard_macros::is_erased_sector(&rollback_readback));
        if rollback_readback != existing_raw || !rollback_crc_ok {
            self.latch_read_only(format!(
                "onboard sector 0x{sector:04X} rollback verification failed"
            ));
            return Err(DomainError::Transport(format!(
                "post-write readback mismatch on onboard sector 0x{sector:04X}; rollback verification failed, session locked read-only"
            )));
        }
        Err(DomainError::Transport(format!(
            "post-write readback mismatch on onboard sector 0x{sector:04X}; rolled back and verified original sector"
        )))
    }

    fn write_onboard_sector_bytes(
        &mut self,
        idx: u8,
        sector: u16,
        bytes: &[u8],
    ) -> Result<(), DomainError> {
        let count = u16::try_from(bytes.len())
            .map_err(|_| DomainError::Validation("onboard sector length exceeds u16".into()))?;
        let dev_idx = self.transport.device_index();
        let addr_req = onboard_profiles::encode_memory_addr_write(dev_idx, idx, sector, 0, count)?;
        let addr_resp = self.exchange_non_idempotent_checked(&addr_req)?;
        addr_resp.check_error()?;

        for chunk_slice in bytes.chunks(ONBOARD_READ_CHUNK) {
            let mut chunk = [0u8; ONBOARD_READ_CHUNK];
            chunk[..chunk_slice.len()].copy_from_slice(chunk_slice);
            let write_req = onboard_profiles::encode_memory_write(dev_idx, idx, &chunk)?;
            let write_res = self
                .exchange_non_idempotent_checked(&write_req)
                .and_then(|resp| resp.check_error());
            if let Err(err) = write_res {
                self.abort_onboard_write_best_effort(dev_idx, idx);
                return Err(err);
            }
        }

        let end_req = onboard_profiles::encode_memory_write_end(dev_idx, idx)?;
        let end_resp = self.exchange_non_idempotent_checked(&end_req)?;
        end_resp.check_error()?;
        Ok(())
    }

    fn abort_onboard_write_best_effort(&mut self, dev_idx: u8, idx: u8) {
        if let Ok(end_req) = onboard_profiles::encode_memory_write_end(dev_idx, idx) {
            let _ = self.exchange_non_idempotent_checked(&end_req);
        }
    }

    /// Remaps or diverts a single programmable control via `0x1B04`.
    pub fn set_button_mapping(&mut self, mapping: &ButtonMapping) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::REPROG_CONTROLS_V4)?;
        let dev_idx = self.transport.device_index();
        let req = controls::encode_set_mapping(dev_idx, idx, mapping)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads hardware capabilities for Game Mode (`0x4522` preferred, then `0x4521`).
    pub fn read_game_mode_capabilities(&mut self) -> Result<GameModeCapabilities, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::DISABLE_KEYS_BY_USAGE) {
            let resp =
                self.exchange_checked(&disable_keys::encode_get_capabilities_4522(dev_idx, idx)?)?;
            return Ok(GameModeCapabilities::ByUsage {
                max_disabled: disable_keys::decode_capabilities_4522(&resp)?,
            });
        }
        if let Some(idx) = self.features.index_of(FeatureId::DISABLE_KEYS) {
            let resp =
                self.exchange_checked(&disable_keys::encode_get_capabilities_4521(dev_idx, idx)?)?;
            return Ok(GameModeCapabilities::Mask(
                disable_keys::decode_capabilities_4521(&resp)?,
            ));
        }
        Err(DomainError::UnsupportedFeature(
            "no Game Mode / disable-keys feature discovered".into(),
        ))
    }

    /// Reads currently disabled Game Mode keys via `0x4521`.
    ///
    /// Devices exposing only `0x4522` provide no read-active-keys opcode and return
    /// [`DomainError::UnsupportedFeature`].
    pub fn read_game_mode(&mut self) -> Result<GameModeConfig, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::DISABLE_KEYS) {
            let resp =
                self.exchange_checked(&disable_keys::encode_get_disabled_keys_4521(dev_idx, idx)?)?;
            let mask = disable_keys::decode_disabled_keys_4521(&resp)?;
            return GameModeConfig::from_mask(mask);
        }
        if self
            .features
            .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
            .is_some()
        {
            return Err(DomainError::UnsupportedFeature(
                "0x4522 DisableKeysByUsage does not support reading active disabled keys".into(),
            ));
        }
        Err(DomainError::UnsupportedFeature(
            "no Game Mode / disable-keys feature discovered".into(),
        ))
    }

    /// Deterministically replaces the keyboard Game Mode disabled key set (`0x4522` or `0x4521`).
    ///
    /// On `0x4522`, validates all usages against `max_disabled` before calling `enableAllKeys()`
    /// (`fn 0x03`) followed by `disableKeys(usages)` (`fn 0x01`) when non-empty.
    /// On `0x4521`, validates the mask against `getCapabilities()` before calling `setDisabledKeys`.
    pub fn set_game_mode(&mut self, config: &GameModeConfig) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();

        if self
            .features
            .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
            .is_some()
        {
            let idx = self.require_writable_feature_index(FeatureId::DISABLE_KEYS_BY_USAGE)?;
            let caps_resp =
                self.exchange_checked(&disable_keys::encode_get_capabilities_4522(dev_idx, idx)?)?;
            let max_disabled = disable_keys::decode_capabilities_4522(&caps_resp)?;

            let mut usages = Vec::new();
            let mut seen = [false; 256];
            for usage in disable_keys::mask_to_hid_usages(config.disabled_mask())
                .into_iter()
                .chain(config.disabled_usages().iter().copied())
            {
                if !seen[usize::from(usage)] {
                    seen[usize::from(usage)] = true;
                    usages.push(usage);
                }
            }
            let disable_packets =
                disable_keys::encode_disable_keys_4522(dev_idx, idx, &usages, max_disabled)?;
            let clear_resp =
                self.exchange_checked(&disable_keys::encode_enable_all_keys_4522(dev_idx, idx)?)?;
            clear_resp.check_error()?;
            for pkt in &disable_packets {
                let resp = self.exchange_checked(pkt)?;
                resp.check_error()?;
            }
            return Ok(());
        }

        if self.features.index_of(FeatureId::DISABLE_KEYS).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::DISABLE_KEYS)?;
            let usage_mask = disable_keys::hid_usages_to_mask(config.disabled_usages())?;
            let mask = config.disabled_mask() | usage_mask;
            let caps_resp =
                self.exchange_checked(&disable_keys::encode_get_capabilities_4521(dev_idx, idx)?)?;
            let supported_mask = disable_keys::decode_capabilities_4521(&caps_resp)?;
            let req =
                disable_keys::encode_set_disabled_keys_4521(dev_idx, idx, mask, supported_mask)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }

        Err(DomainError::UnsupportedFeature(
            "no Game Mode / disable-keys feature discovered".into(),
        ))
    }

    /// Reads keyboard Fn inversion state via `0x40A3` (preferred), `0x40A2`, or `0x40A0`.
    pub fn read_fn_inversion(
        &mut self,
        host_index: Option<u8>,
    ) -> Result<FnInversionState, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::FN_INVERSION_MULTI_HOST) {
            let host = host_index.unwrap_or(fn_inversion::HOST_CURRENT);
            let resp = self.exchange_checked(&fn_inversion::encode_get_fn_inversion_multi_host(
                dev_idx, idx, host,
            )?)?;
            return fn_inversion::decode_fn_inversion_multi_host(&resp);
        }
        let target = self
            .features
            .index_of(FeatureId::NEW_FN_INVERSION)
            .or_else(|| self.features.index_of(FeatureId::FN_INVERSION))
            .ok_or_else(|| {
                DomainError::UnsupportedFeature("no Fn inversion feature discovered".into())
            })?;
        let resp =
            self.exchange_checked(&fn_inversion::encode_get_fn_inversion(dev_idx, target)?)?;
        fn_inversion::decode_fn_inversion(&resp)
    }

    /// Sets keyboard Fn inversion state via `0x40A3` (preferred), `0x40A2`, or `0x40A0`.
    pub fn set_fn_inversion(
        &mut self,
        inverted: bool,
        host_index: Option<u8>,
    ) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self
            .features
            .index_of(FeatureId::FN_INVERSION_MULTI_HOST)
            .is_some()
        {
            let idx = self.require_writable_feature_index(FeatureId::FN_INVERSION_MULTI_HOST)?;
            let host = host_index.unwrap_or(fn_inversion::HOST_CURRENT);
            let req =
                fn_inversion::encode_set_fn_inversion_multi_host(dev_idx, idx, host, inverted)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            return Ok(());
        }
        let feature_id = if self
            .features
            .index_of(FeatureId::NEW_FN_INVERSION)
            .is_some()
        {
            FeatureId::NEW_FN_INVERSION
        } else if self.features.index_of(FeatureId::FN_INVERSION).is_some() {
            FeatureId::FN_INVERSION
        } else {
            return Err(DomainError::UnsupportedFeature(
                "no Fn inversion feature discovered".into(),
            ));
        };
        let idx = self.require_writable_feature_index(feature_id)?;
        let req = fn_inversion::encode_set_fn_inversion(dev_idx, idx, inverted)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Discovers LIGHTSYNC RGB zones (`0x8070`) or clusters (`0x8071`) and their effects.
    pub fn discover_lighting_zones(&mut self) -> Result<Vec<LightingZoneInfo>, DomainError> {
        let dev_idx = self.transport.device_index();
        let zones = if let Some(idx) = self.features.index_of(FeatureId::RGB_EFFECTS) {
            let count_resp =
                self.exchange_checked(&lighting::encode_get_cluster_count_8071(dev_idx, idx)?)?;
            let cluster_count = lighting::decode_cluster_count_8071(&count_resp)?;
            let mut discovered = Vec::with_capacity(usize::from(cluster_count));
            for cluster_id in 0..cluster_count {
                let info_resp = self.exchange_checked(&lighting::encode_get_cluster_info_8071(
                    dev_idx, idx, cluster_id,
                )?)?;
                let (location, eff_count) = lighting::decode_cluster_info_8071(&info_resp)?;
                let mut effects = Vec::with_capacity(usize::from(eff_count));
                for eff_idx in 0..eff_count {
                    let eff_resp =
                        self.exchange_checked(&lighting::encode_get_cluster_effect_info_8071(
                            dev_idx, idx, cluster_id, eff_idx,
                        )?)?;
                    let effect_id = lighting::decode_cluster_effect_id_8071(&eff_resp)?;
                    effects.push(LightingEffectInfo {
                        index: eff_idx,
                        effect_id,
                    });
                }
                discovered.push(LightingZoneInfo {
                    zone_id: cluster_id,
                    location,
                    effects,
                });
            }
            discovered
        } else if let Some(idx) = self.features.index_of(FeatureId::COLOR_LEDS) {
            let info_resp =
                self.exchange_checked(&lighting::encode_get_info_8070(dev_idx, idx)?)?;
            let zone_count = lighting::decode_zone_count_8070(&info_resp)?;
            let mut discovered = Vec::with_capacity(usize::from(zone_count));
            for zone_idx in 0..zone_count {
                let zone_resp = self.exchange_checked(&lighting::encode_get_zone_info_8070(
                    dev_idx, idx, zone_idx,
                )?)?;
                let (zone_id, location, eff_count) = lighting::decode_zone_info_8070(&zone_resp)?;
                let mut effects = Vec::with_capacity(usize::from(eff_count));
                for eff_idx in 0..eff_count {
                    let eff_resp =
                        self.exchange_checked(&lighting::encode_get_zone_effect_info_8070(
                            dev_idx, idx, zone_id, eff_idx,
                        )?)?;
                    let effect_id = lighting::decode_zone_effect_id_8070(&eff_resp)?;
                    effects.push(LightingEffectInfo {
                        index: eff_idx,
                        effect_id,
                    });
                }
                discovered.push(LightingZoneInfo {
                    zone_id,
                    location,
                    effects,
                });
            }
            discovered
        } else {
            return Err(DomainError::UnsupportedFeature(
                "no LIGHTSYNC RGB feature discovered".into(),
            ));
        };
        self.lighting_zones = Some(zones.clone());
        Ok(zones)
    }

    /// Configures LIGHTSYNC RGB lighting via `0x8071` (preferred) or `0x8070` using dynamic
    /// zone/effect discovery and refusing unadvertised effects.
    pub fn set_lighting(&mut self, config: &LightingConfig) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        let target_feature = if self.features.index_of(FeatureId::RGB_EFFECTS).is_some() {
            FeatureId::RGB_EFFECTS
        } else if self.features.index_of(FeatureId::COLOR_LEDS).is_some() {
            FeatureId::COLOR_LEDS
        } else {
            return Err(DomainError::UnsupportedFeature(
                "no LIGHTSYNC RGB feature discovered".into(),
            ));
        };
        let idx = self.require_writable_feature_index(target_feature)?;

        let zones = if let Some(cached) = self.lighting_zones.clone() {
            cached
        } else {
            self.discover_lighting_zones()?
        };
        let zone = zones
            .iter()
            .find(|z| z.zone_id == config.zone_id)
            .ok_or_else(|| {
                DomainError::UnsupportedFeature(format!(
                    "lighting zone {} not advertised by device",
                    config.zone_id
                ))
            })?;
        let effect_id = lighting::effect_id_for(config.effect);
        let effect_index = zone.find_effect_index(effect_id).ok_or_else(|| {
            DomainError::UnsupportedFeature(format!(
                "lighting effect 0x{effect_id:04X} not advertised for zone {}",
                config.zone_id
            ))
        })?;

        if target_feature == FeatureId::RGB_EFFECTS {
            let sw_resp =
                self.exchange_checked(&lighting::encode_set_sw_control_8071(dev_idx, idx)?)?;
            sw_resp.check_error()?;
            let req = lighting::encode_set_cluster_effect_8071(dev_idx, idx, config, effect_index)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
        } else {
            let sw_resp =
                self.exchange_checked(&lighting::encode_set_sw_control_8070(dev_idx, idx)?)?;
            sw_resp.check_error()?;
            let req = lighting::encode_set_zone_effect_8070(dev_idx, idx, config, effect_index)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
        }
        Ok(())
    }

    /// Configures extended per-zone RAM-only LIGHTSYNC lighting (`Wave`, `Starlight`, `Ripple`,
    /// or basic effects) via `0x8071`/`0x8070`. Fails closed if zone or effect is unadvertised.
    pub fn set_zone_lighting(&mut self, config: &ZoneLightingConfig) -> Result<(), DomainError> {
        config.validate()?;
        self.ensure_writable_session()?;
        let effect_id = lighting::extended_effect_id_for(config.effect).ok_or_else(|| {
            DomainError::UnsupportedFeature(
                "screen-sampler and audio-visualizer require RAM frame streaming via host_engine"
                    .into(),
            )
        })?;
        let dev_idx = self.transport.device_index();
        let target_feature = if self.features.index_of(FeatureId::RGB_EFFECTS).is_some() {
            FeatureId::RGB_EFFECTS
        } else if self.features.index_of(FeatureId::COLOR_LEDS).is_some() {
            FeatureId::COLOR_LEDS
        } else {
            return Err(DomainError::UnsupportedFeature(
                "no LIGHTSYNC RGB feature discovered".into(),
            ));
        };
        let idx = self.require_writable_feature_index(target_feature)?;
        let zones = if let Some(cached) = self.lighting_zones.clone() {
            cached
        } else {
            self.discover_lighting_zones()?
        };
        let zone = zones
            .iter()
            .find(|z| z.zone_id == config.zone_id)
            .ok_or_else(|| {
                DomainError::UnsupportedFeature(format!(
                    "lighting zone {} not advertised by device",
                    config.zone_id
                ))
            })?;
        let effect_index = zone.find_effect_index(effect_id).ok_or_else(|| {
            DomainError::UnsupportedFeature(format!(
                "lighting effect 0x{effect_id:04X} not advertised for zone {}",
                config.zone_id
            ))
        })?;

        if target_feature == FeatureId::RGB_EFFECTS {
            let sw_resp =
                self.exchange_checked(&lighting::encode_set_sw_control_8071(dev_idx, idx)?)?;
            sw_resp.check_error()?;
            let req =
                lighting::encode_set_cluster_lighting_8071(dev_idx, idx, config, effect_index)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
        } else {
            let sw_resp =
                self.exchange_checked(&lighting::encode_set_sw_control_8070(dev_idx, idx)?)?;
            sw_resp.check_error()?;
            let req = lighting::encode_set_zone_lighting_8070(dev_idx, idx, config, effect_index)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
        }
        Ok(())
    }

    /// Reads optical sensor angle snapping state via `0x2230`.
    pub fn read_angle_snapping(&mut self) -> Result<bool, DomainError> {
        let idx = self.require_feature_index(FeatureId::ANGLE_SNAPPING)?;
        let dev_idx = self.transport.device_index();
        let resp =
            self.exchange_checked(&angle_snapping::encode_get_angle_snapping(dev_idx, idx)?)?;
        angle_snapping::decode_angle_snapping(&resp)
    }

    /// Writes optical sensor angle snapping via `0x2230` with post-write readback and rollback.
    pub fn set_angle_snapping(&mut self, enabled: bool) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::ANGLE_SNAPPING)?;
        let dev_idx = self.transport.device_index();
        let prev = self.read_angle_snapping()?;
        let req = angle_snapping::encode_set_angle_snapping(dev_idx, idx, enabled)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        let actual = self.read_angle_snapping()?;
        if actual != enabled {
            let rollback = angle_snapping::encode_set_angle_snapping(dev_idx, idx, prev)?;
            let _ = self.exchange_checked(&rollback);
            return Err(DomainError::InvalidPacket(format!(
                "angle snapping readback mismatch: requested {enabled}, read {actual}"
            )));
        }
        Ok(())
    }

    /// Reads dual-mode scroll wheel SmartShift state via `0x2111` (preferred) or `0x2110`.
    pub fn read_smart_shift(&mut self) -> Result<SmartShiftConfig, DomainError> {
        let dev_idx = self.transport.device_index();
        if let Some(idx) = self.features.index_of(FeatureId::SMART_SHIFT_ENHANCED) {
            FeatureSafetyPolicy::require_readable(FeatureId::SMART_SHIFT_ENHANCED)?;
            let resp =
                self.exchange_checked(&smart_shift::encode_get_smart_shift_2111(dev_idx, idx)?)?;
            return Ok(smart_shift::decode_smart_shift_2111(&resp)?.config);
        }
        let idx = self.require_feature_index(FeatureId::SMART_SHIFT)?;
        let resp =
            self.exchange_checked(&smart_shift::encode_get_smart_shift_2110(dev_idx, idx)?)?;
        smart_shift::decode_smart_shift_2110(&resp)
    }

    /// Writes dual-mode scroll wheel SmartShift state via `0x2111` (preferred) or `0x2110`
    /// with post-write readback verification and rollback on mismatch.
    pub fn set_smart_shift(&mut self, config: SmartShiftConfig) -> Result<(), DomainError> {
        config.validate()?;
        self.ensure_writable_session()?;
        let dev_idx = self.transport.device_index();
        if self
            .features
            .index_of(FeatureId::SMART_SHIFT_ENHANCED)
            .is_some()
        {
            let idx = self.require_writable_feature_index(FeatureId::SMART_SHIFT_ENHANCED)?;
            let prev_resp =
                self.exchange_checked(&smart_shift::encode_get_smart_shift_2111(dev_idx, idx)?)?;
            let prev = smart_shift::decode_smart_shift_2111(&prev_resp)?;
            let req = smart_shift::encode_set_smart_shift_2111(dev_idx, idx, config, prev.torque)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            let verify_resp =
                self.exchange_checked(&smart_shift::encode_get_smart_shift_2111(dev_idx, idx)?)?;
            let actual = smart_shift::decode_smart_shift_2111(&verify_resp)?.config;
            if actual != config {
                if let Ok(rb) =
                    smart_shift::encode_set_smart_shift_2111(dev_idx, idx, prev.config, prev.torque)
                {
                    let _ = self.exchange_checked(&rb);
                }
                return Err(DomainError::InvalidPacket(
                    "SmartShift 0x2111 readback mismatch".into(),
                ));
            }
            return Ok(());
        }
        if self.features.index_of(FeatureId::SMART_SHIFT).is_some() {
            let idx = self.require_writable_feature_index(FeatureId::SMART_SHIFT)?;
            let prev_resp =
                self.exchange_checked(&smart_shift::encode_get_smart_shift_2110(dev_idx, idx)?)?;
            let prev = smart_shift::decode_smart_shift_2110(&prev_resp)?;
            let req = smart_shift::encode_set_smart_shift_2110(dev_idx, idx, config)?;
            let resp = self.exchange_checked(&req)?;
            resp.check_error()?;
            let verify_resp =
                self.exchange_checked(&smart_shift::encode_get_smart_shift_2110(dev_idx, idx)?)?;
            let actual = smart_shift::decode_smart_shift_2110(&verify_resp)?;
            if actual != config {
                if let Ok(rb) = smart_shift::encode_set_smart_shift_2110(dev_idx, idx, prev) {
                    let _ = self.exchange_checked(&rb);
                }
                return Err(DomainError::InvalidPacket(
                    "SmartShift 0x2110 readback mismatch".into(),
                ));
            }
            return Ok(());
        }
        Err(DomainError::UnsupportedFeature(
            "no SmartShift feature (0x2110/0x2111) discovered".into(),
        ))
    }

    /// Reads the number of programmable G-keys via `0x8010`.
    pub fn read_gkey_count(&mut self) -> Result<u8, DomainError> {
        let idx = self.require_feature_index(FeatureId::GKEY)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&gkey::encode_get_gkey_count(dev_idx, idx)?)?;
        gkey::decode_gkey_count(&resp)
    }

    /// Enables or disables RAM-only software G-key reporting via `0x8010` fn `2`.
    pub fn set_gkey_software_mode(&mut self, enabled: bool) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::GKEY)?;
        let dev_idx = self.transport.device_index();
        let req = gkey::encode_set_gkey_software_mode(dev_idx, idx, enabled)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads the number of M-key macro bank buttons via `0x8020`.
    pub fn read_mkey_count(&mut self) -> Result<u8, DomainError> {
        let idx = self.require_feature_index(FeatureId::MKEYS)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&gkey::encode_get_mkey_count(dev_idx, idx)?)?;
        gkey::decode_mkey_count(&resp)
    }

    /// Updates RAM-only M1/M2/M3 bank LED indicators via `0x8020` fn `2`.
    pub fn set_mkey_leds(&mut self, bank: MkeyBank) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::MKEYS)?;
        let dev_idx = self.transport.device_index();
        let req = gkey::encode_set_mkey_leds(dev_idx, idx, bank)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads strictly read-only power / gaming surface mode status flags via `0x8090`.
    pub fn read_mode_status(&mut self) -> Result<ModeStatus, DomainError> {
        let idx = self.require_feature_index(FeatureId::MODE_STATUS)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&mode_status::encode_get_mode_status(dev_idx, idx)?)?;
        mode_status::decode_mode_status(&resp)
    }

    /// Returns `true` when the discovered feature table exposes `0x8081` (`PerKeyLightingV2`).
    #[must_use]
    pub fn supports_per_key_lighting(&self) -> bool {
        self.features
            .index_of(FeatureId::PER_KEY_LIGHTING)
            .is_some()
    }

    /// Applies per-key RGB LED colors via `0x8081` (`PerKeyLightingV2`, RAM-only).
    ///
    /// Enforces the read-only latch first (`0` TX if read-only), encodes and validates
    /// all frames before emitting any packet, sends `0x8071` software-control pre-flight
    /// once when `0x8071` is present, and never touches `0x8100`.
    pub fn set_per_key_lighting(&mut self, frame: &PerKeyLightingFrame) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::PER_KEY_LIGHTING)?;
        let dev_idx = self.transport.device_index();
        let packets = per_key_lighting::encode_per_key_frame_8081(dev_idx, idx, frame)?;
        if let Some(rgb_idx) = self.features.index_of(FeatureId::RGB_EFFECTS) {
            let sw_resp =
                self.exchange_checked(&lighting::encode_set_sw_control_8071(dev_idx, rgb_idx)?)?;
            sw_resp.check_error()?;
        }
        for pkt in &packets {
            let resp = self.exchange_checked(pkt)?;
            resp.check_error()?;
        }
        Ok(())
    }

    /// Reads native headset sidetone level via `0x8300` (`0..=100` scale).
    pub fn read_sidetone(&mut self) -> Result<SidetoneLevel, DomainError> {
        let idx = self.require_feature_index(FeatureId::SIDETONE)?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&sidetone::encode_get_sidetone(dev_idx, idx)?)?;
        sidetone::decode_sidetone(&resp)
    }

    /// Sets native headset sidetone level via `0x8300` (`0..=100` scale).
    pub fn set_sidetone(&mut self, level: SidetoneLevel) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::SIDETONE)?;
        let dev_idx = self.transport.device_index();
        let req = sidetone::encode_set_sidetone(dev_idx, idx, level)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads hardware headset equalizer info, capabilities, frequencies, and both RAM/EEPROM gains.
    pub fn read_equalizer_diagnostics(&mut self) -> Result<EqualizerDiagnostics, DomainError> {
        let idx = self.require_feature_index(FeatureId::EQUALIZER)?;
        let dev_idx = self.transport.device_index();
        let (header, info) = self.read_equalizer_header_and_info(dev_idx, idx)?;

        let mut ram_err = None;
        let ram_gains_db = match self.read_eq_levels_at(dev_idx, idx, &info, EqGainLocation::Ram) {
            Ok(gains) => Some(gains),
            Err(err) if is_eq_param_rejection(&err) => {
                ram_err = Some(err);
                None
            }
            Err(err) => return Err(err),
        };
        let mut eeprom_err = None;
        let eeprom_gains_db =
            match self.read_eq_levels_at(dev_idx, idx, &info, EqGainLocation::Eeprom) {
                Ok(gains) => Some(gains),
                Err(err) if is_eq_param_rejection(&err) => {
                    eeprom_err = Some(err);
                    None
                }
                Err(err) => return Err(err),
            };

        if ram_gains_db.is_none() && eeprom_gains_db.is_none() {
            return Err(ram_err.or(eeprom_err).unwrap_or_else(|| {
                DomainError::UnsupportedFeature("0x8310 getEqLevels rejected RAM and EEPROM".into())
            }));
        }

        Ok(EqualizerDiagnostics {
            header,
            frequencies_hz: info.frequencies_hz,
            ram_gains_db,
            eeprom_gains_db,
        })
    }

    /// Reads active hardware headset equalizer gains (`RAM` first, falling back to `EEPROM`).
    pub fn read_equalizer(&mut self) -> Result<HeadsetEqConfig, DomainError> {
        let idx = self.require_feature_index(FeatureId::EQUALIZER)?;
        let dev_idx = self.transport.device_index();
        let (_, info) = self.read_equalizer_header_and_info(dev_idx, idx)?;
        let gains_db = match self.read_eq_levels_at(dev_idx, idx, &info, EqGainLocation::Ram) {
            Ok(gains) => gains,
            Err(ref err) if is_eq_param_rejection(err) => {
                self.read_eq_levels_at(dev_idx, idx, &info, EqGainLocation::Eeprom)?
            }
            Err(err) => return Err(err),
        };
        HeadsetEqConfig::new(info, gains_db)
    }

    /// Writes validated equalizer band gains with an explicit [`EqGainPersistence`] and no fallback.
    pub fn set_equalizer_with_persistence(
        &mut self,
        config: &HeadsetEqConfig,
        persistence: EqGainPersistence,
    ) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::EQUALIZER)?;
        let dev_idx = self.transport.device_index();
        self.validate_eq_config_against_device(dev_idx, idx, config)?;
        self.write_eq_levels_at(dev_idx, idx, config, persistence)
    }

    /// Writes live equalizer band gains to volatile RAM only (`0x00`), never falling back to EEPROM.
    pub fn set_equalizer_live(&mut self, config: &HeadsetEqConfig) -> Result<(), DomainError> {
        self.set_equalizer_with_persistence(config, EqGainPersistence::Volatile)
    }

    /// Writes validated hardware equalizer band gains via `0x8310` fn `0x03`.
    ///
    /// Attempts `VolatileAndNonVolatile` (`0x01`) first. If the firmware rejects `0x01` with a
    /// parameter/unsupported error, falls back to attempting `Volatile` (`0x00`) and
    /// `NonVolatileOnly` (`0x02`), succeeding if either write succeeds.
    pub fn set_equalizer(&mut self, config: &HeadsetEqConfig) -> Result<(), DomainError> {
        let idx = self.require_writable_feature_index(FeatureId::EQUALIZER)?;
        let dev_idx = self.transport.device_index();
        self.validate_eq_config_against_device(dev_idx, idx, config)?;

        match self.write_eq_levels_at(
            dev_idx,
            idx,
            config,
            EqGainPersistence::VolatileAndNonVolatile,
        ) {
            Ok(()) => Ok(()),
            Err(ref err) if is_eq_param_rejection(err) => {
                let ram_res =
                    self.write_eq_levels_at(dev_idx, idx, config, EqGainPersistence::Volatile);
                if let Err(ref rerr) = ram_res {
                    if !is_eq_param_rejection(rerr) {
                        return ram_res;
                    }
                }
                let eeprom_res = self.write_eq_levels_at(
                    dev_idx,
                    idx,
                    config,
                    EqGainPersistence::NonVolatileOnly,
                );
                if let Err(ref eerr) = eeprom_res {
                    if !is_eq_param_rejection(eerr) {
                        return eeprom_res;
                    }
                }
                if ram_res.is_ok() || eeprom_res.is_ok() {
                    Ok(())
                } else {
                    Err(ram_res
                        .err()
                        .or_else(|| eeprom_res.err())
                        .unwrap_or_else(|| err.clone()))
                }
            }
            Err(err) => Err(err),
        }
    }

    fn read_equalizer_header_and_info(
        &mut self,
        dev_idx: u8,
        idx: u8,
    ) -> Result<(EqInfoHeader, HeadsetEqInfo), DomainError> {
        let info_resp = self.exchange_checked(&equalizer::encode_get_eq_info(dev_idx, idx)?)?;
        let header = equalizer::decode_eq_info(&info_resp)?;

        let total_bands = usize::from(header.band_count);
        let mut frequencies_hz = Vec::with_capacity(total_bands);
        let mut start_band = 0usize;
        while start_band < total_bands {
            let start_u8 = u8::try_from(start_band)
                .map_err(|_| DomainError::InvalidPacket("0x8310 start_band overflow".into()))?;
            let freq_resp = self.exchange_checked(&equalizer::encode_get_eq_frequencies(
                dev_idx, idx, start_u8,
            )?)?;
            freq_resp.check_error()?;
            let echoed_start = freq_resp.payload().first().copied().ok_or_else(|| {
                DomainError::InvalidPacket("empty 0x8310 frequency response".into())
            })?;
            if echoed_start != start_u8 {
                return Err(DomainError::InvalidPacket(format!(
                    "0x8310 frequency page start mismatch: expected {start_u8}, got {echoed_start}"
                )));
            }
            let page = equalizer::decode_eq_frequencies(&freq_resp, total_bands - start_band)?;
            start_band += page.len();
            frequencies_hz.extend(page);
        }

        let info = HeadsetEqInfo::new(
            header.band_count,
            header.db_min,
            header.db_max,
            frequencies_hz,
        )?;
        Ok((header, info))
    }

    fn read_eq_levels_at(
        &mut self,
        dev_idx: u8,
        idx: u8,
        info: &HeadsetEqInfo,
        location: EqGainLocation,
    ) -> Result<Vec<i8>, DomainError> {
        let resp =
            self.exchange_checked(&equalizer::encode_get_eq_levels_at(dev_idx, idx, location)?)?;
        equalizer::decode_eq_levels(&resp, info)
    }

    fn validate_eq_config_against_device(
        &mut self,
        dev_idx: u8,
        idx: u8,
        config: &HeadsetEqConfig,
    ) -> Result<(), DomainError> {
        let info_resp = self.exchange_checked(&equalizer::encode_get_eq_info(dev_idx, idx)?)?;
        let header = equalizer::decode_eq_info(&info_resp)?;
        if config.info.band_count != header.band_count
            || config.gains_db.len() != usize::from(header.band_count)
        {
            return Err(DomainError::Validation(format!(
                "headset EQ band count mismatch: config has {}, device reports {}",
                config.gains_db.len(),
                header.band_count
            )));
        }
        for &gain in &config.gains_db {
            if !(header.db_min..=header.db_max).contains(&gain) {
                return Err(DomainError::Validation(format!(
                    "headset EQ gain {gain} dB outside device range {}..={} dB",
                    header.db_min, header.db_max
                )));
            }
        }
        Ok(())
    }

    fn write_eq_levels_at(
        &mut self,
        dev_idx: u8,
        idx: u8,
        config: &HeadsetEqConfig,
        persistence: EqGainPersistence,
    ) -> Result<(), DomainError> {
        let req =
            equalizer::encode_set_eq_levels_with_persistence(dev_idx, idx, config, persistence)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    /// Reads headset auto-power-off timeout via `0x1F20` v2+ fn `0x01`.
    pub fn read_auto_power_off(&mut self) -> Result<AutoPowerOffTimeout, DomainError> {
        let entry = self.require_auto_power_off_entry()?;
        let dev_idx = self.transport.device_index();
        let resp = self.exchange_checked(&auto_power_off::encode_get_auto_power_off(
            dev_idx,
            entry.index,
        )?)?;
        auto_power_off::decode_auto_power_off(&resp)
    }

    /// Writes headset auto-power-off timeout via `0x1F20` v2+ fn `0x02`.
    ///
    /// Fails closed with [`DomainError::UnsupportedFeature`] and zero TX if the device
    /// advertises `0x1F20` version `< 2`.
    pub fn set_auto_power_off(&mut self, timeout: AutoPowerOffTimeout) -> Result<(), DomainError> {
        self.ensure_writable_session()?;
        let idx = self.require_writable_feature_index(FeatureId::ADC_MEASUREMENT)?;
        let entry = self.require_auto_power_off_entry()?;
        debug_assert_eq!(idx, entry.index);
        let dev_idx = self.transport.device_index();
        let req = auto_power_off::encode_set_auto_power_off(dev_idx, entry.index, timeout)?;
        let resp = self.exchange_checked(&req)?;
        resp.check_error()?;
        Ok(())
    }

    fn require_auto_power_off_entry(&self) -> Result<crate::FeatureEntry, DomainError> {
        let entry = self
            .features
            .get(FeatureId::ADC_MEASUREMENT)
            .ok_or_else(|| DomainError::UnsupportedFeature("feature 0x1F20 absent".into()))?;
        if entry.version < auto_power_off::MIN_AUTO_POWER_OFF_VERSION {
            return Err(DomainError::UnsupportedFeature(format!(
                "0x1F20 auto-power-off requires feature version >= {}, device reported v{}",
                auto_power_off::MIN_AUTO_POWER_OFF_VERSION,
                entry.version
            )));
        }
        Ok(entry)
    }

    /// Safety-gated write entrypoint for validating arbitrary feature IDs.
    ///
    /// Unrecognized or non-allow-listed feature IDs always fail closed, latch the
    /// session into read-only mode, and emit zero packets.
    /// `ONBOARD_PROFILES` (`0x8100`) is explicitly rejected here so callers must
    /// go through [`Self::write_onboard_profile`], which enforces pre-write backup.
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
        if feature_id == FeatureId::ADC_MEASUREMENT {
            return Err(DomainError::ReadOnlyMode {
                reason: "ADC_MEASUREMENT (0x1F20) writes must use set_auto_power_off to enforce v2+ version gating".into(),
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
        FeatureSafetyPolicy::require_readable(feature_id)?;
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
        let entry = self.features.get(feature_id).ok_or_else(|| {
            DomainError::UnsupportedFeature(format!("feature {feature_id} not discovered"))
        })?;
        if entry.is_write_blocked() {
            let reason = format!(
                "blocked write to feature {feature_id} with forbidden flags 0x{:02X}",
                entry.flags
            );
            self.latch_read_only(reason.clone());
            return Err(DomainError::ReadOnlyMode { reason });
        }
        if feature_id == FeatureId::ADC_MEASUREMENT {
            return Ok(self.require_auto_power_off_entry()?.index);
        }
        Ok(entry.index)
    }

    fn exchange_checked(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let wire = request.to_bytes();
        let validated_req = HidppPacket::from_bytes(&wire)?;
        let response = self.transport.exchange(&validated_req)?;
        let resp_wire = response.to_bytes();
        HidppPacket::from_bytes(&resp_wire)
    }

    fn exchange_non_idempotent_checked(
        &mut self,
        request: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        let wire = request.to_bytes();
        let validated_req = HidppPacket::from_bytes(&wire)?;
        let response = self.transport.exchange_non_idempotent(&validated_req)?;
        let resp_wire = response.to_bytes();
        HidppPacket::from_bytes(&resp_wire)
    }

    fn latch_read_only(&mut self, reason: String) {
        self.read_only_reason = Some(reason);
    }
}

fn derive_capabilities(features: &FeatureTable) -> Vec<DeviceCapability> {
    let mut caps = Vec::new();
    let mut push_unique = |cap: DeviceCapability| {
        if !caps.contains(&cap) {
            caps.push(cap);
        }
    };
    if features.index_of(FeatureId::ADJUSTABLE_DPI).is_some() {
        push_unique(DeviceCapability::Dpi);
    }
    if features
        .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
        .is_some()
    {
        push_unique(DeviceCapability::Dpi);
        push_unique(DeviceCapability::ExtendedDpi);
    }
    if features.index_of(FeatureId::REPORT_RATE).is_some() {
        push_unique(DeviceCapability::PollingRate);
    }
    if features.index_of(FeatureId::EXTENDED_REPORT_RATE).is_some() {
        push_unique(DeviceCapability::PollingRate);
        push_unique(DeviceCapability::HighSpeedPolling);
    }
    if features.index_of(FeatureId::ONBOARD_PROFILES).is_some() {
        push_unique(DeviceCapability::OnboardProfiles);
    }
    if features.index_of(FeatureId::REPROG_CONTROLS_V4).is_some() {
        push_unique(DeviceCapability::ProgrammableControls);
    }
    if features.index_of(FeatureId::COLOR_LEDS).is_some()
        || features.index_of(FeatureId::RGB_EFFECTS).is_some()
    {
        push_unique(DeviceCapability::RgbLighting);
    }
    if features.index_of(FeatureId::PER_KEY_LIGHTING).is_some() {
        push_unique(DeviceCapability::PerKeyRgb);
    }
    if features.index_of(FeatureId::BATTERY_STATUS).is_some()
        || features.index_of(FeatureId::BATTERY_VOLTAGE).is_some()
        || features.index_of(FeatureId::UNIFIED_BATTERY).is_some()
        || features.index_of(FeatureId::ADC_MEASUREMENT).is_some()
    {
        push_unique(DeviceCapability::BatteryStatus);
    }
    if features.index_of(FeatureId::SIDETONE).is_some() {
        push_unique(DeviceCapability::HeadsetSidetone);
    }
    if features.index_of(FeatureId::EQUALIZER).is_some() {
        push_unique(DeviceCapability::HeadsetEqualizer);
    }
    if features
        .get(FeatureId::ADC_MEASUREMENT)
        .is_some_and(|entry| entry.version >= auto_power_off::MIN_AUTO_POWER_OFF_VERSION)
    {
        push_unique(DeviceCapability::HeadsetAutoPowerOff);
    }
    if features.index_of(FeatureId::DISABLE_KEYS).is_some()
        || features
            .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
            .is_some()
    {
        push_unique(DeviceCapability::GameMode);
    }
    if features.index_of(FeatureId::FN_INVERSION).is_some()
        || features.index_of(FeatureId::NEW_FN_INVERSION).is_some()
        || features
            .index_of(FeatureId::FN_INVERSION_MULTI_HOST)
            .is_some()
    {
        push_unique(DeviceCapability::FnInversion);
    }
    caps
}

fn classify_active_connection_mode(
    dev_idx: u8,
    base: &DeviceInfo,
    hw: Option<&DeviceHardwareIdentity>,
) -> ConnectionMode {
    if (0x01..=0x06).contains(&dev_idx) || device_info::is_headset_wireless_dongle(base.usb_id) {
        return ConnectionMode::Lightspeed;
    }
    if dev_idx == 0xFF
        && base.connection_mode == ConnectionMode::WiredUsb
        && !DeviceCatalog::is_shared_receiver_pid(base.usb_id)
    {
        return ConnectionMode::WiredUsb;
    }
    if hw.is_some_and(DeviceHardwareIdentity::supports_usb) {
        ConnectionMode::WiredUsb
    } else if hw.is_some_and(|h| h.supports_bluetooth() && !h.supports_equad()) {
        ConnectionMode::Bluetooth
    } else {
        base.connection_mode
    }
}

fn match_catalog_identity(
    name: &str,
    kind: DeviceKind,
    model_id_hex: Option<&str>,
    usb_id: domain::UsbId,
) -> Option<DeviceInfo> {
    if let Some(hex) = model_id_hex {
        if let Some(entry) = DeviceCatalog::find_by_model_id_hex(hex) {
            return Some(entry);
        }
    }
    if let Some(entry) = DeviceCatalog::find_by_name_and_kind(name, Some(kind)) {
        return Some(entry);
    }
    if !DeviceCatalog::is_shared_receiver_pid(usb_id) {
        return DeviceCatalog::find_by_usb_id(usb_id);
    }
    None
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "device".to_string()
    } else {
        out
    }
}
