//! Tests for presentation view models and design-system token wiring.

use core_designsystem::DesignTheme;
use domain::{
    BatteryStatus, ChargingState, ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind,
    DpiConfig, DpiStage, ImportReport, ImportWarning, ImportedProfile, OnboardProfile, PollingRate,
    UsbId,
};
use ui::{BannerSeverity, DeviceSummaryView, ImportPreviewView, SafetyBanner};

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

#[test]
fn import_preview_maps_report_rows_and_warnings_to_theme_tokens() {
    let theme = DesignTheme::dark_default();
    let mut profile = OnboardProfile::new(0, "Competitive".into());
    profile.dpi = Some(
        DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).unwrap(),
                DpiStage::symmetric(1, 800).unwrap(),
            ],
        )
        .unwrap(),
    );
    profile.polling_rate = Some(PollingRate::Hz1000);

    let report = ImportReport {
        source_label: "settings.db".into(),
        profiles: vec![ImportedProfile {
            device_id: "g-pro-x-lightspeed".into(),
            device_name: "Logitech G PRO X LIGHTSPEED".into(),
            device_kind: Some(DeviceKind::Mouse),
            source_model_id: Some("pro_x_wireless".into()),
            profile,
        }],
        warnings: vec![
            ImportWarning::wal_sidecar("settings.db-wal".into()),
            ImportWarning::unsupported_card("BLUE_VOICE", Some("card-bv".into())),
        ],
        skipped_count: 1,
        wal_detected: true,
        source_bytes: 2048,
    };

    let view = ImportPreviewView::from_report(&report, &theme);
    assert_eq!(view.headline, "Ready to import 1 profile");
    assert_eq!(view.status_color, theme.colors.warning);
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].summary_badge, "2 DPI · 1000 Hz");
    assert_eq!(view.warnings.len(), 2);
    assert_eq!(view.warnings[0].severity, BannerSeverity::Warning);
    assert_eq!(view.warnings[1].severity, BannerSeverity::Info);
    assert_eq!(view.warnings[1].accent_color, theme.colors.accent);
}
