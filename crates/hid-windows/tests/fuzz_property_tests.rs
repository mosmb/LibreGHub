//! Deterministic zero-panic fuzz and property tests for frame_codec and hid_descriptor.

use hid_windows::{
    decode_input_report, encode_padded_output_report, is_busy_hidpp_error, is_matching_response,
    is_retryable_hidpp_error, parse_hidpp_report_caps, parse_hidpp_report_caps_with_ids,
    MAX_DESCRIPTOR_BYTES,
};
use hidpp::{HidppPacket, ReportId};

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

    fn fill_bytes(&mut self, buf: &mut [u8]) {
        for b in buf {
            *b = self.next_u8();
        }
    }
}

#[test]
fn fuzz_frame_codec_never_panics_and_preserves_matching_invariants() {
    let mut rng = XorShift64(0x243F_6A88_85A3_08D3);
    let report_lens = [0usize, 1, 6, 7, 8, 19, 20, 21, 63, 64, 65, 128];

    for i in 0..CORPUS_SIZE {
        let expected_len = report_lens[i % report_lens.len()];
        let actual_len = (rng.next_u64() as usize) % 80;
        let mut raw = vec![0u8; actual_len];
        rng.fill_bytes(&mut raw);
        if i % 2 == 0 && !raw.is_empty() {
            raw[0] = match i % 6 {
                0 => 0x10,
                2 => 0x11,
                _ => 0x12,
            };
        }

        if let Ok(decoded) = decode_input_report(&raw, expected_len) {
            let _ = is_busy_hidpp_error(&decoded);
            let _ = is_retryable_hidpp_error(&decoded);
            let _ = encode_padded_output_report(&decoded, expected_len);

            let req_report = match i % 3 {
                0 => ReportId::Short,
                1 => ReportId::Long,
                _ => ReportId::VeryLong,
            };
            let req = HidppPacket::new(
                req_report,
                rng.next_u8(),
                rng.next_u8(),
                rng.next_u8() & 0x0F,
                rng.next_u8() & 0x0F,
                &[],
            )
            .expect("valid req");
            if is_matching_response(&req, &decoded) {
                assert_eq!(decoded.device_index(), req.device_index());
            }
        }
    }
}

#[test]
fn fuzz_hid_descriptor_parser_never_panics_or_overflows() {
    let mut rng = XorShift64(0x1319_8A2E_0370_7344);
    let mut accepted = 0usize;

    for i in 0..CORPUS_SIZE {
        let len = if i == 0 {
            MAX_DESCRIPTOR_BYTES + 1
        } else if i % 10 == 0 {
            (rng.next_u64() as usize) % 256
        } else {
            (rng.next_u64() as usize) % 64
        };
        let mut raw = vec![0u8; len];
        rng.fill_bytes(&mut raw);
        if i % 5 == 0 && len >= 6 {
            raw[0] = 0x06;
            raw[1] = 0x00;
            raw[2] = 0xFF;
            raw[3] = 0xA1;
            raw[4] = 0x01;
            raw[len - 1] = 0xC0;
        }
        let r1 = parse_hidpp_report_caps(&raw);
        let r2 = parse_hidpp_report_caps_with_ids(&raw);
        assert_eq!(r1.is_ok(), r2.is_ok());
        if let Ok(caps) = r1 {
            accepted += 1;
            for c in caps {
                assert!(matches!(c.usage_page, 0xFF00 | 0xFF43));
                assert!(matches!(c.input_report_len, 7 | 20 | 64));
                assert!(matches!(c.output_report_len, 7 | 20 | 64));
            }
        }
    }
    assert!(accepted > 0);
}
