//! Battery telemetry readout.

use crate::{ChargingState, DomainError};

/// Battery percentage and charging status for a wireless device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryStatus {
    /// Current charge level (`0..=100`).
    pub percentage: u8,
    /// Optional next milestone percentage reported by HID++ `0x1000`.
    pub next_percentage: Option<u8>,
    /// Current charging state.
    pub charging_state: ChargingState,
}

impl BatteryStatus {
    /// Creates a validated battery status readout.
    pub fn new(
        percentage: u8,
        next_percentage: Option<u8>,
        charging_state: ChargingState,
    ) -> Result<Self, DomainError> {
        if percentage > 100 {
            return Err(DomainError::Validation(format!(
                "battery percentage {percentage} exceeds 100%"
            )));
        }
        if let Some(next) = next_percentage {
            if next > 100 {
                return Err(DomainError::Validation(format!(
                    "battery next_percentage {next} exceeds 100%"
                )));
            }
        }
        Ok(Self {
            percentage,
            next_percentage,
            charging_state,
        })
    }
}
