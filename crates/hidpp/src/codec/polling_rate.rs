//! `ReportRate` (`0x8060`) and `ExtendedReportRate` (`0x8061`, up to 8 kHz) codecs.
//!
//! **Prototype note:** The `0x8061` (`ExtendedReportRate`) byte layout is a
//! mock-aligned prototype and must be validated against live Windows USB captures
//! in Unit 5 before enabling writes on real hardware.

use domain::{DomainError, PollingRate};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes a `ReportRate` (`0x8060` fn `1`) `getReportRate` request.
pub fn encode_get_rate_8060(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `ReportRate` (`0x8060`) response (interval in whole milliseconds).
pub fn decode_rate_8060(packet: &HidppPacket) -> Result<PollingRate, DomainError> {
    packet.check_error()?;
    let interval_ms = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8060 rate byte".into()))?;
    match interval_ms {
        8 => Ok(PollingRate::Hz125),
        4 => Ok(PollingRate::Hz250),
        2 => Ok(PollingRate::Hz500),
        1 => Ok(PollingRate::Hz1000),
        other => Err(DomainError::Validation(format!(
            "unsupported 0x8060 polling interval {other} ms"
        ))),
    }
}

/// Encodes a `ReportRate` (`0x8060` fn `2`) `setReportRate` request (max 1000 Hz).
pub fn encode_set_rate_8060(
    device_index: u8,
    feature_index: u8,
    rate: PollingRate,
) -> Result<HidppPacket, DomainError> {
    let interval_ms = match rate {
        PollingRate::Hz125 => 8,
        PollingRate::Hz250 => 4,
        PollingRate::Hz500 => 2,
        PollingRate::Hz1000 => 1,
        high => {
            return Err(DomainError::UnsupportedFeature(format!(
                "{high} requires extended report rate feature 0x8061"
            )))
        }
    };
    HidppPacket::new(
        ReportId::Short,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[interval_ms],
    )
}

/// Encodes an `ExtendedReportRate` (`0x8061` fn `1`) `getReportRate` request.
pub fn encode_get_rate_8061(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes an `ExtendedReportRate` (`0x8061`) response (interval in microseconds as big-endian `u16`).
pub fn decode_rate_8061(packet: &HidppPacket) -> Result<PollingRate, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "short 0x8061 rate response".into(),
        ));
    }
    let interval_us = u16::from_be_bytes([p[0], p[1]]);
    match interval_us {
        8000 => Ok(PollingRate::Hz125),
        4000 => Ok(PollingRate::Hz250),
        2000 => Ok(PollingRate::Hz500),
        1000 => Ok(PollingRate::Hz1000),
        500 => Ok(PollingRate::Hz2000),
        250 => Ok(PollingRate::Hz4000),
        125 => Ok(PollingRate::Hz8000),
        other => Err(DomainError::Validation(format!(
            "unsupported 0x8061 report interval {other} us"
        ))),
    }
}

/// Encodes an `ExtendedReportRate` (`0x8061` fn `2`) `setReportRate` request (125 Hz ..= 8000 Hz).
pub fn encode_set_rate_8061(
    device_index: u8,
    feature_index: u8,
    rate: PollingRate,
) -> Result<HidppPacket, DomainError> {
    let interval = rate.interval_us().to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[interval[0], interval[1]],
    )
}
