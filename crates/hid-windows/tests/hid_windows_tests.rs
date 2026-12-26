//! Pure-Rust tests for Logitech HID++ filtering, framing, probing, sanitization, and stub behavior.

use domain::{DomainError, UsbId};
use hid_windows::{
    candidate_device_indices, classify_usb_device, collection_matches_hidpp, decode_input_report,
    encode_padded_output_report, filter_hidpp_collections, is_hidpp_report_len,
    is_hidpp_usage_page, is_matching_response, is_receiver_usb_id, preferred_report_id_for_caps,
    probe_responsive_indices, redact_sensitive_text, sanitize_device_label,
    sanitize_interface_label, HidCollectionInfo, HidReportCaps, WindowsHidTransport,
    DIRECT_DEVICE_INDEX, USAGE_PAGE_GENERIC_DESKTOP, USAGE_PAGE_HIDPP_SHORT_LONG,
    USAGE_PAGE_HIDPP_VENDOR,
};
use hidpp::packet::{DEFAULT_SOFTWARE_ID, HIDPP10_ERROR_INDEX, HIDPP_ERROR_INDEX};
use hidpp::{HidppPacket, ProtocolVersion, ReportId};

fn caps(usage_page: u16, usage: u16, input_len: usize, output_len: usize) -> HidReportCaps {
    HidReportCaps {
        usage_page,
        usage,
        input_report_len: input_len,
        output_report_len: output_len,
        feature_report_len: 0,
    }
}

#[test]
fn filters_only_logitech_vendor_hidpp_collections() {
    assert!(is_hidpp_usage_page(USAGE_PAGE_HIDPP_SHORT_LONG));
    assert!(is_hidpp_usage_page(USAGE_PAGE_HIDPP_VENDOR));
    assert!(!is_hidpp_usage_page(USAGE_PAGE_GENERIC_DESKTOP));
    assert!(!is_hidpp_usage_page(0x000C));

    let logi_mouse_receiver = UsbId::logitech(0xC547);
    let non_logi = UsbId::new(0x1532, 0x0099);

    let items = vec![
        HidCollectionInfo {
            path: "keep-short".into(),
            usb_id: logi_mouse_receiver,
            caps: caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7),
            safe_label: "short".into(),
        },
        HidCollectionInfo {
            path: "keep-long".into(),
            usb_id: logi_mouse_receiver,
            caps: caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
            safe_label: "long".into(),
        },
        HidCollectionInfo {
            path: "keep-very-long-ff43".into(),
            usb_id: UsbId::logitech(0xC54B),
            caps: caps(USAGE_PAGE_HIDPP_VENDOR, 0x0004, 64, 64),
            safe_label: "very-long".into(),
        },
        HidCollectionInfo {
            path: "reject-mouse-input".into(),
            usb_id: logi_mouse_receiver,
            caps: caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0002, 7, 7),
            safe_label: "mouse".into(),
        },
        HidCollectionInfo {
            path: "reject-keyboard-input".into(),
            usb_id: UsbId::logitech(0xC54B),
            caps: caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0006, 20, 20),
            safe_label: "keyboard".into(),
        },
        HidCollectionInfo {
            path: "reject-other-vendor".into(),
            usb_id: non_logi,
            caps: caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
            safe_label: "other".into(),
        },
        HidCollectionInfo {
            path: "reject-bad-len".into(),
            usb_id: logi_mouse_receiver,
            caps: caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 16, 16),
            safe_label: "bad-len".into(),
        },
    ];

    let filtered = filter_hidpp_collections(items);
    let kept: Vec<&str> = filtered.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(kept, vec!["keep-short", "keep-long", "keep-very-long-ff43"]);
    assert!(!collection_matches_hidpp(
        logi_mouse_receiver,
        caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0002, 20, 20)
    ));
    assert_eq!(
        preferred_report_id_for_caps(caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 64)),
        Some(ReportId::Long)
    );
    assert!(is_hidpp_report_len(7));
    assert!(is_hidpp_report_len(20));
    assert!(is_hidpp_report_len(64));
    assert!(!is_hidpp_report_len(32));
}

#[test]
fn pads_output_reports_and_slices_input_reports() {
    let short_req = HidppPacket::new(
        ReportId::Short,
        0x01,
        0x00,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x00, 0x00, 0x5A],
    )
    .expect("valid short request");

    let padded_7 = encode_padded_output_report(&short_req, 7).expect("exact 7-byte short");
    assert_eq!(padded_7, short_req.to_bytes());
    assert_eq!(
        decode_input_report(&padded_7, 7).expect("7B decode"),
        short_req
    );

    let padded_20 = encode_padded_output_report(&short_req, 20).expect("promote short to 20B long");
    assert_eq!(padded_20.len(), 20);
    assert_eq!(padded_20[0], ReportId::Long.as_byte());
    assert_eq!(&padded_20[1..7], &short_req.to_bytes()[1..7]);
    assert!(padded_20[7..].iter().all(|&b| b == 0));

    let decoded_long = decode_input_report(&padded_20, 20).expect("decode promoted 20B long frame");
    assert_eq!(decoded_long.report_id(), ReportId::Long);
    assert!(is_matching_response(&short_req, &decoded_long));

    let mut short_in_20 = vec![0u8; 20];
    short_in_20[..7].copy_from_slice(&short_req.to_bytes());
    let decoded_short = decode_input_report(&short_in_20, 20).expect("slice 7-byte short frame");
    assert_eq!(decoded_short, short_req);

    let long_req = HidppPacket::new(
        ReportId::Long,
        0x01,
        0x00,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x00, 0x00, 0x5A],
    )
    .expect("valid long request");
    let padded_long_20 = encode_padded_output_report(&long_req, 20).expect("exact 20B long");
    assert_eq!(padded_long_20, long_req.to_bytes());

    let padded_short_64 = encode_padded_output_report(&short_req, 64).expect("pad short to 64B");
    assert_eq!(padded_short_64.len(), 64);
    assert_eq!(padded_short_64[0], ReportId::Short.as_byte());
    assert_eq!(&padded_short_64[1..7], &short_req.to_bytes()[1..7]);
    assert!(padded_short_64[7..].iter().all(|&b| b == 0));

    let very_long = HidppPacket::new(
        ReportId::VeryLong,
        0x02,
        0x05,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[0xAA, 0xBB],
    )
    .expect("valid 64-byte request");
    let padded_64 = encode_padded_output_report(&very_long, 64).expect("pad to 64 bytes");
    assert_eq!(padded_64.len(), 64);
    assert_eq!(
        decode_input_report(&padded_64, 64).expect("64B decode"),
        very_long
    );

    let too_small = encode_padded_output_report(&very_long, 20);
    assert!(matches!(
        too_small,
        Err(DomainError::InvalidPacketLength { .. })
    ));

    let wrong_len = decode_input_report(&padded_20[..10], 20);
    assert!(matches!(
        wrong_len,
        Err(DomainError::InvalidPacketLength { .. })
    ));

    let bad_cap = encode_padded_output_report(&short_req, 15);
    assert!(matches!(bad_cap, Err(DomainError::InvalidPacket(_))));
}

#[test]
fn matches_replies_and_error_frames_while_ignoring_notifications() {
    let request = HidppPacket::new(
        ReportId::Short,
        0x02,
        0x04,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x00, 0x00, 0x5A],
    )
    .expect("valid request");

    let exact_reply = HidppPacket::new(
        ReportId::Long,
        0x02,
        0x04,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x04, 0x05, 0x5A],
    )
    .expect("valid reply");
    assert!(is_matching_response(&request, &exact_reply));

    let unsolicited_sw0 =
        HidppPacket::new(ReportId::Long, 0x02, 0x04, 0x01, 0x00, &[0x50, 0x00, 0x00])
            .expect("valid unsolicited notification");
    assert!(!is_matching_response(&request, &unsolicited_sw0));

    let wrong_device = HidppPacket::new(
        ReportId::Short,
        0x01,
        0x04,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x00, 0x00, 0x00],
    )
    .expect("wrong device");
    assert!(!is_matching_response(&request, &wrong_device));

    let req_fn_sw = (0x01 << 4) | DEFAULT_SOFTWARE_ID;
    let hidpp20_err = HidppPacket::new(
        ReportId::Short,
        0x02,
        HIDPP_ERROR_INDEX,
        0x00,
        0x04,
        &[req_fn_sw, 0x07, 0x00],
    )
    .expect("hidpp 2.0 error");
    assert!(is_matching_response(&request, &hidpp20_err));

    let hidpp10_err = HidppPacket::new(
        ReportId::Short,
        0x02,
        HIDPP10_ERROR_INDEX,
        0x00,
        0x04,
        &[req_fn_sw, 0x09, 0x00],
    )
    .expect("hidpp 1.0 error");
    assert!(is_matching_response(&request, &hidpp10_err));

    let other_feature_err = HidppPacket::new(
        ReportId::Short,
        0x02,
        HIDPP_ERROR_INDEX,
        0x00,
        0x09,
        &[req_fn_sw, 0x07, 0x00],
    )
    .expect("error for another feature");
    assert!(!is_matching_response(&request, &other_feature_err));
}

#[test]
fn probes_direct_and_receiver_device_indices_without_aborting() {
    let lightspeed_receiver = UsbId::logitech(0xC547);
    let direct_headset = UsbId::logitech(0x0AAA);

    assert!(is_receiver_usb_id(lightspeed_receiver));
    assert!(!is_receiver_usb_id(direct_headset));
    assert!(!is_receiver_usb_id(UsbId::new(0x1234, 0xC547)));

    let recv_order = candidate_device_indices(lightspeed_receiver);
    assert_eq!(recv_order, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF]);

    let direct_order = candidate_device_indices(direct_headset);
    assert_eq!(direct_order[0], DIRECT_DEVICE_INDEX);
    assert_eq!(direct_order.len(), 7);

    let responsive = probe_responsive_indices(&recv_order, |idx| match idx {
        0x01 => Ok(ProtocolVersion::new(4, 5)),
        0x02 => Ok(ProtocolVersion::new(1, 0)),
        0x03 => Err(DomainError::Transport("timeout".into())),
        0x04 => Err(DomainError::Protocol {
            code: 0x09,
            message: "offline".into(),
        }),
        0x05 => Ok(ProtocolVersion::new(4, 2)),
        _ => Err(DomainError::Transport("no reply".into())),
    });
    assert_eq!(
        responsive,
        vec![
            (0x01, ProtocolVersion::new(4, 5)),
            (0x05, ProtocolVersion::new(4, 2)),
        ]
    );
}

#[test]
fn classifies_known_and_unknown_logitech_devices_safely() {
    let mouse = classify_usb_device(UsbId::logitech(0xC547));
    assert_eq!(mouse.id, "g-pro-x-lightspeed");
    assert!(mouse.read_only_reason.is_none());

    let unknown = classify_usb_device(UsbId::logitech(0xC0FF));
    assert!(unknown.read_only_reason.is_some());
}

#[test]
fn sanitizes_paths_usernames_and_serial_numbers() {
    let label = sanitize_interface_label(
        UsbId::logitech(0xC547),
        USAGE_PAGE_HIDPP_SHORT_LONG,
        0x0002,
        20,
        20,
    );
    assert_eq!(label, "046d:c547 up=0xFF00 u=0x0002 in=20 out=20");
    assert!(!label.contains("hid#"));

    let cleaned = sanitize_device_label("  G PRO X\u{0007} SN:2148LZ00ABC1  ");
    assert!(!cleaned.contains("2148LZ00ABC1"));
    assert!(cleaned.contains("SN:<redacted>"));
    assert!(!cleaned.chars().any(char::is_control));

    let redacted_win = redact_sensitive_text(r"failed reading C:\Users\alice\AppData\settings.db");
    assert!(!redacted_win.contains("alice"));
    assert!(redacted_win.contains(r"C:\Users\<redacted>\AppData\settings.db"));

    let redacted_unix = redact_sensitive_text("/Users/bob/Library SERIAL=XYZ-9988");
    assert!(!redacted_unix.contains("bob"));
    assert!(!redacted_unix.contains("XYZ-9988"));
    assert!(redacted_unix.contains("/Users/<redacted>/Library"));
    assert!(redacted_unix.contains("SERIAL=<redacted>"));

    let redacted_ci_win = redact_sensitive_text(r"opened d:\USERS\Morgan\Logs\trace.log");
    assert!(!redacted_ci_win.contains("Morgan"));
    assert!(redacted_ci_win.contains(r"d:\USERS\<redacted>\Logs\trace.log"));

    let redacted_ci_drive_e = redact_sensitive_text(r"E:\uSeRs\carol");
    assert!(!redacted_ci_drive_e.contains("carol"));
    assert!(redacted_ci_drive_e.contains(r"E:\uSeRs\<redacted>"));

    let redacted_ci_serial = redact_sensitive_text("Serial: AB-1234, sErIaL=CD-5678, Sn: EF-9012");
    assert!(!redacted_ci_serial.contains("AB-1234"));
    assert!(!redacted_ci_serial.contains("CD-5678"));
    assert!(!redacted_ci_serial.contains("EF-9012"));
    assert!(redacted_ci_serial.contains("Serial: <redacted>"));
    assert!(redacted_ci_serial.contains("sErIaL=<redacted>"));
    assert!(redacted_ci_serial.contains("Sn: <redacted>"));
}

#[test]
fn transport_open_rejects_non_hidpp_collections() {
    let invalid = HidCollectionInfo {
        path: "not-used".into(),
        usb_id: UsbId::logitech(0xC547),
        caps: caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0002, 20, 20),
        safe_label: "mouse".into(),
    };
    let reject = WindowsHidTransport::open(&invalid, 0x01);
    assert!(matches!(reject, Err(DomainError::Transport(_))));
}

#[cfg(not(windows))]
#[test]
fn non_windows_stub_returns_transport_error() {
    let err = WindowsHidTransport::enumerate_interfaces().expect_err("stub should fail");
    assert!(matches!(err, DomainError::Transport(_)));

    let valid = HidCollectionInfo {
        path: "not-used".into(),
        usb_id: UsbId::logitech(0xC547),
        caps: caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
        safe_label: "hidpp".into(),
    };
    let stub_open = WindowsHidTransport::open(&valid, 0x01);
    assert!(matches!(stub_open, Err(DomainError::Transport(_))));
}
