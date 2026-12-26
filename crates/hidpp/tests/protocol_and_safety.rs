//! Integration tests covering HID++ 2.0 protocol codecs, priority devices, and safety invariants.

use domain::{
    ButtonAction, ButtonMapping, DomainError, DpiConfig, DpiStage, LightingConfig, LightingEffect,
    OnboardBackupStore, OnboardProfile, PollingRate, ProfileBackup, RgbColor, SidetoneLevel, UsbId,
};
use hidpp::{
    DeviceCatalog, DeviceSession, FeatureId, HidppPacket, MockTransport, ProtocolVersion, ReportId,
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
fn mouse_roundtrip_dpi_8khz_polling_and_buttons() {
    let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    session.discover().expect("discover mouse");

    assert_eq!(
        session.read_device_name().expect("device name"),
        "Logitech G PRO X LIGHTSPEED"
    );
    assert_eq!(session.read_battery().expect("battery").percentage, 84);

    let target_dpi = DpiStage::new(1, 1600, 1200).expect("valid dpi");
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

    // Exactly two 0x8100 frames must have been sent: read (fn 5) THEN write (fn 6).
    let requests = session.transport().recorded_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].function_id(), 0x05);
    assert_eq!(requests[1].function_id(), 0x06);

    let (_, stored_after) = session.read_onboard_profile(0).expect("read after write");
    assert_eq!(stored_after.dpi.unwrap().current().unwrap().x, 1600);
    assert_eq!(stored_after.polling_rate, Some(PollingRate::Hz4000));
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

    // Only the pre-write read (fn 5) ran; NO write frame (fn 6) was emitted.
    let requests = session.transport().recorded_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].function_id(), 0x05);

    let (_, still_original) = session.read_onboard_profile(0).expect("read unchanged");
    assert_eq!(still_original.dpi.unwrap().current().unwrap().x, 800);
}

#[test]
fn safety_unrecognized_and_update_feature_ids_fail_closed_read_only() {
    let blocked_ids = [0x00C2u16, 0x00C3, 0x00D0, 0x00D1, 0x8310, 0xBEEF];
    for raw in blocked_ids {
        let mut session = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
        session.discover().expect("discover");
        session.transport_mut().clear_recorded_requests();

        let err = session
            .write_feature_checked(FeatureId(raw), ReportId::Long, 0x01, &[0x01])
            .expect_err("blocked feature must fail closed");
        assert!(matches!(err, DomainError::ReadOnlyMode { .. }));
        assert!(session.is_read_only());
        assert!(session.transport().recorded_requests().is_empty());

        // Subsequent legitimate writes must remain blocked once latched read-only.
        let follow_up = session
            .set_polling_rate(PollingRate::Hz1000)
            .expect_err("session remains read-only after safety trip");
        assert!(matches!(follow_up, DomainError::ReadOnlyMode { .. }));
        assert!(session.transport().recorded_requests().is_empty());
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
