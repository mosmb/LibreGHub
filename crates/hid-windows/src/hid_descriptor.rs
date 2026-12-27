//! Pure-Rust USB HID 1.11 Report Descriptor parser for Logitech HID++ vendor collections.
//!
//! Zero `unsafe` code. Enforces a strict descriptor size cap, checked bit arithmetic, and
//! rejects malformed, truncated, or Generic Desktop (`0x01`) collections.

use std::collections::BTreeMap;

use domain::DomainError;

use crate::collection_filter::{is_hidpp_report_len, is_hidpp_usage_page, HidReportCaps};

/// Maximum accepted USB HID Report Descriptor size in bytes.
pub const MAX_DESCRIPTOR_BYTES: usize = 4096;

/// Maximum nested Global `Push`/`Pop` stack depth accepted while parsing.
const MAX_STATE_STACK_DEPTH: usize = 16;

/// Maximum nested `Collection`/`End Collection` depth accepted while parsing.
const MAX_COLLECTION_DEPTH: usize = 32;

const ITEM_TYPE_MAIN: u8 = 0;
const ITEM_TYPE_GLOBAL: u8 = 1;
const ITEM_TYPE_LOCAL: u8 = 2;

const MAIN_TAG_INPUT: u8 = 0x08;
const MAIN_TAG_OUTPUT: u8 = 0x09;
const MAIN_TAG_COLLECTION: u8 = 0x0A;
const MAIN_TAG_FEATURE: u8 = 0x0B;
const MAIN_TAG_END_COLLECTION: u8 = 0x0C;

const GLOBAL_TAG_USAGE_PAGE: u8 = 0x00;
const GLOBAL_TAG_REPORT_SIZE: u8 = 0x07;
const GLOBAL_TAG_REPORT_ID: u8 = 0x08;
const GLOBAL_TAG_REPORT_COUNT: u8 = 0x09;
const GLOBAL_TAG_PUSH: u8 = 0x0A;
const GLOBAL_TAG_POP: u8 = 0x0B;

const LOCAL_TAG_USAGE: u8 = 0x00;

const LONG_ITEM_PREFIX: u8 = 0xFE;

#[derive(Clone, Copy, Default)]
struct GlobalState {
    usage_page: u16,
    report_size: u32,
    report_id: u8,
    report_count: u32,
}

#[derive(Default)]
struct ReportBitTotals {
    input_bits: u32,
    output_bits: u32,
    feature_bits: u32,
}

struct TopLevelCollection {
    usage_page: u16,
    usage: u16,
    reports: BTreeMap<u8, ReportBitTotals>,
}

/// Parses a raw USB HID Report Descriptor and returns matching vendor HID++
/// (`0xFF00` / `0xFF43`) report capabilities with exact byte lengths (including the 1-byte
/// report ID prefix whenever `Report ID` items are used).
pub fn parse_hidpp_report_caps(descriptor: &[u8]) -> Result<Vec<HidReportCaps>, DomainError> {
    let entries = parse_hidpp_report_caps_with_ids(descriptor)?;
    Ok(entries.into_iter().map(|(_, caps)| caps).collect())
}

/// Same as [`parse_hidpp_report_caps`], preserving each report's ID byte (`0` when unnumbered).
pub fn parse_hidpp_report_caps_with_ids(
    descriptor: &[u8],
) -> Result<Vec<(u8, HidReportCaps)>, DomainError> {
    let collections = parse_top_level_collections(descriptor)?;
    let mut results = Vec::new();

    for collection in collections {
        if !is_hidpp_usage_page(collection.usage_page) {
            continue;
        }
        for (report_id, totals) in collection.reports {
            let prefix_len = usize::from(report_id != 0);
            let input_len = bits_to_report_len(totals.input_bits, prefix_len)?;
            let output_len = bits_to_report_len(totals.output_bits, prefix_len)?;
            let feature_len = bits_to_report_len(totals.feature_bits, prefix_len)?;

            if is_hidpp_report_len(input_len) && is_hidpp_report_len(output_len) {
                results.push((
                    report_id,
                    HidReportCaps {
                        usage_page: collection.usage_page,
                        usage: collection.usage,
                        input_report_len: input_len,
                        output_report_len: output_len,
                        feature_report_len: feature_len,
                    },
                ));
            }
        }
    }

    Ok(results)
}

fn bits_to_report_len(bits: u32, prefix_len: usize) -> Result<usize, DomainError> {
    if bits == 0 {
        return Ok(0);
    }
    let payload_bytes = usize::try_from(bits.div_ceil(8))
        .map_err(|_| DomainError::InvalidPacket("HID report bit length overflow".into()))?;
    payload_bytes
        .checked_add(prefix_len)
        .ok_or_else(|| DomainError::InvalidPacket("HID report byte length overflow".into()))
}

fn parse_top_level_collections(descriptor: &[u8]) -> Result<Vec<TopLevelCollection>, DomainError> {
    if descriptor.is_empty() {
        return Err(DomainError::InvalidPacket(
            "HID report descriptor is empty".into(),
        ));
    }
    if descriptor.len() > MAX_DESCRIPTOR_BYTES {
        return Err(DomainError::InvalidPacket(format!(
            "HID report descriptor exceeds {MAX_DESCRIPTOR_BYTES} bytes ({})",
            descriptor.len()
        )));
    }

    let mut pos = 0usize;
    let mut global = GlobalState::default();
    let mut state_stack: Vec<GlobalState> = Vec::new();
    let mut local_usages: Vec<u16> = Vec::new();
    let mut collection_depth = 0usize;
    let mut current: Option<TopLevelCollection> = None;
    let mut finished = Vec::new();

    while pos < descriptor.len() {
        let prefix = descriptor[pos];
        pos += 1;

        if prefix == LONG_ITEM_PREFIX {
            if pos + 2 > descriptor.len() {
                return Err(DomainError::InvalidPacket(
                    "truncated long item header in HID report descriptor".into(),
                ));
            }
            let data_len = usize::from(descriptor[pos]);
            pos += 2;
            if pos + data_len > descriptor.len() {
                return Err(DomainError::InvalidPacket(
                    "truncated long item payload in HID report descriptor".into(),
                ));
            }
            pos += data_len;
            continue;
        }

        let size_code = prefix & 0x03;
        let data_len = match size_code {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        let item_type = (prefix >> 2) & 0x03;
        let tag = (prefix >> 4) & 0x0F;

        if pos + data_len > descriptor.len() {
            return Err(DomainError::InvalidPacket(
                "truncated short item in HID report descriptor".into(),
            ));
        }
        let value = read_le_u32(&descriptor[pos..pos + data_len]);
        pos += data_len;

        match item_type {
            ITEM_TYPE_GLOBAL => match tag {
                GLOBAL_TAG_USAGE_PAGE => {
                    global.usage_page = (value & 0xFFFF) as u16;
                }
                GLOBAL_TAG_REPORT_SIZE => {
                    global.report_size = value;
                }
                GLOBAL_TAG_REPORT_ID => {
                    if value == 0 || value > 0xFF {
                        return Err(DomainError::InvalidPacket(format!(
                            "invalid HID Report ID: {value}"
                        )));
                    }
                    global.report_id = value as u8;
                }
                GLOBAL_TAG_REPORT_COUNT => {
                    global.report_count = value;
                }
                GLOBAL_TAG_PUSH => {
                    if state_stack.len() >= MAX_STATE_STACK_DEPTH {
                        return Err(DomainError::InvalidPacket(
                            "HID report descriptor Push stack overflow".into(),
                        ));
                    }
                    state_stack.push(global);
                }
                GLOBAL_TAG_POP => {
                    global = state_stack.pop().ok_or_else(|| {
                        DomainError::InvalidPacket(
                            "HID report descriptor Pop stack underflow".into(),
                        )
                    })?;
                }
                _ => {}
            },
            ITEM_TYPE_LOCAL => {
                if tag == LOCAL_TAG_USAGE {
                    local_usages.push((value & 0xFFFF) as u16);
                }
            }
            ITEM_TYPE_MAIN => {
                match tag {
                    MAIN_TAG_COLLECTION => {
                        if collection_depth >= MAX_COLLECTION_DEPTH {
                            return Err(DomainError::InvalidPacket(
                                "HID report descriptor collection nesting too deep".into(),
                            ));
                        }
                        if collection_depth == 0 {
                            let usage = local_usages.first().copied().unwrap_or(0);
                            current = Some(TopLevelCollection {
                                usage_page: global.usage_page,
                                usage,
                                reports: BTreeMap::new(),
                            });
                        }
                        collection_depth += 1;
                    }
                    MAIN_TAG_END_COLLECTION => {
                        if collection_depth == 0 {
                            return Err(DomainError::InvalidPacket(
                                "unmatched End Collection in HID report descriptor".into(),
                            ));
                        }
                        collection_depth -= 1;
                        if collection_depth == 0 {
                            if let Some(col) = current.take() {
                                finished.push(col);
                            }
                        }
                    }
                    MAIN_TAG_INPUT | MAIN_TAG_OUTPUT | MAIN_TAG_FEATURE => {
                        if let Some(col) = current.as_mut() {
                            let item_bits = global
                                .report_size
                                .checked_mul(global.report_count)
                                .ok_or_else(|| {
                                    DomainError::InvalidPacket(
                                        "HID report item bit size overflow".into(),
                                    )
                                })?;
                            let entry = col.reports.entry(global.report_id).or_default();
                            let target = match tag {
                                MAIN_TAG_INPUT => &mut entry.input_bits,
                                MAIN_TAG_OUTPUT => &mut entry.output_bits,
                                _ => &mut entry.feature_bits,
                            };
                            *target = target.checked_add(item_bits).ok_or_else(|| {
                                DomainError::InvalidPacket(
                                    "HID report cumulative bit size overflow".into(),
                                )
                            })?;
                        }
                    }
                    _ => {}
                }
                local_usages.clear();
            }
            _ => {
                return Err(DomainError::InvalidPacket(
                    "reserved item type in HID report descriptor".into(),
                ));
            }
        }
    }

    if collection_depth != 0 {
        return Err(DomainError::InvalidPacket(
            "unclosed Collection in HID report descriptor".into(),
        ));
    }

    Ok(finished)
}

fn read_le_u32(slice: &[u8]) -> u32 {
    let mut out = 0u32;
    for (idx, &byte) in slice.iter().enumerate() {
        out |= u32::from(byte) << (idx * 8);
    }
    out
}
