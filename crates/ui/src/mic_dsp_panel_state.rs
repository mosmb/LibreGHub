//! Collapsible Headset Studio `Mic & Voice DSP` panel and Open Audio Bridge state.

use domain::AcousticDspPreset;

/// Five built-in Mic & Voice DSP presets exposed in Nocturne v1.0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MicDspPreset {
    /// Warm broadcast voice preset.
    #[default]
    Broadcaster,
    /// Balanced studio warmth preset.
    StudioWarm,
    /// Tight band-limited radio voice preset.
    Radio,
    /// Competitive FPS footstep cue preset.
    FpsFootsteps,
    /// Neutral flat bypass preset.
    Flat,
}

impl MicDspPreset {
    /// All 5 built-in presets in display order.
    pub const ALL: [Self; 5] = [
        Self::Broadcaster,
        Self::StudioWarm,
        Self::Radio,
        Self::FpsFootsteps,
        Self::Flat,
    ];

    /// Human-readable pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Broadcaster => "Broadcaster",
            Self::StudioWarm => "Studio Warm",
            Self::Radio => "Radio",
            Self::FpsFootsteps => "FPS Footsteps",
            Self::Flat => "Flat",
        }
    }

    /// Converts into the validated domain [`AcousticDspPreset`].
    #[must_use]
    pub fn to_acoustic_preset(self) -> AcousticDspPreset {
        match self {
            Self::Broadcaster => AcousticDspPreset::broadcaster(),
            Self::StudioWarm => AcousticDspPreset::studio_warm(),
            Self::Radio => AcousticDspPreset::radio(),
            Self::FpsFootsteps => AcousticDspPreset::fps_footsteps(),
            Self::Flat => AcousticDspPreset::flat(),
        }
    }
}

/// Supported local Open Audio Bridge export formats (`0` kernel audio drivers).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AudioBridgeTarget {
    /// Equalizer APO configuration file for Windows.
    #[default]
    EqualizerApo,
    /// PipeWire filter-chain configuration for Linux.
    PipeWire,
    /// CoreAudio AudioUnit JSON configuration for macOS.
    CoreAudio,
}

impl AudioBridgeTarget {
    /// All supported export targets in display order.
    pub const ALL: [Self; 3] = [Self::EqualizerApo, Self::PipeWire, Self::CoreAudio];

    /// Human-readable selector label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::EqualizerApo => "Equalizer APO (Windows)",
            Self::PipeWire => "PipeWire (Linux)",
            Self::CoreAudio => "CoreAudio (macOS)",
        }
    }

    /// Primary button label for exporting to this target.
    #[must_use]
    pub const fn export_cta_label(self) -> &'static str {
        match self {
            Self::EqualizerApo => "Export to Equalizer APO",
            Self::PipeWire => "Export to PipeWire",
            Self::CoreAudio => "Export to CoreAudio",
        }
    }

    /// Default local filename written by the bridge exporter.
    #[must_use]
    pub const fn default_filename(self) -> &'static str {
        match self {
            Self::EqualizerApo => "libreghub_dsp.txt",
            Self::PipeWire => "filter-chain.conf",
            Self::CoreAudio => "libreghub_au.json",
        }
    }

    /// Default export target matching the host operating system.
    #[must_use]
    pub const fn current_platform_default() -> Self {
        if cfg!(target_os = "macos") {
            Self::CoreAudio
        } else if cfg!(target_os = "linux") {
            Self::PipeWire
        } else {
            Self::EqualizerApo
        }
    }
}

/// Pure presentation state for the collapsible Headset `Mic & Voice DSP` card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicDspPanelState {
    /// Whether the panel is expanded (collapsed by default per Nocturne v1.0).
    pub expanded: bool,
    /// Active built-in preset if sliders still match it verbatim.
    pub selected_preset: Option<MicDspPreset>,
    /// Current validated DSP slider values.
    pub preset: AcousticDspPreset,
    /// Selected Open Audio Bridge export target.
    pub bridge_target: AudioBridgeTarget,
    /// Filename of the last successful local export, if any.
    pub exported_filename: Option<String>,
}

impl Default for MicDspPanelState {
    fn default() -> Self {
        let initial = MicDspPreset::Broadcaster;
        Self {
            expanded: false,
            selected_preset: Some(initial),
            preset: initial.to_acoustic_preset(),
            bridge_target: AudioBridgeTarget::current_platform_default(),
            exported_filename: None,
        }
    }
}

impl MicDspPanelState {
    /// Toggles card expansion.
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Applies one of the 5 built-in presets to all 5 sliders.
    pub fn select_preset(&mut self, preset: MicDspPreset) {
        self.selected_preset = Some(preset);
        self.preset = preset.to_acoustic_preset();
        self.exported_filename = None;
    }

    /// Sets Microphone Gain clamped to `-12..=+12 dB`.
    pub fn set_mic_gain_db(&mut self, db: i8) {
        self.preset.mic_gain_db = db.clamp(
            AcousticDspPreset::MIN_MIC_GAIN_DB,
            AcousticDspPreset::MAX_MIC_GAIN_DB,
        );
        self.sync_matching_preset();
    }

    /// Sets High-Pass Filter cutoff clamped to `0..=250 Hz`.
    pub fn set_high_pass_hz(&mut self, hz: u16) {
        self.preset.high_pass_hz = hz.min(AcousticDspPreset::MAX_HIGH_PASS_HZ);
        self.sync_matching_preset();
    }

    /// Sets Noise Gate threshold clamped to `-80..=0 dB`.
    pub fn set_noise_gate_db(&mut self, db: i8) {
        self.preset.noise_gate_db = db.clamp(
            AcousticDspPreset::MIN_NOISE_GATE_DB,
            AcousticDspPreset::MAX_NOISE_GATE_DB,
        );
        self.sync_matching_preset();
    }

    /// Sets Compressor Ratio clamped to `1..=10` (`1:1` to `10:1`).
    pub fn set_compressor_ratio(&mut self, ratio: u8) {
        self.preset.compressor_ratio = ratio.clamp(
            AcousticDspPreset::MIN_COMPRESSOR_RATIO,
            AcousticDspPreset::MAX_COMPRESSOR_RATIO,
        );
        self.sync_matching_preset();
    }

    /// Sets De-Esser level clamped to `0..=100%`.
    pub fn set_de_esser_level(&mut self, pct: u8) {
        self.preset.de_esser_level = pct.min(AcousticDspPreset::MAX_DE_ESSER_LEVEL);
        self.sync_matching_preset();
    }

    /// Switches the Open Audio Bridge export format target and resets stale export state.
    pub fn set_bridge_target(&mut self, target: AudioBridgeTarget) {
        if self.bridge_target != target {
            self.bridge_target = target;
            self.exported_filename = None;
        }
    }

    /// Records a successful local audio bridge config write.
    pub fn mark_exported(&mut self, filename: impl Into<String>) {
        self.exported_filename = Some(filename.into());
    }

    /// Signed tabular readout for Mic Gain (`"+4 dB"`, `"-2 dB"`, `"0 dB"`).
    #[must_use]
    pub fn mic_gain_label(&self) -> String {
        if self.preset.mic_gain_db > 0 {
            format!("+{} dB", self.preset.mic_gain_db)
        } else {
            format!("{} dB", self.preset.mic_gain_db)
        }
    }

    /// Tabular readout for High-Pass Filter (`"80 Hz"`).
    #[must_use]
    pub fn high_pass_label(&self) -> String {
        format!("{} Hz", self.preset.high_pass_hz)
    }

    /// Tabular readout for Noise Gate (`"-42 dB"`).
    #[must_use]
    pub fn noise_gate_label(&self) -> String {
        format!("{} dB", self.preset.noise_gate_db)
    }

    /// Tabular readout for Compressor Ratio (`"4:1"`).
    #[must_use]
    pub fn compressor_label(&self) -> String {
        format!("{}:1", self.preset.compressor_ratio)
    }

    /// Tabular readout for De-Esser (`"35%"`).
    #[must_use]
    pub fn de_esser_label(&self) -> String {
        format!("{}%", self.preset.de_esser_level)
    }

    /// Factual collapsed summary string shown when the card is folded.
    #[must_use]
    pub fn collapsed_summary(&self) -> String {
        let preset_name = self.selected_preset.map_or("Custom", MicDspPreset::label);
        let bridge_state = if self.exported_filename.is_some() {
            "Local Bridge Exported"
        } else {
            "Local Bridge Ready"
        };
        format!(
            "Preset: {preset_name} · Gain {} · Gate {} · {bridge_state}",
            self.mic_gain_label(),
            self.noise_gate_label()
        )
    }

    /// Factual status badge shown beside the Open Audio Bridge export button.
    #[must_use]
    pub fn export_status_label(&self) -> String {
        match &self.exported_filename {
            Some(name) => format!("Exported · {name}"),
            None => "Local file · 0 kernel drivers".to_string(),
        }
    }

    fn sync_matching_preset(&mut self) {
        self.exported_filename = None;
        self.selected_preset = MicDspPreset::ALL.into_iter().find(|candidate| {
            let ref_preset = candidate.to_acoustic_preset();
            ref_preset.mic_gain_db == self.preset.mic_gain_db
                && ref_preset.high_pass_hz == self.preset.high_pass_hz
                && ref_preset.noise_gate_db == self.preset.noise_gate_db
                && ref_preset.compressor_ratio == self.preset.compressor_ratio
                && ref_preset.de_esser_level == self.preset.de_esser_level
        });
        if let Some(matched) = self.selected_preset {
            self.preset.name = matched.to_acoustic_preset().name;
        } else {
            self.preset.name = "Custom".to_string();
        }
    }
}
