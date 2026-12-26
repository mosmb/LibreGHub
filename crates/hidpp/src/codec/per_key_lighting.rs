//! `PerKeyLightingV2` (`0x8081`) per-key RGB LED wire codec (RAM-only).

use domain::{validate_key_code, DomainError, KeyLedColor, PerKeyLightingFrame, RgbColor};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Function `0x01`: set up to 4 individual `(key_code, r, g, b)` entries.
pub const FN_SET_KEYS_SMALL: u8 = 0x01;
/// Function `0x06`: set up to 13 keys sharing a single `(r, g, b)` color.
pub const FN_SET_KEYS_BIG: u8 = 0x06;
/// Function `0x07`: flush volatile RAM LED buffer to physical LEDs.
pub const FN_COMMIT: u8 = 0x07;
/// End-of-list terminator byte when a frame is not completely filled.
pub const KEY_LIST_TERMINATOR: u8 = 0xFF;
/// Maximum `(key_code, r, g, b)` tuples in a single fn `0x01` frame.
pub const MAX_SMALL_FRAME_KEYS: usize = 4;
/// Maximum keycodes sharing one color in a single fn `0x06` frame.
pub const MAX_BIG_FRAME_KEYS: usize = 13;

/// Scales an 8-bit color channel by a `0..=100` brightness percentage with rounding.
#[must_use]
pub const fn scale_channel(channel: u8, brightness: u8) -> u8 {
    ((channel as u16 * brightness as u16 + 50) / 100) as u8
}

/// Applies rounded brightness scaling (`0..=100`) to an [`RgbColor`].
#[must_use]
pub const fn scale_color(color: RgbColor, brightness: u8) -> RgbColor {
    if brightness >= 100 {
        color
    } else {
        RgbColor::new(
            scale_channel(color.r, brightness),
            scale_channel(color.g, brightness),
            scale_channel(color.b, brightness),
        )
    }
}

/// Encodes `PerKeyLightingV2` fn `0x01` (small frame: `1..=4` individual key colors).
///
/// Writes `0xFF` immediately after the final tuple when `entries.len() < 4` and zero-pads the rest.
pub fn encode_small_frame_8081(
    device_index: u8,
    feature_index: u8,
    entries: &[KeyLedColor],
) -> Result<HidppPacket, DomainError> {
    if entries.is_empty() || entries.len() > MAX_SMALL_FRAME_KEYS {
        return Err(DomainError::Validation(format!(
            "0x8081 small frame requires 1..={MAX_SMALL_FRAME_KEYS} entries, got {}",
            entries.len()
        )));
    }
    let mut payload = [0u8; 16];
    for (idx, entry) in entries.iter().enumerate() {
        validate_key_code(entry.key_code)?;
        let base = idx * 4;
        payload[base] = entry.key_code;
        payload[base + 1] = entry.color.r;
        payload[base + 2] = entry.color.g;
        payload[base + 3] = entry.color.b;
    }
    if entries.len() < MAX_SMALL_FRAME_KEYS {
        payload[entries.len() * 4] = KEY_LIST_TERMINATOR;
    }
    HidppPacket::new_exact(
        ReportId::Long,
        device_index,
        feature_index,
        FN_SET_KEYS_SMALL,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Encodes `PerKeyLightingV2` fn `0x06` (big frame: `1..=13` keys sharing one color).
///
/// Writes `0xFF` immediately after the final keycode when `keys.len() < 13` and zero-pads the rest.
pub fn encode_big_frame_8081(
    device_index: u8,
    feature_index: u8,
    color: RgbColor,
    keys: &[u8],
) -> Result<HidppPacket, DomainError> {
    if keys.is_empty() || keys.len() > MAX_BIG_FRAME_KEYS {
        return Err(DomainError::Validation(format!(
            "0x8081 big frame requires 1..={MAX_BIG_FRAME_KEYS} keys, got {}",
            keys.len()
        )));
    }
    let mut payload = [0u8; 16];
    payload[0] = color.r;
    payload[1] = color.g;
    payload[2] = color.b;
    for (idx, &key_code) in keys.iter().enumerate() {
        validate_key_code(key_code)?;
        payload[3 + idx] = key_code;
    }
    if keys.len() < MAX_BIG_FRAME_KEYS {
        payload[3 + keys.len()] = KEY_LIST_TERMINATOR;
    }
    HidppPacket::new_exact(
        ReportId::Long,
        device_index,
        feature_index,
        FN_SET_KEYS_BIG,
        DEFAULT_SOFTWARE_ID,
        &payload,
    )
}

/// Encodes `PerKeyLightingV2` fn `0x07` (commit / flush volatile RAM LED buffer).
pub fn encode_commit_8081(device_index: u8, feature_index: u8) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        FN_COMMIT,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Optimally packs a [`PerKeyLightingFrame`] into `0x8081` packets ending with fn `0x07`.
///
/// Applies rounded brightness scaling, deduplicates keys (last color wins), emits fn `0x06`
/// big frames (chunked by 13) for colors shared by `>= 2` keys, emits fn `0x01` little frames
/// (chunked by 4) for singleton colors, and always appends one fn `0x07` commit frame.
pub fn encode_per_key_frame_8081(
    device_index: u8,
    feature_index: u8,
    frame: &PerKeyLightingFrame,
) -> Result<Vec<HidppPacket>, DomainError> {
    if frame.brightness > 100 {
        return Err(DomainError::Validation(format!(
            "per-key lighting brightness {} exceeds 100%",
            frame.brightness
        )));
    }
    if frame.entries.is_empty() {
        return Err(DomainError::Validation(
            "per-key lighting frame cannot be empty".into(),
        ));
    }

    // Deduplicate keys (last color wins) preserving first-seen deterministic order.
    let mut slot_by_key = [usize::MAX; 256];
    let mut deduped: Vec<KeyLedColor> = Vec::with_capacity(frame.entries.len());
    for entry in &frame.entries {
        validate_key_code(entry.key_code)?;
        let scaled = scale_color(entry.color, frame.brightness);
        let slot = usize::from(entry.key_code);
        if slot_by_key[slot] != usize::MAX {
            deduped[slot_by_key[slot]].color = scaled;
        } else {
            slot_by_key[slot] = deduped.len();
            deduped.push(KeyLedColor {
                key_code: entry.key_code,
                color: scaled,
            });
        }
    }

    // Group keys sharing the same scaled RGB color in deterministic first-seen color order.
    let mut groups: Vec<(RgbColor, Vec<u8>)> = Vec::new();
    for entry in deduped {
        if let Some((_, keys)) = groups.iter_mut().find(|(c, _)| *c == entry.color) {
            keys.push(entry.key_code);
        } else {
            groups.push((entry.color, vec![entry.key_code]));
        }
    }

    let mut packets = Vec::new();
    let mut singletons = Vec::new();
    for (color, keys) in groups {
        if keys.len() >= 2 {
            for chunk in keys.chunks(MAX_BIG_FRAME_KEYS) {
                packets.push(encode_big_frame_8081(
                    device_index,
                    feature_index,
                    color,
                    chunk,
                )?);
            }
        } else if let Some(&key_code) = keys.first() {
            singletons.push(KeyLedColor { key_code, color });
        }
    }
    for chunk in singletons.chunks(MAX_SMALL_FRAME_KEYS) {
        packets.push(encode_small_frame_8081(device_index, feature_index, chunk)?);
    }
    packets.push(encode_commit_8081(device_index, feature_index)?);
    Ok(packets)
}
