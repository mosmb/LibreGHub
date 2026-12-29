//! Pure-Rust Windows HID report-length padding, slicing, and response matching.

use domain::DomainError;
use hidpp::packet::{HIDPP10_ERROR_INDEX, HIDPP_ERROR_INDEX};
use hidpp::{HidppPacket, ReportId};

use crate::collection_filter::is_hidpp_report_len;

/// Encodes a validated HID++ packet and zero-pads it to the exact Windows
/// `caps.OutputReportByteLength` required by `WriteFile`.
///
/// On 20-byte Long-only collections (such as Logitech LIGHTSPEED/Unifying receivers on
/// `UsagePage 0xFF00 / Usage 0x0002`), Windows `hidclass.sys` rejects `0x10` (`ReportId::Short`)
/// with `ERROR_INVALID_PARAMETER (87)`. When `output_report_len == 20` and the packet uses
/// `ReportId::Short`, byte 0 is promoted to `ReportId::Long` (`0x11`) with payload bytes `7..20`
/// zero-padded, which is valid for HID++ 2.0 devices on both Long-only and combined collections.
///
/// For `output_report_len == 64`, `ReportId::Short` and `ReportId::Long` are intentionally not
/// promoted to `ReportId::VeryLong` (`0x12`), because 64-byte-max collections may expose `0x11`
/// alongside `0x12` and not all HID++ 2.0 devices accept `0x12` for short/long commands.
pub fn encode_padded_output_report(
    packet: &HidppPacket,
    output_report_len: usize,
) -> Result<Vec<u8>, DomainError> {
    if !is_hidpp_report_len(output_report_len) {
        return Err(DomainError::InvalidPacket(format!(
            "unsupported Windows HID output report length: {output_report_len}"
        )));
    }
    let wire = packet.to_bytes();
    if wire.len() > output_report_len {
        return Err(DomainError::InvalidPacketLength {
            expected: output_report_len,
            actual: wire.len(),
        });
    }
    let mut padded = vec![0u8; output_report_len];
    padded[..wire.len()].copy_from_slice(&wire);
    if output_report_len == ReportId::Long.frame_len() && packet.report_id() == ReportId::Short {
        padded[0] = ReportId::Long.as_byte();
    }
    Ok(padded)
}

/// Validates a raw Windows `ReadFile` buffer and slices out the exact 7/20/64-byte HID++ frame.
pub fn decode_input_report(
    raw: &[u8],
    expected_input_len: usize,
) -> Result<HidppPacket, DomainError> {
    if !is_hidpp_report_len(expected_input_len) {
        return Err(DomainError::InvalidPacket(format!(
            "unsupported Windows HID input report length: {expected_input_len}"
        )));
    }
    if raw.len() != expected_input_len {
        return Err(DomainError::InvalidPacketLength {
            expected: expected_input_len,
            actual: raw.len(),
        });
    }
    let report_byte = *raw
        .first()
        .ok_or_else(|| DomainError::InvalidPacket("empty HID input report".into()))?;
    let report_id = ReportId::from_byte(report_byte)?;
    let frame_len = report_id.frame_len();
    if raw.len() < frame_len {
        return Err(DomainError::InvalidPacketLength {
            expected: frame_len,
            actual: raw.len(),
        });
    }
    HidppPacket::from_bytes(&raw[..frame_len])
}

/// Returns `true` when `candidate` is the direct reply or protocol error (`0xFF`/`0x8F`)
/// corresponding to `request`.
///
/// Unsolicited notifications (different device index, feature index, function ID, or
/// software ID) return `false` so callers discard them and keep reading until timeout.
#[must_use]
pub fn is_matching_response(request: &HidppPacket, candidate: &HidppPacket) -> bool {
    if candidate.device_index() != request.device_index() {
        return false;
    }

    let req_fn_sw = ((request.function_id() & 0x0F) << 4) | (request.software_id() & 0x0F);
    let cand_echo_index =
        ((candidate.function_id() & 0x0F) << 4) | (candidate.software_id() & 0x0F);

    if candidate.feature_index() == HIDPP_ERROR_INDEX {
        // HID++ 2.0 error: [report_id, dev_idx, 0xFF, offending_feature_idx, req_fn_sw, err_code, 0]
        return cand_echo_index == request.feature_index()
            && candidate.payload().first().copied() == Some(req_fn_sw);
    }

    if candidate.feature_index() == HIDPP10_ERROR_INDEX {
        // HID++ 1.0 error: [0x10, dev_idx, 0x8F, sub_id, address, err_code, 0]
        return cand_echo_index == request.feature_index()
            && candidate.payload().first().copied() == Some(req_fn_sw);
    }

    candidate.feature_index() == request.feature_index()
        && candidate.function_id() == request.function_id()
        && candidate.software_id() == request.software_id()
}

/// Default retry backoff delays (in milliseconds) for transient busy or wake-up HID++ errors.
pub const RETRY_BACKOFF_MS: [u64; 2] = [40, 80];

/// Returns `true` for busy HID++ error frames that warrant a short retry even during probing:
/// - HID++ 2.0 (`0xFF`) error `0x08` (`DEVICE_BUSY`)
/// - HID++ 1.0 (`0x8F`) error `0x07` (`BUSY`)
#[must_use]
pub fn is_busy_hidpp_error(packet: &HidppPacket) -> bool {
    let code = packet.payload().get(1).copied();
    match packet.feature_index() {
        HIDPP_ERROR_INDEX => code == Some(0x08),
        HIDPP10_ERROR_INDEX => code == Some(0x07),
        _ => false,
    }
}

/// Returns `true` for transient HID++ error frames that warrant a short retry during normal
/// idempotent exchanges: everything in [`is_busy_hidpp_error`], HID++ 1.0 (`0x8F`) error `0x09`
/// (`RESOURCE_ERROR`, emitted while waking a sleeping wireless peripheral), and HID++ 2.0
/// (`0xFF`) contention error `0x0B`.
#[must_use]
pub fn is_retryable_hidpp_error(packet: &HidppPacket) -> bool {
    let code = packet.payload().get(1).copied();
    is_busy_hidpp_error(packet)
        || (packet.feature_index() == HIDPP10_ERROR_INDEX && code == Some(0x09))
        || (packet.feature_index() == HIDPP_ERROR_INDEX && code == Some(0x0B))
}

/// Executes a HID++ exchange with up to `backoff_ms.len()` retries whenever `should_retry`
/// returns `true` for the received packet.
///
/// The attempt and sleep closures are injected so retry behavior is deterministically testable
/// without Windows handles or real timers.
pub fn exchange_with_retry_policy<F, P, S>(
    backoff_ms: &[u64],
    mut attempt: F,
    mut should_retry: P,
    mut sleep_ms: S,
) -> Result<HidppPacket, DomainError>
where
    F: FnMut() -> Result<HidppPacket, DomainError>,
    P: FnMut(&HidppPacket) -> bool,
    S: FnMut(u64),
{
    let mut response = attempt()?;
    for &delay in backoff_ms {
        if !should_retry(&response) {
            return Ok(response);
        }
        sleep_ms(delay);
        response = attempt()?;
    }
    Ok(response)
}

/// Executes a HID++ exchange with up to `backoff_ms.len()` retries on transient error packets
/// matched by [`is_retryable_hidpp_error`].
pub fn exchange_with_retries<F, S>(
    backoff_ms: &[u64],
    attempt: F,
    sleep_ms: S,
) -> Result<HidppPacket, DomainError>
where
    F: FnMut() -> Result<HidppPacket, DomainError>,
    S: FnMut(u64),
{
    exchange_with_retry_policy(backoff_ms, attempt, is_retryable_hidpp_error, sleep_ms)
}
