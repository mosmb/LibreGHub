//! Pure-Rust Logitech HID++ collection filtering and USB device classification.

use domain::{ConnectionMode, DeviceInfo, DeviceKind, UsbId};
use hidpp::{DeviceCatalog, ReportId};

/// Logitech, Inc. USB Vendor ID (`0x046D`).
pub const LOGITECH_VID: u16 = UsbId::LOGITECH_VID;

/// Standard vendor-defined HID++ usage page (`0xFF00`).
pub const USAGE_PAGE_HIDPP_SHORT_LONG: u16 = 0xFF00;

/// Secondary vendor-defined HID++ usage page used by newer receivers (`0xFF43`).
pub const USAGE_PAGE_HIDPP_VENDOR: u16 = 0xFF43;

/// Standard Generic Desktop usage page (mice/keyboards — MUST never be opened).
pub const USAGE_PAGE_GENERIC_DESKTOP: u16 = 0x01;

/// HID++ device index used for direct wired/USB devices.
pub const DIRECT_DEVICE_INDEX: u8 = 0xFF;

/// Maximum paired wireless slots behind a Logitech receiver (`0x01..=0x06`).
pub const MAX_RECEIVER_SLOTS: u8 = 6;

/// Report descriptor capabilities reported by Windows `HidP_GetCaps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HidReportCaps {
    /// HID usage page (must be `0xFF00` or `0xFF43`).
    pub usage_page: u16,
    /// HID usage within the usage page.
    pub usage: u16,
    /// Input report byte length including the leading report ID byte.
    pub input_report_len: usize,
    /// Output report byte length including the leading report ID byte.
    pub output_report_len: usize,
    /// Feature report byte length including the leading report ID byte.
    pub feature_report_len: usize,
}

/// Enumerated Logitech HID++ top-level collection descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidCollectionInfo {
    /// Opaque OS interface path used only to open the handle (never printed or logged).
    pub path: String,
    /// USB vendor/product identifier.
    pub usb_id: UsbId,
    /// HID report descriptor capabilities.
    pub caps: HidReportCaps,
    /// Sanitized display label safe for diagnostic logs.
    pub safe_label: String,
}

/// Returns `true` for vendor-defined Logitech HID++ usage pages (`0xFF00` or `0xFF43`).
#[must_use]
pub const fn is_hidpp_usage_page(usage_page: u16) -> bool {
    matches!(
        usage_page,
        USAGE_PAGE_HIDPP_SHORT_LONG | USAGE_PAGE_HIDPP_VENDOR
    )
}

/// Returns `true` when `len` matches an exact HID++ wire report length (7, 20, or 64 bytes).
#[must_use]
pub const fn is_hidpp_report_len(len: usize) -> bool {
    matches!(len, 7 | 20 | 64)
}

/// Returns the matching [`ReportId`] for an exact HID++ frame byte length, if valid.
#[must_use]
pub const fn report_id_for_len(len: usize) -> Option<ReportId> {
    match len {
        7 => Some(ReportId::Short),
        20 => Some(ReportId::Long),
        64 => Some(ReportId::VeryLong),
        _ => None,
    }
}

/// Returns `true` when an enumerated HID collection is safe and valid for HID++ I/O.
///
/// Enforces:
/// - Logitech vendor ID (`0x046D`)
/// - Vendor HID++ usage page (`0xFF00` or `0xFF43`), explicitly excluding `0x01` input collections
/// - Exact HID++ input and output report byte lengths (`7`, `20`, or `64`)
#[must_use]
pub const fn collection_matches_hidpp(usb_id: UsbId, caps: HidReportCaps) -> bool {
    usb_id.is_logitech()
        && is_hidpp_usage_page(caps.usage_page)
        && caps.usage_page != USAGE_PAGE_GENERIC_DESKTOP
        && is_hidpp_report_len(caps.input_report_len)
        && is_hidpp_report_len(caps.output_report_len)
}

/// Picks the largest common HID++ [`ReportId`] supported by both input and output lengths.
#[must_use]
pub fn preferred_report_id_for_caps(caps: HidReportCaps) -> Option<ReportId> {
    if !is_hidpp_usage_page(caps.usage_page)
        || !is_hidpp_report_len(caps.input_report_len)
        || !is_hidpp_report_len(caps.output_report_len)
    {
        return None;
    }
    let common = caps.input_report_len.min(caps.output_report_len);
    report_id_for_len(common)
}

/// Filters a raw list of HID collections down to safe Logitech HID++ vendor interfaces.
#[must_use]
pub fn filter_hidpp_collections(collections: Vec<HidCollectionInfo>) -> Vec<HidCollectionInfo> {
    collections
        .into_iter()
        .filter(|item| collection_matches_hidpp(item.usb_id, item.caps))
        .collect()
}

/// Maps a Logitech USB ID to catalog metadata or a fail-closed read-only fallback descriptor.
#[must_use]
pub fn classify_usb_device(usb_id: UsbId) -> DeviceInfo {
    if let Some(info) = DeviceCatalog::find_by_usb_id(usb_id) {
        return info;
    }
    let kind = match usb_id.pid {
        0x0A00..=0x0AFF => DeviceKind::Headset,
        0xC300..=0xC3FF => DeviceKind::Keyboard,
        _ => DeviceKind::Mouse,
    };
    DeviceInfo {
        id: format!("logitech-{:04x}", usb_id.pid),
        name: format!("Logitech HID++ Device ({usb_id})"),
        kind,
        usb_id,
        receiver_ids: Vec::new(),
        connection_mode: ConnectionMode::WiredUsb,
        supported_connections: vec![ConnectionMode::WiredUsb],
        capabilities: Vec::new(),
        read_only_reason: Some(
            "unrecognized Logitech PID; staying read-only pending catalog verification".to_string(),
        ),
    }
}
