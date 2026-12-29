//! Pure-Rust Acoustic / Mic DSP (Blue VO!CE-equivalent) preset model.

use crate::{DomainError, HeadsetEqConfig, HeadsetEqInfo};

/// Standard 10-band octave center frequencies (Hz) used by acoustic EQ curves.
pub const STANDARD_EQ_FREQUENCIES_HZ: [u16; 10] =
    [32, 64, 125, 250, 500, 1_000, 2_000, 4_000, 8_000, 16_000];

/// Validated software microphone & headset DSP preset exported via open audio bridges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcousticDspPreset {
    /// Human-readable preset name (clean, non-empty, max 64 bytes).
    pub name: String,
    /// Microphone preamp gain in decibels (`-12..=+12`).
    pub mic_gain_db: i8,
    /// High-pass filter cutoff frequency in Hertz (`0..=250`; `0` disables).
    pub high_pass_hz: u16,
    /// Noise gate threshold in decibels (`-80..=0`; `0` disables).
    pub noise_gate_db: i8,
    /// Compressor ratio (`1..=10`; `1` is effectively bypass).
    pub compressor_ratio: u8,
    /// De-esser intensity percentage (`0..=100`).
    pub de_esser_level: u8,
    /// 10-band equalizer gain curve in decibels (`-12..=+12` per band).
    pub eq_bands_db: [i8; 10],
}

impl AcousticDspPreset {
    /// Maximum UTF-8 byte length for preset names.
    pub const MAX_NAME_LEN: usize = 64;
    /// Minimum microphone gain in dB.
    pub const MIN_MIC_GAIN_DB: i8 = -12;
    /// Maximum microphone gain in dB.
    pub const MAX_MIC_GAIN_DB: i8 = 12;
    /// Maximum high-pass cutoff frequency in Hz.
    pub const MAX_HIGH_PASS_HZ: u16 = 250;
    /// Minimum noise gate threshold in dB.
    pub const MIN_NOISE_GATE_DB: i8 = -80;
    /// Maximum noise gate threshold in dB.
    pub const MAX_NOISE_GATE_DB: i8 = 0;
    /// Minimum compressor ratio (`1:1`).
    pub const MIN_COMPRESSOR_RATIO: u8 = 1;
    /// Maximum compressor ratio (`10:1`).
    pub const MAX_COMPRESSOR_RATIO: u8 = 10;
    /// Maximum de-esser level percentage.
    pub const MAX_DE_ESSER_LEVEL: u8 = 100;
    /// Minimum per-band EQ gain in dB.
    pub const MIN_EQ_DB: i8 = -12;
    /// Maximum per-band EQ gain in dB.
    pub const MAX_EQ_DB: i8 = 12;

    /// Constructs and validates an acoustic DSP preset.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        mic_gain_db: i8,
        high_pass_hz: u16,
        noise_gate_db: i8,
        compressor_ratio: u8,
        de_esser_level: u8,
        eq_bands_db: [i8; 10],
    ) -> Result<Self, DomainError> {
        let preset = Self {
            name: name.into().trim().to_string(),
            mic_gain_db,
            high_pass_hz,
            noise_gate_db,
            compressor_ratio,
            de_esser_level,
            eq_bands_db,
        };
        preset.validate()?;
        Ok(preset)
    }

    /// Validates all acoustic DSP bounds and rejects control/injection characters in `name`.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.name.is_empty() || self.name.len() > Self::MAX_NAME_LEN {
            return Err(DomainError::Validation(format!(
                "acoustic DSP preset name length must be 1..={}",
                Self::MAX_NAME_LEN
            )));
        }
        if self.name.chars().any(char::is_control) {
            return Err(DomainError::Validation(
                "acoustic DSP preset name cannot contain control characters".into(),
            ));
        }
        if !(Self::MIN_MIC_GAIN_DB..=Self::MAX_MIC_GAIN_DB).contains(&self.mic_gain_db) {
            return Err(DomainError::Validation(format!(
                "mic_gain_db {} outside allowed range {}..={}",
                self.mic_gain_db,
                Self::MIN_MIC_GAIN_DB,
                Self::MAX_MIC_GAIN_DB
            )));
        }
        if self.high_pass_hz > Self::MAX_HIGH_PASS_HZ {
            return Err(DomainError::Validation(format!(
                "high_pass_hz {} exceeds maximum {}",
                self.high_pass_hz,
                Self::MAX_HIGH_PASS_HZ
            )));
        }
        if !(Self::MIN_NOISE_GATE_DB..=Self::MAX_NOISE_GATE_DB).contains(&self.noise_gate_db) {
            return Err(DomainError::Validation(format!(
                "noise_gate_db {} outside allowed range {}..={}",
                self.noise_gate_db,
                Self::MIN_NOISE_GATE_DB,
                Self::MAX_NOISE_GATE_DB
            )));
        }
        if !(Self::MIN_COMPRESSOR_RATIO..=Self::MAX_COMPRESSOR_RATIO)
            .contains(&self.compressor_ratio)
        {
            return Err(DomainError::Validation(format!(
                "compressor_ratio {} outside allowed range {}..={}",
                self.compressor_ratio,
                Self::MIN_COMPRESSOR_RATIO,
                Self::MAX_COMPRESSOR_RATIO
            )));
        }
        if self.de_esser_level > Self::MAX_DE_ESSER_LEVEL {
            return Err(DomainError::Validation(format!(
                "de_esser_level {} exceeds maximum {}",
                self.de_esser_level,
                Self::MAX_DE_ESSER_LEVEL
            )));
        }
        for (idx, &gain) in self.eq_bands_db.iter().enumerate() {
            if !(Self::MIN_EQ_DB..=Self::MAX_EQ_DB).contains(&gain) {
                return Err(DomainError::Validation(format!(
                    "eq_bands_db[{idx}] value {gain} outside allowed range {}..={}",
                    Self::MIN_EQ_DB,
                    Self::MAX_EQ_DB
                )));
            }
        }
        Ok(())
    }

    /// Warm broadcast-style voice preset with rumble cut, moderate compression, and crisp presence.
    #[must_use]
    pub fn broadcaster() -> Self {
        Self {
            name: "Broadcaster".into(),
            mic_gain_db: 2,
            high_pass_hz: 80,
            noise_gate_db: -42,
            compressor_ratio: 4,
            de_esser_level: 35,
            eq_bands_db: [-2, 1, 3, 2, -1, 0, 2, 3, 2, 1],
        }
    }

    /// Balanced studio warmth with gentle low-mid lift and subtle high-pass filtering.
    #[must_use]
    pub fn studio_warm() -> Self {
        Self {
            name: "StudioWarm".into(),
            mic_gain_db: 1,
            high_pass_hz: 60,
            noise_gate_db: -48,
            compressor_ratio: 3,
            de_esser_level: 25,
            eq_bands_db: [-1, 2, 3, 1, 0, 0, 1, 2, 1, 0],
        }
    }

    /// Tight band-limited radio communications preset.
    #[must_use]
    pub fn radio() -> Self {
        Self {
            name: "Radio".into(),
            mic_gain_db: 3,
            high_pass_hz: 220,
            noise_gate_db: -38,
            compressor_ratio: 6,
            de_esser_level: 40,
            eq_bands_db: [-12, -10, -4, 0, 3, 4, 3, -2, -8, -12],
        }
    }

    /// Competitive FPS curve attenuating bass rumble and lifting upper-mid footstep cues.
    #[must_use]
    pub fn fps_footsteps() -> Self {
        Self {
            name: "FpsFootsteps".into(),
            mic_gain_db: 0,
            high_pass_hz: 90,
            noise_gate_db: -50,
            compressor_ratio: 2,
            de_esser_level: 15,
            eq_bands_db: [-4, -3, -2, -1, 0, 1, 4, 5, 4, 2],
        }
    }

    /// Sub-bass and low-end punch curve.
    #[must_use]
    pub fn bass_boost() -> Self {
        Self {
            name: "BassBoost".into(),
            mic_gain_db: 0,
            high_pass_hz: 0,
            noise_gate_db: -60,
            compressor_ratio: 1,
            de_esser_level: 0,
            eq_bands_db: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
        }
    }

    /// Neutral bypass preset with `0 dB` across every band.
    #[must_use]
    pub fn flat() -> Self {
        Self {
            name: "Flat".into(),
            mic_gain_db: 0,
            high_pass_hz: 0,
            noise_gate_db: 0,
            compressor_ratio: 1,
            de_esser_level: 0,
            eq_bands_db: [0; 10],
        }
    }

    /// Returns all six built-in presets in display order.
    #[must_use]
    pub fn builtins() -> Vec<Self> {
        vec![
            Self::broadcaster(),
            Self::studio_warm(),
            Self::radio(),
            Self::fps_footsteps(),
            Self::bass_boost(),
            Self::flat(),
        ]
    }

    /// Looks up a built-in preset case-insensitively (ignoring spaces, underscores, and hyphens).
    pub fn from_name(raw: &str) -> Result<Self, DomainError> {
        let key: String = raw
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        match key.as_str() {
            "broadcaster" => Ok(Self::broadcaster()),
            "studiowarm" => Ok(Self::studio_warm()),
            "radio" => Ok(Self::radio()),
            "fpsfootsteps" | "footsteps" | "fps" => Ok(Self::fps_footsteps()),
            "bassboost" | "bass" => Ok(Self::bass_boost()),
            "flat" => Ok(Self::flat()),
            other => Err(DomainError::Validation(format!(
                "unknown acoustic DSP preset '{other}'"
            ))),
        }
    }

    /// Projects this preset's 10-band curve into a hardware-compatible [`HeadsetEqConfig`].
    #[must_use]
    pub fn to_headset_eq_config(&self) -> HeadsetEqConfig {
        let info = HeadsetEqInfo {
            band_count: 10,
            db_min: Self::MIN_EQ_DB,
            db_max: Self::MAX_EQ_DB,
            frequencies_hz: STANDARD_EQ_FREQUENCIES_HZ.to_vec(),
        };
        HeadsetEqConfig {
            info,
            gains_db: self.eq_bands_db.to_vec(),
        }
    }
}
