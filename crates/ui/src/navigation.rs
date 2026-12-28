//! Route and per-device studio tab state models for UI navigation.

use domain::DeviceKind;

/// Top-level route displayed inside the LibreGHub desktop shell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Route {
    /// Atmospheric Hero + Connected Gear overview.
    #[default]
    Home,
    /// Tabbed configuration studio for one connected device.
    DeviceStudio {
        /// Stable device identifier.
        device_id: String,
        /// Active tab within the device studio.
        tab: StudioTab,
    },
    /// Automatic profile switching and multi-device lighting view.
    Automation,
    /// General, migration, updates, privacy, and diagnostics view.
    Settings,
}

impl Route {
    /// Builds a [`Route::DeviceStudio`] targeting the default tab for `kind`.
    #[must_use]
    pub fn device_studio_for(device_id: impl Into<String>, kind: DeviceKind) -> Self {
        Self::DeviceStudio {
            device_id: device_id.into(),
            tab: StudioTab::default_for_kind(kind),
        }
    }

    /// Returns `true` when this route displays a per-device studio.
    #[must_use]
    pub const fn is_device_studio(&self) -> bool {
        matches!(self, Self::DeviceStudio { .. })
    }
}

/// Configuration tab inside [`Route::DeviceStudio`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StudioTab {
    /// Mouse DPI stages, polling rate, and optional advanced sensor controls.
    MouseSensitivity,
    /// Mouse button remapping and macro builder.
    MouseButtons,
    /// Keyboard lighting modes, swatches, brightness, per-key paint, and themes.
    KeyboardLighting,
    /// Keyboard key remapping, Game Mode, and Fn inversion.
    KeyboardKeys,
    /// Headset sidetone and hardware equalizer.
    HeadsetSound,
    /// Headset auto-power-off timeout and power status.
    HeadsetPower,
    /// Shared onboard memory profile slots, backups, and portable JSON transfer.
    Profiles,
}

impl StudioTab {
    /// Returns the default landing tab for a device category.
    #[must_use]
    pub const fn default_for_kind(kind: DeviceKind) -> Self {
        match kind {
            DeviceKind::Mouse => Self::MouseSensitivity,
            DeviceKind::Keyboard => Self::KeyboardLighting,
            DeviceKind::Headset => Self::HeadsetSound,
        }
    }

    /// Returns the ordered tabs supported for a device, omitting unavailable capabilities.
    #[must_use]
    pub fn tabs_for_device(
        kind: DeviceKind,
        supports_profiles: bool,
        supports_power: bool,
    ) -> Vec<Self> {
        match kind {
            DeviceKind::Mouse => {
                let mut tabs = vec![Self::MouseSensitivity, Self::MouseButtons];
                if supports_profiles {
                    tabs.push(Self::Profiles);
                }
                tabs
            }
            DeviceKind::Keyboard => {
                let mut tabs = vec![Self::KeyboardLighting, Self::KeyboardKeys];
                if supports_profiles {
                    tabs.push(Self::Profiles);
                }
                tabs
            }
            DeviceKind::Headset => {
                let mut tabs = vec![Self::HeadsetSound];
                if supports_power {
                    tabs.push(Self::HeadsetPower);
                }
                tabs
            }
        }
    }

    /// Returns the human-readable tab pill label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::MouseSensitivity => "Sensitivity",
            Self::MouseButtons => "Buttons & Macros",
            Self::KeyboardLighting => "Lighting",
            Self::KeyboardKeys => "Keys & Macros",
            Self::HeadsetSound => "Sound & EQ",
            Self::HeadsetPower => "Power",
            Self::Profiles => "Profiles",
        }
    }
}
