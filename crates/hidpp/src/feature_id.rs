//! Typed 16-bit HID++ 2.0 feature identifier.

use std::fmt;

/// A 16-bit HID++ 2.0 feature identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FeatureId(pub u16);

impl FeatureId {
    /// `IRoot` — feature lookup and ping.
    pub const ROOT: Self = Self(0x0000);
    /// `IFeatureSet` — enumerate all features supported by a device.
    pub const FEATURE_SET: Self = Self(0x0001);
    /// `DeviceFwVersion` — hardware model ID, transport bitmask, and entity count.
    ///
    /// Strictly read-only; `unitId` bytes are always discarded and never exposed.
    pub const DEVICE_FW_VERSION: Self = Self(0x0003);
    /// `DeviceName` — marketing name and device type.
    pub const DEVICE_NAME: Self = Self(0x0005);
    /// `BatteryStatus` — percentage and charging status.
    pub const BATTERY_STATUS: Self = Self(0x1000);
    /// `BatteryVoltage` — raw Li-Po millivolts and external power flags.
    pub const BATTERY_VOLTAGE: Self = Self(0x1001);
    /// `UnifiedBattery` — modern unified battery readout.
    pub const UNIFIED_BATTERY: Self = Self(0x1004);
    /// `ReprogControlsV4` — button/key remapping and diversion.
    pub const REPROG_CONTROLS_V4: Self = Self(0x1B04);
    /// `ADCMeasurement` — headset battery voltage measurement and status flags.
    pub const ADC_MEASUREMENT: Self = Self(0x1F20);
    /// `SmartShift` — dual-mode scroll wheel ratchet/free-spin control.
    pub const SMART_SHIFT: Self = Self(0x2110);
    /// `SmartShiftEnhanced` — enhanced dual-mode scroll wheel control with torque.
    pub const SMART_SHIFT_ENHANCED: Self = Self(0x2111);
    /// `AdjustableDpi` — mouse DPI stages.
    pub const ADJUSTABLE_DPI: Self = Self(0x2201);
    /// `ExtendedAdjustableDpi` — HERO 2 / independent X/Y DPI.
    pub const EXTENDED_ADJUSTABLE_DPI: Self = Self(0x2202);
    /// `AngleSnapping` — optical sensor angle-snapping toggle.
    pub const ANGLE_SNAPPING: Self = Self(0x2230);
    /// `FnInversion` — global F1-F12 vs media/special key toggle.
    pub const FN_INVERSION: Self = Self(0x40A0);
    /// `NewFnInversion` — updated global F1-F12 inversion toggle.
    pub const NEW_FN_INVERSION: Self = Self(0x40A2);
    /// `FnInversionMultiHost` — per-host F1-F12 inversion toggle.
    pub const FN_INVERSION_MULTI_HOST: Self = Self(0x40A3);
    /// `DisableKeys` — fixed lock/system key disable bitmask (Game Mode).
    pub const DISABLE_KEYS: Self = Self(0x4521);
    /// `DisableKeysByUsage` — arbitrary 8-bit USB HID usage disable list (Game Mode).
    pub const DISABLE_KEYS_BY_USAGE: Self = Self(0x4522);
    /// `Gkey` — programmable keyboard G-keys count and RAM-only software mode reporting.
    pub const GKEY: Self = Self(0x8010);
    /// `Mkeys` — keyboard macro bank (M1/M2/M3) count and RAM-only LED indicators.
    pub const MKEYS: Self = Self(0x8020);
    /// `ReportRate` — standard polling rates up to 1000 Hz.
    pub const REPORT_RATE: Self = Self(0x8060);
    /// `ExtendedReportRate` — high-speed polling rates up to 8000 Hz.
    pub const EXTENDED_REPORT_RATE: Self = Self(0x8061);
    /// `ColorLeds` — basic LED zones and effects.
    pub const COLOR_LEDS: Self = Self(0x8070);
    /// `RgbEffects` — LIGHTSYNC RGB effects.
    pub const RGB_EFFECTS: Self = Self(0x8071);
    /// `PerKeyLightingV2` — individual per-key RGB LED control (RAM-only).
    pub const PER_KEY_LIGHTING: Self = Self(0x8081);
    /// `ModeStatus` — read-only power / gaming surface mode status flags.
    pub const MODE_STATUS: Self = Self(0x8090);
    /// `OnboardProfiles` — hardware onboard memory profiles.
    pub const ONBOARD_PROFILES: Self = Self(0x8100);
    /// `Sidetone` — headset microphone monitoring level.
    pub const SIDETONE: Self = Self(0x8300);
    /// `Equalizer` — hardware headset multi-band equalizer.
    pub const EQUALIZER: Self = Self(0x8310);

    /// Returns the raw 16-bit identifier.
    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }
}

impl fmt::Display for FeatureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:04X}", self.0)
    }
}
