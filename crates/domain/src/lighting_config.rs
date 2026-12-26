//! Validated lighting configuration for a peripheral zone.

use crate::{DomainError, LightingEffect};

/// Lighting settings for one hardware zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingConfig {
    /// Hardware zone index (`0` = primary/logo, `1` = keys/accent).
    pub zone_id: u8,
    /// Selected lighting effect.
    pub effect: LightingEffect,
    /// Brightness percentage (`0..=100`).
    pub brightness: u8,
}

impl LightingConfig {
    /// Constructs a validated lighting configuration.
    pub fn new(zone_id: u8, effect: LightingEffect, brightness: u8) -> Result<Self, DomainError> {
        if brightness > 100 {
            return Err(DomainError::Validation(format!(
                "lighting brightness {brightness} exceeds 100%"
            )));
        }
        Ok(Self {
            zone_id,
            effect,
            brightness,
        })
    }
}
