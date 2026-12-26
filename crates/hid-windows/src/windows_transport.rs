//! Native Windows USB HID transport implementing [`hidpp::HidTransport`].
//!
//! On non-Windows hosts (macOS/Linux), all OS-backed methods return
//! [`DomainError::Transport`] cleanly so the workspace builds and tests everywhere.

use domain::{DeviceInfo, DomainError};
use hidpp::{HidTransport, HidppPacket, ProtocolVersion};

#[cfg(windows)]
use std::time::{Duration, Instant};

#[cfg(windows)]
use hidpp::codec::root;

#[cfg(windows)]
use crate::device_probe;
#[cfg(windows)]
use crate::frame_codec;
#[cfg(windows)]
use crate::win32_ffi;

use crate::collection_filter::{
    classify_usb_device, collection_matches_hidpp, is_shared_receiver_usb_id, HidCollectionInfo,
    HidReportCaps,
};

/// Default per-exchange overlapped I/O timeout in milliseconds.
pub const DEFAULT_IO_TIMEOUT_MS: u32 = 1000;

/// Native Windows HID++ 2.0 transport backed by overlapped Win32 `ReadFile`/`WriteFile`.
pub struct WindowsHidTransport {
    device_info: DeviceInfo,
    device_index: u8,
    caps: HidReportCaps,
    timeout_ms: u32,
    #[cfg(windows)]
    inner: win32_ffi::HidDeviceHandle,
    #[cfg(windows)]
    sibling_short: Option<(win32_ffi::HidDeviceHandle, HidReportCaps)>,
}

impl WindowsHidTransport {
    /// Enumerates connected Logitech (`0x046D`) HID++ vendor interfaces (`0xFF00` / `0xFF43`).
    pub fn enumerate_interfaces() -> Result<Vec<HidCollectionInfo>, DomainError> {
        #[cfg(windows)]
        {
            win32_ffi::enumerate_logitech_hidpp_interfaces()
        }
        #[cfg(not(windows))]
        {
            Err(unsupported_platform_error())
        }
    }

    /// Opens a validated Logitech HID++ interface for overlapped read/write I/O.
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
                    // Best-effort secondary handle: keep operating with the primary 20B handle
                    // if Windows denies or drops access to the sibling 7B Short collection.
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
        #[cfg(not(windows))]
        {
            let _ = (device_info, device_index, caps, timeout_ms);
            Err(unsupported_platform_error())
        }
    }

    /// Probes candidate HID++ device indices (`0xFF` direct + `0x01..=0x06` receiver slots)
    /// on an enumerated interface using read-only `IRoot` ping requests.
    pub fn probe_device_indices(
        collection: &HidCollectionInfo,
    ) -> Result<Vec<(u8, ProtocolVersion)>, DomainError> {
        #[cfg(windows)]
        {
            let candidates = device_probe::candidate_device_indices(collection.usb_id);
            let mut transport = Self::open_with_timeout(collection, 0xFF, 250)?;
            let ping_token = 0x5A;
            let found = device_probe::probe_responsive_indices(&candidates, |dev_idx| {
                transport.device_index = dev_idx;
                let req = root::encode_ping(dev_idx, ping_token)?;
                let resp = transport.exchange_for_probe(&req)?;
                root::decode_ping(&resp, ping_token)
            });
            Ok(found)
        }
        #[cfg(not(windows))]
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

    #[cfg(windows)]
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
}

impl HidTransport for WindowsHidTransport {
    fn device_info(&self) -> &DeviceInfo {
        &self.device_info
    }

    fn device_index(&self) -> u8 {
        self.device_index
    }

    fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        #[cfg(windows)]
        {
            frame_codec::exchange_with_retries(
                &frame_codec::RETRY_BACKOFF_MS,
                || self.exchange_once(request),
                |delay_ms| std::thread::sleep(Duration::from_millis(delay_ms)),
            )
        }
        #[cfg(not(windows))]
        {
            let _ = request;
            Err(unsupported_platform_error())
        }
    }
}

#[cfg(not(windows))]
fn unsupported_platform_error() -> DomainError {
    DomainError::Transport("Windows HID transport is only available on Windows".into())
}
