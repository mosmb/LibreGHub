//! Deterministic in-memory mock HID++ 2.0 transport and priority device fixtures.

use std::collections::BTreeMap;

use domain::{
    AutoPowerOffTimeout, BatteryStatus, ButtonAction, ButtonMapping, ChargingState, DeviceInfo,
    DomainError, DpiStage, HeadsetEqConfig, HeadsetEqInfo, LightingConfig, PollingRate, RgbColor,
    SidetoneLevel, SmartShiftConfig, SmartShiftMode,
};

use crate::codec::auto_power_off::MIN_AUTO_POWER_OFF_VERSION;
use crate::codec::device_info::{TRANSPORT_BLE, TRANSPORT_EQUAD, TRANSPORT_USB};
use crate::codec::device_name::HidppDeviceType;
use crate::codec::equalizer::{EqCapabilities, EqGainLocation, EqGainPersistence};
use crate::codec::gkey::MkeyBank;
use crate::codec::lighting::{
    LightingEffectInfo, LightingZoneInfo, EFFECT_ID_BREATHING, EFFECT_ID_CYCLE, EFFECT_ID_FIXED,
    EFFECT_ID_OFF, EFFECT_ID_RIPPLE, EFFECT_ID_STARLIGHT, EFFECT_ID_WAVE,
};
use crate::codec::onboard_profiles::{
    update_sector_crc, OnboardMode, OnboardProfilesDescription, PROFILE_FORMAT_G900,
    PROFILE_FORMAT_G915,
};
use crate::codec::polling_rate::{rate_from_index_8061, rate_to_index_8061};
use crate::codec::smart_shift::{wheel_mode_from_wire, wheel_mode_to_wire};
use crate::packet::HIDPP_ERROR_INDEX;
use crate::{DeviceCatalog, FeatureId, HidTransport, HidppPacket, ProtocolVersion, ReportId};

/// Pending `0x8100` sector write transaction buffered inside [`MockTransport`].
#[derive(Debug, Clone, Default)]
pub struct MockOnboardWriteTx {
    /// Target sector index.
    pub sector: u16,
    /// Starting byte offset.
    pub offset: u16,
    /// Expected byte count.
    pub count: u16,
    /// Accumulated payload bytes received across `memoryWrite` packets.
    pub buffer: Vec<u8>,
}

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
    /// Optional per-feature version overrides returned by `IFeatureSet::getFeatureId` (default `1`).
    pub feature_versions: BTreeMap<FeatureId, u8>,
    /// Battery readout (used by `0x1000` / `0x1004`).
    pub battery: Option<BatteryStatus>,
    /// Raw battery voltage in millivolts (used by `0x1001` / `0x1F20`).
    pub battery_voltage_mv: Option<u16>,
    /// Raw battery flags byte (used by `0x1001` / `0x1F20`).
    pub battery_flags: u8,
    /// HID++ `0x0005` fn `2` device type byte.
    pub device_type_byte: u8,
    /// `0x0003` transport bitmask.
    pub hw_transport_flags: u16,
    /// `0x0003` 6-byte non-PII hardware model ID.
    pub hw_model_id: [u8; 6],
    /// `0x0003` extended model ID byte.
    pub hw_extended_model_id: u8,
    /// `0x0003` simulated per-device `unitId` (must NEVER be exposed by codecs).
    pub hw_unit_id: [u8; 4],
    /// Active DPI stage.
    pub dpi_stage: Option<DpiStage>,
    /// Active `0x2202` lift-off distance byte (`1` Low, `2` Medium, `3` High).
    pub dpi_lod: u8,
    /// Whether `0x2202` advertises independent X/Y DPI.
    pub dpi_independent_y: bool,
    /// Whether `0x2202` advertises lift-off distance control.
    pub dpi_supports_lod: bool,
    /// Active polling rate.
    pub polling_rate: Option<PollingRate>,
    /// `0x8060` supported interval bitmask (`bit n` = `n+1` ms).
    pub supported_rate_mask_8060: u8,
    /// `0x8061` supported rate index bitmask (`bit idx` = index `0..=6`).
    pub supported_rate_mask_8061: u16,
    /// Legacy 16-byte slot map retained for fixture inspection compatibility.
    pub onboard_slots: BTreeMap<u8, [u8; 16]>,
    /// `0x8100` hardware description.
    pub onboard_desc: Option<OnboardProfilesDescription>,
    /// `0x8100` active mode (`Onboard` or `Host`).
    pub onboard_mode: OnboardMode,
    /// `0x8100` active profile sector number.
    pub current_profile_sector: u16,
    /// `0x8100` active DPI stage index.
    pub current_dpi_index: u8,
    /// `0x8100` full flash sectors keyed by sector number.
    pub onboard_sectors: BTreeMap<u16, Vec<u8>>,
    /// Active `0x8100` write transaction between fn `6` and fn `8`.
    pub pending_onboard_write: Option<MockOnboardWriteTx>,
    /// Last applied button mappings keyed by control ID.
    pub button_mappings: BTreeMap<u16, ButtonMapping>,
    /// Advertised lighting zones/clusters for `0x8070` / `0x8071`.
    pub lighting_zones: Vec<LightingZoneInfo>,
    /// Last applied lighting config payload keyed by zone/cluster ID.
    pub lighting: BTreeMap<u8, Vec<u8>>,
    /// Whether software lighting control was acquired via `0x8070` fn `8` or `0x8071` fn `5`.
    pub lighting_sw_control: bool,
    /// Staged `0x8081` per-key LED colors awaiting fn `0x07` commit.
    pub per_key_staging: BTreeMap<u8, RgbColor>,
    /// Committed `0x8081` per-key LED colors flushed by fn `0x07`.
    pub per_key_leds: BTreeMap<u8, RgbColor>,
    /// Number of `0x8081` fn `0x07` commit packets observed.
    pub per_key_commits: usize,
    /// Headset sidetone level (`0..=100`).
    pub sidetone: Option<SidetoneLevel>,
    /// Headset hardware equalizer saved EEPROM state (`0x8310`).
    pub headset_eq: Option<HeadsetEqConfig>,
    /// Headset hardware equalizer active volatile RAM gains (`0x8310`).
    pub headset_eq_ram: Option<Vec<i8>>,
    /// Raw capability flags byte reported in `0x8310` fn `0x00` `p[2]`.
    pub headset_eq_capabilities: u8,
    /// `0x8310` fn `0x02` locations rejected with HID++ error `0x02`.
    pub headset_eq_rejected_locations: Vec<EqGainLocation>,
    /// `0x8310` fn `0x03` persistence modes rejected with HID++ error `0x02`.
    pub headset_eq_rejected_persistences: Vec<EqGainPersistence>,
    /// Headset auto-power-off timeout (`0x1F20` v2+).
    pub auto_power_off: Option<AutoPowerOffTimeout>,
    /// Supported `0x4521` Game Mode disable mask.
    pub disable_keys_mask_caps: u8,
    /// Active `0x4521` disabled key mask.
    pub disable_keys_mask: u8,
    /// Maximum simultaneously disabled usages reported by `0x4522` fn `0x00`.
    pub disable_keys_max_usages: u8,
    /// Currently disabled 8-bit HID usages tracked by `0x4522`.
    pub disabled_key_usages: Vec<u8>,
    /// Active Fn inversion state (`0x40A0`, `0x40A2`, `0x40A3`).
    pub fn_inversion: bool,
    /// Default Fn inversion state (`0x40A3`).
    pub fn_inversion_default: bool,
    /// Capability flags byte (`0x40A3`).
    pub fn_inversion_caps: u8,
    /// Host index echoed by `0x40A3` when queried with `0xFF`.
    pub fn_inversion_host_index: u8,
    /// Optical sensor angle-snapping toggle (`0x2230`).
    pub angle_snapping: bool,
    /// Scroll wheel SmartShift configuration (`0x2110`/`0x2111`).
    pub smart_shift: SmartShiftConfig,
    /// Enhanced SmartShift torque value (`0x2111`).
    pub smart_shift_torque: u8,
    /// Programmable G-key count (`0x8010`).
    pub gkey_count: u8,
    /// Whether G-key software reporting mode is enabled (`0x8010` fn `2`).
    pub gkey_software_mode: bool,
    /// M-key macro bank count (`0x8020`).
    pub mkey_count: u8,
    /// Active M-key LED bitmask (`0x8020` fn `2`).
    pub mkey_led_mask: u8,
    /// Read-only `0x8090` ModeStatus flags.
    pub mode_status_flags: u16,
    /// Optional forced raw response error code.
    pub inject_protocol_error: Option<u8>,
}

/// Deterministic mock HID++ 2.0 transport for unit and integration tests.
#[derive(Debug, Clone)]
pub struct MockTransport {
    state: Box<MockDeviceState>,
    recorded_requests: Vec<HidppPacket>,
}

fn build_mouse_profile_sector(
    sector_size: usize,
    report_rate_ms: u8,
    active_dpi_idx: u8,
    dpi_stages: &[u16],
) -> Vec<u8> {
    let mut sector = vec![0xAAu8; sector_size];
    sector[0] = report_rate_ms;
    sector[1] = active_dpi_idx;
    sector[2] = 0x00;
    for i in 0..5 {
        let base = 3 + i * 2;
        let val = dpi_stages.get(i).copied().unwrap_or(0);
        let le = val.to_le_bytes();
        sector[base] = le[0];
        sector[base + 1] = le[1];
    }
    let _ = update_sector_crc(&mut sector);
    sector
}

fn standard_rgb_zones() -> Vec<LightingZoneInfo> {
    let effects = vec![
        LightingEffectInfo {
            index: 0,
            effect_id: EFFECT_ID_OFF,
        },
        LightingEffectInfo {
            index: 1,
            effect_id: EFFECT_ID_FIXED,
        },
        LightingEffectInfo {
            index: 2,
            effect_id: EFFECT_ID_CYCLE,
        },
        LightingEffectInfo {
            index: 3,
            effect_id: EFFECT_ID_BREATHING,
        },
        LightingEffectInfo {
            index: 4,
            effect_id: EFFECT_ID_WAVE,
        },
        LightingEffectInfo {
            index: 5,
            effect_id: EFFECT_ID_STARLIGHT,
        },
        LightingEffectInfo {
            index: 6,
            effect_id: EFFECT_ID_RIPPLE,
        },
    ];
    vec![
        LightingZoneInfo {
            zone_id: 0,
            location: 0x0001,
            effects: effects.clone(),
        },
        LightingZoneInfo {
            zone_id: 1,
            location: 0x0002,
            effects,
        },
    ]
}

impl MockTransport {
    /// Creates a mock transport from an explicit device state.
    #[must_use]
    pub fn new(state: MockDeviceState) -> Self {
        Self {
            state: Box::new(state),
            recorded_requests: Vec::new(),
        }
    }

    /// Returns a pre-configured mock **Logitech G PRO X LIGHTSPEED** mouse.
    ///
    /// Feature indices `1..=3` are intentionally `IFeatureSet`, `DeviceName`, and
    /// `BatteryVoltage` (`0x1001`) so read-only probe tests stay within index `<= 3`.
    #[must_use]
    pub fn g_pro_x_lightspeed() -> Self {
        let mut onboard_sectors = BTreeMap::new();
        let sector1 = build_mouse_profile_sector(256, 1, 0, &[800, 1600, 3200, 0, 0]);
        let sector2 = build_mouse_profile_sector(256, 2, 0, &[400, 800, 1200, 0, 0]);
        let mut macro_sector = vec![0xFFu8; 256];
        let _ = update_sector_crc(&mut macro_sector);
        onboard_sectors.insert(1, sector1);
        onboard_sectors.insert(2, sector2);
        onboard_sectors.insert(6, macro_sector);

        let onboard_desc = OnboardProfilesDescription {
            memory_model_id: 1,
            profile_format_id: PROFILE_FORMAT_G900,
            macro_format_id: 1,
            profile_count: 5,
            profile_count_oob: 1,
            button_count: 5,
            sector_count: 8,
            sector_size: 256,
            mechanical_layout: 0,
            various_info: 0,
        };

        Self::new(MockDeviceState {
            info: DeviceCatalog::g_pro_x_lightspeed(),
            device_index: 0x01,
            protocol_version: ProtocolVersion::new(4, 5),
            features: vec![
                FeatureId::FEATURE_SET,
                FeatureId::DEVICE_NAME,
                FeatureId::BATTERY_VOLTAGE,
                FeatureId::DEVICE_FW_VERSION,
                FeatureId::ADJUSTABLE_DPI,
                FeatureId::EXTENDED_ADJUSTABLE_DPI,
                FeatureId::REPORT_RATE,
                FeatureId::EXTENDED_REPORT_RATE,
                FeatureId::REPROG_CONTROLS_V4,
                FeatureId::ONBOARD_PROFILES,
                FeatureId::ANGLE_SNAPPING,
                FeatureId::SMART_SHIFT_ENHANCED,
                FeatureId::MODE_STATUS,
            ],
            feature_versions: BTreeMap::new(),
            battery: Some(BatteryStatus {
                percentage: 87,
                next_percentage: None,
                charging_state: ChargingState::Discharging,
            }),
            battery_voltage_mv: Some(4043),
            battery_flags: 0x00,
            device_type_byte: HidppDeviceType::Mouse.as_byte(),
            hw_transport_flags: TRANSPORT_USB | TRANSPORT_EQUAD,
            hw_model_id: [0x40, 0x93, 0x00, 0x00, 0x00, 0x00],
            hw_extended_model_id: 0,
            hw_unit_id: [0xDE, 0xAD, 0xBE, 0xEF],
            dpi_stage: Some(DpiStage {
                index: 0,
                x: 800,
                y: 800,
            }),
            dpi_lod: 2,
            dpi_independent_y: true,
            dpi_supports_lod: true,
            polling_rate: Some(PollingRate::Hz1000),
            supported_rate_mask_8060: 0b1000_1011,
            supported_rate_mask_8061: 0x007F,
            onboard_slots: BTreeMap::new(),
            onboard_desc: Some(onboard_desc),
            onboard_mode: OnboardMode::Onboard,
            current_profile_sector: 1,
            current_dpi_index: 0,
            onboard_sectors,
            pending_onboard_write: None,
            button_mappings: BTreeMap::new(),
            lighting_zones: Vec::new(),
            lighting: BTreeMap::new(),
            lighting_sw_control: false,
            per_key_staging: BTreeMap::new(),
            per_key_leds: BTreeMap::new(),
            per_key_commits: 0,
            sidetone: None,
            headset_eq: None,
            headset_eq_ram: None,
            headset_eq_capabilities: 0x00,
            headset_eq_rejected_locations: Vec::new(),
            headset_eq_rejected_persistences: Vec::new(),
            auto_power_off: None,
            disable_keys_mask_caps: 0x1F,
            disable_keys_mask: 0,
            disable_keys_max_usages: 0,
            disabled_key_usages: Vec::new(),
            fn_inversion: false,
            fn_inversion_default: false,
            fn_inversion_caps: 0,
            fn_inversion_host_index: 0,
            angle_snapping: false,
            smart_shift: SmartShiftConfig {
                mode: SmartShiftMode::Ratchet,
                auto_disengage_threshold: 10,
            },
            smart_shift_torque: 128,
            gkey_count: 0,
            gkey_software_mode: false,
            mkey_count: 0,
            mkey_led_mask: 0,
            mode_status_flags: 0x0001,
            inject_protocol_error: None,
        })
    }

    /// Returns a pre-configured mock **Logitech G PRO X SUPERLIGHT 2** mouse (`0x2202` X/Y + LOD).
    #[must_use]
    pub fn g_pro_x_superlight_2() -> Self {
        let mut mock = Self::g_pro_x_lightspeed();
        mock.state.info = DeviceCatalog::g_pro_x_superlight_2();
        mock.state.hw_model_id = [0x40, 0xA9, 0x00, 0x00, 0x00, 0x00];
        mock.state.dpi_stage = Some(DpiStage {
            index: 0,
            x: 1600,
            y: 1200,
        });
        mock.state.dpi_lod = 2;
        mock.state.dpi_independent_y = true;
        mock.state.dpi_supports_lod = true;
        mock
    }

    /// Returns a pre-configured mock **Logitech G915 X LIGHTSPEED TKL** keyboard.
    #[must_use]
    pub fn g915_x_lightspeed_tkl() -> Self {
        let mut onboard_sectors = BTreeMap::new();
        let mut sector1 = vec![0x55u8; 256];
        let _ = update_sector_crc(&mut sector1);
        let mut macro_sector = vec![0xFFu8; 256];
        let _ = update_sector_crc(&mut macro_sector);
        onboard_sectors.insert(1, sector1);
        onboard_sectors.insert(4, macro_sector);

        let onboard_desc = OnboardProfilesDescription {
            memory_model_id: 1,
            profile_format_id: PROFILE_FORMAT_G915,
            macro_format_id: 1,
            profile_count: 3,
            profile_count_oob: 1,
            button_count: 0,
            sector_count: 6,
            sector_size: 256,
            mechanical_layout: 1,
            various_info: 0,
        };

        Self::new(MockDeviceState {
            info: DeviceCatalog::g915_x_lightspeed_tkl(),
            device_index: 0x02,
            protocol_version: ProtocolVersion::new(4, 5),
            features: vec![
                FeatureId::FEATURE_SET,
                FeatureId::DEVICE_NAME,
                FeatureId::UNIFIED_BATTERY,
                FeatureId::DEVICE_FW_VERSION,
                FeatureId::REPROG_CONTROLS_V4,
                FeatureId::RGB_EFFECTS,
                FeatureId::ONBOARD_PROFILES,
                FeatureId::PER_KEY_LIGHTING,
                FeatureId::DISABLE_KEYS_BY_USAGE,
                FeatureId::FN_INVERSION_MULTI_HOST,
                FeatureId::GKEY,
                FeatureId::MKEYS,
                FeatureId::MODE_STATUS,
            ],
            feature_versions: BTreeMap::new(),
            battery: Some(BatteryStatus {
                percentage: 62,
                next_percentage: None,
                charging_state: ChargingState::Discharging,
            }),
            battery_voltage_mv: None,
            battery_flags: 0,
            device_type_byte: HidppDeviceType::Keyboard.as_byte(),
            hw_transport_flags: TRANSPORT_USB | TRANSPORT_EQUAD | TRANSPORT_BLE,
            hw_model_id: [0x40, 0xB6, 0x00, 0x00, 0x00, 0x00],
            hw_extended_model_id: 0,
            hw_unit_id: [0xCA, 0xFE, 0xBA, 0xBE],
            dpi_stage: None,
            dpi_lod: 0,
            dpi_independent_y: false,
            dpi_supports_lod: false,
            polling_rate: None,
            supported_rate_mask_8060: 0,
            supported_rate_mask_8061: 0,
            onboard_slots: BTreeMap::new(),
            onboard_desc: Some(onboard_desc),
            onboard_mode: OnboardMode::Onboard,
            current_profile_sector: 1,
            current_dpi_index: 0,
            onboard_sectors,
            pending_onboard_write: None,
            button_mappings: BTreeMap::new(),
            lighting_zones: standard_rgb_zones(),
            lighting: BTreeMap::new(),
            lighting_sw_control: false,
            per_key_staging: BTreeMap::new(),
            per_key_leds: BTreeMap::new(),
            per_key_commits: 0,
            sidetone: None,
            headset_eq: None,
            headset_eq_ram: None,
            headset_eq_capabilities: 0x00,
            headset_eq_rejected_locations: Vec::new(),
            headset_eq_rejected_persistences: Vec::new(),
            auto_power_off: None,
            disable_keys_mask_caps: 0x1F,
            disable_keys_mask: 0,
            disable_keys_max_usages: 32,
            disabled_key_usages: Vec::new(),
            fn_inversion: false,
            fn_inversion_default: false,
            fn_inversion_caps: 0x01,
            fn_inversion_host_index: 0,
            angle_snapping: false,
            smart_shift: SmartShiftConfig::default(),
            smart_shift_torque: 0,
            gkey_count: 5,
            gkey_software_mode: false,
            mkey_count: 3,
            mkey_led_mask: MkeyBank::M1.to_led_mask(),
            mode_status_flags: 0x0001,
            inject_protocol_error: None,
        })
    }

    /// Returns a pre-configured mock **Logitech G PRO X** headset.
    #[must_use]
    pub fn g_pro_x_headset() -> Self {
        let mut feature_versions = BTreeMap::new();
        feature_versions.insert(FeatureId::ADC_MEASUREMENT, MIN_AUTO_POWER_OFF_VERSION);
        let eq_info = HeadsetEqInfo::new(5, -12, 12, vec![64, 250, 1000, 4000, 16000])
            .expect("valid default 5-band headset EQ descriptor");

        Self::new(MockDeviceState {
            info: DeviceCatalog::g_pro_x_headset(),
            device_index: 0xFF,
            protocol_version: ProtocolVersion::new(4, 2),
            features: vec![
                FeatureId::FEATURE_SET,
                FeatureId::DEVICE_NAME,
                FeatureId::ADC_MEASUREMENT,
                FeatureId::DEVICE_FW_VERSION,
                FeatureId::SIDETONE,
                FeatureId::EQUALIZER,
            ],
            feature_versions,
            battery: Some(BatteryStatus {
                percentage: 100,
                next_percentage: None,
                charging_state: ChargingState::Full,
            }),
            battery_voltage_mv: Some(4030),
            battery_flags: 0x07,
            device_type_byte: HidppDeviceType::Headset.as_byte(),
            hw_transport_flags: TRANSPORT_USB | TRANSPORT_EQUAD,
            hw_model_id: [0x0A, 0xAA, 0x00, 0x00, 0x00, 0x00],
            hw_extended_model_id: 0,
            hw_unit_id: [0x11, 0x22, 0x33, 0x44],
            dpi_stage: None,
            dpi_lod: 0,
            dpi_independent_y: false,
            dpi_supports_lod: false,
            polling_rate: None,
            supported_rate_mask_8060: 0,
            supported_rate_mask_8061: 0,
            onboard_slots: BTreeMap::new(),
            onboard_desc: None,
            onboard_mode: OnboardMode::Host,
            current_profile_sector: 0,
            current_dpi_index: 0,
            onboard_sectors: BTreeMap::new(),
            pending_onboard_write: None,
            button_mappings: BTreeMap::new(),
            lighting_zones: Vec::new(),
            lighting: BTreeMap::new(),
            lighting_sw_control: false,
            per_key_staging: BTreeMap::new(),
            per_key_leds: BTreeMap::new(),
            per_key_commits: 0,
            sidetone: SidetoneLevel::new(40).ok(),
            headset_eq: Some(HeadsetEqConfig::flat(eq_info)),
            headset_eq_ram: Some(vec![0; 5]),
            headset_eq_capabilities: EqCapabilities::STORED_AS_GAINS,
            headset_eq_rejected_locations: Vec::new(),
            headset_eq_rejected_persistences: Vec::new(),
            auto_power_off: Some(AutoPowerOffTimeout::new(15)),
            disable_keys_mask_caps: 0,
            disable_keys_mask: 0,
            disable_keys_max_usages: 0,
            disabled_key_usages: Vec::new(),
            fn_inversion: false,
            fn_inversion_default: false,
            fn_inversion_caps: 0,
            fn_inversion_host_index: 0,
            angle_snapping: false,
            smart_shift: SmartShiftConfig::default(),
            smart_shift_torque: 0,
            gkey_count: 0,
            gkey_software_mode: false,
            mkey_count: 0,
            mkey_led_mask: 0,
            mode_status_flags: 0x0000,
            inject_protocol_error: None,
        })
    }

    /// Returns a read-only snapshot of the simulated device state.
    #[must_use]
    pub fn state(&self) -> &MockDeviceState {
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

    /// Returns `true` when lighting data has been applied for the given config's zone.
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
                let mut resp_payload = vec![id_bytes[0], id_bytes[1], 0x00];
                if req.report_id() != ReportId::Short {
                    let version = self
                        .state
                        .feature_versions
                        .get(&fid)
                        .copied()
                        .unwrap_or(0x01);
                    resp_payload.push(version);
                }
                HidppPacket::new(
                    req.report_id(),
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &resp_payload,
                )
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_device_fw_version(&self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        if req.function_id() != 0x00 {
            return self.error_packet(req, 0x07);
        }
        let tf = self.state.hw_transport_flags.to_be_bytes();
        let mut p = [0u8; 14];
        p[0] = 2;
        p[1..5].copy_from_slice(&self.state.hw_unit_id);
        p[5] = tf[0];
        p[6] = tf[1];
        p[7..13].copy_from_slice(&self.state.hw_model_id);
        p[13] = self.state.hw_extended_model_id;
        HidppPacket::new(
            ReportId::Long,
            self.state.device_index,
            req.feature_index(),
            0x00,
            req.software_id(),
            &p,
        )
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
            0x02 => HidppPacket::new(
                req.report_id(),
                self.state.device_index,
                req.feature_index(),
                0x02,
                req.software_id(),
                &[self.state.device_type_byte],
            ),
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_battery(&self, id: FeatureId, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match id {
            FeatureId::BATTERY_STATUS => {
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
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[
                        bat.percentage,
                        bat.next_percentage.unwrap_or(bat.percentage),
                        state_code,
                    ],
                )
            }
            FeatureId::UNIFIED_BATTERY => {
                let Some(bat) = self.state.battery else {
                    return self.error_packet(req, 0x09);
                };
                let state_code = match bat.charging_state {
                    ChargingState::Discharging => 0,
                    ChargingState::Charging => 1,
                    ChargingState::SlowRecharge => 2,
                    ChargingState::Full | ChargingState::AlmostFull => 3,
                    ChargingState::Error => 4,
                };
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[bat.percentage, 0x04, state_code],
                )
            }
            FeatureId::BATTERY_VOLTAGE | FeatureId::ADC_MEASUREMENT => {
                let Some(mv) = self.state.battery_voltage_mv else {
                    return self.error_packet(req, 0x09);
                };
                let b = mv.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[b[0], b[1], self.state.battery_flags],
                )
            }
            _ => self.error_packet(req, 0x09),
        }
    }

    fn handle_dpi(&mut self, id: FeatureId, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match (id, req.function_id()) {
            (FeatureId::ADJUSTABLE_DPI, 0x00) => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[1],
            ),
            (FeatureId::ADJUSTABLE_DPI, 0x01) => {
                // 100..=25600 in steps of 50 (0xE000 | 50 = 0xE032)
                let min = 100u16.to_be_bytes();
                let step = (0xE000u16 | 50).to_be_bytes();
                let max = 25_600u16.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[0, min[0], min[1], step[0], step[1], max[0], max[1], 0, 0],
                )
            }
            (FeatureId::ADJUSTABLE_DPI, 0x02) => {
                let stage = self.state.dpi_stage.unwrap_or(DpiStage {
                    index: 0,
                    x: 800,
                    y: 800,
                });
                let b = stage.x.to_be_bytes();
                let def = 800u16.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &[0, b[0], b[1], def[0], def[1]],
                )
            }
            (FeatureId::ADJUSTABLE_DPI, 0x03) => {
                let p = req.payload();
                let val = u16::from_be_bytes([p[1], p[2]]);
                self.state.dpi_stage = Some(DpiStage::symmetric(0, val)?);
                Ok(req.clone())
            }
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0x01) => {
                let mut flags = 0u8;
                if self.state.dpi_independent_y {
                    flags |= 0x01;
                }
                if self.state.dpi_supports_lod {
                    flags |= 0x02;
                }
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[0, 0, flags],
                )
            }
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0x05) => {
                let stage = self.state.dpi_stage.unwrap_or(DpiStage {
                    index: 0,
                    x: 800,
                    y: 800,
                });
                let x = stage.x.to_be_bytes();
                let y = stage.y.to_be_bytes();
                let def = 800u16.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x05,
                    req.software_id(),
                    &[
                        0,
                        x[0],
                        x[1],
                        def[0],
                        def[1],
                        y[0],
                        y[1],
                        def[0],
                        def[1],
                        self.state.dpi_lod,
                        2,
                    ],
                )
            }
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0x06) => {
                let p = req.payload();
                let x = u16::from_be_bytes([p[1], p[2]]);
                let y = u16::from_be_bytes([p[3], p[4]]);
                let lod = p[5];
                if self.state.dpi_supports_lod && lod == 0 {
                    return self.error_packet(req, 0x02);
                }
                if !self.state.dpi_independent_y && y != 0 {
                    return self.error_packet(req, 0x02);
                }
                let stored_y = if self.state.dpi_independent_y { y } else { x };
                self.state.dpi_stage = Some(DpiStage::new(0, x, stored_y)?);
                if self.state.dpi_supports_lod {
                    self.state.dpi_lod = lod;
                }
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
            (FeatureId::REPORT_RATE, 0x00) => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.supported_rate_mask_8060],
            ),
            (FeatureId::REPORT_RATE, 0x01) => {
                let ms = match self.state.polling_rate.unwrap_or(PollingRate::Hz1000) {
                    PollingRate::Hz125 => 8,
                    PollingRate::Hz250 => 4,
                    PollingRate::Hz500 => 2,
                    _ => 1,
                };
                HidppPacket::new(
                    ReportId::Long,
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
                let m = self.state.supported_rate_mask_8061.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[m[0], m[1]],
                )
            }
            (FeatureId::EXTENDED_REPORT_RATE, 0x02) => {
                let idx =
                    rate_to_index_8061(self.state.polling_rate.unwrap_or(PollingRate::Hz1000));
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &[idx],
                )
            }
            (FeatureId::EXTENDED_REPORT_RATE, 0x03) => {
                let idx = req.payload()[0];
                let Ok(rate) = rate_from_index_8061(idx) else {
                    return self.error_packet(req, 0x02);
                };
                if (self.state.supported_rate_mask_8061 & (1u16 << idx)) == 0 {
                    return self.error_packet(req, 0x02);
                }
                self.state.polling_rate = Some(rate);
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_onboard(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let p = req.payload();
        match req.function_id() {
            0x00 => {
                let Some(desc) = self.state.onboard_desc else {
                    return self.error_packet(req, 0x09);
                };
                let ss = desc.sector_size.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[
                        desc.memory_model_id,
                        desc.profile_format_id,
                        desc.macro_format_id,
                        desc.profile_count,
                        desc.profile_count_oob,
                        desc.button_count,
                        desc.sector_count,
                        ss[0],
                        ss[1],
                        desc.mechanical_layout,
                        desc.various_info,
                    ],
                )
            }
            0x01 => {
                let Ok(mode) = OnboardMode::from_byte(p[0]) else {
                    return self.error_packet(req, 0x02);
                };
                self.state.onboard_mode = mode;
                Ok(req.clone())
            }
            0x02 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x02,
                req.software_id(),
                &[self.state.onboard_mode as u8],
            ),
            0x03 => {
                self.state.current_profile_sector = u16::from_be_bytes([p[0], p[1]]);
                Ok(req.clone())
            }
            0x04 => {
                let s = self.state.current_profile_sector.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x04,
                    req.software_id(),
                    &[s[0], s[1]],
                )
            }
            0x05 => {
                let sector = u16::from_be_bytes([p[0], p[1]]);
                let offset = usize::from(u16::from_be_bytes([p[2], p[3]]));
                let Some(data) = self.state.onboard_sectors.get(&sector) else {
                    return self.error_packet(req, 0x03);
                };
                if offset + 16 > data.len() {
                    return self.error_packet(req, 0x03);
                }
                let mut chunk = [0u8; 16];
                chunk.copy_from_slice(&data[offset..offset + 16]);
                HidppPacket::new_exact(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x05,
                    req.software_id(),
                    &chunk,
                )
            }
            0x06 => {
                let sector = u16::from_be_bytes([p[0], p[1]]);
                let offset = u16::from_be_bytes([p[2], p[3]]);
                let count = u16::from_be_bytes([p[4], p[5]]);
                self.state.pending_onboard_write = Some(MockOnboardWriteTx {
                    sector,
                    offset,
                    count,
                    buffer: Vec::with_capacity(usize::from(count)),
                });
                Ok(req.clone())
            }
            0x07 => {
                let Some(tx) = self.state.pending_onboard_write.as_mut() else {
                    return self.error_packet(req, 0x02);
                };
                tx.buffer.extend_from_slice(p);
                Ok(req.clone())
            }
            0x08 => {
                let Some(tx) = self.state.pending_onboard_write.take() else {
                    return self.error_packet(req, 0x02);
                };
                let sector_len = self
                    .state
                    .onboard_desc
                    .map_or(256, |d| usize::from(d.sector_size));
                let entry = self
                    .state
                    .onboard_sectors
                    .entry(tx.sector)
                    .or_insert_with(|| vec![0u8; sector_len]);
                let start = usize::from(tx.offset);
                let write_len = usize::from(tx.count).min(tx.buffer.len());
                if start + write_len > entry.len() {
                    return self.error_packet(req, 0x03);
                }
                entry[start..start + write_len].copy_from_slice(&tx.buffer[..write_len]);
                Ok(req.clone())
            }
            0x0B => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x0B,
                req.software_id(),
                &[self.state.current_dpi_index],
            ),
            0x0C => {
                self.state.current_dpi_index = p[0];
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_rgb_effects(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let p = req.payload();
        match req.function_id() {
            0x00 => {
                if p[2] != 0x00 {
                    return self.error_packet(req, 0x02);
                }
                if p[0] == 0xFF && p[1] == 0xFF {
                    HidppPacket::new(
                        ReportId::Long,
                        self.state.device_index,
                        req.feature_index(),
                        0x00,
                        req.software_id(),
                        &[0xFF, 0xFF, self.state.lighting_zones.len() as u8],
                    )
                } else if p[1] == 0xFF {
                    let cluster_id = p[0];
                    let Some(zone) = self
                        .state
                        .lighting_zones
                        .iter()
                        .find(|z| z.zone_id == cluster_id)
                    else {
                        return self.error_packet(req, 0x03);
                    };
                    let loc = zone.location.to_be_bytes();
                    HidppPacket::new(
                        ReportId::Long,
                        self.state.device_index,
                        req.feature_index(),
                        0x00,
                        req.software_id(),
                        &[
                            cluster_id,
                            0xFF,
                            loc[0],
                            loc[1],
                            zone.effects.len() as u8,
                            0x03,
                        ],
                    )
                } else {
                    let cluster_id = p[0];
                    let eff_idx = p[1];
                    let Some(zone) = self
                        .state
                        .lighting_zones
                        .iter()
                        .find(|z| z.zone_id == cluster_id)
                    else {
                        return self.error_packet(req, 0x03);
                    };
                    let Some(eff) = zone.effects.get(usize::from(eff_idx)) else {
                        return self.error_packet(req, 0x03);
                    };
                    let eid = eff.effect_id.to_be_bytes();
                    HidppPacket::new(
                        ReportId::Long,
                        self.state.device_index,
                        req.feature_index(),
                        0x00,
                        req.software_id(),
                        &[cluster_id, eff_idx, eid[0], eid[1]],
                    )
                }
            }
            0x01 => {
                self.state.lighting.insert(p[0], p.to_vec());
                Ok(req.clone())
            }
            0x02 => {
                let cluster_id = p[0];
                let Some(saved) = self.state.lighting.get(&cluster_id) else {
                    return HidppPacket::new(
                        ReportId::Long,
                        self.state.device_index,
                        req.feature_index(),
                        0x02,
                        req.software_id(),
                        &[cluster_id, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    );
                };
                let mut out = [0u8; 12];
                let take_len = saved.len().min(12);
                out[..take_len].copy_from_slice(&saved[..take_len]);
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &out,
                )
            }
            0x05 => {
                if p[1] != 0x03 || p[2] != 0x05 {
                    return self.error_packet(req, 0x02);
                }
                self.state.lighting_sw_control = p[0] != 0;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_color_leds(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let p = req.payload();
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.lighting_zones.len() as u8],
            ),
            0x01 => {
                let zone_idx = usize::from(p[0]);
                let Some(zone) = self.state.lighting_zones.get(zone_idx) else {
                    return self.error_packet(req, 0x03);
                };
                let loc = zone.location.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[zone.zone_id, loc[0], loc[1], zone.effects.len() as u8],
                )
            }
            0x02 => {
                let zone_id = p[0];
                let eff_idx = p[1];
                let Some(zone) = self
                    .state
                    .lighting_zones
                    .iter()
                    .find(|z| z.zone_id == zone_id)
                else {
                    return self.error_packet(req, 0x03);
                };
                let Some(eff) = zone.effects.get(usize::from(eff_idx)) else {
                    return self.error_packet(req, 0x03);
                };
                let eid = eff.effect_id.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &[zone_id, eff_idx, eid[0], eid[1]],
                )
            }
            0x03 => {
                self.state.lighting.insert(p[0], p.to_vec());
                Ok(req.clone())
            }
            0x08 => {
                self.state.lighting_sw_control = p[0] != 0;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_per_key_lighting(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        if req.report_id() != ReportId::Long {
            return self.error_packet(req, 0x02);
        }
        let p = req.payload();
        match req.function_id() {
            0x01 => {
                let mut updates = Vec::with_capacity(4);
                for slot in 0..4 {
                    let base = slot * 4;
                    let key_code = p[base];
                    if key_code == 0xFF {
                        break;
                    }
                    if key_code == 0x00 {
                        return self.error_packet(req, 0x02);
                    }
                    updates.push((
                        key_code,
                        RgbColor::new(p[base + 1], p[base + 2], p[base + 3]),
                    ));
                }
                if updates.is_empty() {
                    return self.error_packet(req, 0x02);
                }
                for (key_code, color) in updates {
                    self.state.per_key_staging.insert(key_code, color);
                }
                Ok(req.clone())
            }
            0x06 => {
                let color = RgbColor::new(p[0], p[1], p[2]);
                let mut keys = Vec::with_capacity(13);
                for &key_code in &p[3..16] {
                    if key_code == 0xFF {
                        break;
                    }
                    if key_code == 0x00 {
                        return self.error_packet(req, 0x02);
                    }
                    keys.push(key_code);
                }
                if keys.is_empty() {
                    return self.error_packet(req, 0x02);
                }
                for key_code in keys {
                    self.state.per_key_staging.insert(key_code, color);
                }
                Ok(req.clone())
            }
            0x07 => {
                let pending = std::mem::take(&mut self.state.per_key_staging);
                self.state.per_key_leds.extend(pending);
                self.state.per_key_commits += 1;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_adc_measurement(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let version = self
            .state
            .feature_versions
            .get(&FeatureId::ADC_MEASUREMENT)
            .copied()
            .unwrap_or(0x01);
        match req.function_id() {
            0x00 => self.handle_battery(FeatureId::ADC_MEASUREMENT, req),
            0x01 if version >= MIN_AUTO_POWER_OFF_VERSION => {
                let mins = self
                    .state
                    .auto_power_off
                    .map_or(AutoPowerOffTimeout::NEVER, AutoPowerOffTimeout::as_minutes);
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &[mins],
                )
            }
            0x02 if version >= MIN_AUTO_POWER_OFF_VERSION => {
                let mins = req.payload()[0];
                self.state.auto_power_off = Some(AutoPowerOffTimeout::new(mins));
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_equalizer(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let Some(eq_len) = self
            .state
            .headset_eq
            .as_ref()
            .map(|eq| usize::from(eq.info.band_count))
        else {
            return self.error_packet(req, 0x09);
        };
        if self.state.headset_eq_ram.as_ref().map(Vec::len) != Some(eq_len) {
            let seeded = self
                .state
                .headset_eq
                .as_ref()
                .map(|eq| eq.gains_db.clone())
                .unwrap_or_default();
            self.state.headset_eq_ram = Some(seeded);
        }
        let p = req.payload();
        match req.function_id() {
            0x00 => {
                let eq = self.state.headset_eq.as_ref().expect("checked above");
                let db_range = eq.info.db_max.max(eq.info.db_min.saturating_neg()) as u8;
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[
                        eq.info.band_count,
                        db_range,
                        self.state.headset_eq_capabilities,
                        eq.info.db_min as u8,
                        eq.info.db_max as u8,
                    ],
                )
            }
            0x01 => {
                let eq = self.state.headset_eq.as_ref().expect("checked above");
                let start = usize::from(p[0]);
                if start >= eq.info.frequencies_hz.len() {
                    return self.error_packet(req, 0x02);
                }
                let mut payload = Vec::with_capacity(15);
                payload.push(p[0]);
                for &freq in eq.info.frequencies_hz.iter().skip(start).take(7) {
                    let be = freq.to_be_bytes();
                    payload.push(be[0]);
                    payload.push(be[1]);
                }
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x01,
                    req.software_id(),
                    &payload,
                )
            }
            0x02 => {
                let Some(location) = EqGainLocation::from_byte(p[0]) else {
                    return self.error_packet(req, 0x02);
                };
                if self.state.headset_eq_rejected_locations.contains(&location) {
                    return self.error_packet(req, 0x02);
                }
                let gains = match location {
                    EqGainLocation::Eeprom => {
                        &self
                            .state
                            .headset_eq
                            .as_ref()
                            .expect("checked above")
                            .gains_db
                    }
                    EqGainLocation::Ram => self
                        .state
                        .headset_eq_ram
                        .as_ref()
                        .expect("initialized above"),
                };
                let payload: Vec<u8> = gains.iter().map(|&g| g as u8).collect();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x02,
                    req.software_id(),
                    &payload,
                )
            }
            0x03 => {
                let Some(persistence) = EqGainPersistence::from_byte(p[0]) else {
                    return self.error_packet(req, 0x02);
                };
                if self
                    .state
                    .headset_eq_rejected_persistences
                    .contains(&persistence)
                {
                    return self.error_packet(req, 0x02);
                }
                let eq = self.state.headset_eq.as_mut().expect("checked above");
                let count = usize::from(eq.info.band_count);
                let mut new_gains = Vec::with_capacity(count);
                for &raw in &p[1..1 + count] {
                    let gain = raw as i8;
                    if eq.info.validate_gain(gain).is_err() {
                        return self.error_packet(req, 0x02);
                    }
                    new_gains.push(gain);
                }
                match persistence {
                    EqGainPersistence::Volatile => {
                        self.state.headset_eq_ram = Some(new_gains);
                    }
                    EqGainPersistence::VolatileAndNonVolatile => {
                        self.state.headset_eq_ram = Some(new_gains.clone());
                        eq.gains_db = new_gains;
                    }
                    EqGainPersistence::NonVolatileOnly => {
                        eq.gains_db = new_gains;
                    }
                }
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_sidetone(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => {
                let raw = self.state.sidetone.map_or(0, SidetoneLevel::as_percent);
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
                self.state.sidetone = Some(SidetoneLevel::new(req.payload()[0])?);
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_disable_keys(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.disable_keys_mask_caps],
            ),
            0x01 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x01,
                req.software_id(),
                &[self.state.disable_keys_mask],
            ),
            0x02 => {
                let mask = req.payload()[0];
                if mask & !self.state.disable_keys_mask_caps != 0 {
                    return self.error_packet(req, 0x02);
                }
                self.state.disable_keys_mask = mask;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_disable_keys_by_usage(
        &mut self,
        req: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        let p = req.payload();
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.disable_keys_max_usages],
            ),
            0x01 => {
                let mut incoming = Vec::new();
                for &usage in p {
                    if usage == 0 {
                        continue;
                    }
                    if !self.state.disabled_key_usages.contains(&usage)
                        && !incoming.contains(&usage)
                    {
                        incoming.push(usage);
                    }
                }
                if self.state.disabled_key_usages.len() + incoming.len()
                    > usize::from(self.state.disable_keys_max_usages)
                {
                    return self.error_packet(req, 0x02);
                }
                self.state.disabled_key_usages.extend(incoming);
                Ok(req.clone())
            }
            0x02 => {
                let remove: Vec<u8> = p.iter().copied().filter(|&u| u != 0).collect();
                self.state
                    .disabled_key_usages
                    .retain(|u| !remove.contains(u));
                Ok(req.clone())
            }
            0x03 => {
                self.state.disabled_key_usages.clear();
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_fn_inversion(
        &mut self,
        id: FeatureId,
        req: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        let p = req.payload();
        if id == FeatureId::FN_INVERSION_MULTI_HOST {
            match req.function_id() {
                0x00 => {
                    let host = if p[0] == 0xFF {
                        self.state.fn_inversion_host_index
                    } else {
                        p[0]
                    };
                    HidppPacket::new(
                        ReportId::Long,
                        self.state.device_index,
                        req.feature_index(),
                        0x00,
                        req.software_id(),
                        &[
                            host,
                            u8::from(self.state.fn_inversion),
                            u8::from(self.state.fn_inversion_default),
                            self.state.fn_inversion_caps,
                        ],
                    )
                }
                0x01 => {
                    if p[0] != 0xFF {
                        self.state.fn_inversion_host_index = p[0];
                    }
                    self.state.fn_inversion = p[1] & 0x01 != 0;
                    Ok(req.clone())
                }
                _ => self.error_packet(req, 0x07),
            }
        } else {
            match req.function_id() {
                0x00 => HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[u8::from(self.state.fn_inversion)],
                ),
                0x01 => {
                    self.state.fn_inversion = p[0] & 0x01 != 0;
                    Ok(req.clone())
                }
                _ => self.error_packet(req, 0x07),
            }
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
            FeatureId::DEVICE_FW_VERSION => self.handle_device_fw_version(request),
            FeatureId::DEVICE_NAME => self.handle_device_name(request),
            FeatureId::BATTERY_STATUS | FeatureId::BATTERY_VOLTAGE | FeatureId::UNIFIED_BATTERY => {
                self.handle_battery(feature_id, request)
            }
            FeatureId::ADC_MEASUREMENT => self.handle_adc_measurement(request),
            FeatureId::ADJUSTABLE_DPI | FeatureId::EXTENDED_ADJUSTABLE_DPI => {
                self.handle_dpi(feature_id, request)
            }
            FeatureId::REPORT_RATE | FeatureId::EXTENDED_REPORT_RATE => {
                self.handle_rate(feature_id, request)
            }
            FeatureId::ONBOARD_PROFILES => self.handle_onboard(request),
            FeatureId::REPROG_CONTROLS_V4 => {
                let p = request.payload();
                match request.function_id() {
                    0x00 => HidppPacket::new(
                        ReportId::Long,
                        self.state.device_index,
                        request.feature_index(),
                        0x00,
                        request.software_id(),
                        &[5],
                    ),
                    0x03 => {
                        let cid = u16::from_be_bytes([p[0], p[1]]);
                        let diverted = p[2] & 0x01 != 0;
                        self.state.button_mappings.insert(
                            cid,
                            ButtonMapping::new(cid, ButtonAction::Default, diverted),
                        );
                        Ok(request.clone())
                    }
                    _ => self.error_packet(request, 0x07),
                }
            }
            FeatureId::COLOR_LEDS => self.handle_color_leds(request),
            FeatureId::RGB_EFFECTS => self.handle_rgb_effects(request),
            FeatureId::PER_KEY_LIGHTING => self.handle_per_key_lighting(request),
            FeatureId::SIDETONE => self.handle_sidetone(request),
            FeatureId::EQUALIZER => self.handle_equalizer(request),
            FeatureId::DISABLE_KEYS => self.handle_disable_keys(request),
            FeatureId::DISABLE_KEYS_BY_USAGE => self.handle_disable_keys_by_usage(request),
            FeatureId::FN_INVERSION
            | FeatureId::NEW_FN_INVERSION
            | FeatureId::FN_INVERSION_MULTI_HOST => self.handle_fn_inversion(feature_id, request),
            FeatureId::ANGLE_SNAPPING => self.handle_angle_snapping(request),
            FeatureId::SMART_SHIFT => self.handle_smart_shift_2110(request),
            FeatureId::SMART_SHIFT_ENHANCED => self.handle_smart_shift_2111(request),
            FeatureId::GKEY => self.handle_gkey(request),
            FeatureId::MKEYS => self.handle_mkeys(request),
            FeatureId::MODE_STATUS => self.handle_mode_status(request),
            _ => self.error_packet(request, 0x09),
        }
    }
}

impl MockTransport {
    fn handle_angle_snapping(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[u8::from(self.state.angle_snapping)],
            ),
            0x01 => {
                let raw = req.payload().first().copied().unwrap_or(0);
                self.state.angle_snapping = (raw & 0x01) != 0;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_smart_shift_2110(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[
                    wheel_mode_to_wire(self.state.smart_shift.mode),
                    self.state.smart_shift.auto_disengage_threshold,
                    10,
                ],
            ),
            0x01 => {
                let p = req.payload();
                let mode = wheel_mode_from_wire(p[0])?;
                let threshold = p[1];
                self.state.smart_shift = SmartShiftConfig::new(mode, threshold)?;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_smart_shift_2111(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[0x01, 10, 128],
            ),
            0x01 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x01,
                req.software_id(),
                &[
                    wheel_mode_to_wire(self.state.smart_shift.mode),
                    self.state.smart_shift.auto_disengage_threshold,
                    self.state.smart_shift_torque,
                ],
            ),
            0x02 => {
                let p = req.payload();
                let mode = wheel_mode_from_wire(p[0])?;
                let threshold = p[1];
                let torque = p[2];
                self.state.smart_shift = SmartShiftConfig::new(mode, threshold)?;
                self.state.smart_shift_torque = torque;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_gkey(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.gkey_count],
            ),
            0x02 => {
                let raw = req.payload().first().copied().unwrap_or(0);
                self.state.gkey_software_mode = (raw & 0x01) != 0;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_mkeys(&mut self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => HidppPacket::new(
                ReportId::Long,
                self.state.device_index,
                req.feature_index(),
                0x00,
                req.software_id(),
                &[self.state.mkey_count],
            ),
            0x02 => {
                let raw = req.payload().first().copied().unwrap_or(0);
                self.state.mkey_led_mask = raw & 0x07;
                Ok(req.clone())
            }
            _ => self.error_packet(req, 0x07),
        }
    }

    fn handle_mode_status(&self, req: &HidppPacket) -> Result<HidppPacket, DomainError> {
        match req.function_id() {
            0x00 => {
                let flags = self.state.mode_status_flags.to_be_bytes();
                HidppPacket::new(
                    ReportId::Long,
                    self.state.device_index,
                    req.feature_index(),
                    0x00,
                    req.software_id(),
                    &[flags[0], flags[1]],
                )
            }
            _ => self.error_packet(req, 0x07),
        }
    }
}
