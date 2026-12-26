//! Composition root smoke binary exercising the HID++ 2.0 core engine over mock devices.

use core_designsystem::DesignTheme;
use data::InMemoryBackupStore;
use hidpp::{DeviceSession, MockTransport};
use ui::{AppViewState, DeviceSummaryView};

fn main() {
    let theme = DesignTheme::dark_default();
    let _backup_store = InMemoryBackupStore::new();
    let mut state = AppViewState::empty(theme);

    let fixtures = [
        MockTransport::g_pro_x_lightspeed(),
        MockTransport::g915_x_lightspeed_tkl(),
        MockTransport::g_pro_x_headset(),
    ];

    println!("LibreGHub core engine smoke check (mock HID++ 2.0 transport)");
    for transport in fixtures {
        let mut session = DeviceSession::new(transport);
        match session.discover() {
            Ok(features) => {
                let feature_count = features.len();
                let fallback_name = session.device_info().name.clone();
                let name = session.read_device_name().unwrap_or(fallback_name);
                let battery = session.read_battery().ok();
                let summary = DeviceSummaryView::from_device(
                    session.device_info(),
                    battery,
                    session.is_read_only(),
                    &theme,
                );
                println!(
                    "- {} ({}, {}, {} features, battery: {})",
                    name,
                    session.device_info().usb_id,
                    summary.connection_mode,
                    feature_count,
                    summary.battery_label.as_deref().unwrap_or("n/a"),
                );
                state.devices.push(summary);
            }
            Err(err) => {
                eprintln!(
                    "- {} discovery failed closed: {}",
                    session.device_info().name,
                    err
                );
            }
        }
    }
    println!("Ready: {} mock devices discovered.", state.devices.len());
}
