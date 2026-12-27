//! Pure-Rust tests for the USB HID Report Descriptor parser, Linux `hidraw`/`sysfs` discovery,
//! and macOS `IOKit` matching/grouping logic.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use domain::{DomainError, UsbId};
use hid_windows::{
    build_iokit_path, decode_linux_input_frame, enumerate_hidraw_from_sysfs,
    filter_and_deduplicate_iokit_devices, iokit_group_key, linux_open_error_message,
    macos_open_error_message, parse_hidpp_report_caps, parse_hidpp_report_caps_with_ids,
    parse_hidraw_uevent, parse_iokit_path, select_linux_hidraw_caps, HidReportCaps,
    MacOsDeviceProperties, NativeHidTransport, HID_BUS_BLUETOOTH, HID_BUS_USB,
    IO_RETURN_NOT_PERMITTED, MAX_DESCRIPTOR_BYTES, USAGE_PAGE_GENERIC_DESKTOP,
    USAGE_PAGE_HIDPP_SHORT_LONG, USAGE_PAGE_HIDPP_VENDOR,
};
use hidpp::{HidppPacket, ReportId};

/// Real-world Logitech LIGHTSPEED receiver HID++ descriptor (`0xFF00`, `0x10` 7B + `0x11` 20B).
fn lightspeed_receiver_descriptor() -> Vec<u8> {
    vec![
        0x06, 0x00, 0xFF, // Usage Page (0xFF00)
        0x09, 0x01, //       Usage (0x01)
        0xA1, 0x01, //       Collection (Application)
        0x85, 0x10, //         Report ID (0x10) - Short 7B (1B ID + 6B payload)
        0x75, 0x08, //         Report Size (8)
        0x95, 0x06, //         Report Count (6)
        0x15, 0x00, //         Logical Minimum (0)
        0x26, 0xFF, 0x00, //   Logical Maximum (255)
        0x09, 0x01, //         Usage (0x01)
        0x81, 0x00, //         Input (Data, Array, Abs)
        0x09, 0x01, //         Usage (0x01)
        0x91, 0x00, //         Output (Data, Array, Abs)
        0xC0, //             End Collection
        0x06, 0x00, 0xFF, // Usage Page (0xFF00)
        0x09, 0x02, //       Usage (0x02)
        0xA1, 0x01, //       Collection (Application)
        0x85, 0x11, //         Report ID (0x11) - Long 20B (1B ID + 19B payload)
        0x75, 0x08, //         Report Size (8)
        0x95, 0x13, //         Report Count (19)
        0x09, 0x02, //         Usage (0x02)
        0x81, 0x00, //         Input
        0x09, 0x02, //         Usage (0x02)
        0x91, 0x00, //         Output
        0xC0, //             End Collection
    ]
}

/// Real-world unified wired mouse HID++ descriptor (`0xFF00`, `0x11` 20B + `0x12` 64B).
fn wired_mouse_descriptor() -> Vec<u8> {
    vec![
        0x06, 0x00, 0xFF, // Usage Page (0xFF00)
        0x09, 0x02, //       Usage (0x02)
        0xA1, 0x01, //       Collection (Application)
        0x85, 0x11, //         Report ID (0x11) - Long 20B
        0x75, 0x08, //         Report Size (8)
        0x95, 0x13, //         Report Count (19)
        0x81, 0x00, //         Input
        0x91, 0x00, //         Output
        0x85, 0x12, //         Report ID (0x12) - VeryLong 64B
        0x95, 0x3F, //         Report Count (63)
        0x81, 0x00, //         Input
        0x91, 0x00, //         Output
        0xC0, //             End Collection
    ]
}

/// Headset vendor descriptor using usage page `0xFF43`.
fn headset_ff43_descriptor() -> Vec<u8> {
    vec![
        0x06, 0x43, 0xFF, // Usage Page (0xFF43)
        0x09, 0x02, //       Usage (0x02)
        0xA1, 0x01, //       Collection (Application)
        0x85, 0x11, //         Report ID (0x11) - Long 20B
        0x75, 0x08, //         Report Size (8)
        0x95, 0x13, //         Report Count (19)
        0x81, 0x00, //         Input
        0x91, 0x00, //         Output
        0xC0, //             End Collection
    ]
}

/// Standard Generic Desktop (`0x01`) boot mouse descriptor (must be rejected!).
fn generic_desktop_mouse_descriptor() -> Vec<u8> {
    vec![
        0x05, 0x01, // Usage Page (Generic Desktop 0x01)
        0x09, 0x02, // Usage (Mouse)
        0xA1, 0x01, // Collection (Application)
        0x75, 0x08, //   Report Size (8)
        0x95, 0x07, //   Report Count (7)
        0x81, 0x02, //   Input
        0x91, 0x02, //   Output
        0xC0, //       End Collection
    ]
}

fn temp_sysfs_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "libreghub-hid-test-{tag}-{}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_mock_hidraw_node(
    sysfs_root: &std::path::Path,
    node: &str,
    uevent: &str,
    descriptor: &[u8],
) {
    let dev_dir = sysfs_root.join(node).join("device");
    fs::create_dir_all(&dev_dir).expect("create mock hidraw node");
    fs::write(dev_dir.join("uevent"), uevent).expect("write uevent");
    fs::write(dev_dir.join("report_descriptor"), descriptor).expect("write descriptor");
}

#[test]
fn parses_logitech_hidpp_descriptors_and_rejects_generic_desktop() {
    let rx = parse_hidpp_report_caps_with_ids(&lightspeed_receiver_descriptor())
        .expect("valid receiver descriptor");
    assert_eq!(rx.len(), 2);
    assert_eq!(rx[0].0, 0x10);
    assert_eq!(rx[0].1.usage_page, USAGE_PAGE_HIDPP_SHORT_LONG);
    assert_eq!(rx[0].1.input_report_len, 7);
    assert_eq!(rx[0].1.output_report_len, 7);
    assert_eq!(rx[1].0, 0x11);
    assert_eq!(rx[1].1.input_report_len, 20);
    assert_eq!(rx[1].1.output_report_len, 20);

    let mouse =
        parse_hidpp_report_caps(&wired_mouse_descriptor()).expect("valid wired mouse descriptor");
    assert_eq!(mouse.len(), 2);
    assert_eq!(mouse[0].input_report_len, 20);
    assert_eq!(mouse[1].input_report_len, 64);

    let headset =
        parse_hidpp_report_caps(&headset_ff43_descriptor()).expect("valid headset descriptor");
    assert_eq!(headset.len(), 1);
    assert_eq!(headset[0].usage_page, USAGE_PAGE_HIDPP_VENDOR);
    assert_eq!(headset[0].input_report_len, 20);

    let boot_mouse = parse_hidpp_report_caps(&generic_desktop_mouse_descriptor())
        .expect("parses cleanly but emits zero vendor caps");
    assert!(boot_mouse.is_empty());

    assert!(parse_hidpp_report_caps(&[]).is_err());
    assert!(parse_hidpp_report_caps(&[0x06, 0x00]).is_err()); // truncated 2-byte item
    assert!(parse_hidpp_report_caps(&[0x06, 0x00, 0xFF, 0xA1, 0x01]).is_err()); // unclosed collection
    assert!(parse_hidpp_report_caps(&[0xC0]).is_err()); // unmatched end collection
    assert!(parse_hidpp_report_caps(&vec![0x00; MAX_DESCRIPTOR_BYTES + 1]).is_err());
}

#[test]
fn parses_descriptor_push_pop_and_long_items_safely() {
    let descriptor = vec![
        0x06, 0x00, 0xFF, // Usage Page 0xFF00
        0xA4, //             Push
        0x05, 0x01, //       Usage Page 0x01 (temporary)
        0xB4, //             Pop (restores 0xFF00)
        0xFE, 0x02, 0x00, 0xAA, 0xBB, // Long item (ignored, length 2)
        0x09, 0x02, //       Usage (0x02)
        0xA1, 0x01, //       Collection (Application)
        0x85, 0x11, //         Report ID 0x11
        0x75, 0x08, //         Report Size 8
        0x95, 0x13, //         Report Count 19
        0x81, 0x00, //         Input
        0x91, 0x00, //         Output
        0xC0, //             End Collection
    ];
    let caps = parse_hidpp_report_caps(&descriptor).expect("push/pop + long item");
    assert_eq!(caps.len(), 1);
    assert_eq!(caps[0].usage_page, USAGE_PAGE_HIDPP_SHORT_LONG);
    assert_eq!(caps[0].input_report_len, 20);
}

#[test]
fn parses_linux_uevent_and_decodes_short_and_long_frames_on_same_fd() {
    let usb_uevent = "\
DRIVER=hid-generic
HID_ID=0003:0000046D:0000C547
HID_NAME=Logitech USB Receiver SN:ABC123
HID_PHYS=usb-0000:00:14.0-2/input2
";
    let meta = parse_hidraw_uevent(usb_uevent).expect("valid usb uevent");
    assert_eq!(meta.bus_type, HID_BUS_USB);
    assert_eq!(meta.usb_id, UsbId::logitech(0xC547));
    assert!(!meta.hid_name.contains("ABC123"));
    assert_eq!(meta.hid_phys, "usb-0000:00:14.0-2/input2");

    let bt_uevent = "HID_ID=0005:0000046D:0000B023\nHID_NAME=MX Master\n";
    let bt_meta = parse_hidraw_uevent(bt_uevent).expect("valid bluetooth uevent");
    assert_eq!(bt_meta.bus_type, HID_BUS_BLUETOOTH);
    assert_eq!(bt_meta.usb_id, UsbId::logitech(0xB023));

    assert!(parse_hidraw_uevent("HID_ID=0018:0000046D:0000C547\n").is_none()); // unsupported I2C bus
    assert!(parse_hidraw_uevent("HID_ID=0003:INVALID:0000C547\n").is_none());

    let short_err = [0x10, 0x02, 0x8F, 0x00, 0x1A, 0x09, 0x00];
    let decoded_short = decode_linux_input_frame(&short_err).expect("decode 7B frame");
    assert_eq!(decoded_short.report_id(), ReportId::Short);

    let mut long_reply = [0u8; 20];
    long_reply[0] = 0x11;
    long_reply[1] = 0x01;
    long_reply[2] = 0x04;
    long_reply[3] = 0x1A;
    let decoded_long = decode_linux_input_frame(&long_reply).expect("decode 20B frame");
    assert_eq!(decoded_long.report_id(), ReportId::Long);
    assert!(matches!(
        decode_linux_input_frame(&long_reply[..10]),
        Err(DomainError::InvalidPacketLength { .. })
    ));

    let perm_msg = linux_open_error_message(13);
    assert!(perm_msg.contains("99-libreghub.rules"));
    assert!(perm_msg.contains("udevadm"));
    assert!(linux_open_error_message(1).contains("99-libreghub.rules"));

    let mut very_long = [0u8; 64];
    very_long[0] = 0x12;
    very_long[1] = 0x01;
    very_long[2] = 0x05;
    very_long[3] = 0x1A;
    let decoded_vlong = decode_linux_input_frame(&very_long).expect("decode 64B frame");
    assert_eq!(decoded_vlong.report_id(), ReportId::VeryLong);
    assert_eq!(
        decoded_vlong,
        HidppPacket::from_bytes(&very_long).expect("valid 64B packet")
    );
}

#[test]
fn enumerates_mock_linux_sysfs_tree_filtering_and_selecting_preferred_caps() {
    let sysfs_root = temp_sysfs_dir("sysfs");
    let dev_dir = std::path::Path::new("/dev");

    // hidraw0: Logitech G PRO X receiver with BOTH 7B Short and 20B Long on one node.
    write_mock_hidraw_node(
        &sysfs_root,
        "hidraw0",
        "HID_ID=0003:0000046D:0000C547\nHID_NAME=Logitech LIGHTSPEED\nHID_PHYS=usb-0000:00:14.0-1/input2\n",
        &lightspeed_receiver_descriptor(),
    );
    // hidraw1: Generic Desktop boot mouse (MUST be rejected).
    write_mock_hidraw_node(
        &sysfs_root,
        "hidraw1",
        "HID_ID=0003:0000046D:0000C547\nHID_NAME=Logitech Mouse\nHID_PHYS=usb-0000:00:14.0-1/input0\n",
        &generic_desktop_mouse_descriptor(),
    );
    // hidraw2: Non-Logitech vendor with 0xFF00 descriptor (MUST be rejected).
    write_mock_hidraw_node(
        &sysfs_root,
        "hidraw2",
        "HID_ID=0003:00001532:00000099\nHID_NAME=Other Vendor\nHID_PHYS=usb-0000:00:14.0-2/input2\n",
        &wired_mouse_descriptor(),
    );
    // hidraw3: Logitech headset on 0xFF43 (MUST be kept).
    write_mock_hidraw_node(
        &sysfs_root,
        "hidraw3",
        "HID_ID=0003:0000046D:00000ABA\nHID_NAME=G PRO X Headset\nHID_PHYS=usb-0000:00:14.0-3/input3\n",
        &headset_ff43_descriptor(),
    );

    let found = enumerate_hidraw_from_sysfs(&sysfs_root, dev_dir).expect("enumerate mock sysfs");
    let _ = fs::remove_dir_all(&sysfs_root);

    assert_eq!(found.len(), 2);
    assert_eq!(found[0].path, "/dev/hidraw0");
    assert_eq!(found[0].usb_id, UsbId::logitech(0xC547));
    assert_eq!(found[0].caps.input_report_len, 20);
    assert!(!found[0].safe_label.contains("usb-0000"));
    assert_eq!(found[1].path, "/dev/hidraw3");
    assert_eq!(found[1].usb_id, UsbId::logitech(0x0ABA));
    assert_eq!(found[1].caps.usage_page, USAGE_PAGE_HIDPP_VENDOR);

    // Missing sysfs directory returns Ok(empty).
    let missing = enumerate_hidraw_from_sysfs(&sysfs_root.join("nonexistent"), dev_dir)
        .expect("missing sysfs returns empty");
    assert!(missing.is_empty());

    // Selection prefers 20B over 64B and 7B.
    let caps_list = vec![
        HidReportCaps {
            usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
            usage: 0x01,
            input_report_len: 7,
            output_report_len: 7,
            feature_report_len: 0,
        },
        HidReportCaps {
            usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
            usage: 0x02,
            input_report_len: 64,
            output_report_len: 64,
            feature_report_len: 0,
        },
        HidReportCaps {
            usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
            usage: 0x02,
            input_report_len: 20,
            output_report_len: 20,
            feature_report_len: 0,
        },
    ];
    let picked = select_linux_hidraw_caps(&caps_list).expect("selected caps");
    assert_eq!(picked.input_report_len, 20);
}

#[test]
fn iokit_helpers_filter_deduplicate_by_location_and_format_permissions_error() {
    let rx = UsbId::logitech(0xC547);
    let path = build_iokit_path(rx, 0x1420_0000, USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002);
    assert_eq!(
        parse_iokit_path(&path),
        Some((rx, 0x1420_0000, USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002))
    );
    assert_ne!(
        iokit_group_key(rx, 0x1420_0000),
        iokit_group_key(rx, 0x1430_0000)
    );

    let devices = vec![
        MacOsDeviceProperties {
            usb_id: rx,
            location_id: 0x1420_0000,
            caps: HidReportCaps {
                usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
                usage: 0x01,
                input_report_len: 7,
                output_report_len: 7,
                feature_report_len: 0,
            },
        },
        MacOsDeviceProperties {
            usb_id: rx,
            location_id: 0x1420_0000,
            caps: HidReportCaps {
                usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
                usage: 0x02,
                input_report_len: 20,
                output_report_len: 20,
                feature_report_len: 0,
            },
        },
        MacOsDeviceProperties {
            usb_id: rx,
            location_id: 0x1430_0000,
            caps: HidReportCaps {
                usage_page: USAGE_PAGE_HIDPP_VENDOR,
                usage: 0x02,
                input_report_len: 20,
                output_report_len: 20,
                feature_report_len: 0,
            },
        },
        MacOsDeviceProperties {
            usb_id: rx,
            location_id: 0x1420_0000,
            caps: HidReportCaps {
                usage_page: USAGE_PAGE_GENERIC_DESKTOP,
                usage: 0x02,
                input_report_len: 7,
                output_report_len: 7,
                feature_report_len: 0,
            },
        },
    ];

    let deduped = filter_and_deduplicate_iokit_devices(devices);
    assert_eq!(deduped.len(), 2);
    let primary_142 = deduped
        .iter()
        .find(|d| d.path.contains("14200000"))
        .expect("dongle 1");
    assert_eq!(primary_142.caps.input_report_len, 20);
    assert!(primary_142.sibling_short_path.is_some());
    assert!(deduped.iter().any(|d| d.path.contains("14300000")));

    let perm_err = macos_open_error_message(IO_RETURN_NOT_PERMITTED);
    assert!(perm_err.contains("kIOReturnNotPermitted"));
    assert!(perm_err.contains("Input Monitoring"));

    let bad_open = NativeHidTransport::open(
        &hid_windows::HidCollectionInfo::new(
            "invalid".into(),
            rx,
            HidReportCaps {
                usage_page: USAGE_PAGE_GENERIC_DESKTOP,
                usage: 0x02,
                input_report_len: 7,
                output_report_len: 7,
                feature_report_len: 0,
            },
            "bad".into(),
        ),
        0x01,
    );
    assert!(matches!(bad_open, Err(DomainError::Transport(_))));
}
