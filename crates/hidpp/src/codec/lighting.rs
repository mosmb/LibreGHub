//! `ColorLeds` (`0x8070`) and `RgbEffects` (`0x8071`) LIGHTSYNC RGB wire codecs.

use domain::{
    DomainError, ExtendedLightingEffect, LightingConfig, LightingEffect, RgbColor, WaveDirection,
    ZoneLightingConfig,
};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Logitech LED effect ID: off (`0x0000`).
pub const EFFECT_ID_OFF: u16 = 0x0000;
/// Logitech LED effect ID: fixed / static color (`0x0001`).
pub const EFFECT_ID_FIXED: u16 = 0x0001;
/// Logitech LED effect ID: color cycle (`0x0003`).
pub const EFFECT_ID_CYCLE: u16 = 0x0003;
/// Logitech LED effect ID: wave (`0x0004`).
pub const EFFECT_ID_WAVE: u16 = 0x0004;
/// Logitech LED effect ID: starlight (`0x0005`).
pub const EFFECT_ID_STARLIGHT: u16 = 0x0005;
/// Logitech LED effect ID: breathing (`0x000A`).
pub const EFFECT_ID_BREATHING: u16 = 0x000A;
/// Logitech LED effect ID: ripple (`0x000B`).
pub const EFFECT_ID_RIPPLE: u16 = 0x000B;

const PERSIST_RAM_ONLY: u8 = 0x00;
const TOI_GENERAL: u8 = 0x00;

/// Discovered effect entry inside a lighting zone or cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingEffectInfo {
    /// Device-specific effect index passed to `setZoneEffect` / `setRgbClusterEffect`.
    pub index: u8,
    /// Standard 16-bit Logitech effect identifier.
    pub effect_id: u16,
}

/// Discovered lighting zone (`0x8070`) or cluster (`0x8071`) and its advertised effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingZoneInfo {
    /// Zone or cluster identifier.
    pub zone_id: u8,
    /// Location bitmask (for `0x8070`; `0` for `0x8071`).
    pub location: u16,
    /// Effects advertised by this zone in discovery order.
    pub effects: Vec<LightingEffectInfo>,
}

impl LightingZoneInfo {
    /// Looks up the dynamic effect index matching a standard 16-bit Logitech `effect_id`.
    #[must_use]
    pub fn find_effect_index(&self, effect_id: u16) -> Option<u8> {
        self.effects
            .iter()
            .find(|entry| entry.effect_id == effect_id)
            .map(|entry| entry.index)
    }
}

/// Maps a [`LightingEffect`] to its verified 16-bit Logitech effect ID.
#[must_use]
pub const fn effect_id_for(effect: LightingEffect) -> u16 {
    match effect {
        LightingEffect::Off => EFFECT_ID_OFF,
        LightingEffect::Static { .. } => EFFECT_ID_FIXED,
        LightingEffect::Breathing { .. } => EFFECT_ID_BREATHING,
        LightingEffect::ColorCycle { .. } => EFFECT_ID_CYCLE,
    }
}

/// Maps an [`ExtendedLightingEffect`] to its 16-bit Logitech effect ID (`None` for software-only modes).
#[must_use]
pub const fn extended_effect_id_for(effect: ExtendedLightingEffect) -> Option<u16> {
    match effect {
        ExtendedLightingEffect::Off => Some(EFFECT_ID_OFF),
        ExtendedLightingEffect::Static { .. } => Some(EFFECT_ID_FIXED),
        ExtendedLightingEffect::Breathing { .. } => Some(EFFECT_ID_BREATHING),
        ExtendedLightingEffect::ColorCycle { .. } => Some(EFFECT_ID_CYCLE),
        ExtendedLightingEffect::Wave { .. } => Some(EFFECT_ID_WAVE),
        ExtendedLightingEffect::Starlight { .. } => Some(EFFECT_ID_STARLIGHT),
        ExtendedLightingEffect::Ripple { .. } => Some(EFFECT_ID_RIPPLE),
        ExtendedLightingEffect::ScreenSampler | ExtendedLightingEffect::AudioVisualizer => None,
    }
}

/// Maps a [`WaveDirection`] to its wire byte representation.
#[must_use]
pub const fn wave_direction_to_wire(direction: WaveDirection) -> u8 {
    match direction {
        WaveDirection::LeftToRight => 0x01,
        WaveDirection::RightToLeft => 0x02,
        WaveDirection::TopToBottom => 0x03,
        WaveDirection::BottomToTop => 0x04,
        WaveDirection::RadialOut => 0x05,
        WaveDirection::RadialIn => 0x06,
    }
}

/// Parses a wire byte into a [`WaveDirection`].
pub fn wave_direction_from_wire(raw: u8) -> Result<WaveDirection, DomainError> {
    match raw {
        0x01 => Ok(WaveDirection::LeftToRight),
        0x02 => Ok(WaveDirection::RightToLeft),
        0x03 => Ok(WaveDirection::TopToBottom),
        0x04 => Ok(WaveDirection::BottomToTop),
        0x05 => Ok(WaveDirection::RadialOut),
        0x06 => Ok(WaveDirection::RadialIn),
        other => Err(DomainError::InvalidPacket(format!(
            "invalid wave direction byte 0x{other:02X}"
        ))),
    }
}

/// Encodes the 10-byte effect parameter block for a [`ZoneLightingConfig`].
pub fn encode_extended_effect_params(config: &ZoneLightingConfig) -> Result<[u8; 10], DomainError> {
    config.validate()?;
    if let Some(basic) = config.to_basic_lighting() {
        return encode_effect_params(&basic);
    }
    let intensity = if config.brightness >= 100 {
        0
    } else {
        config.brightness.max(1)
    };
    let params = match config.effect {
        ExtendedLightingEffect::Wave {
            direction,
            speed_ms,
        } => {
            let period = speed_ms.to_be_bytes();
            [
                0,
                0,
                0,
                wave_direction_to_wire(direction),
                0,
                period[0],
                period[1],
                intensity,
                0,
                0,
            ]
        }
        ExtendedLightingEffect::Starlight {
            color,
            sky_color,
            speed_ms,
        } => {
            let period = speed_ms.to_be_bytes();
            [
                color.r,
                color.g,
                color.b,
                sky_color.r,
                sky_color.g,
                sky_color.b,
                period[0],
                period[1],
                intensity,
                0,
            ]
        }
        ExtendedLightingEffect::Ripple { color, speed_ms } => {
            let period = speed_ms.to_be_bytes();
            [
                color.r, color.g, color.b, 0, period[0], period[1], intensity, 0, 0, 0,
            ]
        }
        ExtendedLightingEffect::ScreenSampler | ExtendedLightingEffect::AudioVisualizer => {
            return Err(DomainError::UnsupportedFeature(
                "screen-sampler and audio-visualizer are RAM frame-stream modes, not hardware effect IDs"
                    .into(),
            ));
        }
        ExtendedLightingEffect::Off
        | ExtendedLightingEffect::Static { .. }
        | ExtendedLightingEffect::Breathing { .. }
        | ExtendedLightingEffect::ColorCycle { .. } => unreachable!("handled above"),
    };
    Ok(params)
}

/// Decodes a 10-byte `internal_led` parameter block back into an [`ExtendedLightingEffect`].
pub fn decode_extended_effect_params(
    effect_id: u16,
    params: &[u8],
) -> Result<ExtendedLightingEffect, DomainError> {
    if params.len() < 10 {
        return Err(DomainError::InvalidPacket(
            "short lighting effect parameter block".into(),
        ));
    }
    let effect = match effect_id {
        EFFECT_ID_OFF => ExtendedLightingEffect::Off,
        EFFECT_ID_FIXED => ExtendedLightingEffect::Static {
            color: RgbColor::new(params[0], params[1], params[2]),
        },
        EFFECT_ID_BREATHING => ExtendedLightingEffect::Breathing {
            color: RgbColor::new(params[0], params[1], params[2]),
            period_ms: u16::from_be_bytes([params[3], params[4]]),
        },
        EFFECT_ID_CYCLE => ExtendedLightingEffect::ColorCycle {
            period_ms: u16::from_be_bytes([params[5], params[6]]),
        },
        EFFECT_ID_WAVE => ExtendedLightingEffect::Wave {
            direction: wave_direction_from_wire(params[3])?,
            speed_ms: u16::from_be_bytes([params[5], params[6]]),
        },
        EFFECT_ID_STARLIGHT => ExtendedLightingEffect::Starlight {
            color: RgbColor::new(params[0], params[1], params[2]),
            sky_color: RgbColor::new(params[3], params[4], params[5]),
            speed_ms: u16::from_be_bytes([params[6], params[7]]),
        },
        EFFECT_ID_RIPPLE => ExtendedLightingEffect::Ripple {
            color: RgbColor::new(params[0], params[1], params[2]),
            speed_ms: u16::from_be_bytes([params[4], params[5]]),
        },
        other => {
            return Err(DomainError::InvalidPacket(format!(
                "unsupported lighting effect id 0x{other:04X}"
            )));
        }
    };
    effect.validate()?;
    Ok(effect)
}

/// Encodes the exact 10-byte `internal_led` parameter block for a lighting effect.
pub fn encode_effect_params(config: &LightingConfig) -> Result<[u8; 10], DomainError> {
    if config.brightness > 100 {
        return Err(DomainError::Validation(format!(
            "lighting brightness {} exceeds 100%",
            config.brightness
        )));
    }
    let intensity = if config.brightness >= 100 {
        0
    } else {
        config.brightness.max(1)
    };
    let params = match config.effect {
        LightingEffect::Off => [0u8; 10],
        LightingEffect::Static { color } => {
            let (r, g, b) = if config.brightness >= 100 {
                (color.r, color.g, color.b)
            } else {
                (
                    scale_channel(color.r, config.brightness),
                    scale_channel(color.g, config.brightness),
                    scale_channel(color.b, config.brightness),
                )
            };
            [r, g, b, 0, 0, 0, 0, 0, 0, 0]
        }
        LightingEffect::Breathing { color, period_ms } => {
            let period = period_ms.to_be_bytes();
            [
                color.r, color.g, color.b, period[0], period[1], 0x00, intensity, 0, 0, 0,
            ]
        }
        LightingEffect::ColorCycle { period_ms } => {
            let period = period_ms.to_be_bytes();
            [0, 0, 0, 0, 0, period[0], period[1], intensity, 0, 0]
        }
    };
    Ok(params)
}

const fn scale_channel(channel: u8, brightness: u8) -> u8 {
    ((channel as u16 * brightness as u16 + 50) / 100) as u8
}

/// Encodes `ColorLeds::getInfo` (`0x8070` fn `0`).
pub fn encode_get_info_8070(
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

/// Decodes `ColorLeds::getInfo` (`0x8070` fn `0`) zone count.
pub fn decode_zone_count_8070(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8070 zone count".into()))
}

/// Encodes `ColorLeds::getZoneInfo` (`0x8070` fn `1`).
pub fn encode_get_zone_info_8070(
    device_index: u8,
    feature_index: u8,
    zone_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[zone_index],
    )
}

/// Decodes `ColorLeds::getZoneInfo` (`0x8070` fn `1`) into `(zone_id, location, effect_count)`.
pub fn decode_zone_info_8070(packet: &HidppPacket) -> Result<(u8, u16, u8), DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 4 {
        return Err(DomainError::InvalidPacket(
            "short 0x8070 getZoneInfo response".into(),
        ));
    }
    Ok((p[0], u16::from_be_bytes([p[1], p[2]]), p[3]))
}

/// Encodes `ColorLeds::getZoneEffectInfo` (`0x8070` fn `2`).
pub fn encode_get_zone_effect_info_8070(
    device_index: u8,
    feature_index: u8,
    zone_id: u8,
    effect_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[zone_id, effect_index],
    )
}

/// Decodes `ColorLeds::getZoneEffectInfo` (`0x8070` fn `2`) into the 16-bit `effect_id`.
pub fn decode_zone_effect_id_8070(packet: &HidppPacket) -> Result<u16, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 4 {
        return Err(DomainError::InvalidPacket(
            "short 0x8070 getZoneEffectInfo response".into(),
        ));
    }
    Ok(u16::from_be_bytes([p[2], p[3]]))
}

/// Encodes `ColorLeds::setSwControl` (`0x8070` fn `8`, `[0x01]`).
pub fn encode_set_sw_control_8070(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x08,
        DEFAULT_SOFTWARE_ID,
        &[0x01],
    )
}

/// Encodes `ColorLeds::setZoneEffect` (`0x8070` fn `3`) with exact 13-byte RAM payload.
pub fn encode_set_zone_effect_8070(
    device_index: u8,
    feature_index: u8,
    config: &LightingConfig,
    discovered_effect_index: u8,
) -> Result<HidppPacket, DomainError> {
    let effect_params = encode_effect_params(config)?;
    let mut payload = [0u8; 13];
    payload[0] = config.zone_id;
    payload[1] = discovered_effect_index;
    payload[2..12].copy_from_slice(&effect_params);
    payload[12] = PERSIST_RAM_ONLY;
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Encodes `RgbEffects::getInfo` (`0x8071` fn `0`) general cluster count query.
pub fn encode_get_cluster_count_8071(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[0xFF, 0xFF, TOI_GENERAL],
    )
}

/// Decodes `RgbEffects::getInfo` general response cluster count (`p[2]`).
pub fn decode_cluster_count_8071(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x8071 cluster count response".into(),
        ));
    }
    Ok(p[2])
}

/// Encodes `RgbEffects::getInfo` (`0x8071` fn `0`) cluster descriptor query.
pub fn encode_get_cluster_info_8071(
    device_index: u8,
    feature_index: u8,
    cluster_id: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[cluster_id, 0xFF, TOI_GENERAL],
    )
}

/// Decodes `RgbEffects::getInfo` cluster response into `(location, effect_count)`.
///
/// Response layout: `[cluster_id, 0xFF, loc_hi, loc_lo, num_effects, persistency_caps]`.
pub fn decode_cluster_info_8071(packet: &HidppPacket) -> Result<(u16, u8), DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 5 {
        return Err(DomainError::InvalidPacket(
            "short 0x8071 cluster info response".into(),
        ));
    }
    Ok((u16::from_be_bytes([p[2], p[3]]), p[4]))
}

/// Decodes `RgbEffects::getInfo` cluster response effect count (`p[4]`).
pub fn decode_cluster_effect_count_8071(packet: &HidppPacket) -> Result<u8, DomainError> {
    decode_cluster_info_8071(packet).map(|(_, count)| count)
}

/// Encodes `RgbEffects::getInfo` (`0x8071` fn `0`) cluster effect descriptor query.
pub fn encode_get_cluster_effect_info_8071(
    device_index: u8,
    feature_index: u8,
    cluster_id: u8,
    effect_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[cluster_id, effect_index, TOI_GENERAL],
    )
}

/// Decodes `RgbEffects::getInfo` effect response into the 16-bit `effect_id` (`p[2..4]`).
pub fn decode_cluster_effect_id_8071(packet: &HidppPacket) -> Result<u16, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 4 {
        return Err(DomainError::InvalidPacket(
            "short 0x8071 cluster effect info response".into(),
        ));
    }
    Ok(u16::from_be_bytes([p[2], p[3]]))
}

/// Encodes `RgbEffects::manageSwControl` (`0x8071` fn `5`, `[0x01, 0x03, 0x05]`).
pub fn encode_set_sw_control_8071(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x05,
        DEFAULT_SOFTWARE_ID,
        &[0x01, 0x03, 0x05],
    )
}

/// Encodes `RgbEffects::setRgbClusterEffect` (`0x8071` fn `1`) with exact 13-byte RAM payload.
pub fn encode_set_cluster_effect_8071(
    device_index: u8,
    feature_index: u8,
    config: &LightingConfig,
    discovered_effect_index: u8,
) -> Result<HidppPacket, DomainError> {
    let effect_params = encode_effect_params(config)?;
    let mut payload = [0u8; 13];
    payload[0] = config.zone_id;
    payload[1] = discovered_effect_index;
    payload[2..12].copy_from_slice(&effect_params);
    payload[12] = PERSIST_RAM_ONLY;
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Encodes `ColorLeds::setZoneEffect` (`0x8070` fn `3`) for an extended [`ZoneLightingConfig`] (RAM-only).
pub fn encode_set_zone_lighting_8070(
    device_index: u8,
    feature_index: u8,
    config: &ZoneLightingConfig,
    discovered_effect_index: u8,
) -> Result<HidppPacket, DomainError> {
    let effect_params = encode_extended_effect_params(config)?;
    let mut payload = [0u8; 13];
    payload[0] = config.zone_id;
    payload[1] = discovered_effect_index;
    payload[2..12].copy_from_slice(&effect_params);
    payload[12] = PERSIST_RAM_ONLY;
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Encodes `RgbEffects::setRgbClusterEffect` (`0x8071` fn `1`) for an extended [`ZoneLightingConfig`] (RAM-only).
pub fn encode_set_cluster_lighting_8071(
    device_index: u8,
    feature_index: u8,
    config: &ZoneLightingConfig,
    discovered_effect_index: u8,
) -> Result<HidppPacket, DomainError> {
    let effect_params = encode_extended_effect_params(config)?;
    let mut payload = [0u8; 13];
    payload[0] = config.zone_id;
    payload[1] = discovered_effect_index;
    payload[2..12].copy_from_slice(&effect_params);
    payload[12] = PERSIST_RAM_ONLY;
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Encodes `RgbEffects::getRgbClusterEffect` (`0x8071` fn `2`).
pub fn encode_get_cluster_effect_8071(
    device_index: u8,
    feature_index: u8,
    cluster_id: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[cluster_id],
    )
}

/// Decodes `RgbEffects::getRgbClusterEffect` (`0x8071` fn `2`) into `(cluster_id, effect_index, params)`.
pub fn decode_cluster_effect_8071(packet: &HidppPacket) -> Result<(u8, u8, [u8; 10]), DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 12 {
        return Err(DomainError::InvalidPacket(
            "short 0x8071 getRgbClusterEffect response".into(),
        ));
    }
    let mut params = [0u8; 10];
    params.copy_from_slice(&p[2..12]);
    Ok((p[0], p[1], params))
}
