//! Battery status codecs for `0x1000` (`BatteryStatus`), `0x1001` (`BatteryVoltage`),
//! `0x1004` (`UnifiedBattery`), and `0x1F20` (`ADCMeasurement`).

use domain::{BatteryStatus, ChargingState, DomainError};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Standard 100-entry Li-Po discharge curve (mV) from Linux `hid-logitech-hidpp.c`
/// for `BatteryVoltage` (`0x1001`), mapping index `0` -> 100% down to index `99` -> 1%.
const BATTERY_VOLTAGE_CURVE_MV: [u16; 100] = [
    4186, 4156, 4143, 4133, 4122, 4113, 4103, 4094, 4086, 4075, 4067, 4059, 4051, 4043, 4035, 4027,
    4019, 4011, 4003, 3997, 3989, 3983, 3976, 3969, 3961, 3955, 3949, 3942, 3935, 3929, 3922, 3916,
    3909, 3902, 3896, 3890, 3883, 3877, 3870, 3865, 3859, 3853, 3848, 3842, 3837, 3833, 3828, 3824,
    3819, 3815, 3811, 3808, 3804, 3800, 3797, 3793, 3790, 3787, 3784, 3781, 3778, 3775, 3772, 3770,
    3767, 3764, 3762, 3759, 3757, 3754, 3751, 3748, 3744, 3741, 3737, 3734, 3730, 3726, 3724, 3720,
    3717, 3714, 3710, 3706, 3702, 3697, 3693, 3688, 3683, 3677, 3671, 3666, 3662, 3658, 3654, 3646,
    3633, 3612, 3579, 3537,
];

/// Standard 100-entry headset discharge curve (mV) from Linux `hid-logitech-hidpp.c`
/// for `ADCMeasurement` (`0x1F20`), mapping index `0` -> 100% down to index `99` -> 1%.
const ADC_HEADSET_VOLTAGE_CURVE_MV: [u16; 100] = [
    4030, 4024, 4018, 4011, 4003, 3994, 3985, 3975, 3963, 3951, 3937, 3922, 3907, 3893, 3880, 3868,
    3857, 3846, 3837, 3828, 3820, 3812, 3805, 3798, 3791, 3785, 3779, 3773, 3768, 3762, 3757, 3752,
    3747, 3742, 3738, 3733, 3729, 3724, 3720, 3716, 3712, 3708, 3704, 3700, 3696, 3692, 3688, 3685,
    3681, 3677, 3674, 3670, 3667, 3663, 3660, 3657, 3653, 3650, 3646, 3643, 3640, 3637, 3633, 3630,
    3627, 3624, 3620, 3617, 3614, 3611, 3608, 3604, 3601, 3598, 3595, 3592, 3589, 3585, 3582, 3579,
    3576, 3573, 3569, 3566, 3563, 3560, 3556, 3553, 3550, 3546, 3543, 3539, 3536, 3532, 3529, 3525,
    3499, 3466, 3433, 3399,
];

/// Maps a battery voltage in millivolts to `0..=100%` using the `0x1001` Li-Po curve.
#[must_use]
pub fn map_battery_voltage_mv(voltage_mv: u16) -> u8 {
    map_voltage_curve(voltage_mv, &BATTERY_VOLTAGE_CURVE_MV)
}

/// Maps a headset ADC voltage in millivolts to `0..=100%` using the `0x1F20` curve.
#[must_use]
pub fn map_adc_headset_voltage_mv(voltage_mv: u16) -> u8 {
    map_voltage_curve(voltage_mv, &ADC_HEADSET_VOLTAGE_CURVE_MV)
}

fn map_voltage_curve(voltage_mv: u16, curve: &[u16; 100]) -> u8 {
    for (idx, &threshold) in curve.iter().enumerate() {
        if voltage_mv >= threshold {
            return (100 - idx) as u8;
        }
    }
    0
}

/// Builds a `BatteryStatus` (`0x1000`) `getBatteryLevelStatus` request (fn `0`, long report).
pub fn encode_get_status_1000(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `BatteryStatus` (`0x1000`) response.
pub fn decode_status_1000(packet: &HidppPacket) -> Result<BatteryStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x1000 battery response".into(),
        ));
    }
    let state = match p[2] {
        0 => ChargingState::Discharging,
        1 => ChargingState::Charging,
        2 => ChargingState::AlmostFull,
        3 => ChargingState::Full,
        4 => ChargingState::SlowRecharge,
        _ => ChargingState::Error,
    };
    BatteryStatus::new(p[0], Some(p[1]), state)
}

/// Builds a `BatteryVoltage` (`0x1001`) `getBatteryVoltage` request (fn `0`, long report).
pub fn encode_get_voltage_1001(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `BatteryVoltage` (`0x1001`) response into a validated [`BatteryStatus`].
pub fn decode_voltage_1001(packet: &HidppPacket) -> Result<BatteryStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x1001 battery voltage response".into(),
        ));
    }
    let voltage_mv = u16::from_be_bytes([p[0], p[1]]);
    let flags = p[2];
    let state = if (flags & 0x80) != 0 {
        match flags & 0x07 {
            0 => {
                if (flags & 0x10) != 0 {
                    ChargingState::SlowRecharge
                } else {
                    ChargingState::Charging
                }
            }
            1 => ChargingState::Full,
            2 => ChargingState::Discharging,
            _ => ChargingState::Error,
        }
    } else {
        ChargingState::Discharging
    };
    let percentage = map_battery_voltage_mv(voltage_mv);
    BatteryStatus::new(percentage, None, state)
}

/// Builds a `UnifiedBattery` (`0x1004`) `getStatus` request (fn `1`, long report).
pub fn encode_get_status_1004(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `UnifiedBattery` (`0x1004`) response.
///
/// Status codes follow the Linux kernel `hid-logitech-hidpp` specification:
/// `0` discharging, `1` charging, `2` slow recharge, `3` full, `4` error.
pub fn decode_status_1004(packet: &HidppPacket) -> Result<BatteryStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x1004 battery response".into(),
        ));
    }
    let percentage = if p[0] > 0 {
        p[0]
    } else if (p[1] & 0x08) != 0 {
        100
    } else if (p[1] & 0x04) != 0 {
        50
    } else if (p[1] & 0x02) != 0 {
        20
    } else if (p[1] & 0x01) != 0 {
        5
    } else {
        0
    };
    let state = match p[2] {
        0 => ChargingState::Discharging,
        1 => ChargingState::Charging,
        2 => ChargingState::SlowRecharge,
        3 => ChargingState::Full,
        _ => ChargingState::Error,
    };
    BatteryStatus::new(percentage, None, state)
}

/// Builds an `ADCMeasurement` (`0x1F20`) `getAdcMeasurement` request (fn `0`, long report).
pub fn encode_get_adc_1f20(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes an `ADCMeasurement` (`0x1F20`) headset battery response.
pub fn decode_adc_1f20(packet: &HidppPacket) -> Result<BatteryStatus, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 3 {
        return Err(DomainError::InvalidPacket(
            "short 0x1F20 ADC measurement response".into(),
        ));
    }
    let voltage_mv = u16::from_be_bytes([p[0], p[1]]);
    let state = match p[2] {
        0x01 => ChargingState::Discharging,
        0x03 => ChargingState::Charging,
        0x07 => ChargingState::Full,
        _ => ChargingState::Error,
    };
    let percentage = map_adc_headset_voltage_mv(voltage_mv);
    BatteryStatus::new(percentage, None, state)
}
