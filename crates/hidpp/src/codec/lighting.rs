//! `ColorLeds` (`0x8070`) and `RgbEffects` (`0x8071`) LIGHTSYNC RGB codec.
//!
//! **Prototype note:** The `0x8070` (`ColorLeds`) and `0x8071` (`RgbEffects`)
//! byte layouts are mock-aligned prototypes and must be validated against live
//! Windows USB captures in Unit 5 before enabling writes on real hardware.

use domain::{DomainError, LightingConfig, LightingEffect};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes a `setZoneEffect` request for `0x8070` or `0x8071` (fn `1`).
pub fn encode_set_lighting(
    device_index: u8,
    feature_index: u8,
    config: &LightingConfig,
) -> Result<HidppPacket, DomainError> {
    if config.brightness > 100 {
        return Err(DomainError::Validation(format!(
            "lighting brightness {} exceeds 100%",
            config.brightness
        )));
    }
    let params = match config.effect {
        LightingEffect::Off => [config.zone_id, 0x00, 0, 0, 0, 0, 0, config.brightness],
        LightingEffect::Static { color } => [
            config.zone_id,
            0x01,
            color.r,
            color.g,
            color.b,
            0,
            0,
            config.brightness,
        ],
        LightingEffect::Breathing { color, period_ms } => {
            let period = period_ms.to_be_bytes();
            [
                config.zone_id,
                0x02,
                color.r,
                color.g,
                color.b,
                period[0],
                period[1],
                config.brightness,
            ]
        }
        LightingEffect::ColorCycle { period_ms } => {
            let period = period_ms.to_be_bytes();
            [
                config.zone_id,
                0x03,
                0,
                0,
                0,
                period[0],
                period[1],
                config.brightness,
            ]
        }
    };
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &params,
    )
}
