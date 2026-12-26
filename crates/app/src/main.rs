//! Composition root smoke binary exercising the HID++ 2.0 core engine over mock devices.

use core_designsystem::DesignTheme;
use data::InMemoryBackupStore;
use domain::{OnboardBackupStore, ProfileBackup};
use hidpp::{codec::onboard_profiles, DeviceSession, FeatureId, MockTransport};
use ui::{AppViewState, DeviceSummaryView};

fn main() {
    let theme = DesignTheme::dark_default();
    let mut backup_store = InMemoryBackupStore::new();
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
                let has_onboard = features.index_of(FeatureId::ONBOARD_PROFILES).is_some();
                let fallback_name = session.device_info().name.clone();
                let name = session.read_device_name().unwrap_or(fallback_name);
                let battery = session.read_battery().ok();
                if has_onboard {
                    if let Ok((raw, profile)) = session.read_onboard_profile(0) {
                        let backup = ProfileBackup {
                            device_id: session.device_info().id.clone(),
                            slot: 0,
                            captured_at_epoch_secs: 0,
                            profile,
                            raw_payload_hex: onboard_profiles::to_lower_hex(&raw),
                        };
                        let _ = backup_store.save_backup(&backup);
                    }
                }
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
    println!(
        "Ready: {} mock devices discovered, {} onboard backups snapshotted.",
        state.devices.len(),
        backup_store.all_backups().len(),
    );
}
