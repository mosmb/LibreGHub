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

    /// Sends a non-idempotent validated request frame with zero automatic retries.
    ///
    /// Transports that retry transient errors in [`Self::exchange`] must override this
    /// to emit exactly one wire attempt so stateful flash writes cannot double-advance
    /// device-side pointers after a dropped or delayed ACK.
    fn exchange_non_idempotent(
        &mut self,
        request: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        self.exchange(request)
    }
}
