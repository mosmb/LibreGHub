//! Pure-Rust HID++ device-index probing logic (`0xFF` direct and `0x01..=0x06` receiver slots).

use domain::{DomainError, UsbId};
use hidpp::{DeviceCatalog, ProtocolVersion};

/// Complete set of HID++ device indices probed by LibreGHub (`0xFF` direct + slots `1..=6`).
pub const CANDIDATE_DEVICE_INDICES: [u8; 7] = [0xFF, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06];

/// Returns `true` when `usb_id` matches a known Logitech wireless receiver PID.
#[must_use]
pub fn is_receiver_usb_id(usb_id: UsbId) -> bool {
    if !usb_id.is_logitech() {
        return false;
    }
    // Standard Unifying / Nano / LIGHTSPEED / Bolt receiver PID range.
    if (0xC52B..=0xC54F).contains(&usb_id.pid) {
        return true;
    }
    DeviceCatalog::priority_v1_devices()
        .iter()
        .any(|dev| dev.receiver_ids.contains(&usb_id))
}

/// Returns candidate HID++ device indices ordered for fast probing on the given USB ID.
#[must_use]
pub fn candidate_device_indices(usb_id: UsbId) -> Vec<u8> {
    if is_receiver_usb_id(usb_id) {
        vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF]
    } else {
        CANDIDATE_DEVICE_INDICES.to_vec()
    }
}

/// Probes each candidate device index using the supplied ping closure, returning every index
/// that responds with a verified HID++ 2.0+ protocol version.
///
/// Offline slots, protocol errors, and timeouts are skipped without aborting remaining slots.
pub fn probe_responsive_indices<F>(indices: &[u8], mut ping: F) -> Vec<(u8, ProtocolVersion)>
where
    F: FnMut(u8) -> Result<ProtocolVersion, DomainError>,
{
    let mut found = Vec::new();
    for &idx in indices {
        if let Ok(version) = ping(idx) {
            if version.supports_hidpp20() {
                found.push((idx, version));
            }
        }
    }
    found
}
