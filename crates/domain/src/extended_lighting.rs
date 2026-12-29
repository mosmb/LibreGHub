//! Extended software LIGHTSYNC effects and multi-zone lighting configuration.

use std::fmt;

use crate::{DomainError, LightingConfig, LightingEffect, RgbColor};

/// Travel direction for wave lighting effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaveDirection {
    /// Sweep from left edge to right edge.
    LeftToRight,
    /// Sweep from right edge to left edge.
    RightToLeft,
    /// Sweep from top edge to bottom edge.
    TopToBottom,
    /// Sweep from bottom edge to top edge.
    BottomToTop,
    /// Expand radially outward from the center.
    RadialOut,
    /// Contract radially inward toward the center.
    RadialIn,
}

impl WaveDirection {
    /// Returns the canonical lowercase identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LeftToRight => "left_to_right",
            Self::RightToLeft => "right_to_left",
            Self::TopToBottom => "top_to_bottom",
            Self::BottomToTop => "bottom_to_top",
            Self::RadialOut => "radial_out",
            Self::RadialIn => "radial_in",
        }
    }

    /// Parses a wave direction case-insensitively.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "left_to_right" | "left-to-right" => Ok(Self::LeftToRight),
            "right_to_left" | "right-to-left" => Ok(Self::RightToLeft),
            "top_to_bottom" | "top-to-bottom" => Ok(Self::TopToBottom),
            "bottom_to_top" | "bottom-to-top" => Ok(Self::BottomToTop),
            "radial_out" | "radial-out" => Ok(Self::RadialOut),
            "radial_in" | "radial-in" => Ok(Self::RadialIn),
            other => Err(DomainError::Validation(format!(
                "invalid wave direction '{other}'"
            ))),
        }
    }
}

impl fmt::Display for WaveDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Full software-layer LIGHTSYNC effect modes beyond basic onboard effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendedLightingEffect {
    /// LEDs turned off.
    Off,
    /// Constant static color.
    Static {
        /// Target LED color.
        color: RgbColor,
    },
    /// Pulsing breathing effect.
    Breathing {
        /// Target LED color.
        color: RgbColor,
        /// Full cycle period in milliseconds (`100..=60000`).
        period_ms: u16,
    },
    /// Continuous spectrum color cycle.
    ColorCycle {
        /// Full cycle period in milliseconds (`100..=60000`).
        period_ms: u16,
    },
    /// Directional animated color wave.
    Wave {
        /// Sweep direction across LEDs.
        direction: WaveDirection,
        /// Animation speed period in milliseconds (`100..=60000`).
        speed_ms: u16,
    },
    /// Twinkling starfield animation.
    Starlight {
        /// Star sparkle foreground color.
        color: RgbColor,
        /// Background sky color.
        sky_color: RgbColor,
        /// Animation speed period in milliseconds (`100..=60000`).
        speed_ms: u16,
    },
    /// Keypress/event ripple burst animation.
    Ripple {
        /// Ripple ring color.
        color: RgbColor,
        /// Ripple propagation period in milliseconds (`100..=60000`).
        speed_ms: u16,
    },
    /// Dynamic screen region color sampler mode.
    ScreenSampler,
    /// Real-time audio spectrum visualizer mode.
    AudioVisualizer,
}

impl ExtendedLightingEffect {
    /// Minimum allowed animation period/speed in milliseconds.
    pub const MIN_PERIOD_MS: u16 = 100;
    /// Maximum allowed animation period/speed in milliseconds.
    pub const MAX_PERIOD_MS: u16 = 60_000;

    /// Validates animation timing bounds on this effect.
    pub fn validate(&self) -> Result<(), DomainError> {
        let period = match *self {
            Self::Breathing { period_ms, .. } | Self::ColorCycle { period_ms } => Some(period_ms),
            Self::Wave { speed_ms, .. }
            | Self::Starlight { speed_ms, .. }
            | Self::Ripple { speed_ms, .. } => Some(speed_ms),
            Self::Off | Self::Static { .. } | Self::ScreenSampler | Self::AudioVisualizer => None,
        };
        if let Some(ms) = period {
            if !(Self::MIN_PERIOD_MS..=Self::MAX_PERIOD_MS).contains(&ms) {
                return Err(DomainError::Validation(format!(
                    "lighting effect period {ms} ms outside allowed range {}..={} ms",
                    Self::MIN_PERIOD_MS,
                    Self::MAX_PERIOD_MS
                )));
            }
        }
        Ok(())
    }

    /// Downgrades to a basic onboard [`LightingEffect`] when directly representable.
    #[must_use]
    pub const fn to_basic_effect(self) -> Option<LightingEffect> {
        match self {
            Self::Off => Some(LightingEffect::Off),
            Self::Static { color } => Some(LightingEffect::Static { color }),
            Self::Breathing { color, period_ms } => {
                Some(LightingEffect::Breathing { color, period_ms })
            }
            Self::ColorCycle { period_ms } => Some(LightingEffect::ColorCycle { period_ms }),
            Self::Wave { .. }
            | Self::Starlight { .. }
            | Self::Ripple { .. }
            | Self::ScreenSampler
            | Self::AudioVisualizer => None,
        }
    }

    /// Upgrades a basic onboard [`LightingEffect`].
    #[must_use]
    pub const fn from_basic_effect(effect: LightingEffect) -> Self {
        match effect {
            LightingEffect::Off => Self::Off,
            LightingEffect::Static { color } => Self::Static { color },
            LightingEffect::Breathing { color, period_ms } => Self::Breathing { color, period_ms },
            LightingEffect::ColorCycle { period_ms } => Self::ColorCycle { period_ms },
        }
    }
}

/// Multi-zone software lighting setting with optional inactivity dim timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneLightingConfig {
    /// Hardware zone index (`0` = primary/logo, `1` = keys/accent, etc.).
    pub zone_id: u8,
    /// Selected extended lighting effect.
    pub effect: ExtendedLightingEffect,
    /// Brightness percentage (`0..=100`).
    pub brightness: u8,
    /// Optional inactivity timeout in seconds before dimming LEDs.
    pub inactivity_dim_secs: Option<u16>,
}

impl ZoneLightingConfig {
    /// Maximum allowed inactivity dim timeout in seconds (1 hour).
    pub const MAX_INACTIVITY_DIM_SECS: u16 = 3600;

    /// Constructs a validated zone lighting configuration.
    pub fn new(
        zone_id: u8,
        effect: ExtendedLightingEffect,
        brightness: u8,
        inactivity_dim_secs: Option<u16>,
    ) -> Result<Self, DomainError> {
        let cfg = Self {
            zone_id,
            effect,
            brightness,
            inactivity_dim_secs,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates brightness, effect period, and inactivity dim bounds.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.brightness > 100 {
            return Err(DomainError::Validation(format!(
                "lighting brightness {} exceeds 100%",
                self.brightness
            )));
        }
        self.effect.validate()?;
        if let Some(secs) = self.inactivity_dim_secs {
            if secs == 0 || secs > Self::MAX_INACTIVITY_DIM_SECS {
                return Err(DomainError::Validation(format!(
                    "inactivity_dim_secs {secs} outside allowed range 1..={}",
                    Self::MAX_INACTIVITY_DIM_SECS
                )));
            }
        }
        Ok(())
    }

    /// Converts to a basic onboard [`LightingConfig`] if the effect is hardware-compatible.
    #[must_use]
    pub fn to_basic_lighting(&self) -> Option<LightingConfig> {
        let effect = self.effect.to_basic_effect()?;
        LightingConfig::new(self.zone_id, effect, self.brightness).ok()
    }

    /// Upgrades a basic onboard [`LightingConfig`].
    #[must_use]
    pub fn from_basic_lighting(cfg: &LightingConfig) -> Self {
        Self {
            zone_id: cfg.zone_id,
            effect: ExtendedLightingEffect::from_basic_effect(cfg.effect),
            brightness: cfg.brightness,
            inactivity_dim_secs: None,
        }
    }
}
