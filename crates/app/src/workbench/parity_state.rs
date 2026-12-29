//! Per-device Nocturne v1.0 parity state aggregating tested `crates/ui` view models.

use domain::{
    AssignmentAction, AssignmentBinding, DeviceKind, DpiConfig, DpiStage, GameModeConfig,
    LiftOffDistance, MacroPlaybackMode, MacroStep, SmartShiftConfig, SmartShiftMode, SoftwareMacro,
    SoftwareProfile,
};
use ui::{
    AdvancedSensorState, AssignmentLayer, DpiStageEditorState, KeyboardParityState,
    MacroBuilderState, MicDspPanelState, StudioProfileBarState,
};

/// Cohesive v1.0 parity presentation and software-profile state owned by one `ManagedDevice`.
#[derive(Debug, Clone)]
pub struct DeviceParityState {
    /// Local unlimited software profiles for this peripheral.
    pub software_profiles: Vec<SoftwareProfile>,
    /// Studio Header `Inline Strip` profile dropdown, mode switch, and backup status state.
    pub profile_bar: StudioProfileBarState,
    /// Multi-stage DPI editor (`1..=5` stages) with Default and DPI Shift markers (mice).
    pub dpi_editor: Option<DpiStageEditorState>,
    /// Collapsible Angle Snapping, SmartShift, and LOD disclosure state (mice).
    pub advanced_sensor: AdvancedSensorState,
    /// Editable assignment layer (`Primary` or `G-Shift`).
    pub assignment_layer: AssignmentLayer,
    /// Per-layer G-Shift bindings keyed by HID++ control ID.
    pub gshift_bindings: Vec<AssignmentBinding>,
    /// Primary layer extended software bindings (for `System` / `G-Shift` actions).
    pub primary_bindings: Vec<AssignmentBinding>,
    /// 4-mode Software Macro builder draft state.
    pub macro_builder: MacroBuilderState,
    /// Extended LIGHTSYNC, layout legends, M-banks, and Game Mode picker state (keyboards).
    pub keyboard: KeyboardParityState,
    /// Collapsible Mic & Voice DSP panel and Open Audio Bridge state (headsets).
    pub mic_dsp: MicDspPanelState,
    /// Monotonic local sequence counter for newly created profiles/macros.
    next_profile_seq: u32,
}

impl DeviceParityState {
    /// Creates default parity state tailored to `kind` and initial hardware telemetry.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn for_device(
        device_id: &str,
        kind: DeviceKind,
        dpi: Option<&DpiConfig>,
        supports_lod: bool,
        lod: Option<LiftOffDistance>,
        is_flash_read_only: bool,
        flash_reason: Option<String>,
        seed_mock_details: bool,
    ) -> Self {
        let mut profiles = if seed_mock_details {
            seed_mock_software_profiles(device_id, kind)
        } else {
            let mut default_profile = SoftwareProfile::new("default", device_id, "Default")
                .unwrap_or_else(|_| {
                    SoftwareProfile::new("default", "device", "Default").expect("valid fallback")
                });
            default_profile.is_persistent_default = true;
            vec![default_profile]
        };

        if let (Some(dpi_cfg), Some(first)) = (dpi, profiles.first_mut()) {
            if first.dpi.is_none() {
                first.dpi = Some(dpi_cfg.clone());
            }
        }

        let active_id = profiles.first().map(|p| p.id.as_str());
        let mut profile_bar = StudioProfileBarState::from_software_profiles(
            &profiles,
            active_id,
            is_flash_read_only,
            flash_reason,
        );
        if seed_mock_details && !is_flash_read_only {
            profile_bar.last_backup_time_label = Some("14:32".to_string());
        }

        let dpi_editor = if kind == DeviceKind::Mouse {
            let base_dpi = profiles
                .first()
                .and_then(|p| p.dpi.clone())
                .or_else(|| dpi.cloned())
                .unwrap_or_else(default_mouse_dpi);
            let shift_stage = if seed_mock_details && !base_dpi.stages.is_empty() {
                Some(0)
            } else {
                None
            };
            let max_dpi = if seed_mock_details { 32_000 } else { 25_600 };
            let mut editor = DpiStageEditorState::new(base_dpi, max_dpi, shift_stage).ok();
            if let (Some(ed), true) = (editor.as_mut(), seed_mock_details) {
                if ed.config.stages.len() > 2 {
                    let _ = ed.select_stage(2);
                    let _ = ed.mark_default_stage(2);
                }
            }
            editor
        } else {
            None
        };

        let advanced_sensor = if kind == DeviceKind::Mouse {
            AdvancedSensorState {
                expanded: false,
                angle_snapping: if seed_mock_details { Some(false) } else { None },
                smart_shift: if seed_mock_details {
                    SmartShiftConfig::new(SmartShiftMode::Ratchet, 35).ok()
                } else {
                    None
                },
                lod: if supports_lod {
                    lod.or(Some(LiftOffDistance::Low))
                } else if seed_mock_details {
                    Some(LiftOffDistance::Low)
                } else {
                    None
                },
            }
        } else {
            AdvancedSensorState::default()
        };

        let mut macro_builder = MacroBuilderState::new("rapid-ping", "Rapid Ping", true);
        if seed_mock_details && kind == DeviceKind::Mouse {
            macro_builder.playback_mode = MacroPlaybackMode::Sequence {
                press: vec![MacroStep::KeyDown(0xE0), MacroStep::KeyDown(0x10)],
                while_held: vec![MacroStep::DelayMs(250), MacroStep::KeyDown(0x10)],
                release: vec![MacroStep::KeyUp(0x10), MacroStep::KeyUp(0xE0)],
            };
        }

        let mut primary_bindings = Vec::new();
        let mut gshift_bindings = Vec::new();
        if seed_mock_details && kind == DeviceKind::Mouse {
            if let Ok(b) = AssignmentBinding::new(0x0056, AssignmentAction::DpiShift) {
                primary_bindings.push(b);
            }
            if let Ok(b) = AssignmentBinding::new(0x0053, AssignmentAction::GShift) {
                primary_bindings.push(b);
            }
            if let Ok(b) = AssignmentBinding::new(0x0056, AssignmentAction::MediaControl(0x00E9)) {
                gshift_bindings.push(b);
            }
            if let Ok(b) =
                AssignmentBinding::new(0x0050, AssignmentAction::MacroRef("rapid-ping".to_string()))
            {
                gshift_bindings.push(b);
            }
        }

        let mut keyboard = KeyboardParityState::default();
        if seed_mock_details && kind == DeviceKind::Keyboard {
            keyboard.supports_m_keys = true;
            keyboard.game_mode = GameModeConfig::new(0, vec![0xE3, 0x65, 0xE2, 0x39])
                .unwrap_or_else(|_| GameModeConfig::off());
        }

        let mut mic_dsp = MicDspPanelState::default();
        if seed_mock_details && kind == DeviceKind::Headset {
            mic_dsp.expanded = true;
        }

        Self {
            software_profiles: profiles,
            profile_bar,
            dpi_editor,
            advanced_sensor,
            assignment_layer: AssignmentLayer::Primary,
            gshift_bindings,
            primary_bindings,
            macro_builder,
            keyboard,
            mic_dsp,
            next_profile_seq: 1,
        }
    }

    /// Generates a unique slug ID for newly created or duplicated software profiles.
    pub fn next_profile_id(&mut self, prefix: &str) -> String {
        loop {
            let seq = self.next_profile_seq;
            self.next_profile_seq = self.next_profile_seq.saturating_add(1);
            let candidate = format!("{prefix}-{seq}");
            if !self.software_profiles.iter().any(|p| p.id == candidate) {
                return candidate;
            }
        }
    }

    /// Returns the active [`SoftwareProfile`], if any.
    #[must_use]
    pub fn active_software_profile(&self) -> Option<&SoftwareProfile> {
        let id = self.profile_bar.active_profile_id.as_deref()?;
        self.software_profiles.iter().find(|p| p.id == id)
    }

    /// Returns mutable access to the active [`SoftwareProfile`].
    pub fn active_software_profile_mut(&mut self) -> Option<&mut SoftwareProfile> {
        let id = self.profile_bar.active_profile_id.clone()?;
        self.software_profiles.iter_mut().find(|p| p.id == id)
    }

    /// Looks up the active assignment action label for `control_id` on the selected layer.
    #[must_use]
    pub fn assignment_label_for(&self, control_id: u16) -> Option<String> {
        let bindings = match self.assignment_layer {
            AssignmentLayer::Primary => &self.primary_bindings,
            AssignmentLayer::GShift => &self.gshift_bindings,
        };
        let binding = bindings.iter().find(|b| b.control_id == control_id)?;
        Some(format_assignment_action(&binding.action))
    }

    /// Looks up the raw [`AssignmentAction`] for `control_id` on the selected layer.
    #[must_use]
    pub fn assignment_for(&self, control_id: u16) -> Option<&AssignmentAction> {
        let bindings = match self.assignment_layer {
            AssignmentLayer::Primary => &self.primary_bindings,
            AssignmentLayer::GShift => &self.gshift_bindings,
        };
        bindings
            .iter()
            .find(|b| b.control_id == control_id)
            .map(|b| &b.action)
    }

    /// Inserts or replaces an extended software binding on the currently active layer.
    pub fn set_layer_binding(&mut self, control_id: u16, action: AssignmentAction) {
        let list = match self.assignment_layer {
            AssignmentLayer::Primary => &mut self.primary_bindings,
            AssignmentLayer::GShift => &mut self.gshift_bindings,
        };
        if let Some(existing) = list.iter_mut().find(|b| b.control_id == control_id) {
            existing.action = action;
        } else if let Ok(binding) = AssignmentBinding::new(control_id, action) {
            list.push(binding);
        }
    }

    /// Returns a human-readable summary of a [`SoftwareMacro`] playback mode.
    #[must_use]
    pub fn saved_macro_names(&self) -> Vec<String> {
        self.active_software_profile()
            .map(|p| p.software_macros.iter().map(|m| m.name.clone()).collect())
            .unwrap_or_default()
    }
}

/// Human-readable label for a software-layer [`AssignmentAction`].
#[must_use]
pub fn format_assignment_action(action: &AssignmentAction) -> String {
    match action {
        AssignmentAction::Default => "Default".to_string(),
        AssignmentAction::Disabled => "Disabled".to_string(),
        AssignmentAction::MouseButton(n) => format!("Mouse {n}"),
        AssignmentAction::DpiShift => "DPI Shift".to_string(),
        AssignmentAction::GShift => "G-Shift".to_string(),
        AssignmentAction::MediaControl(0x00CD) => "Play / Pause".to_string(),
        AssignmentAction::MediaControl(0x00E2) => "Mute Audio".to_string(),
        AssignmentAction::MediaControl(0x00E9) => "Volume Up".to_string(),
        AssignmentAction::MediaControl(0x00EA) => "Volume Down".to_string(),
        AssignmentAction::MediaControl(0x00B5) => "Next Track".to_string(),
        AssignmentAction::MediaControl(0x00B6) => "Previous Track".to_string(),
        AssignmentAction::MediaControl(_) => "Media Key".to_string(),
        AssignmentAction::SystemCommand(cmd) => match cmd.as_str() {
            "screenshot" => "Screenshot".to_string(),
            "lock_screen" => "Lock Screen".to_string(),
            "task_manager" => "Task Manager".to_string(),
            "dpi_cycle" => "DPI Cycle".to_string(),
            "dpi_up" => "DPI Up".to_string(),
            "dpi_down" => "DPI Down".to_string(),
            "profile_cycle" => "Profile Cycle".to_string(),
            _ => cmd.replace('_', " "),
        },
        AssignmentAction::TextSnippet(_) => "Text Snippet".to_string(),
        AssignmentAction::LaunchApp { .. } => "Launch App".to_string(),
        AssignmentAction::MacroRef(id) => format!("Macro: {id}"),
        AssignmentAction::Keystroke {
            modifiers: 0x01,
            usage: 0x06,
        } => "Copy (Ctrl+C)".to_string(),
        AssignmentAction::Keystroke {
            modifiers: 0x01,
            usage: 0x19,
        } => "Paste (Ctrl+V)".to_string(),
        AssignmentAction::Keystroke {
            modifiers: 0x04,
            usage: 0x2B,
        } => "Switch App (Alt+Tab)".to_string(),
        AssignmentAction::Keystroke {
            modifiers: 0x03,
            usage: 0x10,
        } => "Push-to-Talk".to_string(),
        AssignmentAction::Keystroke {
            modifiers: 0x00,
            usage: 0x68,
        } => "F13".to_string(),
        AssignmentAction::Keystroke {
            modifiers: 0x00,
            usage: 0x69,
        } => "F14".to_string(),
        AssignmentAction::Keystroke { .. } => "Key Shortcut".to_string(),
    }
}

fn default_mouse_dpi() -> DpiConfig {
    let stages = [400u16, 800, 1600, 3200]
        .into_iter()
        .enumerate()
        .filter_map(|(i, dpi)| DpiStage::symmetric(i as u8, dpi).ok())
        .collect();
    DpiConfig::new(2, stages).expect("valid default mouse dpi")
}

fn seed_mock_software_profiles(device_id: &str, kind: DeviceKind) -> Vec<SoftwareProfile> {
    let specs = [
        ("fps-competitive", "FPS Competitive", true),
        ("desktop-quiet", "Desktop Quiet", false),
        ("mmo-macros", "MMO & Macros", false),
        ("streaming-studio", "Streaming Studio", false),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (id, name, is_default) in specs {
        let Ok(mut profile) = SoftwareProfile::new(id, device_id, name) else {
            continue;
        };
        profile.is_persistent_default = is_default;
        if kind == DeviceKind::Mouse {
            profile.dpi = Some(default_mouse_dpi());
            profile.dpi_shift_stage = Some(0);
            profile.angle_snapping = Some(false);
            profile.smart_shift = SmartShiftConfig::new(SmartShiftMode::Ratchet, 35).ok();
        }
        if let Ok(mac) = SoftwareMacro::new(
            "rapid-ping",
            "Rapid Ping",
            MacroPlaybackMode::Sequence {
                press: vec![MacroStep::KeyDown(0xE0), MacroStep::KeyDown(0x10)],
                while_held: vec![MacroStep::DelayMs(250), MacroStep::KeyDown(0x10)],
                release: vec![MacroStep::KeyUp(0x10), MacroStep::KeyUp(0xE0)],
            },
            Vec::new(),
            0,
        ) {
            profile.software_macros.push(mac);
        }
        out.push(profile);
    }
    out
}
