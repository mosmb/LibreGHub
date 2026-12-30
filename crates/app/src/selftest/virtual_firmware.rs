//! Spec-strict raw-byte virtual HID++ 2.0 firmware responder for self-validation.

use std::collections::BTreeMap;

use domain::{DomainError, PollingRate};
use hid_windows::{RawWireFrame, VirtualHidResponder};
use hidpp::codec::onboard_profiles::{update_sector_crc, OnboardMode};
use hidpp::codec::polling_rate::{rate_from_index_8061, rate_to_index_8061};
use hidpp::packet::{HIDPP10_ERROR_INDEX, HIDPP_ERROR_INDEX};
use hidpp::{FeatureId, ProtocolVersion, ReportId};

/// Emulated lighting zone or cluster descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualLightingZoneSpec {
    /// Hardware zone or cluster ID.
    pub zone_id: u8,
    /// Hardware location bitmask.
    pub location: u16,
    /// Standard 16-bit Logitech effect IDs advertised in index order.
    pub effect_ids: Vec<u16>,
}

/// Emulated onboard flash layout (`0x8100`) and sector contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualOnboardSpec {
    /// `memory_model_id` reported in `getProfilesDescription`.
    pub memory_model_id: u8,
    /// `profile_format_id` reported in `getProfilesDescription`.
    pub profile_format_id: u8,
    /// `macro_format_id` reported in `getProfilesDescription`.
    pub macro_format_id: u8,
    /// Number of user profile slots.
    pub profile_count: u8,
    /// Number of out-of-box default profiles.
    pub profile_count_oob: u8,
    /// Programmable button count.
    pub button_count: u8,
    /// Total flash sectors.
    pub sector_count: u8,
    /// Sector size in bytes.
    pub sector_size: u16,
    /// Mechanical layout byte.
    pub mechanical_layout: u8,
    /// Additional capability flags byte.
    pub various_info: u8,
    /// Active operating mode (`Onboard` or `Host`).
    pub mode: OnboardMode,
    /// Active profile sector number.
    pub active_sector: u16,
    /// Active DPI stage index.
    pub active_dpi_index: u8,
    /// Mutable sector storage keyed by sector index.
    pub sectors: BTreeMap<u16, Vec<u8>>,
}

impl VirtualOnboardSpec {
    /// Builds a valid CRC-16 signed user sector with standard DPI stages and 1 kHz rate.
    #[must_use]
    pub fn build_valid_sector(sector_size: usize, interval_ms: u8, dpis: &[u16]) -> Vec<u8> {
        let mut raw = vec![0u8; sector_size];
        raw[0] = interval_ms;
        raw[1] = 0;
        for (idx, &dpi) in dpis.iter().take(5).enumerate() {
            let le = dpi.to_le_bytes();
            raw[3 + idx * 2] = le[0];
            raw[3 + idx * 2 + 1] = le[1];
        }
        let _ = update_sector_crc(&mut raw);
        raw
    }
}

/// Emulated mouse DPI sensor state (`0x2201` or `0x2202`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualDpiSpec {
    /// When `true`, serves `0x2202`; otherwise serves `0x2201`.
    pub is_extended: bool,
    /// Advertises independent X/Y DPI support (`0x2202` caps bit `0x01`).
    pub supports_independent_y: bool,
    /// Advertises lift-off distance support (`0x2202` caps bit `0x02`).
    pub supports_lod: bool,
    /// Current horizontal DPI.
    pub current_x: u16,
    /// Default horizontal DPI.
    pub default_x: u16,
    /// Current vertical DPI.
    pub current_y: u16,
    /// Default vertical DPI.
    pub default_y: u16,
    /// Current lift-off distance byte (`1..=3` when LOD supported).
    pub lod: u8,
    /// Default lift-off distance byte.
    pub default_lod: u8,
}

/// Emulated polling rate state (`0x8060` or `0x8061`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualPollingSpec {
    /// When `true`, serves `0x8061`; otherwise serves `0x8060`.
    pub is_extended: bool,
    /// Currently active polling rate.
    pub current_rate: PollingRate,
    /// Supported polling rates reported by the hardware bitmask.
    pub supported_rates: Vec<PollingRate>,
}

/// Emulated battery feature state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualBatterySpec {
    /// Legacy `BatteryStatus` (`0x1000`).
    Status1000 {
        /// Current percentage (`0..=100`).
        percent: u8,
        /// Next level percentage.
        next_percent: u8,
        /// Raw charging state byte.
        state: u8,
    },
    /// `BatteryVoltage` (`0x1001`).
    Voltage1001 {
        /// Battery voltage in millivolts.
        voltage_mv: u16,
        /// Raw flags byte.
        flags: u8,
    },
    /// `UnifiedBattery` (`0x1004`).
    Unified1004 {
        /// Discrete percentage (`0` triggers level bitmask fallback).
        percent: u8,
        /// Level bitmask (`0x01`, `0x02`, `0x04`, `0x08`).
        level_bits: u8,
        /// Raw charging state byte.
        state: u8,
    },
    /// Headset `ADCMeasurement` (`0x1F20`).
    Adc1f20 {
        /// Raw ADC voltage in millivolts.
        voltage_mv: u16,
        /// Raw charging/status flags byte.
        flags: u8,
    },
}

/// Emulated hardware headset equalizer state (`0x8310`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualEqSpec {
    /// Minimum allowed gain in dB (`<= 0`).
    pub db_min: i8,
    /// Maximum allowed gain in dB (`>= 0`).
    pub db_max: i8,
    /// Raw capability flags byte reported in `fn 0x00` `p[2]`.
    pub capabilities: u8,
    /// Center frequencies in Hertz ordered from low to high.
    pub frequencies_hz: Vec<u16>,
    /// Active volatile RAM per-band gains in dB (`fn 0x02` param `0x01`).
    pub ram_gains_db: Vec<i8>,
    /// Saved non-volatile EEPROM per-band gains in dB (`fn 0x02` param `0x00`).
    pub eeprom_gains_db: Vec<i8>,
    /// `fn 0x02` location bytes rejected with HID++ error `0x02`.
    pub rejected_locations: Vec<u8>,
    /// `fn 0x03` persistence bytes rejected with HID++ error `0x02`.
    pub rejected_persistences: Vec<u8>,
}

/// Complete virtual firmware state for one physical or paired wireless peripheral.
#[derive(Debug, Clone)]
pub struct VirtualDeviceFirmware {
    /// HID++ protocol version returned by `IRoot::getProtocolVersion`.
    pub protocol_version: ProtocolVersion,
    /// 6-byte hardware model ID (`0x0003` bytes `p[7..13]`).
    pub model_id: [u8; 6],
    /// Extended model variant byte (`0x0003` byte `p[13]`).
    pub extended_model_id: u8,
    /// Transport capability bitmask (`0x0003` BE16 `p[5..7]`).
    pub transport_flags: u16,
    /// Entity count reported by `0x0003`.
    pub entity_count: u8,
    /// Marketing name reported by `0x0005`.
    pub marketing_name: String,
    /// HID++ 2.0 device type byte reported by `0x0005` fn `2`.
    pub hidpp_device_type: u8,
    /// Advertised features as `(FeatureId, flags, version)` assigned indices `1..=len`.
    pub features: Vec<(FeatureId, u8, u8)>,
    /// Optional battery specification.
    pub battery: Option<VirtualBatterySpec>,
    /// Optional DPI sensor specification.
    pub dpi: Option<VirtualDpiSpec>,
    /// Optional polling rate specification.
    pub polling: Option<VirtualPollingSpec>,
    /// Lighting feature (`0x8070` or `0x8071`), if present.
    pub lighting_feature: Option<FeatureId>,
    /// Discovered lighting zones or clusters.
    pub lighting_zones: Vec<VirtualLightingZoneSpec>,
    /// Whether host software lighting control is currently active.
    pub lighting_sw_control_active: bool,
    /// Raw payload bytes of the most recent lighting effect write.
    pub last_lighting_write: Option<Vec<u8>>,
    /// Volatile staging buffer for `0x8081` per-key RGB updates awaiting fn `0x07` commit.
    pub per_key_staging: BTreeMap<u8, (u8, u8, u8)>,
    /// Committed volatile RAM LED color map for `0x8081` per-key RGB.
    pub per_key_leds: BTreeMap<u8, (u8, u8, u8)>,
    /// Number of `0x8081` fn `0x07` commits processed.
    pub per_key_commit_count: usize,
    /// Optional onboard profiles specification (`0x8100`).
    pub onboard: Option<VirtualOnboardSpec>,
    /// Pending staged flash write `(sector, offset, expected_count, bytes)`.
    pub pending_write_addr: Option<(u16, u16, u16, Vec<u8>)>,
    /// Optional headset sidetone percentage (`0x8300`, `0..=100`).
    pub sidetone_percent: Option<u8>,
    /// Optional hardware headset equalizer state (`0x8310`).
    pub equalizer: Option<VirtualEqSpec>,
    /// Optional headset auto-power-off timeout in minutes (`0x1F20` v2+, `0` = Never).
    pub auto_power_off_minutes: Option<u8>,
    /// Supported `0x4521` Game Mode disable bitmask.
    pub disable_keys_mask_caps: u8,
    /// Active `0x4521` disabled key bitmask.
    pub disable_keys_mask: u8,
    /// Maximum simultaneously disabled usages reported by `0x4522` fn `0x00`.
    pub disable_keys_max_usages: u8,
    /// Currently disabled 8-bit USB HID usages tracked by `0x4522`.
    pub disabled_key_usages: Vec<u8>,
    /// Active Fn-key inversion state (`0x40A0`, `0x40A2`, `0x40A3`).
    pub fn_inversion: bool,
    /// Power-on default Fn-key inversion state (`0x40A3`).
    pub fn_inversion_default: bool,
    /// Capability flags byte reported by `0x40A3`.
    pub fn_inversion_caps: u8,
    /// Active host slot echoed by `0x40A3` when queried with `0xFF`.
    pub fn_inversion_host_index: u8,
    /// Recorded `0x1B04` button remapping payloads.
    pub button_mappings: Vec<Vec<u8>>,
    /// Number of state-mutating wire commands received.
    pub write_command_count: usize,
    /// Number of `0x8100` flash write commands (`fn 6/7/8`) received.
    pub onboard_flash_write_count: usize,
    /// Number of `0x8100` `setOnboardMode(Host)` commands received.
    pub set_mode_host_count: usize,
    /// Raw unsolicited frames prepended before the next matching response.
    pub unsolicited_prefix_frames: Vec<RawWireFrame>,
    /// Remaining simulated sleep-wake `0x8F/0x09` failures before replying.
    pub sleep_wake_failures_remaining: usize,
    /// Remaining simulated `0xFF/0x08` busy failures before replying.
    pub busy_failures_remaining: usize,
    /// Corrupts trailing CRC-16 bytes of sector 1 during `memoryRead`.
    pub corrupt_onboard_crc: bool,
    /// Simulates G305 unwritten onboard sector returning `0x02 INVALID_ARGUMENT`.
    pub g305_unwritten_sector_quirk: bool,
    /// Ignores HID++ 2.0 ping frames (simulating Centurion-only hardware).
    pub centurion_only: bool,
    /// Records raw DPI `setSensorDpi` payloads for wire-level assertions.
    pub last_dpi_write_payload: Option<Vec<u8>>,
}

impl VirtualDeviceFirmware {
    fn feature_index_of(&self, target: FeatureId) -> Option<u8> {
        self.features
            .iter()
            .position(|(fid, _, _)| *fid == target)
            .map(|pos| (pos + 1) as u8)
    }

    fn feature_at(&self, index: u8) -> Option<(FeatureId, u8, u8)> {
        if index == 0 {
            return Some((FeatureId::ROOT, 0, 0));
        }
        let pos = usize::from(index - 1);
        self.features.get(pos).copied()
    }
}

/// Raw-wire multi-slot receiver (or single direct USB device) implementing [`VirtualHidResponder`].
#[derive(Debug, Clone)]
pub struct VirtualReceiverFirmware {
    /// Required exact Windows `OutputReportByteLength` (7, 20, or 64).
    pub expected_output_len: usize,
    /// Whether this receiver exposes a sibling 7-byte Short collection (`&col01`).
    pub has_sibling_short: bool,
    /// Rejects `0x10` Short report IDs on 20-byte Long-only collections.
    pub strict_long_report_id: bool,
    /// Paired devices keyed by HID++ device index (`0x01..=0x06` or `0xFF`).
    pub slots: BTreeMap<u8, VirtualDeviceFirmware>,
    /// Audit count of all write commands processed across all slots.
    pub total_write_commands: usize,
    /// Audit count of all `0x8100` flash write commands processed across all slots.
    pub total_onboard_flash_writes: usize,
    /// Audit count of all `0x8100` `setOnboardMode(Host)` commands across all slots.
    pub total_set_mode_host_calls: usize,
    /// Audit count of malformed/spec-violating host requests rejected.
    pub malformed_requests_rejected: usize,
    /// Audit log of offline slot error responses `(slot_index, channel)`.
    pub offline_slot_responses: Vec<(u8, hid_windows::WireChannel)>,
}

impl VirtualReceiverFirmware {
    /// Creates a standard 20-byte Long receiver with a sibling 7-byte Short collection.
    #[must_use]
    pub fn lightspeed_20b() -> Self {
        Self {
            expected_output_len: 20,
            has_sibling_short: true,
            strict_long_report_id: true,
            slots: BTreeMap::new(),
            total_write_commands: 0,
            total_onboard_flash_writes: 0,
            total_set_mode_host_calls: 0,
            malformed_requests_rejected: 0,
            offline_slot_responses: Vec::new(),
        }
    }

    /// Inserts a virtual device firmware at `device_index` (`0x01..=0x06` or `0xFF`).
    pub fn attach_slot(&mut self, device_index: u8, firmware: VirtualDeviceFirmware) {
        self.slots.insert(device_index, firmware);
    }

    /// Returns a shared reference to the firmware at `device_index`.
    #[must_use]
    pub fn slot(&self, device_index: u8) -> Option<&VirtualDeviceFirmware> {
        self.slots.get(&device_index)
    }

    /// Returns a mutable reference to the firmware at `device_index`.
    pub fn slot_mut(&mut self, device_index: u8) -> Option<&mut VirtualDeviceFirmware> {
        self.slots.get_mut(&device_index)
    }

    fn make_long_reply(
        &self,
        dev_idx: u8,
        feat_idx: u8,
        fn_sw: u8,
        payload: &[u8],
    ) -> RawWireFrame {
        let len = if self.expected_output_len == 64 {
            64
        } else {
            20
        };
        let mut bytes = vec![0u8; len];
        bytes[0] = ReportId::Long.as_byte();
        bytes[1] = dev_idx;
        bytes[2] = feat_idx;
        bytes[3] = fn_sw;
        let copy_len = payload.len().min(len - 4);
        bytes[4..4 + copy_len].copy_from_slice(&payload[..copy_len]);
        RawWireFrame::primary(bytes)
    }

    fn make_hidpp20_error(&self, dev_idx: u8, feat_idx: u8, fn_sw: u8, code: u8) -> RawWireFrame {
        let len = if self.expected_output_len == 64 {
            64
        } else {
            20
        };
        let mut bytes = vec![0u8; len];
        bytes[0] = ReportId::Long.as_byte();
        bytes[1] = dev_idx;
        bytes[2] = HIDPP_ERROR_INDEX;
        bytes[3] = feat_idx;
        bytes[4] = fn_sw;
        bytes[5] = code;
        RawWireFrame::primary(bytes)
    }

    fn make_hidpp10_error(&self, dev_idx: u8, feat_idx: u8, fn_sw: u8, code: u8) -> RawWireFrame {
        let raw = vec![
            ReportId::Short.as_byte(),
            dev_idx,
            HIDPP10_ERROR_INDEX,
            feat_idx,
            fn_sw,
            code,
            0x00,
        ];
        if self.has_sibling_short {
            RawWireFrame::sibling_short(raw)
        } else {
            let mut padded = vec![0u8; self.expected_output_len];
            padded[..7].copy_from_slice(&raw);
            RawWireFrame::primary(padded)
        }
    }

    fn dispatch_device(
        &mut self,
        dev_idx: u8,
        feat_idx: u8,
        fn_id: u8,
        fn_sw: u8,
        params: &[u8],
    ) -> Result<RawWireFrame, DomainError> {
        let Some(dev) = self.slots.get_mut(&dev_idx) else {
            let err_frame = self.make_hidpp10_error(dev_idx, feat_idx, fn_sw, 0x09);
            self.offline_slot_responses
                .push((dev_idx, err_frame.channel));
            return Ok(err_frame);
        };

        if dev.sleep_wake_failures_remaining > 0 {
            dev.sleep_wake_failures_remaining -= 1;
            return Ok(self.make_hidpp10_error(dev_idx, feat_idx, fn_sw, 0x09));
        }
        if dev.busy_failures_remaining > 0 {
            dev.busy_failures_remaining -= 1;
            return Ok(self.make_hidpp20_error(dev_idx, feat_idx, fn_sw, 0x08));
        }

        let Some((fid, _, _)) = dev.feature_at(feat_idx) else {
            return Ok(self.make_hidpp20_error(dev_idx, feat_idx, fn_sw, 0x06));
        };

        let mut malformed = false;
        let mut wrote = false;
        let mut wrote_flash = false;
        let mut wrote_host_mode = false;
        let response_payload = match fid {
            FeatureId::ROOT => handle_root(dev, fn_id, params),
            FeatureId::FEATURE_SET => handle_feature_set(dev, fn_id, params),
            FeatureId::DEVICE_FW_VERSION => handle_fw_version(dev, fn_id),
            FeatureId::DEVICE_NAME => handle_device_name(dev, fn_id, params),
            FeatureId::BATTERY_STATUS => handle_battery_1000(dev, fn_id),
            FeatureId::BATTERY_VOLTAGE => handle_battery_1001(dev, fn_id),
            FeatureId::UNIFIED_BATTERY => handle_battery_1004(dev, fn_id),
            FeatureId::ADC_MEASUREMENT => handle_adc_1f20(dev, fn_id, params, &mut wrote),
            FeatureId::ADJUSTABLE_DPI => {
                handle_dpi_2201(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::EXTENDED_ADJUSTABLE_DPI => {
                handle_dpi_2202(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::REPORT_RATE => {
                handle_polling_8060(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::EXTENDED_REPORT_RATE => {
                handle_polling_8061(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::COLOR_LEDS => {
                handle_lighting_8070(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::RGB_EFFECTS => {
                handle_lighting_8071(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::PER_KEY_LIGHTING => {
                handle_per_key_lighting_8081(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::ONBOARD_PROFILES => handle_onboard_8100(
                dev,
                fn_id,
                params,
                &mut wrote,
                &mut wrote_flash,
                &mut wrote_host_mode,
                &mut malformed,
            ),
            FeatureId::SIDETONE => {
                handle_sidetone_8300(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::EQUALIZER => {
                handle_equalizer_8310(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::REPROG_CONTROLS_V4 => handle_controls_1b04(dev, fn_id, params, &mut wrote),
            FeatureId::DISABLE_KEYS => {
                handle_disable_keys_4521(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::DISABLE_KEYS_BY_USAGE => {
                handle_disable_keys_4522(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::FN_INVERSION | FeatureId::NEW_FN_INVERSION => {
                handle_fn_inversion_simple(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            FeatureId::FN_INVERSION_MULTI_HOST => {
                handle_fn_inversion_40a3(dev, fn_id, params, &mut wrote, &mut malformed)
            }
            _ => Err(0x06),
        };

        if malformed {
            self.malformed_requests_rejected += 1;
        }
        if wrote {
            dev.write_command_count += 1;
            self.total_write_commands += 1;
        }
        if wrote_flash {
            dev.onboard_flash_write_count += 1;
            self.total_onboard_flash_writes += 1;
        }
        if wrote_host_mode {
            dev.set_mode_host_count += 1;
            self.total_set_mode_host_calls += 1;
        }

        match response_payload {
            Ok(payload) => Ok(self.make_long_reply(dev_idx, feat_idx, fn_sw, &payload)),
            Err(code) => Ok(self.make_hidpp20_error(dev_idx, feat_idx, fn_sw, code)),
        }
    }
}

impl VirtualHidResponder for VirtualReceiverFirmware {
    fn handle_output_report(
        &mut self,
        output_bytes: &[u8],
    ) -> Result<Vec<RawWireFrame>, DomainError> {
        if output_bytes.len() != self.expected_output_len {
            self.malformed_requests_rejected += 1;
            return Err(DomainError::InvalidPacketLength {
                expected: self.expected_output_len,
                actual: output_bytes.len(),
            });
        }
        let report_id = output_bytes[0];
        if self.strict_long_report_id
            && self.expected_output_len == 20
            && report_id != ReportId::Long.as_byte()
        {
            self.malformed_requests_rejected += 1;
            return Err(DomainError::InvalidPacket(format!(
                "20B collection rejected non-0x11 report ID 0x{report_id:02X}"
            )));
        }

        let dev_idx = output_bytes[1];
        let feat_idx = output_bytes[2];
        let fn_sw = output_bytes[3];
        let fn_id = (fn_sw >> 4) & 0x0F;
        let params = &output_bytes[4..];

        let mut frames = Vec::new();
        if let Some(dev) = self.slots.get_mut(&dev_idx) {
            if dev.centurion_only {
                return Ok(Vec::new());
            }
            if !dev.unsolicited_prefix_frames.is_empty() {
                frames.append(&mut dev.unsolicited_prefix_frames);
            }
        }
        let reply = self.dispatch_device(dev_idx, feat_idx, fn_id, fn_sw, params)?;
        frames.push(reply);
        Ok(frames)
    }
}

fn handle_root(dev: &VirtualDeviceFirmware, fn_id: u8, params: &[u8]) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => {
            if params.len() < 2 {
                return Err(0x02);
            }
            let fid = FeatureId(u16::from_be_bytes([params[0], params[1]]));
            if let Some(idx) = dev.feature_index_of(fid) {
                let (_, flags, version) = dev.features[usize::from(idx - 1)];
                Ok(vec![idx, flags, version])
            } else {
                Ok(vec![0, 0, 0])
            }
        }
        0x01 => {
            let ping_byte = params.get(2).copied().unwrap_or(0);
            Ok(vec![
                dev.protocol_version.major,
                dev.protocol_version.minor,
                ping_byte,
            ])
        }
        _ => Err(0x07),
    }
}

fn handle_feature_set(
    dev: &VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => Ok(vec![dev.features.len() as u8]),
        0x01 => {
            let idx = params.first().copied().unwrap_or(0);
            if idx == 0 || usize::from(idx) > dev.features.len() {
                return Err(0x02);
            }
            let (fid, flags, version) = dev.features[usize::from(idx - 1)];
            let id_bytes = fid.raw().to_be_bytes();
            Ok(vec![id_bytes[0], id_bytes[1], flags, version])
        }
        _ => Err(0x07),
    }
}

fn handle_fw_version(dev: &VirtualDeviceFirmware, fn_id: u8) -> Result<Vec<u8>, u8> {
    if fn_id != 0x00 {
        return Err(0x07);
    }
    let tf = dev.transport_flags.to_be_bytes();
    let mut out = vec![dev.entity_count, 0xDE, 0xAD, 0xBE, 0xEF, tf[0], tf[1]];
    out.extend_from_slice(&dev.model_id);
    out.push(dev.extended_model_id);
    Ok(out)
}

fn handle_device_name(
    dev: &VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => Ok(vec![dev.marketing_name.len() as u8]),
        0x01 => {
            let offset = usize::from(params.first().copied().unwrap_or(0));
            let bytes = dev.marketing_name.as_bytes();
            if offset >= bytes.len() {
                return Ok(Vec::new());
            }
            let end = (offset + 16).min(bytes.len());
            Ok(bytes[offset..end].to_vec())
        }
        0x02 => Ok(vec![dev.hidpp_device_type]),
        _ => Err(0x07),
    }
}

fn handle_battery_1000(dev: &VirtualDeviceFirmware, fn_id: u8) -> Result<Vec<u8>, u8> {
    if fn_id != 0x00 {
        return Err(0x07);
    }
    match dev.battery {
        Some(VirtualBatterySpec::Status1000 {
            percent,
            next_percent,
            state,
        }) => Ok(vec![percent, next_percent, state]),
        _ => Err(0x09),
    }
}

fn handle_battery_1001(dev: &VirtualDeviceFirmware, fn_id: u8) -> Result<Vec<u8>, u8> {
    if fn_id != 0x00 {
        return Err(0x07);
    }
    match dev.battery {
        Some(VirtualBatterySpec::Voltage1001 { voltage_mv, flags }) => {
            let mv = voltage_mv.to_be_bytes();
            Ok(vec![mv[0], mv[1], flags])
        }
        _ => Err(0x09),
    }
}

fn handle_battery_1004(dev: &VirtualDeviceFirmware, fn_id: u8) -> Result<Vec<u8>, u8> {
    if fn_id != 0x01 {
        return Err(0x07);
    }
    match dev.battery {
        Some(VirtualBatterySpec::Unified1004 {
            percent,
            level_bits,
            state,
        }) => Ok(vec![percent, level_bits, state]),
        _ => Err(0x09),
    }
}

fn handle_adc_1f20(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
) -> Result<Vec<u8>, u8> {
    let version = dev
        .features
        .iter()
        .find(|(fid, _, _)| *fid == FeatureId::ADC_MEASUREMENT)
        .map_or(0, |(_, _, v)| *v);
    match fn_id {
        0x00 => match dev.battery {
            Some(VirtualBatterySpec::Adc1f20 { voltage_mv, flags }) => {
                let mv = voltage_mv.to_be_bytes();
                Ok(vec![mv[0], mv[1], flags])
            }
            _ => Err(0x09),
        },
        0x01 if version >= 2 => {
            let mins = dev.auto_power_off_minutes.ok_or(0x09)?;
            Ok(vec![mins])
        }
        0x02 if version >= 2 => {
            let mins = params.first().copied().ok_or(0x02)?;
            dev.auto_power_off_minutes = Some(mins);
            *wrote = true;
            Ok(vec![mins])
        }
        _ => Err(0x07),
    }
}

fn handle_dpi_2201(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(dpi) = dev.dpi.as_mut() else {
        return Err(0x09);
    };
    if dpi.is_extended {
        return Err(0x09);
    }
    match fn_id {
        0x00 => Ok(vec![1]),
        0x01 => Ok(vec![0x00, 0x00, 0xC8, 0xE0, 0x32, 0x64, 0x00, 0x00, 0x00]),
        0x02 => {
            let x = dpi.current_x.to_be_bytes();
            let dx = dpi.default_x.to_be_bytes();
            Ok(vec![0x00, x[0], x[1], dx[0], dx[1]])
        }
        0x03 => {
            if params.len() < 3 {
                *malformed = true;
                return Err(0x02);
            }
            let next_dpi = u16::from_be_bytes([params[1], params[2]]);
            if !(100..=32_000).contains(&next_dpi) {
                *malformed = true;
                return Err(0x02);
            }
            dpi.current_x = next_dpi;
            dpi.current_y = next_dpi;
            dev.last_dpi_write_payload = Some(params[..3].to_vec());
            *wrote = true;
            Ok(vec![params[0], params[1], params[2]])
        }
        _ => Err(0x07),
    }
}

fn handle_dpi_2202(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(dpi) = dev.dpi.as_mut() else {
        return Err(0x09);
    };
    if !dpi.is_extended {
        return Err(0x09);
    }
    match fn_id {
        0x01 => {
            let mut flags = 0u8;
            if dpi.supports_independent_y {
                flags |= 0x01;
            }
            if dpi.supports_lod {
                flags |= 0x02;
            }
            Ok(vec![0x00, 0x00, flags])
        }
        0x05 => {
            let x = dpi.current_x.to_be_bytes();
            let dx = dpi.default_x.to_be_bytes();
            let y = dpi.current_y.to_be_bytes();
            let dy = dpi.default_y.to_be_bytes();
            Ok(vec![
                0x00,
                x[0],
                x[1],
                dx[0],
                dx[1],
                y[0],
                y[1],
                dy[0],
                dy[1],
                dpi.lod,
                dpi.default_lod,
            ])
        }
        0x06 => {
            if params.len() < 6 {
                *malformed = true;
                return Err(0x02);
            }
            let x = u16::from_be_bytes([params[1], params[2]]);
            let y = u16::from_be_bytes([params[3], params[4]]);
            let lod = params[5];
            if !dpi.supports_independent_y && y != 0 {
                *malformed = true;
                return Err(0x02);
            }
            if dpi.supports_lod && lod == 0 {
                *malformed = true;
                return Err(0x02);
            }
            if !(100..=44_000).contains(&x) {
                *malformed = true;
                return Err(0x02);
            }
            dpi.current_x = x;
            dpi.current_y = if y == 0 { x } else { y };
            if dpi.supports_lod {
                dpi.lod = lod;
            }
            dev.last_dpi_write_payload = Some(params[..6].to_vec());
            *wrote = true;
            Ok(params[..6].to_vec())
        }
        _ => Err(0x07),
    }
}

fn rate_to_interval_ms(rate: PollingRate) -> Option<u8> {
    match rate {
        PollingRate::Hz125 => Some(8),
        PollingRate::Hz250 => Some(4),
        PollingRate::Hz500 => Some(2),
        PollingRate::Hz1000 => Some(1),
        PollingRate::Hz2000 | PollingRate::Hz4000 | PollingRate::Hz8000 => None,
    }
}

fn interval_ms_to_rate(interval_ms: u8) -> Option<PollingRate> {
    match interval_ms {
        8 => Some(PollingRate::Hz125),
        4 => Some(PollingRate::Hz250),
        2 => Some(PollingRate::Hz500),
        1 => Some(PollingRate::Hz1000),
        _ => None,
    }
}

fn handle_polling_8060(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(polling) = dev.polling.as_mut() else {
        return Err(0x09);
    };
    if polling.is_extended {
        return Err(0x09);
    }
    match fn_id {
        0x00 => {
            let mut mask = 0u8;
            for &rate in &polling.supported_rates {
                if let Some(ms) = rate_to_interval_ms(rate) {
                    mask |= 1u8 << (ms - 1);
                }
            }
            Ok(vec![mask])
        }
        0x01 => {
            let ms = rate_to_interval_ms(polling.current_rate).ok_or(0x02)?;
            Ok(vec![ms])
        }
        0x02 => {
            let interval_ms = params.first().copied().unwrap_or(0);
            let Some(rate) = interval_ms_to_rate(interval_ms) else {
                *malformed = true;
                return Err(0x02);
            };
            if !polling.supported_rates.contains(&rate) {
                *malformed = true;
                return Err(0x02);
            }
            polling.current_rate = rate;
            *wrote = true;
            Ok(vec![interval_ms])
        }
        _ => Err(0x07),
    }
}

fn handle_polling_8061(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(polling) = dev.polling.as_mut() else {
        return Err(0x09);
    };
    if !polling.is_extended {
        return Err(0x09);
    }
    match fn_id {
        0x01 => {
            let mut mask = 0u16;
            for &rate in &polling.supported_rates {
                mask |= 1u16 << rate_to_index_8061(rate);
            }
            let be = mask.to_be_bytes();
            Ok(vec![be[0], be[1]])
        }
        0x02 => Ok(vec![rate_to_index_8061(polling.current_rate)]),
        0x03 => {
            let idx = params.first().copied().unwrap_or(0xFF);
            let Ok(rate) = rate_from_index_8061(idx) else {
                *malformed = true;
                return Err(0x02);
            };
            if !polling.supported_rates.contains(&rate) {
                *malformed = true;
                return Err(0x02);
            }
            polling.current_rate = rate;
            *wrote = true;
            Ok(vec![idx])
        }
        _ => Err(0x07),
    }
}

fn handle_lighting_8070(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    if dev.lighting_feature != Some(FeatureId::COLOR_LEDS) {
        return Err(0x09);
    }
    match fn_id {
        0x00 => Ok(vec![dev.lighting_zones.len() as u8]),
        0x01 => {
            let idx = usize::from(params.first().copied().unwrap_or(0xFF));
            let Some(zone) = dev.lighting_zones.get(idx) else {
                *malformed = true;
                return Err(0x02);
            };
            let loc = zone.location.to_be_bytes();
            Ok(vec![
                zone.zone_id,
                loc[0],
                loc[1],
                zone.effect_ids.len() as u8,
            ])
        }
        0x02 => {
            let zone_id = params.first().copied().unwrap_or(0xFF);
            let eff_idx = usize::from(params.get(1).copied().unwrap_or(0xFF));
            let Some(zone) = dev.lighting_zones.iter().find(|z| z.zone_id == zone_id) else {
                *malformed = true;
                return Err(0x02);
            };
            let Some(&effect_id) = zone.effect_ids.get(eff_idx) else {
                *malformed = true;
                return Err(0x02);
            };
            let be = effect_id.to_be_bytes();
            Ok(vec![zone_id, eff_idx as u8, be[0], be[1]])
        }
        0x03 => {
            if params.len() < 13 || params[12] != 0x00 {
                *malformed = true;
                return Err(0x02);
            }
            let zone_id = params[0];
            let eff_idx = usize::from(params[1]);
            let Some(zone) = dev.lighting_zones.iter().find(|z| z.zone_id == zone_id) else {
                *malformed = true;
                return Err(0x02);
            };
            if eff_idx >= zone.effect_ids.len() {
                *malformed = true;
                return Err(0x02);
            }
            dev.last_lighting_write = Some(params[..13].to_vec());
            *wrote = true;
            Ok(params[..2].to_vec())
        }
        0x08 => {
            if params.first().copied() != Some(0x01) {
                *malformed = true;
                return Err(0x02);
            }
            dev.lighting_sw_control_active = true;
            *wrote = true;
            Ok(vec![0x01])
        }
        _ => Err(0x07),
    }
}

fn handle_lighting_8071(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    if dev.lighting_feature != Some(FeatureId::RGB_EFFECTS) {
        return Err(0x09);
    }
    match fn_id {
        0x00 => {
            if params.len() < 3 || params[2] != 0x00 {
                *malformed = true;
                return Err(0x02);
            }
            let p0 = params[0];
            let p1 = params[1];
            if p0 == 0xFF && p1 == 0xFF {
                return Ok(vec![0xFF, 0xFF, dev.lighting_zones.len() as u8]);
            }
            if p1 == 0xFF {
                let Some(zone) = dev.lighting_zones.iter().find(|z| z.zone_id == p0) else {
                    *malformed = true;
                    return Err(0x02);
                };
                let loc = zone.location.to_be_bytes();
                return Ok(vec![
                    zone.zone_id,
                    0xFF,
                    loc[0],
                    loc[1],
                    zone.effect_ids.len() as u8,
                    0x01,
                ]);
            }
            let Some(zone) = dev.lighting_zones.iter().find(|z| z.zone_id == p0) else {
                *malformed = true;
                return Err(0x02);
            };
            let Some(&effect_id) = zone.effect_ids.get(usize::from(p1)) else {
                *malformed = true;
                return Err(0x02);
            };
            let be = effect_id.to_be_bytes();
            Ok(vec![zone.zone_id, p1, be[0], be[1]])
        }
        0x01 => {
            if params.len() < 13 || params[12] != 0x00 {
                *malformed = true;
                return Err(0x02);
            }
            let zone_id = params[0];
            let eff_idx = usize::from(params[1]);
            let Some(zone) = dev.lighting_zones.iter().find(|z| z.zone_id == zone_id) else {
                *malformed = true;
                return Err(0x02);
            };
            if eff_idx >= zone.effect_ids.len() {
                *malformed = true;
                return Err(0x02);
            }
            dev.last_lighting_write = Some(params[..13].to_vec());
            *wrote = true;
            Ok(params[..2].to_vec())
        }
        0x05 => {
            if params.len() < 3 || params[..3] != [0x01, 0x03, 0x05] {
                *malformed = true;
                return Err(0x02);
            }
            dev.lighting_sw_control_active = true;
            *wrote = true;
            Ok(vec![0x01, 0x03, 0x05])
        }
        _ => Err(0x07),
    }
}

fn handle_per_key_lighting_8081(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    if dev.feature_index_of(FeatureId::PER_KEY_LIGHTING).is_none() {
        return Err(0x09);
    }
    match fn_id {
        0x01 => {
            if params.len() < 16 {
                *malformed = true;
                return Err(0x02);
            }
            let mut updates = Vec::with_capacity(4);
            for slot in 0..4 {
                let base = slot * 4;
                let key_code = params[base];
                if key_code == 0xFF {
                    break;
                }
                if key_code == 0x00 {
                    *malformed = true;
                    return Err(0x02);
                }
                updates.push((
                    key_code,
                    (params[base + 1], params[base + 2], params[base + 3]),
                ));
            }
            if updates.is_empty() {
                *malformed = true;
                return Err(0x02);
            }
            for (key_code, color) in updates {
                dev.per_key_staging.insert(key_code, color);
            }
            *wrote = true;
            Ok(params[..16].to_vec())
        }
        0x06 => {
            if params.len() < 16 {
                *malformed = true;
                return Err(0x02);
            }
            let color = (params[0], params[1], params[2]);
            let mut keys = Vec::with_capacity(13);
            for &key_code in &params[3..16] {
                if key_code == 0xFF {
                    break;
                }
                if key_code == 0x00 {
                    *malformed = true;
                    return Err(0x02);
                }
                keys.push(key_code);
            }
            if keys.is_empty() {
                *malformed = true;
                return Err(0x02);
            }
            for key_code in keys {
                dev.per_key_staging.insert(key_code, color);
            }
            *wrote = true;
            Ok(params[..16].to_vec())
        }
        0x07 => {
            let pending = std::mem::take(&mut dev.per_key_staging);
            dev.per_key_leds.extend(pending);
            dev.per_key_commit_count += 1;
            *wrote = true;
            Ok(Vec::new())
        }
        _ => Err(0x07),
    }
}

fn handle_onboard_8100(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    wrote_flash: &mut bool,
    wrote_host_mode: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(ob) = dev.onboard.as_mut() else {
        return Err(0x09);
    };
    match fn_id {
        0x00 => {
            let sz = ob.sector_size.to_be_bytes();
            Ok(vec![
                ob.memory_model_id,
                ob.profile_format_id,
                ob.macro_format_id,
                ob.profile_count,
                ob.profile_count_oob,
                ob.button_count,
                ob.sector_count,
                sz[0],
                sz[1],
                ob.mechanical_layout,
                ob.various_info,
            ])
        }
        0x01 => {
            let mode_byte = params.first().copied().unwrap_or(0);
            let Ok(mode) = OnboardMode::from_byte(mode_byte) else {
                *malformed = true;
                return Err(0x02);
            };
            ob.mode = mode;
            *wrote = true;
            if mode == OnboardMode::Host {
                *wrote_host_mode = true;
            }
            Ok(vec![mode_byte])
        }
        0x02 => Ok(vec![ob.mode as u8]),
        0x03 => {
            if params.len() < 2 {
                *malformed = true;
                return Err(0x02);
            }
            let sector = u16::from_be_bytes([params[0], params[1]]);
            if sector >= u16::from(ob.sector_count) {
                *malformed = true;
                return Err(0x02);
            }
            ob.active_sector = sector;
            *wrote = true;
            Ok(vec![params[0], params[1]])
        }
        0x04 => {
            let s = ob.active_sector.to_be_bytes();
            Ok(vec![s[0], s[1]])
        }
        0x05 => {
            if dev.g305_unwritten_sector_quirk {
                return Err(0x02);
            }
            if params.len() < 4 {
                *malformed = true;
                return Err(0x02);
            }
            let sector = u16::from_be_bytes([params[0], params[1]]);
            let offset = u16::from_be_bytes([params[2], params[3]]);
            let end = usize::from(offset).saturating_add(16);
            if sector >= u16::from(ob.sector_count) || end > usize::from(ob.sector_size) {
                *malformed = true;
                return Err(0x02);
            }
            let Some(data) = ob.sectors.get(&sector) else {
                return Err(0x02);
            };
            let mut chunk = data[usize::from(offset)..end].to_vec();
            if dev.corrupt_onboard_crc && sector == 1 && end == usize::from(ob.sector_size) {
                if let Some(last) = chunk.last_mut() {
                    *last ^= 0xFF;
                }
            }
            Ok(chunk)
        }
        0x06 => {
            if params.len() < 6 {
                *malformed = true;
                return Err(0x02);
            }
            let sector = u16::from_be_bytes([params[0], params[1]]);
            let offset = u16::from_be_bytes([params[2], params[3]]);
            let count = u16::from_be_bytes([params[4], params[5]]);
            if sector >= u16::from(ob.sector_count)
                || usize::from(offset).saturating_add(usize::from(count))
                    > usize::from(ob.sector_size)
            {
                *malformed = true;
                return Err(0x02);
            }
            dev.pending_write_addr = Some((
                sector,
                offset,
                count,
                Vec::with_capacity(usize::from(count)),
            ));
            *wrote = true;
            *wrote_flash = true;
            Ok(params[..6].to_vec())
        }
        0x07 => {
            if params.len() < 16 {
                *malformed = true;
                return Err(0x02);
            }
            let Some((_, _, expected_count, ref mut buf)) = dev.pending_write_addr else {
                *malformed = true;
                return Err(0x02);
            };
            let remaining = usize::from(expected_count).saturating_sub(buf.len());
            let take = remaining.min(16);
            buf.extend_from_slice(&params[..take]);
            *wrote = true;
            *wrote_flash = true;
            Ok(Vec::new())
        }
        0x08 => {
            let Some((sector, offset, expected_count, buf)) = dev.pending_write_addr.take() else {
                *malformed = true;
                return Err(0x02);
            };
            let start = usize::from(offset);
            let end = start + usize::from(expected_count);
            let Some(dest) = ob.sectors.get_mut(&sector) else {
                return Err(0x02);
            };
            if buf.len() != usize::from(expected_count) || end > dest.len() {
                *malformed = true;
                return Err(0x02);
            }
            dest[start..end].copy_from_slice(&buf);
            *wrote = true;
            *wrote_flash = true;
            Ok(Vec::new())
        }
        0x0B => Ok(vec![ob.active_dpi_index]),
        0x0C => {
            ob.active_dpi_index = params.first().copied().unwrap_or(0);
            *wrote = true;
            Ok(vec![ob.active_dpi_index])
        }
        _ => Err(0x07),
    }
}

fn handle_sidetone_8300(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(level) = dev.sidetone_percent.as_mut() else {
        return Err(0x09);
    };
    match fn_id {
        0x00 => Ok(vec![*level]),
        0x01 => {
            let next = params.first().copied().unwrap_or(0xFF);
            if next > 100 {
                *malformed = true;
                return Err(0x02);
            }
            *level = next;
            *wrote = true;
            Ok(vec![next])
        }
        _ => Err(0x07),
    }
}

fn handle_equalizer_8310(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    let Some(eq) = dev.equalizer.as_mut() else {
        return Err(0x09);
    };
    let count = eq.frequencies_hz.len();
    match fn_id {
        0x00 => {
            let db_range = eq.db_max.max((-eq.db_min).max(0)) as u8;
            Ok(vec![
                count as u8,
                db_range,
                eq.capabilities,
                eq.db_min as u8,
                eq.db_max as u8,
            ])
        }
        0x01 => {
            let start = usize::from(params.first().copied().unwrap_or(0));
            if start >= count {
                return Err(0x02);
            }
            let take = (count - start).min(7);
            let mut out = Vec::with_capacity(1 + take * 2);
            out.push(start as u8);
            for &freq in &eq.frequencies_hz[start..start + take] {
                out.extend_from_slice(&freq.to_be_bytes());
            }
            Ok(out)
        }
        0x02 => {
            let location = params.first().copied().unwrap_or(0);
            if eq.rejected_locations.contains(&location) {
                return Err(0x02);
            }
            match location {
                0x00 => Ok(eq.eeprom_gains_db.iter().map(|&g| g as u8).collect()),
                0x01 => Ok(eq.ram_gains_db.iter().map(|&g| g as u8).collect()),
                _ => {
                    *malformed = true;
                    Err(0x02)
                }
            }
        }
        0x03 => {
            if params.len() < 1 + count {
                *malformed = true;
                return Err(0x02);
            }
            let persistence = params[0];
            if !matches!(persistence, 0x00..=0x02) {
                *malformed = true;
                return Err(0x02);
            }
            if eq.rejected_persistences.contains(&persistence) {
                return Err(0x02);
            }
            let mut next = Vec::with_capacity(count);
            for &raw in &params[1..1 + count] {
                let g = raw as i8;
                if !(eq.db_min..=eq.db_max).contains(&g) {
                    *malformed = true;
                    return Err(0x02);
                }
                next.push(g);
            }
            match persistence {
                0x00 => {
                    eq.ram_gains_db = next;
                }
                0x01 => {
                    eq.ram_gains_db = next.clone();
                    eq.eeprom_gains_db = next;
                }
                0x02 => {
                    eq.eeprom_gains_db = next;
                }
                _ => unreachable!(),
            }
            *wrote = true;
            Ok(params[..1 + count].to_vec())
        }
        _ => Err(0x07),
    }
}

fn handle_controls_1b04(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
) -> Result<Vec<u8>, u8> {
    if fn_id == 0x03 {
        dev.button_mappings.push(params.to_vec());
        *wrote = true;
        Ok(params.to_vec())
    } else {
        Err(0x07)
    }
}

fn handle_disable_keys_4521(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => Ok(vec![dev.disable_keys_mask_caps]),
        0x01 => Ok(vec![dev.disable_keys_mask]),
        0x02 => {
            let Some(&mask) = params.first() else {
                *malformed = true;
                return Err(0x02);
            };
            if (mask & !dev.disable_keys_mask_caps) != 0 {
                *malformed = true;
                return Err(0x02);
            }
            dev.disable_keys_mask = mask;
            *wrote = true;
            Ok(vec![mask])
        }
        _ => Err(0x07),
    }
}

fn handle_disable_keys_4522(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => Ok(vec![dev.disable_keys_max_usages]),
        0x01 => {
            if params.len() < 16 {
                *malformed = true;
                return Err(0x02);
            }
            let incoming: Vec<u8> = params[..16].iter().copied().filter(|&u| u != 0).collect();
            if incoming.is_empty() {
                *malformed = true;
                return Err(0x02);
            }
            for usage in incoming {
                if !dev.disabled_key_usages.contains(&usage) {
                    if dev.disabled_key_usages.len() >= usize::from(dev.disable_keys_max_usages) {
                        *malformed = true;
                        return Err(0x02);
                    }
                    dev.disabled_key_usages.push(usage);
                }
            }
            *wrote = true;
            Ok(Vec::new())
        }
        0x02 => {
            if params.len() < 16 {
                *malformed = true;
                return Err(0x02);
            }
            let to_enable: Vec<u8> = params[..16].iter().copied().filter(|&u| u != 0).collect();
            dev.disabled_key_usages
                .retain(|usage| !to_enable.contains(usage));
            *wrote = true;
            Ok(Vec::new())
        }
        0x03 => {
            dev.disabled_key_usages.clear();
            *wrote = true;
            Ok(Vec::new())
        }
        _ => Err(0x07),
    }
}

fn handle_fn_inversion_simple(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => Ok(vec![u8::from(dev.fn_inversion)]),
        0x01 => {
            let Some(&raw) = params.first() else {
                *malformed = true;
                return Err(0x02);
            };
            if raw > 1 {
                *malformed = true;
                return Err(0x02);
            }
            dev.fn_inversion = raw != 0;
            *wrote = true;
            Ok(vec![raw])
        }
        _ => Err(0x07),
    }
}

fn handle_fn_inversion_40a3(
    dev: &mut VirtualDeviceFirmware,
    fn_id: u8,
    params: &[u8],
    wrote: &mut bool,
    malformed: &mut bool,
) -> Result<Vec<u8>, u8> {
    match fn_id {
        0x00 => {
            let req_host = params.first().copied().unwrap_or(0xFF);
            let host = if req_host == 0xFF {
                dev.fn_inversion_host_index
            } else {
                req_host
            };
            Ok(vec![
                host,
                u8::from(dev.fn_inversion),
                u8::from(dev.fn_inversion_default),
                dev.fn_inversion_caps,
            ])
        }
        0x01 => {
            if params.len() < 2 || params[1] > 1 {
                *malformed = true;
                return Err(0x02);
            }
            let host = if params[0] == 0xFF {
                dev.fn_inversion_host_index
            } else {
                params[0]
            };
            dev.fn_inversion_host_index = host;
            dev.fn_inversion = params[1] != 0;
            *wrote = true;
            Ok(vec![
                host,
                u8::from(dev.fn_inversion),
                u8::from(dev.fn_inversion_default),
                dev.fn_inversion_caps,
            ])
        }
        _ => Err(0x07),
    }
}
