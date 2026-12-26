//! `ReportRate` (`0x8060`) and `ExtendedReportRate` (`0x8061`, up to 8 kHz) wire codecs.

use domain::{DomainError, PollingRate};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Encodes a `ReportRate::getReportRateList` (`0x8060` fn `0`) request.
pub fn encode_get_rate_list_8060(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x00,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes a `ReportRate::getReportRateList` (`0x8060` fn `0`) bitmask into supported rates.
///
/// Bit `n` (`0..8`) indicates that report interval `(n + 1)` ms is supported.
pub fn decode_rate_list_8060(packet: &HidppPacket) -> Result<Vec<PollingRate>, DomainError> {
    packet.check_error()?;
    let mask = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8060 rate list bitmask".into()))?;
    let mut rates = Vec::new();
    for (bit, rate) in [
        (0u8, PollingRate::Hz1000),
        (1u8, PollingRate::Hz500),
        (3u8, PollingRate::Hz250),
        (7u8, PollingRate::Hz125),
    ] {
        if (mask & (1u8 << bit)) != 0 {
            rates.push(rate);
        }
    }
    Ok(rates)
}

/// Encodes a `ReportRate::getReportRate` (`0x8060` fn `1`) request.
pub fn encode_get_rate_8060(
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

/// Decodes a `ReportRate` (`0x8060` fn `1`) response (interval in whole milliseconds).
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

/// Encodes a `ReportRate::setReportRate` (`0x8060` fn `2`) request (max 1000 Hz).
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
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[interval_ms],
    )
}

/// Converts a `0x8061` 1-byte rate index (`0..=6`) to [`PollingRate`].
pub fn rate_from_index_8061(index: u8) -> Result<PollingRate, DomainError> {
    match index {
        0 => Ok(PollingRate::Hz125),
        1 => Ok(PollingRate::Hz250),
        2 => Ok(PollingRate::Hz500),
        3 => Ok(PollingRate::Hz1000),
        4 => Ok(PollingRate::Hz2000),
        5 => Ok(PollingRate::Hz4000),
        6 => Ok(PollingRate::Hz8000),
        other => Err(DomainError::Validation(format!(
            "unsupported 0x8061 report rate index {other}"
        ))),
    }
}

/// Converts a [`PollingRate`] to its `0x8061` 1-byte rate index (`0..=6`).
#[must_use]
pub const fn rate_to_index_8061(rate: PollingRate) -> u8 {
    match rate {
        PollingRate::Hz125 => 0,
        PollingRate::Hz250 => 1,
        PollingRate::Hz500 => 2,
        PollingRate::Hz1000 => 3,
        PollingRate::Hz2000 => 4,
        PollingRate::Hz4000 => 5,
        PollingRate::Hz8000 => 6,
    }
}

/// Encodes an `ExtendedReportRate::getActualReportRateList` (`0x8061` fn `1`) request.
pub fn encode_get_rate_list_8061(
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

/// Decodes an `ExtendedReportRate::getActualReportRateList` (`0x8061` fn `1`) BE16 bitmask.
pub fn decode_rate_list_8061(packet: &HidppPacket) -> Result<Vec<PollingRate>, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "short 0x8061 rate list response".into(),
        ));
    }
    let mask = u16::from_be_bytes([p[0], p[1]]);
    let mut rates = Vec::new();
    for idx in 0u8..=6 {
        if (mask & (1u16 << idx)) != 0 {
            rates.push(rate_from_index_8061(idx)?);
        }
    }
    Ok(rates)
}

/// Encodes an `ExtendedReportRate::getReportRate` (`0x8061` fn `2`) request.
pub fn encode_get_rate_8061(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x02,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes an `ExtendedReportRate::getReportRate` (`0x8061` fn `2`) 1-byte rate index.
pub fn decode_rate_8061(packet: &HidppPacket) -> Result<PollingRate, DomainError> {
    packet.check_error()?;
    let index = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8061 rate index byte".into()))?;
    rate_from_index_8061(index)
}

/// Encodes an `ExtendedReportRate::setReportRate` (`0x8061` fn `3`) request.
pub fn encode_set_rate_8061(
    device_index: u8,
    feature_index: u8,
    rate: PollingRate,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[rate_to_index_8061(rate)],
    )
}
