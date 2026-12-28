//! Pure-Rust HID++ device-index probing and ephemeral per-collection deduplication logic.

use std::collections::hash_map::RandomState;
use std::collections::HashSet;

use domain::{DomainError, UsbId};
use hidpp::codec::{device_info, device_name, root};
use hidpp::{DeviceCatalog, FeatureId, HidppPacket, ProtocolVersion};

use crate::collection_filter::is_shared_receiver_usb_id;

/// Complete set of HID++ device indices (`0xFF` direct + slots `1..=6`).
pub const CANDIDATE_DEVICE_INDICES: [u8; 7] = [0xFF, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06];

const RECEIVER_SLOTS: [u8; 6] = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06];
const PROBE_PING_TOKEN: u8 = 0x5A;
const MAX_DEDUP_NAME_LEN: usize = 128;

/// Device-index probing policy determined by the enumerated Logitech USB ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeStrategy {
    /// Direct wired/USB peripheral: try `0xFF`, fall back to `0x01`, stop on first reply.
    DirectUsb,
    /// Dedicated single-headset wireless dongle: try `[0xFF, 0x01, 0x02]`, stop on first reply.
    HeadsetDongle,
    /// Shared multi-device receiver: probe slots `0x01..=0x06`, fall back to `0xFF` only if
    /// zero slots respond, and deduplicate echoed hardware identities when `len > 1`.
    SharedReceiver,
}

impl ProbeStrategy {
    /// Selects the probing strategy for the given USB vendor/product ID.
    #[must_use]
    pub fn for_usb_id(usb_id: UsbId) -> Self {
        if device_info::is_headset_wireless_dongle(usb_id) {
            Self::HeadsetDongle
        } else if is_receiver_usb_id(usb_id) {
            Self::SharedReceiver
        } else {
            Self::DirectUsb
        }
    }
}

/// Returns `true` when `usb_id` matches a known Logitech wireless receiver or headset dongle PID.
#[must_use]
pub fn is_receiver_usb_id(usb_id: UsbId) -> bool {
    if !usb_id.is_logitech() {
        return false;
    }
    if is_shared_receiver_usb_id(usb_id) || device_info::is_headset_wireless_dongle(usb_id) {
        return true;
    }
    DeviceCatalog::all_supported_devices()
        .iter()
        .any(|dev| dev.receiver_ids.contains(&usb_id))
}

/// Returns candidate HID++ device indices ordered for fast probing on the given USB ID.
#[must_use]
pub fn candidate_device_indices(usb_id: UsbId) -> Vec<u8> {
    match ProbeStrategy::for_usb_id(usb_id) {
        ProbeStrategy::HeadsetDongle => vec![0xFF, 0x01, 0x02],
        ProbeStrategy::SharedReceiver => vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF],
        ProbeStrategy::DirectUsb => vec![0xFF, 0x01],
    }
}

/// Probes each candidate device index using the supplied ping closure, returning every index
/// that responds with a verified HID++ 2.0+ protocol version.
///
/// Offline slots, protocol errors, and timeouts are skipped without aborting remaining slots.
pub fn probe_responsive_indices<F>(indices: &[u8], mut ping: F) -> Vec<(u8, ProtocolVersion)>
where
    F: FnMut(u8) -> Result<ProtocolVersion, DomainError>,
{
    let mut found = Vec::new();
    for &idx in indices {
        if let Ok(version) = ping(idx) {
            if version.supports_hidpp20() {
                found.push((idx, version));
            }
        }
    }
    found
}

/// Probes candidate device indices according to [`ProbeStrategy::for_usb_id`].
///
/// Direct USB devices and single-headset dongles stop immediately at the first responsive
/// HID++ 2.0+ index. Shared receivers probe slots `0x01..=0x06` first and fall back to `0xFF`
/// only when zero slots responded.
pub fn probe_responsive_indices_for_usb_id<F>(
    usb_id: UsbId,
    mut ping: F,
) -> Vec<(u8, ProtocolVersion)>
where
    F: FnMut(u8) -> Result<ProtocolVersion, DomainError>,
{
    match ProbeStrategy::for_usb_id(usb_id) {
        ProbeStrategy::DirectUsb | ProbeStrategy::HeadsetDongle => {
            for idx in candidate_device_indices(usb_id) {
                if let Ok(version) = ping(idx) {
                    if version.supports_hidpp20() {
                        return vec![(idx, version)];
                    }
                }
            }
            Vec::new()
        }
        ProbeStrategy::SharedReceiver => {
            let slots = probe_responsive_indices(&RECEIVER_SLOTS, &mut ping);
            if !slots.is_empty() {
                return slots;
            }
            probe_responsive_indices(&[0xFF], &mut ping)
        }
    }
}

/// Collapses echoed duplicate slots while preserving genuinely distinct physical devices.
///
/// When `responsive.len() <= 1`, returns immediately without invoking `fingerprint`.
/// Entries whose fingerprint returns `None` are kept fail-safe.
pub fn deduplicate_responsive_indices<F>(
    responsive: Vec<(u8, ProtocolVersion)>,
    mut fingerprint: F,
) -> Vec<(u8, ProtocolVersion)>
where
    F: FnMut(u8) -> Option<u64>,
{
    if responsive.len() <= 1 {
        return responsive;
    }
    let mut seen = HashSet::new();
    let mut deduped = Vec::with_capacity(responsive.len());
    for (idx, version) in responsive {
        match fingerprint(idx) {
            Some(fp) => {
                if seen.insert(fp) {
                    deduped.push((idx, version));
                }
            }
            None => deduped.push((idx, version)),
        }
    }
    deduped
}

/// Probes responsive device indices for `usb_id` and deduplicates multi-slot replies using an
/// ephemeral per-call salted hash over `0x0003` (`unitId` + model ID) and `0x0005` (device name).
pub fn probe_and_deduplicate_with<E>(usb_id: UsbId, mut exchange: E) -> Vec<(u8, ProtocolVersion)>
where
    E: FnMut(u8, &HidppPacket) -> Result<HidppPacket, DomainError>,
{
    let found = probe_responsive_indices_for_usb_id(usb_id, |dev_idx| {
        let req = root::encode_ping(dev_idx, PROBE_PING_TOKEN)?;
        let resp = exchange(dev_idx, &req)?;
        root::decode_ping(&resp, PROBE_PING_TOKEN)
    });
    if found.len() <= 1 {
        return found;
    }
    let salt = RandomState::new();
    deduplicate_responsive_indices(found, |dev_idx| {
        read_ephemeral_dedup_fingerprint(dev_idx, &salt, &mut exchange)
    })
}

fn read_ephemeral_dedup_fingerprint<E>(
    dev_idx: u8,
    salt: &RandomState,
    exchange: &mut E,
) -> Option<u64>
where
    E: FnMut(u8, &HidppPacket) -> Result<HidppPacket, DomainError>,
{
    let fw_req = root::encode_get_feature(dev_idx, FeatureId::DEVICE_FW_VERSION).ok()?;
    let fw_resp = exchange(dev_idx, &fw_req).ok()?;
    let (fw_idx, _, _) = root::decode_get_feature(&fw_resp).ok()?;
    if fw_idx == 0 {
        return None;
    }
    let info_req = device_info::encode_get_device_info(dev_idx, fw_idx).ok()?;
    let info_resp = exchange(dev_idx, &info_req).ok()?;
    let name = read_device_name_best_effort(dev_idx, exchange);
    device_info::ephemeral_dedup_fingerprint(&info_resp, name.as_deref(), salt).ok()
}

fn read_device_name_best_effort<E>(dev_idx: u8, exchange: &mut E) -> Option<String>
where
    E: FnMut(u8, &HidppPacket) -> Result<HidppPacket, DomainError>,
{
    let feat_req = root::encode_get_feature(dev_idx, FeatureId::DEVICE_NAME).ok()?;
    let feat_resp = exchange(dev_idx, &feat_req).ok()?;
    let (name_idx, _, _) = root::decode_get_feature(&feat_resp).ok()?;
    if name_idx == 0 {
        return None;
    }
    let len_req = device_name::encode_get_count(dev_idx, name_idx).ok()?;
    let len_resp = exchange(dev_idx, &len_req).ok()?;
    let total_len = usize::from(device_name::decode_get_count(&len_resp).ok()?);
    if total_len == 0 || total_len > MAX_DEDUP_NAME_LEN {
        return None;
    }
    let mut bytes = Vec::with_capacity(total_len);
    let mut offset = 0usize;
    while offset < total_len {
        let offset_u8 = u8::try_from(offset).ok()?;
        let chunk_req = device_name::encode_get_name_chunk(dev_idx, name_idx, offset_u8).ok()?;
        let chunk_resp = exchange(dev_idx, &chunk_req).ok()?;
        let chunk = device_name::decode_name_chunk(&chunk_resp, total_len - offset).ok()?;
        if chunk.is_empty() {
            break;
        }
        offset += chunk.len();
        bytes.extend_from_slice(&chunk);
    }
    while bytes.last() == Some(&0) {
        bytes.pop();
    }
    String::from_utf8(bytes).ok()
}
