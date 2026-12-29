//! Extended button/key assignment actions for Primary and G-Shift software layers.

use crate::{ButtonAction, ButtonMapping, DomainError};

/// Full software-layer action assignable to a mouse button or keyboard key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignmentAction {
    /// Restore factory default behavior.
    Default,
    /// Disable the control.
    Disabled,
    /// Send a HID keyboard keystroke with modifier mask and usage code.
    Keystroke {
        /// HID modifier bitmask (Ctrl/Shift/Alt/Meta).
        modifiers: u8,
        /// USB HID keyboard usage code.
        usage: u8,
    },
    /// Send a standard mouse button click (`1..=16`).
    MouseButton(u8),
    /// Trigger a software or onboard macro by identifier.
    MacroRef(String),
    /// Temporarily switch to the shifted DPI stage while held.
    DpiShift,
    /// Activate the secondary G-Shift assignment layer while held.
    GShift,
    /// Send a USB HID Consumer Control media usage code.
    MediaControl(u16),
    /// Execute a named safe desktop/system action identifier (for example `"volume_mute"`).
    SystemCommand(String),
    /// Type a short Unicode text snippet.
    TextSnippet(String),
    /// Launch a local executable path with optional arguments.
    LaunchApp {
        /// Executable path or registered application identifier.
        path: String,
        /// Optional command-line arguments.
        args: Vec<String>,
    },
}

impl AssignmentAction {
    /// Maximum UTF-8 byte length for text snippets.
    pub const MAX_TEXT_SNIPPET_LEN: usize = 1024;
    /// Maximum UTF-8 byte length for system command identifiers or launch paths.
    pub const MAX_STRING_FIELD_LEN: usize = 256;
    /// Maximum number of launch arguments.
    pub const MAX_LAUNCH_ARGS: usize = 32;

    /// Validates action field bounds and rejects control characters in identifiers/paths.
    pub fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::Default
            | Self::Disabled
            | Self::Keystroke { .. }
            | Self::DpiShift
            | Self::GShift
            | Self::MediaControl(_) => Ok(()),
            Self::MouseButton(btn) => {
                if *btn == 0 || *btn > 16 {
                    return Err(DomainError::Validation(format!(
                        "mouse button index {btn} outside allowed range 1..=16"
                    )));
                }
                Ok(())
            }
            Self::MacroRef(id) => validate_non_empty_clean(id, "macro_ref", 64),
            Self::SystemCommand(cmd) => {
                validate_non_empty_clean(cmd, "system_command", Self::MAX_STRING_FIELD_LEN)
            }
            Self::TextSnippet(text) => {
                if text.is_empty() || text.len() > Self::MAX_TEXT_SNIPPET_LEN {
                    return Err(DomainError::Validation(format!(
                        "text_snippet length must be 1..={}",
                        Self::MAX_TEXT_SNIPPET_LEN
                    )));
                }
                if text.contains('\0') {
                    return Err(DomainError::Validation(
                        "text_snippet cannot contain NUL bytes".into(),
                    ));
                }
                Ok(())
            }
            Self::LaunchApp { path, args } => {
                validate_non_empty_clean(path, "launch_app.path", Self::MAX_STRING_FIELD_LEN)?;
                if args.len() > Self::MAX_LAUNCH_ARGS {
                    return Err(DomainError::Validation(format!(
                        "launch_app argument count {} exceeds maximum {}",
                        args.len(),
                        Self::MAX_LAUNCH_ARGS
                    )));
                }
                for arg in args {
                    if arg.len() > Self::MAX_STRING_FIELD_LEN || arg.contains('\0') {
                        return Err(DomainError::Validation(
                            "launch_app argument exceeds length limit or contains NUL".into(),
                        ));
                    }
                }
                Ok(())
            }
        }
    }

    /// Downgrades to a hardware [`ButtonAction`] when representable in onboard memory.
    #[must_use]
    pub fn to_button_action(&self) -> Option<ButtonAction> {
        match self {
            Self::Default => Some(ButtonAction::Default),
            Self::Disabled => Some(ButtonAction::Disabled),
            Self::Keystroke { modifiers, usage } => Some(ButtonAction::KeyCombo {
                modifiers: *modifiers,
                usage: *usage,
            }),
            Self::MouseButton(btn) => Some(ButtonAction::MouseButton(*btn)),
            Self::MacroRef(id) => Some(ButtonAction::MacroRef(id.clone())),
            Self::DpiShift => Some(ButtonAction::DpiShift),
            Self::MediaControl(usage) => Some(ButtonAction::ConsumerControl(*usage)),
            Self::GShift
            | Self::SystemCommand(_)
            | Self::TextSnippet(_)
            | Self::LaunchApp { .. } => None,
        }
    }

    /// Upgrades a hardware [`ButtonAction`] into an [`AssignmentAction`].
    #[must_use]
    pub fn from_button_action(action: &ButtonAction) -> Self {
        match action {
            ButtonAction::Default => Self::Default,
            ButtonAction::Disabled => Self::Disabled,
            ButtonAction::MouseButton(btn) => Self::MouseButton(*btn),
            ButtonAction::KeyCombo { modifiers, usage } => Self::Keystroke {
                modifiers: *modifiers,
                usage: *usage,
            },
            ButtonAction::ConsumerControl(usage) => Self::MediaControl(*usage),
            ButtonAction::MacroRef(id) => Self::MacroRef(id.clone()),
            ButtonAction::DpiShift => Self::DpiShift,
            ButtonAction::DpiCycle => Self::SystemCommand("dpi_cycle".into()),
            ButtonAction::DpiUp => Self::SystemCommand("dpi_up".into()),
            ButtonAction::DpiDown => Self::SystemCommand("dpi_down".into()),
            ButtonAction::ProfileCycle => Self::SystemCommand("profile_cycle".into()),
        }
    }
}

/// Binding between a physical control ID and a software-layer [`AssignmentAction`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignmentBinding {
    /// Hardware control identifier (for example `0x0053` for Back button).
    pub control_id: u16,
    /// Action executed when this control is activated in the bound layer.
    pub action: AssignmentAction,
}

impl AssignmentBinding {
    /// Constructs a validated assignment binding.
    pub fn new(control_id: u16, action: AssignmentAction) -> Result<Self, DomainError> {
        let binding = Self { control_id, action };
        binding.validate()?;
        Ok(binding)
    }

    /// Validates the underlying action.
    pub fn validate(&self) -> Result<(), DomainError> {
        self.action.validate()
    }

    /// Converts to an onboard [`ButtonMapping`] when representable on hardware.
    #[must_use]
    pub fn to_button_mapping(&self) -> Option<ButtonMapping> {
        let action = self.action.to_button_action()?;
        let diverted = !matches!(action, ButtonAction::Default);
        Some(ButtonMapping::new(self.control_id, action, diverted))
    }

    /// Upgrades an onboard [`ButtonMapping`].
    #[must_use]
    pub fn from_button_mapping(mapping: &ButtonMapping) -> Self {
        Self {
            control_id: mapping.control_id,
            action: AssignmentAction::from_button_action(&mapping.action),
        }
    }
}

fn validate_non_empty_clean(value: &str, field: &str, max_len: usize) -> Result<(), DomainError> {
    if value.trim().is_empty() || value.len() > max_len {
        return Err(DomainError::Validation(format!(
            "{field} length must be 1..={max_len}"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(DomainError::Validation(format!(
            "{field} cannot contain control characters"
        )));
    }
    Ok(())
}
