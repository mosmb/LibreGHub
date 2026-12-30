//! Hardware headset `Equalizer` (`0x8310`) wire codec.
//!
//! Layout follows Logitech HID++ 2.0 `0x8310`:
//! - fn `0x00`: `getEqInfo()` -> `[band_count, db_range, capabilities, db_min, db_max]`
//! - fn `0x01`: `getEqFrequencies(start_band)` -> `[start_band, f0_hi, f0_lo, ...]` (up to 7 `u16` BE)
//! - fn `0x02`: `getEqLevels(location)` -> `[g0 as i8, g1 as i8, ...]` (`0x00` EEPROM, `0x01` RAM)
//! - fn `0x03`: `setEqLevels(persistence, g0, ...)` -> `0x00` RAM, `0x01` RAM+EEPROM, `0x02` EEPROM

use domain::{DomainError, HeadsetEqConfig, HeadsetEqInfo};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Maximum bands fitting alongside the persistence prefix in one 16-byte long-report payload.
pub const MAX_EQ_BANDS: u8 = HeadsetEqInfo::MAX_BANDS;
/// Maximum big-endian `u16` center frequencies returned per `fn 0x01` page.
pub const FREQS_PER_PAGE: usize = 7;

/// Capability bitflags returned in `p[2]` of `0x8310` fn `0x00` (`getEqInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EqCapabilities {
    /// Raw capability bitfield reported by the firmware.
    pub raw: u8,
    /// Bit 0 (`0x01`): equalizer bands are stored as signed dB gains.
    pub stored_as_gains: bool,
    /// Bit 1 (`0x02`): equalizer bands are stored as biquad filter coefficients.
    pub stored_as_coefficients: bool,
}

impl EqCapabilities {
    /// Capability bit indicating gain-based EQ storage.
    pub const STORED_AS_GAINS: u8 = 0x01;
    /// Capability bit indicating coefficient-based EQ storage.
    pub const STORED_AS_COEFFICIENTS: u8 = 0x02;

    /// Decodes raw `p[2]` capability flags from `getEqInfo`.
    #[must_use]
    pub const fn from_raw(raw: u8) -> Self {
        Self {
            raw,
            stored_as_gains: (raw & Self::STORED_AS_GAINS) != 0,
            stored_as_coefficients: (raw & Self::STORED_AS_COEFFICIENTS) != 0,
        }
    }
}

/// Target storage location for `0x8310` fn `0x02` (`getEqLevels`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EqGainLocation {
    /// Non-volatile EEPROM preset (`0x00`).
    Eeprom = 0x00,
    /// Currently active volatile RAM EQ (`0x01`).
    Ram = 0x01,
}

impl EqGainLocation {
    /// Returns the wire byte passed in parameter 0 of `fn 0x02`.
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        self as u8
    }

    /// Parses a wire byte from `fn 0x02` parameter 0.
    #[must_use]
    pub const fn from_byte(raw: u8) -> Option<Self> {
        match raw {
            0x00 => Some(Self::Eeprom),
            0x01 => Some(Self::Ram),
            _ => None,
        }
    }
}

/// Persistence mode for `0x8310` fn `0x03` (`setEqLevels`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum EqGainPersistence {
    /// Update active RAM only without wearing EEPROM (`0x00`).
    Volatile = 0x00,
    /// Update both active RAM and persistent EEPROM (`0x01`).
    #[default]
    VolatileAndNonVolatile = 0x01,
    /// Persist to EEPROM only without updating active RAM (`0x02`).
    NonVolatileOnly = 0x02,
}

impl EqGainPersistence {
    /// Returns the wire byte passed in parameter 0 of `fn 0x03`.
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        self as u8
    }

    /// Parses a wire byte from `fn 0x03` parameter 0.
    #[must_use]
    pub const fn from_byte(raw: u8) -> Option<Self> {
        match raw {
            0x00 => Some(Self::Volatile),
            0x01 => Some(Self::VolatileAndNonVolatile),
            0x02 => Some(Self::NonVolatileOnly),
            _ => None,
        }
    }

    /// Returns the canonical CLI label (`ram`, `both`, or `eeprom`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Volatile => "ram",
            Self::VolatileAndNonVolatile => "both",
            Self::NonVolatileOnly => "eeprom",
        }
    }

    /// Parses a case-insensitive CLI persistence label (`ram`, `both`, or `eeprom`).
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ram" | "volatile" => Ok(Self::Volatile),
            "both" | "ram+eeprom" | "volatile_and_non_volatile" => Ok(Self::VolatileAndNonVolatile),
            "eeprom" | "non_volatile" | "nv" => Ok(Self::NonVolatileOnly),
            other => Err(DomainError::Validation(format!(
                "invalid EQ persistence '{other}'; expected ram, both, or eeprom"
            ))),
        }
    }
}

/// Parsed band count, capabilities, and signed dB bounds returned by `0x8310` fn `0x00`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqInfoHeader {
    /// Number of equalizer bands (`1..=15`).
    pub band_count: u8,
    /// Raw symmetric range byte `p[1]`.
    pub db_range: u8,
    /// Decoded capability flags byte `p[2]`.
    pub capabilities: EqCapabilities,
    /// Minimum allowed gain in dB (`<= 0`).
    pub db_min: i8,
    /// Maximum allowed gain in dB (`>= 0`).
    pub db_max: i8,
}

/// Read-only `0x8310` snapshot distinguishing active RAM gains from saved EEPROM gains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EqualizerDiagnostics {
    /// Descriptor header reported by `fn 0x00`.
    pub header: EqInfoHeader,
    /// Center frequencies in Hertz reported by `fn 0x01`.
    pub frequencies_hz: Vec<u16>,
    /// Active volatile RAM gains (`fn 0x02` param `0x01`), if supported by firmware.
    pub ram_gains_db: Option<Vec<i8>>,
    /// Saved non-volatile EEPROM gains (`fn 0x02` param `0x00`), if supported by firmware.
    pub eeprom_gains_db: Option<Vec<i8>>,
}

impl EqualizerDiagnostics {
    /// Builds a validated [`HeadsetEqInfo`] from header bounds and frequencies.
    pub fn info(&self) -> Result<HeadsetEqInfo, DomainError> {
        HeadsetEqInfo::new(
            self.header.band_count,
            self.header.db_min,
            self.header.db_max,
            self.frequencies_hz.clone(),
        )
    }

    /// Returns the preferred active gain curve (RAM if available, otherwise EEPROM).
    #[must_use]
    pub fn active_gains_db(&self) -> Option<&[i8]> {
        self.ram_gains_db
            .as_deref()
            .or(self.eeprom_gains_db.as_deref())
    }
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

/// Returns `true` when `err` indicates firmware rejected an `0x8310` location/persistence byte.
#[must_use]
pub fn is_eq_param_rejection(err: &DomainError) -> bool {
    matches!(
        err,
        DomainError::Protocol {
            code: 0x02 | 0x05 | 0x09,
            ..
        } | DomainError::UnsupportedFeature(_)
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
    let capabilities = EqCapabilities::from_raw(p[2]);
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
        capabilities,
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

/// Encodes a `getEqLevels` (`0x8310` fn `0x02`) request for an explicit [`EqGainLocation`].
pub fn encode_get_eq_levels_at(
    device_index: u8,
    feature_index: u8,
    location: EqGainLocation,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[location.as_byte()],
    )
}

/// Encodes a `getEqLevels` (`0x8310` fn `0x02`) request defaulting to active [`EqGainLocation::Ram`].
pub fn encode_get_eq_levels(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    encode_get_eq_levels_at(device_index, feature_index, EqGainLocation::Ram)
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

/// Encodes a `setEqLevels` (`0x8310` fn `0x03`) request with an explicit [`EqGainPersistence`].
pub fn encode_set_eq_levels_with_persistence(
    device_index: u8,
    feature_index: u8,
    config: &HeadsetEqConfig,
    persistence: EqGainPersistence,
) -> Result<HidppPacket, DomainError> {
    let validated = HeadsetEqConfig::new(config.info.clone(), config.gains_db.clone())?;
    let mut payload = Vec::with_capacity(1 + validated.gains_db.len());
    payload.push(persistence.as_byte());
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

/// Encodes a `setEqLevels` (`0x8310` fn `0x03`) request defaulting to [`EqGainPersistence::VolatileAndNonVolatile`].
pub fn encode_set_eq_levels(
    device_index: u8,
    feature_index: u8,
    config: &HeadsetEqConfig,
) -> Result<HidppPacket, DomainError> {
    encode_set_eq_levels_with_persistence(
        device_index,
        feature_index,
        config,
        EqGainPersistence::VolatileAndNonVolatile,
    )
}
