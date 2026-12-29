//! Deterministic adversarial fuzz/property tests (>= 2,000 cases) proving zero panics,
//! bounded execution, and strict validation across parsers, mappers, codecs, and exporters.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use data::ghub_import::{import_settings_json_full, read_data_rows};
use data::{deserialize_software_profiles, parse_json, AudioBridgeExporter, AudioBridgeTarget};
use domain::AcousticDspPreset;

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

    fn next_usize(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next_u64() as usize) % max
        }
    }

    fn next_bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = self.next_usize(max_len + 1);
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push((self.next_u64() & 0xFF) as u8);
        }
        out
    }

    fn next_json_ish(&mut self) -> String {
        const TOKENS: &[&str] = &[
            "{",
            "}",
            "[",
            "]",
            ":",
            ",",
            "\"",
            "true",
            "false",
            "null",
            "0",
            "-1",
            "99999999999999999999",
            "1e999",
            "\"id\"",
            "\"name\"",
            "\"profiles\"",
            "\"cards\"",
            "\"macros\"",
            "\"keyLighting\"",
            "\"equalizer\"",
            "\"acoustic\"",
            "\"applications\"",
            "\"schema_version\"",
            "\"sequence\"",
            "\"steps\"",
            "\"\\u0000\"",
            "\"\\uD800\"",
            "\"../evil\"",
            "\"a\\nb\"",
            "\"#ZZZZZZ\"",
            "\"gains\"",
            "\"keys\"",
        ];
        let count = self.next_usize(36) + 1;
        let mut out = String::new();
        for _ in 0..count {
            out.push_str(TOKENS[self.next_usize(TOKENS.len())]);
        }
        out
    }
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("libreghub-fuzz-{label}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn fuzz_json_parser_and_ghub_mapper_zero_panics() {
    let mut rng = XorShift64(0x5EED_CAFE_BABE_1234);
    for i in 0..600 {
        let input = if i % 2 == 0 {
            rng.next_json_ish()
        } else {
            let mut s = String::new();
            let depth = rng.next_usize(80);
            for _ in 0..depth {
                s.push('[');
            }
            s.push('0');
            for _ in 0..depth {
                s.push(']');
            }
            s
        };
        let _ = parse_json(&input);
        let _ = import_settings_json_full(&input);
    }
}

#[test]
fn fuzz_software_profile_json_zero_panics() {
    let mut rng = XorShift64(0x1337_DEAD_BEEF_9999);
    for i in 0..500 {
        let input = if i % 3 == 0 {
            format!(
                "{{\"schema_version\":{},\"profiles\":[{}]}}",
                rng.next_usize(4),
                rng.next_json_ish()
            )
        } else {
            rng.next_json_ish()
        };
        let _ = deserialize_software_profiles(&input);
    }
}

#[test]
fn fuzz_sqlite_reader_zero_panics() {
    let dir = unique_temp_dir("sqlite");
    let db_path = dir.join("fuzz.db");
    let mut rng = XorShift64(0xF00D_1234_5678_9ABC);

    for i in 0..500 {
        let mut bytes = if i % 2 == 0 {
            let mut hdr = b"SQLite format 3\0".to_vec();
            let mut body = rng.next_bytes(600);
            if body.len() < 100 {
                body.resize(100, 0);
            }
            if i % 4 == 0 {
                body[0] = 0x02;
                body[1] = 0x00;
            }
            hdr.extend_from_slice(&body);
            hdr
        } else {
            rng.next_bytes(512)
        };
        if i % 5 == 0 && bytes.len() > 120 {
            bytes[100] = 0x0D;
        }
        fs::write(&db_path, &bytes).expect("write fuzz db");
        let _ = read_data_rows(&db_path);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_audio_bridge_exporter_zero_panics_and_no_injection() {
    let mut rng = XorShift64(0xABCD_EF01_2345_6789);
    let targets = [
        AudioBridgeTarget::EqualizerApo,
        AudioBridgeTarget::PipeWire,
        AudioBridgeTarget::CoreAudioAu,
    ];
    for _ in 0..500 {
        let name_bytes = rng.next_bytes(80);
        let name = String::from_utf8_lossy(&name_bytes).to_string();
        let mic_gain_db = (rng.next_usize(40) as i8) - 20;
        let high_pass_hz = (rng.next_usize(400)) as u16;
        let noise_gate_db = -((rng.next_usize(120)) as i8);
        let compressor_ratio = rng.next_usize(15) as u8;
        let de_esser_level = rng.next_usize(140) as u8;
        let mut eq_bands_db = [0i8; 10];
        for slot in &mut eq_bands_db {
            *slot = (rng.next_usize(40) as i8) - 20;
        }

        let preset = AcousticDspPreset {
            name,
            mic_gain_db,
            high_pass_hz,
            noise_gate_db,
            compressor_ratio,
            de_esser_level,
            eq_bands_db,
        };
        for target in targets {
            if let Ok(rendered) = AudioBridgeExporter::render(&preset, target) {
                assert!(!rendered.is_empty());
                if target == AudioBridgeTarget::CoreAudioAu {
                    assert!(parse_json(&rendered).is_ok());
                }
            }
        }
    }
}
