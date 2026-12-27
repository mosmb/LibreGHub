#![cfg_attr(target_os = "macos", allow(unsafe_code))]
//! Native macOS `IOKit` (`IOHIDManager`/`IOHIDDevice`) transport backend for Logitech HID++ 2.0.
//!
//! Pure-Rust matching, path construction, and grouping helpers compile and run unit tests on all
//! OSes. Minimal `IOKit` and `CoreFoundation` framework FFI is confined strictly to
//! `#[cfg(target_os = "macos")]`.

use std::collections::HashMap;

use domain::UsbId;
use hidpp::ReportId;

use crate::collection_filter::{
    collection_matches_hidpp, preferred_report_id_for_caps, HidCollectionInfo, HidReportCaps,
    USAGE_PAGE_HIDPP_SHORT_LONG, USAGE_PAGE_HIDPP_VENDOR,
};
use crate::sanitize::sanitize_interface_label;

/// `kIOReturnNotPermitted` (`iokit_common_err(0x2e2)`).
pub const IO_RETURN_NOT_PERMITTED: i32 = 0xE000_02E2_u32 as i32;

/// Enumerated macOS IOKit device metadata used for pure-Rust filtering and deduplication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacOsDeviceProperties {
    /// USB vendor/product identifier.
    pub usb_id: UsbId,
    /// USB topology `LocationID` used to group split collections on one physical dongle.
    pub location_id: u32,
    /// HID report descriptor capabilities reported by IOKit.
    pub caps: HidReportCaps,
}

/// Builds an opaque internal macOS IOKit interface path (never logs serial numbers).
#[must_use]
pub fn build_iokit_path(usb_id: UsbId, location_id: u32, usage_page: u16, usage: u16) -> String {
    format!(
        "iokit://{:04x}:{:04x}:{location_id:08x}:{usage_page:04x}:{usage:04x}",
        usb_id.vid, usb_id.pid
    )
}

/// Parses an internal `iokit://` path produced by [`build_iokit_path`].
#[must_use]
pub fn parse_iokit_path(path: &str) -> Option<(UsbId, u32, u16, u16)> {
    let rest = path.strip_prefix("iokit://")?;
    let mut parts = rest.split(':');
    let vid = u16::from_str_radix(parts.next()?, 16).ok()?;
    let pid = u16::from_str_radix(parts.next()?, 16).ok()?;
    let location_id = u32::from_str_radix(parts.next()?, 16).ok()?;
    let usage_page = u16::from_str_radix(parts.next()?, 16).ok()?;
    let usage = u16::from_str_radix(parts.next()?, 16).ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((UsbId::new(vid, pid), location_id, usage_page, usage))
}

/// Builds a grouping key combining USB ID and physical USB `LocationID`.
#[must_use]
pub fn iokit_group_key(usb_id: UsbId, location_id: u32) -> String {
    format!("{:04x}:{:04x}:{location_id:08x}", usb_id.vid, usb_id.pid)
}

/// Formats an actionable error message for a failed macOS IOKit HID open call.
#[must_use]
pub fn macos_open_error_message(io_return: i32) -> String {
    if io_return == IO_RETURN_NOT_PERMITTED {
        "macOS denied HID access (kIOReturnNotPermitted); grant Input Monitoring permission to LibreGHub (or your terminal) in System Settings -> Privacy & Security -> Input Monitoring".to_string()
    } else {
        format!(
            "IOHIDDeviceOpen failed with IOReturn 0x{:08X}",
            io_return as u32
        )
    }
}

/// Filters IOKit HID devices to Logitech HID++ vendor collections and deduplicates split
/// Short/Long collections sharing the same `(VendorID, ProductID, LocationID)`.
#[must_use]
pub fn filter_and_deduplicate_iokit_devices(
    devices: Vec<MacOsDeviceProperties>,
) -> Vec<HidCollectionInfo> {
    let mut group_indices: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<(String, Vec<MacOsDeviceProperties>)> = Vec::new();

    for dev in devices {
        if !collection_matches_hidpp(dev.usb_id, dev.caps) {
            continue;
        }
        let key = iokit_group_key(dev.usb_id, dev.location_id);
        if let Some(&idx) = group_indices.get(&key) {
            groups[idx].1.push(dev);
        } else {
            let idx = groups.len();
            group_indices.insert(key.clone(), idx);
            groups.push((key, vec![dev]));
        }
    }

    groups
        .into_iter()
        .filter_map(|(_, mut items)| {
            let primary_pos = items
                .iter()
                .enumerate()
                .min_by_key(|(_, item)| iokit_caps_rank(item.caps))
                .map(|(idx, _)| idx)?;
            let primary = items.swap_remove(primary_pos);
            let mut info = HidCollectionInfo::new(
                build_iokit_path(
                    primary.usb_id,
                    primary.location_id,
                    primary.caps.usage_page,
                    primary.caps.usage,
                ),
                primary.usb_id,
                primary.caps,
                sanitize_interface_label(
                    primary.usb_id,
                    primary.caps.usage_page,
                    primary.caps.usage,
                    primary.caps.input_report_len,
                    primary.caps.output_report_len,
                ),
            );
            let is_short = is_short_caps(primary.caps);
            if !is_short {
                if let Some(short) = items
                    .into_iter()
                    .filter(|item| is_short_caps(item.caps))
                    .min_by_key(|item| iokit_caps_rank(item.caps))
                {
                    info.sibling_short_path = Some(build_iokit_path(
                        short.usb_id,
                        short.location_id,
                        short.caps.usage_page,
                        short.caps.usage,
                    ));
                    info.sibling_short_caps = Some(short.caps);
                }
            }
            Some(info)
        })
        .collect()
}

const fn is_short_caps(caps: HidReportCaps) -> bool {
    caps.input_report_len == ReportId::Short.frame_len()
        && caps.output_report_len == ReportId::Short.frame_len()
}

fn iokit_caps_rank(caps: HidReportCaps) -> (u8, u8, u8) {
    let len_rank = if caps.input_report_len == ReportId::Long.frame_len()
        && caps.output_report_len == ReportId::Long.frame_len()
    {
        0
    } else if caps.input_report_len == ReportId::VeryLong.frame_len()
        && caps.output_report_len == ReportId::VeryLong.frame_len()
    {
        1
    } else if is_short_caps(caps) {
        2
    } else {
        match preferred_report_id_for_caps(caps) {
            Some(ReportId::Long) => 3,
            Some(ReportId::VeryLong) => 4,
            Some(ReportId::Short) => 5,
            None => 6,
        }
    };
    let page_rank = match caps.usage_page {
        USAGE_PAGE_HIDPP_SHORT_LONG => 0,
        USAGE_PAGE_HIDPP_VENDOR => 1,
        _ => 2,
    };
    let usage_rank = match (len_rank, caps.usage) {
        (0, 0x0002) | (2, 0x0001) => 0,
        _ => 1,
    };
    (len_rank, page_rank, usage_rank)
}

#[cfg(target_os = "macos")]
mod ffi {
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use domain::{DomainError, UsbId};

    use super::{
        filter_and_deduplicate_iokit_devices, macos_open_error_message, parse_iokit_path,
        MacOsDeviceProperties,
    };
    use crate::collection_filter::{
        collection_matches_hidpp, HidCollectionInfo, HidReportCaps, LOGITECH_VID,
    };

    type CFIndex = isize;
    type CFTypeRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFNumberRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFSetRef = *const c_void;
    type CFRunLoopRef = *const c_void;
    type IOHIDManagerRef = *mut c_void;
    type IOHIDDeviceRef = *mut c_void;
    type IOReturn = i32;
    type IOOptionBits = u32;
    type IOHIDReportType = i32;
    type CFRunLoopRunResult = i32;

    const K_IO_RETURN_SUCCESS: IOReturn = 0;
    const K_IOHID_OPTIONS_TYPE_NONE: IOOptionBits = 0;
    const K_IOHID_MANAGER_OPTION_INDEPENDENT_DEVICES: IOOptionBits = 0x8;
    const K_IOHID_REPORT_TYPE_OUTPUT: IOHIDReportType = 1;
    const K_CF_NUMBER_SINT32_TYPE: CFIndex = 3;
    const K_CF_NUMBER_SINT64_TYPE: CFIndex = 4;
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_RUN_LOOP_RUN_FINISHED: CFRunLoopRunResult = 1;
    const K_CF_RUN_LOOP_RUN_TIMED_OUT: CFRunLoopRunResult = 3;

    const PRIVATE_RUN_LOOP_MODE: &str = "io.libreghub.hidpp";

    type IOHIDReportCallback = Option<
        extern "C" fn(
            context: *mut c_void,
            result: IOReturn,
            sender: *mut c_void,
            report_type: IOHIDReportType,
            report_id: u32,
            report: *mut u8,
            report_length: CFIndex,
        ),
    >;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFAllocatorDefault: CFAllocatorRef;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;

        fn CFRelease(cf: CFTypeRef);
        fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
        fn CFGetTypeID(cf: CFTypeRef) -> usize;
        fn CFNumberGetTypeID() -> usize;
        fn CFStringCreateWithBytes(
            alloc: CFAllocatorRef,
            bytes: *const u8,
            num_bytes: CFIndex,
            encoding: u32,
            is_external_representation: u8,
        ) -> CFStringRef;
        fn CFNumberCreate(
            allocator: CFAllocatorRef,
            the_type: CFIndex,
            value_ptr: *const c_void,
        ) -> CFNumberRef;
        fn CFNumberGetValue(number: CFNumberRef, the_type: CFIndex, value_ptr: *mut c_void) -> u8;
        fn CFDictionaryCreate(
            allocator: CFAllocatorRef,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            num_values: CFIndex,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFDictionaryRef;
        fn CFSetGetCount(the_set: CFSetRef) -> CFIndex;
        fn CFSetGetValues(the_set: CFSetRef, values: *mut CFTypeRef);
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopRunInMode(
            mode: CFStringRef,
            seconds: f64,
            return_after_source_handled: u8,
        ) -> CFRunLoopRunResult;
    }

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOHIDManagerCreate(allocator: CFAllocatorRef, options: IOOptionBits) -> IOHIDManagerRef;
        fn IOHIDManagerSetDeviceMatching(manager: IOHIDManagerRef, matching: CFDictionaryRef);
        fn IOHIDManagerOpen(manager: IOHIDManagerRef, options: IOOptionBits) -> IOReturn;
        fn IOHIDManagerClose(manager: IOHIDManagerRef, options: IOOptionBits) -> IOReturn;
        fn IOHIDManagerCopyDevices(manager: IOHIDManagerRef) -> CFSetRef;

        fn IOHIDDeviceGetProperty(device: IOHIDDeviceRef, key: CFStringRef) -> CFTypeRef;
        fn IOHIDDeviceOpen(device: IOHIDDeviceRef, options: IOOptionBits) -> IOReturn;
        fn IOHIDDeviceClose(device: IOHIDDeviceRef, options: IOOptionBits) -> IOReturn;
        fn IOHIDDeviceScheduleWithRunLoop(
            device: IOHIDDeviceRef,
            run_loop: CFRunLoopRef,
            run_loop_mode: CFStringRef,
        );
        fn IOHIDDeviceUnscheduleFromRunLoop(
            device: IOHIDDeviceRef,
            run_loop: CFRunLoopRef,
            run_loop_mode: CFStringRef,
        );
        fn IOHIDDeviceRegisterInputReportCallback(
            device: IOHIDDeviceRef,
            report: *mut u8,
            report_length: CFIndex,
            callback: IOHIDReportCallback,
            context: *mut c_void,
        );
        fn IOHIDDeviceSetReport(
            device: IOHIDDeviceRef,
            report_type: IOHIDReportType,
            report_id: CFIndex,
            report: *const u8,
            report_length: CFIndex,
        ) -> IOReturn;
    }

    struct OwnedCf(CFTypeRef);

    impl OwnedCf {
        fn new(ptr: CFTypeRef) -> Option<Self> {
            if ptr.is_null() {
                None
            } else {
                Some(Self(ptr))
            }
        }

        fn as_ptr(&self) -> CFTypeRef {
            self.0
        }
    }

    impl Drop for OwnedCf {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an owned CoreFoundation object released once on drop.
                unsafe {
                    CFRelease(self.0);
                }
            }
        }
    }

    struct OwnedHidManager {
        raw: IOHIDManagerRef,
        opened: bool,
    }

    impl OwnedHidManager {
        fn create_for_logitech() -> Result<Self, DomainError> {
            // SAFETY: Uses CoreFoundation default allocator and `kIOHIDManagerOptionIndependentDevices`
            // so enumerating/closing the manager never opens 0x01 keyboards/mice or closes
            // independently opened `IOHIDDeviceRef` handles.
            let raw = unsafe {
                IOHIDManagerCreate(
                    kCFAllocatorDefault,
                    K_IOHID_MANAGER_OPTION_INDEPENDENT_DEVICES,
                )
            };
            if raw.is_null() {
                return Err(DomainError::Transport(
                    "IOHIDManagerCreate returned null".into(),
                ));
            }
            let mut manager = Self { raw, opened: false };
            let matching = create_vendor_matching_dict(LOGITECH_VID)?;
            // SAFETY: `manager.raw` and `matching` are valid CF objects.
            unsafe {
                IOHIDManagerSetDeviceMatching(manager.raw, matching.as_ptr());
            }
            // SAFETY: Opens manager with non-seizing options.
            let rc = unsafe { IOHIDManagerOpen(manager.raw, K_IOHID_OPTIONS_TYPE_NONE) };
            if rc != K_IO_RETURN_SUCCESS {
                return Err(DomainError::Transport(macos_open_error_message(rc)));
            }
            manager.opened = true;
            Ok(manager)
        }

        fn copy_devices(&self) -> Vec<IOHIDDeviceRef> {
            // SAFETY: `self.raw` is a valid opened IOHIDManagerRef.
            let set_ptr = unsafe { IOHIDManagerCopyDevices(self.raw) };
            let Some(set) = OwnedCf::new(set_ptr) else {
                return Vec::new();
            };
            // SAFETY: `set` is a valid CFSetRef of IOHIDDeviceRef pointers.
            let count = unsafe { CFSetGetCount(set.as_ptr()) };
            if count <= 0 {
                return Vec::new();
            }
            let mut values: Vec<CFTypeRef> = vec![null(); count as usize];
            // SAFETY: `values` has space for `count` pointers matching CFSetGetCount.
            unsafe {
                CFSetGetValues(set.as_ptr(), values.as_mut_ptr());
            }
            values
                .into_iter()
                .filter(|p| !p.is_null())
                .map(|p| {
                    // Retain each device so it survives after `set` is released.
                    // SAFETY: `p` is a valid CFTypeRef belonging to `set`.
                    unsafe { CFRetain(p) as IOHIDDeviceRef }
                })
                .collect()
        }
    }

    impl Drop for OwnedHidManager {
        fn drop(&mut self) {
            // SAFETY: `self.raw` is exclusively owned; close only if open, then release.
            unsafe {
                if self.opened {
                    let _ = IOHIDManagerClose(self.raw, K_IOHID_OPTIONS_TYPE_NONE);
                }
                CFRelease(self.raw.cast::<c_void>());
            }
        }
    }

    fn cf_string(text: &str) -> Result<OwnedCf, DomainError> {
        let bytes = text.as_bytes();
        // SAFETY: `bytes` lives across CFStringCreateWithBytes and is valid UTF-8.
        let ptr = unsafe {
            CFStringCreateWithBytes(
                kCFAllocatorDefault,
                bytes.as_ptr(),
                bytes.len() as CFIndex,
                K_CF_STRING_ENCODING_UTF8,
                0,
            )
        };
        OwnedCf::new(ptr)
            .ok_or_else(|| DomainError::Transport("CFStringCreateWithBytes failed".into()))
    }

    fn create_vendor_matching_dict(vid: u16) -> Result<OwnedCf, DomainError> {
        let key = cf_string("VendorID")?;
        let vid_i32 = i32::from(vid);
        // SAFETY: `vid_i32` lives across CFNumberCreate.
        let val_ptr = unsafe {
            CFNumberCreate(
                kCFAllocatorDefault,
                K_CF_NUMBER_SINT32_TYPE,
                (&vid_i32 as *const i32).cast::<c_void>(),
            )
        };
        let val = OwnedCf::new(val_ptr)
            .ok_or_else(|| DomainError::Transport("CFNumberCreate failed".into()))?;
        let keys = [key.as_ptr()];
        let values = [val.as_ptr()];
        // SAFETY: `keys` and `values` each hold 1 valid CFTypeRef; standard CF callbacks retain them.
        // Use `addr_of!` on opaque `c_void` statics to avoid forming references to uninitialized data.
        let dict_ptr = unsafe {
            CFDictionaryCreate(
                kCFAllocatorDefault,
                keys.as_ptr(),
                values.as_ptr(),
                1,
                std::ptr::addr_of!(kCFTypeDictionaryKeyCallBacks),
                std::ptr::addr_of!(kCFTypeDictionaryValueCallBacks),
            )
        };
        OwnedCf::new(dict_ptr)
            .ok_or_else(|| DomainError::Transport("CFDictionaryCreate failed".into()))
    }

    fn get_int_property(device: IOHIDDeviceRef, key_name: &str) -> Option<i64> {
        let key = cf_string(key_name).ok()?;
        // SAFETY: `device` and `key` are valid CF objects; returned value follows Get rule.
        let val = unsafe { IOHIDDeviceGetProperty(device, key.as_ptr()) };
        if val.is_null() {
            return None;
        }
        // SAFETY: `val` is a non-null CFTypeRef returned by `IOHIDDeviceGetProperty`.
        if unsafe { CFGetTypeID(val) != CFNumberGetTypeID() } {
            return None;
        }
        let mut out: i64 = 0;
        // SAFETY: `val` was verified to be a CFNumber and `out` is valid for writes.
        let ok = unsafe {
            CFNumberGetValue(
                val,
                K_CF_NUMBER_SINT64_TYPE,
                (&mut out as *mut i64).cast::<c_void>(),
            )
        };
        if ok != 0 {
            Some(out)
        } else {
            None
        }
    }

    fn read_device_properties(device: IOHIDDeviceRef) -> Option<MacOsDeviceProperties> {
        let vid = u16::try_from(get_int_property(device, "VendorID")?).ok()?;
        let pid = u16::try_from(get_int_property(device, "ProductID")?).ok()?;
        let usage_page = u16::try_from(get_int_property(device, "PrimaryUsagePage")?).ok()?;
        let usage = u16::try_from(get_int_property(device, "PrimaryUsage")?).ok()?;
        let input_len = usize::try_from(get_int_property(device, "MaxInputReportSize")?).ok()?;
        let output_len = usize::try_from(get_int_property(device, "MaxOutputReportSize")?).ok()?;
        let feature_len = get_int_property(device, "MaxFeatureReportSize")
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or(0);
        let location_id = get_int_property(device, "LocationID")
            .map(|v| (v as u64) as u32)
            .unwrap_or(0);

        Some(MacOsDeviceProperties {
            usb_id: UsbId::new(vid, pid),
            location_id,
            caps: HidReportCaps {
                usage_page,
                usage,
                input_report_len: input_len,
                output_report_len: output_len,
                feature_report_len: feature_len,
            },
        })
    }

    /// Enumerates connected Logitech (`0x046D`) HID++ vendor interfaces via macOS `IOKit`.
    pub(crate) fn enumerate_logitech_hidpp_interfaces(
    ) -> Result<Vec<HidCollectionInfo>, DomainError> {
        let manager = OwnedHidManager::create_for_logitech()?;
        let devices = manager.copy_devices();
        let mut props = Vec::new();
        for dev in devices {
            if let Some(meta) = read_device_properties(dev) {
                props.push(meta);
            }
            // SAFETY: Paired with CFRetain in `copy_devices`.
            unsafe {
                CFRelease(dev.cast::<c_void>());
            }
        }
        Ok(filter_and_deduplicate_iokit_devices(props))
    }

    extern "C" fn input_report_callback(
        context: *mut c_void,
        result: IOReturn,
        _sender: *mut c_void,
        _report_type: IOHIDReportType,
        _report_id: u32,
        report: *mut u8,
        report_length: CFIndex,
    ) {
        if context.is_null()
            || report.is_null()
            || report_length <= 0
            || result != K_IO_RETURN_SUCCESS
        {
            return;
        }
        // SAFETY: `context` points to `MacOsHidHandle`'s boxed `VecDeque<Vec<u8>>` and callback is
        // only invoked while the handle is alive on its owning run loop thread.
        let queue = unsafe { &mut *(context.cast::<VecDeque<Vec<u8>>>()) };
        // SAFETY: IOKit guarantees `report` points to `report_length` readable bytes during callback.
        let slice = unsafe { std::slice::from_raw_parts(report, report_length as usize) };
        if queue.len() >= 64 {
            let _ = queue.pop_front();
        }
        queue.push_back(slice.to_vec());
    }

    /// Open macOS `IOHIDDeviceRef` handle with a private `CFRunLoop` mode and input report queue.
    pub(crate) struct MacOsHidHandle {
        device: IOHIDDeviceRef,
        mode: OwnedCf,
        run_loop: CFRunLoopRef,
        report_buf: *mut [u8; 64],
        queue: *mut VecDeque<Vec<u8>>,
        opened: bool,
        scheduled: bool,
    }

    impl MacOsHidHandle {
        pub(crate) fn open(path: &str) -> Result<Self, DomainError> {
            let (target_usb_id, target_loc, target_up, target_usage) = parse_iokit_path(path)
                .ok_or_else(|| {
                    DomainError::Transport("invalid internal macOS IOKit interface path".into())
                })?;

            let manager = OwnedHidManager::create_for_logitech()?;
            let devices = manager.copy_devices();
            let mut matched: Option<IOHIDDeviceRef> = None;

            for dev in devices {
                if matched.is_none() {
                    if let Some(meta) = read_device_properties(dev) {
                        if collection_matches_hidpp(meta.usb_id, meta.caps)
                            && meta.usb_id == target_usb_id
                            && meta.location_id == target_loc
                            && meta.caps.usage_page == target_up
                            && meta.caps.usage == target_usage
                        {
                            matched = Some(dev);
                            continue;
                        }
                    }
                }
                // SAFETY: Paired with CFRetain in `copy_devices`.
                unsafe {
                    CFRelease(dev.cast::<c_void>());
                }
            }

            let device = matched.ok_or_else(|| {
                DomainError::Transport("Logitech HID++ device no longer connected".into())
            })?;

            // Create run-loop mode string before opening `device` so failure cannot leak an open handle.
            let mode = match cf_string(PRIVATE_RUN_LOOP_MODE) {
                Ok(m) => m,
                Err(err) => {
                    // SAFETY: Release retained device handle before returning error.
                    unsafe {
                        CFRelease(device.cast::<c_void>());
                    }
                    return Err(err);
                }
            };

            // SAFETY: Opens the retained device handle without seizing exclusive system access.
            let rc = unsafe { IOHIDDeviceOpen(device, K_IOHID_OPTIONS_TYPE_NONE) };
            if rc != K_IO_RETURN_SUCCESS {
                // SAFETY: Release retained device handle before returning error.
                unsafe {
                    CFRelease(device.cast::<c_void>());
                }
                return Err(DomainError::Transport(macos_open_error_message(rc)));
            }

            // SAFETY: Returns the current thread's CFRunLoop.
            let run_loop = unsafe { CFRunLoopGetCurrent() };
            let report_buf = Box::into_raw(Box::new([0u8; 64]));
            let queue = Box::into_raw(Box::new(VecDeque::<Vec<u8>>::new()));

            // SAFETY: `report_buf` and `queue` stay heap-allocated as raw pointers (never aliased
            // by a live Rust `Box` or `&mut`) until after callback unregistration, unscheduling,
            // device close, and `CFRelease` inside `Drop`.
            unsafe {
                IOHIDDeviceScheduleWithRunLoop(device, run_loop, mode.as_ptr());
                IOHIDDeviceRegisterInputReportCallback(
                    device,
                    report_buf.cast::<u8>(),
                    64,
                    Some(input_report_callback),
                    queue.cast::<c_void>(),
                );
            }

            Ok(Self {
                device,
                mode,
                run_loop,
                report_buf,
                queue,
                opened: true,
                scheduled: true,
            })
        }

        pub(crate) fn pop_buffered_report(&self) -> Option<Vec<u8>> {
            // SAFETY: `self.queue` is exclusively owned by this handle while not inside callback.
            unsafe { (*self.queue).pop_front() }
        }

        pub(crate) fn drain_pending_reports(&self) {
            // SAFETY: Pumps only the private run loop mode for 0 seconds.
            unsafe {
                let _ = CFRunLoopRunInMode(self.mode.as_ptr(), 0.0, 0);
            }
            // SAFETY: `self.queue` is exclusively owned by this handle while not inside callback.
            unsafe {
                (*self.queue).clear();
            }
        }

        pub(crate) fn write_output_report(&self, data: &[u8]) -> Result<(), DomainError> {
            let report_id = *data.first().ok_or_else(|| {
                DomainError::Transport("cannot send empty HID output report".into())
            })?;
            // SAFETY: `self.device` is open and `data` lives across the synchronous SetReport call.
            let rc = unsafe {
                IOHIDDeviceSetReport(
                    self.device,
                    K_IOHID_REPORT_TYPE_OUTPUT,
                    CFIndex::from(report_id),
                    data.as_ptr(),
                    data.len() as CFIndex,
                )
            };
            if rc != K_IO_RETURN_SUCCESS {
                return Err(DomainError::Transport(format!(
                    "IOHIDDeviceSetReport failed with IOReturn 0x{:08X}",
                    rc as u32
                )));
            }
            Ok(())
        }

        pub(crate) fn wait_for_report(
            &self,
            timeout_ms: u32,
        ) -> Result<Option<Vec<u8>>, DomainError> {
            if let Some(front) = self.pop_buffered_report() {
                return Ok(Some(front));
            }
            let seconds = f64::from(timeout_ms) / 1000.0;
            // SAFETY: Pumps private run loop mode until one source fires or timeout elapses.
            let res = unsafe { CFRunLoopRunInMode(self.mode.as_ptr(), seconds, 1) };
            if let Some(front) = self.pop_buffered_report() {
                return Ok(Some(front));
            }
            if res == K_CF_RUN_LOOP_RUN_FINISHED {
                return Err(DomainError::Transport(
                    "macOS IOKit device disconnected (run loop finished)".into(),
                ));
            }
            if res == K_CF_RUN_LOOP_RUN_TIMED_OUT {
                return Ok(None);
            }
            Ok(None)
        }
    }

    impl Drop for MacOsHidHandle {
        fn drop(&mut self) {
            // CRITICAL ORDER: unregister callback -> unschedule from run loop -> close device ->
            // release device -> free `report_buf` and `queue` boxes. Zero dangling/aliased pointers.
            // SAFETY: All pointers remain valid through unregistration, close, and release.
            unsafe {
                if self.scheduled {
                    IOHIDDeviceRegisterInputReportCallback(
                        self.device,
                        self.report_buf.cast::<u8>(),
                        64,
                        None,
                        null_mut(),
                    );
                    IOHIDDeviceUnscheduleFromRunLoop(
                        self.device,
                        self.run_loop,
                        self.mode.as_ptr(),
                    );
                    self.scheduled = false;
                }
                if self.opened {
                    let _ = IOHIDDeviceClose(self.device, K_IOHID_OPTIONS_TYPE_NONE);
                    self.opened = false;
                }
                CFRelease(self.device.cast::<c_void>());
                if !self.report_buf.is_null() {
                    drop(Box::from_raw(self.report_buf));
                    self.report_buf = null_mut();
                }
                if !self.queue.is_null() {
                    drop(Box::from_raw(self.queue));
                    self.queue = null_mut();
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use ffi::{enumerate_logitech_hidpp_interfaces, MacOsHidHandle};
