#![cfg_attr(target_os = "linux", allow(unsafe_code))]
//! Native Linux `hidraw` + `sysfs` transport backend for Logitech HID++ 2.0 devices.
//!
//! Pure-Rust `uevent` parsing, report selection, frame decoding, and sysfs enumeration compile and
//! run unit tests on every OS. Minimal libc `unsafe` FFI is confined strictly to
//! `#[cfg(target_os = "linux")]`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use domain::{DomainError, UsbId};
use hidpp::{HidppPacket, ReportId};

use crate::collection_filter::{
    collection_matches_hidpp, preferred_report_id_for_caps, HidCollectionInfo, HidReportCaps,
    USAGE_PAGE_HIDPP_SHORT_LONG, USAGE_PAGE_HIDPP_VENDOR,
};
use crate::hid_descriptor::parse_hidpp_report_caps;
use crate::sanitize::{sanitize_device_label, sanitize_interface_label};

/// USB HID bus type in Linux `uevent` (`BUS_USB`).
pub const HID_BUS_USB: u16 = 0x0003;

/// Bluetooth HID bus type in Linux `uevent` (`BUS_BLUETOOTH`).
pub const HID_BUS_BLUETOOTH: u16 = 0x0005;

/// Default Linux `sysfs` hidraw directory.
#[cfg(target_os = "linux")]
const SYSFS_HIDRAW_DIR: &str = "/sys/class/hidraw";

/// Default Linux device node directory.
#[cfg(target_os = "linux")]
const DEV_DIR: &str = "/dev";

/// Maximum stale queued input reports drained before sending a new request.
#[cfg(target_os = "linux")]
pub(crate) const MAX_DRAIN_REPORTS: usize = 32;

/// Parsed metadata from `/sys/class/hidraw/hidrawN/device/uevent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxHidrawMetadata {
    /// Kernel HID bus type (`0x0003` USB or `0x0005` Bluetooth).
    pub bus_type: u16,
    /// Parsed vendor/product USB ID.
    pub usb_id: UsbId,
    /// Sanitized device name from `HID_NAME`.
    pub hid_name: String,
    /// Physical bus topology path from `HID_PHYS` (used only for interface grouping; never logged).
    pub hid_phys: String,
}

/// Parses a Linux `hidraw` `uevent` file into structured metadata.
///
/// Expected `HID_ID` format: `BBBB:VVVVVVVV:PPPPPPPP` (hex bus, vendor ID, product ID).
/// Rejects entries with missing/malformed `HID_ID` or unsupported bus types.
#[must_use]
pub fn parse_hidraw_uevent(content: &str) -> Option<LinuxHidrawMetadata> {
    let mut bus_vid_pid = None;
    let mut raw_name = "";
    let mut raw_phys = "";

    for line in content.lines() {
        let line = line.trim();
        if let Some(val) = line.strip_prefix("HID_ID=") {
            bus_vid_pid = parse_hid_id(val);
        } else if let Some(val) = line.strip_prefix("HID_NAME=") {
            raw_name = val;
        } else if let Some(val) = line.strip_prefix("HID_PHYS=") {
            raw_phys = val.trim();
        }
    }

    let (bus_type, usb_id) = bus_vid_pid?;
    if !matches!(bus_type, HID_BUS_USB | HID_BUS_BLUETOOTH) {
        return None;
    }

    Some(LinuxHidrawMetadata {
        bus_type,
        usb_id,
        hid_name: sanitize_device_label(raw_name),
        hid_phys: raw_phys.to_string(),
    })
}

fn parse_hid_id(value: &str) -> Option<(u16, UsbId)> {
    let mut parts = value.trim().split(':');
    let bus = u32::from_str_radix(parts.next()?, 16).ok()?;
    let vid = u32::from_str_radix(parts.next()?, 16).ok()?;
    let pid = u32::from_str_radix(parts.next()?, 16).ok()?;
    if parts.next().is_some() {
        return None;
    }
    let bus_u16 = u16::try_from(bus).ok()?;
    let vid_u16 = u16::try_from(vid).ok()?;
    let pid_u16 = u16::try_from(pid).ok()?;
    Some((bus_u16, UsbId::new(vid_u16, pid_u16)))
}

/// Picks the preferred HID++ report capabilities from a single Linux `hidraw` descriptor.
///
/// Linux exposes all report IDs for one USB HID interface on the same `/dev/hidrawN` node, so we
/// select `20B` Long first (preferring `0xFF00` over `0xFF43`), then `64B` VeryLong, then `7B`.
#[must_use]
pub fn select_linux_hidraw_caps(caps_list: &[HidReportCaps]) -> Option<HidReportCaps> {
    caps_list
        .iter()
        .copied()
        .filter(|caps| {
            let dummy = UsbId::logitech(0);
            collection_matches_hidpp(dummy, *caps)
        })
        .min_by_key(|caps| linux_caps_rank(*caps))
}

fn linux_caps_rank(caps: HidReportCaps) -> (u8, u8, u8) {
    let len_rank = if caps.input_report_len == ReportId::Long.frame_len()
        && caps.output_report_len == ReportId::Long.frame_len()
    {
        0
    } else if caps.input_report_len == ReportId::VeryLong.frame_len()
        && caps.output_report_len == ReportId::VeryLong.frame_len()
    {
        1
    } else if caps.input_report_len == ReportId::Short.frame_len()
        && caps.output_report_len == ReportId::Short.frame_len()
    {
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

/// Decodes a raw Linux `hidraw` input read (`7`, `20`, or `64` bytes) into a [`HidppPacket`].
///
/// On Linux, a single `/dev/hidrawN` descriptor often carries both `0x10` (7-byte Short error
/// replies) and `0x11`/`0x12` (20/64-byte Long/VeryLong replies) on the same file descriptor.
pub fn decode_linux_input_frame(raw: &[u8]) -> Result<HidppPacket, DomainError> {
    let report_byte = *raw
        .first()
        .ok_or_else(|| DomainError::InvalidPacket("empty hidraw input report".into()))?;
    let report_id = ReportId::from_byte(report_byte)?;
    let frame_len = report_id.frame_len();
    if raw.len() < frame_len {
        return Err(DomainError::InvalidPacketLength {
            expected: frame_len,
            actual: raw.len(),
        });
    }
    HidppPacket::from_bytes(&raw[..frame_len])
}

/// Formats an actionable error message for a failed Linux `open("/dev/hidrawN", ...)` call.
#[must_use]
pub fn linux_open_error_message(errno: i32) -> String {
    match errno {
        1 | 13 => "Permission denied opening Logitech HID++ interface; install packaging/linux/99-libreghub.rules into /etc/udev/rules.d/ and run sudo udevadm control --reload-rules && sudo udevadm trigger".to_string(),
        2 | 6 | 19 => format!("Logitech HID++ interface disconnected (errno {errno})"),
        _ => format!("Linux hidraw open failed (errno {errno})"),
    }
}

/// Scans a Linux `sysfs` hidraw directory and returns deduplicated Logitech HID++ interfaces.
///
/// Missing `sysfs_hidraw_dir` returns `Ok(Vec::new())` cleanly so headless containers without
/// `hidraw` report zero devices rather than failing.
pub fn enumerate_hidraw_from_sysfs(
    sysfs_hidraw_dir: &Path,
    dev_dir: &Path,
) -> Result<Vec<HidCollectionInfo>, DomainError> {
    let read_dir = match fs::read_dir(sysfs_hidraw_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(DomainError::Transport(format!(
                "failed to scan sysfs hidraw directory: {err}"
            )));
        }
    };

    let mut names = Vec::new();
    for entry in read_dir.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("hidraw") {
            names.push(name_str.into_owned());
        }
    }
    names.sort();

    let mut grouped: Vec<(String, Vec<HidCollectionInfo>)> = Vec::new();
    let mut group_indices: HashMap<String, usize> = HashMap::new();

    for name in names {
        let device_dir = sysfs_hidraw_dir.join(&name).join("device");
        let Ok(uevent) = fs::read_to_string(device_dir.join("uevent")) else {
            continue;
        };
        let Some(meta) = parse_hidraw_uevent(&uevent) else {
            continue;
        };
        if !meta.usb_id.is_logitech() {
            continue;
        }
        let Ok(descriptor) = fs::read(device_dir.join("report_descriptor")) else {
            continue;
        };
        let Ok(parsed_caps) = parse_hidpp_report_caps(&descriptor) else {
            continue;
        };
        let Some(caps) = select_linux_hidraw_caps(&parsed_caps) else {
            continue;
        };
        if !collection_matches_hidpp(meta.usb_id, caps) {
            continue;
        }

        let dev_path = dev_dir.join(&name).to_string_lossy().into_owned();
        let safe_label = sanitize_interface_label(
            meta.usb_id,
            caps.usage_page,
            caps.usage,
            caps.input_report_len,
            caps.output_report_len,
        );
        let info = HidCollectionInfo::new(dev_path, meta.usb_id, caps, safe_label);

        let group_key = if meta.hid_phys.is_empty() {
            format!("linux#{name}")
        } else {
            format!(
                "linux#{:04x}:{:04x}#{}",
                meta.usb_id.vid, meta.usb_id.pid, meta.hid_phys
            )
        };
        if let Some(&idx) = group_indices.get(&group_key) {
            grouped[idx].1.push(info);
        } else {
            let idx = grouped.len();
            group_indices.insert(group_key.clone(), idx);
            grouped.push((group_key, vec![info]));
        }
    }

    let results = grouped
        .into_iter()
        .filter_map(|(_, mut items)| select_group_primary(&mut items))
        .collect();
    Ok(results)
}

fn select_group_primary(items: &mut Vec<HidCollectionInfo>) -> Option<HidCollectionInfo> {
    if items.is_empty() {
        return None;
    }
    let primary_pos = items
        .iter()
        .enumerate()
        .min_by_key(|(_, item)| linux_caps_rank(item.caps))
        .map(|(idx, _)| idx)?;
    let mut primary = items.swap_remove(primary_pos);
    let is_short = primary.caps.input_report_len == ReportId::Short.frame_len()
        && primary.caps.output_report_len == ReportId::Short.frame_len();
    if !is_short {
        if let Some(short) = items
            .drain(..)
            .filter(|item| {
                item.caps.input_report_len == ReportId::Short.frame_len()
                    && item.caps.output_report_len == ReportId::Short.frame_len()
            })
            .min_by_key(|item| linux_caps_rank(item.caps))
        {
            primary.sibling_short_path = Some(short.path);
            primary.sibling_short_caps = Some(short.caps);
        }
    }
    Some(primary)
}

/// Enumerates Logitech HID++ interfaces from `/sys/class/hidraw` and `/dev`.
#[cfg(target_os = "linux")]
pub(crate) fn enumerate_logitech_hidpp_interfaces() -> Result<Vec<HidCollectionInfo>, DomainError> {
    enumerate_hidraw_from_sysfs(Path::new(SYSFS_HIDRAW_DIR), Path::new(DEV_DIR))
}

#[cfg(target_os = "linux")]
mod ffi {
    use std::ffi::{c_char, c_int, c_short, c_void, CString};

    use domain::DomainError;

    use super::linux_open_error_message;

    const O_RDWR: c_int = 0x2;
    const O_NONBLOCK: c_int = 0x800;
    const O_CLOEXEC: c_int = 0x80000;

    const POLLIN: c_short = 0x0001;
    const POLLERR: c_short = 0x0008;
    const POLLHUP: c_short = 0x0010;
    const POLLNVAL: c_short = 0x0020;

    const EINTR: c_int = 4;
    const EAGAIN: c_int = 11;

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: c_short,
        revents: c_short,
    }

    extern "C" {
        fn open(path: *const c_char, oflag: c_int, ...) -> c_int;
        fn close(fd: c_int) -> c_int;
        fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
        #[link_name = "write"]
        fn libc_write(fd: c_int, buf: *const c_void, count: usize) -> isize;
        fn poll(fds: *mut PollFd, nfds: usize, timeout: c_int) -> c_int;
        fn __errno_location() -> *mut c_int;
    }

    fn last_errno() -> c_int {
        // SAFETY: `__errno_location` returns a valid thread-local errno pointer in Linux libc/musl.
        unsafe { *__errno_location() }
    }

    /// RAII guard for an owned Linux file descriptor.
    pub(crate) struct HidrawHandle {
        fd: c_int,
    }

    impl Drop for HidrawHandle {
        fn drop(&mut self) {
            if self.fd >= 0 {
                // SAFETY: `self.fd` is exclusively owned and closed once on drop.
                unsafe {
                    let _ = close(self.fd);
                }
            }
        }
    }

    impl HidrawHandle {
        pub(crate) fn open(path: &str) -> Result<Self, DomainError> {
            let c_path = CString::new(path)
                .map_err(|_| DomainError::Transport("hidraw path contains interior NUL".into()))?;
            loop {
                // SAFETY: `c_path` is a valid NUL-terminated string living across the call.
                let fd = unsafe { open(c_path.as_ptr(), O_RDWR | O_NONBLOCK | O_CLOEXEC) };
                if fd >= 0 {
                    return Ok(Self { fd });
                }
                let err = last_errno();
                if err == EINTR {
                    continue;
                }
                return Err(DomainError::Transport(linux_open_error_message(err)));
            }
        }

        pub(crate) fn drain_pending_input_reports(&self, max_reports: usize) {
            let mut buf = [0u8; 64];
            for _ in 0..max_reports {
                // SAFETY: `self.fd` is open and `buf` is valid for 64 writable bytes.
                let n = unsafe { read(self.fd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
                if n > 0 {
                    continue;
                }
                if n < 0 && last_errno() == EINTR {
                    continue;
                }
                break;
            }
        }

        pub(crate) fn write_all(&self, data: &[u8]) -> Result<(), DomainError> {
            let mut written = 0usize;
            while written < data.len() {
                let remaining = &data[written..];
                // SAFETY: `self.fd` is open and `remaining` is valid for `remaining.len()` bytes.
                let n = unsafe {
                    libc_write(
                        self.fd,
                        remaining.as_ptr().cast::<c_void>(),
                        remaining.len(),
                    )
                };
                if n > 0 {
                    written += n as usize;
                    continue;
                }
                if n == 0 {
                    return Err(DomainError::Transport(
                        "Linux hidraw write returned 0 bytes".into(),
                    ));
                }
                let err = last_errno();
                if err == EINTR {
                    continue;
                }
                return Err(DomainError::Transport(format!(
                    "Linux hidraw write failed (errno {err})"
                )));
            }
            Ok(())
        }

        fn read_nonblocking(&self) -> Result<Option<Vec<u8>>, DomainError> {
            let mut buf = [0u8; 64];
            loop {
                // SAFETY: `self.fd` is open and `buf` is valid for 64 writable bytes.
                let n = unsafe { read(self.fd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
                if n > 0 {
                    return Ok(Some(buf[..n as usize].to_vec()));
                }
                if n == 0 {
                    return Ok(None);
                }
                let err = last_errno();
                if err == EINTR {
                    continue;
                }
                if err == EAGAIN {
                    return Ok(None);
                }
                return Err(DomainError::Transport(format!(
                    "Linux hidraw read failed (errno {err})"
                )));
            }
        }
    }

    pub(crate) fn read_either(
        primary: &HidrawHandle,
        secondary: Option<&HidrawHandle>,
        timeout_ms: u32,
    ) -> Result<Vec<Vec<u8>>, DomainError> {
        let mut fds = vec![PollFd {
            fd: primary.fd,
            events: POLLIN,
            revents: 0,
        }];
        if let Some(sec) = secondary {
            fds.push(PollFd {
                fd: sec.fd,
                events: POLLIN,
                revents: 0,
            });
        }

        let poll_timeout = c_int::try_from(timeout_ms).unwrap_or(c_int::MAX);
        // SAFETY: `fds` points to a contiguous mutable slice of `fds.len()` `PollFd` entries.
        let rc = unsafe { poll(fds.as_mut_ptr(), fds.len(), poll_timeout) };
        if rc == 0 {
            return Err(DomainError::Transport(format!(
                "timed out waiting for Linux hidraw response after {timeout_ms} ms"
            )));
        }
        if rc < 0 {
            let err = last_errno();
            if err == EINTR {
                return Ok(Vec::new());
            }
            return Err(DomainError::Transport(format!(
                "Linux hidraw poll failed (errno {err})"
            )));
        }

        let mut frames = Vec::new();
        if (fds[0].revents & POLLIN) != 0 {
            if let Some(frame) = primary.read_nonblocking()? {
                frames.push(frame);
            }
        } else if (fds[0].revents & (POLLERR | POLLHUP | POLLNVAL)) != 0 {
            return Err(DomainError::Transport(
                "Linux hidraw device disconnected".into(),
            ));
        }

        if let Some(sec) = secondary {
            if (fds[1].revents & POLLIN) != 0 {
                if let Some(frame) = sec.read_nonblocking()? {
                    frames.push(frame);
                }
            }
        }

        Ok(frames)
    }
}

#[cfg(target_os = "linux")]
pub(crate) use ffi::{read_either, HidrawHandle};
