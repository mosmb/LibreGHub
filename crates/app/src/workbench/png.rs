//! Pure-Rust uncompressed PNG encoder (zero external dependencies, zero `unsafe`).

use std::fs;
use std::path::Path;

use win32_shell::FrameBuffer;

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const MAX_STORED_BLOCK: usize = 65_535;

/// Encodes a top-down RGBA8 [`FrameBuffer`] into valid PNG bytes using zlib stored blocks.
#[must_use]
pub fn encode_png(fb: &FrameBuffer) -> Vec<u8> {
    let w = fb.width;
    let h = fb.height;
    let row_bytes = (w as usize).saturating_mul(4);
    let mut raw = Vec::with_capacity((row_bytes + 1).saturating_mul(h as usize));
    for y in 0..(h as usize) {
        // Filter type 0 (None) per scanline.
        raw.push(0);
        let start = y * row_bytes;
        let end = (start + row_bytes).min(fb.pixels.len());
        if start < end {
            raw.extend_from_slice(&fb.pixels[start..end]);
        }
        let missing = (start + row_bytes).saturating_sub(end);
        raw.resize(raw.len() + missing, 0);
    }

    let zlib = zlib_stored(&raw);
    let mut out = Vec::with_capacity(PNG_SIGNATURE.len() + 64 + zlib.len());
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&w.to_be_bytes());
    ihdr[4..8].copy_from_slice(&h.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // RGBA color type
    ihdr[10] = 0; // compression deflate
    ihdr[11] = 0; // filter adaptive
    ihdr[12] = 0; // non-interlaced
    write_chunk(&mut out, *b"IHDR", &ihdr);
    write_chunk(&mut out, *b"IDAT", &zlib);
    write_chunk(&mut out, *b"IEND", &[]);
    out
}

/// Encodes `fb` as PNG and writes it to `path`.
pub fn write_png_file(path: &Path, fb: &FrameBuffer) -> Result<(), String> {
    let bytes = encode_png(fb);
    fs::write(path, bytes).map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let blocks = if data.is_empty() {
        1
    } else {
        data.len().div_ceil(MAX_STORED_BLOCK)
    };
    let mut out = Vec::with_capacity(2 + data.len() + blocks * 5 + 4);
    // Zlib header: CMF=0x78 (deflate, 32K window), FLG=0x01 (no dict, FCHECK passes mod 31).
    out.push(0x78);
    out.push(0x01);

    if data.is_empty() {
        out.push(1); // BFINAL=1, BTYPE=00 (stored)
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    } else {
        let mut offset = 0usize;
        while offset < data.len() {
            let end = (offset + MAX_STORED_BLOCK).min(data.len());
            let chunk = &data[offset..end];
            let is_final = u8::from(end == data.len());
            let len = chunk.len() as u16;
            let nlen = !len;
            out.push(is_final);
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&nlen.to_le_bytes());
            out.extend_from_slice(chunk);
            offset = end;
        }
    }

    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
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

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}
