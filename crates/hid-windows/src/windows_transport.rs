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
    classify_usb_device, collection_matches_hidpp, HidCollectionInfo, HidReportCaps,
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
        let device_info = classify_usb_device(collection.usb_id);
        let caps = collection.caps;

        #[cfg(windows)]
        {
            let inner = win32_ffi::HidDeviceHandle::open_overlapped(&collection.path)?;
            Ok(Self {
                device_info,
                device_index,
                caps,
                timeout_ms,
                inner,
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
                let resp = transport.exchange(&req)?;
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
            let padded =
                frame_codec::encode_padded_output_report(request, self.caps.output_report_len)?;
            let deadline = Instant::now() + Duration::from_millis(u64::from(self.timeout_ms));
            self.inner.write_overlapped(&padded, self.timeout_ms)?;

            loop {
                let now = Instant::now();
                if now >= deadline {
                    return Err(DomainError::Transport(
                        "timed out waiting for matching HID++ response".into(),
                    ));
                }
                let remaining = deadline.saturating_duration_since(now);
                let remaining_ms = remaining.as_millis().clamp(1, u128::from(u32::MAX)) as u32;
                let raw = self
                    .inner
                    .read_overlapped(self.caps.input_report_len, remaining_ms)?;
                if let Ok(candidate) =
                    frame_codec::decode_input_report(&raw, self.caps.input_report_len)
                {
                    if frame_codec::is_matching_response(request, &candidate) {
                        return Ok(candidate);
                    }
                }
            }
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
