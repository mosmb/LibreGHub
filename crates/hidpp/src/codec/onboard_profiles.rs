//! `OnboardProfiles` (`0x8100`) sector-based flash protocol codec with CRC-16/CCITT-FALSE.

use domain::{
    ButtonAction, ButtonMapping, DomainError, DpiConfig, DpiStage, OnboardProfile, PollingRate,
};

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

/// Byte offset of the 16-entry button binding table in G900/G502X profile sectors.
pub const BUTTONS_OFFSET: usize = 32;
/// Byte width of a single onboard button binding entry.
pub const BUTTON_ENTRY_SIZE: usize = 4;
/// Maximum button binding slots encoded inside `32..96`.
pub const MAX_BUTTON_SLOTS: usize = 16;
/// Exclusive end offset of the 16-entry button binding table.
pub const BUTTONS_END: usize = BUTTONS_OFFSET + BUTTON_ENTRY_SIZE * MAX_BUTTON_SLOTS;

/// Special function code: next DPI stage.
pub const SPECIAL_NEXT_DPI: u8 = 0x03;
/// Special function code: previous DPI stage.
pub const SPECIAL_PREV_DPI: u8 = 0x04;
/// Special function code: cycle DPI stages.
pub const SPECIAL_CYCLE_DPI: u8 = 0x05;
/// Special function code: default DPI stage.
pub const SPECIAL_DEFAULT_DPI: u8 = 0x06;
/// Special function code: DPI shift while held.
pub const SPECIAL_DPI_SHIFT: u8 = 0x07;
/// Special function code: next onboard profile.
pub const SPECIAL_NEXT_PROFILE: u8 = 0x08;
/// Special function code: previous onboard profile.
pub const SPECIAL_PREV_PROFILE: u8 = 0x09;
/// Special function code: cycle onboard profiles.
pub const SPECIAL_CYCLE_PROFILE: u8 = 0x0A;
/// Special function code: G-Shift layer.
pub const SPECIAL_G_SHIFT: u8 = 0x0B;

/// Verified 4-byte button binding entry stored at sector offsets `32..96` (`0x8100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardButtonBinding {
    /// Mouse button bitmask `[0x80, 0x01, bitmask_hi, bitmask_lo]`.
    MouseButton(u16),
    /// Keyboard modifier + HID usage `[0x80, 0x02, modifiers, usage]`.
    KeyCombo {
        /// Modifier bitmask (`0x01` Ctrl, `0x02` Shift, `0x04` Alt, `0x08` Meta).
        modifiers: u8,
        /// USB HID Usage Page `0x07` keycode.
        usage: u8,
    },
    /// Consumer/Media control usage `[0x80, 0x03, usage_hi, usage_lo]`.
    ConsumerControl(u16),
    /// Special Logitech function `[0x90, special_code, 0x00, profile]`.
    Special {
        /// Special code (`0x03..=0x0B`).
        code: u8,
        /// Target profile byte (`0x00` when unused).
        profile: u8,
    },
    /// Onboard macro pointer `[0x00, page, 0x00, offset]`.
    MacroPointer {
        /// Macro sector page byte.
        page: u8,
        /// Byte offset inside the macro page.
        offset: u8,
    },
    /// Disabled control `[0xFF, 0x00, 0x00, 0x00]`.
    Disabled,
}

/// Encodes an [`OnboardButtonBinding`] into its exact 4-byte `0x8100` wire representation.
pub fn encode_button_binding(binding: OnboardButtonBinding) -> Result<[u8; 4], DomainError> {
    match binding {
        OnboardButtonBinding::MouseButton(mask) => {
            if mask == 0 {
                return Err(DomainError::Validation(
                    "onboard mouse button bitmask must be non-zero".into(),
                ));
            }
            let b = mask.to_be_bytes();
            Ok([0x80, 0x01, b[0], b[1]])
        }
        OnboardButtonBinding::KeyCombo { modifiers, usage } => Ok([0x80, 0x02, modifiers, usage]),
        OnboardButtonBinding::ConsumerControl(usage) => {
            let b = usage.to_be_bytes();
            Ok([0x80, 0x03, b[0], b[1]])
        }
        OnboardButtonBinding::Special { code, profile } => {
            if !(SPECIAL_NEXT_DPI..=SPECIAL_G_SHIFT).contains(&code) {
                return Err(DomainError::Validation(format!(
                    "onboard special binding code 0x{code:02X} outside supported range 0x03..=0x0B"
                )));
            }
            Ok([0x90, code, 0x00, profile])
        }
        OnboardButtonBinding::MacroPointer { page, offset } => Ok([0x00, page, 0x00, offset]),
        OnboardButtonBinding::Disabled => Ok([0xFF, 0x00, 0x00, 0x00]),
    }
}

/// Decodes a 4-byte `0x8100` button binding entry when it matches a verified layout.
#[must_use]
pub const fn decode_button_binding(bytes: [u8; 4]) -> Option<OnboardButtonBinding> {
    match bytes {
        [0x80, 0x01, hi, lo] => {
            let mask = u16::from_be_bytes([hi, lo]);
            if mask == 0 {
                None
            } else {
                Some(OnboardButtonBinding::MouseButton(mask))
            }
        }
        [0x80, 0x02, modifiers, usage] => Some(OnboardButtonBinding::KeyCombo { modifiers, usage }),
        [0x80, 0x03, hi, lo] => Some(OnboardButtonBinding::ConsumerControl(u16::from_be_bytes([
            hi, lo,
        ]))),
        [0x90, code, 0x00, profile] if code >= SPECIAL_NEXT_DPI && code <= SPECIAL_G_SHIFT => {
            Some(OnboardButtonBinding::Special { code, profile })
        }
        [0x00, page, 0x00, offset] => Some(OnboardButtonBinding::MacroPointer { page, offset }),
        [0xFF, 0x00, 0x00, 0x00] => Some(OnboardButtonBinding::Disabled),
        _ => None,
    }
}

/// Converts a domain [`ButtonAction`] into a verified [`OnboardButtonBinding`].
///
/// Returns `Ok(None)` for `Default` and non-pointer `MacroRef` values so untouched bindings
/// are preserved. Pointer refs formatted as `page<u8>:off<u8>` encode directly to
/// [`OnboardButtonBinding::MacroPointer`].
pub fn button_action_to_binding(
    action: &ButtonAction,
) -> Result<Option<OnboardButtonBinding>, DomainError> {
    match action {
        ButtonAction::Default => Ok(None),
        ButtonAction::MacroRef(spec) => {
            if let Some((page_part, off_part)) =
                spec.strip_prefix("page").and_then(|s| s.split_once(":off"))
            {
                let page = page_part.parse::<u8>().map_err(|_| {
                    DomainError::Validation(format!("invalid macro pointer page '{page_part}'"))
                })?;
                let offset = off_part.parse::<u8>().map_err(|_| {
                    DomainError::Validation(format!("invalid macro pointer offset '{off_part}'"))
                })?;
                return Ok(Some(OnboardButtonBinding::MacroPointer { page, offset }));
            }
            Ok(None)
        }
        ButtonAction::Disabled => Ok(Some(OnboardButtonBinding::Disabled)),
        ButtonAction::MouseButton(btn) => {
            if !(1..=16).contains(btn) {
                return Err(DomainError::Validation(format!(
                    "onboard mouse button index {btn} outside supported range 1..=16"
                )));
            }
            Ok(Some(OnboardButtonBinding::MouseButton(1u16 << (btn - 1))))
        }
        ButtonAction::KeyCombo { modifiers, usage } => Ok(Some(OnboardButtonBinding::KeyCombo {
            modifiers: *modifiers,
            usage: *usage,
        })),
        ButtonAction::ConsumerControl(usage) => {
            Ok(Some(OnboardButtonBinding::ConsumerControl(*usage)))
        }
        ButtonAction::DpiUp => Ok(Some(OnboardButtonBinding::Special {
            code: SPECIAL_NEXT_DPI,
            profile: 0x00,
        })),
        ButtonAction::DpiDown => Ok(Some(OnboardButtonBinding::Special {
            code: SPECIAL_PREV_DPI,
            profile: 0x00,
        })),
        ButtonAction::DpiCycle => Ok(Some(OnboardButtonBinding::Special {
            code: SPECIAL_CYCLE_DPI,
            profile: 0x00,
        })),
        ButtonAction::DpiShift => Ok(Some(OnboardButtonBinding::Special {
            code: SPECIAL_DPI_SHIFT,
            profile: 0x00,
        })),
        ButtonAction::ProfileCycle => Ok(Some(OnboardButtonBinding::Special {
            code: SPECIAL_CYCLE_PROFILE,
            profile: 0x00,
        })),
    }
}

/// Converts a verified [`OnboardButtonBinding`] into a domain [`ButtonAction`], when representable.
#[must_use]
pub fn binding_to_button_action(binding: OnboardButtonBinding) -> Option<ButtonAction> {
    match binding {
        OnboardButtonBinding::Disabled => Some(ButtonAction::Disabled),
        OnboardButtonBinding::MouseButton(mask) if mask.count_ones() == 1 => {
            Some(ButtonAction::MouseButton(mask.trailing_zeros() as u8 + 1))
        }
        OnboardButtonBinding::KeyCombo { modifiers, usage } => {
            Some(ButtonAction::KeyCombo { modifiers, usage })
        }
        OnboardButtonBinding::ConsumerControl(usage) => Some(ButtonAction::ConsumerControl(usage)),
        OnboardButtonBinding::Special {
            code: SPECIAL_NEXT_DPI,
            ..
        } => Some(ButtonAction::DpiUp),
        OnboardButtonBinding::Special {
            code: SPECIAL_PREV_DPI,
            ..
        } => Some(ButtonAction::DpiDown),
        OnboardButtonBinding::Special {
            code: SPECIAL_CYCLE_DPI,
            ..
        } => Some(ButtonAction::DpiCycle),
        OnboardButtonBinding::Special {
            code: SPECIAL_DPI_SHIFT,
            ..
        } => Some(ButtonAction::DpiShift),
        OnboardButtonBinding::Special {
            code: SPECIAL_CYCLE_PROFILE,
            ..
        } => Some(ButtonAction::ProfileCycle),
        OnboardButtonBinding::MacroPointer { page, offset } if page != 0 || offset != 0 => {
            Some(ButtonAction::MacroRef(format!("page{page}:off{offset}")))
        }
        _ => None,
    }
}

/// Maps either a direct 0-based button index (`0..16`) or a standard Logitech CID to a slot index.
#[must_use]
pub const fn button_slot_for_control_id(control_id: u16, slot_limit: usize) -> Option<usize> {
    let slot = match control_id {
        0..=15 => control_id as usize,
        0x0050 => 0,
        0x0051 => 1,
        0x0052 => 2,
        0x0053 => 3,
        0x0056 => 4,
        0x00FD => 5,
        _ => return None,
    };
    if slot < slot_limit {
        Some(slot)
    } else {
        None
    }
}

/// Maps an onboard button slot index (`0..16`) to its canonical control ID or raw slot index.
#[must_use]
pub const fn control_id_for_button_slot(slot: usize) -> u16 {
    match slot {
        0 => 0x0050,
        1 => 0x0051,
        2 => 0x0052,
        3 => 0x0053,
        4 => 0x0056,
        5 => 0x00FD,
        other => other as u16,
    }
}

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

/// First ROM sector index (`0x0100`); all sectors at or above this index are immutable.
pub const FIRST_ROM_SECTOR: u16 = 0x0100;

/// Encodes `memoryAddrWrite` (`0x8100` fn `6`), hard-blocking directory sector `0` and ROM
/// sectors (`>= 0x0100`) at the wire-encoding boundary.
pub fn encode_memory_addr_write(
    device_index: u8,
    feature_index: u8,
    sector: u16,
    offset: u16,
    count: u16,
) -> Result<HidppPacket, DomainError> {
    if sector == 0 {
        return Err(DomainError::ReadOnlyMode {
            reason: "refusing to write onboard directory sector 0x0000".into(),
        });
    }
    if sector >= FIRST_ROM_SECTOR {
        return Err(DomainError::ReadOnlyMode {
            reason: format!("refusing to write read-only onboard ROM sector 0x{sector:04X}"),
        });
    }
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
    let mut profile = OnboardProfile::new(slot, format!("Onboard Slot {}", u16::from(slot) + 1));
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
    if raw.len() >= BUTTONS_END + 2 {
        let slot_limit = usize::from(desc.button_count).min(MAX_BUTTON_SLOTS);
        for slot in 0..slot_limit {
            let start = BUTTONS_OFFSET + slot * BUTTON_ENTRY_SIZE;
            let entry = [raw[start], raw[start + 1], raw[start + 2], raw[start + 3]];
            if let Some(action) = decode_button_binding(entry).and_then(binding_to_button_action) {
                profile.button_mappings.push(ButtonMapping::new(
                    control_id_for_button_slot(slot),
                    action,
                    false,
                ));
            }
        }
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
    if !profile.button_mappings.is_empty() {
        if next.len() < BUTTONS_END {
            return Err(DomainError::InvalidPacketLength {
                expected: BUTTONS_END,
                actual: next.len(),
            });
        }
        let slot_limit = usize::from(desc.button_count).min(MAX_BUTTON_SLOTS);
        for mapping in &profile.button_mappings {
            if let Some(slot) = button_slot_for_control_id(mapping.control_id, slot_limit) {
                if let Some(binding) = button_action_to_binding(&mapping.action)? {
                    let encoded = encode_button_binding(binding)?;
                    let start = BUTTONS_OFFSET + slot * BUTTON_ENTRY_SIZE;
                    next[start..start + BUTTON_ENTRY_SIZE].copy_from_slice(&encoded);
                }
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
