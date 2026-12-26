//! Tests for presentation view models and design-system token wiring.

use core_designsystem::DesignTheme;
use domain::{
    BatteryStatus, ChargingState, ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind, UsbId,
};
use ui::{BannerSeverity, DeviceSummaryView, SafetyBanner};

fn sample_mouse() -> DeviceInfo {
    DeviceInfo {
        id: "g-pro-x-lightspeed".into(),
        name: "Logitech G PRO X LIGHTSPEED".into(),
        kind: DeviceKind::Mouse,
        usb_id: UsbId::logitech(0xC094),
        receiver_ids: vec![UsbId::logitech(0xC547)],
        connection_mode: ConnectionMode::Lightspeed,
        supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
        capabilities: vec![DeviceCapability::Dpi, DeviceCapability::BatteryStatus],
        read_only_reason: None,
    }
}

#[test]
fn device_summary_reflects_health_low_battery_and_read_only_colors() {
    let theme = DesignTheme::dark_default();
    let info = sample_mouse();

    let healthy = DeviceSummaryView::from_device(
        &info,
        Some(BatteryStatus::new(84, None, ChargingState::Discharging).unwrap()),
        false,
        &theme,
    );
    assert_eq!(healthy.status_color, theme.colors.success);
    assert_eq!(healthy.battery_label.as_deref(), Some("84% (discharging)"));

    let low = DeviceSummaryView::from_device(
        &info,
        Some(BatteryStatus::new(15, None, ChargingState::Discharging).unwrap()),
        false,
        &theme,
    );
    assert_eq!(low.status_color, theme.colors.warning);

    let read_only = DeviceSummaryView::from_device(&info, None, true, &theme);
    assert_eq!(read_only.status_color, theme.colors.read_only);
    assert!(read_only.is_read_only);

    let banner = SafetyBanner::read_only("unknown feature 0xBEEF", &theme);
    assert_eq!(banner.severity, BannerSeverity::Warning);
    assert_eq!(banner.accent_color, theme.colors.read_only);
}
