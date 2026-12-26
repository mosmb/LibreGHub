//! Automated raw-wire HID++ 2.0 self-validation suite and virtual device firmware.

pub mod profiles;
pub mod runner;
pub mod virtual_firmware;

pub use runner::{run_wire_self_test, SelfTestReport, SelfTestScenarioResult};
pub use virtual_firmware::{
    VirtualBatterySpec, VirtualDeviceFirmware, VirtualDpiSpec, VirtualLightingZoneSpec,
    VirtualOnboardSpec, VirtualPollingSpec, VirtualReceiverFirmware,
};
