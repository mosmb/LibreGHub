//! Pure-Rust uncompressed PNG encoder (zero external dependencies, zero `unsafe`).

use std::fs;
use std::path::Path;

use win32_shell::FrameBuffer;

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const MAX_STORED_BLOCK: usize = 65_535;
const ADLER_MOD: u32 = 65_521;
const ADLER_NMAX: usize = 5_552;

const fn make_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = make_crc32_table();

/// Encodes a top-down RGBA8 [`FrameBuffer`] into valid PNG bytes using zlib stored blocks.
#[must_use]
pub fn encode_png(fb: &FrameBuffer) -> Vec<u8> {
    let w = fb.width;
    let h = fb.height;
    let row_bytes = (w as usize).saturating_mul(4);
    let scanline_len = row_bytes + 1;
    let raw_len = scanline_len.saturating_mul(h as usize);
    let blocks = if raw_len == 0 {
        1
    } else {
        raw_len.div_ceil(MAX_STORED_BLOCK)
    };
    let zlib_len = 2 + raw_len + blocks * 5 + 4;
    let total_cap = PNG_SIGNATURE.len() + (12 + 13) + (12 + zlib_len) + 12;
    let mut out = Vec::with_capacity(total_cap);
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&w.to_be_bytes());
    ihdr[4..8].copy_from_slice(&h.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;
    write_chunk(&mut out, *b"IHDR", &ihdr);

    out.extend_from_slice(&(zlib_len as u32).to_be_bytes());
    let idat_crc_start = out.len();
    out.extend_from_slice(b"IDAT");
    out.push(0x78);
    out.push(0x01);

    let mut s1 = 1u32;
    let mut s2 = 0u32;
    if raw_len == 0 {
        out.push(1);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    } else {
        enum ScanlinePos {
            Filter,
            Pixel(usize),
        }

        let mut remaining_raw = raw_len;
        let mut row = 0usize;
        let mut pos = ScanlinePos::Filter;
        let h_usize = h as usize;
        let pixels = &fb.pixels;

        while remaining_raw > 0 {
            let block_len = remaining_raw.min(MAX_STORED_BLOCK);
            remaining_raw -= block_len;
            let is_final = u8::from(remaining_raw == 0);
            let len_u16 = block_len as u16;
            out.push(is_final);
            out.extend_from_slice(&len_u16.to_le_bytes());
            out.extend_from_slice(&(!len_u16).to_le_bytes());

            let mut left = block_len;
            while left > 0 && row < h_usize {
                match pos {
                    ScanlinePos::Filter => {
                        out.push(0);
                        s2 += s1;
                        if s2 >= ADLER_MOD {
                            s2 -= ADLER_MOD;
                        }
                        left -= 1;
                        pos = if row_bytes == 0 {
                            row += 1;
                            ScanlinePos::Filter
                        } else {
                            ScanlinePos::Pixel(0)
                        };
                    }
                    ScanlinePos::Pixel(row_off) => {
                        let avail_in_row = row_bytes - row_off;
                        let take = left.min(avail_in_row);
                        let src_start = row.saturating_mul(row_bytes) + row_off;
                        let src_end = src_start + take;
                        if src_end <= pixels.len() {
                            let slice = &pixels[src_start..src_end];
                            out.extend_from_slice(slice);
                            (s1, s2) = adler32_accumulate(s1, s2, slice);
                        } else {
                            let valid_end = src_end.min(pixels.len());
                            let valid_len = valid_end.saturating_sub(src_start);
                            if valid_len > 0 {
                                let slice = &pixels[src_start..valid_end];
                                out.extend_from_slice(slice);
                                (s1, s2) = adler32_accumulate(s1, s2, slice);
                            }
                            let missing = take - valid_len;
                            if missing > 0 {
                                let pad_start = out.len();
                                out.resize(pad_start + missing, 0);
                                (s1, s2) = adler32_accumulate(s1, s2, &out[pad_start..]);
                            }
                        }
                        left -= take;
                        let next_off = row_off + take;
                        pos = if next_off == row_bytes {
                            row += 1;
                            ScanlinePos::Filter
                        } else {
                            ScanlinePos::Pixel(next_off)
                        };
                    }
                }
            }
        }
    }

    let adler = ((s2 % ADLER_MOD) << 16) | (s1 % ADLER_MOD);
    out.extend_from_slice(&adler.to_be_bytes());
    let crc = !crc32_update(0xFFFF_FFFFu32, &out[idat_crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());

    write_chunk(&mut out, *b"IEND", &[]);
    out
}

/// Encodes `fb` as PNG and writes it to `path`.
pub fn write_png_file(path: &Path, fb: &FrameBuffer) -> Result<(), String> {
    let bytes = encode_png(fb);
    fs::write(path, bytes).map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], payload: &[u8]) {
    let len = payload.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(payload);
    let mut crc = 0xFFFF_FFFFu32;
    crc = crc32_update(crc, &chunk_type);
    crc = crc32_update(crc, payload);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

#[inline]
fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    crc
}

#[inline]
fn adler32_accumulate(mut s1: u32, mut s2: u32, bytes: &[u8]) -> (u32, u32) {
    for chunk in bytes.chunks(ADLER_NMAX) {
        for &b in chunk {
            s1 += u32::from(b);
            s2 += s1;
        }
        s1 %= ADLER_MOD;
        s2 %= ADLER_MOD;
    }
    (s1, s2)
}

#[cfg(test)]
mod tests {
    use super::{adler32_accumulate, crc32_update, encode_png, ADLER_MOD, MAX_STORED_BLOCK};
    use win32_shell::{FrameBuffer, ShellColor};

    fn ref_crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn ref_adler32(bytes: &[u8]) -> u32 {
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for &b in bytes {
            s1 = (s1 + u32::from(b)) % ADLER_MOD;
            s2 = (s2 + s1) % ADLER_MOD;
        }
        (s2 << 16) | s1
    }

    #[test]
    fn crc32_lut_matches_bitwise_reference() {
        let samples: [&[u8]; 4] = [
            b"",
            b"123456789",
            b"IHDR\x00\x00\x05\x00\x00\x00\x03\x20\x08\x06\x00\x00\x00",
            &[0xFF; 4096],
        ];
        for s in samples {
            assert_eq!(!crc32_update(0xFFFF_FFFF, s), ref_crc32(s));
        }
        assert_eq!(ref_crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn adler32_deferred_modulo_matches_rfc1950_across_nmax_boundary() {
        let cases = [
            Vec::new(),
            b"Wikipedia".to_vec(),
            vec![0xFFu8; 5_552],
            vec![0xFFu8; 12_345],
        ];
        for data in cases {
            let (s1, s2) = adler32_accumulate(1, 0, &data);
            assert_eq!((s2 << 16) | s1, ref_adler32(&data));
        }
        let (s1, s2) = adler32_accumulate(1, 0, b"Wikipedia");
        assert_eq!((s2 << 16) | s1, 0x11E6_0398);
    }

    #[test]
    fn encode_png_multi_block_checksums_match_reference() {
        let mut fb = FrameBuffer::new(300, 100, ShellColor::rgba(17, 42, 99, 255));
        for (i, byte) in fb.pixels.iter_mut().enumerate() {
            *byte = (i.wrapping_mul(31) % 256) as u8;
        }
        let png = encode_png(&fb);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);

        let idat_pos = 8 + 25;
        let idat_len = u32::from_be_bytes(png[idat_pos..idat_pos + 4].try_into().unwrap()) as usize;
        assert!(idat_len > MAX_STORED_BLOCK);
        let idat_type_and_data = &png[idat_pos + 4..idat_pos + 8 + idat_len];
        let stored_crc = u32::from_be_bytes(
            png[idat_pos + 8 + idat_len..idat_pos + 12 + idat_len]
                .try_into()
                .unwrap(),
        );
        assert_eq!(stored_crc, ref_crc32(idat_type_and_data));

        let mut raw = Vec::with_capacity(100 * (300 * 4 + 1));
        for y in 0..100usize {
            raw.push(0);
            raw.extend_from_slice(&fb.pixels[y * 1200..(y + 1) * 1200]);
        }
        let stored_adler = u32::from_be_bytes(
            png[idat_pos + 8 + idat_len - 4..idat_pos + 8 + idat_len]
                .try_into()
                .unwrap(),
        );
        assert_eq!(stored_adler, ref_adler32(&raw));
    }

    fn verify_png_structure(png: &[u8], w: u32, h: u32, expected_raw: &[u8]) {
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let mut pos = 8usize;

        let ihdr_len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
        assert_eq!(ihdr_len, 13);
        assert_eq!(&png[pos + 4..pos + 8], b"IHDR");
        let ihdr = &png[pos + 8..pos + 8 + ihdr_len];
        assert_eq!(u32::from_be_bytes(ihdr[0..4].try_into().unwrap()), w);
        assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), h);
        let ihdr_crc = u32::from_be_bytes(png[pos + 21..pos + 25].try_into().unwrap());
        assert_eq!(ihdr_crc, ref_crc32(&png[pos + 4..pos + 21]));
        pos += 25;

        let idat_len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
        assert_eq!(&png[pos + 4..pos + 8], b"IDAT");
        let zlib = &png[pos + 8..pos + 8 + idat_len];
        let idat_crc = u32::from_be_bytes(
            png[pos + 8 + idat_len..pos + 12 + idat_len]
                .try_into()
                .unwrap(),
        );
        assert_eq!(idat_crc, ref_crc32(&png[pos + 4..pos + 8 + idat_len]));
        pos += 12 + idat_len;

        assert_eq!(&zlib[0..2], &[0x78, 0x01]);
        let mut zpos = 2usize;
        let mut decoded = Vec::new();
        let mut saw_final = false;
        while zpos < zlib.len() - 4 {
            let hdr = zlib[zpos];
            assert!(hdr == 0 || hdr == 1);
            let blen = u16::from_le_bytes(zlib[zpos + 1..zpos + 3].try_into().unwrap());
            let nlen = u16::from_le_bytes(zlib[zpos + 3..zpos + 5].try_into().unwrap());
            assert_eq!(blen, !nlen);
            zpos += 5;
            decoded.extend_from_slice(&zlib[zpos..zpos + blen as usize]);
            zpos += blen as usize;
            if hdr == 1 {
                saw_final = true;
                break;
            }
        }
        assert!(saw_final);
        assert_eq!(zpos, zlib.len() - 4);
        assert_eq!(decoded, expected_raw);
        let stored_adler = u32::from_be_bytes(zlib[zpos..zpos + 4].try_into().unwrap());
        assert_eq!(stored_adler, ref_adler32(&decoded));

        assert_eq!(u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()), 0);
        assert_eq!(&png[pos + 4..pos + 8], b"IEND");
        let iend_crc = u32::from_be_bytes(png[pos + 8..pos + 12].try_into().unwrap());
        assert_eq!(iend_crc, ref_crc32(b"IEND"));
        assert_eq!(pos + 12, png.len());
    }

    #[test]
    fn encode_png_handles_truncated_empty_and_zero_dimension_buffers() {
        let mut truncated = FrameBuffer::new(8, 5, ShellColor::rgba(9, 20, 30, 255));
        for (i, b) in truncated.pixels.iter_mut().enumerate() {
            *b = (i * 7) as u8;
        }
        truncated.pixels.truncate(32 + 10);
        let mut expected_trunc = Vec::new();
        for row in 0..5usize {
            expected_trunc.push(0);
            for off in 0..32usize {
                let idx = row * 32 + off;
                expected_trunc.push(truncated.pixels.get(idx).copied().unwrap_or(0));
            }
        }
        verify_png_structure(&encode_png(&truncated), 8, 5, &expected_trunc);

        let mut empty_pixels = FrameBuffer::new(4, 3, ShellColor::rgba(1, 2, 3, 4));
        empty_pixels.pixels.clear();
        let expected_empty = vec![0u8; 3 * (4 * 4 + 1)];
        verify_png_structure(&encode_png(&empty_pixels), 4, 3, &expected_empty);

        let z00 = FrameBuffer::new(0, 0, ShellColor::rgb(0, 0, 0));
        verify_png_structure(&encode_png(&z00), 0, 0, &[]);

        let z03 = FrameBuffer::new(0, 3, ShellColor::rgb(0, 0, 0));
        verify_png_structure(&encode_png(&z03), 0, 3, &[0, 0, 0]);

        let z40 = FrameBuffer::new(4, 0, ShellColor::rgb(0, 0, 0));
        verify_png_structure(&encode_png(&z40), 4, 0, &[]);
    }
}
