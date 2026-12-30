//! Golden wire-frame regression tests for verified Logitech HID++ 2.0 feature codecs.

use domain::{
    expand_key_group, format_key_code, parse_key_code, parse_key_selector, AutoPowerOffTimeout,
    ButtonAction, ButtonMapping, ChargingState, ConnectionMode, CustomPerKeyTheme,
    DeviceCapability, DeviceKind, DomainError, DpiConfig, DpiStage, FnInversionState,
    GameModeConfig, HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset, KeyLedColor, LiftOffDistance,
    LightingConfig, LightingEffect, MacroStep, OnboardBackupStore, OnboardProfile,
    PerKeyLightingFrame, PerKeyPreset, PollingRate, ProfileBackup, RgbColor, SidetoneLevel, UsbId,
    GAME_MODE_CAPS_LOCK, GAME_MODE_INSERT, GAME_MODE_NUM_LOCK, GAME_MODE_SCROLL_LOCK,
    GAME_MODE_WINDOWS,
};
use hidpp::codec::device_info::{
    decode_get_device_info, encode_get_device_info, ephemeral_dedup_fingerprint,
    is_headset_wireless_dongle, TRANSPORT_BLE, TRANSPORT_BLUETOOTH, TRANSPORT_EQUAD, TRANSPORT_USB,
};
use hidpp::codec::device_name::{
    decode_device_type, decode_name_chunk, encode_get_count, encode_get_device_type,
    encode_get_name_chunk, HidppDeviceType,
};
use hidpp::codec::dpi::{
    decode_capabilities_2202, decode_dpi_2201, decode_dpi_list_2201, decode_dpi_state_2202,
    encode_get_dpi_2202, encode_set_dpi_2202,
};
use hidpp::codec::lighting::{
    decode_cluster_count_8071, decode_cluster_effect_count_8071, decode_cluster_effect_id_8071,
    decode_cluster_info_8071, decode_zone_count_8070, decode_zone_effect_id_8070,
    decode_zone_info_8070, encode_get_cluster_count_8071, encode_get_cluster_effect_info_8071,
    encode_get_cluster_info_8071, encode_set_cluster_effect_8071, encode_set_sw_control_8071,
    encode_set_zone_effect_8070, EFFECT_ID_BREATHING, EFFECT_ID_CYCLE, EFFECT_ID_FIXED,
    EFFECT_ID_OFF,
};
use hidpp::codec::onboard_profiles::{
    button_action_to_binding, crc16_ccitt_false, decode_button_binding, decode_profile_sector,
    encode_button_binding, patch_profile_sector, update_sector_crc, verify_sector_crc,
    OnboardButtonBinding, OnboardMode, OnboardProfilesDescription, BUTTONS_OFFSET,
    PROFILE_FORMAT_G502X, PROFILE_FORMAT_G900, PROFILE_FORMAT_G915, SPECIAL_CYCLE_DPI,
    SPECIAL_CYCLE_PROFILE, SPECIAL_DEFAULT_DPI, SPECIAL_DPI_SHIFT, SPECIAL_G_SHIFT,
    SPECIAL_NEXT_DPI, SPECIAL_NEXT_PROFILE, SPECIAL_PREV_DPI, SPECIAL_PREV_PROFILE,
};
use hidpp::codec::per_key_lighting::{
    encode_big_frame_8081, encode_commit_8081, encode_per_key_frame_8081, encode_small_frame_8081,
    scale_channel,
};
use hidpp::codec::polling_rate::{
    decode_rate_8060, decode_rate_8061, decode_rate_list_8060, decode_rate_list_8061,
    encode_set_rate_8061,
};
use hidpp::codec::root::encode_get_feature_id;
use hidpp::codec::{
    auto_power_off, battery, controls, disable_keys, equalizer, fn_inversion, onboard_macros,
    sidetone,
};
use hidpp::{
    DeviceCatalog, DeviceSession, FeatureId, FeatureSafetyPolicy, HidppPacket, MockTransport,
    ReportId,
};

#[derive(Default)]
struct NoopBackupStore {
    saved: usize,
}

impl OnboardBackupStore for NoopBackupStore {
    fn save_backup(&mut self, _backup: &ProfileBackup) -> Result<(), DomainError> {
        self.saved += 1;
        Ok(())
    }

    fn list_backups(&self, _device_id: &str) -> Result<Vec<ProfileBackup>, DomainError> {
        Ok(Vec::new())
    }

    fn latest_backup(
        &self,
        _device_id: &str,
        _slot: u8,
    ) -> Result<Option<ProfileBackup>, DomainError> {
        Ok(None)
    }
}

#[test]
fn feature_safety_allows_read_only_identity_and_battery_features_never_write() {
    for id in [FeatureId::DEVICE_FW_VERSION, FeatureId::BATTERY_VOLTAGE] {
        assert!(
            FeatureSafetyPolicy::is_readable(id),
            "{id} must be readable"
        );
        assert!(
            !FeatureSafetyPolicy::is_writable(id),
            "{id} must NEVER be writable"
        );
    }
    for id in [FeatureId::EQUALIZER, FeatureId::ADC_MEASUREMENT] {
        assert!(
            FeatureSafetyPolicy::is_readable(id),
            "{id} must be readable"
        );
        assert!(
            FeatureSafetyPolicy::is_writable(id),
            "{id} must be writable (0x1F20 is version-gated to v2+ in DeviceSession)"
        );
    }
}

#[test]
fn root_get_feature_id_uses_long_report_for_version_byte() {
    let req = encode_get_feature_id(0x01, 0x01, 0x03).expect("req");
    assert_eq!(req.report_id(), ReportId::Long);
    assert_eq!(req.to_bytes().len(), 20);
    assert_eq!(req.payload()[0], 0x03);
}

#[test]
fn device_fw_version_0003_discards_unit_id_completely() {
    let req = encode_get_device_info(0x01, 0x04).expect("req");
    assert_eq!(req.report_id(), ReportId::Long);
    assert_eq!(req.function_id(), 0x00);

    // entity=2, unitId=DEADBEEF (secret), transport=USB|eQuad|BLE (0x000E), model=B37801020304, ext=7
    let resp = HidppPacket::new(
        ReportId::Long,
        0x01,
        0x04,
        0x00,
        0x0A,
        &[
            2, 0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x0E, 0xB3, 0x78, 0x01, 0x02, 0x03, 0x04, 7,
        ],
    )
    .expect("resp");

    let ident = decode_get_device_info(&resp).expect("decode");
    assert_eq!(ident.entity_count, 2);
    assert_eq!(TRANSPORT_BLUETOOTH, 0x0001);
    assert_eq!(TRANSPORT_BLE, 0x0002);
    assert_eq!(TRANSPORT_EQUAD, 0x0004);
    assert_eq!(TRANSPORT_USB, 0x0008);
    assert_eq!(
        ident.transport_flags,
        TRANSPORT_USB | TRANSPORT_EQUAD | TRANSPORT_BLE
    );
    assert_eq!(ident.transport_flags, 0x000E);
    assert_eq!(ident.model_id_hex, "B37801020304");
    assert_eq!(ident.extended_model_id, 7);
    assert_eq!(
        ident.supported_connections(),
        vec![
            ConnectionMode::WiredUsb,
            ConnectionMode::Lightspeed,
            ConnectionMode::Bluetooth,
        ]
    );
    let debug_repr = format!("{ident:?}");
    assert!(!debug_repr.to_ascii_uppercase().contains("DEADBEEF"));
}

#[test]
fn device_name_0005_uses_long_reports_trims_nul_and_decodes_type() {
    assert_eq!(encode_get_count(1, 2).unwrap().report_id(), ReportId::Long);
    assert_eq!(
        encode_get_name_chunk(1, 2, 0).unwrap().report_id(),
        ReportId::Long
    );
    assert_eq!(
        encode_get_device_type(1, 2).unwrap().report_id(),
        ReportId::Long
    );

    let chunk_resp =
        HidppPacket::new(ReportId::Long, 1, 2, 1, 0x0A, b"PRO X\0\0\0").expect("chunk");
    assert_eq!(decode_name_chunk(&chunk_resp, 8).unwrap(), b"PRO X");

    for (raw, expected, kind) in [
        (0x00, HidppDeviceType::Keyboard, Some(DeviceKind::Keyboard)),
        (0x03, HidppDeviceType::Mouse, Some(DeviceKind::Mouse)),
        (0x08, HidppDeviceType::Headset, Some(DeviceKind::Headset)),
    ] {
        let type_resp = HidppPacket::new(ReportId::Long, 1, 2, 2, 0x0A, &[raw]).expect("type");
        let parsed = decode_device_type(&type_resp).expect("decode type");
        assert_eq!(parsed, expected);
        assert_eq!(parsed.to_device_kind(), kind);
    }
}

#[test]
fn all_four_battery_codecs_match_real_linux_kernel_specs() {
    // 0x1004 UnifiedBattery: 2=SlowRecharge, 3=Full, 4=Error; p[0]=0 falls back to p[1] bitmask.
    let u_slow = HidppPacket::new(ReportId::Long, 1, 3, 1, 0x0A, &[0, 0x04, 2]).unwrap();
    let decoded_slow = battery::decode_status_1004(&u_slow).unwrap();
    assert_eq!(decoded_slow.percentage, 50);
    assert_eq!(decoded_slow.charging_state, ChargingState::SlowRecharge);

    let u_full = HidppPacket::new(ReportId::Long, 1, 3, 1, 0x0A, &[100, 0x08, 3]).unwrap();
    assert_eq!(
        battery::decode_status_1004(&u_full).unwrap().charging_state,
        ChargingState::Full
    );

    let u_err = HidppPacket::new(ReportId::Long, 1, 3, 1, 0x0A, &[0, 0x01, 4]).unwrap();
    let decoded_err = battery::decode_status_1004(&u_err).unwrap();
    assert_eq!(decoded_err.percentage, 5);
    assert_eq!(decoded_err.charging_state, ChargingState::Error);

    // 0x1001 BatteryVoltage: 4043 mV -> 87%, external power flags.
    let v_dis = HidppPacket::new(ReportId::Long, 1, 3, 0, 0x0A, &[0x0F, 0xCB, 0x00]).unwrap();
    let bd = battery::decode_voltage_1001(&v_dis).unwrap();
    assert_eq!(bd.percentage, 87);
    assert_eq!(bd.charging_state, ChargingState::Discharging);

    let v_chg = HidppPacket::new(ReportId::Long, 1, 3, 0, 0x0A, &[0x10, 0x5A, 0x80]).unwrap();
    let bc = battery::decode_voltage_1001(&v_chg).unwrap();
    assert_eq!(bc.percentage, 100);
    assert_eq!(bc.charging_state, ChargingState::Charging);

    let v_slow = HidppPacket::new(ReportId::Long, 1, 3, 0, 0x0A, &[0x0D, 0xD1, 0x90]).unwrap();
    let bs = battery::decode_voltage_1001(&v_slow).unwrap();
    assert_eq!(bs.percentage, 1);
    assert_eq!(bs.charging_state, ChargingState::SlowRecharge);

    let v_below = HidppPacket::new(ReportId::Long, 1, 3, 0, 0x0A, &[0x0D, 0xAC, 0x00]).unwrap();
    assert_eq!(
        battery::decode_voltage_1001(&v_below).unwrap().percentage,
        0
    );

    let v_not_chg = HidppPacket::new(ReportId::Long, 1, 3, 0, 0x0A, &[0x0F, 0xCB, 0x82]).unwrap();
    assert_eq!(
        battery::decode_voltage_1001(&v_not_chg)
            .unwrap()
            .charging_state,
        ChargingState::Discharging
    );

    let v_full = HidppPacket::new(ReportId::Long, 1, 3, 0, 0x0A, &[0x10, 0x5A, 0x81]).unwrap();
    assert_eq!(
        battery::decode_voltage_1001(&v_full)
            .unwrap()
            .charging_state,
        ChargingState::Full
    );

    // 0x1F20 ADCMeasurement headset: 4030 mV -> 100%, 3399 mV -> 1%, <3399 -> 0%.
    let a_full = HidppPacket::new(ReportId::Long, 0xFF, 3, 0, 0x0A, &[0x0F, 0xBE, 0x07]).unwrap();
    let af = battery::decode_adc_1f20(&a_full).unwrap();
    assert_eq!(af.percentage, 100);
    assert_eq!(af.charging_state, ChargingState::Full);

    let a_low = HidppPacket::new(ReportId::Long, 0xFF, 3, 0, 0x0A, &[0x0D, 0x47, 0x01]).unwrap();
    let al = battery::decode_adc_1f20(&a_low).unwrap();
    assert_eq!(al.percentage, 1);
    assert_eq!(al.charging_state, ChargingState::Discharging);

    let a_chg = HidppPacket::new(ReportId::Long, 0xFF, 3, 0, 0x0A, &[0x0D, 0x00, 0x03]).unwrap();
    let ac = battery::decode_adc_1f20(&a_chg).unwrap();
    assert_eq!(ac.percentage, 0);
    assert_eq!(ac.charging_state, ChargingState::Charging);
}

#[test]
fn dpi_2201_and_2202_real_wire_layout_and_lod_guard() {
    // 0x2201 getSensorDpiList: 400, 800, 1000..=3200 step 100 (0xE064), terminated by 0x0000.
    let list_pkt = HidppPacket::new(
        ReportId::Long,
        1,
        5,
        1,
        0x0A,
        &[
            0, 0x01, 0x90, 0x03, 0x20, 0x03, 0xE8, 0xE0, 0x64, 0x0C, 0x80, 0x00, 0x00,
        ],
    )
    .unwrap();
    let spec = decode_dpi_list_2201(&list_pkt).unwrap();
    assert!(spec.contains(400));
    assert!(spec.contains(800));
    assert!(spec.contains(1500));
    assert!(!spec.contains(1550));

    // 0x2201 fallback to default DPI when current == 0.
    let get_2201 =
        HidppPacket::new(ReportId::Long, 1, 5, 2, 0x0A, &[0, 0x00, 0x00, 0x03, 0x20]).unwrap();
    assert_eq!(decode_dpi_2201(&get_2201, 0).unwrap().x, 800);

    // 0x2202 caps & state & fn 6 encoding.
    let caps_pkt = HidppPacket::new(ReportId::Long, 1, 6, 1, 0x0A, &[0, 0, 0x03]).unwrap();
    let caps = decode_capabilities_2202(&caps_pkt).unwrap();
    assert!(caps.supports_independent_y);
    assert!(caps.supports_lod);

    let req_get = encode_get_dpi_2202(1, 6, 0).unwrap();
    assert_eq!(req_get.function_id(), 0x05);

    let state_pkt = HidppPacket::new(
        ReportId::Long,
        1,
        6,
        5,
        0x0A,
        &[
            0, 0x06, 0x40, 0x03, 0x20, 0x04, 0xB0, 0x03, 0x20, 0x02, 0x02,
        ],
    )
    .unwrap();
    let state = decode_dpi_state_2202(&state_pkt).unwrap();
    assert_eq!((state.x, state.y, state.lod), (1600, 1200, 2));

    let stage = DpiStage::new(0, 1600, 1200).unwrap();
    assert!(encode_set_dpi_2202(1, 6, 0, stage, true, Some(0)).is_err());

    let set_req = encode_set_dpi_2202(1, 6, 0, stage, true, Some(2)).unwrap();
    assert_eq!(set_req.function_id(), 0x06);
    assert_eq!(&set_req.payload()[..6], &[0, 0x06, 0x40, 0x04, 0xB0, 2]);

    let sym_stage = DpiStage::symmetric(0, 1600).unwrap();
    let no_y_req = encode_set_dpi_2202(1, 6, 0, sym_stage, false, Some(2)).unwrap();
    assert_eq!(&no_y_req.payload()[..6], &[0, 0x06, 0x40, 0x00, 0x00, 2]);

    let mut no_y_mock = MockTransport::g_pro_x_lightspeed();
    no_y_mock.state_mut().dpi_independent_y = false;
    let mut no_y_session = DeviceSession::new(no_y_mock);
    no_y_session.discover().unwrap();
    no_y_session.transport_mut().clear_recorded_requests();
    no_y_session.set_dpi(sym_stage).unwrap();
    let write_pkt = no_y_session
        .transport()
        .recorded_requests()
        .iter()
        .find(|r| r.function_id() == 0x06)
        .expect("fn 6 write");
    assert_eq!(&write_pkt.payload()[3..5], &[0x00, 0x00]);
}

#[test]
fn polling_rate_8060_and_8061_real_wire_formats_and_pre_write_check() {
    let list_8060 = HidppPacket::new(ReportId::Long, 1, 7, 0, 0x0A, &[0b1000_1011]).unwrap();
    assert_eq!(
        decode_rate_list_8060(&list_8060).unwrap(),
        vec![
            PollingRate::Hz1000,
            PollingRate::Hz500,
            PollingRate::Hz250,
            PollingRate::Hz125
        ]
    );
    let get_8060 = HidppPacket::new(ReportId::Long, 1, 7, 1, 0x0A, &[4]).unwrap();
    assert_eq!(decode_rate_8060(&get_8060).unwrap(), PollingRate::Hz250);

    let list_8061 = HidppPacket::new(ReportId::Long, 1, 8, 1, 0x0A, &[0x00, 0x7F]).unwrap();
    assert_eq!(decode_rate_list_8061(&list_8061).unwrap().len(), 7);

    let get_8061 = HidppPacket::new(ReportId::Long, 1, 8, 2, 0x0A, &[6]).unwrap();
    assert_eq!(decode_rate_8061(&get_8061).unwrap(), PollingRate::Hz8000);

    let set_8061 = encode_set_rate_8061(1, 8, PollingRate::Hz4000).unwrap();
    assert_eq!(set_8061.function_id(), 0x03);
    assert_eq!(set_8061.payload()[0], 5);

    // Unsupported rate must fail before emitting fn 3 write packet.
    let mut mock = MockTransport::g_pro_x_lightspeed();
    mock.state_mut().supported_rate_mask_8061 = 0x000F; // only up to 1000 Hz
    let mut session = DeviceSession::new(mock);
    session.discover().unwrap();
    session.transport_mut().clear_recorded_requests();
    let err = session
        .set_polling_rate(PollingRate::Hz8000)
        .expect_err("unadvertised 8 kHz must be rejected");
    assert!(matches!(err, DomainError::UnsupportedFeature(_)));
    assert!(session
        .transport()
        .recorded_requests()
        .iter()
        .all(|r| r.function_id() != 0x03));
}

#[test]
fn onboard_profiles_8100_crc_format_allowlist_and_mode_controls() {
    assert_eq!(crc16_ccitt_false(b"123456789"), 0x29B1);

    let mut sector = vec![0x11u8; 256];
    update_sector_crc(&mut sector).unwrap();
    assert!(verify_sector_crc(&sector));
    sector[12] ^= 0xFF;
    assert!(!verify_sector_crc(&sector));

    // Mode, active profile sector, and active DPI index on mouse.
    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    assert_eq!(mouse.get_onboard_mode().unwrap(), OnboardMode::Onboard);
    mouse.set_onboard_mode(OnboardMode::Host).unwrap();
    assert_eq!(mouse.get_onboard_mode().unwrap(), OnboardMode::Host);
    mouse.set_current_profile_sector(2).unwrap();
    assert_eq!(mouse.get_current_profile_sector().unwrap(), 2);
    mouse.set_current_dpi_index(1).unwrap();
    assert_eq!(mouse.get_current_dpi_index().unwrap(), 1);

    // G915 keyboard (profile_format_id = 4) MUST fail closed with ZERO write frames.
    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().unwrap();
    kb.transport_mut().clear_recorded_requests();
    let mut store = NoopBackupStore::default();
    let prof = OnboardProfile::new(0, "Blocked".into());
    let err = kb
        .write_onboard_profile(&prof, &mut store, 100)
        .expect_err("format 4 must fail closed");
    assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
    assert_eq!(store.saved, 0);
    assert!(kb
        .transport()
        .recorded_requests()
        .iter()
        .all(|r| !matches!(r.function_id(), 0x06..=0x08)));

    // Corrupted sector CRC on G PRO X mouse (format 3) MUST fail closed with ZERO write frames.
    let mut corrupted_mock = MockTransport::g_pro_x_lightspeed();
    corrupted_mock
        .state_mut()
        .onboard_sectors
        .get_mut(&1)
        .unwrap()[42] ^= 0x5A;
    let mut corrupted = DeviceSession::new(corrupted_mock);
    corrupted.discover().unwrap();
    corrupted.transport_mut().clear_recorded_requests();
    let mut valid_profile = OnboardProfile::new(0, "BadCrc".into());
    valid_profile.dpi =
        Some(DpiConfig::new(0, vec![DpiStage::symmetric(0, 1200).unwrap()]).unwrap());
    let err = corrupted
        .write_onboard_profile(&valid_profile, &mut store, 101)
        .expect_err("corrupted CRC must fail closed");
    assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
    assert_eq!(store.saved, 0);
    assert!(corrupted
        .transport()
        .recorded_requests()
        .iter()
        .all(|r| !matches!(r.function_id(), 0x06..=0x08)));

    let mut bad_model_mock = MockTransport::g_pro_x_lightspeed();
    bad_model_mock
        .state_mut()
        .onboard_desc
        .as_mut()
        .unwrap()
        .memory_model_id = 2;
    let mut bad_model = DeviceSession::new(bad_model_mock);
    bad_model.discover().unwrap();
    bad_model.transport_mut().clear_recorded_requests();
    assert!(matches!(
        bad_model.write_onboard_profile(&valid_profile, &mut store, 102),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(bad_model
        .transport()
        .recorded_requests()
        .iter()
        .all(|r| !matches!(r.function_id(), 0x06..=0x08)));

    let mut oob_slot_session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    oob_slot_session.discover().unwrap();
    assert!(matches!(
        oob_slot_session.read_onboard_profile(5),
        Err(DomainError::Validation(_))
    ));
    let mut oob_prof = OnboardProfile::new(5, "OutOfBounds".into());
    oob_prof.dpi = Some(DpiConfig::new(0, vec![DpiStage::symmetric(0, 800).unwrap()]).unwrap());
    assert!(matches!(
        oob_slot_session.write_onboard_profile(&oob_prof, &mut store, 103),
        Err(DomainError::Validation(_))
    ));

    let mut zero_sectors_mock = MockTransport::g_pro_x_lightspeed();
    zero_sectors_mock
        .state_mut()
        .onboard_desc
        .as_mut()
        .unwrap()
        .sector_count = 0;
    let mut zero_sectors = DeviceSession::new(zero_sectors_mock);
    zero_sectors.discover().unwrap();
    assert!(matches!(
        zero_sectors.read_onboard_profile(0),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        zero_sectors.write_onboard_profile(&valid_profile, &mut store, 104),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn lighting_8070_and_8071_exact_13_byte_frames_and_effect_discovery() {
    let cfg_off = LightingConfig::new(0, LightingEffect::Off, 0).unwrap();
    let pkt_off = encode_set_zone_effect_8070(1, 5, &cfg_off, 0).unwrap();
    assert_eq!(pkt_off.function_id(), 0x03);
    assert_eq!(
        &pkt_off.payload()[..13],
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );

    let cfg_static = LightingConfig::new(
        1,
        LightingEffect::Static {
            color: RgbColor::new(100, 200, 50),
        },
        100,
    )
    .unwrap();
    let pkt_static = encode_set_cluster_effect_8071(2, 6, &cfg_static, 1).unwrap();
    assert_eq!(pkt_static.function_id(), 0x01);
    assert_eq!(
        &pkt_static.payload()[..13],
        &[1, 1, 100, 200, 50, 0, 0, 0, 0, 0, 0, 0, 0]
    );

    let cfg_breath = LightingConfig::new(
        0,
        LightingEffect::Breathing {
            color: RgbColor::new(0, 128, 255),
            period_ms: 0x0A28,
        },
        75,
    )
    .unwrap();
    let pkt_breath = encode_set_cluster_effect_8071(2, 6, &cfg_breath, 3).unwrap();
    assert_eq!(
        &pkt_breath.payload()[..13],
        &[0, 3, 0, 128, 255, 0x0A, 0x28, 0x00, 75, 0, 0, 0, 0]
    );

    let cfg_cycle =
        LightingConfig::new(0, LightingEffect::ColorCycle { period_ms: 0x1388 }, 100).unwrap();
    let pkt_cycle = encode_set_zone_effect_8070(1, 5, &cfg_cycle, 2).unwrap();
    assert_eq!(
        &pkt_cycle.payload()[..13],
        &[0, 2, 0, 0, 0, 0, 0, 0x13, 0x88, 0, 0, 0, 0]
    );

    assert_eq!(
        &encode_get_cluster_count_8071(2, 6).unwrap().payload()[..3],
        &[0xFF, 0xFF, 0x00]
    );
    assert_eq!(
        &encode_get_cluster_info_8071(2, 6, 1).unwrap().payload()[..3],
        &[1, 0xFF, 0x00]
    );
    assert_eq!(
        &encode_get_cluster_effect_info_8071(2, 6, 1, 2)
            .unwrap()
            .payload()[..3],
        &[1, 2, 0x00]
    );
    assert_eq!(
        &encode_set_sw_control_8071(2, 6).unwrap().payload()[..3],
        &[0x01, 0x03, 0x05]
    );

    let z_cnt = HidppPacket::new(ReportId::Long, 1, 5, 0, 0x0A, &[2]).unwrap();
    assert_eq!(decode_zone_count_8070(&z_cnt).unwrap(), 2);
    let z_info = HidppPacket::new(ReportId::Long, 1, 5, 1, 0x0A, &[1, 0x00, 0x02, 4]).unwrap();
    assert_eq!(decode_zone_info_8070(&z_info).unwrap(), (1, 2, 4));
    let e_info = HidppPacket::new(ReportId::Long, 1, 5, 2, 0x0A, &[1, 3, 0x00, 0x0A]).unwrap();
    assert_eq!(
        decode_zone_effect_id_8070(&e_info).unwrap(),
        EFFECT_ID_BREATHING
    );

    let c_cnt = HidppPacket::new(ReportId::Long, 2, 6, 0, 0x0A, &[0xFF, 0xFF, 2]).unwrap();
    assert_eq!(decode_cluster_count_8071(&c_cnt).unwrap(), 2);
    let c_info = HidppPacket::new(
        ReportId::Long,
        2,
        6,
        0,
        0x0A,
        &[0, 0xFF, 0x00, 0x02, 4, 0x03],
    )
    .unwrap();
    assert_eq!(decode_cluster_info_8071(&c_info).unwrap(), (0x0002, 4));
    assert_eq!(decode_cluster_effect_count_8071(&c_info).unwrap(), 4);
    let c_eff = HidppPacket::new(ReportId::Long, 2, 6, 0, 0x0A, &[0, 2, 0x00, 0x03]).unwrap();
    assert_eq!(
        decode_cluster_effect_id_8071(&c_eff).unwrap(),
        EFFECT_ID_CYCLE
    );

    let mut mock = MockTransport::g915_x_lightspeed_tkl();
    mock.state_mut().lighting_zones[0]
        .effects
        .retain(|e| e.effect_id == EFFECT_ID_OFF || e.effect_id == EFFECT_ID_FIXED);
    let mut session = DeviceSession::new(mock);
    session.discover().unwrap();
    let zones = session.discover_lighting_zones().unwrap();
    assert_eq!(zones.len(), 2);
    assert_eq!(zones[0].location, 0x0001);
    assert_eq!(zones[1].location, 0x0002);
    session.transport_mut().clear_recorded_requests();
    let err = session
        .set_lighting(&cfg_cycle)
        .expect_err("unadvertised ColorCycle must fail");
    assert!(matches!(err, DomainError::UnsupportedFeature(_)));
    assert!(session.transport().recorded_requests().is_empty());
}

#[test]
fn controls_1b04_and_sidetone_8300_real_wire_encodings() {
    let remap = ButtonMapping::new(0x0053, ButtonAction::MouseButton(5), false);
    let pkt = controls::encode_set_mapping(1, 9, &remap).unwrap();
    assert_eq!(pkt.function_id(), 0x03);
    assert_eq!(&pkt.payload()[..5], &[0x00, 0x53, 0x02, 0x00, 0x56]);

    let dpi_cycle = ButtonMapping::new(0x0056, ButtonAction::DpiCycle, true);
    let pkt_dpi = controls::encode_set_mapping(1, 9, &dpi_cycle).unwrap();
    assert_eq!(&pkt_dpi.payload()[..5], &[0x00, 0x56, 0x03, 0x00, 0xFD]);

    let non_diverted_combo = ButtonMapping::new(
        0x0053,
        ButtonAction::KeyCombo {
            modifiers: 1,
            usage: 0x04,
        },
        false,
    );
    assert!(matches!(
        controls::encode_set_mapping(1, 9, &non_diverted_combo),
        Err(DomainError::UnsupportedFeature(_))
    ));

    let diverted_combo = ButtonMapping::new(
        0x0053,
        ButtonAction::KeyCombo {
            modifiers: 1,
            usage: 0x04,
        },
        true,
    );
    let pkt_div = controls::encode_set_mapping(1, 9, &diverted_combo).unwrap();
    assert_eq!(&pkt_div.payload()[..5], &[0x00, 0x53, 0x03, 0x00, 0x00]);

    // 0x8300 Sidetone uses exact 0..=100 scale (NOT 0..=128).
    let level = SidetoneLevel::new(75).unwrap();
    let set_st = sidetone::encode_set_sidetone(0xFF, 5, level).unwrap();
    assert_eq!(set_st.function_id(), 0x01);
    assert_eq!(set_st.payload()[0], 75);
    assert_eq!(sidetone::decode_sidetone(&set_st).unwrap().as_percent(), 75);
}

#[test]
fn identify_device_and_shared_receiver_catalog_matching() {
    assert!(DeviceCatalog::is_shared_receiver_pid(UsbId::logitech(
        0xC547
    )));
    assert!(DeviceCatalog::is_shared_receiver_pid(UsbId::logitech(
        0xC52B
    )));
    assert!(DeviceCatalog::is_shared_receiver_pid(UsbId::logitech(
        0xC54F
    )));
    assert!(!DeviceCatalog::is_shared_receiver_pid(UsbId::logitech(
        0xC094
    )));
    assert!(DeviceCatalog::find_by_usb_id(UsbId::logitech(0xC09B)).is_some());
    assert!(DeviceCatalog::find_by_usb_id(UsbId::logitech(0xC356)).is_some());

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    let info = mouse.identify_device();
    assert_eq!(info.id, "g-pro-x-lightspeed");
    assert_eq!(info.kind, DeviceKind::Mouse);
    assert_eq!(info.connection_mode, ConnectionMode::Lightspeed);
    assert!(info.capabilities.contains(&DeviceCapability::ExtendedDpi));
    assert!(info
        .capabilities
        .contains(&DeviceCapability::HighSpeedPolling));
    assert!(info
        .capabilities
        .contains(&DeviceCapability::OnboardProfiles));
    assert!(!info.capabilities.contains(&DeviceCapability::RgbLighting));

    let mut hs = DeviceSession::new(MockTransport::g_pro_x_headset());
    hs.discover().unwrap();
    let hs_info = hs.identify_device();
    assert_eq!(hs_info.id, "g-pro-x-headset");
    assert_eq!(hs_info.kind, DeviceKind::Headset);
    assert!(hs_info
        .capabilities
        .contains(&DeviceCapability::HeadsetSidetone));
    assert!(hs_info
        .capabilities
        .contains(&DeviceCapability::BatteryStatus));

    let mut receiver_mouse_mock = MockTransport::g_pro_x_lightspeed();
    receiver_mouse_mock.state_mut().info.usb_id = UsbId::logitech(0xC547);
    receiver_mouse_mock.state_mut().info.kind = DeviceKind::Keyboard;
    receiver_mouse_mock.state_mut().device_type_byte = 0xFF;
    let mut receiver_mouse = DeviceSession::new(receiver_mouse_mock);
    receiver_mouse.discover().unwrap();
    assert_eq!(receiver_mouse.identify_device().kind, DeviceKind::Mouse);

    let mut receiver_hs_mock = MockTransport::g_pro_x_headset();
    receiver_hs_mock.state_mut().info.usb_id = UsbId::logitech(0xC547);
    receiver_hs_mock.state_mut().info.kind = DeviceKind::Keyboard;
    receiver_hs_mock.state_mut().device_type_byte = 0x07;
    let mut receiver_hs = DeviceSession::new(receiver_hs_mock);
    receiver_hs.discover().unwrap();
    assert_eq!(receiver_hs.identify_device().kind, DeviceKind::Headset);

    let mut g502x_plus_mock = MockTransport::g_pro_x_lightspeed();
    g502x_plus_mock.state_mut().info.usb_id = UsbId::logitech(0xC547);
    g502x_plus_mock.state_mut().info.name = "G502 X PLUS".to_string();
    g502x_plus_mock.state_mut().hw_model_id = [0x40, 0x99, 0x00, 0x00, 0x00, 0x00];
    let mut g502x_plus = DeviceSession::new(g502x_plus_mock);
    g502x_plus.discover().unwrap();
    let g502x_plus_info = g502x_plus.identify_device();
    assert_eq!(g502x_plus_info.id, "g502-x-plus");
    assert_eq!(g502x_plus_info.kind, DeviceKind::Mouse);

    let mut g915_tkl_mock = MockTransport::g915_x_lightspeed_tkl();
    g915_tkl_mock.state_mut().info.usb_id = UsbId::logitech(0xC547);
    g915_tkl_mock.state_mut().info.name = "G915 TKL".to_string();
    g915_tkl_mock.state_mut().hw_model_id = [0x40, 0x8E, 0x00, 0x00, 0x00, 0x00];
    let mut g915_tkl = DeviceSession::new(g915_tkl_mock);
    g915_tkl.discover().unwrap();
    let g915_tkl_info = g915_tkl.identify_device();
    assert_eq!(g915_tkl_info.id, "g915-tkl");
    assert_eq!(g915_tkl_info.kind, DeviceKind::Keyboard);

    let mut pro_x_2_mock = MockTransport::g_pro_x_headset();
    pro_x_2_mock.state_mut().info.usb_id = UsbId::logitech(0xC547);
    pro_x_2_mock.state_mut().info.name = "G PRO X 2 LIGHTSPEED".to_string();
    pro_x_2_mock.state_mut().device_type_byte = 0xFF;
    pro_x_2_mock.state_mut().hw_model_id = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let mut pro_x_2 = DeviceSession::new(pro_x_2_mock);
    pro_x_2.discover().unwrap();
    let pro_x_2_info = pro_x_2.identify_device();
    assert_eq!(pro_x_2_info.id, "g-pro-x-2-lightspeed");
    assert_eq!(pro_x_2_info.kind, DeviceKind::Headset);
    assert!(pro_x_2_info.read_only_reason.is_some());
    assert!(pro_x_2.is_read_only());

    let mut pro_x_mouse_mock = MockTransport::g_pro_x_lightspeed();
    pro_x_mouse_mock.state_mut().info.usb_id = UsbId::logitech(0xC547);
    pro_x_mouse_mock.state_mut().info.name = "PRO X".to_string();
    pro_x_mouse_mock.state_mut().hw_model_id = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let mut pro_x_mouse = DeviceSession::new(pro_x_mouse_mock);
    pro_x_mouse.discover().unwrap();
    assert_eq!(pro_x_mouse.identify_device().id, "g-pro-x-lightspeed");

    let mut pro_x_hs_mock = MockTransport::g_pro_x_headset();
    pro_x_hs_mock.state_mut().info.usb_id = UsbId::logitech(0x0ABA);
    pro_x_hs_mock.state_mut().info.name = "PRO X Wireless Gaming Headset".to_string();
    pro_x_hs_mock.state_mut().hw_model_id = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let mut pro_x_hs = DeviceSession::new(pro_x_hs_mock);
    pro_x_hs.discover().unwrap();
    let pro_x_hs_info = pro_x_hs.identify_device();
    assert_eq!(pro_x_hs_info.id, "g-pro-x-headset");
    assert_eq!(pro_x_hs_info.kind, DeviceKind::Headset);

    let mut pro_x_2_mouse_mock = MockTransport::g_pro_x_lightspeed();
    pro_x_2_mouse_mock.state_mut().info.usb_id = UsbId::logitech(0xC54D);
    pro_x_2_mouse_mock.state_mut().info.name = "PRO X 2".to_string();
    pro_x_2_mouse_mock.state_mut().hw_model_id = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let mut pro_x_2_mouse = DeviceSession::new(pro_x_2_mouse_mock);
    pro_x_2_mouse.discover().unwrap();
    let pro_x_2_mouse_info = pro_x_2_mouse.identify_device();
    assert_eq!(pro_x_2_mouse_info.id, "g-pro-x-superlight-2");
    assert_eq!(pro_x_2_mouse_info.kind, DeviceKind::Mouse);
    assert!(!pro_x_2_mouse.is_read_only());

    let mut g305_mock = MockTransport::g_pro_x_lightspeed();
    g305_mock.state_mut().info.usb_id = UsbId::logitech(0xC53F);
    g305_mock.state_mut().info.name = "G305".to_string();
    g305_mock.state_mut().hw_model_id = [0x40, 0x74, 0x00, 0x00, 0x00, 0x00];
    let mut g305 = DeviceSession::new(g305_mock);
    g305.discover().unwrap();
    let g305_info = g305.identify_device();
    assert_eq!(g305_info.id, "g305-lightspeed");
    assert_eq!(g305_info.kind, DeviceKind::Mouse);

    let mut g915_x_tkl_mock = MockTransport::g915_x_lightspeed_tkl();
    g915_x_tkl_mock.state_mut().info.usb_id = UsbId::logitech(0xC54B);
    g915_x_tkl_mock.state_mut().info.name = "G915 X LS TKL".to_string();
    g915_x_tkl_mock.state_mut().hw_model_id = [0x40, 0xB6, 0x00, 0x00, 0x00, 0x00];
    let mut g915_x_tkl = DeviceSession::new(g915_x_tkl_mock);
    g915_x_tkl.discover().unwrap();
    let g915_x_tkl_info = g915_x_tkl.identify_device();
    assert_eq!(g915_x_tkl_info.id, "g915-x-lightspeed-tkl");
    assert_eq!(g915_x_tkl_info.kind, DeviceKind::Keyboard);
    assert!(g915_x_tkl_info
        .capabilities
        .contains(&DeviceCapability::PerKeyRgb));
}

#[test]
fn per_key_domain_validation_keycodes_aliases_and_presets() {
    assert!(KeyLedColor::new(0x00, RgbColor::new(255, 0, 0)).is_err());
    assert!(KeyLedColor::new(0xFF, RgbColor::new(255, 0, 0)).is_err());
    assert!(KeyLedColor::new(0x1A, RgbColor::new(255, 0, 0)).is_ok());

    assert_eq!(parse_key_code("a").unwrap(), 0x04);
    assert_eq!(parse_key_code("W").unwrap(), 0x1A);
    assert_eq!(parse_key_code("space").unwrap(), 0x2C);
    assert_eq!(parse_key_code("lshift").unwrap(), 0xE1);
    assert_eq!(parse_key_code("logo").unwrap(), 0x01);
    assert_eq!(parse_key_code("brightness").unwrap(), 0x99);
    assert_eq!(parse_key_code("play").unwrap(), 0x9B);
    assert_eq!(parse_key_code("prev").unwrap(), 0x9E);
    assert_eq!(parse_key_code("0x4F").unwrap(), 0x4F);
    assert_eq!(parse_key_code("0x0a").unwrap(), 0x0A);
    assert!(parse_key_code("0x00").is_err());
    assert!(parse_key_code("0xFF").is_err());
    assert!(parse_key_code("0x100").is_err());
    assert!(parse_key_code("NONEXISTENT").is_err());

    assert_eq!(format_key_code(0x1A), "W");
    assert_eq!(format_key_code(0x77), "0x77");

    let wasd = expand_key_group("WASD").unwrap();
    let zqsd = expand_key_group("zqsd").unwrap();
    assert_eq!(wasd, &[0x1A, 0x04, 0x16, 0x07]);
    assert_eq!(wasd, zqsd);
    assert_eq!(
        parse_key_selector("ARROWS").unwrap(),
        &[0x52, 0x50, 0x51, 0x4F]
    );
    assert_eq!(parse_key_selector("FKEYS").unwrap().len(), 12);
    assert_eq!(parse_key_selector("MODIFIERS").unwrap().len(), 8);
    assert_eq!(parse_key_selector("ESC").unwrap(), &[0x29]);

    let frame = PerKeyLightingFrame::new(
        vec![
            KeyLedColor::new(0x1A, RgbColor::new(255, 0, 0)).unwrap(),
            KeyLedColor::new(0x04, RgbColor::new(0, 255, 0)).unwrap(),
            KeyLedColor::new(0x1A, RgbColor::new(0, 0, 255)).unwrap(),
        ],
        100,
    )
    .unwrap();
    assert_eq!(frame.entries.len(), 2);
    assert_eq!(
        frame.entries[0],
        KeyLedColor::new(0x1A, RgbColor::new(0, 0, 255)).unwrap()
    );
    assert_eq!(
        frame.entries[1],
        KeyLedColor::new(0x04, RgbColor::new(0, 255, 0)).unwrap()
    );

    assert!(PerKeyLightingFrame::new(vec![], 101).is_err());

    for preset in PerKeyPreset::ALL {
        assert_eq!(PerKeyPreset::parse_slug(preset.slug()).unwrap(), preset);
        assert_eq!(preset.to_string(), preset.slug());
    }
    let accent = RgbColor::new(0, 200, 255);
    let base = RgbColor::new(10, 10, 30);
    let fps =
        PerKeyLightingFrame::from_preset(PerKeyPreset::FpsWasdZqsd, accent, base, 80).unwrap();
    assert_eq!(fps.brightness, 80);
    for &key in &[0x1A, 0x04, 0x16, 0x07, 0xE1, 0xE0, 0x2C, 0x15, 0x08, 0x09] {
        assert_eq!(
            fps.entries
                .iter()
                .find(|e| e.key_code == key)
                .unwrap()
                .color,
            accent
        );
    }
    let off = PerKeyLightingFrame::from_preset(PerKeyPreset::Off, accent, base, 100).unwrap();
    assert!(off
        .entries
        .iter()
        .all(|e| e.color == RgbColor::new(0, 0, 0)));
}

#[test]
fn per_key_8081_exact_20_byte_frames_and_optimal_packer() {
    let dev = 0x02;
    let feat = 0x08;
    let sw = 0x0A;

    let s1 = encode_small_frame_8081(
        dev,
        feat,
        &[KeyLedColor::new(0x1A, RgbColor::new(1, 2, 3)).unwrap()],
    )
    .unwrap();
    assert_eq!(
        s1.to_bytes(),
        vec![
            0x11,
            dev,
            feat,
            0x10 | sw,
            0x1A,
            1,
            2,
            3,
            0xFF,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ]
    );

    let s3 = encode_small_frame_8081(
        dev,
        feat,
        &[
            KeyLedColor::new(0x1A, RgbColor::new(10, 20, 30)).unwrap(),
            KeyLedColor::new(0x04, RgbColor::new(40, 50, 60)).unwrap(),
            KeyLedColor::new(0x16, RgbColor::new(70, 80, 90)).unwrap(),
        ],
    )
    .unwrap();
    assert_eq!(
        s3.to_bytes(),
        vec![
            0x11,
            dev,
            feat,
            0x10 | sw,
            0x1A,
            10,
            20,
            30,
            0x04,
            40,
            50,
            60,
            0x16,
            70,
            80,
            90,
            0xFF,
            0,
            0,
            0,
        ]
    );

    let s4 = encode_small_frame_8081(
        dev,
        feat,
        &[
            KeyLedColor::new(0x1A, RgbColor::new(1, 0, 0)).unwrap(),
            KeyLedColor::new(0x04, RgbColor::new(0, 2, 0)).unwrap(),
            KeyLedColor::new(0x16, RgbColor::new(0, 0, 3)).unwrap(),
            KeyLedColor::new(0x07, RgbColor::new(4, 5, 6)).unwrap(),
        ],
    )
    .unwrap();
    assert_eq!(
        s4.to_bytes(),
        vec![
            0x11,
            dev,
            feat,
            0x10 | sw,
            0x1A,
            1,
            0,
            0,
            0x04,
            0,
            2,
            0,
            0x16,
            0,
            0,
            3,
            0x07,
            4,
            5,
            6,
        ]
    );
    assert!(encode_small_frame_8081(dev, feat, &[]).is_err());
    assert!(encode_small_frame_8081(
        dev,
        feat,
        &[KeyLedColor::new(0x04, RgbColor::new(1, 2, 3)).unwrap(); 5]
    )
    .is_err());

    let b2 = encode_big_frame_8081(dev, feat, RgbColor::new(255, 128, 0), &[0x1A, 0x04]).unwrap();
    assert_eq!(
        b2.to_bytes(),
        vec![
            0x11,
            dev,
            feat,
            0x60 | sw,
            255,
            128,
            0,
            0x1A,
            0x04,
            0xFF,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ]
    );

    let keys12: Vec<u8> = (0x04..=0x0F).collect();
    let b12 = encode_big_frame_8081(dev, feat, RgbColor::new(1, 2, 3), &keys12).unwrap();
    let mut exp12 = vec![0x11, dev, feat, 0x60 | sw, 1, 2, 3];
    exp12.extend_from_slice(&keys12);
    exp12.push(0xFF);
    assert_eq!(b12.to_bytes(), exp12);

    let keys13: Vec<u8> = (0x04..=0x10).collect();
    let b13 = encode_big_frame_8081(dev, feat, RgbColor::new(4, 5, 6), &keys13).unwrap();
    let mut exp13 = vec![0x11, dev, feat, 0x60 | sw, 4, 5, 6];
    exp13.extend_from_slice(&keys13);
    assert_eq!(b13.to_bytes(), exp13);

    assert!(encode_big_frame_8081(dev, feat, RgbColor::new(1, 2, 3), &[]).is_err());
    let keys14: Vec<u8> = (0x04..=0x11).collect();
    assert!(encode_big_frame_8081(dev, feat, RgbColor::new(1, 2, 3), &keys14).is_err());

    let commit = encode_commit_8081(dev, feat).unwrap();
    assert_eq!(
        commit.to_bytes(),
        vec![
            0x11,
            dev,
            feat,
            0x70 | sw,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0
        ]
    );

    let frame14 = PerKeyLightingFrame::new(
        keys14
            .iter()
            .map(|&k| KeyLedColor::new(k, RgbColor::new(200, 100, 50)).unwrap())
            .collect(),
        50,
    )
    .unwrap();
    assert_eq!(scale_channel(201, 50), 101);
    assert_eq!(scale_channel(255, 0), 0);
    assert_eq!(scale_channel(255, 100), 255);
    assert_eq!(scale_channel(255, 101), 255);
    assert_eq!(scale_channel(255, 255), 255);
    let pkts14 = encode_per_key_frame_8081(dev, feat, &frame14).unwrap();
    assert_eq!(pkts14.len(), 3);
    assert_eq!(pkts14[0].function_id(), 0x06);
    assert_eq!(&pkts14[0].payload()[..3], &[100, 50, 25]);
    assert_eq!(&pkts14[0].payload()[3..16], &keys14[..13]);
    assert_eq!(pkts14[1].function_id(), 0x06);
    assert_eq!(&pkts14[1].payload()[..6], &[100, 50, 25, 0x11, 0xFF, 0]);
    assert_eq!(pkts14[2].function_id(), 0x07);

    let mixed = PerKeyLightingFrame::new(
        vec![
            KeyLedColor::new(0x1A, RgbColor::new(255, 0, 0)).unwrap(),
            KeyLedColor::new(0x04, RgbColor::new(0, 255, 0)).unwrap(),
            KeyLedColor::new(0x16, RgbColor::new(255, 0, 0)).unwrap(),
            KeyLedColor::new(0x07, RgbColor::new(0, 0, 255)).unwrap(),
        ],
        100,
    )
    .unwrap();
    let mixed_pkts = encode_per_key_frame_8081(dev, feat, &mixed).unwrap();
    assert_eq!(mixed_pkts.len(), 3);
    assert_eq!(mixed_pkts[0].function_id(), 0x06);
    assert_eq!(
        &mixed_pkts[0].payload()[..6],
        &[255, 0, 0, 0x1A, 0x16, 0xFF]
    );
    assert_eq!(mixed_pkts[1].function_id(), 0x01);
    assert_eq!(
        &mixed_pkts[1].payload()[..9],
        &[0x04, 0, 255, 0, 0x07, 0, 0, 255, 0xFF]
    );
    assert_eq!(mixed_pkts[2].function_id(), 0x07);

    let empty = PerKeyLightingFrame {
        entries: Vec::new(),
        brightness: 100,
    };
    assert!(matches!(
        encode_per_key_frame_8081(dev, feat, &empty),
        Err(DomainError::Validation(_))
    ));

    let over_brightness = PerKeyLightingFrame {
        entries: vec![KeyLedColor::new(0x1A, RgbColor::new(10, 20, 30)).unwrap()],
        brightness: 101,
    };
    assert!(matches!(
        encode_per_key_frame_8081(dev, feat, &over_brightness),
        Err(DomainError::Validation(_))
    ));

    for invalid_key in [0x00, 0xFF] {
        let invalid_entry = KeyLedColor {
            key_code: invalid_key,
            color: RgbColor::new(10, 20, 30),
        };
        let invalid_frame = PerKeyLightingFrame {
            entries: vec![invalid_entry],
            brightness: 100,
        };
        assert!(matches!(
            encode_per_key_frame_8081(dev, feat, &invalid_frame),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            encode_small_frame_8081(dev, feat, &[invalid_entry]),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            encode_big_frame_8081(dev, feat, RgbColor::new(10, 20, 30), &[invalid_key]),
            Err(DomainError::Validation(_))
        ));
    }
}

#[test]
fn equalizer_8310_golden_wire_layouts_and_bounds_validation() {
    let dev = 0xFF;
    let feat = 0x06;

    // fn 0x00: getEqInfo
    let info_req = equalizer::encode_get_eq_info(dev, feat).unwrap();
    assert_eq!(info_req.report_id(), ReportId::Long);
    assert_eq!(info_req.function_id(), 0x00);
    assert_eq!(info_req.to_bytes().len(), 20);

    let sym_info =
        HidppPacket::new(ReportId::Long, dev, feat, 0x00, 0x0A, &[5, 12, 0x01, 0, 0]).unwrap();
    let parsed_sym = equalizer::decode_eq_info(&sym_info).unwrap();
    assert_eq!(parsed_sym.band_count, 5);
    assert_eq!(parsed_sym.db_min, -12);
    assert_eq!(parsed_sym.db_max, 12);
    assert_eq!(parsed_sym.capabilities.raw, 0x01);
    assert!(parsed_sym.capabilities.stored_as_gains);
    assert!(!parsed_sym.capabilities.stored_as_coefficients);

    let coeff_info =
        HidppPacket::new(ReportId::Long, dev, feat, 0x00, 0x0A, &[5, 12, 0x03, 0, 0]).unwrap();
    let parsed_coeff = equalizer::decode_eq_info(&coeff_info).unwrap();
    assert_eq!(parsed_coeff.capabilities.raw, 0x03);
    assert!(parsed_coeff.capabilities.stored_as_gains);
    assert!(parsed_coeff.capabilities.stored_as_coefficients);

    // Positive raw_min in 1..=24 is safely negated when db_range > 0.
    let pos_min =
        HidppPacket::new(ReportId::Long, dev, feat, 0x00, 0x0A, &[10, 12, 0, 12, 12]).unwrap();
    let parsed_pos = equalizer::decode_eq_info(&pos_min).unwrap();
    assert_eq!(parsed_pos.band_count, 10);
    assert_eq!(parsed_pos.db_min, -12);
    assert_eq!(parsed_pos.db_max, 12);

    // Explicit signed negative raw_min (-10 = 0xF6) and asymmetric max (+8).
    let neg_min = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x00,
        0x0A,
        &[5, 12, 0, (-10i8) as u8, 8],
    )
    .unwrap();
    let parsed_neg = equalizer::decode_eq_info(&neg_min).unwrap();
    assert_eq!(parsed_neg.db_min, -10);
    assert_eq!(parsed_neg.db_max, 8);

    // Reject invalid band count (0 or 16) and invalid bounds (db_min >= db_max).
    for bad in [
        [0, 12, 0, 0, 0],
        [16, 12, 0, 0, 0],
        [5, 0, 0, 0, 0],
        [5, 12, 0, 0, (-5i8) as u8],
    ] {
        let pkt = HidppPacket::new(ReportId::Long, dev, feat, 0x00, 0x0A, &bad).unwrap();
        assert!(equalizer::decode_eq_info(&pkt).is_err(), "bad info {bad:?}");
    }

    // fn 0x01: multi-page frequencies (10 bands = page 0 of 7 + page 7 of 3).
    let freqs_req = equalizer::encode_get_eq_frequencies(dev, feat, 7).unwrap();
    assert_eq!(freqs_req.function_id(), 0x01);
    assert_eq!(freqs_req.payload()[0], 7);
    let page1_resp = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x01,
        0x0A,
        &[
            0, 0x00, 32, 0x00, 64, 0x00, 125, 0x00, 250, 0x01, 0xF4, 0x03, 0xE8, 0x07, 0xD0,
        ],
    )
    .unwrap();
    assert_eq!(
        equalizer::decode_eq_frequencies(&page1_resp, 10).unwrap(),
        vec![32, 64, 125, 250, 500, 1000, 2000]
    );
    let page2_resp = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x01,
        0x0A,
        &[7, 0x0F, 0xA0, 0x1F, 0x40, 0x3E, 0x80],
    )
    .unwrap();
    assert_eq!(
        equalizer::decode_eq_frequencies(&page2_resp, 3).unwrap(),
        vec![4000, 8000, 16000]
    );

    let eq_info = HeadsetEqInfo::new(5, -12, 12, vec![64, 250, 1000, 4000, 16000]).unwrap();
    let levels_req = equalizer::encode_get_eq_levels(dev, feat).unwrap();
    assert_eq!(levels_req.function_id(), 0x02);
    assert_eq!(
        levels_req.payload()[0],
        equalizer::EqGainLocation::Ram.as_byte()
    );
    let eeprom_req =
        equalizer::encode_get_eq_levels_at(dev, feat, equalizer::EqGainLocation::Eeprom).unwrap();
    assert_eq!(eeprom_req.function_id(), 0x02);
    assert_eq!(eeprom_req.payload()[0], 0x00);

    let levels_resp = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x02,
        0x0A,
        &[(-6i8) as u8, (-1i8) as u8, 0, 4, 12],
    )
    .unwrap();
    assert_eq!(
        equalizer::decode_eq_levels(&levels_resp, &eq_info).unwrap(),
        vec![-6, -1, 0, 4, 12]
    );

    let bad_levels_resp = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x02,
        0x0A,
        &[(-13i8) as u8, 0, 0, 0, 0],
    )
    .unwrap();
    assert!(matches!(
        equalizer::decode_eq_levels(&bad_levels_resp, &eq_info),
        Err(DomainError::Validation(_))
    ));

    let cfg = HeadsetEqConfig::new(eq_info.clone(), vec![-3, 0, 2, 5, -12]).unwrap();
    let set_req = equalizer::encode_set_eq_levels(dev, feat, &cfg).unwrap();
    assert_eq!(set_req.function_id(), 0x03);
    assert_eq!(
        &set_req.payload()[..6],
        &[0x01, (-3i8) as u8, 0, 2, 5, (-12i8) as u8]
    );
    let set_ram = equalizer::encode_set_eq_levels_with_persistence(
        dev,
        feat,
        &cfg,
        equalizer::EqGainPersistence::Volatile,
    )
    .unwrap();
    assert_eq!(set_ram.payload()[0], 0x00);
    let set_eeprom = equalizer::encode_set_eq_levels_with_persistence(
        dev,
        feat,
        &cfg,
        equalizer::EqGainPersistence::NonVolatileOnly,
    )
    .unwrap();
    assert_eq!(set_eeprom.payload()[0], 0x02);

    // Preset clamping respects tighter device bounds.
    let tight = HeadsetEqInfo::new(5, -3, 3, vec![64, 250, 1000, 4000, 16000]).unwrap();
    assert_eq!(
        HeadsetEqPreset::BassBoost.gains_for(&tight),
        vec![3, 3, 0, 0, 0]
    );
    assert_eq!(HeadsetEqPreset::Flat.gains_for(&tight), vec![0, 0, 0, 0, 0]);
}

#[test]
fn auto_power_off_1f20_v2_golden_wire_layouts() {
    let dev = 0xFF;
    let feat = 0x03;

    let get_req = auto_power_off::encode_get_auto_power_off(dev, feat).unwrap();
    assert_eq!(get_req.report_id(), ReportId::Long);
    assert_eq!(get_req.function_id(), 0x01);

    let get_resp = HidppPacket::new(ReportId::Long, dev, feat, 0x01, 0x0A, &[30]).unwrap();
    let decoded = auto_power_off::decode_auto_power_off(&get_resp).unwrap();
    assert_eq!(decoded.as_minutes(), 30);
    assert!(!decoded.is_disabled());
    assert_eq!(decoded.to_string(), "30 min");

    let set_req =
        auto_power_off::encode_set_auto_power_off(dev, feat, AutoPowerOffTimeout::disabled())
            .unwrap();
    assert_eq!(set_req.report_id(), ReportId::Long);
    assert_eq!(set_req.function_id(), 0x02);
    assert_eq!(set_req.payload()[0], 0);
    assert_eq!(AutoPowerOffTimeout::disabled().to_string(), "Never");
}

#[test]
fn lift_off_distance_domain_round_trip() {
    for (byte, label, expected) in [
        (1, "low", LiftOffDistance::Low),
        (2, "medium", LiftOffDistance::Medium),
        (3, "high", LiftOffDistance::High),
    ] {
        assert_eq!(LiftOffDistance::from_wire_byte(byte).unwrap(), expected);
        assert_eq!(expected.as_wire_byte(), byte);
        assert_eq!(LiftOffDistance::parse(label).unwrap(), expected);
        assert_eq!(expected.to_string(), label);
    }
    assert!(LiftOffDistance::from_wire_byte(0).is_err());
    assert!(LiftOffDistance::from_wire_byte(4).is_err());
    assert!(LiftOffDistance::parse("ultra").is_err());
}

#[test]
fn lot_d_domain_validation_game_mode_fn_inversion_and_custom_theme() {
    let gm = GameModeConfig::new(
        GAME_MODE_WINDOWS | GAME_MODE_CAPS_LOCK,
        vec![0xE3, 0x39, 0xE3],
    )
    .unwrap();
    assert_eq!(gm.disabled_mask(), GAME_MODE_WINDOWS | GAME_MODE_CAPS_LOCK);
    assert_eq!(gm.disabled_usages(), &[0xE3, 0x39]);
    assert!(gm.is_enabled());
    assert!(!GameModeConfig::off().is_enabled());
    assert_eq!(
        GameModeConfig::windows_key_locked().disabled_mask(),
        GAME_MODE_WINDOWS
    );
    assert!(GameModeConfig::from_mask(0x20).is_err());
    assert!(GameModeConfig::from_usages(vec![0x04, 0x00]).is_err());

    let simple_fn = FnInversionState::simple(true);
    assert!(simple_fn.inverted);
    assert_eq!(simple_fn.host_index, None);
    assert_eq!(FnInversionState::CURRENT_HOST, 0xFF);
    let mh_fn = FnInversionState::multi_host(1, true, false, 0x03);
    assert_eq!(mh_fn.host_index, Some(1));
    assert_eq!(mh_fn.default_inverted, Some(false));
    assert_eq!(mh_fn.capabilities, Some(0x03));

    assert!(CustomPerKeyTheme::new("   ".into(), vec![]).is_err());
    assert!(CustomPerKeyTheme::new("a".repeat(65), vec![]).is_err());
    let theme = CustomPerKeyTheme::new(
        "  FPS Cyan  ".into(),
        vec![
            KeyLedColor::new(0x1A, RgbColor::new(255, 0, 0)).unwrap(),
            KeyLedColor::new(0x1A, RgbColor::new(0, 255, 255)).unwrap(),
        ],
    )
    .unwrap();
    assert_eq!(theme.name(), "FPS Cyan");
    assert_eq!(theme.len(), 1);
    assert_eq!(theme.entries()[0].color, RgbColor::new(0, 255, 255));
    assert_eq!(theme.to_frame(50).unwrap().brightness, 50);
    assert!(theme.to_frame(101).is_err());

    let mut too_many = Vec::new();
    for code in 1u8..=109 {
        too_many.push(KeyLedColor::new(code, RgbColor::new(1, 2, 3)).unwrap());
    }
    assert!(CustomPerKeyTheme::new("Too Big".into(), too_many).is_err());
}

#[test]
fn onboard_8100_button_bindings_exact_bytes_and_sector_patch_preserves_untouched() {
    let cases = [
        (
            OnboardButtonBinding::MouseButton(1u16 << 0),
            [0x80, 0x01, 0x00, 0x01],
        ),
        (
            OnboardButtonBinding::MouseButton(1u16 << 15),
            [0x80, 0x01, 0x80, 0x00],
        ),
        (
            OnboardButtonBinding::KeyCombo {
                modifiers: 0x03,
                usage: 0x06,
            },
            [0x80, 0x02, 0x03, 0x06],
        ),
        (
            OnboardButtonBinding::ConsumerControl(0x00CD),
            [0x80, 0x03, 0x00, 0xCD],
        ),
        (
            OnboardButtonBinding::ConsumerControl(0x00E2),
            [0x80, 0x03, 0x00, 0xE2],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_NEXT_DPI,
                profile: 0x00,
            },
            [0x90, 0x03, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_PREV_DPI,
                profile: 0x00,
            },
            [0x90, 0x04, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_CYCLE_DPI,
                profile: 0x00,
            },
            [0x90, 0x05, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_DEFAULT_DPI,
                profile: 0x00,
            },
            [0x90, 0x06, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_DPI_SHIFT,
                profile: 0x00,
            },
            [0x90, 0x07, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_NEXT_PROFILE,
                profile: 0x00,
            },
            [0x90, 0x08, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_PREV_PROFILE,
                profile: 0x00,
            },
            [0x90, 0x09, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_CYCLE_PROFILE,
                profile: 0x00,
            },
            [0x90, 0x0A, 0x00, 0x00],
        ),
        (
            OnboardButtonBinding::Special {
                code: SPECIAL_G_SHIFT,
                profile: 0x01,
            },
            [0x90, 0x0B, 0x00, 0x01],
        ),
        (
            OnboardButtonBinding::MacroPointer {
                page: 0x06,
                offset: 0x10,
            },
            [0x00, 0x06, 0x00, 0x10],
        ),
        (OnboardButtonBinding::Disabled, [0xFF, 0x00, 0x00, 0x00]),
    ];
    for (binding, wire) in cases {
        assert_eq!(encode_button_binding(binding).unwrap(), wire);
        assert_eq!(decode_button_binding(wire), Some(binding));
    }

    assert!(button_action_to_binding(&ButtonAction::MouseButton(0)).is_err());
    assert!(button_action_to_binding(&ButtonAction::MouseButton(17)).is_err());
    assert!(encode_button_binding(OnboardButtonBinding::MouseButton(0)).is_err());
    assert!(encode_button_binding(OnboardButtonBinding::Special {
        code: 0x02,
        profile: 0
    })
    .is_err());

    let desc = OnboardProfilesDescription {
        memory_model_id: 1,
        profile_format_id: PROFILE_FORMAT_G900,
        macro_format_id: 1,
        profile_count: 5,
        profile_count_oob: 1,
        button_count: 8,
        sector_count: 8,
        sector_size: 256,
        mechanical_layout: 0,
        various_info: 0,
    };
    let mut existing = vec![0x5Au8; 256];
    existing[0] = 1;
    existing[BUTTONS_OFFSET..BUTTONS_OFFSET + 4].copy_from_slice(&[0x80, 0x01, 0x00, 0x01]);
    update_sector_crc(&mut existing).unwrap();

    let mut profile = OnboardProfile::new(0, "Test".into());
    profile.button_mappings = vec![
        ButtonMapping::new(0x0053, ButtonAction::ConsumerControl(0x00E9), false),
        ButtonMapping::new(4, ButtonAction::DpiShift, false),
        ButtonMapping::new(5, ButtonAction::Disabled, false),
        ButtonMapping::new(
            6,
            ButtonAction::KeyCombo {
                modifiers: 0x01,
                usage: 0x06,
            },
            false,
        ),
        ButtonMapping::new(7, ButtonAction::ProfileCycle, false),
    ];

    let patched = patch_profile_sector(desc, &existing, &profile).unwrap();
    assert!(verify_sector_crc(&patched));
    assert_eq!(
        &patched[BUTTONS_OFFSET..BUTTONS_OFFSET + 4],
        &[0x80, 0x01, 0x00, 0x01]
    );
    assert_eq!(
        &patched[BUTTONS_OFFSET + 4..BUTTONS_OFFSET + 12],
        &existing[BUTTONS_OFFSET + 4..BUTTONS_OFFSET + 12]
    );
    assert_eq!(
        &patched[BUTTONS_OFFSET + 12..BUTTONS_OFFSET + 16],
        &[0x80, 0x03, 0x00, 0xE9]
    );
    assert_eq!(
        &patched[BUTTONS_OFFSET + 16..BUTTONS_OFFSET + 20],
        &[0x90, 0x07, 0x00, 0x00]
    );
    assert_eq!(
        &patched[BUTTONS_OFFSET + 20..BUTTONS_OFFSET + 24],
        &[0xFF, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        &patched[BUTTONS_OFFSET + 24..BUTTONS_OFFSET + 28],
        &[0x80, 0x02, 0x01, 0x06]
    );
    assert_eq!(
        &patched[BUTTONS_OFFSET + 28..BUTTONS_OFFSET + 32],
        &[0x90, 0x0A, 0x00, 0x00]
    );
    assert_eq!(&patched[96..254], &existing[96..254]);

    let decoded = decode_profile_sector(0, desc, &patched);
    assert!(decoded.button_mappings.contains(&ButtonMapping::new(
        0x0053,
        ButtonAction::ConsumerControl(0x00E9),
        false
    )));
    assert!(decoded.button_mappings.contains(&ButtonMapping::new(
        0x0056,
        ButtonAction::DpiShift,
        false
    )));
    assert!(decoded.button_mappings.contains(&ButtonMapping::new(
        0x00FD,
        ButtonAction::Disabled,
        false
    )));

    let g502x_desc = OnboardProfilesDescription {
        profile_format_id: PROFILE_FORMAT_G502X,
        ..desc
    };
    assert!(patch_profile_sector(g502x_desc, &existing, &profile).is_ok());

    let g915_desc = OnboardProfilesDescription {
        profile_format_id: PROFILE_FORMAT_G915,
        ..desc
    };
    assert!(matches!(
        patch_profile_sector(g915_desc, &existing, &profile),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn onboard_8100_macro_bytecode_exact_opcodes_and_guards() {
    let steps = vec![
        MacroStep::DelayMs(0x012C),
        MacroStep::MouseDown(1),
        MacroStep::MouseUp(5),
        MacroStep::KeyDown(0x04),
        MacroStep::KeyUp(0x04),
        MacroStep::ConsumerDown(0x00CD),
        MacroStep::ConsumerUp(0x00CD),
    ];
    let wire = onboard_macros::encode_macro_bytecode(&steps).unwrap();
    assert_eq!(
        wire,
        vec![
            0x40, 0x01, 0x2C, 0x41, 0x00, 0x01, 0x42, 0x00, 0x10, 0x43, 0x04, 0x44, 0x04, 0x45,
            0x00, 0xCD, 0x46, 0x00, 0xCD, 0xFF,
        ]
    );
    assert_eq!(onboard_macros::decode_macro_bytecode(&wire).unwrap(), steps);

    assert!(onboard_macros::encode_macro_bytecode(&[MacroStep::MouseDown(0)]).is_err());
    assert!(onboard_macros::encode_macro_bytecode(&[MacroStep::MouseUp(17)]).is_err());
    assert!(onboard_macros::decode_macro_bytecode(&[0x40, 0x01]).is_err());
    assert!(onboard_macros::decode_macro_bytecode(&[0x43]).is_err());
    assert!(onboard_macros::decode_macro_bytecode(&[0x55, 0xFF]).is_err());
    assert!(onboard_macros::decode_macro_bytecode(&[0x43, 0x04]).is_err());
    assert!(onboard_macros::decode_macro_bytecode(&[0x41, 0x00, 0x03, 0xFF]).is_err());

    let desc = OnboardProfilesDescription {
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
    let sector = onboard_macros::encode_macro_sector(desc, &steps).unwrap();
    assert_eq!(sector.len(), 256);
    assert!(verify_sector_crc(&sector));
    assert_eq!(
        onboard_macros::decode_macro_sector(desc, &sector).unwrap(),
        steps
    );

    let mut bad_crc = sector.clone();
    bad_crc[0] ^= 0x01;
    assert!(matches!(
        onboard_macros::decode_macro_sector(desc, &bad_crc),
        Err(DomainError::ReadOnlyMode { .. })
    ));

    let unsupported_macro_desc = OnboardProfilesDescription {
        macro_format_id: 2,
        ..desc
    };
    assert!(matches!(
        onboard_macros::validate_macro_sector_write(unsupported_macro_desc, 6),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        onboard_macros::encode_macro_sector(unsupported_macro_desc, &steps),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        onboard_macros::validate_macro_sector_write(desc, 0),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        onboard_macros::validate_macro_sector_write(desc, 5),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        onboard_macros::validate_macro_sector_write(desc, 8),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    let zero_profiles_desc = OnboardProfilesDescription {
        profile_count: 0,
        ..desc
    };
    assert!(matches!(
        onboard_macros::validate_macro_sector_write(zero_profiles_desc, 1),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(onboard_macros::validate_macro_sector_write(desc, 6).is_ok());

    let oversized = vec![MacroStep::DelayMs(10); 90];
    assert!(onboard_macros::encode_macro_sector(desc, &oversized).is_err());
}

#[test]
fn disable_keys_4521_4522_and_fn_inversion_40a0_40a2_40a3_exact_frames() {
    let dev = 0x02;
    let feat = 0x0A;

    let caps_4521_req = disable_keys::encode_get_capabilities_4521(dev, feat).unwrap();
    assert_eq!(caps_4521_req.function_id(), 0x00);
    let caps_4521_resp = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x00,
        0x0A,
        &[GAME_MODE_CAPS_LOCK | GAME_MODE_WINDOWS],
    )
    .unwrap();
    assert_eq!(
        disable_keys::decode_capabilities_4521(&caps_4521_resp).unwrap(),
        0x11
    );

    let set_4521 = disable_keys::encode_set_disabled_keys_4521(dev, feat, 0x10, 0x1F).unwrap();
    assert_eq!(set_4521.function_id(), 0x02);
    assert_eq!(set_4521.payload()[0], 0x10);
    assert!(matches!(
        disable_keys::encode_set_disabled_keys_4521(dev, feat, 0x10, 0x0F),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert_eq!(
        disable_keys::mask_to_hid_usages(
            GAME_MODE_CAPS_LOCK
                | GAME_MODE_NUM_LOCK
                | GAME_MODE_SCROLL_LOCK
                | GAME_MODE_INSERT
                | GAME_MODE_WINDOWS
        ),
        vec![0x39, 0x53, 0x47, 0x49, 0xE3, 0xE7]
    );
    assert_eq!(
        disable_keys::hid_usages_to_mask(&[0x39, 0xE3]).unwrap(),
        GAME_MODE_CAPS_LOCK | GAME_MODE_WINDOWS
    );
    assert!(disable_keys::hid_usages_to_mask(&[0x04]).is_err());

    let usages_18: Vec<u8> = (0x04..0x16).collect();
    let disable_pkts = disable_keys::encode_disable_keys_4522(dev, feat, &usages_18, 20).unwrap();
    assert_eq!(disable_pkts.len(), 2);
    assert_eq!(disable_pkts[0].function_id(), 0x01);
    assert_eq!(disable_pkts[0].payload(), &usages_18[..16]);
    assert_eq!(&disable_pkts[1].payload()[..2], &usages_18[16..]);
    assert!(disable_pkts[1].payload()[2..].iter().all(|&b| b == 0));

    let enable_pkts = disable_keys::encode_enable_keys_4522(dev, feat, &[0xE3, 0xE7]).unwrap();
    assert_eq!(enable_pkts.len(), 1);
    assert_eq!(enable_pkts[0].function_id(), 0x02);
    assert_eq!(&enable_pkts[0].payload()[..2], &[0xE3, 0xE7]);
    assert!(enable_pkts[0].payload()[2..].iter().all(|&b| b == 0));

    let enable_all = disable_keys::encode_enable_all_keys_4522(dev, feat).unwrap();
    assert_eq!(enable_all.function_id(), 0x03);
    assert!(enable_all.payload().iter().all(|&b| b == 0));

    assert!(disable_keys::encode_disable_keys_4522(dev, feat, &[0x00], 10).is_err());
    assert!(disable_keys::encode_enable_keys_4522(dev, feat, &[0x04, 0x00]).is_err());
    assert!(disable_keys::encode_disable_keys_4522(dev, feat, &usages_18, 16).is_err());

    let fn_get = fn_inversion::encode_get_fn_inversion(dev, feat).unwrap();
    assert_eq!(fn_get.function_id(), 0x00);
    let fn_resp = HidppPacket::new(ReportId::Long, dev, feat, 0x00, 0x0A, &[0x01]).unwrap();
    assert_eq!(
        fn_inversion::decode_fn_inversion(&fn_resp).unwrap(),
        FnInversionState::simple(true)
    );
    let fn_set = fn_inversion::encode_set_fn_inversion(dev, feat, true).unwrap();
    assert_eq!(fn_set.function_id(), 0x01);
    assert_eq!(fn_set.payload()[0], 0x01);

    let mh_get =
        fn_inversion::encode_get_fn_inversion_multi_host(dev, feat, fn_inversion::HOST_CURRENT)
            .unwrap();
    assert_eq!(mh_get.function_id(), 0x00);
    assert_eq!(mh_get.payload()[0], 0xFF);
    let mh_resp = HidppPacket::new(
        ReportId::Long,
        dev,
        feat,
        0x00,
        0x0A,
        &[0x01, 0x01, 0x00, 0x03],
    )
    .unwrap();
    assert_eq!(
        fn_inversion::decode_fn_inversion_multi_host(&mh_resp).unwrap(),
        FnInversionState::multi_host(1, true, false, 0x03)
    );
    let mh_set = fn_inversion::encode_set_fn_inversion_multi_host(dev, feat, 0x01, false).unwrap();
    assert_eq!(mh_set.function_id(), 0x01);
    assert_eq!(&mh_set.payload()[..2], &[0x01, 0x00]);
}

#[test]
fn pro_x_wired_usb_stays_wired_usb_even_without_usb_flag_or_with_bt_flag() {
    for flags in [0x0000, TRANSPORT_BLUETOOTH, TRANSPORT_BLE, TRANSPORT_EQUAD] {
        let mut mock = MockTransport::g_pro_x_headset();
        mock.state_mut().device_index = 0xFF;
        mock.state_mut().hw_transport_flags = flags;
        mock.state_mut().hw_unit_id = [0xA1, 0xB2, 0xC3, 0xD4];
        let mut session = DeviceSession::new(mock);
        session.discover().expect("discover");
        let info = session.identify_device();
        assert_eq!(
            info.connection_mode,
            ConnectionMode::WiredUsb,
            "046D:0AAA at 0xFF with transport_flags=0x{flags:04X} must remain WiredUsb"
        );
        assert!(info
            .supported_connections
            .contains(&ConnectionMode::WiredUsb));
        let debug_info = format!("{info:?}");
        assert!(!debug_info.to_ascii_uppercase().contains("A1B2C3D4"));
        assert!(!debug_info.to_ascii_lowercase().contains("a1b2c3d4"));
    }
}

#[test]
fn wireless_headset_dongle_at_ff_reports_lightspeed_and_hides_unit_id() {
    let mut mock = MockTransport::g_pro_x_headset();
    mock.state_mut().info.usb_id = UsbId::logitech(0x0ABA);
    mock.state_mut().device_index = 0xFF;
    mock.state_mut().hw_transport_flags = TRANSPORT_USB | TRANSPORT_EQUAD;
    mock.state_mut().hw_unit_id = [0xFE, 0xED, 0xFA, 0xCE];
    let mut session = DeviceSession::new(mock);
    session.discover().expect("discover");
    let info = session.identify_device();
    assert_eq!(info.connection_mode, ConnectionMode::Lightspeed);
    let debug_info = format!("{info:?}");
    let display_mode = format!("{}", info.connection_mode);
    assert!(!debug_info.to_ascii_uppercase().contains("FEEDFACE"));
    assert!(!display_mode.to_ascii_uppercase().contains("FEEDFACE"));
    assert!(is_headset_wireless_dongle(UsbId::logitech(0x0ABA)));
    assert!(!is_headset_wireless_dongle(UsbId::logitech(0x0AAA)));
    assert!(!is_headset_wireless_dongle(UsbId::new(0x1234, 0x0ABA)));
}

#[test]
fn ephemeral_dedup_fingerprint_distinguishes_unit_model_and_name_without_exposing_unit_id() {
    let make_info = |unit: [u8; 4], model: [u8; 6], ext: u8| {
        let mut p = [0u8; 14];
        p[0] = 2;
        p[1..5].copy_from_slice(&unit);
        p[5..7].copy_from_slice(&[0x00, 0x0C]);
        p[7..13].copy_from_slice(&model);
        p[13] = ext;
        HidppPacket::new(ReportId::Long, 0x01, 0x04, 0x00, 0x0A, &p).expect("pkt")
    };

    let salt = std::collections::hash_map::RandomState::new();
    let a = make_info([0xDE, 0xAD, 0xBE, 0xEF], [0x40, 0x93, 0, 0, 0, 0], 0);
    let b_same = make_info([0xDE, 0xAD, 0xBE, 0xEF], [0x40, 0x93, 0, 0, 0, 0], 0);
    let c_diff_unit = make_info([0x11, 0x22, 0x33, 0x44], [0x40, 0x93, 0, 0, 0, 0], 0);
    let d_diff_model = make_info([0xDE, 0xAD, 0xBE, 0xEF], [0x40, 0xB6, 0, 0, 0, 0], 0);

    let fp_a = ephemeral_dedup_fingerprint(&a, Some("PRO X"), &salt).expect("fp a");
    let fp_b = ephemeral_dedup_fingerprint(&b_same, Some(" PRO X "), &salt).expect("fp b");
    let fp_c = ephemeral_dedup_fingerprint(&c_diff_unit, Some("PRO X"), &salt).expect("fp c");
    let fp_d = ephemeral_dedup_fingerprint(&d_diff_model, Some("PRO X"), &salt).expect("fp d");
    let fp_e = ephemeral_dedup_fingerprint(&a, Some("PRO X 2"), &salt).expect("fp e");

    assert_eq!(fp_a, fp_b);
    assert_ne!(fp_a, fp_c);
    assert_ne!(fp_a, fp_d);
    assert_ne!(fp_a, fp_e);
    assert_ne!(fp_a, u64::from(0xDEADBEEFu32));
}
