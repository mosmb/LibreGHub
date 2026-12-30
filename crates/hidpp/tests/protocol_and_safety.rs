//! Integration tests covering HID++ 2.0 protocol codecs, priority devices, and safety invariants.

use domain::{
    AutoPowerOffTimeout, ButtonAction, ButtonMapping, DeviceCapability, DomainError, DpiConfig,
    DpiStage, GameModeConfig, HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset, KeyLedColor,
    LiftOffDistance, LightingConfig, LightingEffect, MacroStep, OnboardBackupStore, OnboardProfile,
    PerKeyLightingFrame, PerKeyPreset, PollingRate, ProfileBackup, RgbColor, SidetoneLevel, UsbId,
    GAME_MODE_CAPS_LOCK, GAME_MODE_WINDOWS,
};
use hidpp::{
    DeviceCatalog, DeviceSession, FeatureId, FeatureSafetyPolicy, HidppPacket, MockTransport,
    ProtocolVersion, ReportId,
};

#[derive(Default)]
struct RecordingBackupStore {
    backups: Vec<ProfileBackup>,
    fail_with: Option<String>,
}

impl OnboardBackupStore for RecordingBackupStore {
    fn save_backup(&mut self, backup: &ProfileBackup) -> Result<(), DomainError> {
        if let Some(reason) = self.fail_with.take() {
            return Err(DomainError::BackupFailed(reason));
        }
        self.backups.push(backup.clone());
        Ok(())
    }

    fn list_backups(&self, device_id: &str) -> Result<Vec<ProfileBackup>, DomainError> {
        Ok(self
            .backups
            .iter()
            .filter(|b| b.device_id == device_id)
            .cloned()
            .collect())
    }

    fn latest_backup(
        &self,
        device_id: &str,
        slot: u8,
    ) -> Result<Option<ProfileBackup>, DomainError> {
        Ok(self
            .backups
            .iter()
            .rev()
            .find(|b| b.device_id == device_id && b.slot == slot)
            .cloned())
    }
}

#[test]
fn device_catalog_contains_priority_v1_devices_and_receivers() {
    let devices = DeviceCatalog::priority_v1_devices();
    assert_eq!(devices.len(), 3);

    let mouse = DeviceCatalog::find_by_usb_id(UsbId::logitech(0xC547)).expect("mouse receiver");
    assert_eq!(mouse.name, "Logitech G PRO X LIGHTSPEED");

    let keyboard = DeviceCatalog::find_by_usb_id(UsbId::logitech(0xC357)).expect("keyboard USB");
    assert_eq!(keyboard.name, "Logitech G915 X LIGHTSPEED TKL");

    let headset = DeviceCatalog::find_by_usb_id(UsbId::logitech(0x0AAA)).expect("headset DAC");
    assert_eq!(headset.name, "Logitech G PRO X");
}

#[test]
fn device_catalog_supports_all_43_verified_models_and_round_trip_lookups() {
    use std::collections::HashSet;

    let all = DeviceCatalog::all_supported_devices();
    assert_eq!(all.len(), 43);

    let mut seen_ids = HashSet::new();
    for dev in &all {
        assert!(dev.usb_id.is_logitech(), "non-Logitech VID for {}", dev.id);
        assert!(seen_ids.insert(dev.id.clone()), "duplicate id {}", dev.id);

        let by_usb = DeviceCatalog::find_by_usb_id(dev.usb_id)
            .unwrap_or_else(|| panic!("missing find_by_usb_id for {}", dev.id));
        assert_eq!(by_usb.id, dev.id);

        let by_name = DeviceCatalog::find_by_name(&dev.name)
            .unwrap_or_else(|| panic!("missing find_by_name for {}", dev.name));
        assert_eq!(by_name.id, dev.id, "name lookup mismatch for {}", dev.name);
    }

    for (pid, expected_id) in [
        (0xC087, "g703-hero"),
        (0xC086, "g903-hero"),
        (0xC09D, "g203-lightsync"),
        (0xC084, "g203-lightsync"),
        (0x0AA7, "g-pro-x-headset"),
        (0x0AFE, "g733-lightspeed"),
        (0x0B1F, "g733-lightspeed"),
    ] {
        let matched = DeviceCatalog::find_by_usb_id(UsbId::logitech(pid)).expect("alias pid");
        assert_eq!(matched.id, expected_id);
    }

    for (wpid, expected_id) in [
        ("4093", "g-pro-x-lightspeed"),
        ("409300000000", "g-pro-x-lightspeed"),
        ("40A9", "g-pro-x-superlight-2"),
        ("4079", "g-pro-wireless"),
        ("4099", "g502-x-plus"),
        ("409f", "g502-x-lightspeed"),
        ("407F", "g502-lightspeed"),
        ("4074", "g305-lightspeed"),
        ("4086", "g703-hero"),
        ("4070", "g703-hero"),
        ("4087", "g903-hero"),
        ("4067", "g903-hero"),
        ("408E", "g915-tkl"),
        ("40B4", "g515-lightspeed-tkl"),
        ("40B5", "g915-x-lightspeed"),
        ("40B6", "g915-x-lightspeed-tkl"),
    ] {
        let matched = DeviceCatalog::find_by_model_id_hex(wpid).expect("wpid lookup");
        assert_eq!(matched.id, expected_id, "WPID {wpid}");
    }
    assert!(DeviceCatalog::find_by_model_id_hex("B378").is_none());
    assert!(DeviceCatalog::find_by_model_id_hex("0000").is_none());
    assert!(DeviceCatalog::find_by_model_id_hex("ZZ").is_none());

    for (name, expected_id) in [
        ("PRO X SUPERLIGHT", "g-pro-x-lightspeed"),
        ("PRO X SUPERLIGHT 2", "g-pro-x-superlight-2"),
        ("G502 HERO", "g502-hero"),
        ("G502 X", "g502-x"),
        ("G502 X LIGHTSPEED", "g502-x-lightspeed"),
        ("G502 X Wireless", "g502-x-lightspeed"),
        ("G502 X PLUS", "g502-x-plus"),
        ("G915", "g915-lightspeed"),
        ("G915 TKL", "g915-tkl"),
        ("G915 X", "g915-x-lightspeed"),
        ("G915 X LIGHTSPEED TKL", "g915-x-lightspeed-tkl"),
        ("G915 X LS TKL", "g915-x-lightspeed-tkl"),
        ("G915 X Wireless TKL", "g915-x-lightspeed-tkl"),
        ("G PRO X", "g-pro-x-headset"),
        ("PRO X Wireless Gaming Headset", "g-pro-x-headset"),
        ("PRO X 2 LIGHTSPEED", "g-pro-x-2-lightspeed"),
    ] {
        let matched = DeviceCatalog::find_by_name(name).expect("name disambiguation");
        assert_eq!(matched.id, expected_id, "name '{name}'");
    }

    assert_eq!(
        DeviceCatalog::find_by_name_and_kind("PRO X", Some(domain::DeviceKind::Mouse))
            .unwrap()
            .id,
        "g-pro-x-lightspeed"
    );
    assert_eq!(
        DeviceCatalog::find_by_name_and_kind("PRO X", Some(domain::DeviceKind::Headset))
            .unwrap()
            .id,
        "g-pro-x-headset"
    );
    assert_eq!(
        DeviceCatalog::find_by_name_and_kind("PRO X 2", Some(domain::DeviceKind::Mouse))
            .unwrap()
            .id,
        "g-pro-x-superlight-2"
    );
    assert_eq!(
        DeviceCatalog::find_by_name_and_kind("PRO X 2", Some(domain::DeviceKind::Headset))
            .unwrap()
            .id,
        "g-pro-x-2-lightspeed"
    );

    let pro_x_2 = DeviceCatalog::find_by_usb_id(UsbId::logitech(0x0AF7)).expect("G PRO X 2");
    assert_eq!(pro_x_2.id, "g-pro-x-2-lightspeed");
    assert!(pro_x_2
        .read_only_reason
        .as_deref()
        .is_some_and(|r| r.contains("Centurion")));
}

#[test]
fn mouse_roundtrip_dpi_8khz_polling_and_buttons() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    session.discover().expect("discover mouse");

    assert_eq!(
        session.read_device_name().expect("device name"),
        "Logitech G PRO X LIGHTSPEED"
    );
    assert_eq!(session.read_battery().expect("battery").percentage, 87);

    let target_dpi = DpiStage::new(0, 1600, 1200).expect("valid dpi");
    session.set_dpi(target_dpi).expect("set extended dpi");
    let read_back = session.read_dpi().expect("read dpi");
    assert_eq!(read_back.current(), Some(target_dpi));

    session
        .set_polling_rate(PollingRate::Hz8000)
        .expect("set 8 kHz polling");
    assert_eq!(
        session.read_polling_rate().expect("read polling"),
        PollingRate::Hz8000
    );

    let mapping = ButtonMapping::new(0x0053, ButtonAction::DpiCycle, true);
    session.set_button_mapping(&mapping).expect("remap button");
    assert!(session
        .transport()
        .state()
        .button_mappings
        .contains_key(&0x0053));
}

#[test]
fn legacy_polling_feature_rejects_8khz() {
    let mut mock = MockTransport::g_pro_x_lightspeed();
    mock.state_mut()
        .features
        .retain(|&fid| fid != FeatureId::EXTENDED_REPORT_RATE);

    let mut session = DeviceSession::new(mock);
    session.discover().expect("discover mouse");

    let err = session
        .set_polling_rate(PollingRate::Hz8000)
        .expect_err("8 kHz must fail without 0x8061");
    assert!(matches!(err, DomainError::UnsupportedFeature(_)));

    session
        .set_polling_rate(PollingRate::Hz500)
        .expect("500 Hz works on 0x8060");
    assert_eq!(
        session.read_polling_rate().expect("read rate"),
        PollingRate::Hz500
    );
}

#[test]
fn keyboard_roundtrip_lightsync_rgb_and_headset_sidetone() {
    let mut kb_session = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb_session.discover().expect("discover keyboard");
    let lighting = LightingConfig::new(
        1,
        LightingEffect::Static {
            color: RgbColor::new(0, 184, 252),
        },
        80,
    )
    .expect("valid lighting");
    kb_session.set_lighting(&lighting).expect("set RGB");
    assert!(kb_session.transport().has_lighting_zone(&lighting));

    let mut hs_session = DeviceSession::new(MockTransport::g_pro_x_headset());
    hs_session.discover().expect("discover headset");
    assert_eq!(
        hs_session
            .read_sidetone()
            .expect("read sidetone")
            .as_percent(),
        40
    );
    let target = SidetoneLevel::new(75).expect("valid sidetone");
    hs_session.set_sidetone(target).expect("set sidetone");
    assert_eq!(
        hs_session
            .read_sidetone()
            .expect("read updated")
            .as_percent(),
        75
    );
}

#[test]
fn safety_packet_length_validation_enforces_exact_wire_sizes() {
    for report in [ReportId::Short, ReportId::Long, ReportId::VeryLong] {
        let ok = HidppPacket::new(report, 0x01, 0x00, 0x01, 0x0A, &[1, 2, 3]).expect("valid");
        let wire = ok.to_bytes();
        assert_eq!(wire.len(), report.frame_len());
        assert_eq!(HidppPacket::from_bytes(&wire).expect("roundtrip"), ok);

        let mut too_short = wire.clone();
        too_short.pop();
        assert!(matches!(
            HidppPacket::from_bytes(&too_short),
            Err(DomainError::InvalidPacketLength { .. })
        ));

        let mut too_long = wire;
        too_long.push(0x00);
        assert!(matches!(
            HidppPacket::from_bytes(&too_long),
            Err(DomainError::InvalidPacketLength { .. })
        ));
    }

    let oversized = [0u8; 4];
    assert!(matches!(
        HidppPacket::new(ReportId::Short, 0x01, 0x00, 0x00, 0x0A, &oversized),
        Err(DomainError::InvalidPacketLength {
            expected: 3,
            actual: 4
        })
    ));
}

#[test]
fn safety_onboard_write_reads_and_backs_up_before_emitting_write_frame() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    session.discover().expect("discover");
    session.transport_mut().clear_recorded_requests();

    let mut store = RecordingBackupStore::default();
    let mut updated = OnboardProfile::new(0, "Competitive".into());
    updated.dpi = Some(DpiConfig::new(0, vec![DpiStage::symmetric(0, 1600).unwrap()]).unwrap());
    updated.polling_rate = Some(PollingRate::Hz4000);

    let backup = session
        .write_onboard_profile(&updated, &mut store, 1_700_000_000)
        .expect("onboard write with backup");

    assert_eq!(backup.slot, 0);
    assert_eq!(backup.captured_at_epoch_secs, 1_700_000_000);
    assert_eq!(backup.profile.dpi.unwrap().current().unwrap().x, 800);
    assert_eq!(store.list_backups("g-pro-x-lightspeed").unwrap().len(), 1);

    // 0x8100 sector-based sequence:
    // fn 0 (getProfilesDescription), 16x fn 5 (256-byte pre-write sector read),
    // 0x8061 fn 1 (validate 4 kHz support),
    // fn 6 (memoryAddrWrite), 16x fn 7 (memoryWrite), fn 8 (memoryWriteEnd),
    // 16x fn 5 (mandatory post-write readback verification),
    // 0x8061 fn 3 (apply 4 kHz via ExtendedReportRate).
    let requests = session.transport().recorded_requests();
    let onboard_idx = session
        .features()
        .index_of(FeatureId::ONBOARD_PROFILES)
        .expect("onboard feature index");
    let onboard_fns: Vec<u8> = requests
        .iter()
        .filter(|r| r.feature_index() == onboard_idx)
        .map(HidppPacket::function_id)
        .collect();
    assert_eq!(onboard_fns[0], 0x00);
    assert_eq!(onboard_fns[1..17], [0x05; 16]);
    assert_eq!(onboard_fns[17], 0x06);
    assert_eq!(onboard_fns[18..34], [0x07; 16]);
    assert_eq!(onboard_fns[34], 0x08);
    assert_eq!(onboard_fns[35..51], [0x05; 16]);
    assert_eq!(onboard_fns.len(), 51);

    let (_, stored_after) = session.read_onboard_profile(0).expect("read after write");
    assert_eq!(stored_after.dpi.unwrap().current().unwrap().x, 1600);
    assert_eq!(
        session.read_polling_rate().expect("4kHz applied"),
        PollingRate::Hz4000
    );
}

#[test]
fn safety_onboard_write_aborts_with_zero_writes_if_backup_fails() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    session.discover().expect("discover");
    session.transport_mut().clear_recorded_requests();

    let mut store = RecordingBackupStore {
        backups: Vec::new(),
        fail_with: Some("disk full".into()),
    };
    let mut updated = OnboardProfile::new(0, "ShouldNotWrite".into());
    updated.dpi = Some(DpiConfig::new(0, vec![DpiStage::symmetric(0, 3200).unwrap()]).unwrap());

    let err = session
        .write_onboard_profile(&updated, &mut store, 1_700_000_001)
        .expect_err("must abort when backup fails");
    assert!(matches!(err, DomainError::BackupFailed(_)));

    // Only description (fn 0) + 16x read (fn 5) ran; NO write frames (fn 6/7/8) were emitted.
    let requests = session.transport().recorded_requests();
    let onboard_idx = session
        .features()
        .index_of(FeatureId::ONBOARD_PROFILES)
        .expect("onboard feature index");
    let onboard_fns: Vec<u8> = requests
        .iter()
        .filter(|r| r.feature_index() == onboard_idx)
        .map(HidppPacket::function_id)
        .collect();
    assert_eq!(onboard_fns[0], 0x00);
    assert!(onboard_fns[1..].iter().all(|&f| f == 0x05));
    assert_eq!(onboard_fns.len(), 17);

    let (_, still_original) = session.read_onboard_profile(0).expect("read unchanged");
    assert_eq!(still_original.dpi.unwrap().current().unwrap().x, 800);
}

#[test]
fn safety_unrecognized_and_update_feature_ids_fail_closed_read_only() {
    let blocked_ids = [
        0x00C0u16, 0x00C2, 0x00C3, 0x00D0, 0x00D1, 0x00D9, 0x1800, 0x1855, 0x18FF, 0x1E00, 0x1E22,
        0x1EFF, 0xBEEF,
    ];
    for raw in blocked_ids {
        let fid = FeatureId(raw);
        if raw != 0xBEEF {
            assert!(
                FeatureSafetyPolicy::is_explicitly_forbidden(fid),
                "expected {fid} to be explicitly forbidden"
            );
            assert!(matches!(
                FeatureSafetyPolicy::require_readable(fid),
                Err(DomainError::ReadOnlyMode { .. })
            ));
        }
        assert!(!FeatureSafetyPolicy::is_readable(fid));
        assert!(!FeatureSafetyPolicy::is_writable(fid));

        let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
        session.discover().expect("discover");
        session.transport_mut().clear_recorded_requests();

        let err = session
            .write_feature_checked(fid, ReportId::Long, 0x01, &[0x01])
            .expect_err("blocked feature must fail closed");
        assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
        assert!(session.is_read_only());
        assert!(session.transport().recorded_requests().is_empty());

        let follow_up = session
            .set_polling_rate(PollingRate::Hz1000)
            .expect_err("session remains read-only after safety trip");
        assert!(matches!(follow_up, DomainError::ReadOnlyMode { .. }));
        assert!(session.transport().recorded_requests().is_empty());
    }
}

#[test]
fn safety_onboard_wire_encoder_blocks_sector_zero_and_rom_sectors() {
    assert!(matches!(
        hidpp::codec::onboard_profiles::encode_memory_addr_write(0x01, 0x05, 0, 0, 256),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    for rom_sector in [0x0100u16, 0x0101, 0xFFFF] {
        assert!(matches!(
            hidpp::codec::onboard_profiles::encode_memory_addr_write(
                0x01, 0x05, rom_sector, 0, 256
            ),
            Err(DomainError::ReadOnlyMode { .. })
        ));
    }
    let valid = hidpp::codec::onboard_profiles::encode_memory_addr_write(0x01, 0x05, 1, 0, 256)
        .expect("sector 1 allowed");
    assert_eq!(valid.function_id(), 0x06);
}

#[test]
fn safety_eng_hidden_and_obsolete_feature_flags_block_writes_with_zero_tx() {
    struct FlaggedFeatureTransport {
        inner: MockTransport,
        flag_mask: u8,
        target_feature: FeatureId,
    }

    impl hidpp::HidTransport for FlaggedFeatureTransport {
        fn device_info(&self) -> &domain::DeviceInfo {
            self.inner.device_info()
        }

        fn device_index(&self) -> u8 {
            self.inner.device_index()
        }

        fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
            let resp = self.inner.exchange(request)?;
            if request.feature_index() == 0x01 && request.function_id() == 0x01 {
                let p = resp.payload();
                if p.len() >= 4 {
                    let fid = FeatureId(u16::from_be_bytes([p[0], p[1]]));
                    if fid == self.target_feature {
                        let mut patched = p.to_vec();
                        patched[2] |= self.flag_mask;
                        return HidppPacket::new_exact(
                            resp.report_id(),
                            resp.device_index(),
                            resp.feature_index(),
                            resp.function_id(),
                            resp.software_id(),
                            &patched,
                        );
                    }
                }
            }
            Ok(resp)
        }
    }

    for flag in [
        hidpp::feature_entry::FEATURE_FLAG_ENG_HIDDEN,
        hidpp::feature_entry::FEATURE_FLAG_OBSOLETE,
    ] {
        let mut inner = MockTransport::g_pro_x_lightspeed();
        inner.state_mut().features = vec![
            FeatureId::FEATURE_SET,
            FeatureId::REPORT_RATE,
            FeatureId::EXTENDED_REPORT_RATE,
        ];
        let mut session = DeviceSession::new(FlaggedFeatureTransport {
            inner,
            flag_mask: flag,
            target_feature: FeatureId::EXTENDED_REPORT_RATE,
        });
        session.discover().expect("discover");
        session.transport_mut().inner.clear_recorded_requests();

        let err = session
            .set_polling_rate(PollingRate::Hz1000)
            .expect_err("flagged feature write must fail closed");
        assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
        assert!(session.is_read_only());
        assert!(session.transport().inner.recorded_requests().is_empty());
    }
}

#[test]
fn safety_legacy_protocol_and_undiscovered_writes_fail_closed() {
    let mut pre_discover = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    let err = pre_discover
        .set_dpi(DpiStage::symmetric(0, 1600).unwrap())
        .expect_err("write before discover must fail closed");
    assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
    assert!(pre_discover.is_read_only());

    let mut legacy = MockTransport::g_pro_x_lightspeed();
    legacy.state_mut().protocol_version = ProtocolVersion::new(1, 0);
    let mut legacy_session = DeviceSession::new(legacy);
    let err = legacy_session
        .discover()
        .expect_err("HID++ 1.0 must fail closed");
    assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
    assert!(legacy_session.is_read_only());
}

#[test]
fn error_frames_hidpp20_and_hidpp10_match_wire_spec_end_to_end() {
    // 1. HID++ 2.0 error frame (0xFF): [0x10, dev, 0xFF, feat_idx, (fn<<4)|sw, err_code, 0x00]
    let raw_20 = [0x10, 0x01, 0xFF, 0x04, 0x3A, 0x03, 0x00];
    let pkt_20 = HidppPacket::from_bytes(&raw_20).expect("valid 0xFF frame");
    assert_eq!(
        pkt_20.check_error(),
        Err(DomainError::Protocol {
            code: 0x03,
            message: "out of range".into(),
        })
    );

    // 2. End-to-end via MockTransport: verify exact wire byte positions for injected error.
    let mut mock = MockTransport::g_pro_x_lightspeed();
    mock.state_mut().inject_protocol_error = Some(0x08);
    let mut session = DeviceSession::new(mock);
    let err = session
        .discover()
        .expect_err("injected protocol error must fail discovery");
    assert_eq!(
        err,
        DomainError::Protocol {
            code: 0x08,
            message: "device busy".into(),
        }
    );
    assert!(session.is_read_only());

    // Direct check of MockTransport error frame wire layout.
    let mut raw_mock = MockTransport::g_pro_x_lightspeed();
    raw_mock.state_mut().inject_protocol_error = Some(0x02);
    let req = HidppPacket::new(ReportId::Short, 0x01, 0x05, 0x03, 0x0A, &[]).expect("req");
    let resp = hidpp::HidTransport::exchange(&mut raw_mock, &req).expect("error response frame");
    let wire = resp.to_bytes();
    assert_eq!(wire, vec![0x10, 0x01, 0xFF, 0x05, 0x3A, 0x02, 0x00]);
    assert_eq!(
        resp.check_error(),
        Err(DomainError::Protocol {
            code: 0x02,
            message: "invalid argument".into(),
        })
    );

    // 3. HID++ 1.0 error frame (0x8F): [0x10, dev, 0x8F, sub_id, addr, err_code, 0x00]
    let raw_10_offline = [0x10, 0x01, 0x8F, 0x80, 0x02, 0x09, 0x00];
    let pkt_10_offline = HidppPacket::from_bytes(&raw_10_offline).expect("valid 0x8F frame");
    assert_eq!(
        pkt_10_offline.check_error(),
        Err(DomainError::Protocol {
            code: 0x09,
            message: "device offline / resource error".into(),
        })
    );

    let raw_10_subid = [0x10, 0x01, 0x8F, 0x81, 0x00, 0x01, 0x00];
    let pkt_10_subid = HidppPacket::from_bytes(&raw_10_subid).expect("valid 0x8F frame");
    assert_eq!(
        pkt_10_subid.check_error(),
        Err(DomainError::Protocol {
            code: 0x01,
            message: "invalid sub-ID".into(),
        })
    );
}

#[test]
fn safety_write_feature_checked_rejects_onboard_profiles_bypass() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    session.discover().expect("discover");
    session.transport_mut().clear_recorded_requests();

    let err = session
        .write_feature_checked(FeatureId::ONBOARD_PROFILES, ReportId::Long, 0x06, &[0x00])
        .expect_err("direct ONBOARD_PROFILES write must be rejected");
    assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
    assert!(session.transport().recorded_requests().is_empty());
}

struct FailMidDiscoveryTransport {
    inner: MockTransport,
    fail_on_call: usize,
    call_count: usize,
}

impl hidpp::HidTransport for FailMidDiscoveryTransport {
    fn device_info(&self) -> &domain::DeviceInfo {
        self.inner.device_info()
    }

    fn device_index(&self) -> u8 {
        self.inner.device_index()
    }

    fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        self.call_count += 1;
        if self.call_count == self.fail_on_call {
            return Err(DomainError::Transport(
                "simulated mid-discovery drop".into(),
            ));
        }
        self.inner.exchange(request)
    }
}

#[test]
fn safety_mid_discovery_failure_latches_read_only_and_commits_no_partial_features() {
    // Call 1: ping, Call 2: getFeature(0x0001), Call 3: getCount, Call 4: getFeatureId(1), Call 5: fail!
    let transport = FailMidDiscoveryTransport {
        inner: MockTransport::g_pro_x_lightspeed(),
        fail_on_call: 5,
        call_count: 0,
    };
    let mut session = DeviceSession::new(transport);
    let err = session
        .discover()
        .expect_err("mid-discovery error must fail");
    assert!(matches!(err, DomainError::Transport(_)));
    assert!(session.is_read_only());
    assert!(session.protocol_version().is_none());
    assert!(session.features().is_empty());

    let write_err = session
        .set_polling_rate(PollingRate::Hz1000)
        .expect_err("writes must fail closed after mid-discovery error");
    assert!(matches!(write_err, DomainError::ReadOnlyMode { .. }));
}

#[test]
fn onboard_decode_rejects_short_report_without_panicking() {
    let short_pkt =
        HidppPacket::new(ReportId::Short, 0x01, 0x05, 0x05, 0x0A, &[0, 1, 2]).expect("short");
    assert!(matches!(
        hidpp::codec::onboard_profiles::decode_memory_read_chunk(&short_pkt),
        Err(DomainError::InvalidPacket(_))
    ));
}

#[test]
fn battery_status_1000_maps_almost_full_and_slow_recharge_per_spec() {
    let almost_full =
        HidppPacket::new(ReportId::Short, 0x01, 0x03, 0x00, 0x0A, &[92, 95, 2]).expect("pkt");
    assert_eq!(
        hidpp::codec::battery::decode_status_1000(&almost_full)
            .expect("decode")
            .charging_state,
        domain::ChargingState::AlmostFull
    );

    let slow_recharge =
        HidppPacket::new(ReportId::Short, 0x01, 0x03, 0x00, 0x0A, &[15, 20, 4]).expect("pkt");
    assert_eq!(
        hidpp::codec::battery::decode_status_1000(&slow_recharge)
            .expect("decode")
            .charging_state,
        domain::ChargingState::SlowRecharge
    );
}

#[test]
fn per_key_lighting_8081_session_preflight_zero_8100_and_safety() {
    assert!(FeatureSafetyPolicy::is_readable(
        FeatureId::PER_KEY_LIGHTING
    ));
    assert!(FeatureSafetyPolicy::is_writable(
        FeatureId::PER_KEY_LIGHTING
    ));

    for kb_id in [
        "g915-x-lightspeed-tkl",
        "g915-x-lightspeed",
        "g915-tkl",
        "g915-lightspeed",
        "g515-lightspeed-tkl",
        "g815-rgb",
        "g-pro-keyboard",
    ] {
        let kb = DeviceCatalog::all_supported_devices()
            .into_iter()
            .find(|d| d.id == kb_id)
            .unwrap_or_else(|| panic!("missing catalog keyboard {kb_id}"));
        assert!(
            kb.capabilities.contains(&DeviceCapability::PerKeyRgb),
            "{kb_id} missing PerKeyRgb capability"
        );
    }
    assert!(!DeviceCatalog::g_pro_x_lightspeed()
        .capabilities
        .contains(&DeviceCapability::PerKeyRgb));
    assert!(!DeviceCatalog::g_pro_x_headset()
        .capabilities
        .contains(&DeviceCapability::PerKeyRgb));

    let mut session = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    session.discover().unwrap();
    assert!(session.supports_per_key_lighting());
    let rgb_idx = session.features().index_of(FeatureId::RGB_EFFECTS).unwrap();
    let perkey_idx = session
        .features()
        .index_of(FeatureId::PER_KEY_LIGHTING)
        .unwrap();
    let onboard_idx = session
        .features()
        .index_of(FeatureId::ONBOARD_PROFILES)
        .unwrap();
    session.transport_mut().clear_recorded_requests();

    let fps = PerKeyLightingFrame::from_preset(
        PerKeyPreset::FpsWasdZqsd,
        RgbColor::new(0, 255, 200),
        RgbColor::new(10, 10, 20),
        100,
    )
    .unwrap();
    session.set_per_key_lighting(&fps).unwrap();

    assert!(session.transport().state().lighting_sw_control);
    assert_eq!(session.transport().state().per_key_commits, 1);
    assert!(session.transport().state().per_key_staging.is_empty());
    assert_eq!(
        session.transport().state().per_key_leds.get(&0x1A),
        Some(&RgbColor::new(0, 255, 200))
    );

    let reqs = session.transport().recorded_requests();
    assert_eq!(reqs[0].feature_index(), rgb_idx);
    assert_eq!(reqs[0].function_id(), 0x05);
    assert_eq!(&reqs[0].payload()[..3], &[0x01, 0x03, 0x05]);
    assert!(reqs.iter().skip(1).all(|r| r.feature_index() == perkey_idx));
    assert_eq!(reqs.last().unwrap().function_id(), 0x07);
    assert!(reqs.iter().all(|r| r.feature_index() != onboard_idx));

    let mut no_8071 = MockTransport::g915_x_lightspeed_tkl();
    no_8071
        .state_mut()
        .features
        .retain(|&f| f != FeatureId::RGB_EFFECTS);
    let mut session_no_8071 = DeviceSession::new(no_8071);
    session_no_8071.discover().unwrap();
    session_no_8071.transport_mut().clear_recorded_requests();
    let single = PerKeyLightingFrame::new(
        vec![KeyLedColor::new(0x1A, RgbColor::new(255, 0, 0)).unwrap()],
        100,
    )
    .unwrap();
    session_no_8071.set_per_key_lighting(&single).unwrap();
    let pk_idx_only = session_no_8071
        .features()
        .index_of(FeatureId::PER_KEY_LIGHTING)
        .unwrap();
    let reqs_only = session_no_8071.transport().recorded_requests();
    assert_eq!(reqs_only.len(), 2);
    assert!(reqs_only.iter().all(|r| r.feature_index() == pk_idx_only));
    assert_eq!(reqs_only[0].function_id(), 0x01);
    assert_eq!(reqs_only[1].function_id(), 0x07);

    let mut ro_session = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    assert!(matches!(
        ro_session.set_per_key_lighting(&single),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(ro_session.is_read_only());
    assert!(ro_session.transport().recorded_requests().is_empty());

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    assert!(!mouse.supports_per_key_lighting());
    mouse.transport_mut().clear_recorded_requests();
    assert!(matches!(
        mouse.set_per_key_lighting(&single),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(mouse.transport().recorded_requests().is_empty());

    let empty = PerKeyLightingFrame {
        entries: Vec::new(),
        brightness: 100,
    };
    session.transport_mut().clear_recorded_requests();
    assert!(matches!(
        session.set_per_key_lighting(&empty),
        Err(DomainError::Validation(_))
    ));
    assert!(session.transport().recorded_requests().is_empty());

    session.transport_mut().clear_recorded_requests();
    session.transport_mut().state_mut().inject_protocol_error = Some(0x08);
    assert_eq!(
        session.set_per_key_lighting(&single),
        Err(DomainError::Protocol {
            code: 0x08,
            message: "device busy".into(),
        })
    );
    let err_reqs = session.transport().recorded_requests();
    assert_eq!(err_reqs.len(), 1);
    assert_eq!(err_reqs[0].feature_index(), rgb_idx);
    assert_eq!(err_reqs[0].function_id(), 0x05);
    assert!(err_reqs.iter().all(|r| r.feature_index() != perkey_idx));

    let mut staging_mock = MockTransport::g915_x_lightspeed_tkl();
    let bad_small = HidppPacket::new_exact(
        ReportId::Long,
        0x02,
        perkey_idx,
        0x01,
        0x0A,
        &[0x1A, 1, 2, 3, 0x00, 4, 5, 6, 0xFF, 0, 0, 0, 0, 0, 0, 0],
    )
    .unwrap();
    let bad_small_resp = hidpp::HidTransport::exchange(&mut staging_mock, &bad_small).unwrap();
    assert_eq!(
        bad_small_resp.check_error(),
        Err(DomainError::Protocol {
            code: 0x02,
            message: "invalid argument".into(),
        })
    );
    assert!(staging_mock.state().per_key_staging.is_empty());

    let bad_big = HidppPacket::new_exact(
        ReportId::Long,
        0x02,
        perkey_idx,
        0x06,
        0x0A,
        &[10, 20, 30, 0x1A, 0x00, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    )
    .unwrap();
    let bad_big_resp = hidpp::HidTransport::exchange(&mut staging_mock, &bad_big).unwrap();
    assert_eq!(
        bad_big_resp.check_error(),
        Err(DomainError::Protocol {
            code: 0x02,
            message: "invalid argument".into(),
        })
    );
    assert!(staging_mock.state().per_key_staging.is_empty());
}

#[test]
fn headset_eq_8310_multi_page_and_safety_guards() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_headset());
    session.discover().unwrap();
    let info = session.identify_device();
    assert!(info
        .capabilities
        .contains(&DeviceCapability::HeadsetEqualizer));
    assert!(info
        .capabilities
        .contains(&DeviceCapability::HeadsetAutoPowerOff));

    // Default 5-band EQ round-trip with negative dB gains.
    let mut eq = session.read_equalizer().unwrap();
    assert_eq!(eq.info.band_count, 5);
    assert_eq!(eq.info.frequencies_hz, vec![64, 250, 1000, 4000, 16000]);
    assert_eq!(eq.gains_db, vec![0, 0, 0, 0, 0]);

    eq.apply_preset(HeadsetEqPreset::FpsFootsteps);
    session.set_equalizer(&eq).unwrap();
    assert_eq!(session.read_equalizer().unwrap().gains_db, eq.gains_db);

    // Out-of-range gain against tighter device descriptor fails before any write frame.
    let eq_idx = session.features().index_of(FeatureId::EQUALIZER).unwrap();
    let wide_info = HeadsetEqInfo::new(5, -20, 20, eq.info.frequencies_hz.clone()).unwrap();
    let wide_cfg = HeadsetEqConfig::new(wide_info, vec![-15, 0, 0, 0, 0]).unwrap();
    session.transport_mut().clear_recorded_requests();
    assert!(matches!(
        session.set_equalizer(&wide_cfg),
        Err(DomainError::Validation(_))
    ));
    assert!(session
        .transport()
        .recorded_requests()
        .iter()
        .all(|r| !(r.feature_index() == eq_idx && r.function_id() == 0x03)));

    // 10-band multi-page frequency discovery via mock.
    let mut mock_10 = MockTransport::g_pro_x_headset();
    let eq10_info = HeadsetEqInfo::new(
        10,
        -12,
        12,
        vec![32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    )
    .unwrap();
    mock_10.state_mut().headset_eq =
        Some(HeadsetEqConfig::new(eq10_info, vec![-3, -2, -1, 0, 1, 2, 3, 4, 5, 6]).unwrap());
    let mut s10 = DeviceSession::new(mock_10);
    s10.discover().unwrap();
    let read_10 = s10.read_equalizer().unwrap();
    assert_eq!(read_10.info.band_count, 10);
    assert_eq!(read_10.info.frequencies_hz[7..], [4000, 8000, 16000]);
    assert_eq!(read_10.gains_db, vec![-3, -2, -1, 0, 1, 2, 3, 4, 5, 6]);

    let mut ro_mock = MockTransport::g_pro_x_headset();
    ro_mock.state_mut().info.read_only_reason = Some("locked".into());
    let mut ro = DeviceSession::new(ro_mock);
    ro.discover().unwrap();
    ro.transport_mut().clear_recorded_requests();
    assert!(matches!(
        ro.set_equalizer(&eq),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        ro.set_equalizer_live(&eq),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        ro.set_equalizer_with_persistence(
            &eq,
            hidpp::codec::equalizer::EqGainPersistence::NonVolatileOnly
        ),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(ro.transport().recorded_requests().is_empty());
}

#[test]
fn headset_eq_8310_ram_eeprom_semantics_and_firmware_fallbacks() {
    use hidpp::codec::equalizer::{EqCapabilities, EqGainLocation, EqGainPersistence};

    let mut mock = MockTransport::g_pro_x_headset();
    let info = mock.state().headset_eq.as_ref().unwrap().info.clone();
    mock.state_mut().headset_eq =
        Some(HeadsetEqConfig::new(info.clone(), vec![-4, -2, 0, 2, 4]).unwrap());
    mock.state_mut().headset_eq_ram = Some(vec![1, 2, 3, 4, 5]);
    mock.state_mut().headset_eq_capabilities =
        EqCapabilities::STORED_AS_GAINS | EqCapabilities::STORED_AS_COEFFICIENTS;

    let mut session = DeviceSession::new(mock);
    session.discover().unwrap();
    let diag = session.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.header.capabilities.raw, 0x03);
    assert!(diag.header.capabilities.stored_as_gains);
    assert!(diag.header.capabilities.stored_as_coefficients);
    assert_eq!(diag.ram_gains_db, Some(vec![1, 2, 3, 4, 5]));
    assert_eq!(diag.eeprom_gains_db, Some(vec![-4, -2, 0, 2, 4]));
    assert_eq!(
        session.read_equalizer().unwrap().gains_db,
        vec![1, 2, 3, 4, 5]
    );

    let ram_cfg = HeadsetEqConfig::new(info.clone(), vec![6, 5, 4, 3, 2]).unwrap();
    session.set_equalizer_live(&ram_cfg).unwrap();
    let diag = session.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.ram_gains_db, Some(vec![6, 5, 4, 3, 2]));
    assert_eq!(diag.eeprom_gains_db, Some(vec![-4, -2, 0, 2, 4]));

    let eeprom_cfg = HeadsetEqConfig::new(info.clone(), vec![-6, -5, -4, -3, -2]).unwrap();
    session
        .set_equalizer_with_persistence(&eeprom_cfg, EqGainPersistence::NonVolatileOnly)
        .unwrap();
    let diag = session.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.ram_gains_db, Some(vec![6, 5, 4, 3, 2]));
    assert_eq!(diag.eeprom_gains_db, Some(vec![-6, -5, -4, -3, -2]));

    let both_cfg = HeadsetEqConfig::new(info.clone(), vec![-1, 0, 1, 2, 3]).unwrap();
    session.set_equalizer(&both_cfg).unwrap();
    let diag = session.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.ram_gains_db, Some(vec![-1, 0, 1, 2, 3]));
    assert_eq!(diag.eeprom_gains_db, Some(vec![-1, 0, 1, 2, 3]));

    let mut no_ram_read = MockTransport::g_pro_x_headset();
    no_ram_read.state_mut().headset_eq_rejected_locations = vec![EqGainLocation::Ram];
    no_ram_read.state_mut().headset_eq =
        Some(HeadsetEqConfig::new(info.clone(), vec![-2, -1, 0, 1, 2]).unwrap());
    let mut s_no_ram = DeviceSession::new(no_ram_read);
    s_no_ram.discover().unwrap();
    let diag = s_no_ram.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.ram_gains_db, None);
    assert_eq!(diag.eeprom_gains_db, Some(vec![-2, -1, 0, 1, 2]));
    assert_eq!(
        s_no_ram.read_equalizer().unwrap().gains_db,
        vec![-2, -1, 0, 1, 2]
    );

    let mut no_ee_read = MockTransport::g_pro_x_headset();
    no_ee_read.state_mut().headset_eq_rejected_locations = vec![EqGainLocation::Eeprom];
    no_ee_read.state_mut().headset_eq_ram = Some(vec![3, 2, 1, 0, -1]);
    let mut s_no_ee = DeviceSession::new(no_ee_read);
    s_no_ee.discover().unwrap();
    let diag = s_no_ee.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.ram_gains_db, Some(vec![3, 2, 1, 0, -1]));
    assert_eq!(diag.eeprom_gains_db, None);

    let mut reject_both = MockTransport::g_pro_x_headset();
    reject_both.state_mut().headset_eq_rejected_persistences =
        vec![EqGainPersistence::VolatileAndNonVolatile];
    let mut s_fb = DeviceSession::new(reject_both);
    s_fb.discover().unwrap();
    let target = HeadsetEqConfig::new(info.clone(), vec![2, 1, 0, -1, -2]).unwrap();
    s_fb.transport_mut().clear_recorded_requests();
    s_fb.set_equalizer(&target).unwrap();
    let eq_idx = s_fb.features().index_of(FeatureId::EQUALIZER).unwrap();
    let write_prefixes: Vec<u8> = s_fb
        .transport()
        .recorded_requests()
        .iter()
        .filter(|r| r.feature_index() == eq_idx && r.function_id() == 0x03)
        .map(|r| r.payload()[0])
        .collect();
    assert_eq!(write_prefixes, vec![0x01, 0x00, 0x02]);
    let diag = s_fb.read_equalizer_diagnostics().unwrap();
    assert_eq!(diag.ram_gains_db, Some(vec![2, 1, 0, -1, -2]));
    assert_eq!(diag.eeprom_gains_db, Some(vec![2, 1, 0, -1, -2]));

    let mut reject_ram_w = MockTransport::g_pro_x_headset();
    reject_ram_w.state_mut().headset_eq_rejected_persistences = vec![EqGainPersistence::Volatile];
    let mut s_no_live = DeviceSession::new(reject_ram_w);
    s_no_live.discover().unwrap();
    let eq_idx = s_no_live.features().index_of(FeatureId::EQUALIZER).unwrap();
    s_no_live.transport_mut().clear_recorded_requests();
    assert!(matches!(
        s_no_live.set_equalizer_live(&target),
        Err(DomainError::Protocol { code: 0x02, .. })
    ));
    let live_prefixes: Vec<u8> = s_no_live
        .transport()
        .recorded_requests()
        .iter()
        .filter(|r| r.feature_index() == eq_idx && r.function_id() == 0x03)
        .map(|r| r.payload()[0])
        .collect();
    assert_eq!(live_prefixes, vec![0x00]);
    assert_eq!(
        s_no_live
            .read_equalizer_diagnostics()
            .unwrap()
            .eeprom_gains_db,
        Some(vec![0, 0, 0, 0, 0])
    );

    let mut reject_all = MockTransport::g_pro_x_headset();
    reject_all.state_mut().headset_eq_rejected_persistences = vec![
        EqGainPersistence::Volatile,
        EqGainPersistence::VolatileAndNonVolatile,
        EqGainPersistence::NonVolatileOnly,
    ];
    let mut s_fail = DeviceSession::new(reject_all);
    s_fail.discover().unwrap();
    assert!(matches!(
        s_fail.set_equalizer(&target),
        Err(DomainError::Protocol { code: 0x02, .. })
    ));
}

#[test]
fn auto_power_off_1f20_version_gate_and_read_only_zero_tx() {
    // v2 device reads and writes auto-power-off timeout.
    let mut session = DeviceSession::new(MockTransport::g_pro_x_headset());
    session.discover().unwrap();
    assert_eq!(session.read_auto_power_off().unwrap().as_minutes(), 15);
    session
        .set_auto_power_off(AutoPowerOffTimeout::new(30))
        .unwrap();
    assert_eq!(session.read_auto_power_off().unwrap().as_minutes(), 30);

    // v1 device omits HeadsetAutoPowerOff capability and fails closed with 0 TX.
    let mut v1_mock = MockTransport::g_pro_x_headset();
    v1_mock
        .state_mut()
        .feature_versions
        .insert(FeatureId::ADC_MEASUREMENT, 1);
    let mut v1 = DeviceSession::new(v1_mock);
    v1.discover().unwrap();
    assert!(!v1
        .identify_device()
        .capabilities
        .contains(&DeviceCapability::HeadsetAutoPowerOff));
    v1.transport_mut().clear_recorded_requests();
    assert!(matches!(
        v1.read_auto_power_off(),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        v1.set_auto_power_off(AutoPowerOffTimeout::new(5)),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(v1.transport().recorded_requests().is_empty());

    // Read-only v2 session emits 0 TX.
    let mut ro_mock = MockTransport::g_pro_x_headset();
    ro_mock.state_mut().info.read_only_reason = Some("locked".into());
    let mut ro = DeviceSession::new(ro_mock);
    ro.discover().unwrap();
    ro.transport_mut().clear_recorded_requests();
    assert!(matches!(
        ro.set_auto_power_off(AutoPowerOffTimeout::disabled()),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(ro.transport().recorded_requests().is_empty());

    // Raw write_feature_checked(ADC_MEASUREMENT) fails closed with 0 TX on both v1 and v2.
    for version in [1u8, 2u8] {
        let mut mock = MockTransport::g_pro_x_headset();
        mock.state_mut()
            .feature_versions
            .insert(FeatureId::ADC_MEASUREMENT, version);
        let mut s = DeviceSession::new(mock);
        s.discover().unwrap();
        s.transport_mut().clear_recorded_requests();
        assert!(matches!(
            s.write_feature_checked(FeatureId::ADC_MEASUREMENT, ReportId::Long, 0x02, &[5]),
            Err(DomainError::ReadOnlyMode { .. })
        ));
        assert!(
            s.transport().recorded_requests().is_empty(),
            "raw 0x1F20 write emitted TX on v{version}"
        );
    }
}

#[test]
fn extended_dpi_2202_lod_and_independent_xy_session_flow() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_superlight_2());
    session.discover().unwrap();

    let state = session.read_dpi_state().unwrap();
    assert_eq!(state.x, 1600);
    assert_eq!(state.y, 1200);
    assert_eq!(state.lod, 2);

    // Explicit LOD + independent X/Y write.
    session
        .set_dpi_with_lod(
            DpiStage::new(0, 2400, 1800).unwrap(),
            Some(LiftOffDistance::High),
        )
        .unwrap();
    let after = session.read_dpi_state().unwrap();
    assert_eq!(after.x, 2400);
    assert_eq!(after.y, 1800);
    assert_eq!(after.lod, LiftOffDistance::High.as_wire_byte());

    // None LOD preserves current device LOD (High = 3).
    session
        .set_dpi_with_lod(DpiStage::symmetric(0, 800).unwrap(), None)
        .unwrap();
    assert_eq!(
        session.read_dpi_state().unwrap().lod,
        LiftOffDistance::High.as_wire_byte()
    );

    // Rejects independent X/Y and explicit LOD when device does not advertise them.
    let mut limited_mock = MockTransport::g_pro_x_superlight_2();
    limited_mock.state_mut().dpi_independent_y = false;
    limited_mock.state_mut().dpi_supports_lod = false;
    let mut limited = DeviceSession::new(limited_mock);
    limited.discover().unwrap();
    assert!(matches!(
        limited.set_dpi_with_lod(DpiStage::new(0, 1600, 800).unwrap(), None),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        limited.set_dpi_with_lod(
            DpiStage::symmetric(0, 1600).unwrap(),
            Some(LiftOffDistance::Low)
        ),
        Err(DomainError::UnsupportedFeature(_))
    ));

    // Headset catalog entries advertise EQ and auto-off capabilities.
    for hs_id in [
        "g-pro-x-headset",
        "g733-lightspeed",
        "g535-lightspeed",
        "g935-wireless",
    ] {
        let dev = DeviceCatalog::all_supported_devices()
            .into_iter()
            .find(|d| d.id == hs_id)
            .unwrap();
        assert!(dev
            .capabilities
            .contains(&DeviceCapability::HeadsetEqualizer));
        assert!(dev
            .capabilities
            .contains(&DeviceCapability::HeadsetAutoPowerOff));
    }
}

#[test]
fn lot_d_game_mode_4522_4521_fn_inversion_and_macro_session_safety() {
    for fid in [
        FeatureId::FN_INVERSION,
        FeatureId::NEW_FN_INVERSION,
        FeatureId::FN_INVERSION_MULTI_HOST,
        FeatureId::DISABLE_KEYS,
        FeatureId::DISABLE_KEYS_BY_USAGE,
    ] {
        assert!(FeatureSafetyPolicy::is_readable(fid));
        assert!(FeatureSafetyPolicy::is_writable(fid));
    }

    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().unwrap();
    let info = kb.identify_device();
    assert!(info.capabilities.contains(&DeviceCapability::GameMode));
    assert!(info.capabilities.contains(&DeviceCapability::FnInversion));

    assert!(matches!(
        kb.read_game_mode(),
        Err(DomainError::UnsupportedFeature(_))
    ));
    let gm_idx = kb
        .features()
        .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
        .unwrap();
    kb.transport_mut().clear_recorded_requests();
    let gm = GameModeConfig::from_usages(vec![0xE3, 0xE7, 0x39]).unwrap();
    kb.set_game_mode(&gm).unwrap();
    let txs = kb.transport().recorded_requests();
    assert_eq!(txs[0].feature_index(), gm_idx);
    assert_eq!(txs[0].function_id(), 0x00);
    assert_eq!(txs[1].function_id(), 0x03);
    assert_eq!(txs[2].function_id(), 0x01);
    assert_eq!(
        kb.transport().state().disabled_key_usages,
        vec![0xE3, 0xE7, 0x39]
    );

    kb.transport_mut().clear_recorded_requests();
    kb.set_game_mode(&GameModeConfig::off()).unwrap();
    assert!(kb.transport().state().disabled_key_usages.is_empty());
    assert!(kb
        .transport()
        .recorded_requests()
        .iter()
        .all(|p| p.function_id() != 0x01));

    let fn_state = kb.read_fn_inversion(None).unwrap();
    assert!(!fn_state.inverted);
    assert_eq!(fn_state.host_index, Some(0));
    kb.set_fn_inversion(true, Some(1)).unwrap();
    let after_fn = kb.read_fn_inversion(Some(1)).unwrap();
    assert!(after_fn.inverted);
    assert_eq!(after_fn.host_index, Some(1));

    let mut mask_mock = MockTransport::g915_x_lightspeed_tkl();
    mask_mock.state_mut().features.retain(|&f| {
        f != FeatureId::DISABLE_KEYS_BY_USAGE && f != FeatureId::FN_INVERSION_MULTI_HOST
    });
    mask_mock.state_mut().features.push(FeatureId::DISABLE_KEYS);
    mask_mock
        .state_mut()
        .features
        .push(FeatureId::NEW_FN_INVERSION);
    mask_mock.state_mut().disable_keys_mask_caps = GAME_MODE_WINDOWS;
    let mut mask_kb = DeviceSession::new(mask_mock);
    mask_kb.discover().unwrap();
    assert!(matches!(
        mask_kb.set_game_mode(&GameModeConfig::from_mask(GAME_MODE_CAPS_LOCK).unwrap()),
        Err(DomainError::UnsupportedFeature(_))
    ));
    mask_kb
        .set_game_mode(&GameModeConfig::from_mask(GAME_MODE_WINDOWS).unwrap())
        .unwrap();
    assert_eq!(
        mask_kb.read_game_mode().unwrap().disabled_mask(),
        GAME_MODE_WINDOWS
    );
    mask_kb.set_fn_inversion(true, None).unwrap();
    assert!(mask_kb.read_fn_inversion(None).unwrap().inverted);

    let mut ro_mock = MockTransport::g915_x_lightspeed_tkl();
    ro_mock.state_mut().info.read_only_reason = Some("locked".into());
    let mut ro = DeviceSession::new(ro_mock);
    ro.discover().unwrap();
    ro.transport_mut().clear_recorded_requests();
    let mut backups = RecordingBackupStore::default();
    assert!(matches!(
        ro.set_game_mode(&GameModeConfig::windows_key_locked()),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        ro.set_fn_inversion(true, None),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        ro.write_onboard_macro_sector(4, &[MacroStep::KeyDown(0x04)], &mut backups, 1),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(ro.transport().recorded_requests().is_empty());

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    let macro_steps = vec![
        MacroStep::KeyDown(0x1E),
        MacroStep::DelayMs(25),
        MacroStep::KeyUp(0x1E),
        MacroStep::ConsumerDown(0x00CD),
        MacroStep::ConsumerUp(0x00CD),
    ];
    let backup = mouse
        .write_onboard_macro_sector(6, &macro_steps, &mut backups, 100)
        .unwrap();
    assert_eq!(backup.slot, 6);
    assert_eq!(backups.backups.len(), 1);
    assert_eq!(mouse.read_onboard_macro(6).unwrap(), macro_steps);

    mouse
        .transport_mut()
        .state_mut()
        .onboard_sectors
        .insert(7, vec![0xFFu8; 256]);
    mouse
        .write_onboard_macro_sector(7, &[MacroStep::DelayMs(5)], &mut backups, 101)
        .unwrap();
    assert_eq!(
        mouse.read_onboard_macro(7).unwrap(),
        vec![MacroStep::DelayMs(5)]
    );

    let mut corrupt = vec![0x12u8; 256];
    corrupt[254] = 0x00;
    corrupt[255] = 0x00;
    mouse
        .transport_mut()
        .state_mut()
        .onboard_sectors
        .insert(7, corrupt);
    assert!(matches!(
        mouse.write_onboard_macro_sector(7, &[MacroStep::DelayMs(10)], &mut backups, 102),
        Err(DomainError::ReadOnlyMode { .. })
    ));
}

#[test]
fn wave2_codecs_roundtrip_and_fail_closed() {
    use domain::{
        ExtendedLightingEffect, SmartShiftConfig, SmartShiftMode, WaveDirection, ZoneLightingConfig,
    };
    use hidpp::codec::{controls, gkey, lighting};

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    assert!(!mouse.read_angle_snapping().unwrap());
    mouse.set_angle_snapping(true).unwrap();
    assert!(mouse.read_angle_snapping().unwrap());
    mouse.set_angle_snapping(false).unwrap();
    assert!(!mouse.read_angle_snapping().unwrap());

    let cfg = SmartShiftConfig::new(SmartShiftMode::FreeSpin, 24).unwrap();
    mouse.set_smart_shift(cfg).unwrap();
    assert_eq!(mouse.read_smart_shift().unwrap(), cfg);
    let ratchet = SmartShiftConfig::new(SmartShiftMode::Ratchet, 15).unwrap();
    mouse.set_smart_shift(ratchet).unwrap();
    assert_eq!(mouse.read_smart_shift().unwrap(), ratchet);

    let mode = mouse.read_mode_status().unwrap();
    assert!(mode.gaming_mode_active);
    assert!(!FeatureSafetyPolicy::is_writable(FeatureId::MODE_STATUS));
    assert!(matches!(
        mouse.write_feature_checked(FeatureId::MODE_STATUS, ReportId::Long, 0x01, &[0x01]),
        Err(DomainError::ReadOnlyMode { .. })
    ));

    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().unwrap();
    assert_eq!(kb.read_gkey_count().unwrap(), 5);
    kb.set_gkey_software_mode(true).unwrap();
    assert!(kb.transport().state().gkey_software_mode);
    assert_eq!(kb.read_mkey_count().unwrap(), 3);
    kb.set_mkey_leds(gkey::MkeyBank::M2).unwrap();
    assert_eq!(
        kb.transport().state().mkey_led_mask,
        gkey::MkeyBank::M2.to_led_mask()
    );
    assert!(matches!(
        kb.read_angle_snapping(),
        Err(DomainError::UnsupportedFeature(_))
    ));
    assert!(matches!(
        kb.set_smart_shift(cfg),
        Err(DomainError::UnsupportedFeature(_))
    ));

    let wave = ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::RadialOut,
            speed_ms: 1500,
        },
        80,
        None,
    )
    .unwrap();
    let starlight = ZoneLightingConfig::new(
        1,
        ExtendedLightingEffect::Starlight {
            color: RgbColor::new(0xFF, 0xEE, 0xAA),
            sky_color: RgbColor::new(0x00, 0x10, 0x30),
            speed_ms: 2200,
        },
        100,
        None,
    )
    .unwrap();
    let ripple = ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Ripple {
            color: RgbColor::new(0x00, 0xFF, 0x88),
            speed_ms: 900,
        },
        75,
        None,
    )
    .unwrap();
    for zone_cfg in [&wave, &starlight, &ripple] {
        let params = lighting::encode_extended_effect_params(zone_cfg).unwrap();
        let eid = lighting::extended_effect_id_for(zone_cfg.effect).unwrap();
        assert_eq!(
            lighting::decode_extended_effect_params(eid, &params).unwrap(),
            zone_cfg.effect
        );
        kb.set_zone_lighting(zone_cfg).unwrap();
    }
    let screen_sampler =
        ZoneLightingConfig::new(0, ExtendedLightingEffect::ScreenSampler, 100, None).unwrap();
    assert!(matches!(
        kb.set_zone_lighting(&screen_sampler),
        Err(DomainError::UnsupportedFeature(_))
    ));

    let diverted = HidppPacket::new(
        ReportId::Long,
        0x01,
        0x05,
        0x00,
        0x00,
        &[0x00, 0x53, 0x00, 0x56, 0x00, 0x00],
    )
    .unwrap();
    assert_eq!(
        controls::decode_diverted_buttons_event(&diverted).unwrap(),
        vec![0x0053, 0x0056]
    );
    let gkey_evt =
        HidppPacket::new(ReportId::Long, 0x02, 0x09, 0x00, 0x00, &[0b0000_1010]).unwrap();
    assert_eq!(
        gkey::gkey_mask_to_indices(gkey::decode_gkey_event_mask(&gkey_evt).unwrap()),
        vec![2, 4]
    );

    let mut v0_mock = MockTransport::g_pro_x_lightspeed();
    for fid in v0_mock.state_mut().features.iter_mut() {
        if *fid == FeatureId::SMART_SHIFT_ENHANCED {
            *fid = FeatureId::SMART_SHIFT;
        }
    }
    let mut mouse_v0 = DeviceSession::new(v0_mock);
    mouse_v0.discover().unwrap();
    let v0_free = SmartShiftConfig::new(SmartShiftMode::FreeSpin, 28).unwrap();
    mouse_v0.set_smart_shift(v0_free).unwrap();
    assert_eq!(mouse_v0.read_smart_shift().unwrap(), v0_free);
    let v0_ratchet = SmartShiftConfig::new(SmartShiftMode::Ratchet, 12).unwrap();
    mouse_v0.set_smart_shift(v0_ratchet).unwrap();
    assert_eq!(mouse_v0.read_smart_shift().unwrap(), v0_ratchet);
}

#[test]
fn wave2_eng_hidden_and_obsolete_flags_block_2230_2110_2111_with_zero_tx() {
    use domain::{SmartShiftConfig, SmartShiftMode};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct FlaggedMock {
        inner: Rc<RefCell<MockTransport>>,
        info: domain::DeviceInfo,
        flag_mask: u8,
        target_feature: FeatureId,
    }

    impl hidpp::HidTransport for FlaggedMock {
        fn device_info(&self) -> &domain::DeviceInfo {
            &self.info
        }

        fn device_index(&self) -> u8 {
            self.inner.borrow().device_index()
        }

        fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
            let resp = self.inner.borrow_mut().exchange(request)?;
            if request.feature_index() == 0x01 && request.function_id() == 0x01 {
                let p = resp.payload();
                if p.len() >= 4 {
                    let fid = FeatureId(u16::from_be_bytes([p[0], p[1]]));
                    if fid == self.target_feature {
                        let mut patched = p.to_vec();
                        patched[2] |= self.flag_mask;
                        return HidppPacket::new_exact(
                            resp.report_id(),
                            resp.device_index(),
                            resp.feature_index(),
                            resp.function_id(),
                            resp.software_id(),
                            &patched,
                        );
                    }
                }
            }
            Ok(resp)
        }
    }

    for target in [
        FeatureId::ANGLE_SNAPPING,
        FeatureId::SMART_SHIFT,
        FeatureId::SMART_SHIFT_ENHANCED,
    ] {
        for flag in [
            hidpp::feature_entry::FEATURE_FLAG_ENG_HIDDEN,
            hidpp::feature_entry::FEATURE_FLAG_OBSOLETE,
        ] {
            let mut inner = MockTransport::g_pro_x_lightspeed();
            inner.state_mut().features = vec![FeatureId::FEATURE_SET, target];
            let info = hidpp::HidTransport::device_info(&inner).clone();
            let shared = Rc::new(RefCell::new(inner));
            let mut session = DeviceSession::new(FlaggedMock {
                inner: Rc::clone(&shared),
                info,
                flag_mask: flag,
                target_feature: target,
            });
            session.discover().unwrap();
            shared.borrow_mut().clear_recorded_requests();
            let err = match target {
                FeatureId::ANGLE_SNAPPING => session.set_angle_snapping(true),
                FeatureId::SMART_SHIFT | FeatureId::SMART_SHIFT_ENHANCED => session
                    .set_smart_shift(SmartShiftConfig::new(SmartShiftMode::FreeSpin, 20).unwrap()),
                _ => unreachable!(),
            };
            assert!(
                matches!(err, Err(DomainError::ReadOnlyMode { .. })),
                "expected ReadOnlyMode for {target} flag 0x{flag:02X}, got {err:?}"
            );
            assert!(session.is_read_only());
            assert!(
                shared.borrow().recorded_requests().is_empty(),
                "expected 0 TX for {target} flag 0x{flag:02X}"
            );
        }
    }
}
