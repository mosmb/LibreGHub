#![allow(unsafe_code)]
//! Minimal zero-dependency Win32 HID / SetupAPI / Kernel32 FFI bindings and RAII guards.
//!
//! This is the ONLY file in the entire LibreGHub repository permitted to contain `unsafe`.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use domain::{DomainError, UsbId};

use crate::collection_filter::{
    collection_matches_hidpp, deduplicate_hidpp_collections, HidCollectionInfo, HidReportCaps,
};
use crate::sanitize::sanitize_interface_label;

type Bool = i32;
type Boolean = u8;
type Handle = isize;
type NtStatus = i32;

const INVALID_HANDLE_VALUE: Handle = -1;
const HIDP_STATUS_SUCCESS: NtStatus = 0x0011_0000;

const DIGCF_PRESENT: u32 = 0x0000_0002;
const DIGCF_DEVICEINTERFACE: u32 = 0x0000_0010;

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_GEN_FAILURE: u32 = 31;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_NO_MORE_ITEMS: u32 = 259;
const ERROR_IO_PENDING: u32 = 997;
const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_OBJECT_1: u32 = 1;
const WAIT_TIMEOUT: u32 = 258;
const WAIT_FAILED: u32 = 0xFFFF_FFFF;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct SpDeviceInterfaceData {
    cb_size: u32,
    interface_class_guid: Guid,
    flags: u32,
    reserved: usize,
}

#[repr(C)]
struct HiddAttributes {
    size: u32,
    vendor_id: u16,
    product_id: u16,
    version_number: u16,
}

#[repr(C)]
struct HidpCaps {
    usage: u16,
    usage_page: u16,
    input_report_byte_length: u16,
    output_report_byte_length: u16,
    feature_report_byte_length: u16,
    reserved: [u16; 17],
    number_link_collection_nodes: u16,
    number_input_button_caps: u16,
    number_input_value_caps: u16,
    number_input_data_indices: u16,
    number_output_button_caps: u16,
    number_output_value_caps: u16,
    number_output_data_indices: u16,
    number_feature_button_caps: u16,
    number_feature_value_caps: u16,
    number_feature_data_indices: u16,
}

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    h_event: Handle,
}

#[link(name = "hid")]
extern "system" {
    fn HidD_GetHidGuid(hid_guid: *mut Guid);
    fn HidD_GetAttributes(hid_device_object: Handle, attributes: *mut HiddAttributes) -> Boolean;
    fn HidD_GetPreparsedData(
        hid_device_object: Handle,
        preparsed_data: *mut *mut c_void,
    ) -> Boolean;
    fn HidD_FreePreparsedData(preparsed_data: *mut c_void) -> Boolean;
    fn HidD_SetNumInputBuffers(hid_device_object: Handle, number_buffers: u32) -> Boolean;
    fn HidP_GetCaps(preparsed_data: *mut c_void, capabilities: *mut HidpCaps) -> NtStatus;
}

#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(
        class_guid: *const Guid,
        enumerator: *const u16,
        hwnd_parent: Handle,
        flags: u32,
    ) -> Handle;
    fn SetupDiEnumDeviceInterfaces(
        device_info_set: Handle,
        device_info_data: *const c_void,
        interface_class_guid: *const Guid,
        member_index: u32,
        device_interface_data: *mut SpDeviceInterfaceData,
    ) -> Bool;
    fn SetupDiGetDeviceInterfaceDetailW(
        device_info_set: Handle,
        device_interface_data: *const SpDeviceInterfaceData,
        device_interface_detail_data: *mut u8,
        device_interface_detail_data_size: u32,
        required_size: *mut u32,
        device_info_data: *mut c_void,
    ) -> Bool;
    fn SetupDiDestroyDeviceInfoList(device_info_set: Handle) -> Bool;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *const c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: Handle,
    ) -> Handle;
    fn ReadFile(
        file: Handle,
        buffer: *mut u8,
        number_of_bytes_to_read: u32,
        number_of_bytes_read: *mut u32,
        overlapped: *mut Overlapped,
    ) -> Bool;
    fn WriteFile(
        file: Handle,
        buffer: *const u8,
        number_of_bytes_to_write: u32,
        number_of_bytes_written: *mut u32,
        overlapped: *mut Overlapped,
    ) -> Bool;
    fn GetOverlappedResult(
        file: Handle,
        overlapped: *mut Overlapped,
        number_of_bytes_transferred: *mut u32,
        wait: Bool,
    ) -> Bool;
    fn CreateEventW(
        event_attributes: *const c_void,
        manual_reset: Bool,
        initial_state: Bool,
        name: *const u16,
    ) -> Handle;
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
    fn WaitForMultipleObjects(
        count: u32,
        handles: *const Handle,
        wait_all: Bool,
        milliseconds: u32,
    ) -> u32;
    fn CancelIoEx(file: Handle, overlapped: *mut Overlapped) -> Bool;
    fn CloseHandle(object: Handle) -> Bool;
    fn GetLastError() -> u32;
}

/// RAII guard for Win32 `HANDLE` values (device handles and event handles).
struct OwnedHandle(Handle);

impl OwnedHandle {
    fn new(raw: Handle) -> Option<Self> {
        if raw == 0 || raw == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(Self(raw))
        }
    }

    fn raw(&self) -> Handle {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if self.0 != 0 && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: `self.0` is an exclusively owned valid Win32 HANDLE.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// RAII guard for SetupAPI `HDEVINFO` device information sets.
struct OwnedDevInfo(Handle);

impl OwnedDevInfo {
    fn new(raw: Handle) -> Option<Self> {
        if raw == 0 || raw == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(Self(raw))
        }
    }

    fn raw(&self) -> Handle {
        self.0
    }
}

impl Drop for OwnedDevInfo {
    fn drop(&mut self) {
        if self.0 != 0 && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: `self.0` is an exclusively owned valid HDEVINFO handle.
            unsafe {
                let _ = SetupDiDestroyDeviceInfoList(self.0);
            }
        }
    }
}

/// RAII guard for `PHIDP_PREPARSED_DATA` buffers allocated by `HidD_GetPreparsedData`.
struct OwnedPreparsedData(*mut c_void);

impl OwnedPreparsedData {
    fn new(ptr: *mut c_void) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }

    fn as_ptr(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for OwnedPreparsedData {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by `HidD_GetPreparsedData` and is freed once.
            unsafe {
                let _ = HidD_FreePreparsedData(self.0);
            }
        }
    }
}

/// Maximum stale queued input reports drained before sending a new request.
pub(crate) const MAX_DRAIN_REPORTS: usize = 32;

/// RAII guard that cancels and synchronously drains an active overlapped read on drop.
struct PendingReadGuard {
    handle: Handle,
    overlapped_ptr: *mut Overlapped,
    active: bool,
}

impl PendingReadGuard {
    /// Cancels and synchronously drains an active overlapped read, returning the byte count if a
    /// report completed before cancellation took effect.
    fn cancel_and_drain(&mut self) -> Option<usize> {
        if !self.active {
            return None;
        }
        // SAFETY: Callers declare `PendingReadGuard` after the `Overlapped` struct and its
        // I/O buffer, so both remain valid until `CancelIoEx` + blocking `GetOverlappedResult`
        // finish draining the kernel request.
        let (ok, drained) = unsafe {
            let _ = CancelIoEx(self.handle, self.overlapped_ptr);
            let mut transferred: u32 = 0;
            let res = GetOverlappedResult(self.handle, self.overlapped_ptr, &mut transferred, 1);
            (res, transferred)
        };
        self.active = false;
        if ok != 0 && drained > 0 {
            Some(drained as usize)
        } else {
            None
        }
    }
}

impl Drop for PendingReadGuard {
    fn drop(&mut self) {
        let _ = self.cancel_and_drain();
    }
}

/// Identifies which handle produced a report returned by [`read_either_overlapped`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadSource {
    Primary,
    Secondary,
}

/// Open Win32 HID device handle configured for overlapped I/O.
pub(crate) struct HidDeviceHandle {
    handle: OwnedHandle,
}

impl HidDeviceHandle {
    /// Opens an existing HID interface path with `GENERIC_READ | GENERIC_WRITE` and
    /// `FILE_FLAG_OVERLAPPED`.
    pub(crate) fn open_overlapped(path: &str) -> Result<Self, DomainError> {
        Self::open_overlapped_with_access(path, GENERIC_READ | GENERIC_WRITE)
    }

    /// Opens an existing HID interface path for overlapped reads (used for sibling short handles).
    pub(crate) fn open_overlapped_read_only(path: &str) -> Result<Self, DomainError> {
        Self::open_overlapped_with_access(path, GENERIC_READ)
    }

    fn open_overlapped_with_access(path: &str, desired_access: u32) -> Result<Self, DomainError> {
        let wide = encode_wide_nul(path);
        // SAFETY: `wide` is null-terminated UTF-16 and lives across the call.
        let raw = unsafe {
            CreateFileW(
                wide.as_ptr(),
                desired_access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                0,
            )
        };
        let handle = OwnedHandle::new(raw).ok_or_else(|| {
            // SAFETY: Called immediately after `CreateFileW` failure on this thread.
            let err = unsafe { GetLastError() };
            DomainError::Transport(format_win32_error("CreateFileW", err))
        })?;
        // SAFETY: `handle` is an exclusively owned valid HID device handle.
        // Called immediately after open as a best-effort ring buffer expansion; driver refusal
        // is ignored so devices with fixed queue depths still open normally.
        unsafe {
            if HidD_SetNumInputBuffers(handle.raw(), 256) == 0 {
                let _ = HidD_SetNumInputBuffers(handle.raw(), 64);
            }
        }
        Ok(Self { handle })
    }

    /// Discards up to `max_reports` stale queued input reports using 0 ms overlapped reads,
    /// avoiding undocumented synchronous `HidD_FlushQueue` ioctls on overlapped handles.
    pub(crate) fn drain_pending_input_reports(&self, expected_len: usize, max_reports: usize) {
        for _ in 0..max_reports {
            match self.read_overlapped(expected_len, 0) {
                Ok(bytes) if !bytes.is_empty() => continue,
                Ok(_) | Err(_) => break,
            }
        }
    }

    /// Writes `data` using overlapped I/O with cancellation on timeout.
    pub(crate) fn write_overlapped(&self, data: &[u8], timeout_ms: u32) -> Result<(), DomainError> {
        let event = create_manual_reset_event()?;
        let mut overlapped = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            h_event: event.raw(),
        };
        let len = u32::try_from(data.len())
            .map_err(|_| DomainError::Transport("HID write buffer exceeds u32::MAX".into()))?;
        let overlapped_ptr: *mut Overlapped = std::ptr::addr_of_mut!(overlapped);

        // SAFETY: `handle`, `data`, and `overlapped` (with valid `event`) outlive the operation.
        // No Rust reference to `overlapped` exists while the kernel holds `overlapped_ptr`.
        // Per MSDN overlapped guidance, `lpNumberOfBytesWritten` is null and transferred bytes are
        // always retrieved via `GetOverlappedResult`.
        let ok = unsafe {
            WriteFile(
                self.handle.raw(),
                data.as_ptr(),
                len,
                null_mut(),
                overlapped_ptr,
            )
        };
        let transferred = if ok == 0 {
            self.await_overlapped(overlapped_ptr, &event, timeout_ms, "WriteFile")?
        } else {
            self.get_overlapped_transferred(overlapped_ptr, 1, "WriteFile")?
        };
        if transferred as usize != data.len() {
            return Err(DomainError::Transport(format!(
                "short HID write: expected {} bytes, wrote {transferred}",
                data.len()
            )));
        }
        Ok(())
    }

    /// Reads exactly `expected_len` bytes using overlapped I/O with cancellation on timeout.
    pub(crate) fn read_overlapped(
        &self,
        expected_len: usize,
        timeout_ms: u32,
    ) -> Result<Vec<u8>, DomainError> {
        let event = create_manual_reset_event()?;
        let mut overlapped = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            h_event: event.raw(),
        };
        let mut buf = vec![0u8; expected_len];
        let len = u32::try_from(expected_len)
            .map_err(|_| DomainError::Transport("HID read buffer exceeds u32::MAX".into()))?;
        let overlapped_ptr: *mut Overlapped = std::ptr::addr_of_mut!(overlapped);

        // SAFETY: `handle`, `buf`, and `overlapped` (with valid `event`) outlive the operation.
        // No Rust reference to `overlapped` exists while the kernel holds `overlapped_ptr`.
        // Per MSDN overlapped guidance, `lpNumberOfBytesRead` is null and transferred bytes are
        // always retrieved via `GetOverlappedResult`.
        let ok = unsafe {
            ReadFile(
                self.handle.raw(),
                buf.as_mut_ptr(),
                len,
                null_mut(),
                overlapped_ptr,
            )
        };
        let final_len = if ok == 0 {
            self.await_overlapped(overlapped_ptr, &event, timeout_ms, "ReadFile")?
        } else {
            self.get_overlapped_transferred(overlapped_ptr, 1, "ReadFile")?
        };
        buf.truncate(final_len as usize);
        Ok(buf)
    }

    fn get_overlapped_transferred(
        &self,
        overlapped_ptr: *mut Overlapped,
        wait: Bool,
        op_name: &str,
    ) -> Result<u32, DomainError> {
        let mut transferred: u32 = 0;
        // SAFETY: `overlapped_ptr` is exclusively valid for the active or completed operation.
        let ok = unsafe {
            GetOverlappedResult(self.handle.raw(), overlapped_ptr, &mut transferred, wait)
        };
        if ok == 0 {
            // SAFETY: Immediately after `GetOverlappedResult` failure on this thread.
            let res_err = unsafe { GetLastError() };
            return Err(DomainError::Transport(format_win32_error(
                &format!("{op_name} GetOverlappedResult"),
                res_err,
            )));
        }
        Ok(transferred)
    }

    fn await_overlapped(
        &self,
        overlapped_ptr: *mut Overlapped,
        event: &OwnedHandle,
        timeout_ms: u32,
        op_name: &str,
    ) -> Result<u32, DomainError> {
        // SAFETY: Called immediately after `ReadFile`/`WriteFile` returned 0 on this thread.
        let err = unsafe { GetLastError() };
        if err != ERROR_IO_PENDING {
            return Err(DomainError::Transport(format_win32_error(op_name, err)));
        }
        // SAFETY: `event` is a valid manual-reset event handle owned by caller.
        let wait_rc = unsafe { WaitForSingleObject(event.raw(), timeout_ms) };
        if wait_rc == WAIT_OBJECT_0 {
            return self.get_overlapped_transferred(overlapped_ptr, 1, op_name);
        }
        let wait_err = if wait_rc == WAIT_FAILED {
            // SAFETY: Captured immediately after `WaitForSingleObject` failure before draining.
            Some(unsafe { GetLastError() })
        } else {
            None
        };

        // SAFETY: Must cancel and drain pending I/O before `overlapped` and caller buffer drop.
        unsafe {
            let _ = CancelIoEx(self.handle.raw(), overlapped_ptr);
            let mut drained: u32 = 0;
            let _ = GetOverlappedResult(self.handle.raw(), overlapped_ptr, &mut drained, 1);
        }

        if let Some(err) = wait_err {
            Err(DomainError::Transport(format_win32_error(
                &format!("{op_name} WaitForSingleObject"),
                err,
            )))
        } else if wait_rc == WAIT_TIMEOUT {
            Err(DomainError::Transport(format!(
                "{op_name} timed out after {timeout_ms} ms"
            )))
        } else {
            Err(DomainError::Transport(format!(
                "{op_name} WaitForSingleObject returned {wait_rc}"
            )))
        }
    }
}

/// Reads concurrently from `primary` and an optional `secondary` sibling Short collection handle,
/// returning every report that completed (1 or 2 frames) so neither handle drops a reply when both
/// receive data around the same instant.
///
/// Both overlapped operations are guaranteed to be canceled and synchronously drained via
/// [`PendingReadGuard`] before any stack `Overlapped` struct or heap buffer is dropped.
pub(crate) fn read_either_overlapped(
    primary: &HidDeviceHandle,
    primary_len: usize,
    secondary_opt: Option<&HidDeviceHandle>,
    secondary_len: usize,
    timeout_ms: u32,
) -> Result<Vec<(ReadSource, Vec<u8>)>, DomainError> {
    let Some(secondary) = secondary_opt else {
        return primary
            .read_overlapped(primary_len, timeout_ms)
            .map(|bytes| vec![(ReadSource::Primary, bytes)]);
    };

    let primary_u32 = u32::try_from(primary_len)
        .map_err(|_| DomainError::Transport("HID primary read buffer exceeds u32::MAX".into()))?;
    let secondary_u32 = u32::try_from(secondary_len)
        .map_err(|_| DomainError::Transport("HID secondary read buffer exceeds u32::MAX".into()))?;

    // Declaration order guarantees drop order: guards -> Overlapped -> buffers -> events.
    let ev_primary = create_manual_reset_event()?;
    let ev_secondary = create_manual_reset_event()?;
    let mut buf_primary = vec![0u8; primary_len];
    let mut buf_secondary = vec![0u8; secondary_len];
    let mut ov_primary = Overlapped {
        internal: 0,
        internal_high: 0,
        offset: 0,
        offset_high: 0,
        h_event: ev_primary.raw(),
    };
    let mut ov_secondary = Overlapped {
        internal: 0,
        internal_high: 0,
        offset: 0,
        offset_high: 0,
        h_event: ev_secondary.raw(),
    };
    let ov_primary_ptr: *mut Overlapped = std::ptr::addr_of_mut!(ov_primary);
    let ov_secondary_ptr: *mut Overlapped = std::ptr::addr_of_mut!(ov_secondary);
    let mut guard_primary = PendingReadGuard {
        handle: primary.handle.raw(),
        overlapped_ptr: ov_primary_ptr,
        active: false,
    };
    let mut guard_secondary = PendingReadGuard {
        handle: secondary.handle.raw(),
        overlapped_ptr: ov_secondary_ptr,
        active: false,
    };

    // SAFETY: `primary`, `buf_primary`, and `ov_primary` (with valid `ev_primary`) outlive the
    // request. No Rust reference to `ov_primary` exists while the kernel holds `ov_primary_ptr`.
    let ok_primary = unsafe {
        ReadFile(
            primary.handle.raw(),
            buf_primary.as_mut_ptr(),
            primary_u32,
            null_mut(),
            ov_primary_ptr,
        )
    };
    if ok_primary != 0 {
        let final_len = primary.get_overlapped_transferred(ov_primary_ptr, 1, "ReadFile")?;
        buf_primary.truncate(final_len as usize);
        return Ok(vec![(ReadSource::Primary, buf_primary)]);
    }
    // SAFETY: Called immediately after `ReadFile` returned 0 on this thread.
    let err_primary = unsafe { GetLastError() };
    if err_primary != ERROR_IO_PENDING {
        return Err(DomainError::Transport(format_win32_error(
            "ReadFile",
            err_primary,
        )));
    }
    guard_primary.active = true;

    // SAFETY: `secondary`, `buf_secondary`, and `ov_secondary` (with valid `ev_secondary`)
    // outlive the request. No Rust reference to `ov_secondary` exists while pending.
    let ok_secondary = unsafe {
        ReadFile(
            secondary.handle.raw(),
            buf_secondary.as_mut_ptr(),
            secondary_u32,
            null_mut(),
            ov_secondary_ptr,
        )
    };
    let wait_on_secondary = if ok_secondary != 0 {
        let final_len = secondary.get_overlapped_transferred(ov_secondary_ptr, 1, "ReadFile")?;
        buf_secondary.truncate(final_len as usize);
        let mut frames = vec![(ReadSource::Secondary, buf_secondary)];
        if let Some(p_len) = guard_primary.cancel_and_drain() {
            buf_primary.truncate(p_len);
            frames.push((ReadSource::Primary, buf_primary));
        }
        return Ok(frames);
    } else {
        // SAFETY: Called immediately after `ReadFile` returned 0 on this thread.
        let err_secondary = unsafe { GetLastError() };
        if err_secondary == ERROR_IO_PENDING {
            guard_secondary.active = true;
            true
        } else if matches!(
            err_secondary,
            ERROR_DEVICE_NOT_CONNECTED | ERROR_GEN_FAILURE
        ) {
            return Err(DomainError::Transport(format_win32_error(
                "ReadFile",
                err_secondary,
            )));
        } else {
            false
        }
    };

    if !wait_on_secondary {
        // SAFETY: `ev_primary` is valid and owned by this frame.
        let wait_rc = unsafe { WaitForSingleObject(ev_primary.raw(), timeout_ms) };
        if wait_rc == WAIT_OBJECT_0 {
            let res = primary.get_overlapped_transferred(ov_primary_ptr, 1, "ReadFile");
            guard_primary.active = false;
            let final_len = res?;
            buf_primary.truncate(final_len as usize);
            return Ok(vec![(ReadSource::Primary, buf_primary)]);
        }
        let wait_err = if wait_rc == WAIT_FAILED {
            // SAFETY: Captured immediately after `WaitForSingleObject` failure before draining.
            Some(unsafe { GetLastError() })
        } else {
            None
        };
        if let Some(p_len) = guard_primary.cancel_and_drain() {
            buf_primary.truncate(p_len);
            return Ok(vec![(ReadSource::Primary, buf_primary)]);
        }
        return Err(if let Some(err) = wait_err {
            DomainError::Transport(format_win32_error("ReadFile WaitForSingleObject", err))
        } else if wait_rc == WAIT_TIMEOUT {
            DomainError::Transport(format!("ReadFile timed out after {timeout_ms} ms"))
        } else {
            DomainError::Transport(format!("ReadFile WaitForSingleObject returned {wait_rc}"))
        });
    }

    let handles = [ev_primary.raw(), ev_secondary.raw()];
    // SAFETY: Both event handles in `handles` are valid manual-reset events owned by this frame.
    let wait_rc = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout_ms) };
    match wait_rc {
        WAIT_OBJECT_0 => {
            let res = primary.get_overlapped_transferred(ov_primary_ptr, 1, "ReadFile");
            guard_primary.active = false;
            let final_len = res?;
            buf_primary.truncate(final_len as usize);
            let mut frames = vec![(ReadSource::Primary, buf_primary)];
            if let Some(s_len) = guard_secondary.cancel_and_drain() {
                buf_secondary.truncate(s_len);
                frames.push((ReadSource::Secondary, buf_secondary));
            }
            Ok(frames)
        }
        WAIT_OBJECT_1 => {
            let res = secondary.get_overlapped_transferred(ov_secondary_ptr, 1, "ReadFile");
            guard_secondary.active = false;
            let final_len = res?;
            buf_secondary.truncate(final_len as usize);
            let mut frames = vec![(ReadSource::Secondary, buf_secondary)];
            if let Some(p_len) = guard_primary.cancel_and_drain() {
                buf_primary.truncate(p_len);
                frames.push((ReadSource::Primary, buf_primary));
            }
            Ok(frames)
        }
        WAIT_TIMEOUT => {
            let mut frames = Vec::new();
            if let Some(p_len) = guard_primary.cancel_and_drain() {
                buf_primary.truncate(p_len);
                frames.push((ReadSource::Primary, buf_primary));
            }
            if let Some(s_len) = guard_secondary.cancel_and_drain() {
                buf_secondary.truncate(s_len);
                frames.push((ReadSource::Secondary, buf_secondary));
            }
            if !frames.is_empty() {
                Ok(frames)
            } else {
                Err(DomainError::Transport(format!(
                    "ReadFile timed out after {timeout_ms} ms"
                )))
            }
        }
        WAIT_FAILED => {
            // SAFETY: Captured immediately after `WaitForMultipleObjects` failure before guards drop.
            let err = unsafe { GetLastError() };
            Err(DomainError::Transport(format_win32_error(
                "WaitForMultipleObjects",
                err,
            )))
        }
        other => Err(DomainError::Transport(format!(
            "ReadFile WaitForMultipleObjects returned {other}"
        ))),
    }
}

fn format_win32_error(op_name: &str, err: u32) -> String {
    match err {
        ERROR_ACCESS_DENIED => format!(
            "{op_name} access denied (Win32 error 5): close Logitech G HUB or Logi Options+ if it holds exclusive HID access"
        ),
        ERROR_DEVICE_NOT_CONNECTED => {
            format!("{op_name} failed: device disconnected (Win32 error 1167)")
        }
        ERROR_GEN_FAILURE => {
            format!("{op_name} failed: device stopped responding or disconnected (Win32 error 31)")
        }
        _ => format!("{op_name} failed with Win32 error {err}"),
    }
}

/// Enumerates connected Logitech (`0x046D`) HID++ vendor interfaces (`0xFF00` / `0xFF43`).
///
/// Opens each candidate with metadata-only access (`desired_access = 0`) so standard mouse
/// and keyboard collections exclusively locked by Windows are never disturbed.
pub(crate) fn enumerate_logitech_hidpp_interfaces() -> Result<Vec<HidCollectionInfo>, DomainError> {
    let mut hid_guid = Guid::default();
    // SAFETY: Writes a valid 16-byte GUID into `hid_guid`.
    unsafe { HidD_GetHidGuid(&mut hid_guid) };

    // SAFETY: Valid GUID pointer; returns an owned HDEVINFO wrapped immediately in `OwnedDevInfo`.
    let raw_dev_info = unsafe {
        SetupDiGetClassDevsW(&hid_guid, null(), 0, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    };
    let dev_info = OwnedDevInfo::new(raw_dev_info).ok_or_else(|| {
        // SAFETY: Called immediately after `SetupDiGetClassDevsW` failure.
        let err = unsafe { GetLastError() };
        DomainError::Transport(format!(
            "SetupDiGetClassDevsW failed with Win32 error {err}"
        ))
    })?;

    let mut results = Vec::new();
    let mut member_index: u32 = 0;

    loop {
        let mut iface_data = SpDeviceInterfaceData {
            cb_size: size_of::<SpDeviceInterfaceData>() as u32,
            interface_class_guid: Guid::default(),
            flags: 0,
            reserved: 0,
        };
        // SAFETY: `dev_info` and `iface_data` are valid for the duration of the call.
        let ok = unsafe {
            SetupDiEnumDeviceInterfaces(
                dev_info.raw(),
                null(),
                &hid_guid,
                member_index,
                &mut iface_data,
            )
        };
        if ok == 0 {
            // SAFETY: Called immediately after `SetupDiEnumDeviceInterfaces` returned 0.
            let err = unsafe { GetLastError() };
            if err == ERROR_NO_MORE_ITEMS {
                break;
            }
            return Err(DomainError::Transport(format!(
                "SetupDiEnumDeviceInterfaces failed with Win32 error {err}"
            )));
        }
        if let Some(path) = get_interface_device_path(dev_info.raw(), &iface_data)? {
            if let Some(info) = inspect_metadata_only(&path) {
                results.push(info);
            }
        }
        let Some(next_index) = member_index.checked_add(1) else {
            break;
        };
        member_index = next_index;
    }

    Ok(deduplicate_hidpp_collections(results))
}

fn get_interface_device_path(
    dev_info: Handle,
    iface_data: &SpDeviceInterfaceData,
) -> Result<Option<String>, DomainError> {
    // Win32 SP_DEVICE_INTERFACE_DETAIL_DATA_W cbSize is 8 on 64-bit, 6 on 32-bit.
    let cb_size: u32 = if size_of::<usize>() == 8 { 8 } else { 6 };
    let mut required_size: u32 = 0;
    // SAFETY: Querying required byte length with null output buffer.
    let ok = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            dev_info,
            iface_data,
            null_mut(),
            0,
            &mut required_size,
            null_mut(),
        )
    };
    if ok == 0 {
        // SAFETY: Immediately after failure.
        let err = unsafe { GetLastError() };
        if err != ERROR_INSUFFICIENT_BUFFER {
            return Ok(None);
        }
    }
    if required_size < cb_size {
        return Ok(None);
    }

    let u64_len = (required_size as usize).div_ceil(size_of::<u64>());
    let mut aligned_buf = vec![0u64; u64_len];
    let buf_ptr = aligned_buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `aligned_buf` holds at least `required_size >= cb_size` bytes and is 8-byte aligned.
    unsafe {
        buf_ptr.cast::<u32>().write(cb_size);
    }

    // SAFETY: Buffer size matches `required_size` and `cbSize` header is initialized.
    let ok = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            dev_info,
            iface_data,
            buf_ptr,
            required_size,
            &mut required_size,
            null_mut(),
        )
    };
    if ok == 0 {
        return Ok(None);
    }

    let buf_cap = aligned_buf.len() * size_of::<u64>();
    let copy_len = (required_size as usize).min(buf_cap).saturating_sub(4);
    // SAFETY: `DevicePath` UTF-16 string starts at byte offset 4 and is bounded by `buf_cap`.
    let path_bytes = unsafe { std::slice::from_raw_parts(buf_ptr.add(4), copy_len) };
    let mut utf16 = Vec::with_capacity(path_bytes.len() / 2);
    for chunk in path_bytes.chunks_exact(2) {
        let code_unit = u16::from_le_bytes([chunk[0], chunk[1]]);
        if code_unit == 0 {
            break;
        }
        utf16.push(code_unit);
    }
    Ok(Some(String::from_utf16_lossy(&utf16)))
}

fn inspect_metadata_only(path: &str) -> Option<HidCollectionInfo> {
    let wide = encode_wide_nul(path);
    // Desired access 0 queries HID attributes & caps without interfering with input streams.
    // SAFETY: `wide` is null-terminated UTF-16.
    let raw = unsafe {
        CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        )
    };
    let handle = OwnedHandle::new(raw)?;

    let mut attrs = HiddAttributes {
        size: size_of::<HiddAttributes>() as u32,
        vendor_id: 0,
        product_id: 0,
        version_number: 0,
    };
    // SAFETY: `handle` is valid and `attrs.size` matches struct size.
    if unsafe { HidD_GetAttributes(handle.raw(), &mut attrs) } == 0 {
        return None;
    }
    let usb_id = UsbId::new(attrs.vendor_id, attrs.product_id);
    if !usb_id.is_logitech() {
        return None;
    }

    let mut preparsed_ptr: *mut c_void = null_mut();
    // SAFETY: `handle` is valid; output pointer is wrapped immediately in `OwnedPreparsedData`.
    if unsafe { HidD_GetPreparsedData(handle.raw(), &mut preparsed_ptr) } == 0 {
        return None;
    }
    let preparsed = OwnedPreparsedData::new(preparsed_ptr)?;

    // SAFETY: `HidpCaps` is plain integer data valid when zero-initialized.
    let mut raw_caps: HidpCaps = unsafe { zeroed() };
    // SAFETY: `preparsed` is valid and owned by this scope.
    if unsafe { HidP_GetCaps(preparsed.as_ptr(), &mut raw_caps) } != HIDP_STATUS_SUCCESS {
        return None;
    }

    let caps = HidReportCaps {
        usage_page: raw_caps.usage_page,
        usage: raw_caps.usage,
        input_report_len: usize::from(raw_caps.input_report_byte_length),
        output_report_len: usize::from(raw_caps.output_report_byte_length),
        feature_report_len: usize::from(raw_caps.feature_report_byte_length),
    };
    if !collection_matches_hidpp(usb_id, caps) {
        return None;
    }

    let safe_label = sanitize_interface_label(
        usb_id,
        caps.usage_page,
        caps.usage,
        caps.input_report_len,
        caps.output_report_len,
    );
    Some(HidCollectionInfo::new(
        path.to_string(),
        usb_id,
        caps,
        safe_label,
    ))
}

fn create_manual_reset_event() -> Result<OwnedHandle, DomainError> {
    // SAFETY: Creating an unnamed manual-reset initially non-signaled event object.
    let raw = unsafe { CreateEventW(null(), 1, 0, null()) };
    OwnedHandle::new(raw).ok_or_else(|| {
        // SAFETY: Immediately after `CreateEventW` failure.
        let err = unsafe { GetLastError() };
        DomainError::Transport(format!("CreateEventW failed with Win32 error {err}"))
    })
}

fn encode_wide_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
