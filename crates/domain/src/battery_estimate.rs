//! Conservative pure-Rust battery hours-remaining estimator.

use crate::{BatteryStatus, ChargingState, DeviceKind, PollingRate};

/// Estimated remaining battery runtime derived from charge percentage and load factors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryTimeEstimate {
    /// Conservative remaining runtime in whole hours (`None` while actively charging).
    pub estimated_hours: Option<u16>,
    /// Whether the peripheral is currently plugged in / recharging.
    pub charging: bool,
    /// `true` at extreme charge levels (`<= 10%` or `>= 95%`) where curves flatten or drop steeply.
    pub low_confidence: bool,
}

impl BatteryTimeEstimate {
    /// Formats a concise user-facing label (for example `"~42 h remaining"` or `"Charging"`).
    #[must_use]
    pub fn label(&self) -> String {
        if self.charging {
            return "Charging".into();
        }
        match self.estimated_hours {
            Some(0) => "<1 h remaining".into(),
            Some(hours) => format!("~{hours} h remaining"),
            None => "Unknown".into(),
        }
    }
}

/// Estimates remaining battery hours using conservative mAh capacity and mA draw tables.
///
/// Returns `None` when the hardware reports [`ChargingState::Error`].
#[must_use]
pub fn estimate_battery_hours(
    kind: DeviceKind,
    status: &BatteryStatus,
    polling_rate: Option<PollingRate>,
    rgb_active: bool,
) -> Option<BatteryTimeEstimate> {
    match status.charging_state {
        ChargingState::Error => return None,
        ChargingState::Charging | ChargingState::AlmostFull | ChargingState::SlowRecharge => {
            return Some(BatteryTimeEstimate {
                estimated_hours: None,
                charging: true,
                low_confidence: false,
            });
        }
        ChargingState::Discharging | ChargingState::Full => {}
    }

    let (capacity_mah, draw_ma) = power_budget(kind, polling_rate, rgb_active);
    let pct = if status.charging_state == ChargingState::Full {
        100.0
    } else {
        f64::from(status.percentage.min(100))
    };

    let raw_hours = (capacity_mah * (pct / 100.0)) / draw_ma;
    let estimated_hours = if !raw_hours.is_finite() || raw_hours <= 0.0 {
        0
    } else {
        raw_hours.floor().min(f64::from(u16::MAX)) as u16
    };
    let low_confidence = status.charging_state == ChargingState::Discharging
        && !(11..=94).contains(&status.percentage);

    Some(BatteryTimeEstimate {
        estimated_hours: Some(estimated_hours),
        charging: false,
        low_confidence,
    })
}

fn power_budget(
    kind: DeviceKind,
    polling_rate: Option<PollingRate>,
    rgb_active: bool,
) -> (f64, f64) {
    match kind {
        DeviceKind::Mouse => {
            let base_ma = match polling_rate.unwrap_or(PollingRate::Hz1000) {
                PollingRate::Hz125 => 2.6,
                PollingRate::Hz250 => 2.8,
                PollingRate::Hz500 => 3.0,
                PollingRate::Hz1000 => 3.4,
                PollingRate::Hz2000 => 5.0,
                PollingRate::Hz4000 => 7.5,
                PollingRate::Hz8000 => 12.0,
            };
            let rgb_ma = if rgb_active { 3.5 } else { 0.0 };
            (240.0, base_ma + rgb_ma)
        }
        DeviceKind::Keyboard => {
            let base_ma = 24.0;
            let rgb_ma = if rgb_active { 42.0 } else { 0.0 };
            (2400.0, base_ma + rgb_ma)
        }
        DeviceKind::Headset => {
            let base_ma = 22.0;
            let rgb_ma = if rgb_active { 8.0 } else { 0.0 };
            (1100.0, base_ma + rgb_ma)
        }
    }
}
