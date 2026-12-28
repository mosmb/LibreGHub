//! Compact presentation view model for the Windows System Tray popover.

use core_designsystem::{ColorToken, DesignTheme};
use domain::{ConnectionMode, DeviceKind, HeadsetEqPreset, LightingEffect};

use crate::{AppViewState, ControlPanelState, DeviceSummaryView};

/// Compact per-device row rendered inside the Windows System Tray flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayDeviceRow {
    /// Stable device ID.
    pub device_id: String,
    /// Compact display name without redundant `Logitech ` prefix.
    pub short_name: String,
    /// Active onboard profile name if available.
    pub active_slot_name: Option<String>,
    /// Hardware category.
    pub kind: DeviceKind,
    /// Active transport mode.
    pub connection_mode: ConnectionMode,
    /// Formatted battery readout if reported (stays live even when read-only).
    pub battery_label: Option<String>,
    /// Raw battery percentage if reported.
    pub battery_percentage: Option<u8>,
    /// Threshold-colored battery indicator token.
    pub battery_color: Option<ColorToken>,
    /// Right-aligned row metric label.
    pub status_label: String,
    /// Indicator color token for the row metric.
    pub status_color: ColorToken,
    /// Compact DPI stage chips `(stage_index, x_dpi)` for mice.
    pub dpi_stages: Vec<(u8, u16)>,
    /// Active DPI stage index for mice.
    pub active_dpi_stage: Option<u8>,
    /// Compact onboard slot pills `(slot_index, label)`.
    pub slot_labels: Vec<(u8, String)>,
    /// Active onboard slot index.
    pub active_slot: Option<u8>,
    /// Whether keyboard RGB is currently enabled (`Some` when lighting zones exist).
    pub rgb_enabled: Option<bool>,
    /// Primary keyboard RGB brightness (`0..=100`) when lighting zones exist.
    pub rgb_brightness: Option<u8>,
    /// Human lighting state label (`"Lights On · 75%"` or `"Lights Off"`) for keyboards.
    pub lights_label: Option<String>,
    /// One-click tray RGB toggle button label (`RGB Off` / `RGB On`).
    pub rgb_toggle_label: Option<&'static str>,
    /// Headset sidetone percentage if reported.
    pub sidetone_percent: Option<u8>,
    /// Short active hardware EQ pill label (for example `"FPS EQ"`) for headsets with EQ.
    pub headset_eq_preset: Option<String>,
    /// Whether this device is in read-only safety lock.
    pub is_read_only: bool,
    /// Whether quick-switch controls on this row are enabled (`!is_read_only`).
    pub controls_enabled: bool,
}

impl TrayDeviceRow {
    /// Maps a device summary and optional live control panel into a compact tray row.
    #[must_use]
    pub fn from_summary(
        summary: &DeviceSummaryView,
        panel: Option<&ControlPanelState>,
        theme: &DesignTheme,
    ) -> Self {
        let short_name = summary
            .name
            .strip_prefix("Logitech ")
            .unwrap_or(&summary.name)
            .to_string();
        let active_slot_name = panel
            .and_then(ControlPanelState::active_profile)
            .map(|profile| profile.name.clone());

        let (dpi_stages, active_dpi_stage) = match panel.and_then(|p| p.dpi.as_ref()) {
            Some(dpi) => (
                dpi.stages
                    .iter()
                    .map(|stage| (stage.index, stage.x))
                    .collect(),
                Some(dpi.active_stage),
            ),
            None => (Vec::new(), None),
        };

        let (slot_labels, active_slot) = match panel {
            Some(p) if !p.slots.is_empty() => (
                p.slots
                    .iter()
                    .map(|slot| (slot.slot, format!("Slot {}", slot.slot + 1)))
                    .collect(),
                Some(p.active_slot),
            ),
            _ => (Vec::new(), None),
        };

        let (rgb_enabled, rgb_brightness, lights_label, rgb_toggle_label) = match panel {
            Some(p) if !p.lighting.is_empty() => {
                let enabled = p
                    .lighting
                    .iter()
                    .any(|zone| !matches!(zone.effect, LightingEffect::Off) && zone.brightness > 0);
                let brightness = p
                    .lighting
                    .iter()
                    .filter(|zone| !matches!(zone.effect, LightingEffect::Off))
                    .map(|zone| zone.brightness)
                    .max()
                    .or_else(|| p.lighting.first().map(|zone| zone.brightness));
                let lights = if enabled {
                    format!("Lights On · {}%", brightness.unwrap_or(0))
                } else {
                    "Lights Off".to_string()
                };
                let label = if enabled { "RGB Off" } else { "RGB On" };
                (Some(enabled), brightness, Some(lights), Some(label))
            }
            _ => (None, None, None, None),
        };

        let is_read_only = summary.is_read_only || panel.is_some_and(|p| p.is_read_only);
        let sidetone_percent = panel
            .and_then(|p| p.sidetone)
            .map(|level| level.as_percent());
        let headset_eq_preset = match panel {
            Some(p) if summary.kind == DeviceKind::Headset && p.supports_headset_eq => {
                match p.headset_eq_preset {
                    Some(HeadsetEqPreset::Flat) => Some("Flat EQ".to_string()),
                    Some(HeadsetEqPreset::BassBoost) => Some("Bass EQ".to_string()),
                    Some(HeadsetEqPreset::FpsFootsteps) => Some("FPS EQ".to_string()),
                    Some(HeadsetEqPreset::VoiceClarity) => Some("Voice EQ".to_string()),
                    None if p.headset_eq.is_some() => Some("Custom EQ".to_string()),
                    None => None,
                }
            }
            _ => None,
        };

        let (status_label, status_color) = if is_read_only {
            ("Read-only".to_string(), theme.colors.read_only)
        } else if let Some(battery_label) = &summary.battery_label {
            (
                battery_label.clone(),
                summary.battery_color.unwrap_or(theme.colors.success),
            )
        } else if let Some(percent) = sidetone_percent {
            (format!("Sidetone {percent}%"), theme.colors.success)
        } else {
            (summary.metric_label.clone(), summary.status_color)
        };

        Self {
            device_id: summary.id.clone(),
            short_name,
            active_slot_name,
            kind: summary.kind,
            connection_mode: summary.connection_mode,
            battery_label: summary.battery_label.clone(),
            battery_percentage: summary.battery_percentage,
            battery_color: summary.battery_color,
            status_label,
            status_color,
            dpi_stages,
            active_dpi_stage,
            slot_labels,
            active_slot,
            rgb_enabled,
            rgb_brightness,
            lights_label,
            rgb_toggle_label,
            sidetone_percent,
            headset_eq_preset,
            is_read_only,
            controls_enabled: !is_read_only,
        }
    }
}

/// Complete view model for the compact Windows System Tray popover (`352 px` wide).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayPopoverView {
    /// Header title (`LibreGHub`).
    pub title: &'static str,
    /// Header status pill label (`"<N> Ready"` or `"Read-Only"`).
    pub status_label: String,
    /// Header status pill color token.
    pub status_color: ColorToken,
    /// True when any connected device is in read-only safety lock.
    pub has_read_only_device: bool,
    /// Translucent tray flyout surface background color.
    pub background_color: ColorToken,
    /// Ordered quick-control device rows.
    pub rows: Vec<TrayDeviceRow>,
    /// Primary footer action label.
    pub open_label: &'static str,
    /// Secondary footer action label.
    pub import_label: &'static str,
    /// Exit footer action label.
    pub quit_label: &'static str,
}

impl TrayPopoverView {
    /// Builds a tray popover view from [`AppViewState`], enriching the currently selected device.
    #[must_use]
    pub fn from_app_state(state: &AppViewState, process_memory_mb: Option<f32>) -> Self {
        let single_panel = state
            .selected_device_id
            .as_deref()
            .map(|id| (id, &state.active_panel));
        match single_panel {
            Some(entry) => Self::from_app_state_with_panels(state, &[entry], process_memory_mb),
            None => Self::from_app_state_with_panels(state, &[], process_memory_mb),
        }
    }

    /// Builds a tray popover view using per-device control panels for every connected device.
    #[must_use]
    pub fn from_app_state_with_panels(
        state: &AppViewState,
        panels: &[(&str, &ControlPanelState)],
        _process_memory_mb: Option<f32>,
    ) -> Self {
        let theme = &state.theme;
        let rows: Vec<TrayDeviceRow> = state
            .devices
            .iter()
            .map(|summary| {
                let panel = panels
                    .iter()
                    .find(|(id, _)| *id == summary.id.as_str())
                    .map(|(_, panel)| *panel);
                TrayDeviceRow::from_summary(summary, panel, theme)
            })
            .collect();

        let has_read_only_device = rows.iter().any(|row| row.is_read_only);
        let (status_label, status_color) = if has_read_only_device {
            ("Read-Only".to_string(), theme.colors.read_only)
        } else {
            (format!("{} Ready", rows.len()), theme.colors.success)
        };

        Self {
            title: "LibreGHub",
            status_label,
            status_color,
            has_read_only_device,
            background_color: theme.colors.tray_surface(),
            rows,
            open_label: "Open LibreGHub",
            import_label: "Import",
            quit_label: "Quit",
        }
    }
}
