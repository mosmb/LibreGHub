//! `DeviceFwVersion` (`0x0003`) hardware identity codec.
//!
//! **Privacy invariant:** Bytes `p[1..5]` contain the unique per-device `unitId`.
//! This codec discards those bytes immediately and never stores, returns, or formats them.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use domain::{ConnectionMode, DomainError, UsbId};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Dedicated Logitech wireless headset dongle PIDs that answer primarily on direct index `0xFF`.
pub const HEADSET_WIRELESS_DONGLE_PIDS: [u16; 8] = [
    0x0ABA, 0x0AB5, 0x0AFE, 0x0B1F, 0x0AC4, 0x0A87, 0x0AF7, 0x0AFB,
];

/// Returns `true` when `usb_id` is a dedicated Logitech single-headset wireless dongle PID.
#[must_use]
pub const fn is_headset_wireless_dongle(usb_id: UsbId) -> bool {
    if !usb_id.is_logitech() {
        return false;
    }
    let mut i = 0;
    while i < HEADSET_WIRELESS_DONGLE_PIDS.len() {
        if HEADSET_WIRELESS_DONGLE_PIDS[i] == usb_id.pid {
            return true;
        }
        i += 1;
    }
    false
}

/// Transport bitmask bit: Bluetooth Classic (`0x0001`).
pub const TRANSPORT_BLUETOOTH: u16 = 0x0001;
/// Transport bitmask bit: Bluetooth Low Energy (`0x0002`).
pub const TRANSPORT_BLE: u16 = 0x0002;
/// Transport bitmask bit: Logitech eQuad / LIGHTSPEED (`0x0004`).
pub const TRANSPORT_EQUAD: u16 = 0x0004;
/// Transport bitmask bit: direct wired USB (`0x0008`).
pub const TRANSPORT_USB: u16 = 0x0008;

/// Non-PII hardware model identity returned by `DeviceFwVersion::getDeviceInfo` (`0x0003` fn `0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceHardwareIdentity {
    /// Number of firmware entities reported by the device.
    pub entity_count: u8,
    /// Raw transport capability bitmask (BE16 from `p[5..7]`).
    pub transport_flags: u16,
    /// Non-PII 6-byte hardware model identifier encoded as uppercase hex (`p[7..13]`).
    pub model_id_hex: String,
    /// Extended model variant byte (`p[13]`).
    pub extended_model_id: u8,
}

impl DeviceHardwareIdentity {
    /// Returns `true` when the device advertises Bluetooth or BLE transport.
    #[must_use]
    pub const fn supports_bluetooth(&self) -> bool {
        (self.transport_flags & (TRANSPORT_BLUETOOTH | TRANSPORT_BLE)) != 0
    }

    /// Returns `true` when the device advertises eQuad / LIGHTSPEED wireless transport.
    #[must_use]
    pub const fn supports_equad(&self) -> bool {
        (self.transport_flags & TRANSPORT_EQUAD) != 0
    }

    /// Returns `true` when the device advertises direct wired USB transport.
    #[must_use]
    pub const fn supports_usb(&self) -> bool {
        (self.transport_flags & TRANSPORT_USB) != 0
    }

    /// Converts the transport bitmask into domain [`ConnectionMode`] entries.
    #[must_use]
    pub fn supported_connections(&self) -> Vec<ConnectionMode> {
        let mut modes = Vec::new();
        if self.supports_usb() {
            modes.push(ConnectionMode::WiredUsb);
        }
        if self.supports_equad() {
            modes.push(ConnectionMode::Lightspeed);
        }
        if self.supports_bluetooth() {
            modes.push(ConnectionMode::Bluetooth);
        }
        modes
    }
}

/// Builds a `DeviceFwVersion::getDeviceInfo()` request (`0x0003` fn `0`, long report).
pub fn encode_get_device_info(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `DeviceFwVersion::getDeviceInfo()` response into [`DeviceHardwareIdentity`].
///
/// The per-device `unitId` at payload bytes `1..5` is intentionally discarded immediately.
pub fn decode_get_device_info(packet: &HidppPacket) -> Result<DeviceHardwareIdentity, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 14 {
        return Err(DomainError::InvalidPacket(
            "short 0x0003 getDeviceInfo response".into(),
        ));
    }
    let entity_count = p[0];
    // p[1..5] is unitId (device serial/PII) — intentionally ignored and never copied.
    let transport_flags = u16::from_be_bytes([p[5], p[6]]);
    let model_id_hex = format_upper_hex(&p[7..13]);
    let extended_model_id = p[13];
    Ok(DeviceHardwareIdentity {
        entity_count,
        transport_flags,
        model_id_hex,
        extended_model_id,
    })
}

/// Computes an ephemeral, salted in-memory fingerprint over `unitId` (`p[1..5]`), model ID
/// (`p[7..13]`), extended model ID (`p[13]`), and optional device name for per-probe
/// deduplication.
///
/// Raw `unitId` bytes are hashed in place and never copied, stored, returned, or formatted.
pub fn ephemeral_dedup_fingerprint(
    packet: &HidppPacket,
    device_name: Option<&str>,
    salt: &RandomState,
) -> Result<u64, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 14 {
        return Err(DomainError::InvalidPacket(
            "short 0x0003 getDeviceInfo response".into(),
        ));
    }
    let mut hasher = salt.build_hasher();
    hasher.write(&p[1..5]);
    hasher.write(&p[7..13]);
    hasher.write_u8(p[13]);
    if let Some(name) = device_name {
        hasher.write(name.trim().as_bytes());
    }
    Ok(hasher.finish())
}

fn format_upper_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02X}"));
    }
    out
}
