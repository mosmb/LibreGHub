//! `AdjustableDpi` (`0x2201`) and `ExtendedAdjustableDpi` (`0x2202`) wire codecs.

use domain::{DomainError, DpiConfig, DpiStage};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Inclusive stepped DPI range parsed from `getSensorDpiList` (`0x2201` fn `1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpiStepRange {
    /// Minimum DPI in the range.
    pub min: u16,
    /// Maximum DPI in the range.
    pub max: u16,
    /// Step increment between values (`v & 0x1FFF`).
    pub step: u16,
}

impl DpiStepRange {
    /// Returns `true` when `dpi` falls within this range on a valid step boundary.
    #[must_use]
    pub const fn contains(self, dpi: u16) -> bool {
        dpi >= self.min && dpi <= self.max && self.step > 0 && (dpi - self.min) % self.step == 0
    }
}

/// Supported DPI values and stepped ranges returned by `0x2201::getSensorDpiList`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DpiRangeSpec {
    /// Explicitly listed discrete DPI values.
    pub discrete_values: Vec<u16>,
    /// Encoded `[min, step, max]` ranges.
    pub ranges: Vec<DpiStepRange>,
}

impl DpiRangeSpec {
    /// Returns `true` when `dpi` is permitted by either a discrete entry or stepped range.
    #[must_use]
    pub fn contains(&self, dpi: u16) -> bool {
        self.discrete_values.contains(&dpi) || self.ranges.iter().any(|r| r.contains(dpi))
    }
}

/// Capabilities reported by `ExtendedAdjustableDpi::getSensorCapabilities` (`0x2202` fn `1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendedDpiCapabilities {
    /// Whether the sensor supports independent X and Y DPI axes (`p[2] & 0x01`).
    pub supports_independent_y: bool,
    /// Whether the sensor supports lift-off distance (`LOD`) tuning (`p[2] & 0x02`).
    pub supports_lod: bool,
}

/// Full sensor readout returned by `ExtendedAdjustableDpi::getSensorDpi` (`0x2202` fn `5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendedDpiState {
    /// Sensor index echoed in `p[0]`.
    pub sensor_index: u8,
    /// Active horizontal DPI (falling back to default when reported as `0`).
    pub x: u16,
    /// Active vertical DPI (falling back to default when reported as `0`).
    pub y: u16,
    /// Default horizontal DPI.
    pub default_x: u16,
    /// Default vertical DPI.
    pub default_y: u16,
    /// Active lift-off distance byte (`1` Low, `2` Medium, `3` High).
    pub lod: u8,
    /// Default lift-off distance byte.
    pub default_lod: u8,
}

/// Builds a `getSensorCount` (`0x2201` fn `0`) request.
pub fn encode_get_sensor_count_2201(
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

/// Decodes a `getSensorCount` (`0x2201` fn `0`) response.
pub fn decode_sensor_count_2201(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x2201 sensor count".into()))
}

/// Builds a `getSensorDpiList` (`0x2201` fn `1`) request.
pub fn encode_get_dpi_list_2201(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index],
    )
}

/// Decodes a `getSensorDpiList` (`0x2201` fn `1`) response into a [`DpiRangeSpec`].
///
/// Entries are big-endian `u16` values terminated by `0x0000`. A value matching
/// `(v & 0xE000) == 0xE000` encodes step `v & 0x1FFF` between the preceding `min`
/// and following `max`.
pub fn decode_dpi_list_2201(packet: &HidppPacket) -> Result<DpiRangeSpec, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x2201 DPI list response".into(),
        ));
    }
    let mut words = Vec::new();
    let mut offset = 1usize;
    while offset + 1 < p.len() {
        let word = u16::from_be_bytes([p[offset], p[offset + 1]]);
        if word == 0 {
            break;
        }
        words.push(word);
        offset += 2;
    }

    let mut spec = DpiRangeSpec::default();
    let mut i = 0usize;
    while i < words.len() {
        if i + 2 < words.len() && (words[i + 1] & 0xE000) == 0xE000 {
            let min = words[i];
            let step = words[i + 1] & 0x1FFF;
            let max = words[i + 2];
            if step == 0 || max < min {
                return Err(DomainError::InvalidPacket(format!(
                    "invalid 0x2201 DPI step range ({min}, step={step}, {max})"
                )));
            }
            spec.ranges.push(DpiStepRange { min, max, step });
            i += 3;
        } else if (words[i] & 0xE000) == 0xE000 {
            return Err(DomainError::InvalidPacket(
                "unexpected 0x2201 DPI step marker without min/max".into(),
            ));
        } else {
            spec.discrete_values.push(words[i]);
            i += 1;
        }
    }
    Ok(spec)
}

/// Builds a `getSensorDpi` (`0x2201` fn `2`) request for `sensor_index`.
pub fn encode_get_dpi_2201(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index],
    )
}

/// Decodes a `getSensorDpi` (`0x2201` fn `2`) response into a validated [`DpiStage`].
pub fn decode_dpi_2201(packet: &HidppPacket, stage_index: u8) -> Result<DpiStage, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket("short DPI response".into()));
    }
    let current = u16::from_be_bytes([p[1], p[2]]);
    let default = if p.len() >= 5 {
        u16::from_be_bytes([p[3], p[4]])
    } else {
        0
    };
    let dpi = if current == 0 && default > 0 {
        default
    } else {
        current
    };
    DpiStage::symmetric(stage_index, dpi)
}

/// Builds a `setSensorDpi` (`0x2201` fn `3`) request for `sensor_index`.
pub fn encode_set_dpi_2201(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
    dpi: u16,
) -> Result<HidppPacket, DomainError> {
    let stage = DpiStage::symmetric(0, dpi)?;
    let bytes = stage.x.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index, bytes[0], bytes[1]],
    )
}

/// Builds an `ExtendedAdjustableDpi::getSensorCapabilities` (`0x2202` fn `1`) request.
pub fn encode_get_capabilities_2202(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index],
    )
}

/// Decodes an `ExtendedAdjustableDpi::getSensorCapabilities` (`0x2202` fn `1`) response.
pub fn decode_capabilities_2202(
    packet: &HidppPacket,
) -> Result<ExtendedDpiCapabilities, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x2202 capabilities response".into(),
        ));
    }
    Ok(ExtendedDpiCapabilities {
        supports_independent_y: (p[2] & 0x01) != 0,
        supports_lod: (p[2] & 0x02) != 0,
    })
}

/// Builds an `ExtendedAdjustableDpi::getSensorDpi` (`0x2202` fn `5`) request.
pub fn encode_get_dpi_2202(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x05,
        DEFAULT_SOFTWARE_ID,
        &[sensor_index],
    )
}

/// Decodes an `ExtendedAdjustableDpi::getSensorDpi` (`0x2202` fn `5`) response into full state.
pub fn decode_dpi_state_2202(packet: &HidppPacket) -> Result<ExtendedDpiState, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 11 {
        return Err(DomainError::InvalidPacket(
            "short 0x2202 getSensorDpi response".into(),
        ));
    }
    let raw_x = u16::from_be_bytes([p[1], p[2]]);
    let default_x = u16::from_be_bytes([p[3], p[4]]);
    let raw_y = u16::from_be_bytes([p[5], p[6]]);
    let default_y = u16::from_be_bytes([p[7], p[8]]);
    let raw_lod = p[9];
    let default_lod = p[10];
    let x = if raw_x == 0 && default_x > 0 {
        default_x
    } else {
        raw_x
    };
    let y = if raw_y == 0 && default_y > 0 {
        default_y
    } else {
        raw_y
    };
    let lod = if raw_lod == 0 && default_lod > 0 {
        default_lod
    } else {
        raw_lod
    };
    Ok(ExtendedDpiState {
        sensor_index: p[0],
        x,
        y,
        default_x,
        default_y,
        lod,
        default_lod,
    })
}

/// Decodes an `ExtendedAdjustableDpi` (`0x2202` fn `5`) response into a validated [`DpiConfig`].
pub fn decode_dpi_2202(packet: &HidppPacket) -> Result<DpiConfig, DomainError> {
    let state = decode_dpi_state_2202(packet)?;
    let y = if state.y == 0 { state.x } else { state.y };
    let stage = DpiStage::new(0, state.x, y)?;
    DpiConfig::new(0, vec![stage])
}

/// Builds an `ExtendedAdjustableDpi::setSensorDpi` (`0x2202` fn `6`) request.
///
/// When `independent_y` is `false`, `dpiY` bytes `p[3..5]` are encoded as `[0x00, 0x00]`
/// per the `0x2202` specification. When `lod` is `Some(value)`, `value` must be non-zero
/// (`1` Low, `2` Medium, `3` High); firmware rejects `0` with `INVALID_ARGUMENT` when LOD
/// is supported.
pub fn encode_set_dpi_2202(
    device_index: u8,
    feature_index: u8,
    sensor_index: u8,
    stage: DpiStage,
    independent_y: bool,
    lod: Option<u8>,
) -> Result<HidppPacket, DomainError> {
    let x = stage.x.to_be_bytes();
    let y = if independent_y {
        stage.y.to_be_bytes()
    } else {
        [0x00, 0x00]
    };
    match lod {
        Some(0) => Err(DomainError::Validation(
            "0x2202 LOD byte must be non-zero when lift-off distance is supported".into(),
        )),
        Some(lod_byte) => HidppPacket::new(
            ReportId::Long,
            device_index,
            feature_index,
            0x06,
            DEFAULT_SOFTWARE_ID,
            &[sensor_index, x[0], x[1], y[0], y[1], lod_byte],
        ),
        None => HidppPacket::new(
            ReportId::Long,
            device_index,
            feature_index,
            0x06,
            DEFAULT_SOFTWARE_ID,
            &[sensor_index, x[0], x[1], y[0], y[1], 0x00],
        ),
    }
}
