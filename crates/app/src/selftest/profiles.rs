//! Realistic virtual firmware profiles for 11 Logitech G peripherals.

use std::collections::BTreeMap;

use domain::PollingRate;
use hidpp::codec::device_info::{TRANSPORT_BLE, TRANSPORT_EQUAD, TRANSPORT_USB};
use hidpp::codec::lighting::{
    EFFECT_ID_BREATHING, EFFECT_ID_CYCLE, EFFECT_ID_FIXED, EFFECT_ID_OFF,
};
use hidpp::codec::onboard_profiles::{
    OnboardMode, PROFILE_FORMAT_G502X, PROFILE_FORMAT_G900, PROFILE_FORMAT_G915,
};
use hidpp::{FeatureId, ProtocolVersion};

use crate::selftest::virtual_firmware::{
    VirtualBatterySpec, VirtualDeviceFirmware, VirtualDpiSpec, VirtualLightingZoneSpec,
    VirtualOnboardSpec, VirtualPollingSpec,
};

fn build_onboard(
    profile_format_id: u8,
    sector_count: u8,
    sector_size: u16,
    mode: OnboardMode,
    dpis: &[u16],
) -> VirtualOnboardSpec {
    let mut sectors = BTreeMap::new();
    for sector in 0..u16::from(sector_count) {
        sectors.insert(
            sector,
            VirtualOnboardSpec::build_valid_sector(usize::from(sector_size), 1, dpis),
        );
    }
    VirtualOnboardSpec {
        memory_model_id: 1,
        profile_format_id,
        macro_format_id: 1,
        profile_count: 3,
        profile_count_oob: 1,
        button_count: 5,
        sector_count,
        sector_size,
        mechanical_layout: 0,
        various_info: 0,
        mode,
        active_sector: 0x0001,
        active_dpi_index: 0,
        sectors,
    }
}

/// G PRO X Superlight (`0xC094`, WPID `4093`, `0x1001` 4043 mV, `0x2201`, `0x8060`, `0x8100` fmt 3).
#[must_use]
pub fn g_pro_x_superlight() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x40, 0x93, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD | TRANSPORT_USB,
        entity_count: 3,
        marketing_name: "PRO X Wireless".to_string(),
        hidpp_device_type: 0x03,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 4),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::BATTERY_VOLTAGE, 0, 0),
            (FeatureId::ADJUSTABLE_DPI, 0, 2),
            (FeatureId::REPORT_RATE, 0, 0),
            (FeatureId::REPROG_CONTROLS_V4, 0, 3),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Voltage1001 {
            voltage_mv: 4043,
            flags: 0x00,
        }),
        dpi: Some(VirtualDpiSpec {
            is_extended: false,
            supports_independent_y: false,
            supports_lod: false,
            current_x: 800,
            default_x: 800,
            current_y: 800,
            default_y: 800,
            lod: 0,
            default_lod: 0,
        }),
        polling: Some(VirtualPollingSpec {
            is_extended: false,
            current_rate: PollingRate::Hz1000,
            supported_rates: vec![
                PollingRate::Hz125,
                PollingRate::Hz250,
                PollingRate::Hz500,
                PollingRate::Hz1000,
            ],
        }),
        lighting_feature: None,
        lighting_zones: Vec::new(),
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G900,
            6,
            256,
            OnboardMode::Onboard,
            &[400, 800, 1600, 3200],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G PRO X Superlight 2 (`0xC09B`, WPID `40A9`, `0x1004`, `0x2202` ind Y + LOD=2, `0x8061` 8 kHz).
#[must_use]
pub fn g_pro_x_superlight_2() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 5),
        model_id: [0x40, 0xA9, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD | TRANSPORT_USB,
        entity_count: 3,
        marketing_name: "PRO X SUPERLIGHT 2".to_string(),
        hidpp_device_type: 0x03,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 4),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::UNIFIED_BATTERY, 0, 4),
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0, 0),
            (FeatureId::EXTENDED_REPORT_RATE, 0, 0),
            (FeatureId::REPROG_CONTROLS_V4, 0, 5),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Unified1004 {
            percent: 91,
            level_bits: 0x08,
            state: 0x00,
        }),
        dpi: Some(VirtualDpiSpec {
            is_extended: true,
            supports_independent_y: true,
            supports_lod: true,
            current_x: 1600,
            default_x: 800,
            current_y: 1600,
            default_y: 800,
            lod: 2,
            default_lod: 2,
        }),
        polling: Some(VirtualPollingSpec {
            is_extended: true,
            current_rate: PollingRate::Hz1000,
            supported_rates: vec![
                PollingRate::Hz125,
                PollingRate::Hz250,
                PollingRate::Hz500,
                PollingRate::Hz1000,
                PollingRate::Hz2000,
                PollingRate::Hz4000,
                PollingRate::Hz8000,
            ],
        }),
        lighting_feature: None,
        lighting_zones: Vec::new(),
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G502X,
            6,
            256,
            OnboardMode::Onboard,
            &[400, 800, 1600, 3200],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G502 HERO wired (`0xC08B`, no battery, `0x2201`, `0x8060`, `0x8070`, `0x8100` fmt 3).
#[must_use]
pub fn g502_hero_wired() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_USB,
        entity_count: 2,
        marketing_name: "G502 HERO Gaming Mouse".to_string(),
        hidpp_device_type: 0x03,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 3),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::ADJUSTABLE_DPI, 0, 2),
            (FeatureId::REPORT_RATE, 0, 0),
            (FeatureId::COLOR_LEDS, 0, 0),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: None,
        dpi: Some(VirtualDpiSpec {
            is_extended: false,
            supports_independent_y: false,
            supports_lod: false,
            current_x: 1200,
            default_x: 800,
            current_y: 1200,
            default_y: 800,
            lod: 0,
            default_lod: 0,
        }),
        polling: Some(VirtualPollingSpec {
            is_extended: false,
            current_rate: PollingRate::Hz1000,
            supported_rates: vec![
                PollingRate::Hz125,
                PollingRate::Hz250,
                PollingRate::Hz500,
                PollingRate::Hz1000,
            ],
        }),
        lighting_feature: Some(FeatureId::COLOR_LEDS),
        lighting_zones: vec![
            VirtualLightingZoneSpec {
                zone_id: 0,
                location: 0x0001,
                effect_ids: vec![
                    EFFECT_ID_OFF,
                    EFFECT_ID_FIXED,
                    EFFECT_ID_CYCLE,
                    EFFECT_ID_BREATHING,
                ],
            },
            VirtualLightingZoneSpec {
                zone_id: 1,
                location: 0x0002,
                effect_ids: vec![EFFECT_ID_OFF, EFFECT_ID_FIXED, EFFECT_ID_BREATHING],
            },
        ],
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G900,
            6,
            256,
            OnboardMode::Onboard,
            &[800, 1200, 2400, 3200],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G502 X PLUS (`0xC095`, WPID `4099`, `0x2202` with `independent_y=false`, `0x8071`, `0x8100` fmt 5 Host mode).
#[must_use]
pub fn g502_x_plus_host_mode() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 5),
        model_id: [0x40, 0x99, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD | TRANSPORT_USB,
        entity_count: 3,
        marketing_name: "G502 X PLUS".to_string(),
        hidpp_device_type: 0x03,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 4),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::UNIFIED_BATTERY, 0, 4),
            (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0, 0),
            (FeatureId::REPORT_RATE, 0, 0),
            (FeatureId::RGB_EFFECTS, 0, 0),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Unified1004 {
            percent: 78,
            level_bits: 0x04,
            state: 0x00,
        }),
        dpi: Some(VirtualDpiSpec {
            is_extended: true,
            supports_independent_y: false,
            supports_lod: true,
            current_x: 1000,
            default_x: 800,
            current_y: 1000,
            default_y: 800,
            lod: 2,
            default_lod: 2,
        }),
        polling: Some(VirtualPollingSpec {
            is_extended: false,
            current_rate: PollingRate::Hz1000,
            supported_rates: vec![
                PollingRate::Hz125,
                PollingRate::Hz250,
                PollingRate::Hz500,
                PollingRate::Hz1000,
            ],
        }),
        lighting_feature: Some(FeatureId::RGB_EFFECTS),
        lighting_zones: vec![VirtualLightingZoneSpec {
            zone_id: 0,
            location: 0x0001,
            effect_ids: vec![
                EFFECT_ID_OFF,
                EFFECT_ID_FIXED,
                EFFECT_ID_CYCLE,
                EFFECT_ID_BREATHING,
            ],
        }],
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G502X,
            6,
            256,
            OnboardMode::Host,
            &[800, 1600, 3200],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G305 LIGHTSPEED (`0xC53F`, WPID `4074`, `0x1000`, unwritten `0x8100` quirk).
#[must_use]
pub fn g305_lightspeed() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x40, 0x74, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD,
        entity_count: 2,
        marketing_name: "G305".to_string(),
        hidpp_device_type: 0x03,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 3),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::BATTERY_STATUS, 0, 1),
            (FeatureId::ADJUSTABLE_DPI, 0, 2),
            (FeatureId::REPORT_RATE, 0, 0),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Status1000 {
            percent: 65,
            next_percent: 50,
            state: 0x00,
        }),
        dpi: Some(VirtualDpiSpec {
            is_extended: false,
            supports_independent_y: false,
            supports_lod: false,
            current_x: 800,
            default_x: 800,
            current_y: 800,
            default_y: 800,
            lod: 0,
            default_lod: 0,
        }),
        polling: Some(VirtualPollingSpec {
            is_extended: false,
            current_rate: PollingRate::Hz1000,
            supported_rates: vec![
                PollingRate::Hz125,
                PollingRate::Hz250,
                PollingRate::Hz500,
                PollingRate::Hz1000,
            ],
        }),
        lighting_feature: None,
        lighting_zones: Vec::new(),
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G900,
            4,
            256,
            OnboardMode::Onboard,
            &[400, 800, 1600, 3200],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: true,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G915 X LIGHTSPEED TKL (`0xC357`, WPID `40B6`, discrete `0x1004`, `0x8071` zone_id=1 loc=0x0042, `0x8100` fmt 4).
#[must_use]
pub fn g915_x_lightspeed_tkl() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 5),
        model_id: [0x40, 0xB6, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD | TRANSPORT_BLE | TRANSPORT_USB,
        entity_count: 3,
        marketing_name: "G915 X TKL".to_string(),
        hidpp_device_type: 0x00,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 4),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::UNIFIED_BATTERY, 0, 4),
            (FeatureId::RGB_EFFECTS, 0, 0),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Unified1004 {
            percent: 0,
            level_bits: 0x04,
            state: 0x00,
        }),
        dpi: None,
        polling: None,
        lighting_feature: Some(FeatureId::RGB_EFFECTS),
        lighting_zones: vec![
            VirtualLightingZoneSpec {
                zone_id: 0,
                location: 0x0001,
                effect_ids: vec![EFFECT_ID_OFF, EFFECT_ID_FIXED],
            },
            VirtualLightingZoneSpec {
                zone_id: 1,
                location: 0x0042,
                effect_ids: vec![
                    EFFECT_ID_OFF,
                    EFFECT_ID_CYCLE,
                    EFFECT_ID_FIXED,
                    EFFECT_ID_BREATHING,
                ],
            },
        ],
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G915,
            5,
            256,
            OnboardMode::Onboard,
            &[],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G515 LIGHTSPEED TKL (`0xC355`, WPID `40B4`, Keyboard, `0x8071`, `0x8100` fmt 4).
#[must_use]
pub fn g515_lightspeed_tkl() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 5),
        model_id: [0x40, 0xB4, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD | TRANSPORT_BLE | TRANSPORT_USB,
        entity_count: 3,
        marketing_name: "G515 LIGHTSPEED TKL".to_string(),
        hidpp_device_type: 0x00,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 4),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::UNIFIED_BATTERY, 0, 4),
            (FeatureId::RGB_EFFECTS, 0, 0),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Unified1004 {
            percent: 82,
            level_bits: 0x04,
            state: 0x00,
        }),
        dpi: None,
        polling: None,
        lighting_feature: Some(FeatureId::RGB_EFFECTS),
        lighting_zones: vec![VirtualLightingZoneSpec {
            zone_id: 0,
            location: 0x0001,
            effect_ids: vec![
                EFFECT_ID_OFF,
                EFFECT_ID_FIXED,
                EFFECT_ID_BREATHING,
                EFFECT_ID_CYCLE,
            ],
        }],
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G915,
            5,
            256,
            OnboardMode::Onboard,
            &[],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G915 TKL (`0xC343`, WPID `408E`, `0x1001`, `0x8071`, `0x8100` fmt 4 fail-closed).
#[must_use]
pub fn g915_tkl() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x40, 0x8E, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD | TRANSPORT_BLE | TRANSPORT_USB,
        entity_count: 3,
        marketing_name: "G915 TKL".to_string(),
        hidpp_device_type: 0x00,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 4),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::BATTERY_VOLTAGE, 0, 0),
            (FeatureId::RGB_EFFECTS, 0, 0),
            (FeatureId::ONBOARD_PROFILES, 0, 2),
        ],
        battery: Some(VirtualBatterySpec::Voltage1001 {
            voltage_mv: 4003,
            flags: 0x00,
        }),
        dpi: None,
        polling: None,
        lighting_feature: Some(FeatureId::RGB_EFFECTS),
        lighting_zones: vec![VirtualLightingZoneSpec {
            zone_id: 0,
            location: 0x0001,
            effect_ids: vec![EFFECT_ID_OFF, EFFECT_ID_FIXED, EFFECT_ID_CYCLE],
        }],
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: Some(build_onboard(
            PROFILE_FORMAT_G915,
            5,
            256,
            OnboardMode::Onboard,
            &[],
        )),
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G PRO X Wireless Headset (`0x0ABA`, `0x1F20` ADCMeasurement, `0x8300` Sidetone).
#[must_use]
pub fn g_pro_x_wireless_headset() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x0A, 0xBA, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD,
        entity_count: 2,
        marketing_name: "G PRO X Wireless Gaming Headset".to_string(),
        hidpp_device_type: 0x08,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 3),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::ADC_MEASUREMENT, 0, 0),
            (FeatureId::SIDETONE, 0, 0),
        ],
        battery: Some(VirtualBatterySpec::Adc1f20 {
            voltage_mv: 3893,
            flags: 0x01,
        }),
        dpi: None,
        polling: None,
        lighting_feature: None,
        lighting_zones: Vec::new(),
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: None,
        pending_write_addr: None,
        sidetone_percent: Some(40),
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G733 LIGHTSPEED Headset (`0x0AB5`, `0x1F20`, `0x8300`, `0x8070` RGB).
#[must_use]
pub fn g733_headset() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x0A, 0xB5, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD,
        entity_count: 2,
        marketing_name: "G733 Gaming Headset".to_string(),
        hidpp_device_type: 0x08,
        features: vec![
            (FeatureId::FEATURE_SET, 0, 1),
            (FeatureId::DEVICE_FW_VERSION, 0, 3),
            (FeatureId::DEVICE_NAME, 0, 2),
            (FeatureId::ADC_MEASUREMENT, 0, 0),
            (FeatureId::SIDETONE, 0, 0),
            (FeatureId::COLOR_LEDS, 0, 0),
        ],
        battery: Some(VirtualBatterySpec::Adc1f20 {
            voltage_mv: 3951,
            flags: 0x01,
        }),
        dpi: None,
        polling: None,
        lighting_feature: Some(FeatureId::COLOR_LEDS),
        lighting_zones: vec![VirtualLightingZoneSpec {
            zone_id: 0,
            location: 0x0001,
            effect_ids: vec![
                EFFECT_ID_OFF,
                EFFECT_ID_FIXED,
                EFFECT_ID_BREATHING,
                EFFECT_ID_CYCLE,
            ],
        }],
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: None,
        pending_write_addr: None,
        sidetone_percent: Some(55),
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: false,
        last_dpi_write_payload: None,
    }
}

/// G PRO X 2 LIGHTSPEED Headset (`0x0AF7`, Centurion-only fail-closed).
#[must_use]
pub fn g_pro_x_2_centurion_headset() -> VirtualDeviceFirmware {
    VirtualDeviceFirmware {
        protocol_version: ProtocolVersion::new(4, 2),
        model_id: [0x0A, 0xF7, 0x00, 0x00, 0x00, 0x00],
        extended_model_id: 0,
        transport_flags: TRANSPORT_EQUAD,
        entity_count: 1,
        marketing_name: "G PRO X 2 LIGHTSPEED".to_string(),
        hidpp_device_type: 0x08,
        features: Vec::new(),
        battery: None,
        dpi: None,
        polling: None,
        lighting_feature: None,
        lighting_zones: Vec::new(),
        lighting_sw_control_active: false,
        last_lighting_write: None,
        onboard: None,
        pending_write_addr: None,
        sidetone_percent: None,
        button_mappings: Vec::new(),
        write_command_count: 0,
        onboard_flash_write_count: 0,
        set_mode_host_count: 0,
        unsolicited_prefix_frames: Vec::new(),
        sleep_wake_failures_remaining: 0,
        busy_failures_remaining: 0,
        corrupt_onboard_crc: false,
        g305_unwritten_sector_quirk: false,
        centurion_only: true,
        last_dpi_write_payload: None,
    }
}
