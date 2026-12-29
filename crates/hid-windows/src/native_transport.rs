//! Unified cross-platform native USB HID++ 2.0 transport dispatching to Windows (`Win32`),
//! Linux (`hidraw`/`sysfs`), and macOS (`IOKit`).

use domain::{DeviceInfo, DomainError};
use hidpp::{HidTransport, HidppPacket, ProtocolVersion};

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
use std::time::{Duration, Instant};

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
use crate::device_probe;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
use crate::frame_codec;
#[cfg(target_os = "linux")]
use crate::linux_hidraw;
#[cfg(target_os = "macos")]
use crate::macos_iokit;
#[cfg(windows)]
use crate::win32_ffi;

use crate::collection_filter::{
    classify_usb_device, collection_matches_hidpp, is_shared_receiver_usb_id, HidCollectionInfo,
    HidReportCaps,
};

/// Default per-exchange I/O timeout in milliseconds.
pub const DEFAULT_IO_TIMEOUT_MS: u32 = 1000;

/// Native cross-platform HID++ 2.0 transport backed by Win32 (Windows), `hidraw` (Linux), or
/// `IOKit` (macOS).
pub struct NativeHidTransport {
    device_info: DeviceInfo,
    device_index: u8,
    caps: HidReportCaps,
    timeout_ms: u32,
    #[cfg(windows)]
    inner: win32_ffi::HidDeviceHandle,
    #[cfg(windows)]
    sibling_short: Option<(win32_ffi::HidDeviceHandle, HidReportCaps)>,
    #[cfg(target_os = "linux")]
    inner: linux_hidraw::HidrawHandle,
    #[cfg(target_os = "linux")]
    sibling_short: Option<linux_hidraw::HidrawHandle>,
    #[cfg(target_os = "macos")]
    inner: macos_iokit::MacOsHidHandle,
    #[cfg(target_os = "macos")]
    sibling_short: Option<macos_iokit::MacOsHidHandle>,
}

impl NativeHidTransport {
    /// Enumerates connected Logitech (`0x046D`) HID++ vendor interfaces (`0xFF00` / `0xFF43`).
    pub fn enumerate_interfaces() -> Result<Vec<HidCollectionInfo>, DomainError> {
        #[cfg(windows)]
        {
            win32_ffi::enumerate_logitech_hidpp_interfaces()
        }
        #[cfg(target_os = "linux")]
        {
            linux_hidraw::enumerate_logitech_hidpp_interfaces()
        }
        #[cfg(target_os = "macos")]
        {
            macos_iokit::enumerate_logitech_hidpp_interfaces()
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            Err(unsupported_platform_error())
        }
    }

    /// Opens a validated Logitech HID++ interface for native read/write I/O.
    pub fn open(collection: &HidCollectionInfo, device_index: u8) -> Result<Self, DomainError> {
        Self::open_with_timeout(collection, device_index, DEFAULT_IO_TIMEOUT_MS)
    }

    /// Opens a validated Logitech HID++ interface with an explicit per-exchange timeout.
    pub fn open_with_timeout(
        collection: &HidCollectionInfo,
        device_index: u8,
        timeout_ms: u32,
    ) -> Result<Self, DomainError> {
        if !collection_matches_hidpp(collection.usb_id, collection.caps) {
            return Err(DomainError::Transport(
                "refusing to open non-HID++ or non-Logitech collection".into(),
            ));
        }
        let mut device_info = classify_usb_device(collection.usb_id);
        if is_shared_receiver_usb_id(collection.usb_id) {
            device_info.id = format!("{}-slot-{device_index:02x}", device_info.id);
        }
        let caps = collection.caps;

        #[cfg(windows)]
        {
            let inner = win32_ffi::HidDeviceHandle::open_overlapped(&collection.path)?;
            let sibling_short = match (
                collection.sibling_short_path.as_deref(),
                collection.sibling_short_caps,
            ) {
                (Some(short_path), Some(short_caps))
                    if collection_matches_hidpp(collection.usb_id, short_caps) =>
                {
                    win32_ffi::HidDeviceHandle::open_overlapped_read_only(short_path)
                        .ok()
                        .map(|handle| (handle, short_caps))
                }
                _ => None,
            };
            Ok(Self {
                device_info,
                device_index,
                caps,
                timeout_ms,
                inner,
                sibling_short,
            })
        }
        #[cfg(target_os = "linux")]
        {
            let inner = linux_hidraw::HidrawHandle::open(&collection.path)?;
            let sibling_short = match (
                collection.sibling_short_path.as_deref(),
                collection.sibling_short_caps,
            ) {
                (Some(short_path), Some(short_caps))
                    if collection_matches_hidpp(collection.usb_id, short_caps) =>
                {
                    linux_hidraw::HidrawHandle::open(short_path).ok()
                }
                _ => None,
            };
            Ok(Self {
                device_info,
                device_index,
                caps,
                timeout_ms,
                inner,
                sibling_short,
            })
        }
        #[cfg(target_os = "macos")]
        {
            let inner = macos_iokit::MacOsHidHandle::open(&collection.path)?;
            let sibling_short = match (
                collection.sibling_short_path.as_deref(),
                collection.sibling_short_caps,
            ) {
                (Some(short_path), Some(short_caps))
                    if collection_matches_hidpp(collection.usb_id, short_caps) =>
                {
                    macos_iokit::MacOsHidHandle::open(short_path).ok()
                }
                _ => None,
            };
            Ok(Self {
                device_info,
                device_index,
                caps,
                timeout_ms,
                inner,
                sibling_short,
            })
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = (device_info, device_index, caps, timeout_ms);
            Err(unsupported_platform_error())
        }
    }

    /// Probes candidate HID++ device indices on an enumerated interface using read-only `IRoot`
    /// pings and ephemeral per-probe hardware deduplication when multiple slots respond.
    pub fn probe_device_indices(
        collection: &HidCollectionInfo,
    ) -> Result<Vec<(u8, ProtocolVersion)>, DomainError> {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        {
            let mut transport = Self::open_with_timeout(collection, 0xFF, 250)?;
            let found =
                device_probe::probe_and_deduplicate_with(collection.usb_id, |dev_idx, req| {
                    transport.device_index = dev_idx;
                    transport.exchange_for_probe(req)
                });
            Ok(found)
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = collection;
            Err(unsupported_platform_error())
        }
    }

    /// Returns the report descriptor capabilities of this opened interface.
    #[must_use]
    pub const fn caps(&self) -> HidReportCaps {
        self.caps
    }

    /// Returns the configured I/O timeout in milliseconds.
    #[must_use]
    pub const fn timeout_ms(&self) -> u32 {
        self.timeout_ms
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn exchange_for_probe(&self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        frame_codec::exchange_with_retry_policy(
            &frame_codec::RETRY_BACKOFF_MS,
            || self.exchange_once(request),
            frame_codec::is_busy_hidpp_error,
            |delay_ms| std::thread::sleep(Duration::from_millis(delay_ms)),
        )
    }

    #[cfg(windows)]
    fn exchange_once(&self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let padded =
            frame_codec::encode_padded_output_report(request, self.caps.output_report_len)?;
        self.inner
            .drain_pending_input_reports(self.caps.input_report_len, win32_ffi::MAX_DRAIN_REPORTS);
        if let Some((ref short_handle, short_caps)) = self.sibling_short {
            short_handle.drain_pending_input_reports(
                short_caps.input_report_len,
                win32_ffi::MAX_DRAIN_REPORTS,
            );
        }
        let deadline = Instant::now() + Duration::from_millis(u64::from(self.timeout_ms));
        self.inner.write_overlapped(&padded, self.timeout_ms)?;

        let (secondary_handle, secondary_len) = match &self.sibling_short {
            Some((handle, short_caps)) => (Some(handle), short_caps.input_report_len),
            None => (None, 0),
        };

        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(DomainError::Transport(
                    "timed out waiting for matching HID++ response".into(),
                ));
            }
            let remaining = deadline.saturating_duration_since(now);
            let remaining_ms = remaining.as_millis().clamp(1, u128::from(u32::MAX)) as u32;
            let frames = win32_ffi::read_either_overlapped(
                &self.inner,
                self.caps.input_report_len,
                secondary_handle,
                secondary_len,
                remaining_ms,
            )?;
            for (source, raw) in frames {
                let expected_len = match source {
                    win32_ffi::ReadSource::Primary => self.caps.input_report_len,
                    win32_ffi::ReadSource::Secondary => secondary_len,
                };
                if let Ok(candidate) = frame_codec::decode_input_report(&raw, expected_len) {
                    if frame_codec::is_matching_response(request, &candidate) {
                        return Ok(candidate);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn exchange_once(&self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let padded =
            frame_codec::encode_padded_output_report(request, self.caps.output_report_len)?;
        self.inner
            .drain_pending_input_reports(linux_hidraw::MAX_DRAIN_REPORTS);
        if let Some(ref short_handle) = self.sibling_short {
            short_handle.drain_pending_input_reports(linux_hidraw::MAX_DRAIN_REPORTS);
        }
        let deadline = Instant::now() + Duration::from_millis(u64::from(self.timeout_ms));
        self.inner.write_all(&padded)?;

        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(DomainError::Transport(
                    "timed out waiting for matching HID++ response".into(),
                ));
            }
            let remaining = deadline.saturating_duration_since(now);
            let remaining_ms = remaining.as_millis().clamp(1, u128::from(u32::MAX)) as u32;
            let frames =
                linux_hidraw::read_either(&self.inner, self.sibling_short.as_ref(), remaining_ms)?;
            for raw in frames {
                if let Ok(candidate) = linux_hidraw::decode_linux_input_frame(&raw) {
                    if frame_codec::is_matching_response(request, &candidate) {
                        return Ok(candidate);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn exchange_once(&self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        let padded =
            frame_codec::encode_padded_output_report(request, self.caps.output_report_len)?;
        self.inner.drain_pending_reports();
        if let Some(ref short_handle) = self.sibling_short {
            short_handle.drain_pending_reports();
        }
        let deadline = Instant::now() + Duration::from_millis(u64::from(self.timeout_ms));
        self.inner.write_output_report(&padded)?;

        loop {
            if let Some(matched) =
                drain_iokit_queues(&self.inner, self.sibling_short.as_ref(), request)
            {
                return Ok(matched);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(DomainError::Transport(
                    "timed out waiting for matching HID++ response".into(),
                ));
            }
            let remaining = deadline.saturating_duration_since(now);
            let remaining_ms = remaining.as_millis().clamp(1, u128::from(u32::MAX)) as u32;
            if let Some(raw) = self.inner.wait_for_report(remaining_ms)? {
                if let Ok(candidate) = decode_iokit_input_frame(&raw) {
                    if frame_codec::is_matching_response(request, &candidate) {
                        return Ok(candidate);
                    }
                }
            }
            if let Some(matched) =
                drain_iokit_queues(&self.inner, self.sibling_short.as_ref(), request)
            {
                return Ok(matched);
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn drain_iokit_queues(
    primary: &macos_iokit::MacOsHidHandle,
    secondary: Option<&macos_iokit::MacOsHidHandle>,
    request: &HidppPacket,
) -> Option<HidppPacket> {
    while let Some(raw) = primary.pop_buffered_report() {
        if let Ok(candidate) = decode_iokit_input_frame(&raw) {
            if frame_codec::is_matching_response(request, &candidate) {
                return Some(candidate);
            }
        }
    }
    if let Some(sec) = secondary {
        while let Some(raw) = sec.pop_buffered_report() {
            if let Ok(candidate) = decode_iokit_input_frame(&raw) {
                if frame_codec::is_matching_response(request, &candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn decode_iokit_input_frame(raw: &[u8]) -> Result<HidppPacket, DomainError> {
    let report_byte = *raw
        .first()
        .ok_or_else(|| DomainError::InvalidPacket("empty IOKit input report".into()))?;
    let report_id = hidpp::ReportId::from_byte(report_byte)?;
    let frame_len = report_id.frame_len();
    if raw.len() < frame_len {
        return Err(DomainError::InvalidPacketLength {
            expected: frame_len,
            actual: raw.len(),
        });
    }
    HidppPacket::from_bytes(&raw[..frame_len])
}

impl HidTransport for NativeHidTransport {
    fn device_info(&self) -> &DeviceInfo {
        &self.device_info
    }

    fn device_index(&self) -> u8 {
        self.device_index
    }

    fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        {
            frame_codec::exchange_with_retries(
                &frame_codec::RETRY_BACKOFF_MS,
                || self.exchange_once(request),
                |delay_ms| std::thread::sleep(Duration::from_millis(delay_ms)),
            )
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = request;
            Err(unsupported_platform_error())
        }
    }

    fn exchange_non_idempotent(
        &mut self,
        request: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        {
            self.exchange_once(request)
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = request;
            Err(unsupported_platform_error())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn unsupported_platform_error() -> DomainError {
    DomainError::Transport("native HID transport is unsupported on this operating system".into())
}
