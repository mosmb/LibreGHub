//! Transport abstraction for exchanging validated HID++ 2.0 packets.

use domain::{DeviceInfo, DomainError};

use crate::HidppPacket;

/// Bidirectional HID++ 2.0 packet transport (mock in tests, Windows HID in V1 app).
pub trait HidTransport {
    /// Returns metadata describing the target device.
    fn device_info(&self) -> &DeviceInfo;

    /// Returns the HID++ device index (`0xFF` for direct USB, `1..=6` behind a receiver).
    fn device_index(&self) -> u8;

    /// Sends a validated request frame and returns the validated response frame.
    fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError>;
}
