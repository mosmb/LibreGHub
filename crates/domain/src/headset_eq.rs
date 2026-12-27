//! Validated hardware headset equalizer models and presets (`0x8310`).

use std::fmt;

use crate::DomainError;

/// Single hardware equalizer band frequency and gain pairing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadsetEqBand {
    /// Center frequency in Hertz.
    pub frequency_hz: u16,
    /// Gain in decibels within the device's `[db_min, db_max]` range.
    pub gain_db: i8,
}

/// Hardware equalizer capability descriptor reported by `0x8310` fn `0`/`1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadsetEqInfo {
    /// Number of equalizer bands (`1..=15`).
    pub band_count: u8,
    /// Minimum allowed gain in decibels (`<= 0`, `< db_max`).
    pub db_min: i8,
    /// Maximum allowed gain in decibels (`>= 0`, `> db_min`).
    pub db_max: i8,
    /// Center frequencies in Hertz ordered from low to high.
    pub frequencies_hz: Vec<u16>,
}

impl HeadsetEqInfo {
    /// Minimum valid EQ band count.
    pub const MIN_BANDS: u8 = 1;
    /// Maximum valid EQ band count fitting in a single HID++ long report (`1 + 15 <= 16`).
    pub const MAX_BANDS: u8 = 15;

    /// Constructs a validated equalizer descriptor.
    pub fn new(
        band_count: u8,
        db_min: i8,
        db_max: i8,
        frequencies_hz: Vec<u16>,
    ) -> Result<Self, DomainError> {
        if !(Self::MIN_BANDS..=Self::MAX_BANDS).contains(&band_count) {
            return Err(DomainError::Validation(format!(
                "headset EQ band count {band_count} outside allowed range {}..={}",
                Self::MIN_BANDS,
                Self::MAX_BANDS
            )));
        }
        if db_min > 0 || db_max < 0 || db_min >= db_max {
            return Err(DomainError::Validation(format!(
                "invalid headset EQ dB bounds [{db_min}, {db_max}]; expected db_min <= 0 <= db_max and db_min < db_max"
            )));
        }
        if frequencies_hz.len() != usize::from(band_count) {
            return Err(DomainError::Validation(format!(
                "headset EQ frequency count {} does not match band_count {band_count}",
                frequencies_hz.len()
            )));
        }
        Ok(Self {
            band_count,
            db_min,
            db_max,
            frequencies_hz,
        })
    }

    /// Validates that `gain_db` is within `[self.db_min, self.db_max]`.
    pub fn validate_gain(&self, gain_db: i8) -> Result<i8, DomainError> {
        if !(self.db_min..=self.db_max).contains(&gain_db) {
            return Err(DomainError::Validation(format!(
                "headset EQ gain {gain_db} dB outside allowed range {}..={} dB",
                self.db_min, self.db_max
            )));
        }
        Ok(gain_db)
    }

    /// Clamps `gain_db` into `[self.db_min, self.db_max]`.
    #[must_use]
    pub fn clamp_gain(&self, gain_db: i8) -> i8 {
        gain_db.clamp(self.db_min, self.db_max)
    }
}

/// Complete validated equalizer configuration for a headset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadsetEqConfig {
    /// Device equalizer band and gain bounds.
    pub info: HeadsetEqInfo,
    /// Active per-band gains in decibels.
    pub gains_db: Vec<i8>,
}

impl HeadsetEqConfig {
    /// Constructs a validated equalizer configuration.
    pub fn new(info: HeadsetEqInfo, gains_db: Vec<i8>) -> Result<Self, DomainError> {
        let info = HeadsetEqInfo::new(
            info.band_count,
            info.db_min,
            info.db_max,
            info.frequencies_hz,
        )?;
        if gains_db.len() != usize::from(info.band_count) {
            return Err(DomainError::Validation(format!(
                "headset EQ gain count {} does not match band_count {}",
                gains_db.len(),
                info.band_count
            )));
        }
        for &gain in &gains_db {
            info.validate_gain(gain)?;
        }
        Ok(Self { info, gains_db })
    }

    /// Constructs a flat (`0 dB` on all bands) configuration for the given descriptor.
    #[must_use]
    pub fn flat(info: HeadsetEqInfo) -> Self {
        let gains_db = vec![0i8; usize::from(info.band_count)];
        Self { info, gains_db }
    }

    /// Returns paired `(frequency_hz, gain_db)` bands.
    #[must_use]
    pub fn bands(&self) -> Vec<HeadsetEqBand> {
        self.info
            .frequencies_hz
            .iter()
            .zip(self.gains_db.iter())
            .map(|(&frequency_hz, &gain_db)| HeadsetEqBand {
                frequency_hz,
                gain_db,
            })
            .collect()
    }

    /// Updates a single band's gain after validating index and dB bounds.
    pub fn set_band(&mut self, band_index: usize, gain_db: i8) -> Result<(), DomainError> {
        let valid = self.info.validate_gain(gain_db)?;
        let slot = self.gains_db.get_mut(band_index).ok_or_else(|| {
            DomainError::Validation(format!(
                "headset EQ band index {band_index} out of range (band_count={})",
                self.info.band_count
            ))
        })?;
        *slot = valid;
        Ok(())
    }

    /// Applies a deterministic preset curve clamped to this device's dB limits.
    pub fn apply_preset(&mut self, preset: HeadsetEqPreset) {
        self.gains_db = preset.gains_for(&self.info);
    }
}

/// Built-in deterministic hardware equalizer presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeadsetEqPreset {
    /// Neutral `0 dB` across every band.
    Flat,
    /// Emphasizes sub-bass and low-end punch.
    BassBoost,
    /// Reduces rumble and lifts upper-mid/treble cues for footsteps.
    FpsFootsteps,
    /// Cuts muddiness and boosts speech intelligibility frequencies.
    VoiceClarity,
}

impl HeadsetEqPreset {
    /// All built-in presets in display order.
    pub const ALL: [Self; 4] = [
        Self::Flat,
        Self::BassBoost,
        Self::FpsFootsteps,
        Self::VoiceClarity,
    ];

    /// Generates per-band gains clamped to `[info.db_min, info.db_max]`.
    #[must_use]
    pub fn gains_for(&self, info: &HeadsetEqInfo) -> Vec<i8> {
        info.frequencies_hz
            .iter()
            .map(|&freq| {
                let raw = match self {
                    Self::Flat => 0,
                    Self::BassBoost => bass_boost_gain(freq),
                    Self::FpsFootsteps => fps_footsteps_gain(freq),
                    Self::VoiceClarity => voice_clarity_gain(freq),
                };
                info.clamp_gain(raw)
            })
            .collect()
    }

    /// Returns the canonical lowercase identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::BassBoost => "bass_boost",
            Self::FpsFootsteps => "fps_footsteps",
            Self::VoiceClarity => "voice_clarity",
        }
    }

    /// Returns the human-readable preset name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::BassBoost => "Bass Boost",
            Self::FpsFootsteps => "FPS Footsteps",
            Self::VoiceClarity => "Voice Clarity",
        }
    }

    /// Parses a preset name case-insensitively.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "flat" => Ok(Self::Flat),
            "bass_boost" | "bass-boost" | "bass" => Ok(Self::BassBoost),
            "fps_footsteps" | "fps-footsteps" | "fps" | "footsteps" => Ok(Self::FpsFootsteps),
            "voice_clarity" | "voice-clarity" | "voice" => Ok(Self::VoiceClarity),
            other => Err(DomainError::Validation(format!(
                "invalid headset EQ preset '{other}'; expected flat, bass_boost, fps_footsteps, or voice_clarity"
            ))),
        }
    }
}

impl fmt::Display for HeadsetEqPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

const fn bass_boost_gain(freq_hz: u16) -> i8 {
    if freq_hz <= 100 {
        6
    } else if freq_hz <= 300 {
        4
    } else if freq_hz <= 600 {
        1
    } else {
        0
    }
}

const fn fps_footsteps_gain(freq_hz: u16) -> i8 {
    if freq_hz <= 125 {
        -2
    } else if freq_hz <= 500 {
        -1
    } else if freq_hz <= 1500 {
        1
    } else if freq_hz <= 4000 {
        4
    } else if freq_hz <= 8000 {
        5
    } else {
        2
    }
}

const fn voice_clarity_gain(freq_hz: u16) -> i8 {
    if freq_hz <= 125 {
        -3
    } else if freq_hz <= 350 {
        -1
    } else if freq_hz <= 1000 {
        1
    } else if freq_hz <= 3500 {
        4
    } else if freq_hz <= 6000 {
        3
    } else {
        1
    }
}
