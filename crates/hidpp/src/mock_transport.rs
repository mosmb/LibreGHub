//! Deterministic in-memory mock HID++ 2.0 transport and priority device fixtures.

use std::collections::BTreeMap;

use domain::{
    BatteryStatus, ButtonMapping, ChargingState, DeviceInfo, DomainError, DpiStage, LightingConfig,
    PollingRate, SidetoneLevel,
};

use crate::packet::HIDPP_ERROR_INDEX;
use crate::{DeviceCatalog, FeatureId, HidTransport, HidppPacket, ProtocolVersion, ReportId};

/// Simulated hardware state backing a [`MockTransport`].
#[derive(Debug, Clone)]
pub struct MockDeviceState {
    /// Device metadata.
    pub info: DeviceInfo,
    /// HID++ device index (`0xFF` direct, `1..=6` receiver).
    pub device_index: u8,
    /// Reported protocol version.
    pub protocol_version: ProtocolVersion,
    /// Advertised features in deterministic order.
    pub features: Vec<FeatureId>,
    /// Battery readout.
    pub battery: Option<BatteryStatus>,
    /// Active DPI stage.
    pub dpi_stage: Option<DpiStage>,
    /// Active polling rate.
    pub polling_rate: Option<PollingRate>,
    /// Stored raw onboard profile slot bytes (`slot -> 16-byte snapshot`).
    pub onboard_slots: BTreeMap<u8, [u8; 16]>,
    /// Last applied button mappings keyed by control ID.
    pub button_mappings: BTreeMap<u16, ButtonMapping>,
    /// Last applied lighting config keyed by zone ID.
    pub lighting: BTreeMap<u8, Vec<u8>>,
    /// Headset sidetone level.
    pub sidetone: Option<SidetoneLevel>,
    /// Optional forced raw response error code.
    pub inject_protocol_error: Option<u8>,
}

/// Deterministic mock HID++ 2.0 transport for unit and integration tests.
#[derive(Debug, Clone)]
pub struct MockTransport {
    state: MockDeviceState,
    recorded_requests: Vec<HidppPacket>,
}

impl MockTransport {
    /// Creates a mock transport from an explicit device state.
    #[must_use]
    pub fn new(state: MockDeviceState) -> Self {
        Self {
            state,
            recorded_requests: Vec::new(),
        }
    }

    /// Returns a pre-configured mock **Logitech G PRO X LIGHTSPEED** mouse.
    #[must_use]
    pub fn g_pro_x_lightspeed() -> Self {
        let mut onboard_slots = BTreeMap::new();
        // Slot 0 enabled, stage 0, 800x800 DPI, 1000 Hz (1000 us).
        let mut slot0 = [0u8; 16];
        slot0[0] = 0;
        slot0[1] = 1;
        slot0[2] = 0;
        let dpi_bytes = 800u16.to_be_bytes();
        slot0[3..5].copy_from_slice(&dpi_bytes);
        slot0[5..7].copy_from_slice(&dpi_bytes);
        slot0[7..9].copy_from_slice(&1000u16.to_be_bytes());
        onboard_slots.insert(0, slot0);

        Self::new(MockDeviceState {
            info: DeviceCatalog::g_pro_x_lightspeed(),
            device_index: 0x01,
            protocol_version: ProtocolVersion::new(4, 5),
            features: vec![
                FeatureId::FEATURE_SET,
                FeatureId::DEVICE_NAME,
                FeatureId::UNIFIED_BATTERY,
                FeatureId::ADJUSTABLE_DPI,
                FeatureId::EXTENDED_ADJUSTABLE_DPI,
                FeatureId::REPORT_RATE,
                FeatureId::EXTENDED_REPORT_RATE,
                FeatureId::REPROG_CONTROLS_V4,
                FeatureId::ONBOARD_PROFILES,
            ],
            battery: Some(BatteryStatus {
                percentage: 84,
                next_percentage: None,
                charging_state: ChargingState::Discharging,
            }),
            dpi_stage: Some(DpiStage {
                index: 0,
                x: 800,
                y: 800,
            }),
            polling_rate: Some(PollingRate::Hz1000),
            onboard_slots,
            button_mappings: BTreeMap::new(),
            lighting: BTreeMap::new(),
            sidetone: None,
            inject_protocol_error: None,
        })
    }

    /// Returns a pre-configured mock **Logitech G915 X LIGHTSPEED TKL** keyboard.
    #[must_use]
    pub fn g915_x_lightspeed_tkl() -> Self {
        let mut onboard_slots = BTreeMap::new();
        let mut slot0 = [0u8; 16];
        slot0[0] = 0;
        slot0[1] = 1;
        slot0[7..9].copy_from_slice(&1000u16.to_be_bytes());
        onboard_slots.insert(0, slot0);

        Self::new(MockDeviceState {
            info: DeviceCatalog::g915_x_lightspeed_tkl(),
            device_index: 0x02,
            protocol_version: ProtocolVersion::new(4, 5),
            features: vec![
                FeatureId::FEATURE_SET,
                FeatureId::DEVICE_NAME,
                FeatureId::BATTERY_STATUS,
                FeatureId::REPROG_CONTROLS_V4,
                FeatureId::RGB_EFFECTS,
                FeatureId::ONBOARD_PROFILES,
            ],
            battery: Some(BatteryStatus {
                percentage: 62,
                next_percentage: Some(50),
                charging_state: ChargingState::Discharging,
            }),
            dpi_stage: None,
            polling_rate: None,
            onboard_slots,
            button_mappings: BTreeMap::new(),
            lighting: BTreeMap::new(),
            sidetone: None,
            inject_protocol_error: None,
        })
    }

    /// Returns a pre-configured mock **Logitech G PRO X** headset.
    #[must_use]
    pub fn g_pro_x_headset() -> Self {
        Self::new(MockDeviceState {
            info: DeviceCatalog::g_pro_x_headset(),
            device_index: 0xFF,
            protocol_version: ProtocolVersion::new(4, 2),
            features: vec![
                FeatureId::FEATURE_SET,
                FeatureId::DEVICE_NAME,
                FeatureId::BATTERY_STATUS,
                FeatureId::SIDETONE,
            ],
            battery: Some(BatteryStatus {
                percentage: 100,
                next_percentage: Some(100),
                charging_state: ChargingState::Full,
            }),
            dpi_stage: None,
            polling_rate: None,
            onboard_slots: BTreeMap::new(),
            button_mappings: BTreeMap::new(),
            lighting: BTreeMap::new(),
            sidetone: SidetoneLevel::new(40).ok(),
            inject_protocol_error: None,
        })
    }

    /// Returns a read-only snapshot of the simulated device state.
    #[must_use]
    pub const fn state(&self) -> &MockDeviceState {
        &self.state
    }

    /// Returns mutable access to the simulated state for test setup.
    pub fn state_mut(&mut self) -> &mut MockDeviceState {
        &mut self.state
    }

    /// Returns every validated request packet observed by this mock transport.
    #[must_use]
    pub fn recorded_requests(&self) -> &[HidppPacket] {
        &self.recorded_requests
    }

    /// Clears recorded request history.
    pub fn clear_recorded_requests(&mut self) {
        self.recorded_requests.clear();
    }

    /// Returns a placeholder helper matching lighting config updates if inspected.
    #[must_use]
    pub fn has_lighting_zone(&self, config: &LightingConfig) -> bool {
        self.state.lighting.contains_key(&config.zone_id)
    }

    fn feature_id_for_index(&self, idx: u8) -> Option<FeatureId> {
        if idx == 0 {
            return Some(FeatureId::ROOT);
        }
        self.state
            .features
            .get(usize::from(idx.saturating_sub(1)))
            .copied()
    }

    fn feature_index(&self, id: FeatureId) -> u8 {
        if id == FeatureId::ROOT {
            return 0;
        }
        self.state
            .features
            .iter()
            .position(|&entry| entry == id)
            .map_or(0, |pos| (pos + 1) as u8)
    }

    fn error_packet(&self, req: &HidppPacket, code: u8) -> Result<HidppPacket, DomainError> {
        // HID++ 2.0 error wire layout:
        // [report_id, device_idx, 0xFF, offending_feature_idx, (fn<<4)|sw, error_code, 0x00]
        let req_fn_sw = ((req.function_id() & 0x0F) << 4) | (req.software_id() & 0x0F);
        let offending_feature = req.feature_index();
        HidppPacket::new(
            req.report_id(),
            self.state.device_index,
            HIDPP_ERROR_INDEX,
            (offending_feature >> 4) & 0x0F,
            offending_feature & 0x0F,
            &[req_fn_sw, code, 0x00],
        )
    }

    fn handle_root(&self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let p = req.payload();
        match req.function_id() {
            0x00 => {
                let id = FeatureId(u16::from_be_bytes([p[0], p[1]]));
                let idx = self.feature_index(id);
                HidppPacket::new(
                    req.report_id(),
                    self.state.device_index,
                    0x00,
                    0x00,
                    req.software_id(),
                    &[idx, 0x00, 0x01],
                )
            }
            0x01 => HidppPacket::new(
                req.report_id(),
                self.state.device_index,
                0x00,
                0x01,
                req.software_id(),
                &[
                    self.state.protocol_version.major,
                    self.state.protocol_version.minor,
                    p[2],
                ],
            ),
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_feature_set(&self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                req.report_id(),
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.features.len() as u8],
            ),
            0x01 => {
                let table_idx = req.payload()[0];
                let Some(fid) = self.feature_id_for_index(table_idx) else {
                    return self.error_packet(req, 0x03);
                };
                let id_bytes = fid.raw().to_be_bytes();
                HidppPacket::new(
                    req.report_id(),
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[id_bytes[0], id_bytes[1], 0x00],
                )
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_device_name(&self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let name = self.state.info.name.as_bytes();
        match req.function_id() {
            0x00 => HidppPacket::new(
                req.report_id(),
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[name.len() as u8],
            ),
            0x01 => {
                let offset = usize::from(req.payload()[0]);
                let slice = if offset < name.len() {
                    let end = (offset + req.report_id().payload_len()).min(name.len());
                    &name[offset..end]
                } else {
                    &[]
                };
                HidppPacket::new(
                    req.report_id(),
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    slice,
                )
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_battery(&self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let Some(bat) = self.state.battery else {
            return self.error_packet(req, 0x09);
        };
        let state_code = match bat.charging_state {
            ChargingState::Discharging => 0,
            ChargingState::Charging => 1,
            ChargingState::AlmostFull => 2,
            ChargingState::Full => 3,
            ChargingState::SlowRecharge => 4,
            ChargingState::Error => 5,
        };
        HidppPacket::new(
            req.report_id(),
            self.state.device_index,
            req.feature_index(),
            req.function_id(),
            req.software_id(),
            &[
                bat.percentage,
                bat.next_percentage.unwrap_or(bat.percentage),
                state_code,
            ],
        )
    }

    fn handle_dpi(&mut self, id: FeatureId, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match (id, req.function_id()) {
            (FeatureId::ADJUSTABLE_DPI, 0x02) => {
                let stage = self.state.dpi_stage.unwrap_or(DpiStage {
                    index: 0,
                    x: 800,
                    y: 800,
                });
                let b = stage.x.to_be_bytes();
                HidppPacket::new(
                    ReportId::Short,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &[0, b[0], b[1]],
                )
            }
            (FeatureId::ADJUSTABLE_DPI, 0x03) => {
                let p = req.payload();
                let val = u16::from_be_bytes([p[1], p[2]]);
                self.state.dpi_stage = Some(DpiStage::symmetric(0, val)?);
                Ok(req.clone())
            }
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0x02) => {
                let stage = self.state.dpi_stage.unwrap_or(DpiStage {
                    index: 0,
                    x: 800,
                    y: 800,
                });
                let x = stage.x.to_be_bytes();
                let y = stage.y.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &[stage.index, x[0], x[1], y[0], y[1], 0x00],
                )
            }
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0x03) => {
                let p = req.payload();
                let stage = DpiStage::new(
                    p[1],
                    u16::from_be_bytes([p[2], p[3]]),
                    u16::from_be_bytes([p[4], p[5]]),
                )?;
                self.state.dpi_stage = Some(stage);
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_rate(
        &mut self,
        id: FeatureId,
        req: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        match (id, req.function_id()) {
            (FeatureId::REPORT_RATE, 0x01) => {
                let ms = match self.state.polling_rate.unwrap_or(PollingRate::Hz1000) {
                    PollingRate::Hz125 => 8,
                    PollingRate::Hz250 => 4,
                    PollingRate::Hz500 => 2,
                    _ => 1,
                };
                HidppPacket::new(
                    ReportId::Short,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[ms],
                )
            }
            (FeatureId::REPORT_RATE, 0x02) => {
                let rate = match req.payload()[0] {
                    8 => PollingRate::Hz125,
                    4 => PollingRate::Hz250,
                    2 => PollingRate::Hz500,
                    1 => PollingRate::Hz1000,
                    _ => return self.error_packet(req, 0x03),
                };
                self.state.polling_rate = Some(rate);
                Ok(req.clone())
            }
            (FeatureId::EXTENDED_REPORT_RATE, 0x01) => {
                let us = self
                    .state
                    .polling_rate
                    .unwrap_or(PollingRate::Hz1000)
                    .interval_us()
                    .to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[us[0], us[1]],
                )
            }
            (FeatureId::EXTENDED_REPORT_RATE, 0x02) => {
                let p = req.payload();
                let us = u16::from_be_bytes([p[0], p[1]]);
                let rate = match us {
                    8000 => PollingRate::Hz125,
                    4000 => PollingRate::Hz250,
                    2000 => PollingRate::Hz500,
                    1000 => PollingRate::Hz1000,
                    500 => PollingRate::Hz2000,
                    250 => PollingRate::Hz4000,
                    125 => PollingRate::Hz8000,
                    _ => return self.error_packet(req, 0x03),
                };
                self.state.polling_rate = Some(rate);
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_onboard(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x05 => {
                let slot = req.payload()[0];
                let raw = self
                    .state
                    .onboard_slots
                    .get(&slot)
                    .copied()
                    .unwrap_or([0u8; 16]);
                HidppPacket::new_exact(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x05,
                    req.software_id(),
                    &raw,
                )
            }
            0x06 => {
                let p = req.payload();
                if p.len() != 16 {
                    return Err(DomainError::InvalidPacketLength {
                        expected: 16,
                        actual: p.len(),
                    });
                }
                let mut raw = [0u8; 16];
                raw.copy_from_slice(p);
                self.state.onboard_slots.insert(raw[0], raw);
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_sidetone(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => {
                let raw = self.state.sidetone.map_or(0, SidetoneLevel::to_raw_128);
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[raw],
                )
            }
            0x01 => {
                self.state.sidetone = Some(SidetoneLevel::from_raw_128(req.payload()[0]));
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }
}

impl HidTransport for MockTransport {
    fn device_info(&self) -> &DeviceInfo {
        &self.state.info
    }

    fn device_index(&self) -> u8 {
        self.state.device_index
    }

    fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let _ = HidppPacket::from_bytes(&request.to_bytes())?;
        self.recorded_requests.push(request.clone());

        if let Some(code) = self.state.inject_protocol_error.take() {
            return self.error_packet(request, code);
        }

        let Some(feature_id) = self.feature_id_for_index(request.feature_index()) else {
            return self.error_packet(request, 0x06);
        };

        match feature_id {
            FeatureId::ROOT => self.handle_root(request),
            FeatureId::FEATURE_SET => self.handle_feature_set(request),
            FeatureId::DEVICE_NAME => self.handle_device_name(request),
            FeatureId::BATTERY_STATUS | FeatureId::UNIFIED_BATTERY => self.handle_battery(request),
            FeatureId::ADJUSTABLE_DPI | FeatureId::EXTENDED_ADJUSTABLE_DPI => {
                self.handle_dpi(feature_id, request)
            }
            FeatureId::REPORT_RATE | FeatureId::EXTENDED_REPORT_RATE => {
                self.handle_rate(feature_id, request)
            }
            FeatureId::ONBOARD_PROFILES => self.handle_onboard(request),
            FeatureId::REPROG_CONTROLS_V4 => {
                let p = request.payload();
                let cid = u16::from_be_bytes([p[0], p[1]]);
                let diverted = p[2] & 0x01 != 0;
                self.state.button_mappings.insert(
                    cid,
                    ButtonMapping::new(cid, domain::ButtonAction::Default, diverted),
                );
                Ok(request.clone())
            }
            FeatureId::COLOR_LEDS | FeatureId::RGB_EFFECTS => {
                let p = request.payload();
                self.state.lighting.insert(p[0], p.to_vec());
                Ok(request.clone())
            }
            FeatureId::SIDETONE => self.handle_sidetone(request),
            _ => self.error_packet(request, 0x09),
        }
    }
}
