//! Hardware headset `Equalizer` (`0x8310`) wire codec.
//!
//! Layout follows Logitech HID++ 2.0 `0x8310` / Solaar `Equalizer`:
//! - fn `0x00`: `getEqInfo()` -> `[band_count, db_range, reserved, db_min, db_max]`
//! - fn `0x01`: `getEqFrequencies(start_band)` -> `[start_band, f0_hi, f0_lo, ...]` (up to 7 `u16` BE)
//! - fn `0x02`: `getEqLevels(0x00)` -> `[g0 as i8, g1 as i8, ...]`
//! - fn `0x03`: `setEqLevels(0x02, g0, ...)` -> prefix `0x02` applies & persists on device

use domain::{DomainError, HeadsetEqConfig, HeadsetEqInfo};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Maximum bands fitting alongside the `0x02` write prefix in one 16-byte long-report payload.
pub const MAX_EQ_BANDS: u8 = HeadsetEqInfo::MAX_BANDS;
/// Maximum big-endian `u16` center frequencies returned per `fn 0x01` page.
pub const FREQS_PER_PAGE: usize = 7;
/// Write mode prefix (`0x02` = apply and persist per Solaar `write_prefix_bytes = b"\x02"`).
pub const EQ_WRITE_PREFIX: u8 = 0x02;

/// Parsed band count and signed dB bounds returned by `0x8310` fn `0x00`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqInfoHeader {
    /// Number of equalizer bands (`1..=15`).
    pub band_count: u8,
    /// Raw symmetric range byte `p[1]`.
    pub db_range: u8,
    /// Minimum allowed gain in dB (`<= 0`).
    pub db_min: i8,
    /// Maximum allowed gain in dB (`>= 0`).
    pub db_max: i8,
}

/// Encodes a `getEqInfo` (`0x8310` fn `0x00`) request.
pub fn encode_get_eq_info(device_index: u8, feature_index: u8) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `getEqInfo` (`0x8310` fn `0x00`) response into [`EqInfoHeader`].
pub fn decode_eq_info(packet: &HidppPacket) -> Result<EqInfoHeader, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 5 {
        return Err(DomainError::InvalidPacket(
            "short 0x8310 getEqInfo response".into(),
        ));
    }
    let band_count = p[0];
    let db_range = p[1];
    let raw_min = p[3];
    let raw_max = p[4];

    if !(1..=MAX_EQ_BANDS).contains(&band_count) {
        return Err(DomainError::InvalidPacket(format!(
            "invalid 0x8310 band count {band_count}; expected 1..={MAX_EQ_BANDS}"
        )));
    }
    if db_range > i8::MAX as u8 {
        return Err(DomainError::InvalidPacket(format!(
            "invalid 0x8310 db_range {db_range}; exceeds signed i8 max"
        )));
    }

    let db_min = if raw_min == 0 {
        -(db_range as i8)
    } else {
        let signed = raw_min as i8;
        if (1..=24).contains(&signed) && db_range > 0 {
            -signed
        } else {
            signed
        }
    };
    let db_max = if raw_max == 0 {
        db_range as i8
    } else {
        raw_max as i8
    };

    if db_min > 0 || db_max < 0 || db_min >= db_max {
        return Err(DomainError::InvalidPacket(format!(
            "invalid 0x8310 dB bounds [{db_min}, {db_max}] (db_range={db_range}, raw_min=0x{raw_min:02X}, raw_max=0x{raw_max:02X})"
        )));
    }

    Ok(EqInfoHeader {
        band_count,
        db_range,
        db_min,
        db_max,
    })
}

/// Encodes a `getEqFrequencies` (`0x8310` fn `0x01`) request starting at `start_band`.
pub fn encode_get_eq_frequencies(
    device_index: u8,
    feature_index: u8,
    start_band: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[start_band],
    )
}

/// Decodes up to `min(7, count_remaining)` big-endian `u16` frequencies from `p[1..]`.
pub fn decode_eq_frequencies(
    packet: &HidppPacket,
    count_remaining: usize,
) -> Result<Vec<u16>, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    let take = count_remaining.min(FREQS_PER_PAGE);
    let required = 1 + take * 2;
    if p.len() < required {
        return Err(DomainError::InvalidPacket(format!(
            "short 0x8310 frequency response: need {required} bytes, got {}",
            p.len()
        )));
    }
    let mut freqs = Vec::with_capacity(take);
    for i in 0..take {
        let base = 1 + i * 2;
        freqs.push(u16::from_be_bytes([p[base], p[base + 1]]));
    }
    Ok(freqs)
}

/// Encodes a `getEqLevels` (`0x8310` fn `0x02`) request for active slot `0x00`.
pub fn encode_get_eq_levels(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[0x00],
    )
}

/// Decodes signed `i8` gains from `0x8310` fn `0x02` and validates each against `info`.
pub fn decode_eq_levels(
    packet: &HidppPacket,
    info: &HeadsetEqInfo,
) -> Result<Vec<i8>, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    let count = usize::from(info.band_count);
    if p.len() < count {
        return Err(DomainError::InvalidPacket(format!(
            "short 0x8310 levels response: need {count} bytes, got {}",
            p.len()
        )));
    }
    let mut gains = Vec::with_capacity(count);
    for &raw in &p[..count] {
        gains.push(info.validate_gain(raw as i8)?);
    }
    Ok(gains)
}

/// Encodes a `setEqLevels` (`0x8310` fn `0x03`) request with prefix byte `0x02`.
pub fn encode_set_eq_levels(
    device_index: u8,
    feature_index: u8,
    config: &HeadsetEqConfig,
) -> Result<HidppPacket, DomainError> {
    let validated = HeadsetEqConfig::new(config.info.clone(), config.gains_db.clone())?;
    let mut payload = Vec::with_capacity(1 + validated.gains_db.len());
    payload.push(EQ_WRITE_PREFIX);
    for gain in validated.gains_db {
        payload.push(gain as u8);
    }
    if payload.len() > ReportId::Long.payload_len() {
        return Err(DomainError::InvalidPacketLength {
            expected: ReportId::Long.payload_len(),
            actual: payload.len(),
        });
    }
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}
