//! Built-in catalog of priority V1 Logitech G peripherals.

use domain::{ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind, UsbId};

/// Built-in metadata catalog for recognized Logitech G devices.
pub struct DeviceCatalog;

impl DeviceCatalog {
    /// Returns the three priority V1 peripherals.
    #[must_use]
    pub fn priority_v1_devices() -> Vec<DeviceInfo> {
        vec![
            Self::g_pro_x_lightspeed(),
            Self::g915_x_lightspeed_tkl(),
            Self::g_pro_x_headset(),
        ]
    }

    /// Returns `true` when the USB ID is a shared Logitech wireless receiver PID (`0xC52B..=0xC54F`).
    #[must_use]
    pub const fn is_shared_receiver_pid(usb_id: UsbId) -> bool {
        usb_id.is_logitech() && usb_id.pid >= 0xC52B && usb_id.pid <= 0xC54F
    }

    /// Looks up a cataloged device by USB VID:PID (matching primary ID or wireless receiver IDs).
    #[must_use]
    pub fn find_by_usb_id(usb_id: UsbId) -> Option<DeviceInfo> {
        Self::priority_v1_devices()
            .into_iter()
            .find(|dev| dev.usb_id == usb_id || dev.receiver_ids.contains(&usb_id))
    }

    /// Logitech G PRO X LIGHTSPEED gaming mouse (also matches Superlight 2 wired `0xC09B`).
    #[must_use]
    pub fn g_pro_x_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-lightspeed".to_string(),
            name: "Logitech G PRO X LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC094),
            receiver_ids: vec![
                UsbId::logitech(0xC547),
                UsbId::logitech(0xC54D),
                UsbId::logitech(0xC539),
                UsbId::logitech(0xC545),
                UsbId::logitech(0xC09B),
            ],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: vec![
                DeviceCapability::Dpi,
                DeviceCapability::ExtendedDpi,
                DeviceCapability::PollingRate,
                DeviceCapability::HighSpeedPolling,
                DeviceCapability::OnboardProfiles,
                DeviceCapability::ProgrammableControls,
                DeviceCapability::BatteryStatus,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G915 X LIGHTSPEED TKL wireless mechanical keyboard (also matches full-size `0xC356`).
    #[must_use]
    pub fn g915_x_lightspeed_tkl() -> DeviceInfo {
        DeviceInfo {
            id: "g915-x-lightspeed-tkl".to_string(),
            name: "Logitech G915 X LIGHTSPEED TKL".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC357),
            receiver_ids: vec![
                UsbId::logitech(0xC356),
                UsbId::logitech(0xC547),
                UsbId::logitech(0xC54B),
            ],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![
                ConnectionMode::WiredUsb,
                ConnectionMode::Lightspeed,
                ConnectionMode::Bluetooth,
            ],
            capabilities: vec![
                DeviceCapability::OnboardProfiles,
                DeviceCapability::ProgrammableControls,
                DeviceCapability::RgbLighting,
                DeviceCapability::BatteryStatus,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G PRO X gaming headset (native USB HID status and sidetone where supported).
    ///
    /// Software EQ and Blue VO!CE remain V2 scope.
    #[must_use]
    pub fn g_pro_x_headset() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-headset".to_string(),
            name: "Logitech G PRO X".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0AAA),
            receiver_ids: vec![UsbId::logitech(0x0ABA)],
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: vec![
                DeviceCapability::BatteryStatus,
                DeviceCapability::HeadsetSidetone,
            ],
            read_only_reason: None,
        }
    }
}
