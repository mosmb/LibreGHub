//! Deterministic zero-panic fuzz and property tests for HID++ 2.0 parsers and codecs.

use domain::{DomainError, HeadsetEqInfo, OnboardProfile};
use hidpp::codec::onboard_profiles::{
    decode_button_binding, decode_profile_sector, encode_memory_addr_write, patch_profile_sector,
    update_sector_crc, verify_sector_crc, OnboardProfilesDescription,
};
use hidpp::codec::{
    angle_snapping, auto_power_off, battery, controls, device_info, device_name, disable_keys, dpi,
    equalizer, fn_inversion, gkey, lighting, mode_status, onboard_macros, onboard_profiles,
    polling_rate, root, sidetone, smart_shift,
};
use hidpp::{FeatureId, FeatureSafetyPolicy, HidppPacket, ReportId};

const CORPUS_SIZE: usize = 2_500;

struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_u8(&mut self) -> u8 {
        self.next_u64() as u8
    }

    fn next_u16(&mut self) -> u16 {
        self.next_u64() as u16
    }

    fn fill_bytes(&mut self, buf: &mut [u8]) {
        for b in buf {
            *b = self.next_u8();
        }
    }

    fn random_packet(&mut self) -> HidppPacket {
        let report_id = match self.next_u8() % 3 {
            0 => ReportId::Short,
            1 => ReportId::Long,
            _ => ReportId::VeryLong,
        };
        let mut payload = vec![0u8; report_id.payload_len()];
        self.fill_bytes(&mut payload);
        let feature_index = match self.next_u8() % 10 {
            0 => 0xFF,
            1 => 0x8F,
            _ => self.next_u8(),
        };
        HidppPacket::new_exact(
            report_id,
            self.next_u8(),
            feature_index,
            self.next_u8() & 0x0F,
            self.next_u8() & 0x0F,
            &payload,
        )
        .expect("exact packet")
    }
}

#[test]
fn fuzz_hidpp_packet_from_bytes_never_panics_and_roundtrips_valid() {
    let mut rng = XorShift64(0x9E37_79B9_7F4A_7C15);
    let mut accepted = 0usize;
    for i in 0..CORPUS_SIZE {
        let len = (rng.next_u64() as usize) % 96;
        let mut raw = vec![0u8; len];
        rng.fill_bytes(&mut raw);
        if i % 3 == 0 && !raw.is_empty() {
            raw[0] = match i % 9 {
                0 => 0x10,
                3 => 0x11,
                _ => 0x12,
            };
        }
        if let Ok(pkt) = HidppPacket::from_bytes(&raw) {
            accepted += 1;
            let encoded = pkt.to_bytes();
            assert_eq!(encoded, raw);
            let _ = pkt.check_error();
        }
    }
    assert!(accepted > 0);
}

#[test]
fn fuzz_all_hidpp_codec_decoders_never_panic() {
    let mut rng = XorShift64(0xD1B5_4A32_D192_ED03);
    let eq_info = HeadsetEqInfo::new(5, -12, 12, vec![64, 250, 1000, 4000, 16000]).unwrap();
    let eq_info_10 = HeadsetEqInfo::new(
        10,
        -12,
        12,
        vec![32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    )
    .unwrap();

    for i in 0..CORPUS_SIZE {
        let pkt = rng.random_packet();
        let remaining = (rng.next_u64() as usize) % 64;
        let stage_idx = rng.next_u8();
        let ping_byte = rng.next_u8();

        let _ = root::decode_get_feature(&pkt);
        let _ = root::decode_ping(&pkt, ping_byte);
        let _ = root::decode_get_feature_count(&pkt);
        let _ = root::decode_get_feature_id(stage_idx, &pkt);

        let _ = device_info::decode_get_device_info(&pkt);
        let _ = device_name::decode_get_count(&pkt);
        let _ = device_name::decode_name_chunk(&pkt, remaining);
        let _ = device_name::decode_device_type(&pkt);

        let _ = battery::decode_status_1000(&pkt);
        let _ = battery::decode_voltage_1001(&pkt);
        let _ = battery::decode_status_1004(&pkt);
        let _ = battery::decode_adc_1f20(&pkt);
        let _ = auto_power_off::decode_auto_power_off(&pkt);

        let _ = angle_snapping::decode_angle_snapping(&pkt);

        let _ = controls::decode_count(&pkt);
        let _ = controls::decode_cid_info(&pkt);
        let _ = controls::decode_cid_reporting(&pkt);
        let _ = controls::decode_diverted_buttons_event(&pkt);

        let _ = gkey::decode_gkey_count(&pkt);
        let _ = gkey::decode_gkey_event_mask(&pkt);
        let _ = gkey::decode_mkey_count(&pkt);
        let _ = gkey::decode_mkey_bank(&pkt);
        let _ = gkey::MkeyBank::from_led_mask(rng.next_u8());

        let _ = mode_status::decode_mode_status(&pkt);

        let _ = smart_shift::wheel_mode_from_wire(rng.next_u8());
        let _ = smart_shift::decode_smart_shift_2110(&pkt);
        let _ = smart_shift::decode_capabilities_2111(&pkt);
        let _ = smart_shift::decode_smart_shift_2111(&pkt);

        let _ = disable_keys::decode_capabilities_4521(&pkt);
        let _ = disable_keys::decode_disabled_keys_4521(&pkt);
        let _ = disable_keys::decode_capabilities_4522(&pkt);

        let _ = dpi::decode_sensor_count_2201(&pkt);
        let _ = dpi::decode_dpi_list_2201(&pkt);
        let _ = dpi::decode_dpi_2201(&pkt, stage_idx);
        let _ = dpi::decode_capabilities_2202(&pkt);
        let _ = dpi::decode_dpi_state_2202(&pkt);
        let _ = dpi::decode_dpi_2202(&pkt);

        let _ = equalizer::decode_eq_info(&pkt);
        let _ = equalizer::decode_eq_frequencies(&pkt, remaining);
        let _ = equalizer::decode_eq_levels(&pkt, if i % 2 == 0 { &eq_info } else { &eq_info_10 });

        let _ = fn_inversion::decode_fn_inversion(&pkt);
        let _ = fn_inversion::decode_fn_inversion_multi_host(&pkt);

        let _ = lighting::decode_zone_count_8070(&pkt);
        let _ = lighting::decode_zone_info_8070(&pkt);
        let _ = lighting::decode_zone_effect_id_8070(&pkt);
        let _ = lighting::decode_cluster_count_8071(&pkt);
        let _ = lighting::decode_cluster_info_8071(&pkt);
        let _ = lighting::decode_cluster_effect_count_8071(&pkt);
        let _ = lighting::decode_cluster_effect_id_8071(&pkt);
        let _ = lighting::decode_cluster_effect_8071(&pkt);
        let _ = lighting::wave_direction_from_wire(rng.next_u8());
        let _ = lighting::decode_extended_effect_params(rng.next_u16(), pkt.payload());

        let _ = onboard_profiles::decode_description(&pkt);
        let _ = onboard_profiles::decode_onboard_mode(&pkt);
        let _ = onboard_profiles::decode_current_profile(&pkt);
        let _ = onboard_profiles::decode_memory_read_chunk(&pkt);
        let _ = onboard_profiles::decode_current_dpi_index(&pkt);

        let _ = polling_rate::decode_rate_list_8060(&pkt);
        let _ = polling_rate::decode_rate_8060(&pkt);
        let _ = polling_rate::decode_rate_list_8061(&pkt);
        let _ = polling_rate::decode_rate_8061(&pkt);

        let _ = sidetone::decode_sidetone(&pkt);
    }
}

#[test]
fn fuzz_onboard_profiles_and_macros_never_panic_and_block_unsafe_sectors() {
    let mut rng = XorShift64(0xA076_1D64_78BD_642F);

    for i in 0..CORPUS_SIZE {
        let len = (rng.next_u64() as usize) % 512;
        let mut raw = vec![0u8; len];
        rng.fill_bytes(&mut raw);
        let _ = onboard_profiles::crc16_ccitt_false(&raw);
        let _ = verify_sector_crc(&raw);
        let _ = onboard_macros::is_erased_sector(&raw);
        let _ = onboard_macros::decode_macro_bytecode(&raw);

        if len >= 4 {
            let entry = [raw[0], raw[1], raw[2], raw[3]];
            let _ = decode_button_binding(entry);
        }

        let desc = OnboardProfilesDescription {
            memory_model_id: if i % 4 == 0 { 1 } else { rng.next_u8() },
            profile_format_id: match i % 5 {
                0 => onboard_profiles::PROFILE_FORMAT_G900,
                1 => onboard_profiles::PROFILE_FORMAT_G502X,
                2 => onboard_profiles::PROFILE_FORMAT_G915,
                _ => rng.next_u8(),
            },
            macro_format_id: if i % 3 == 0 {
                onboard_macros::MACRO_FORMAT_V1
            } else {
                rng.next_u8()
            },
            profile_count: rng.next_u8(),
            profile_count_oob: rng.next_u8(),
            button_count: rng.next_u8(),
            sector_count: rng.next_u8(),
            sector_size: if i % 3 == 0 { 256 } else { rng.next_u16() },
            mechanical_layout: rng.next_u8(),
            various_info: rng.next_u8(),
        };

        let _ = decode_profile_sector(rng.next_u8(), desc, &raw);
        let _ = patch_profile_sector(desc, &raw, &OnboardProfile::new(0, "Fuzz".into()));
        let _ = onboard_macros::decode_macro_sector(desc, &raw);
        let _ = onboard_macros::validate_macro_sector_read(desc, rng.next_u16());
        let _ = onboard_macros::validate_macro_sector_write(desc, rng.next_u16());

        let sector = match i % 4 {
            0 => 0,
            1 => 0x0100,
            2 => 0x0100 | rng.next_u16(),
            _ => rng.next_u16(),
        };
        let addr_res = encode_memory_addr_write(0x01, 0x05, sector, rng.next_u16(), rng.next_u16());
        if sector == 0 || sector >= 0x0100 {
            assert!(matches!(addr_res, Err(DomainError::ReadOnlyMode { .. })));
        }

        if len >= 2 && i % 5 == 0 {
            let mut crc_ok = raw.clone();
            update_sector_crc(&mut crc_ok).expect("crc update");
            assert!(verify_sector_crc(&crc_ok));
        }
    }

    for id in (0x00C0u16..=0x00D9)
        .chain(0x1800..=0x18FF)
        .chain(0x1E00..=0x1EFF)
    {
        let fid = FeatureId(id);
        assert!(FeatureSafetyPolicy::is_explicitly_forbidden(fid));
        assert!(!FeatureSafetyPolicy::is_readable(fid));
        assert!(!FeatureSafetyPolicy::is_writable(fid));
    }
}
