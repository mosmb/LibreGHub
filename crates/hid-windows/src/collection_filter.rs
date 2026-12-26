//! Pure-Rust Logitech HID++ collection filtering, deduplication, and USB device classification.

use std::collections::HashMap;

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

/// Inclusive start of the shared Logitech Unifying/Nano/LIGHTSPEED/Bolt receiver PID range.
const SHARED_RECEIVER_PID_START: u16 = 0xC52B;

/// Inclusive end of the shared Logitech Unifying/Nano/LIGHTSPEED/Bolt receiver PID range.
const SHARED_RECEIVER_PID_END: u16 = 0xC54F;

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
    /// Optional sibling 7-byte Short collection path (`&col01`) on the same physical interface.
    ///
    /// Receivers frequently emit `0x10 ... 0x8F` errors for offline slots on the 7-byte collection
    /// even when a `0x11` (20-byte) request was written to the 20-byte collection (`&col02`).
    pub sibling_short_path: Option<String>,
    /// Report descriptor capabilities for [`Self::sibling_short_path`], when present.
    pub sibling_short_caps: Option<HidReportCaps>,
}

impl HidCollectionInfo {
    /// Constructs a collection descriptor without an attached sibling 7-byte Short collection.
    #[must_use]
    pub fn new(path: String, usb_id: UsbId, caps: HidReportCaps, safe_label: String) -> Self {
        Self {
            path,
            usb_id,
            caps,
            safe_label,
            sibling_short_path: None,
            sibling_short_caps: None,
        }
    }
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

/// Returns `true` when `usb_id` belongs to Logitech's shared multi-device receiver PID range
/// (`0xC52B..=0xC54F`), which covers Unifying, Nano, Bolt, and LIGHTSPEED dongles.
#[must_use]
pub const fn is_shared_receiver_usb_id(usb_id: UsbId) -> bool {
    usb_id.is_logitech()
        && usb_id.pid >= SHARED_RECEIVER_PID_START
        && usb_id.pid <= SHARED_RECEIVER_PID_END
}

/// Returns `true` when `usb_id` is a verified shared LIGHTSPEED receiver PID whose paired
/// peripherals are typed and hydrated dynamically from HID++ 2.0 discovery (`0x0003` / `0x0005`).
#[must_use]
pub const fn is_verified_shared_receiver_usb_id(usb_id: UsbId) -> bool {
    usb_id.is_logitech()
        && matches!(
            usb_id.pid,
            0xC539 | 0xC53A | 0xC53D | 0xC53F | 0xC541 | 0xC545 | 0xC547 | 0xC54B | 0xC54D
        )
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

/// Extracts a normalized physical-interface group key from a Windows HID device path.
///
/// Split top-level collections (`&col01`, `&col02`, `&col03`) belonging to the same physical
/// USB interface collapse to the same key, including when Windows assigns distinct trailing
/// collection indices on the 4-part instance segment (e.g. `8&1234&0&0000` vs `8&1234&0&0001`).
/// Distinct physical dongles with the same PID keep distinct keys because their parent/instance
/// prefix (e.g. `8&1111&0` vs `8&2222&0`) is preserved.
#[must_use]
pub fn physical_interface_group_key(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let mut parts = lower.split('#');
    let (Some(prefix), Some(device_id), Some(instance)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return lower;
    };
    let normalized_device_id = strip_col_segment(device_id);
    let normalized_instance = normalize_instance_segment(instance);
    format!("{prefix}#{normalized_device_id}#{normalized_instance}")
}

/// Filters and deduplicates HID++ collections by physical USB interface.
///
/// Per physical interface, selects one primary collection in preference order:
/// 1. `in=20, out=20` (`ReportId::Long`, preferring `0xFF00` over `0xFF43`)
/// 2. `in=64, out=64` (only if no 20-byte collection exists on the interface)
/// 3. `in=7, out=7` (only if neither 20-byte nor 64-byte exists on the interface)
///
/// When a non-7-byte primary collection has a sibling 7-byte Short collection on the same
/// physical interface, the best 7-byte sibling is attached as `sibling_short_path` and
/// `sibling_short_caps` so overlapped reads can catch immediate `0x10 ... 0x8F` error frames.
#[must_use]
pub fn deduplicate_hidpp_collections(
    collections: Vec<HidCollectionInfo>,
) -> Vec<HidCollectionInfo> {
    let mut group_indices: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Vec<HidCollectionInfo>> = Vec::new();

    for item in filter_hidpp_collections(collections) {
        let key = physical_interface_group_key(&item.path);
        if let Some(&idx) = group_indices.get(&key) {
            groups[idx].push(item);
        } else {
            let idx = groups.len();
            group_indices.insert(key, idx);
            groups.push(vec![item]);
        }
    }

    groups
        .into_iter()
        .filter_map(select_group_primary)
        .collect()
}

fn select_group_primary(mut items: Vec<HidCollectionInfo>) -> Option<HidCollectionInfo> {
    if items.is_empty() {
        return None;
    }
    let primary_pos = items
        .iter()
        .enumerate()
        .min_by_key(|(_, item)| collection_rank(item.caps))
        .map(|(idx, _)| idx)?;

    let mut primary = items.swap_remove(primary_pos);
    if !is_short_collection(primary.caps) {
        let sibling_short = items
            .into_iter()
            .filter(|item| is_short_collection(item.caps))
            .min_by_key(|item| short_sibling_rank(item.caps));
        if let Some(short) = sibling_short {
            primary.sibling_short_path = Some(short.path);
            primary.sibling_short_caps = Some(short.caps);
        }
    }
    Some(primary)
}

const fn is_short_collection(caps: HidReportCaps) -> bool {
    caps.input_report_len == ReportId::Short.frame_len()
        && caps.output_report_len == ReportId::Short.frame_len()
}

fn collection_rank(caps: HidReportCaps) -> (u8, u8, u8) {
    let len_rank = if caps.input_report_len == ReportId::Long.frame_len()
        && caps.output_report_len == ReportId::Long.frame_len()
    {
        0
    } else if caps.input_report_len == ReportId::VeryLong.frame_len()
        && caps.output_report_len == ReportId::VeryLong.frame_len()
    {
        1
    } else if is_short_collection(caps) {
        2
    } else {
        match preferred_report_id_for_caps(caps) {
            Some(ReportId::Long) => 3,
            Some(ReportId::VeryLong) => 4,
            Some(ReportId::Short) => 5,
            None => 6,
        }
    };
    let page_rank = usage_page_rank(caps.usage_page);
    let usage_rank = match (len_rank, caps.usage) {
        (0, 0x0002) | (2, 0x0001) => 0,
        _ => 1,
    };
    (len_rank, page_rank, usage_rank)
}

const fn short_sibling_rank(caps: HidReportCaps) -> (u8, u8) {
    let usage_rank = if caps.usage == 0x0001 { 0 } else { 1 };
    (usage_page_rank(caps.usage_page), usage_rank)
}

const fn usage_page_rank(usage_page: u16) -> u8 {
    match usage_page {
        USAGE_PAGE_HIDPP_SHORT_LONG => 0,
        USAGE_PAGE_HIDPP_VENDOR => 1,
        _ => 2,
    }
}

fn strip_col_segment(device_id: &str) -> String {
    device_id
        .split('&')
        .filter(|seg| match seg.strip_prefix("col") {
            Some(rest) => rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_hexdigit()),
            None => true,
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn normalize_instance_segment(instance: &str) -> String {
    let segs: Vec<&str> = instance.split('&').collect();
    if segs.len() == 4 && !segs[3].is_empty() && segs[3].bytes().all(|b| b.is_ascii_hexdigit()) {
        segs[..3].join("&")
    } else {
        instance.to_string()
    }
}

/// Maps a Logitech USB ID to catalog metadata, a neutral shared-receiver placeholder, or a
/// fail-closed read-only fallback descriptor.
#[must_use]
pub fn classify_usb_device(usb_id: UsbId) -> DeviceInfo {
    if is_shared_receiver_usb_id(usb_id) {
        let read_only_reason = if is_verified_shared_receiver_usb_id(usb_id) {
            None
        } else {
            Some(
                "unrecognized Logitech receiver PID; staying read-only pending catalog verification"
                    .to_string(),
            )
        };
        return DeviceInfo {
            id: format!("logitech-rx-{:04x}", usb_id.pid),
            name: format!("Logitech LIGHTSPEED Receiver ({usb_id})"),
            kind: DeviceKind::Mouse,
            usb_id,
            receiver_ids: vec![usb_id],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed],
            capabilities: Vec::new(),
            read_only_reason,
        };
    }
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
