//! Feature capability flags exposed by supported devices.

/// Hardware capability supported by a peripheral model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceCapability {
    /// Standard adjustable DPI stages.
    Dpi,
    /// Extended DPI (independent X/Y or high-precision sensors).
    ExtendedDpi,
    /// Standard polling rate up to 1000 Hz.
    PollingRate,
    /// Extended high-speed polling rate up to 8000 Hz.
    HighSpeedPolling,
    /// Onboard memory profile read/write.
    OnboardProfiles,
    /// Programmable buttons or keys and macros.
    ProgrammableControls,
    /// Hardware RGB / LIGHTSYNC lighting control.
    RgbLighting,
    /// Per-key individual RGB LED matrix control (`0x8081`).
    PerKeyRgb,
    /// Battery charge percentage and charging status.
    BatteryStatus,
    /// Native USB HID headset sidetone control (`0x8300`).
    HeadsetSidetone,
    /// Hardware headset equalizer control (`0x8310`).
    HeadsetEqualizer,
    /// Headset auto-power-off timeout control (`0x1F20` v2+).
    HeadsetAutoPowerOff,
    /// Keyboard Game Mode / key-disable control (`0x4521` or `0x4522`).
    GameMode,
    /// Keyboard Fn-key inversion control (`0x40A0`, `0x40A2`, or `0x40A3`).
    FnInversion,
}
