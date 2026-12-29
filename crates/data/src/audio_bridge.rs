//! Open-source audio DSP bridge exporter (Equalizer APO, PipeWire, CoreAudio AU).

use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use domain::{AcousticDspPreset, DomainError, STANDARD_EQ_FREQUENCIES_HZ};

use crate::path_safety::write_file_atomic;
use crate::{serialize_json, JsonValue};

/// Supported OS audio DSP bridge output formats (zero kernel drivers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioBridgeTarget {
    /// Windows Equalizer APO configuration (`libreghub_dsp.txt`).
    EqualizerApo,
    /// Linux PipeWire filter-chain configuration (`filter-chain.conf`).
    PipeWire,
    /// macOS CoreAudio AudioUnit preset JSON (`libreghub_au_preset.json`).
    CoreAudioAu,
}

impl AudioBridgeTarget {
    /// Canonical filename exported inside a target directory.
    #[must_use]
    pub const fn default_filename(self) -> &'static str {
        match self {
            Self::EqualizerApo => "libreghub_dsp.txt",
            Self::PipeWire => "filter-chain.conf",
            Self::CoreAudioAu => "libreghub_au_preset.json",
        }
    }
}

/// Generates and atomically exports validated OS audio DSP configurations.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioBridgeExporter;

impl AudioBridgeExporter {
    /// Renders an Equalizer APO config (`Preamp`, optional `HP` filter, and 10-band `GraphicEQ`).
    pub fn render_equalizer_apo(preset: &AcousticDspPreset) -> Result<String, DomainError> {
        preset.validate()?;
        let safe_name = sanitize_comment_label(&preset.name);
        let mut out = String::new();
        let _ = writeln!(out, "# LibreGHub Acoustic DSP Preset: {safe_name}");
        let _ = writeln!(out, "Preamp: {} dB", preset.mic_gain_db);
        if preset.high_pass_hz > 0 {
            let _ = writeln!(out, "Filter 1: ON HP Fc {} Hz Q 0.707", preset.high_pass_hz);
        }
        let bands: Vec<String> = STANDARD_EQ_FREQUENCIES_HZ
            .iter()
            .zip(preset.eq_bands_db.iter())
            .map(|(freq, gain)| format!("{freq} {gain}"))
            .collect();
        let _ = writeln!(out, "GraphicEQ: {}", bands.join("; "));
        Ok(out)
    }

    /// Renders a PipeWire `libpipewire-module-filter-chain` configuration snippet.
    pub fn render_pipewire_filter_chain(preset: &AcousticDspPreset) -> Result<String, DomainError> {
        preset.validate()?;
        let safe_name = sanitize_pipewire_identifier(&preset.name);
        let mut out = String::new();
        let _ = writeln!(out, "# LibreGHub Acoustic DSP Preset: {safe_name}");
        let _ = writeln!(out, "context.modules = [");
        let _ = writeln!(out, "  {{ name = libpipewire-module-filter-chain");
        let _ = writeln!(out, "    args = {{");
        let _ = writeln!(out, "      node.description = \"LibreGHub {safe_name}\"");
        let _ = writeln!(out, "      media.name = \"LibreGHub {safe_name}\"");
        let _ = writeln!(out, "      filter.graph = {{");
        let _ = writeln!(out, "        nodes = [");
        let _ = writeln!(
            out,
            "          {{ type = builtin name = preamp label = bq_highshelf control = {{ Freq = 0.0 Q = 1.0 Gain = {}.0 }} }}",
            preset.mic_gain_db
        );
        let mut prev_node = "preamp".to_string();
        let mut links: Vec<(String, String)> = Vec::new();
        if preset.high_pass_hz > 0 {
            let _ = writeln!(
                out,
                "          {{ type = builtin name = hp label = bq_highpass control = {{ Freq = {}.0 Q = 0.707 }} }}",
                preset.high_pass_hz
            );
            links.push((prev_node, "hp".into()));
            prev_node = "hp".into();
        }
        for (idx, (&freq, &gain)) in STANDARD_EQ_FREQUENCIES_HZ
            .iter()
            .zip(preset.eq_bands_db.iter())
            .enumerate()
        {
            let node_name = format!("eq_band_{idx}");
            let _ = writeln!(
                out,
                "          {{ type = builtin name = {node_name} label = bq_peaking control = {{ Freq = {freq}.0 Q = 1.41 Gain = {gain}.0 }} }}"
            );
            links.push((prev_node, node_name.clone()));
            prev_node = node_name;
        }
        let _ = writeln!(out, "        ]");
        let _ = writeln!(out, "        links = [");
        for (from, to) in links {
            let _ = writeln!(
                out,
                "          {{ output = \"{from}:Out\" input = \"{to}:In\" }}"
            );
        }
        let _ = writeln!(out, "        ]");
        let _ = writeln!(out, "      }}");
        let _ = writeln!(out, "    }}");
        let _ = writeln!(out, "  }}");
        let _ = writeln!(out, "]");
        Ok(out)
    }

    /// Renders a macOS CoreAudio AudioUnit-compatible JSON preset payload.
    pub fn render_coreaudio_au_json(preset: &AcousticDspPreset) -> Result<String, DomainError> {
        preset.validate()?;
        let bands: Vec<JsonValue> = STANDARD_EQ_FREQUENCIES_HZ
            .iter()
            .zip(preset.eq_bands_db.iter())
            .map(|(&freq, &gain)| {
                JsonValue::Object(vec![
                    ("frequency_hz".into(), JsonValue::Int(i64::from(freq))),
                    ("gain_db".into(), JsonValue::Int(i64::from(gain))),
                ])
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("schema_version".into(), JsonValue::Int(1)),
            (
                "format".into(),
                JsonValue::String("libreghub-coreaudio-au".into()),
            ),
            ("name".into(), JsonValue::String(preset.name.clone())),
            (
                "mic_gain_db".into(),
                JsonValue::Int(i64::from(preset.mic_gain_db)),
            ),
            (
                "high_pass_hz".into(),
                JsonValue::Int(i64::from(preset.high_pass_hz)),
            ),
            (
                "noise_gate_db".into(),
                JsonValue::Int(i64::from(preset.noise_gate_db)),
            ),
            (
                "compressor_ratio".into(),
                JsonValue::Int(i64::from(preset.compressor_ratio)),
            ),
            (
                "de_esser_level".into(),
                JsonValue::Int(i64::from(preset.de_esser_level)),
            ),
            ("bands".into(), JsonValue::Array(bands)),
        ]);
        Ok(serialize_json(&root))
    }

    /// Renders the requested bridge target into UTF-8 text.
    pub fn render(
        preset: &AcousticDspPreset,
        target: AudioBridgeTarget,
    ) -> Result<String, DomainError> {
        match target {
            AudioBridgeTarget::EqualizerApo => Self::render_equalizer_apo(preset),
            AudioBridgeTarget::PipeWire => Self::render_pipewire_filter_chain(preset),
            AudioBridgeTarget::CoreAudioAu => Self::render_coreaudio_au_json(preset),
        }
    }

    /// Atomically writes an Equalizer APO config to `path`.
    pub fn export_equalizer_apo(
        preset: &AcousticDspPreset,
        path: &Path,
    ) -> Result<(), DomainError> {
        let rendered = Self::render_equalizer_apo(preset)?;
        write_validated_atomic(path, rendered.as_bytes())
    }

    /// Atomically writes a PipeWire `filter-chain.conf` to `path`.
    pub fn export_pipewire_filter_chain(
        preset: &AcousticDspPreset,
        path: &Path,
    ) -> Result<(), DomainError> {
        let rendered = Self::render_pipewire_filter_chain(preset)?;
        write_validated_atomic(path, rendered.as_bytes())
    }

    /// Atomically writes a macOS CoreAudio AU preset JSON to `path`.
    pub fn export_coreaudio_au_json(
        preset: &AcousticDspPreset,
        path: &Path,
    ) -> Result<(), DomainError> {
        let rendered = Self::render_coreaudio_au_json(preset)?;
        write_validated_atomic(path, rendered.as_bytes())
    }

    /// Exports the target's default filename atomically inside `dir` and returns the written path.
    pub fn export_to_dir(
        preset: &AcousticDspPreset,
        dir: &Path,
        target: AudioBridgeTarget,
    ) -> Result<PathBuf, DomainError> {
        validate_safe_path(dir)?;
        let out_path = dir.join(target.default_filename());
        let rendered = Self::render(preset, target)?;
        write_validated_atomic(&out_path, rendered.as_bytes())?;
        Ok(out_path)
    }
}

fn write_validated_atomic(path: &Path, bytes: &[u8]) -> Result<(), DomainError> {
    validate_safe_path(path)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|err| {
                DomainError::Storage(format!("create audio bridge dir failed: {err}"))
            })?;
        }
    }
    write_file_atomic(path, bytes, DomainError::Storage)
}

fn validate_safe_path(path: &Path) -> Result<(), DomainError> {
    if path.as_os_str().is_empty() {
        return Err(DomainError::Validation(
            "audio bridge path must not be empty".into(),
        ));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(DomainError::Validation(
            "audio bridge path must not contain parent traversal ('..')".into(),
        ));
    }
    Ok(())
}

fn sanitize_comment_label(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_pipewire_identifier(name: &str) -> String {
    let cleaned = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() {
        "Preset".to_string()
    } else {
        cleaned
    }
}
