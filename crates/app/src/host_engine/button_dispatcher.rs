//! Diverted `0x1B04` button & `0x8010` G-key dispatcher with Primary + G-Shift layers.

use std::collections::{BTreeMap, BTreeSet};

use domain::{AssignmentAction, DomainError, SoftwareProfile};
use hidpp::{codec::controls, codec::gkey, HidppPacket};

/// Virtual control ID base used to map 1-based `0x8010` G-keys (`G1..G32`) into bindings.
pub const GKEY_VIRTUAL_CID_BASE: u16 = 0x8000;

/// Event emitted by [`ButtonDispatcher`] for host-layer execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchEvent {
    /// Control bound to its factory default behavior.
    Default {
        /// Physical or virtual control ID.
        control_id: u16,
    },
    /// Control explicitly disabled.
    Disabled {
        /// Physical or virtual control ID.
        control_id: u16,
    },
    /// Keyboard keystroke press or release.
    Keystroke {
        /// HID modifier mask.
        modifiers: u8,
        /// USB HID keyboard usage code.
        usage: u8,
        /// `true` on press, `false` on release.
        pressed: bool,
    },
    /// Mouse button press or release (`1..=16`).
    MouseButton {
        /// Mouse button index (`1..=16`).
        button: u8,
        /// `true` on press, `false` on release.
        pressed: bool,
    },
    /// Software macro press or release trigger.
    MacroTrigger {
        /// Target macro identifier inside the active [`SoftwareProfile`].
        macro_id: String,
        /// `true` on press, `false` on release.
        pressed: bool,
    },
    /// Active DPI stage transition (including DPI Shift hold/restore).
    DpiStageChange {
        /// Target DPI stage index.
        stage_index: u8,
    },
    /// Active G-Shift layer transition.
    LayerChanged {
        /// `true` when G-Shift secondary layer is active.
        gshift_active: bool,
    },
    /// Consumer Control media usage press or release.
    MediaControl {
        /// USB HID Consumer Control usage code.
        usage: u16,
        /// `true` on press, `false` on release.
        pressed: bool,
    },
    /// Named safe desktop/system action triggered on press.
    SystemCommand {
        /// Command identifier.
        command: String,
    },
    /// Text snippet typed on press.
    TextSnippet {
        /// UTF-8 snippet text.
        text: String,
    },
    /// Local application launch request triggered on press.
    LaunchApp {
        /// Executable path or identifier.
        path: String,
        /// Command arguments.
        args: Vec<String>,
    },
}

/// Stateful host-mode dispatcher tracking G-Shift layer, DPI Shift holds, and pressed controls.
#[derive(Debug, Default)]
pub struct ButtonDispatcher {
    profile: Option<SoftwareProfile>,
    gshift_held: BTreeSet<u16>,
    dpi_shift_held: BTreeSet<u16>,
    active_press_actions: BTreeMap<u16, AssignmentAction>,
    previous_dpi_stage: Option<u8>,
    active_dpi_stage: Option<u8>,
    last_diverted_buttons: BTreeSet<u16>,
    last_gkey_mask: u32,
}

impl ButtonDispatcher {
    /// Creates an empty dispatcher with no active profile.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether the secondary G-Shift layer is currently active.
    #[must_use]
    pub fn is_gshift_active(&self) -> bool {
        !self.gshift_held.is_empty()
    }

    /// Returns the currently active DPI stage index, if tracked.
    #[must_use]
    pub const fn active_dpi_stage(&self) -> Option<u8> {
        self.active_dpi_stage
    }

    /// Switches the active [`SoftwareProfile`], cleanly releasing any held controls or shifts.
    pub fn set_profile(&mut self, profile: Option<SoftwareProfile>) -> Vec<DispatchEvent> {
        let mut events = self.release_all();
        self.active_dpi_stage = profile
            .as_ref()
            .and_then(|p| p.dpi.as_ref())
            .map(|dpi| dpi.active_stage);
        self.previous_dpi_stage = None;
        self.profile = profile;
        self.last_diverted_buttons.clear();
        self.last_gkey_mask = 0;
        let _ = &mut events;
        events
    }

    /// Releases every currently held control, restoring Primary layer and prior DPI stage.
    pub fn release_all(&mut self) -> Vec<DispatchEvent> {
        let held_ids: Vec<u16> = self.active_press_actions.keys().copied().collect();
        let mut events = Vec::new();
        for cid in held_ids {
            events.extend(self.handle_control_event(cid, false));
        }
        self.last_diverted_buttons.clear();
        self.last_gkey_mask = 0;
        events
    }

    /// Processes a single control press (`pressed = true`) or release (`pressed = false`).
    ///
    /// Release events always replay the exact [`AssignmentAction`] captured at press time,
    /// so releasing G-Shift before another held button never leaves a stuck key.
    pub fn handle_control_event(&mut self, control_id: u16, pressed: bool) -> Vec<DispatchEvent> {
        if !pressed {
            let Some(action) = self.active_press_actions.remove(&control_id) else {
                return Vec::new();
            };
            return self.apply_release(control_id, action);
        }

        if self.active_press_actions.contains_key(&control_id) {
            return Vec::new();
        }
        let action = self
            .resolve_action(control_id)
            .unwrap_or(AssignmentAction::Default);
        self.active_press_actions
            .insert(control_id, action.clone());
        self.apply_press(control_id, action)
    }

    /// Decodes a `0x1B04` diverted buttons broadcast packet and dispatches press/release diffs.
    pub fn handle_diverted_buttons_packet(
        &mut self,
        packet: &HidppPacket,
    ) -> Result<Vec<DispatchEvent>, DomainError> {
        let active: BTreeSet<u16> = controls::decode_diverted_buttons_event(packet)?
            .into_iter()
            .collect();
        let mut events = Vec::new();
        let released: Vec<u16> = self
            .last_diverted_buttons
            .difference(&active)
            .copied()
            .collect();
        let pressed: Vec<u16> = active
            .difference(&self.last_diverted_buttons)
            .copied()
            .collect();
        for cid in released {
            events.extend(self.handle_control_event(cid, false));
        }
        for cid in pressed {
            events.extend(self.handle_control_event(cid, true));
        }
        self.last_diverted_buttons = active;
        Ok(events)
    }

    /// Decodes a `0x8010` G-key software event packet and dispatches press/release diffs.
    pub fn handle_gkey_event_packet(
        &mut self,
        packet: &HidppPacket,
    ) -> Result<Vec<DispatchEvent>, DomainError> {
        let mask = gkey::decode_gkey_event_mask(packet)?;
        let prev = self.last_gkey_mask;
        let released = prev & !mask;
        let pressed = mask & !prev;
        let mut events = Vec::new();
        for idx in gkey::gkey_mask_to_indices(released) {
            let cid = GKEY_VIRTUAL_CID_BASE | u16::from(idx);
            events.extend(self.handle_control_event(cid, false));
        }
        for idx in gkey::gkey_mask_to_indices(pressed) {
            let cid = GKEY_VIRTUAL_CID_BASE | u16::from(idx);
            events.extend(self.handle_control_event(cid, true));
        }
        self.last_gkey_mask = mask;
        Ok(events)
    }

    fn resolve_action(&self, control_id: u16) -> Option<AssignmentAction> {
        let profile = self.profile.as_ref()?;
        if self.is_gshift_active() {
            if let Some(binding) = profile
                .gshift_assignments
                .iter()
                .find(|b| b.control_id == control_id)
            {
                return Some(binding.action.clone());
            }
        }
        profile
            .primary_assignments
            .iter()
            .find(|b| b.control_id == control_id)
            .map(|b| b.action.clone())
    }

    fn apply_press(&mut self, control_id: u16, action: AssignmentAction) -> Vec<DispatchEvent> {
        match action {
            AssignmentAction::Default => vec![DispatchEvent::Default { control_id }],
            AssignmentAction::Disabled => vec![DispatchEvent::Disabled { control_id }],
            AssignmentAction::Keystroke { modifiers, usage } => vec![DispatchEvent::Keystroke {
                modifiers,
                usage,
                pressed: true,
            }],
            AssignmentAction::MouseButton(button) => vec![DispatchEvent::MouseButton {
                button,
                pressed: true,
            }],
            AssignmentAction::MacroRef(macro_id) => vec![DispatchEvent::MacroTrigger {
                macro_id,
                pressed: true,
            }],
            AssignmentAction::MediaControl(usage) => vec![DispatchEvent::MediaControl {
                usage,
                pressed: true,
            }],
            AssignmentAction::SystemCommand(command) => {
                vec![DispatchEvent::SystemCommand { command }]
            }
            AssignmentAction::TextSnippet(text) => vec![DispatchEvent::TextSnippet { text }],
            AssignmentAction::LaunchApp { path, args } => {
                vec![DispatchEvent::LaunchApp { path, args }]
            }
            AssignmentAction::GShift => {
                let was_active = self.is_gshift_active();
                self.gshift_held.insert(control_id);
                if !was_active {
                    vec![DispatchEvent::LayerChanged {
                        gshift_active: true,
                    }]
                } else {
                    Vec::new()
                }
            }
            AssignmentAction::DpiShift => {
                let was_held = !self.dpi_shift_held.is_empty();
                self.dpi_shift_held.insert(control_id);
                if was_held {
                    return Vec::new();
                }
                let Some(shift_stage) = self.profile.as_ref().and_then(|p| p.dpi_shift_stage)
                else {
                    return Vec::new();
                };
                self.previous_dpi_stage = self.active_dpi_stage;
                self.active_dpi_stage = Some(shift_stage);
                vec![DispatchEvent::DpiStageChange {
                    stage_index: shift_stage,
                }]
            }
        }
    }

    fn apply_release(&mut self, control_id: u16, action: AssignmentAction) -> Vec<DispatchEvent> {
        match action {
            AssignmentAction::Default
            | AssignmentAction::Disabled
            | AssignmentAction::SystemCommand(_)
            | AssignmentAction::TextSnippet(_)
            | AssignmentAction::LaunchApp { .. } => Vec::new(),
            AssignmentAction::Keystroke { modifiers, usage } => vec![DispatchEvent::Keystroke {
                modifiers,
                usage,
                pressed: false,
            }],
            AssignmentAction::MouseButton(button) => vec![DispatchEvent::MouseButton {
                button,
                pressed: false,
            }],
            AssignmentAction::MacroRef(macro_id) => vec![DispatchEvent::MacroTrigger {
                macro_id,
                pressed: false,
            }],
            AssignmentAction::MediaControl(usage) => vec![DispatchEvent::MediaControl {
                usage,
                pressed: false,
            }],
            AssignmentAction::GShift => {
                self.gshift_held.remove(&control_id);
                if self.gshift_held.is_empty() {
                    vec![DispatchEvent::LayerChanged {
                        gshift_active: false,
                    }]
                } else {
                    Vec::new()
                }
            }
            AssignmentAction::DpiShift => {
                self.dpi_shift_held.remove(&control_id);
                if !self.dpi_shift_held.is_empty() {
                    return Vec::new();
                }
                if let Some(prev) = self.previous_dpi_stage.take() {
                    self.active_dpi_stage = Some(prev);
                    vec![DispatchEvent::DpiStageChange { stage_index: prev }]
                } else {
                    Vec::new()
                }
            }
        }
    }
}
