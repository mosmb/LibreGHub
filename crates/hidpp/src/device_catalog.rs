//! Built-in catalog of priority V1 Logitech G peripherals.

use domain::{ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind, UsbId};

/// Built-in metadata catalog for recognized Logitech G devices.
pub struct DeviceCatalog;

impl DeviceCatalog {
    /// Returns Morgan's three priority V1 peripherals.
    #[must_use]
    pub fn priority_v1_devices() -> Vec<DeviceInfo> {
        vec![
            Self::g_pro_x_lightspeed(),
            Self::g915_x_lightspeed_tkl(),
            Self::g_pro_x_headset(),
        ]
    }

    /// Looks up a cataloged device by USB VID:PID (matching primary ID or wireless receiver IDs).
    #[must_use]
    pub fn find_by_usb_id(usb_id: UsbId) -> Option<DeviceInfo> {
        Self::priority_v1_devices()
            .into_iter()
            .find(|dev| dev.usb_id == usb_id || dev.receiver_ids.contains(&usb_id))
    }

    /// Logitech G PRO X LIGHTSPEED gaming mouse.
    #[must_use]
    pub fn g_pro_x_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-lightspeed".to_string(),
            name: "Logitech G PRO X LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC094),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC54D)],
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

    /// Logitech G915 X LIGHTSPEED TKL wireless mechanical keyboard.
    #[must_use]
    pub fn g915_x_lightspeed_tkl() -> DeviceInfo {
        DeviceInfo {
            id: "g915-x-lightspeed-tkl".to_string(),
            name: "Logitech G915 X LIGHTSPEED TKL".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC357),
            receiver_ids: vec![UsbId::logitech(0xC54B)],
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
