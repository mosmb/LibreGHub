//! End-to-end integration tests for the raw-wire self-validation suite.

use app::selftest::{profiles, run_wire_self_test, VirtualReceiverFirmware};
use domain::{DomainError, PollingRate, UsbId};
use hid_windows::{VirtualHidBus, VirtualHidTransport, VirtualUsbDevice};
use hidpp::{DeviceSession, FeatureId, ReportId};

#[test]
fn wire_self_test_passes_all_twenty_seven_scenarios() {
    let report = run_wire_self_test();
    assert_eq!(report.scenarios.len(), 27);
    for scenario in &report.scenarios {
        assert!(
            scenario.passed,
            "scenario {} failed: {}",
            scenario.id, scenario.detail
        );
        assert!(
            scenario.checks_passed > 0,
            "scenario {} ran zero checks",
            scenario.id
        );
    }
    assert!(report.all_passed());
    assert!(report.total_frames_exchanged() > 100);
}

#[test]
fn virtual_firmware_enforces_spec_strict_zero_write_invariants() {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xDEAD_0001,
    ));
    let iface = &bus.enumerate_interfaces()[0];

    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut session = DeviceSession::new(VirtualHidTransport::open(iface, 0x01, rx).expect("open"));
    session.discover().expect("discover");

    let forbidden = FeatureId(u16::from_be_bytes([0x00, 208]));
    assert!(matches!(
        session.write_feature_checked(forbidden, ReportId::Short, 0, &[1]),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert!(matches!(
        session.set_polling_rate(PollingRate::Hz8000),
        Err(DomainError::ReadOnlyMode { .. })
    ));
    assert_eq!(session.transport().responder().total_write_commands, 0);
    assert_eq!(
        session.transport().responder().malformed_requests_rejected,
        0
    );
}
