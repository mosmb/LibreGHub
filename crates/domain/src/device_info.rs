//! Domain metadata describing a Logitech G peripheral.

use crate::{ConnectionMode, DeviceCapability, DeviceKind, UsbId};

/// Descriptor for a known or connected peripheral.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Stable local identifier (for example `g-pro-x-lightspeed`).
    pub id: String,
    /// Human-readable product name.
    pub name: String,
    /// Peripheral category.
    pub kind: DeviceKind,
    /// Primary USB VID:PID (wired or direct device).
    pub usb_id: UsbId,
    /// Optional LIGHTSPEED wireless receiver USB VID:PID list.
    pub receiver_ids: Vec<UsbId>,
    /// Active connection mode.
    pub connection_mode: ConnectionMode,
    /// All connection modes supported by the model.
    pub supported_connections: Vec<ConnectionMode>,
    /// Supported hardware capabilities.
    pub capabilities: Vec<DeviceCapability>,
    /// Non-empty reason when the device must stay read-only.
    pub read_only_reason: Option<String>,
}

impl DeviceInfo {
    /// Returns `true` when the device advertises the requested capability.
    #[must_use]
    pub fn supports(&self, capability: DeviceCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}
