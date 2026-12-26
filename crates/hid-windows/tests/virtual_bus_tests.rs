//! Integration tests for the raw-wire virtual Windows USB HID bus.

use domain::{DomainError, UsbId};
use hid_windows::{
    RawWireFrame, VirtualHidBus, VirtualHidResponder, VirtualHidTransport, VirtualUsbDevice,
    WireChannel,
};
use hidpp::codec::root;
use hidpp::packet::{DEFAULT_SOFTWARE_ID, HIDPP10_ERROR_INDEX, HIDPP_ERROR_INDEX};
use hidpp::{HidTransport, ReportId};

struct ScriptedResponder {
    expected_len: usize,
    seen_tx: Vec<Vec<u8>>,
    script: Vec<Result<Vec<RawWireFrame>, DomainError>>,
}

impl ScriptedResponder {
    fn new(expected_len: usize, script: Vec<Result<Vec<RawWireFrame>, DomainError>>) -> Self {
        Self {
            expected_len,
            seen_tx: Vec::new(),
            script,
        }
    }
}

impl VirtualHidResponder for ScriptedResponder {
    fn handle_output_report(
        &mut self,
        output_bytes: &[u8],
    ) -> Result<Vec<RawWireFrame>, DomainError> {
        assert_eq!(output_bytes.len(), self.expected_len);
        self.seen_tx.push(output_bytes.to_vec());
        if self.script.is_empty() {
            return Err(DomainError::Transport("script exhausted".into()));
        }
        self.script.remove(0)
    }
}

fn long_ping_reply(dev_idx: u8, major: u8, minor: u8, ping_byte: u8) -> RawWireFrame {
    let mut bytes = vec![0u8; 20];
    bytes[0] = ReportId::Long.as_byte();
    bytes[1] = dev_idx;
    bytes[2] = 0x00;
    bytes[3] = (0x01 << 4) | DEFAULT_SOFTWARE_ID;
    bytes[4] = major;
    bytes[5] = minor;
    bytes[6] = ping_byte;
    RawWireFrame::primary(bytes)
}

fn short_err_frame(dev_idx: u8, feat_idx: u8, fn_sw: u8, code: u8) -> RawWireFrame {
    RawWireFrame::sibling_short(vec![
        ReportId::Short.as_byte(),
        dev_idx,
        HIDPP10_ERROR_INDEX,
        feat_idx,
        fn_sw,
        code,
        0x00,
    ])
}

fn long_busy_frame(dev_idx: u8, feat_idx: u8, fn_sw: u8) -> RawWireFrame {
    let mut bytes = vec![0u8; 20];
    bytes[0] = ReportId::Long.as_byte();
    bytes[1] = dev_idx;
    bytes[2] = HIDPP_ERROR_INDEX;
    bytes[3] = feat_idx;
    bytes[4] = fn_sw;
    bytes[5] = 0x08;
    RawWireFrame::primary(bytes)
}

#[test]
fn bus_deduplicates_split_collections_and_keeps_two_dongles_distinct() {
    let mut bus = VirtualHidBus::new();
    let rx = UsbId::logitech(0xC547);
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        rx,
        0x1111_0001,
    ));
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        rx,
        0x2222_0002,
    ));

    assert_eq!(bus.raw_collections().len(), 8);
    let ifaces = bus.enumerate_interfaces();
    assert_eq!(ifaces.len(), 2);
    for iface in &ifaces {
        assert_eq!(iface.caps.input_report_len, 20);
        assert_eq!(iface.caps.output_report_len, 20);
        assert!(iface.sibling_short_path.is_some());
        assert_eq!(iface.sibling_short_caps.unwrap().input_report_len, 7);
    }
}

#[test]
fn transport_promotes_short_to_20b_long_and_filters_unsolicited_broadcasts() {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xAAAA_0001,
    ));
    let iface = &bus.enumerate_interfaces()[0];

    let mut unsolicited = vec![0u8; 20];
    unsolicited[0] = ReportId::Long.as_byte();
    unsolicited[1] = 0x01;
    unsolicited[2] = 0x04;
    unsolicited[3] = 0x00;
    unsolicited[4] = 0x99;

    let responder = ScriptedResponder::new(
        20,
        vec![Ok(vec![
            RawWireFrame::primary(unsolicited),
            long_ping_reply(0x01, 4, 2, 0x5A),
        ])],
    );
    let mut transport = VirtualHidTransport::open(iface, 0x01, responder).expect("open");
    assert_eq!(transport.device_info().id, "logitech-rx-c547-slot-01");

    let req = root::encode_ping(0x01, 0x5A).expect("ping");
    let resp = transport.exchange(&req).expect("exchange");
    let ver = root::decode_ping(&resp, 0x5A).expect("decode");
    assert_eq!(ver.major, 4);
    assert_eq!(ver.minor, 2);

    assert_eq!(
        transport.responder().seen_tx[0][0],
        ReportId::Long.as_byte()
    );
    assert_eq!(transport.recorded_exchanges().len(), 1);
    assert_eq!(transport.recorded_exchanges()[0].rx_frames.len(), 2);
    assert!(transport.total_sleeps_ms().is_empty());
}

#[test]
fn probe_skips_sibling_short_8f_09_without_sleeping_while_exchange_retries_busy_and_wake() {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xBBBB_0001,
    ));
    let iface = &bus.enumerate_interfaces()[0];
    let fn_sw = (0x01 << 4) | DEFAULT_SOFTWARE_ID;

    let probe_responder = ScriptedResponder::new(
        20,
        vec![
            Ok(vec![long_ping_reply(0x01, 4, 5, 0x5A)]),
            Ok(vec![short_err_frame(0x02, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x03, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x04, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x05, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x06, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0xFF, 0x00, fn_sw, 0x09)]),
        ],
    );
    let mut probe_transport =
        VirtualHidTransport::open(iface, 0xFF, probe_responder).expect("open");
    let found = probe_transport.probe_device_indices().expect("probe");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, 0x01);
    assert!(probe_transport.total_sleeps_ms().is_empty());
    assert_eq!(
        probe_transport.recorded_exchanges()[1].rx_frames[0].channel,
        WireChannel::SiblingShort
    );

    let retry_responder = ScriptedResponder::new(
        20,
        vec![
            Ok(vec![short_err_frame(0x01, 0x00, fn_sw, 0x09)]),
            Ok(vec![long_busy_frame(0x01, 0x00, fn_sw)]),
            Ok(vec![long_ping_reply(0x01, 4, 5, 0x5A)]),
        ],
    );
    let mut retry_transport =
        VirtualHidTransport::open(iface, 0x01, retry_responder).expect("open");
    let req = root::encode_ping(0x01, 0x5A).expect("ping");
    let resp = retry_transport.exchange(&req).expect("retry recovered");
    let ver = root::decode_ping(&resp, 0x5A).expect("decode");
    assert_eq!((ver.major, ver.minor), (4, 5));
    assert_eq!(retry_transport.total_sleeps_ms(), vec![40, 80]);
}

#[test]
fn probe_retries_busy_with_40ms_sleep_and_skips_offline_without_sleeping() {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xCCCC_0001,
    ));
    let iface = &bus.enumerate_interfaces()[0];
    let fn_sw = (0x01 << 4) | DEFAULT_SOFTWARE_ID;

    let responder = ScriptedResponder::new(
        20,
        vec![
            Ok(vec![long_busy_frame(0x01, 0x00, fn_sw)]),
            Ok(vec![long_ping_reply(0x01, 4, 5, 0x5A)]),
            Ok(vec![short_err_frame(0x02, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x03, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x04, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x05, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0x06, 0x00, fn_sw, 0x09)]),
            Ok(vec![short_err_frame(0xFF, 0x00, fn_sw, 0x09)]),
        ],
    );
    let mut transport = VirtualHidTransport::open(iface, 0xFF, responder).expect("open");
    let found = transport.probe_device_indices().expect("probe");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, 0x01);
    assert_eq!(transport.total_sleeps_ms(), vec![40]);
}

#[test]
fn single_collection_ignores_sibling_short_frames_and_records_failed_tx() {
    let rx_id = UsbId::logitech(0xC547);
    let single = hid_windows::HidCollectionInfo::new(
        VirtualUsbDevice::windows_hid_path(rx_id, 0x02, 0x02, 0xDDDD_0001, 0x0001),
        rx_id,
        hid_windows::HidReportCaps {
            usage_page: hid_windows::USAGE_PAGE_HIDPP_SHORT_LONG,
            usage: 0x0002,
            input_report_len: 20,
            output_report_len: 20,
            feature_report_len: 0,
        },
        format!("{rx_id} single-20b"),
    );
    let fn_sw = (0x01 << 4) | DEFAULT_SOFTWARE_ID;
    let responder =
        ScriptedResponder::new(20, vec![Ok(vec![short_err_frame(0x01, 0x00, fn_sw, 0x09)])]);
    let mut transport = VirtualHidTransport::open(&single, 0x01, responder).expect("open");
    assert!(transport.sibling_short_caps().is_none());
    let req = root::encode_ping(0x01, 0x5A).expect("ping");
    let err = transport
        .exchange(&req)
        .expect_err("SiblingShort must be ignored");
    assert!(matches!(err, DomainError::Transport(_)));
    assert_eq!(transport.recorded_exchanges().len(), 1);

    let err_responder = ScriptedResponder::new(
        20,
        vec![Err(DomainError::Transport("injected write error".into()))],
    );
    let mut err_transport = VirtualHidTransport::open(&single, 0x01, err_responder).expect("open");
    assert!(err_transport.exchange(&req).is_err());
    assert_eq!(err_transport.recorded_exchanges().len(), 1);
    assert!(err_transport.recorded_exchanges()[0].rx_frames.is_empty());
}
