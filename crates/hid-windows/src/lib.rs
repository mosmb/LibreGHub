//! Isolated native cross-platform USB HID transport adapter for Logitech HID++ 2.0 devices.
//!
//! All OS FFI `unsafe` code is confined strictly to `win32_ffi.rs` (`windows`),
//! `linux_hidraw.rs` (`linux`), and `macos_iokit.rs` (`macos`).

pub mod collection_filter;
pub mod device_probe;
pub mod frame_codec;
pub mod hid_descriptor;
pub mod linux_hidraw;
pub mod macos_iokit;
pub mod native_transport;
pub mod sanitize;
pub mod virtual_bus;
#[cfg(windows)]
mod win32_ffi;
pub mod windows_transport;

pub use collection_filter::{
    classify_usb_device, collection_matches_hidpp, deduplicate_hidpp_collections,
    filter_hidpp_collections, is_hidpp_report_len, is_hidpp_usage_page, is_shared_receiver_usb_id,
    is_verified_shared_receiver_usb_id, physical_interface_group_key, preferred_report_id_for_caps,
    HidCollectionInfo, HidReportCaps, DIRECT_DEVICE_INDEX, LOGITECH_VID, MAX_RECEIVER_SLOTS,
    USAGE_PAGE_GENERIC_DESKTOP, USAGE_PAGE_HIDPP_SHORT_LONG, USAGE_PAGE_HIDPP_VENDOR,
};
pub use device_probe::{
    candidate_device_indices, deduplicate_responsive_indices, is_receiver_usb_id,
    probe_and_deduplicate_with, probe_responsive_indices, probe_responsive_indices_for_usb_id,
    ProbeStrategy, CANDIDATE_DEVICE_INDICES,
};
pub use frame_codec::{
    decode_input_report, encode_padded_output_report, exchange_with_retries,
    exchange_with_retry_policy, is_busy_hidpp_error, is_matching_response,
    is_retryable_hidpp_error, RETRY_BACKOFF_MS,
};
pub use hid_descriptor::{
    parse_hidpp_report_caps, parse_hidpp_report_caps_with_ids, MAX_DESCRIPTOR_BYTES,
};
pub use linux_hidraw::{
    decode_linux_input_frame, enumerate_hidraw_from_sysfs, linux_open_error_message,
    parse_hidraw_uevent, select_linux_hidraw_caps, LinuxHidrawMetadata, HID_BUS_BLUETOOTH,
    HID_BUS_USB,
};
pub use macos_iokit::{
    build_iokit_path, filter_and_deduplicate_iokit_devices, iokit_group_key,
    macos_open_error_message, parse_iokit_path, MacOsDeviceProperties, IO_RETURN_NOT_PERMITTED,
};
pub use native_transport::{NativeHidTransport, DEFAULT_IO_TIMEOUT_MS};
pub use sanitize::{redact_sensitive_text, sanitize_device_label, sanitize_interface_label};
pub use virtual_bus::{
    RawWireFrame, VirtualHidBus, VirtualHidResponder, VirtualHidTransport, VirtualUsbDevice,
    WireChannel, WireExchangeRecord,
};
pub use windows_transport::WindowsHidTransport;
