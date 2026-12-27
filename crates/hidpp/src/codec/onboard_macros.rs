//! `OnboardProfiles` (`0x8100`) macro bytecode codec for `macro_format_id == 1`.

use domain::{DomainError, MacroStep};

use crate::codec::onboard_profiles::{
    update_sector_crc, verify_sector_crc, OnboardProfilesDescription, MAX_SECTOR_SIZE,
    MIN_WRITABLE_SECTOR_SIZE,
};

/// Verified `macro_format_id` supported by this bytecode codec.
pub const MACRO_FORMAT_V1: u8 = 1;

/// Macro bytecode opcode: delay `[0x40, ms_hi, ms_lo]`.
pub const OP_DELAY: u8 = 0x40;
/// Macro bytecode opcode: mouse button down `[0x41, bitmask_hi, bitmask_lo]`.
pub const OP_MOUSE_DOWN: u8 = 0x41;
/// Macro bytecode opcode: mouse button up `[0x42, bitmask_hi, bitmask_lo]`.
pub const OP_MOUSE_UP: u8 = 0x42;
/// Macro bytecode opcode: keyboard key press `[0x43, usage]`.
pub const OP_KEY_PRESS: u8 = 0x43;
/// Macro bytecode opcode: keyboard key release `[0x44, usage]`.
pub const OP_KEY_RELEASE: u8 = 0x44;
/// Macro bytecode opcode: consumer control down `[0x45, usage_hi, usage_lo]`.
pub const OP_CONSUMER_DOWN: u8 = 0x45;
/// Macro bytecode opcode: consumer control up `[0x46, usage_hi, usage_lo]`.
pub const OP_CONSUMER_UP: u8 = 0x46;
/// Macro bytecode end terminator (`0xFF`).
pub const OP_END: u8 = 0xFF;

/// Validates that `desc` and `sector` are safe for reading a `macro_format_id == 1` sector.
pub fn validate_macro_sector_read(
    desc: OnboardProfilesDescription,
    sector: u16,
) -> Result<(), DomainError> {
    if desc.macro_format_id != MACRO_FORMAT_V1 {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard macro format {} is unsupported (only format {MACRO_FORMAT_V1} is verified)",
                desc.macro_format_id
            ),
        });
    }
    if !desc.is_readable_sector_size() {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard sector size {} outside safe bounds",
                desc.sector_size
            ),
        });
    }
    validate_macro_sector_bounds(desc, sector)
}

/// Validates that `desc` and `sector` are safe for writing a `macro_format_id == 1` sector.
pub fn validate_macro_sector_write(
    desc: OnboardProfilesDescription,
    sector: u16,
) -> Result<(), DomainError> {
    if desc.memory_model_id != 1 || desc.macro_format_id != MACRO_FORMAT_V1 {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard macro format {} (memory_model={}) is not in the verified writable allow-list",
                desc.macro_format_id, desc.memory_model_id
            ),
        });
    }
    if !(MIN_WRITABLE_SECTOR_SIZE..=MAX_SECTOR_SIZE).contains(&desc.sector_size) {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard macro sector size {} outside safe writable bounds",
                desc.sector_size
            ),
        });
    }
    validate_macro_sector_bounds(desc, sector)
}

fn validate_macro_sector_bounds(
    desc: OnboardProfilesDescription,
    sector: u16,
) -> Result<(), DomainError> {
    if desc.profile_count == 0 || desc.sector_count == 0 {
        return Err(DomainError::ReadOnlyMode {
            reason: "onboard profile/sector counts are zero; refusing macro sector access".into(),
        });
    }
    let min_macro_sector = 1u16
        .checked_add(u16::from(desc.profile_count))
        .ok_or_else(|| DomainError::ReadOnlyMode {
            reason: "onboard macro sector index overflow".into(),
        })?;
    if sector < min_macro_sector || sector >= u16::from(desc.sector_count) {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "macro sector {sector} outside safe bounds {min_macro_sector}..{}",
                desc.sector_count
            ),
        });
    }
    Ok(())
}

/// Encodes validated [`MacroStep`] items into `macro_format_id == 1` bytecode ending with `0xFF`.
pub fn encode_macro_bytecode(steps: &[MacroStep]) -> Result<Vec<u8>, DomainError> {
    let mut out = Vec::with_capacity(steps.len() * 3 + 1);
    for &step in steps {
        match step {
            MacroStep::DelayMs(ms) => {
                let b = ms.to_be_bytes();
                out.extend_from_slice(&[OP_DELAY, b[0], b[1]]);
            }
            MacroStep::MouseDown(btn) => {
                let b = mouse_button_bitmask(btn)?.to_be_bytes();
                out.extend_from_slice(&[OP_MOUSE_DOWN, b[0], b[1]]);
            }
            MacroStep::MouseUp(btn) => {
                let b = mouse_button_bitmask(btn)?.to_be_bytes();
                out.extend_from_slice(&[OP_MOUSE_UP, b[0], b[1]]);
            }
            MacroStep::KeyDown(usage) => {
                out.extend_from_slice(&[OP_KEY_PRESS, usage]);
            }
            MacroStep::KeyUp(usage) => {
                out.extend_from_slice(&[OP_KEY_RELEASE, usage]);
            }
            MacroStep::ConsumerDown(usage) => {
                let b = usage.to_be_bytes();
                out.extend_from_slice(&[OP_CONSUMER_DOWN, b[0], b[1]]);
            }
            MacroStep::ConsumerUp(usage) => {
                let b = usage.to_be_bytes();
                out.extend_from_slice(&[OP_CONSUMER_UP, b[0], b[1]]);
            }
        }
    }
    out.push(OP_END);
    Ok(out)
}

/// Decodes `macro_format_id == 1` bytecode up to the required `0xFF` end terminator.
pub fn decode_macro_bytecode(data: &[u8]) -> Result<Vec<MacroStep>, DomainError> {
    let mut steps = Vec::new();
    let mut i = 0usize;
    while i < data.len() {
        let op = data[i];
        match op {
            OP_END => return Ok(steps),
            OP_DELAY => {
                let [hi, lo] = take_operands::<2>(data, i, op)?;
                steps.push(MacroStep::DelayMs(u16::from_be_bytes([hi, lo])));
                i += 3;
            }
            OP_MOUSE_DOWN => {
                let [hi, lo] = take_operands::<2>(data, i, op)?;
                let btn = mouse_button_from_bitmask(u16::from_be_bytes([hi, lo]))?;
                steps.push(MacroStep::MouseDown(btn));
                i += 3;
            }
            OP_MOUSE_UP => {
                let [hi, lo] = take_operands::<2>(data, i, op)?;
                let btn = mouse_button_from_bitmask(u16::from_be_bytes([hi, lo]))?;
                steps.push(MacroStep::MouseUp(btn));
                i += 3;
            }
            OP_KEY_PRESS => {
                let [usage] = take_operands::<1>(data, i, op)?;
                steps.push(MacroStep::KeyDown(usage));
                i += 2;
            }
            OP_KEY_RELEASE => {
                let [usage] = take_operands::<1>(data, i, op)?;
                steps.push(MacroStep::KeyUp(usage));
                i += 2;
            }
            OP_CONSUMER_DOWN => {
                let [hi, lo] = take_operands::<2>(data, i, op)?;
                steps.push(MacroStep::ConsumerDown(u16::from_be_bytes([hi, lo])));
                i += 3;
            }
            OP_CONSUMER_UP => {
                let [hi, lo] = take_operands::<2>(data, i, op)?;
                steps.push(MacroStep::ConsumerUp(u16::from_be_bytes([hi, lo])));
                i += 3;
            }
            other => {
                return Err(DomainError::InvalidPacket(format!(
                    "unknown 0x8100 macro opcode 0x{other:02X} at offset {i}"
                )));
            }
        }
    }
    Err(DomainError::InvalidPacket(
        "unterminated 0x8100 macro bytecode (missing 0xFF end marker)".into(),
    ))
}

/// Encodes macro steps into a full `desc.sector_size` sector with `0xFF` padding and CRC-16.
pub fn encode_macro_sector(
    desc: OnboardProfilesDescription,
    steps: &[MacroStep],
) -> Result<Vec<u8>, DomainError> {
    if desc.macro_format_id != MACRO_FORMAT_V1 {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard macro format {} is unsupported (only format {MACRO_FORMAT_V1} is verified)",
                desc.macro_format_id
            ),
        });
    }
    let sector_len = usize::from(desc.sector_size);
    if sector_len < 3 {
        return Err(DomainError::InvalidPacketLength {
            expected: 3,
            actual: sector_len,
        });
    }
    let bytecode = encode_macro_bytecode(steps)?;
    if bytecode.len() > sector_len - 2 {
        return Err(DomainError::Validation(format!(
            "macro bytecode ({} bytes) exceeds sector capacity ({} bytes)",
            bytecode.len(),
            sector_len - 2
        )));
    }
    let mut sector = vec![OP_END; sector_len];
    sector[..bytecode.len()].copy_from_slice(&bytecode);
    update_sector_crc(&mut sector)?;
    Ok(sector)
}

/// Verifies format and CRC-16/CCITT-FALSE, then decodes a full onboard macro sector.
pub fn decode_macro_sector(
    desc: OnboardProfilesDescription,
    raw: &[u8],
) -> Result<Vec<MacroStep>, DomainError> {
    if desc.macro_format_id != MACRO_FORMAT_V1 {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard macro format {} is unsupported (only format {MACRO_FORMAT_V1} is verified)",
                desc.macro_format_id
            ),
        });
    }
    let expected = usize::from(desc.sector_size);
    if raw.len() != expected || raw.len() < 3 {
        return Err(DomainError::InvalidPacketLength {
            expected,
            actual: raw.len(),
        });
    }
    if !verify_sector_crc(raw) {
        return Err(DomainError::ReadOnlyMode {
            reason: "onboard macro sector CRC-16/CCITT-FALSE verification failed".into(),
        });
    }
    decode_macro_bytecode(&raw[..raw.len() - 2])
}

/// Returns `true` when every byte of an onboard flash sector is erased (`0xFF`).
#[must_use]
pub fn is_erased_sector(raw: &[u8]) -> bool {
    !raw.is_empty() && raw.iter().all(|&b| b == OP_END)
}

fn take_operands<const N: usize>(
    data: &[u8],
    op_idx: usize,
    op: u8,
) -> Result<[u8; N], DomainError> {
    let end = op_idx + 1 + N;
    if end > data.len() {
        return Err(DomainError::InvalidPacket(format!(
            "truncated 0x8100 macro opcode 0x{op:02X} at offset {op_idx}"
        )));
    }
    let mut buf = [0u8; N];
    buf.copy_from_slice(&data[op_idx + 1..end]);
    Ok(buf)
}

fn mouse_button_bitmask(button_1based: u8) -> Result<u16, DomainError> {
    if !(1..=16).contains(&button_1based) {
        return Err(DomainError::Validation(format!(
            "macro mouse button index {button_1based} outside supported range 1..=16"
        )));
    }
    Ok(1u16 << (button_1based - 1))
}

fn mouse_button_from_bitmask(mask: u16) -> Result<u8, DomainError> {
    if mask.count_ones() != 1 {
        return Err(DomainError::InvalidPacket(format!(
            "invalid macro mouse button bitmask 0x{mask:04X}"
        )));
    }
    Ok(mask.trailing_zeros() as u8 + 1)
}
