//! Pure-Rust tests for Logitech HID++ filtering, deduplication, framing, retries, probing,
//! sanitization, and stub behavior.

use domain::{ConnectionMode, DeviceKind, DomainError, UsbId};
use hid_windows::{
    candidate_device_indices, classify_usb_device, collection_matches_hidpp, decode_input_report,
    deduplicate_hidpp_collections, deduplicate_responsive_indices, encode_padded_output_report,
    exchange_with_retries, exchange_with_retry_policy, filter_hidpp_collections,
    is_busy_hidpp_error, is_hidpp_report_len, is_hidpp_usage_page, is_matching_response,
    is_receiver_usb_id, is_retryable_hidpp_error, is_shared_receiver_usb_id,
    is_verified_shared_receiver_usb_id, physical_interface_group_key, preferred_report_id_for_caps,
    probe_responsive_indices, probe_responsive_indices_for_usb_id, redact_sensitive_text,
    sanitize_device_label, sanitize_interface_label, HidCollectionInfo, HidReportCaps,
    ProbeStrategy, WindowsHidTransport, DIRECT_DEVICE_INDEX, RETRY_BACKOFF_MS,
    USAGE_PAGE_GENERIC_DESKTOP, USAGE_PAGE_HIDPP_SHORT_LONG, USAGE_PAGE_HIDPP_VENDOR,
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

fn collection(
    path: &str,
    usb_id: UsbId,
    report_caps: HidReportCaps,
    label: &str,
) -> HidCollectionInfo {
    HidCollectionInfo::new(path.into(), usb_id, report_caps, label.into())
}

fn short_error(feature_marker: u8, offending_feature: u8, code: u8) -> HidppPacket {
    HidppPacket::new(
        ReportId::Short,
        0x01,
        feature_marker,
        0x00,
        offending_feature,
        &[0x1A, code, 0x00],
    )
    .expect("valid error packet")
}

fn sample_ok_reply() -> HidppPacket {
    HidppPacket::new(
        ReportId::Long,
        0x01,
        0x04,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x04, 0x05, 0x5A],
    )
    .expect("ok reply")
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
        collection(
            "keep-short",
            logi_mouse_receiver,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7),
            "short",
        ),
        collection(
            "keep-long",
            logi_mouse_receiver,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
            "long",
        ),
        collection(
            "keep-very-long-ff43",
            UsbId::logitech(0xC54B),
            caps(USAGE_PAGE_HIDPP_VENDOR, 0x0004, 64, 64),
            "very-long",
        ),
        collection(
            "reject-mouse-input",
            logi_mouse_receiver,
            caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0002, 7, 7),
            "mouse",
        ),
        collection(
            "reject-keyboard-input",
            UsbId::logitech(0xC54B),
            caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0006, 20, 20),
            "keyboard",
        ),
        collection(
            "reject-other-vendor",
            non_logi,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
            "other",
        ),
        collection(
            "reject-bad-len",
            logi_mouse_receiver,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 16, 16),
            "bad-len",
        ),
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
fn deduplicates_split_collections_on_same_dongle_and_attaches_short_sibling() {
    let rx = UsbId::logitech(0xC547);
    let col01 = r"\\?\HID#VID_046D&PID_C547&MI_02&COL01#8&12345678&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col02 = r"\\?\hid#vid_046d&pid_c547&mi_02&col02#8&12345678&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col03 = r"\\?\hid#vid_046d&pid_c547&mi_02&col03#8&12345678&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    assert_eq!(
        physical_interface_group_key(col01),
        physical_interface_group_key(col02)
    );
    assert_eq!(
        physical_interface_group_key(col02),
        physical_interface_group_key(col03)
    );

    let short_caps = caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7);
    let long_caps = caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20);
    let vlong_caps = caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0004, 64, 64);

    let deduped = deduplicate_hidpp_collections(vec![
        collection(col01, rx, short_caps, "short"),
        collection(col03, rx, vlong_caps, "vlong"),
        collection(col02, rx, long_caps, "long"),
    ]);

    assert_eq!(deduped.len(), 1);
    assert_eq!(deduped[0].path, col02);
    assert_eq!(deduped[0].caps, long_caps);
    assert_eq!(deduped[0].sibling_short_path.as_deref(), Some(col01));
    assert_eq!(deduped[0].sibling_short_caps, Some(short_caps));
}

#[test]
fn keeps_two_physical_dongles_of_same_pid_distinct() {
    let rx = UsbId::logitech(0xC547);
    let mouse_col01 = r"\\?\hid#vid_046d&pid_c547&mi_02&col01#8&11111111&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let mouse_col02 = r"\\?\hid#vid_046d&pid_c547&mi_02&col02#8&11111111&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let kb_col01 = r"\\?\hid#vid_046d&pid_c547&mi_02&col01#8&22222222&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let kb_col02 = r"\\?\hid#vid_046d&pid_c547&mi_02&col02#8&22222222&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    assert_ne!(
        physical_interface_group_key(mouse_col02),
        physical_interface_group_key(kb_col02)
    );

    let short_caps = caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7);
    let long_caps = caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20);

    let deduped = deduplicate_hidpp_collections(vec![
        collection(mouse_col01, rx, short_caps, "mouse-short"),
        collection(kb_col02, rx, long_caps, "kb-long"),
        collection(mouse_col02, rx, long_caps, "mouse-long"),
        collection(kb_col01, rx, short_caps, "kb-short"),
    ]);

    assert_eq!(deduped.len(), 2);
    assert_eq!(deduped[0].path, mouse_col02);
    assert_eq!(deduped[0].sibling_short_path.as_deref(), Some(mouse_col01));
    assert_eq!(deduped[1].path, kb_col02);
    assert_eq!(deduped[1].sibling_short_path.as_deref(), Some(kb_col01));
}

#[test]
fn group_key_handles_ble_hogp_non_composite_usb_distinct_mi_and_short_paths() {
    let ble_col01 = r"\\?\hid#{00001812-0000-1000-8000-00805f9b34fb}_dev_vid&02046d_pid&b023_rev&0010_abcdef123456&col01#9&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let ble_col02 = r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_DEV_VID&02046D_PID&B023_REV&0010_ABCDEF123456&COL02#9&1234&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    assert_eq!(
        physical_interface_group_key(ble_col01),
        physical_interface_group_key(ble_col02)
    );

    let usb_col01 =
        r"\\?\hid#vid_046d&pid_c094&col01#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let usb_col02 =
        r"\\?\hid#vid_046d&pid_c094&col02#7&abcd&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    assert_eq!(
        physical_interface_group_key(usb_col01),
        physical_interface_group_key(usb_col02)
    );

    let mi_01 = r"\\?\hid#vid_046d&pid_c547&mi_01&col01#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let mi_02 = r"\\?\hid#vid_046d&pid_c547&mi_02&col01#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    assert_ne!(
        physical_interface_group_key(mi_01),
        physical_interface_group_key(mi_02)
    );

    assert_eq!(physical_interface_group_key("ONLY#TWO"), "only#two");
    assert_eq!(
        physical_interface_group_key("SyntheticPath"),
        "syntheticpath"
    );
}

#[test]
fn prefers_ff00_long_over_ff43_long() {
    let rx = UsbId::logitech(0xC54D);
    let col_ff43 = r"\\?\hid#vid_046d&pid_c54d&mi_02&col01#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_ff00 = r"\\?\hid#vid_046d&pid_c54d&mi_02&col02#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    let chosen = deduplicate_hidpp_collections(vec![
        collection(
            col_ff43,
            rx,
            caps(USAGE_PAGE_HIDPP_VENDOR, 0x0002, 20, 20),
            "ff43",
        ),
        collection(
            col_ff00,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
            "ff00",
        ),
    ]);
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].path, col_ff00);
    assert_eq!(chosen[0].sibling_short_path, None);
}

#[test]
fn prefers_ff43_long_over_ff00_short_and_attaches_short_sibling() {
    let rx = UsbId::logitech(0xC54D);
    let col_short = r"\\?\hid#vid_046d&pid_c54d&mi_02&col01#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_long = r"\\?\hid#vid_046d&pid_c54d&mi_02&col02#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    let deduped = deduplicate_hidpp_collections(vec![
        collection(
            col_short,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7),
            "7b",
        ),
        collection(
            col_long,
            rx,
            caps(USAGE_PAGE_HIDPP_VENDOR, 0x0002, 20, 20),
            "20b-ff43",
        ),
    ]);
    assert_eq!(deduped[0].path, col_long);
    assert_eq!(deduped[0].sibling_short_path.as_deref(), Some(col_short));
}

#[test]
fn falls_back_to_64b_then_7b_when_no_20b_exists() {
    let rx = UsbId::logitech(0xC54D);
    let col_short = r"\\?\hid#vid_046d&pid_c54d&mi_02&col01#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_64 = r"\\?\hid#vid_046d&pid_c54d&mi_02&col02#7&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    let fallback_64 = deduplicate_hidpp_collections(vec![
        collection(
            col_short,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7),
            "7b",
        ),
        collection(
            col_64,
            rx,
            caps(USAGE_PAGE_HIDPP_VENDOR, 0x0004, 64, 64),
            "64b",
        ),
    ]);
    assert_eq!(fallback_64[0].path, col_64);
    assert_eq!(
        fallback_64[0].sibling_short_path.as_deref(),
        Some(col_short)
    );

    let fallback_7 = deduplicate_hidpp_collections(vec![collection(
        col_short,
        rx,
        caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7),
        "7b",
    )]);
    assert_eq!(fallback_7[0].path, col_short);
    assert_eq!(fallback_7[0].sibling_short_path, None);
}

#[test]
fn breaks_short_sibling_ties_and_prefers_symmetric_over_asymmetric_caps() {
    let rx = UsbId::logitech(0xC547);
    let col_long = r"\\?\hid#vid_046d&pid_c547&mi_02&col01#8&beef&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_asym = r"\\?\hid#vid_046d&pid_c547&mi_02&col02#8&beef&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_s_ff43 = r"\\?\hid#vid_046d&pid_c547&mi_02&col03#8&beef&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_s_ff00_u2 = r"\\?\hid#vid_046d&pid_c547&mi_02&col04#8&beef&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
    let col_s_ff00_u1 = r"\\?\hid#vid_046d&pid_c547&mi_02&col05#8&beef&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    let deduped = deduplicate_hidpp_collections(vec![
        collection(
            col_asym,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 64),
            "asym-20-64",
        ),
        collection(
            col_s_ff43,
            rx,
            caps(USAGE_PAGE_HIDPP_VENDOR, 0x0001, 7, 7),
            "short-ff43",
        ),
        collection(
            col_s_ff00_u2,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 7, 7),
            "short-ff00-u2",
        ),
        collection(
            col_s_ff00_u1,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 7),
            "short-ff00-u1",
        ),
        collection(
            col_long,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
            "sym-20-20",
        ),
    ]);
    assert_eq!(deduped.len(), 1);
    assert_eq!(deduped[0].path, col_long);
    assert_eq!(
        deduped[0].sibling_short_path.as_deref(),
        Some(col_s_ff00_u1)
    );

    let asym_only = deduplicate_hidpp_collections(vec![
        collection(
            col_s_ff43,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0001, 7, 20),
            "asym-7-20",
        ),
        collection(
            col_asym,
            rx,
            caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 64),
            "asym-20-64",
        ),
    ]);
    assert_eq!(asym_only.len(), 1);
    assert_eq!(asym_only[0].path, col_asym);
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

    assert!(matches!(
        encode_padded_output_report(&very_long, 20),
        Err(DomainError::InvalidPacketLength { .. })
    ));
    assert!(matches!(
        decode_input_report(&padded_20[..10], 20),
        Err(DomainError::InvalidPacketLength { .. })
    ));
    assert!(matches!(
        encode_padded_output_report(&short_req, 15),
        Err(DomainError::InvalidPacket(_))
    ));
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

    let hidpp20_long_err = HidppPacket::new(
        ReportId::Long,
        0x02,
        HIDPP_ERROR_INDEX,
        0x00,
        0x04,
        &[req_fn_sw, 0x08, 0x00],
    )
    .expect("hidpp 2.0 long error");
    assert!(is_matching_response(&request, &hidpp20_long_err));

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

    let promoted_long_req = HidppPacket::new(
        ReportId::Long,
        0x02,
        0x04,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[0x00, 0x00, 0x5A],
    )
    .expect("promoted long request");
    let raw_short_err = [0x10, 0x02, HIDPP10_ERROR_INDEX, 0x04, req_fn_sw, 0x09, 0x00];
    let decoded_short_err = decode_input_report(&raw_short_err, 7).expect("decode 7B 0x8F error");
    assert!(is_matching_response(&promoted_long_req, &decoded_short_err));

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
fn retry_classifiers_separate_busy_errors_from_resource_errors() {
    let busy_20 = short_error(HIDPP_ERROR_INDEX, 0x04, 0x08);
    let busy_10 = short_error(HIDPP10_ERROR_INDEX, 0x04, 0x07);
    let resource_10 = short_error(HIDPP10_ERROR_INDEX, 0x04, 0x09);
    let unsupported_20 = short_error(HIDPP_ERROR_INDEX, 0x04, 0x09);
    let ok_reply = sample_ok_reply();

    assert!(is_busy_hidpp_error(&busy_20));
    assert!(is_busy_hidpp_error(&busy_10));
    assert!(!is_busy_hidpp_error(&resource_10));
    assert!(!is_busy_hidpp_error(&unsupported_20));
    assert!(!is_busy_hidpp_error(&ok_reply));

    assert!(is_retryable_hidpp_error(&busy_20));
    assert!(is_retryable_hidpp_error(&busy_10));
    assert!(is_retryable_hidpp_error(&resource_10));
    assert!(!is_retryable_hidpp_error(&unsupported_20));
    assert!(!is_retryable_hidpp_error(&ok_reply));
}

#[test]
fn exchange_with_retries_returns_immediately_on_success_or_non_retryable_error() {
    let ok_reply = sample_ok_reply();
    let unsupported_20 = short_error(HIDPP_ERROR_INDEX, 0x04, 0x09);

    let mut sleeps = Vec::new();
    let mut calls = 0;
    let res = exchange_with_retries(
        &RETRY_BACKOFF_MS,
        || {
            calls += 1;
            Ok(ok_reply.clone())
        },
        |ms| sleeps.push(ms),
    )
    .expect("immediate ok");
    assert_eq!(res, ok_reply);
    assert_eq!(calls, 1);
    assert!(sleeps.is_empty());

    let mut sleeps = Vec::new();
    let mut calls = 0;
    let res = exchange_with_retries(
        &RETRY_BACKOFF_MS,
        || {
            calls += 1;
            Ok(unsupported_20.clone())
        },
        |ms| sleeps.push(ms),
    )
    .expect("non-retryable returned directly");
    assert_eq!(res, unsupported_20);
    assert_eq!(calls, 1);
    assert!(sleeps.is_empty());
}

#[test]
fn exchange_with_retries_backs_off_recovers_and_stops_after_budget() {
    let busy_20 = short_error(HIDPP_ERROR_INDEX, 0x04, 0x08);
    let busy_10 = short_error(HIDPP10_ERROR_INDEX, 0x04, 0x07);
    let resource_10 = short_error(HIDPP10_ERROR_INDEX, 0x04, 0x09);
    let ok_reply = sample_ok_reply();

    let mut sleeps = Vec::new();
    let mut seq = vec![busy_20, resource_10, ok_reply.clone()].into_iter();
    let res = exchange_with_retries(
        &RETRY_BACKOFF_MS,
        || Ok(seq.next().expect("queued response")),
        |ms| sleeps.push(ms),
    )
    .expect("recovers on 3rd attempt");
    assert_eq!(res, ok_reply);
    assert_eq!(sleeps, vec![40, 80]);

    let mut sleeps = Vec::new();
    let mut calls = 0;
    let res = exchange_with_retries(
        &RETRY_BACKOFF_MS,
        || {
            calls += 1;
            Ok(busy_10.clone())
        },
        |ms| sleeps.push(ms),
    )
    .expect("returns final error frame");
    assert_eq!(res, busy_10);
    assert_eq!(calls, 3);
    assert_eq!(sleeps, vec![40, 80]);

    let mut sleeps = Vec::new();
    let mut calls = 0;
    let err = exchange_with_retries(
        &RETRY_BACKOFF_MS,
        || {
            calls += 1;
            Err(DomainError::Transport("disconnected".into()))
        },
        |ms| sleeps.push(ms),
    )
    .expect_err("transport error propagates");
    assert!(matches!(err, DomainError::Transport(_)));
    assert_eq!(calls, 1);
    assert!(sleeps.is_empty());
}

#[test]
fn probe_retry_policy_skips_offline_resource_error_without_sleeping() {
    let resource_10 = short_error(HIDPP10_ERROR_INDEX, 0x00, 0x09);
    let busy_10 = short_error(HIDPP10_ERROR_INDEX, 0x00, 0x07);
    let ok_reply = sample_ok_reply();

    let mut sleeps = Vec::new();
    let mut calls = 0;
    let offline = exchange_with_retry_policy(
        &RETRY_BACKOFF_MS,
        || {
            calls += 1;
            Ok(resource_10.clone())
        },
        is_busy_hidpp_error,
        |ms| sleeps.push(ms),
    )
    .expect("returns offline frame immediately");
    assert_eq!(offline, resource_10);
    assert_eq!(calls, 1);
    assert!(sleeps.is_empty());

    let mut sleeps = Vec::new();
    let mut seq = vec![busy_10, ok_reply.clone()].into_iter();
    let recovered = exchange_with_retry_policy(
        &RETRY_BACKOFF_MS,
        || Ok(seq.next().expect("queued response")),
        is_busy_hidpp_error,
        |ms| sleeps.push(ms),
    )
    .expect("still retries busy during probe");
    assert_eq!(recovered, ok_reply);
    assert_eq!(sleeps, vec![40]);
}

#[test]
fn probes_direct_receiver_and_headset_dongle_indices_without_aborting() {
    let lightspeed_receiver = UsbId::logitech(0xC547);
    let bolt_receiver = UsbId::logitech(0xC548);
    let direct_headset = UsbId::logitech(0x0AAA);

    assert!(is_receiver_usb_id(lightspeed_receiver));
    assert!(is_receiver_usb_id(bolt_receiver));
    assert!(is_shared_receiver_usb_id(lightspeed_receiver));
    assert!(is_shared_receiver_usb_id(bolt_receiver));
    assert!(!is_receiver_usb_id(direct_headset));
    assert!(!is_receiver_usb_id(UsbId::new(0x1234, 0xC547)));

    let recv_order = candidate_device_indices(lightspeed_receiver);
    assert_eq!(recv_order, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF]);

    for pid in [
        0x0ABA, 0x0AB5, 0x0AFE, 0x0B1F, 0x0AC4, 0x0A87, 0x0AF7, 0x0AFB,
    ] {
        let dongle = UsbId::logitech(pid);
        assert!(is_receiver_usb_id(dongle));
        assert!(!is_shared_receiver_usb_id(dongle));
        assert_eq!(candidate_device_indices(dongle), vec![0xFF, 0x01, 0x02]);
    }
    assert!(!is_receiver_usb_id(UsbId::logitech(0x0AFC)));

    let direct_order = candidate_device_indices(direct_headset);
    assert_eq!(direct_order, vec![DIRECT_DEVICE_INDEX, 0x01]);
    assert_eq!(
        ProbeStrategy::for_usb_id(direct_headset),
        ProbeStrategy::DirectUsb
    );
    assert_eq!(
        ProbeStrategy::for_usb_id(UsbId::logitech(0x0ABA)),
        ProbeStrategy::HeadsetDongle
    );
    assert_eq!(
        ProbeStrategy::for_usb_id(lightspeed_receiver),
        ProbeStrategy::SharedReceiver
    );

    let mut direct_pings = Vec::new();
    let direct_found = probe_responsive_indices_for_usb_id(direct_headset, |idx| {
        direct_pings.push(idx);
        Ok(ProtocolVersion::new(4, 5))
    });
    assert_eq!(direct_found, vec![(0xFF, ProtocolVersion::new(4, 5))]);
    assert_eq!(direct_pings, vec![0xFF]);

    let mut direct_fallback_pings = Vec::new();
    let direct_fallback = probe_responsive_indices_for_usb_id(direct_headset, |idx| {
        direct_fallback_pings.push(idx);
        if idx == 0x01 {
            Ok(ProtocolVersion::new(4, 5))
        } else {
            Err(DomainError::Transport("timeout".into()))
        }
    });
    assert_eq!(direct_fallback, vec![(0x01, ProtocolVersion::new(4, 5))]);
    assert_eq!(direct_fallback_pings, vec![0xFF, 0x01]);

    let mut single_fp_calls = 0usize;
    let single = deduplicate_responsive_indices(vec![(0x01, ProtocolVersion::new(4, 5))], |_| {
        single_fp_calls += 1;
        Some(42)
    });
    assert_eq!(single.len(), 1);
    assert_eq!(single_fp_calls, 0);

    let deduped = deduplicate_responsive_indices(
        vec![
            (0x01, ProtocolVersion::new(4, 5)),
            (0x02, ProtocolVersion::new(4, 5)),
            (0x03, ProtocolVersion::new(4, 5)),
            (0x04, ProtocolVersion::new(4, 5)),
        ],
        |idx| match idx {
            0x01 | 0x02 => Some(100),
            0x03 => Some(200),
            _ => None,
        },
    );
    assert_eq!(
        deduped,
        vec![
            (0x01, ProtocolVersion::new(4, 5)),
            (0x03, ProtocolVersion::new(4, 5)),
            (0x04, ProtocolVersion::new(4, 5)),
        ]
    );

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
fn classifies_verified_and_uncataloged_receivers_and_direct_devices_safely() {
    for pid in [
        0xC539, 0xC53A, 0xC53D, 0xC53F, 0xC541, 0xC545, 0xC547, 0xC54B, 0xC54D,
    ] {
        let id = UsbId::logitech(pid);
        assert!(is_verified_shared_receiver_usb_id(id));
        let rx = classify_usb_device(id);
        assert_eq!(rx.id, format!("logitech-rx-{pid:04x}"));
        assert!(rx.capabilities.is_empty());
        assert_eq!(rx.connection_mode, ConnectionMode::Lightspeed);
        assert!(rx.read_only_reason.is_none());
    }

    for pid in [0xC52B, 0xC532, 0xC548, 0xC54F] {
        let id = UsbId::logitech(pid);
        assert!(is_shared_receiver_usb_id(id));
        assert!(!is_verified_shared_receiver_usb_id(id));
        let rx = classify_usb_device(id);
        assert_eq!(rx.id, format!("logitech-rx-{pid:04x}"));
        assert!(rx.capabilities.is_empty());
        assert_eq!(rx.connection_mode, ConnectionMode::Lightspeed);
        assert!(rx.read_only_reason.is_some());
    }

    let direct_mouse = classify_usb_device(UsbId::logitech(0xC094));
    assert_eq!(direct_mouse.id, "g-pro-x-lightspeed");
    assert_eq!(direct_mouse.kind, DeviceKind::Mouse);
    assert!(direct_mouse.read_only_reason.is_none());

    let superlight_2 = classify_usb_device(UsbId::logitech(0xC09B));
    assert_eq!(superlight_2.id, "g-pro-x-superlight-2");
    assert_eq!(superlight_2.kind, DeviceKind::Mouse);

    let g502_hero = classify_usb_device(UsbId::logitech(0xC08B));
    assert_eq!(g502_hero.id, "g502-hero");
    assert_eq!(g502_hero.kind, DeviceKind::Mouse);

    let direct_kb = classify_usb_device(UsbId::logitech(0xC357));
    assert_eq!(direct_kb.id, "g915-x-lightspeed-tkl");
    assert_eq!(direct_kb.kind, DeviceKind::Keyboard);

    let g915_x = classify_usb_device(UsbId::logitech(0xC356));
    assert_eq!(g915_x.id, "g915-x-lightspeed");
    assert_eq!(g915_x.kind, DeviceKind::Keyboard);

    let direct_headset = classify_usb_device(UsbId::logitech(0x0AAA));
    assert_eq!(direct_headset.id, "g-pro-x-headset");
    assert_eq!(direct_headset.kind, DeviceKind::Headset);

    let headset_dongle = classify_usb_device(UsbId::logitech(0x0ABA));
    assert_eq!(headset_dongle.id, "g-pro-x-headset");
    assert_eq!(headset_dongle.kind, DeviceKind::Headset);

    let g733_alias = classify_usb_device(UsbId::logitech(0x0B1F));
    assert_eq!(g733_alias.id, "g733-lightspeed");
    assert_eq!(g733_alias.kind, DeviceKind::Headset);

    let pro_x_2 = classify_usb_device(UsbId::logitech(0x0AF7));
    assert_eq!(pro_x_2.id, "g-pro-x-2-lightspeed");
    assert!(pro_x_2.read_only_reason.is_some());

    let uncataloged_headset = classify_usb_device(UsbId::logitech(0x0AFB));
    assert_eq!(uncataloged_headset.kind, DeviceKind::Headset);
    assert!(uncataloged_headset.read_only_reason.is_some());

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

    let redacted_ci_win = redact_sensitive_text(r"opened d:\USERS\Alice\Logs\trace.log");
    assert!(!redacted_ci_win.contains("Alice"));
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
    let invalid = collection(
        "not-used",
        UsbId::logitech(0xC547),
        caps(USAGE_PAGE_GENERIC_DESKTOP, 0x0002, 20, 20),
        "mouse",
    );
    let reject = WindowsHidTransport::open(&invalid, 0x01);
    assert!(matches!(reject, Err(DomainError::Transport(_))));
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
#[test]
fn unsupported_os_stub_returns_transport_error() {
    let err = WindowsHidTransport::enumerate_interfaces().expect_err("stub should fail");
    assert!(matches!(err, DomainError::Transport(_)));

    let valid = collection(
        "not-used",
        UsbId::logitech(0xC547),
        caps(USAGE_PAGE_HIDPP_SHORT_LONG, 0x0002, 20, 20),
        "hidpp",
    );
    let stub_open = WindowsHidTransport::open(&valid, 0x01);
    assert!(matches!(stub_open, Err(DomainError::Transport(_))));
}
