//! `OnboardProfiles` (`0x8100`) sector-based flash protocol codec with CRC-16/CCITT-FALSE.

use domain::{DomainError, DpiConfig, DpiStage, OnboardProfile, PollingRate};

use crate::packet::DEFAULT_SOFTWARE_ID;
use crate::{HidppPacket, ReportId};

/// Verified writable `profile_format_id`: G900 / G PRO X family (`256`-byte sectors).
pub const PROFILE_FORMAT_G900: u8 = 3;
/// Verified writable `profile_format_id`: G502 X family (`256`-byte sectors).
pub const PROFILE_FORMAT_G502X: u8 = 5;
/// Read-only `profile_format_id`: G915 keyboard family (raw writes fail closed).
pub const PROFILE_FORMAT_G915: u8 = 4;

/// Minimum supported sector size for verified onboard profile writes.
pub const MIN_WRITABLE_SECTOR_SIZE: u16 = 256;
/// Maximum supported sector size for onboard profile reads/writes.
pub const MAX_SECTOR_SIZE: u16 = 4096;
/// Minimum sector size allowed for chunked `memoryRead` requests.
pub const MIN_READ_SECTOR_SIZE: u16 = 16;

/// Onboard memory operating mode (`0x8100` fn `1` / fn `2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum OnboardMode {
    /// Device executes profiles stored in onboard flash.
    Onboard = 0x01,
    /// Host software controls device behavior directly.
    Host = 0x02,
}

impl OnboardMode {
    /// Decodes a raw mode byte returned by `getOnboardMode` (`0x8100` fn `2`).
    pub fn from_byte(raw: u8) -> Result<Self, DomainError> {
        match raw {
            0x01 => Ok(Self::Onboard),
            0x02 => Ok(Self::Host),
            other => Err(DomainError::InvalidPacket(format!(
                "unrecognized 0x8100 onboard mode 0x{other:02X}"
            ))),
        }
    }
}

/// Hardware descriptor returned by `OnboardProfiles::getProfilesDescription` (`0x8100` fn `0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnboardProfilesDescription {
    /// Memory model identifier (`p[0]`).
    pub memory_model_id: u8,
    /// Profile layout format identifier (`p[1]`: `1`=G402, `2`=G303, `3`=G900/G PRO X, `4`=G915, `5`=G502X).
    pub profile_format_id: u8,
    /// Macro layout format identifier (`p[2]`).
    pub macro_format_id: u8,
    /// Total onboard profile slots (`p[3]`).
    pub profile_count: u8,
    /// Out-of-box default profile count (`p[4]`).
    pub profile_count_oob: u8,
    /// Number of programmable buttons in the profile format (`p[5]`).
    pub button_count: u8,
    /// Total flash sectors reported by the device (`p[6]`).
    pub sector_count: u8,
    /// Byte size of each flash sector (`BE16 p[7..9]`).
    pub sector_size: u16,
    /// Keyboard/mouse mechanical layout byte (`p[9]`).
    pub mechanical_layout: u8,
    /// Additional firmware capability flags (`p[10]`).
    pub various_info: u8,
}

impl OnboardProfilesDescription {
    /// Returns `true` only for verified writable profile formats, memory model `1`, and safe sector sizes.
    #[must_use]
    pub const fn is_writable_format(&self) -> bool {
        self.memory_model_id == 1
            && matches!(
                self.profile_format_id,
                PROFILE_FORMAT_G900 | PROFILE_FORMAT_G502X
            )
            && self.sector_size >= MIN_WRITABLE_SECTOR_SIZE
            && self.sector_size <= MAX_SECTOR_SIZE
    }

    /// Returns `true` when `sector_size` is valid for chunked `memoryRead` operations.
    #[must_use]
    pub const fn is_readable_sector_size(&self) -> bool {
        self.sector_size >= MIN_READ_SECTOR_SIZE && self.sector_size <= MAX_SECTOR_SIZE
    }

    /// Validates that `slot` maps strictly to an in-bounds user profile sector (`1..sector_count`).
    pub fn validate_profile_sector(&self, slot: u8) -> Result<u16, DomainError> {
        if self.profile_count == 0 || self.sector_count == 0 {
            return Err(DomainError::ReadOnlyMode {
                reason: "onboard profile/sector counts are zero; refusing sector access".into(),
            });
        }
        if slot >= self.profile_count {
            return Err(DomainError::Validation(format!(
                "onboard slot {slot} outside profile_count {}",
                self.profile_count
            )));
        }
        let sector = 0x0001u16
            .checked_add(u16::from(slot))
            .ok_or_else(|| DomainError::Validation("onboard slot overflow".into()))?;
        if sector >= u16::from(self.sector_count) {
            return Err(DomainError::Validation(format!(
                "onboard slot {slot} maps to sector {sector} beyond sector_count {}",
                self.sector_count
            )));
        }
        Ok(sector)
    }
}

/// Computes CRC-16/CCITT-FALSE (`poly=0x1021`, `init=0xFFFF`, no reflect, no final XOR).
#[must_use]
pub fn crc16_ccitt_false(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Verifies that the trailing big-endian CRC-16/CCITT-FALSE matches `sector[..len-2]`.
#[must_use]
pub fn verify_sector_crc(sector: &[u8]) -> bool {
    if sector.len() < 2 {
        return false;
    }
    let body_len = sector.len() - 2;
    let stored = u16::from_be_bytes([sector[body_len], sector[body_len + 1]]);
    crc16_ccitt_false(&sector[..body_len]) == stored
}

/// Recomputes and writes the trailing big-endian CRC-16/CCITT-FALSE into `sector`.
pub fn update_sector_crc(sector: &mut [u8]) -> Result<(), DomainError> {
    if sector.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "onboard sector shorter than 2-byte CRC trailer".into(),
        ));
    }
    let body_len = sector.len() - 2;
    let crc = crc16_ccitt_false(&sector[..body_len]);
    let bytes = crc.to_be_bytes();
    sector[body_len] = bytes[0];
    sector[body_len + 1] = bytes[1];
    Ok(())
}

/// Encodes `getProfilesDescription` (`0x8100` fn `0`).
pub fn encode_get_description(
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

/// Decodes `getProfilesDescription` (`0x8100` fn `0`).
pub fn decode_description(packet: &HidppPacket) -> Result<OnboardProfilesDescription, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 11 {
        return Err(DomainError::InvalidPacket(
            "short 0x8100 getProfilesDescription response".into(),
        ));
    }
    Ok(OnboardProfilesDescription {
        memory_model_id: p[0],
        profile_format_id: p[1],
        macro_format_id: p[2],
        profile_count: p[3],
        profile_count_oob: p[4],
        button_count: p[5],
        sector_count: p[6],
        sector_size: u16::from_be_bytes([p[7], p[8]]),
        mechanical_layout: p[9],
        various_info: p[10],
    })
}

/// Encodes `setOnboardMode` (`0x8100` fn `1`).
pub fn encode_set_onboard_mode(
    device_index: u8,
    feature_index: u8,
    mode: OnboardMode,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x01,
        DEFAULT_SOFTWARE_ID,
        &[mode as u8],
    )
}

/// Encodes `getOnboardMode` (`0x8100` fn `2`).
pub fn encode_get_onboard_mode(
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

/// Decodes `getOnboardMode` (`0x8100` fn `2`).
pub fn decode_onboard_mode(packet: &HidppPacket) -> Result<OnboardMode, DomainError> {
    packet.check_error()?;
    let raw = packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8100 onboard mode byte".into()))?;
    OnboardMode::from_byte(raw)
}

/// Encodes `setCurrentProfile` (`0x8100` fn `3`).
pub fn encode_set_current_profile(
    device_index: u8,
    feature_index: u8,
    sector: u16,
) -> Result<HidppPacket, DomainError> {
    let s = sector.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x03,
        DEFAULT_SOFTWARE_ID,
        &[s[0], s[1]],
    )
}

/// Encodes `getCurrentProfile` (`0x8100` fn `4`).
pub fn encode_get_current_profile(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x04,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes `getCurrentProfile` (`0x8100` fn `4`) into the active sector number.
pub fn decode_current_profile(packet: &HidppPacket) -> Result<u16, DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 2 {
        return Err(DomainError::InvalidPacket(
            "short 0x8100 getCurrentProfile response".into(),
        ));
    }
    Ok(u16::from_be_bytes([p[0], p[1]]))
}

/// Encodes `memoryRead` (`0x8100` fn `5`) for one 16-byte chunk at `(sector, offset)`.
pub fn encode_memory_read(
    device_index: u8,
    feature_index: u8,
    sector: u16,
    offset: u16,
) -> Result<HidppPacket, DomainError> {
    let s = sector.to_be_bytes();
    let o = offset.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x05,
        DEFAULT_SOFTWARE_ID,
        &[s[0], s[1], o[0], o[1]],
    )
}

/// Decodes one 16-byte chunk returned by `memoryRead` (`0x8100` fn `5`).
pub fn decode_memory_read_chunk(packet: &HidppPacket) -> Result<[u8; 16], DomainError> {
    packet.check_error()?;
    let p = packet.payload();
    if p.len() < 16 {
        return Err(DomainError::InvalidPacket(
            "short 0x8100 memoryRead chunk".into(),
        ));
    }
    let mut chunk = [0u8; 16];
    chunk.copy_from_slice(&p[..16]);
    Ok(chunk)
}

/// Encodes `memoryAddrWrite` (`0x8100` fn `6`).
pub fn encode_memory_addr_write(
    device_index: u8,
    feature_index: u8,
    sector: u16,
    offset: u16,
    count: u16,
) -> Result<HidppPacket, DomainError> {
    let s = sector.to_be_bytes();
    let o = offset.to_be_bytes();
    let c = count.to_be_bytes();
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x06,
        DEFAULT_SOFTWARE_ID,
        &[s[0], s[1], o[0], o[1], c[0], c[1]],
    )
}

/// Encodes one 16-byte `memoryWrite` (`0x8100` fn `7`) packet.
pub fn encode_memory_write(
    device_index: u8,
    feature_index: u8,
    chunk: &[u8; 16],
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new_exact(
        ReportId::Long,
        device_index,
        feature_index,
        0x07,
        DEFAULT_SOFTWARE_ID,
        chunk,
    )
}

/// Encodes `memoryWriteEnd` (`0x8100` fn `8`).
pub fn encode_memory_write_end(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x08,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Encodes `getCurrentDpiIndex` (`0x8100` fn `0x0B`).
pub fn encode_get_current_dpi_index(
    device_index: u8,
    feature_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x0B,
        DEFAULT_SOFTWARE_ID,
        &[],
    )
}

/// Decodes `getCurrentDpiIndex` (`0x8100` fn `0x0B`).
pub fn decode_current_dpi_index(packet: &HidppPacket) -> Result<u8, DomainError> {
    packet.check_error()?;
    packet
        .payload()
        .first()
        .copied()
        .ok_or_else(|| DomainError::InvalidPacket("missing 0x8100 DPI index byte".into()))
}

/// Encodes `setCurrentDpiIndex` (`0x8100` fn `0x0C`).
pub fn encode_set_current_dpi_index(
    device_index: u8,
    feature_index: u8,
    dpi_index: u8,
) -> Result<HidppPacket, DomainError> {
    HidppPacket::new(
        ReportId::Long,
        device_index,
        feature_index,
        0x0C,
        DEFAULT_SOFTWARE_ID,
        &[dpi_index],
    )
}

/// Parses verified profile sector bytes (`profile_format_id` `3` or `5`) into an [`OnboardProfile`].
///
/// When CRC validation fails or the format is unrecognized, this returns a metadata-only profile
/// without guessing unverified DPI or report-rate byte offsets.
#[must_use]
pub fn decode_profile_sector(
    slot: u8,
    desc: OnboardProfilesDescription,
    raw: &[u8],
) -> OnboardProfile {
    let mut profile = OnboardProfile::new(slot, format!("Onboard Slot {}", slot + 1));
    if !desc.is_writable_format() || raw.len() < 15 || !verify_sector_crc(raw) {
        return profile;
    }
    profile.polling_rate = match raw[0] {
        8 => Some(PollingRate::Hz125),
        4 => Some(PollingRate::Hz250),
        2 => Some(PollingRate::Hz500),
        1 => Some(PollingRate::Hz1000),
        _ => None,
    };
    let default_dpi_idx = raw[1];
    let mut stages = Vec::new();
    for i in 0..DpiConfig::MAX_STAGES {
        let base = 3 + i * 2;
        let dpi_val = u16::from_le_bytes([raw[base], raw[base + 1]]);
        if (DpiStage::MIN_DPI..=DpiStage::MAX_DPI).contains(&dpi_val) {
            if let Ok(stage) = DpiStage::symmetric(i as u8, dpi_val) {
                stages.push(stage);
            }
        }
    }
    if !stages.is_empty() {
        let active_stage = if stages.iter().any(|s| s.index == default_dpi_idx) {
            default_dpi_idx
        } else {
            stages[0].index
        };
        profile.dpi = DpiConfig::new(active_stage, stages).ok();
    }
    profile
}

/// Patches ONLY verified fields in a copy of an existing profile sector and recomputes its CRC.
///
/// Every unmapped byte in `existing_raw` is preserved verbatim.
pub fn patch_profile_sector(
    desc: OnboardProfilesDescription,
    existing_raw: &[u8],
    profile: &OnboardProfile,
) -> Result<Vec<u8>, DomainError> {
    if !desc.is_writable_format() {
        return Err(DomainError::ReadOnlyMode {
            reason: format!(
                "onboard profile format {} (sector_size={}) is not in the verified writable allow-list",
                desc.profile_format_id, desc.sector_size
            ),
        });
    }
    if existing_raw.len() != usize::from(desc.sector_size) || existing_raw.len() < 15 {
        return Err(DomainError::InvalidPacketLength {
            expected: usize::from(desc.sector_size),
            actual: existing_raw.len(),
        });
    }
    if !verify_sector_crc(existing_raw) {
        return Err(DomainError::ReadOnlyMode {
            reason: "existing onboard profile sector CRC-16/CCITT-FALSE verification failed"
                .to_string(),
        });
    }

    let mut next = existing_raw.to_vec();
    if let Some(rate) = profile.polling_rate {
        next[0] = match rate {
            PollingRate::Hz125 => 8,
            PollingRate::Hz250 => 4,
            PollingRate::Hz500 => 2,
            PollingRate::Hz1000 => 1,
            // High-speed rates (>1000 Hz) are applied via 0x8061 after sector write;
            // keep the onboard ms base field at 1 ms.
            PollingRate::Hz2000 | PollingRate::Hz4000 | PollingRate::Hz8000 => 1,
        };
    }
    if let Some(dpi) = &profile.dpi {
        next[1] = dpi.active_stage.min(DpiStage::MAX_INDEX);
        for stage in &dpi.stages {
            if usize::from(stage.index) < DpiConfig::MAX_STAGES {
                let base = 3 + usize::from(stage.index) * 2;
                let le = stage.x.to_le_bytes();
                next[base] = le[0];
                next[base + 1] = le[1];
            }
        }
    }
    update_sector_crc(&mut next)?;
    Ok(next)
}

/// Formats raw onboard bytes as lowercase hexadecimal.
#[must_use]
pub fn to_lower_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc16_ccitt_false_matches_standard_test_vector() {
        assert_eq!(crc16_ccitt_false(b"123456789"), 0x29B1);
    }

    #[test]
    fn decode_memory_read_chunk_rejects_short_report() {
        let short_pkt =
            HidppPacket::new(ReportId::Short, 0x01, 0x05, 0x05, 0x0A, &[0, 1, 2]).expect("short");
        assert!(matches!(
            decode_memory_read_chunk(&short_pkt),
            Err(DomainError::InvalidPacket(_))
        ));
    }
}
