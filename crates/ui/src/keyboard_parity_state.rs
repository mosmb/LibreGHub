//! Extended 9-effect LIGHTSYNC, layout legend mapping, M-banks, and Game Mode picker state.

use domain::{
    key_name, DomainError, ExtendedLightingEffect, GameModeConfig, KeyboardLayout, RgbColor,
    WaveDirection, GAME_MODE_CAPS_LOCK, GAME_MODE_INSERT, GAME_MODE_NUM_LOCK,
    GAME_MODE_SCROLL_LOCK, GAME_MODE_WINDOWS,
};

use crate::human_color_name;

/// Selectable pill variant for the 9 extended LIGHTSYNC effects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ExtendedLightingEffectChoice {
    /// Constant static color.
    Static,
    /// Pulsing breathing effect.
    Breathing,
    /// Continuous spectrum color cycle.
    Cycle,
    /// Directional animated color wave.
    #[default]
    Wave,
    /// Twinkling starfield animation.
    Starlight,
    /// Keypress ripple burst animation.
    Ripple,
    /// Dynamic screen region color sampler (RAM-only).
    ScreenSampler,
    /// Real-time audio spectrum visualizer (RAM-only).
    AudioVisualizer,
    /// LEDs turned off.
    Off,
}

impl ExtendedLightingEffectChoice {
    /// All 9 LIGHTSYNC effects in Nocturne display order.
    pub const ALL: [Self; 9] = [
        Self::Static,
        Self::Breathing,
        Self::Cycle,
        Self::Wave,
        Self::Starlight,
        Self::Ripple,
        Self::ScreenSampler,
        Self::AudioVisualizer,
        Self::Off,
    ];

    /// Human-readable pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Static => "Static",
            Self::Breathing => "Breathing",
            Self::Cycle => "Cycle",
            Self::Wave => "Wave",
            Self::Starlight => "Starlight",
            Self::Ripple => "Ripple",
            Self::ScreenSampler => "Screen Sampler",
            Self::AudioVisualizer => "Audio Visualizer",
            Self::Off => "Off",
        }
    }

    /// Returns `true` for dynamic host effects that never write onboard flash.
    #[must_use]
    pub const fn is_ram_only(self) -> bool {
        matches!(self, Self::ScreenSampler | Self::AudioVisualizer)
    }

    /// Converts a domain [`ExtendedLightingEffect`] into its pill choice.
    #[must_use]
    pub const fn from_domain(effect: ExtendedLightingEffect) -> Self {
        match effect {
            ExtendedLightingEffect::Static { .. } => Self::Static,
            ExtendedLightingEffect::Breathing { .. } => Self::Breathing,
            ExtendedLightingEffect::ColorCycle { .. } => Self::Cycle,
            ExtendedLightingEffect::Wave { .. } => Self::Wave,
            ExtendedLightingEffect::Starlight { .. } => Self::Starlight,
            ExtendedLightingEffect::Ripple { .. } => Self::Ripple,
            ExtendedLightingEffect::ScreenSampler => Self::ScreenSampler,
            ExtendedLightingEffect::AudioVisualizer => Self::AudioVisualizer,
            ExtendedLightingEffect::Off => Self::Off,
        }
    }

    /// Builds the corresponding domain [`ExtendedLightingEffect`] with safe default timings.
    #[must_use]
    pub const fn to_domain(
        self,
        color: RgbColor,
        star_color: RgbColor,
        wave_direction: WaveDirection,
        speed_ms: u16,
    ) -> ExtendedLightingEffect {
        let clamped_ms = if speed_ms < ExtendedLightingEffect::MIN_PERIOD_MS {
            ExtendedLightingEffect::MIN_PERIOD_MS
        } else if speed_ms > ExtendedLightingEffect::MAX_PERIOD_MS {
            ExtendedLightingEffect::MAX_PERIOD_MS
        } else {
            speed_ms
        };
        match self {
            Self::Static => ExtendedLightingEffect::Static { color },
            Self::Breathing => ExtendedLightingEffect::Breathing {
                color,
                period_ms: clamped_ms,
            },
            Self::Cycle => ExtendedLightingEffect::ColorCycle {
                period_ms: clamped_ms,
            },
            Self::Wave => ExtendedLightingEffect::Wave {
                direction: wave_direction,
                speed_ms: clamped_ms,
            },
            Self::Starlight => ExtendedLightingEffect::Starlight {
                color: star_color,
                sky_color: color,
                speed_ms: clamped_ms,
            },
            Self::Ripple => ExtendedLightingEffect::Ripple {
                color,
                speed_ms: clamped_ms,
            },
            Self::ScreenSampler => ExtendedLightingEffect::ScreenSampler,
            Self::AudioVisualizer => ExtendedLightingEffect::AudioVisualizer,
            Self::Off => ExtendedLightingEffect::Off,
        }
    }
}

/// Target lighting zone selector in Keyboard Studio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LightingZoneTarget {
    /// Apply lighting across every keyboard LED.
    #[default]
    AllKeys,
    /// Apply lighting to the main alphanumeric cluster.
    PrimaryKeys,
    /// Apply lighting to media keys and top control strip.
    MediaAndTop,
    /// Apply lighting to the illuminated brand logo.
    Logo,
    /// Apply individual per-key paint overrides.
    PerKeyPaint,
}

impl LightingZoneTarget {
    /// Ordered zone target pills.
    pub const ALL: [Self; 5] = [
        Self::AllKeys,
        Self::PrimaryKeys,
        Self::MediaAndTop,
        Self::Logo,
        Self::PerKeyPaint,
    ];

    /// Human-readable segmented pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AllKeys => "All Keys",
            Self::PrimaryKeys => "Primary Keys",
            Self::MediaAndTop => "Media & Top",
            Self::Logo => "Logo",
            Self::PerKeyPaint => "Per-Key Paint",
        }
    }
}

/// Keyboard inactivity LED dim timer presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum InactivityDimTimeout {
    /// Never dim automatically.
    Off,
    /// Dim after 1 minute of inactivity.
    Min1,
    /// Dim after 5 minutes of inactivity.
    #[default]
    Min5,
    /// Dim after 15 minutes of inactivity.
    Min15,
    /// Dim after 30 minutes of inactivity.
    Min30,
}

impl InactivityDimTimeout {
    /// Ordered timeout presets matching the segmented control.
    pub const ALL: [Self; 5] = [Self::Off, Self::Min1, Self::Min5, Self::Min15, Self::Min30];

    /// Human-readable segmented pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Min1 => "1 min",
            Self::Min5 => "5 min",
            Self::Min15 => "15 min",
            Self::Min30 => "30 min",
        }
    }

    /// Corresponding timeout in seconds for [`domain::ZoneLightingConfig`].
    #[must_use]
    pub const fn secs(self) -> Option<u16> {
        match self {
            Self::Off => None,
            Self::Min1 => Some(60),
            Self::Min5 => Some(300),
            Self::Min15 => Some(900),
            Self::Min30 => Some(1_800),
        }
    }
}

/// Direct click-mode toggle on the TKL keyboard schematic (`Keys & Game Mode` tab).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum KeyboardInteractionMode {
    /// Clicking a keycap selects it for remapping.
    #[default]
    RemapKeys,
    /// Clicking a keycap toggles it in the Custom Game Mode blocklist.
    CustomGameModePicker,
}

impl KeyboardInteractionMode {
    /// Ordered modes rendered in the segmented switch.
    pub const ALL: [Self; 2] = [Self::RemapKeys, Self::CustomGameModePicker];

    /// Human-readable segmented pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RemapKeys => "Remap Keys",
            Self::CustomGameModePicker => "Custom Game Mode Picker",
        }
    }
}

/// Keyboard hardware macro bank selector (`M1` / `M2` / `M3`, capability-gated).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum KeyboardMBank {
    /// Bank M1.
    #[default]
    M1,
    /// Bank M2.
    M2,
    /// Bank M3.
    M3,
}

impl KeyboardMBank {
    /// Ordered macro bank pills.
    pub const ALL: [Self; 3] = [Self::M1, Self::M2, Self::M3];

    /// Zero-based bank index.
    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::M1 => 0,
            Self::M2 => 1,
            Self::M3 => 2,
        }
    }

    /// Human-readable pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
        }
    }
}

/// Removable chip entry summarizing one blocked Game Mode key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameModeChip {
    /// USB HID keyboard usage code (`0x01..=0xFE`).
    pub usage: u8,
    /// Concise human chip label (for example `"WIN"`, `"CAPS"`, or `"MENU"`).
    pub label: String,
}

/// Concise human-readable label for a [`WaveDirection`].
#[must_use]
pub const fn wave_direction_label(direction: WaveDirection) -> &'static str {
    match direction {
        WaveDirection::LeftToRight => "Left → Right",
        WaveDirection::RightToLeft => "Right → Left",
        WaveDirection::TopToBottom => "Top → Bottom",
        WaveDirection::BottomToTop => "Bottom → Top",
        WaveDirection::RadialOut => "Center Out",
        WaveDirection::RadialIn => "Center In",
    }
}

/// Returns `true` when the given layout uses the tall ISO Enter keycap.
#[must_use]
pub const fn is_iso_enter(layout: KeyboardLayout) -> bool {
    matches!(
        layout,
        KeyboardLayout::Iso | KeyboardLayout::Azerty | KeyboardLayout::Qwertz
    )
}

/// Maps a physical USB HID Usage Page `0x07` code to its keycap legend for `layout`.
#[must_use]
pub fn key_legend_for_layout(layout: KeyboardLayout, hid_usage: u8) -> &'static str {
    match (layout, hid_usage) {
        (KeyboardLayout::Azerty, 0x14) => "A",
        (KeyboardLayout::Azerty, 0x1A) => "Z",
        (KeyboardLayout::Azerty, 0x04) => "Q",
        (KeyboardLayout::Azerty, 0x1D) => "W",
        (KeyboardLayout::Azerty, 0x33) => "M",
        (KeyboardLayout::Azerty, 0x10) => ",",
        (KeyboardLayout::Azerty, 0x1E) => "&",
        (KeyboardLayout::Azerty, 0x1F) => "é",
        (KeyboardLayout::Azerty, 0x20) => "\"",
        (KeyboardLayout::Azerty, 0x21) => "'",
        (KeyboardLayout::Azerty, 0x22) => "(",
        (KeyboardLayout::Azerty, 0x23) => "-",
        (KeyboardLayout::Azerty, 0x24) => "è",
        (KeyboardLayout::Azerty, 0x25) => "_",
        (KeyboardLayout::Azerty, 0x26) => "ç",
        (KeyboardLayout::Azerty, 0x27) => "à",
        (KeyboardLayout::Qwertz, 0x1C) => "Z",
        (KeyboardLayout::Qwertz, 0x1D) => "Y",
        (KeyboardLayout::Iso | KeyboardLayout::Azerty | KeyboardLayout::Qwertz, 0xE6) => "AltGr",
        (KeyboardLayout::Ansi, 0xE6) => "RAlt",
        (KeyboardLayout::Iso | KeyboardLayout::Azerty | KeyboardLayout::Qwertz, 0x28) => "Enter ↵",
        (KeyboardLayout::Ansi, 0x28) => "Enter",
        (_, 0xE3) | (_, 0xE7) => "WIN",
        (_, 0xE2) => "ALT",
        (_, 0x65) => "MENU",
        (_, code) => key_name(code).unwrap_or("KEY"),
    }
}

/// Additive presentation state for Keyboard Studio v1.0 parity controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardParityState {
    /// Active LIGHTSYNC effect choice (9 modes).
    pub effect: ExtendedLightingEffectChoice,
    /// Primary lighting color (displayed strictly via human color names).
    pub color: RgbColor,
    /// Secondary star sparkle color used by `Starlight`.
    pub star_color: RgbColor,
    /// Direction used by `Wave`.
    pub wave_direction: WaveDirection,
    /// Animation speed period in milliseconds (`100..=60000`).
    pub speed_ms: u16,
    /// Brightness percentage (`0..=100`).
    pub brightness: u8,
    /// Selected lighting zone target.
    pub zone: LightingZoneTarget,
    /// Selected inactivity dim timeout.
    pub inactivity_dim: InactivityDimTimeout,
    /// Active physical keycap legend layout (synced across Lighting and Keys tabs).
    pub layout: KeyboardLayout,
    /// Active click interaction mode on the TKL schematic.
    pub interaction_mode: KeyboardInteractionMode,
    /// Whether this keyboard advertises M1/M2/M3 macro banks.
    pub supports_m_keys: bool,
    /// Active macro bank when `supports_m_keys` is `true`.
    pub m_bank: KeyboardMBank,
    /// Current custom Game Mode blocked-key set.
    pub game_mode: GameModeConfig,
}

impl Default for KeyboardParityState {
    fn default() -> Self {
        Self {
            effect: ExtendedLightingEffectChoice::Wave,
            color: RgbColor::new(127, 212, 255),
            star_color: RgbColor::new(255, 255, 255),
            wave_direction: WaveDirection::LeftToRight,
            speed_ms: 2_000,
            brightness: 75,
            zone: LightingZoneTarget::AllKeys,
            inactivity_dim: InactivityDimTimeout::Min5,
            layout: KeyboardLayout::Ansi,
            interaction_mode: KeyboardInteractionMode::RemapKeys,
            supports_m_keys: false,
            m_bank: KeyboardMBank::M1,
            game_mode: GameModeConfig::off(),
        }
    }
}

impl KeyboardParityState {
    /// Human-readable primary color label (never outputs `#RRGGBB`).
    #[must_use]
    pub fn color_label(&self) -> String {
        format!("Color: {}", human_color_name(self.color))
    }

    /// Human-readable Starlight secondary color label (never outputs `#RRGGBB`).
    #[must_use]
    pub fn star_color_label(&self) -> String {
        format!("Star: {}", human_color_name(self.star_color))
    }

    /// Builds the validated domain [`ExtendedLightingEffect`] for the current state.
    #[must_use]
    pub const fn domain_effect(&self) -> ExtendedLightingEffect {
        self.effect.to_domain(
            self.color,
            self.star_color,
            self.wave_direction,
            self.speed_ms,
        )
    }

    /// Live LIGHTSYNC preview badge text (for example `"Wave · 75%"` or `"Audio Visualizer · 75% · RAM-only"`).
    #[must_use]
    pub fn preview_badge_label(&self) -> String {
        if self.effect == ExtendedLightingEffectChoice::Off {
            return "Off".to_string();
        }
        if self.effect.is_ram_only() {
            format!("{} · {}% · RAM-only", self.effect.label(), self.brightness)
        } else {
            format!("{} · {}%", self.effect.label(), self.brightness)
        }
    }

    /// Subtitle displayed beneath the LIGHTSYNC Effect row.
    #[must_use]
    pub fn effect_subtitle(&self) -> String {
        if self.effect.is_ram_only() {
            "Dynamic RAM-only host effect · 0 onboard flash writes".to_string()
        } else {
            format!("Active zone: {}", self.zone.label())
        }
    }

    /// Sets animation speed period clamped to `100..=60000` milliseconds.
    pub fn set_speed_ms(&mut self, speed_ms: u16) {
        self.speed_ms = speed_ms.clamp(
            ExtendedLightingEffect::MIN_PERIOD_MS,
            ExtendedLightingEffect::MAX_PERIOD_MS,
        );
    }

    /// Sets lighting brightness clamped to `0..=100`.
    pub fn set_brightness(&mut self, brightness: u8) {
        self.brightness = brightness.min(100);
    }

    /// Switches the active macro bank when advertised by the keyboard.
    pub fn set_m_bank(&mut self, bank: KeyboardMBank) -> Result<(), DomainError> {
        if !self.supports_m_keys {
            return Err(DomainError::UnsupportedFeature("M-key banks".to_string()));
        }
        self.m_bank = bank;
        Ok(())
    }

    /// Toggles a single USB HID usage inside the custom Game Mode blocklist.
    pub fn toggle_game_mode_key(&mut self, usage: u8) -> Result<bool, DomainError> {
        if usage == 0x00 || usage == 0xFF {
            return Err(DomainError::Validation(format!(
                "invalid Game Mode key usage {usage}"
            )));
        }
        let mut usages = self.game_mode.disabled_usages().to_vec();
        let mut mask = self.game_mode.disabled_mask();
        let bit = game_mode_mask_bit(usage);
        let usage_pos = usages.iter().position(|&u| u == usage);
        let in_mask = bit.is_some_and(|b| (mask & b) != 0 && should_clear_mask_bit(b, &usages));
        let now_blocked = if usage_pos.is_some() || in_mask {
            if let Some(pos) = usage_pos {
                usages.remove(pos);
            }
            if let Some(b) = bit {
                if should_clear_mask_bit(b, &usages) {
                    mask &= !b;
                }
            }
            false
        } else {
            usages.push(usage);
            if let Some(b) = bit {
                mask |= b;
            }
            true
        };
        self.game_mode = GameModeConfig::new(mask, usages)?;
        Ok(now_blocked)
    }

    /// Removes a specific blocked key usage from the Game Mode blocklist.
    pub fn remove_game_mode_key(&mut self, usage: u8) -> Result<(), DomainError> {
        let mut usages = self.game_mode.disabled_usages().to_vec();
        usages.retain(|&u| u != usage);
        let mut mask = self.game_mode.disabled_mask();
        if let Some(b) = game_mode_mask_bit(usage) {
            if should_clear_mask_bit(b, &usages) {
                mask &= !b;
            }
        }
        self.game_mode = GameModeConfig::new(mask, usages)?;
        Ok(())
    }

    /// Clears every blocked Game Mode key (`Enable All`).
    pub fn enable_all_game_mode_keys(&mut self) {
        self.game_mode = GameModeConfig::off();
    }

    /// Ordered removable chips for the Custom Game Mode Blocklist summary card.
    #[must_use]
    pub fn game_mode_chips(&self) -> Vec<GameModeChip> {
        let mut chips = Vec::new();
        let mut seen = [false; 256];
        for &usage in self.game_mode.disabled_usages() {
            if !seen[usize::from(usage)] {
                seen[usize::from(usage)] = true;
                chips.push(GameModeChip {
                    usage,
                    label: key_legend_for_layout(self.layout, usage).to_string(),
                });
            }
        }
        let mask = self.game_mode.disabled_mask();
        for (bit, usage) in [
            (GAME_MODE_WINDOWS, 0xE3),
            (GAME_MODE_CAPS_LOCK, 0x39),
            (GAME_MODE_NUM_LOCK, 0x53),
            (GAME_MODE_SCROLL_LOCK, 0x47),
            (GAME_MODE_INSERT, 0x49),
        ] {
            let already_seen = if bit == GAME_MODE_WINDOWS {
                seen[0xE3] || seen[0xE7]
            } else {
                seen[usize::from(usage)]
            };
            if (mask & bit) != 0 && !already_seen {
                seen[usize::from(usage)] = true;
                chips.push(GameModeChip {
                    usage,
                    label: key_legend_for_layout(self.layout, usage).to_string(),
                });
            }
        }
        chips
    }

    /// Number of blocked keys shown in the blocklist summary and picker cue line.
    #[must_use]
    pub fn blocked_key_count(&self) -> usize {
        self.game_mode_chips().len()
    }

    /// Factual mode cue line shown directly below the TKL schematic controls.
    #[must_use]
    pub fn mode_cue_line(&self, selected_key: &str) -> String {
        match self.interaction_mode {
            KeyboardInteractionMode::RemapKeys if self.supports_m_keys => format!(
                "Bank {} · Selected key: {selected_key} · Amber strikethrough keys are blocked in Game Mode",
                self.m_bank.label()
            ),
            KeyboardInteractionMode::RemapKeys => format!(
                "Selected key: {selected_key} · Amber strikethrough keys are blocked in Game Mode"
            ),
            KeyboardInteractionMode::CustomGameModePicker => {
                let count = self.blocked_key_count();
                let noun = if count == 1 { "key" } else { "keys" };
                format!(
                    "Game Mode Picker active · Click any key on the keyboard to block or unblock it ({count} {noun} blocked)"
                )
            }
        }
    }
}

const fn game_mode_mask_bit(usage: u8) -> Option<u8> {
    match usage {
        0x39 => Some(GAME_MODE_CAPS_LOCK),
        0x53 => Some(GAME_MODE_NUM_LOCK),
        0x47 => Some(GAME_MODE_SCROLL_LOCK),
        0x49 => Some(GAME_MODE_INSERT),
        0xE3 | 0xE7 => Some(GAME_MODE_WINDOWS),
        _ => None,
    }
}

fn should_clear_mask_bit(bit: u8, usages: &[u8]) -> bool {
    if bit == GAME_MODE_WINDOWS {
        !usages.iter().any(|&u| u == 0xE3 || u == 0xE7)
    } else {
        true
    }
}
