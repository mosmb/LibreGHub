//! Deterministic, zero-unsafe raw-wire virtual Windows USB HID bus for HID++ 2.0 validation.
//!
//! Runs identically on macOS, Linux, and Windows by feeding exact padded Windows `WriteFile`
//! byte buffers through a [`VirtualHidResponder`] and decoding returned `ReadFile` frames
//! through the production [`frame_codec`] and [`collection_filter`] pipelines.

use domain::{DeviceInfo, DomainError, UsbId};
use hidpp::{HidTransport, HidppPacket, ProtocolVersion};

use crate::collection_filter::{
    classify_usb_device, collection_matches_hidpp, deduplicate_hidpp_collections,
    is_shared_receiver_usb_id, HidCollectionInfo, HidReportCaps, USAGE_PAGE_GENERIC_DESKTOP,
    USAGE_PAGE_HIDPP_SHORT_LONG,
};
use crate::device_probe::probe_and_deduplicate_with;
use crate::frame_codec::{
    decode_input_report, encode_padded_output_report, exchange_with_retry_policy,
    is_busy_hidpp_error, is_matching_response, is_retryable_hidpp_error, RETRY_BACKOFF_MS,
};

/// Logical Windows HID collection handle delivering an input frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireChannel {
    /// Primary collection handle (commonly 20-byte `&col02`, 64-byte, or 7-byte).
    Primary,
    /// Sibling 7-byte Short collection handle (`&col01`) on the same physical interface.
    SiblingShort,
}

/// Raw Windows `ReadFile` buffer paired with the collection handle that received it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawWireFrame {
    /// Channel on which the frame arrived.
    pub channel: WireChannel,
    /// Exact raw bytes returned by the virtual device (7, 20, or 64 bytes).
    pub bytes: Vec<u8>,
}

impl RawWireFrame {
    /// Constructs a raw frame on [`WireChannel::Primary`].
    #[must_use]
    pub fn primary(bytes: Vec<u8>) -> Self {
        Self {
            channel: WireChannel::Primary,
            bytes,
        }
    }

    /// Constructs a raw frame on [`WireChannel::SiblingShort`].
    #[must_use]
    pub fn sibling_short(bytes: Vec<u8>) -> Self {
        Self {
            channel: WireChannel::SiblingShort,
            bytes,
        }
    }
}

/// Recorded raw-wire transaction capturing exact TX bytes, RX frames, and retry sleeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireExchangeRecord {
    /// Exact padded output report passed to the responder.
    pub tx: Vec<u8>,
    /// Exact raw input frames returned by the responder for this attempt.
    pub rx_frames: Vec<RawWireFrame>,
    /// Backoff sleep durations (in milliseconds) triggered after this attempt.
    pub sleeps_ms: Vec<u32>,
}

/// Raw-byte virtual USB HID firmware responder.
///
/// Implementations receive exact padded Windows `WriteFile` byte slices (7, 20, or 64 bytes)
/// and return exact raw `ReadFile` buffers, including unsolicited broadcasts and `0x8F` errors.
pub trait VirtualHidResponder {
    /// Processes one raw padded output report and returns zero or more raw input frames.
    fn handle_output_report(
        &mut self,
        output_bytes: &[u8],
    ) -> Result<Vec<RawWireFrame>, DomainError>;
}

impl<R: VirtualHidResponder + ?Sized> VirtualHidResponder for &mut R {
    fn handle_output_report(
        &mut self,
        output_bytes: &[u8],
    ) -> Result<Vec<RawWireFrame>, DomainError> {
        (**self).handle_output_report(output_bytes)
    }
}

/// Virtual USB HID device declaring its raw Windows top-level collections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualUsbDevice {
    /// USB vendor/product ID.
    pub usb_id: UsbId,
    /// Raw enumerated HID interface collections (including non-HID++ decoys).
    pub collections: Vec<HidCollectionInfo>,
}

impl VirtualUsbDevice {
    /// Builds a realistic Windows HID interface path for a given USB ID, interface, and collection.
    #[must_use]
    pub fn windows_hid_path(
        usb_id: UsbId,
        mi: u8,
        col: u8,
        instance_tag: u32,
        trailing_index: u16,
    ) -> String {
        format!(
            r"\\?\hid#vid_{:04x}&pid_{:04x}&mi_{mi:02x}&col{col:02x}#8&{instance_tag:08x}&0&{trailing_index:04x}#{{4d1e55b2-f16f-11cf-88cb-001111000030}}",
            usb_id.vid, usb_id.pid
        )
    }

    /// Creates a standard split-collection Logitech device with a decoy Generic Desktop mouse
    /// collection, `&col01` 7-byte Short, `&col02` 20-byte Long, and `&col03` 64-byte VeryLong.
    #[must_use]
    pub fn split_lightspeed_collections(usb_id: UsbId, instance_tag: u32) -> Self {
        let decoy = HidCollectionInfo::new(
            Self::windows_hid_path(usb_id, 0x00, 0x01, instance_tag, 0x0000),
            usb_id,
            HidReportCaps {
                usage_page: USAGE_PAGE_GENERIC_DESKTOP,
                usage: 0x0002,
                input_report_len: 8,
                output_report_len: 0,
                feature_report_len: 0,
            },
            format!("{usb_id} up=0x0001 u=0x0002 in=8 out=0 (decoy)"),
        );
        let short_col = HidCollectionInfo::new(
            Self::windows_hid_path(usb_id, 0x02, 0x01, instance_tag, 0x0000),
            usb_id,
            HidReportCaps {
                usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
                usage: 0x0001,
                input_report_len: 7,
                output_report_len: 7,
                feature_report_len: 0,
            },
            format!("{usb_id} up=0xFF00 u=0x0001 in=7 out=7 (virtual)"),
        );
        let long_col = HidCollectionInfo::new(
            Self::windows_hid_path(usb_id, 0x02, 0x02, instance_tag, 0x0001),
            usb_id,
            HidReportCaps {
                usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
                usage: 0x0002,
                input_report_len: 20,
                output_report_len: 20,
                feature_report_len: 0,
            },
            format!("{usb_id} up=0xFF00 u=0x0002 in=20 out=20 (virtual)"),
        );
        let very_long_col = HidCollectionInfo::new(
            Self::windows_hid_path(usb_id, 0x02, 0x03, instance_tag, 0x0002),
            usb_id,
            HidReportCaps {
                usage_page: USAGE_PAGE_HIDPP_SHORT_LONG,
                usage: 0x0004,
                input_report_len: 64,
                output_report_len: 64,
                feature_report_len: 0,
            },
            format!("{usb_id} up=0xFF00 u=0x0004 in=64 out=64 (virtual)"),
        );
        Self {
            usb_id,
            collections: vec![decoy, short_col, long_col, very_long_col],
        }
    }
}

/// Pure-Rust virtual Windows USB HID bus applying production filtering and deduplication.
#[derive(Debug, Default, Clone)]
pub struct VirtualHidBus {
    devices: Vec<VirtualUsbDevice>,
}

impl VirtualHidBus {
    /// Creates an empty virtual USB HID bus.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a virtual USB device with its raw collections to the bus.
    pub fn add_device(&mut self, device: VirtualUsbDevice) {
        self.devices.push(device);
    }

    /// Returns every raw un-filtered collection across all attached devices.
    #[must_use]
    pub fn raw_collections(&self) -> Vec<HidCollectionInfo> {
        self.devices
            .iter()
            .flat_map(|dev| dev.collections.iter().cloned())
            .collect()
    }

    /// Runs production `filter_hidpp_collections` and `deduplicate_hidpp_collections`.
    #[must_use]
    pub fn enumerate_interfaces(&self) -> Vec<HidCollectionInfo> {
        deduplicate_hidpp_collections(self.raw_collections())
    }
}

/// Raw-wire HID++ 2.0 transport executing the full production Windows frame/retry pipeline.
pub struct VirtualHidTransport<R: VirtualHidResponder> {
    device_info: DeviceInfo,
    device_index: u8,
    caps: HidReportCaps,
    sibling_short_caps: Option<HidReportCaps>,
    responder: R,
    recorded_exchanges: Vec<WireExchangeRecord>,
}

impl<R: VirtualHidResponder> VirtualHidTransport<R> {
    /// Opens a validated deduplicated HID++ collection against a virtual firmware responder.
    pub fn open(
        collection: &HidCollectionInfo,
        device_index: u8,
        responder: R,
    ) -> Result<Self, DomainError> {
        if !collection_matches_hidpp(collection.usb_id, collection.caps) {
            return Err(DomainError::Transport(
                "refusing to open non-HID++ or non-Logitech collection".into(),
            ));
        }
        let mut device_info = classify_usb_device(collection.usb_id);
        if is_shared_receiver_usb_id(collection.usb_id) {
            device_info.id = format!("{}-slot-{device_index:02x}", device_info.id);
        }
        let sibling_short_caps = if collection.sibling_short_path.is_some() {
            collection
                .sibling_short_caps
                .filter(|caps| collection_matches_hidpp(collection.usb_id, *caps))
        } else {
            None
        };
        Ok(Self {
            device_info,
            device_index,
            caps: collection.caps,
            sibling_short_caps,
            responder,
            recorded_exchanges: Vec::new(),
        })
    }

    /// Probes candidate device indices on this interface using the production probe policy
    /// (`is_busy_hidpp_error`), ephemeral hardware deduplication, and recording every raw TX/RX
    /// frame and backoff sleep.
    pub fn probe_device_indices(&mut self) -> Result<Vec<(u8, ProtocolVersion)>, DomainError> {
        let usb_id = self.device_info.usb_id;
        let original_index = self.device_index;
        let found = probe_and_deduplicate_with(usb_id, |dev_idx, req| {
            self.device_index = dev_idx;
            self.exchange_with_policy(req, is_busy_hidpp_error)
        });
        self.device_index = original_index;
        Ok(found)
    }

    /// Returns the primary collection report capabilities.
    #[must_use]
    pub const fn caps(&self) -> HidReportCaps {
        self.caps
    }

    /// Returns the sibling 7-byte Short collection capabilities, if attached.
    #[must_use]
    pub const fn sibling_short_caps(&self) -> Option<HidReportCaps> {
        self.sibling_short_caps
    }

    /// Returns a shared reference to the underlying responder.
    #[must_use]
    pub const fn responder(&self) -> &R {
        &self.responder
    }

    /// Returns a mutable reference to the underlying responder.
    pub fn responder_mut(&mut self) -> &mut R {
        &mut self.responder
    }

    /// Consumes the transport and returns the underlying responder.
    #[must_use]
    pub fn into_responder(self) -> R {
        self.responder
    }

    /// Returns every raw-wire exchange recorded since open or the last clear.
    #[must_use]
    pub fn recorded_exchanges(&self) -> &[WireExchangeRecord] {
        &self.recorded_exchanges
    }

    /// Clears recorded wire exchanges.
    pub fn clear_recorded_exchanges(&mut self) {
        self.recorded_exchanges.clear();
    }

    /// Returns all backoff sleep durations (ms) recorded across all exchanges.
    #[must_use]
    pub fn total_sleeps_ms(&self) -> Vec<u32> {
        self.recorded_exchanges
            .iter()
            .flat_map(|rec| rec.sleeps_ms.iter().copied())
            .collect()
    }

    fn exchange_with_policy<P>(
        &mut self,
        request: &HidppPacket,
        should_retry: P,
    ) -> Result<HidppPacket, DomainError>
    where
        P: FnMut(&HidppPacket) -> bool,
    {
        let caps = self.caps;
        let sibling_short_caps = self.sibling_short_caps;
        let responder = &mut self.responder;
        let start_len = self.recorded_exchanges.len();
        let log = &mut self.recorded_exchanges;
        let mut sleeps: Vec<u32> = Vec::new();
        let result = exchange_with_retry_policy(
            &RETRY_BACKOFF_MS,
            || exchange_once_wire(caps, sibling_short_caps, responder, log, request),
            should_retry,
            |delay_ms| sleeps.push(delay_ms as u32),
        );
        for (idx, delay_ms) in sleeps.into_iter().enumerate() {
            if let Some(record) = log.get_mut(start_len + idx) {
                record.sleeps_ms.push(delay_ms);
            }
        }
        result
    }
}

fn exchange_once_wire<R: VirtualHidResponder>(
    caps: HidReportCaps,
    sibling_short_caps: Option<HidReportCaps>,
    responder: &mut R,
    log: &mut Vec<WireExchangeRecord>,
    request: &HidppPacket,
) -> Result<HidppPacket, DomainError> {
    let padded = encode_padded_output_report(request, caps.output_report_len)?;
    let rx_frames = match responder.handle_output_report(&padded) {
        Ok(frames) => frames,
        Err(err) => {
            log.push(WireExchangeRecord {
                tx: padded,
                rx_frames: Vec::new(),
                sleeps_ms: Vec::new(),
            });
            return Err(err);
        }
    };
    let mut matched = None;
    for frame in &rx_frames {
        let expected_len = match frame.channel {
            WireChannel::Primary => Some(caps.input_report_len),
            WireChannel::SiblingShort => sibling_short_caps.map(|c| c.input_report_len),
        };
        let Some(len) = expected_len else {
            continue;
        };
        if let Ok(candidate) = decode_input_report(&frame.bytes, len) {
            if is_matching_response(request, &candidate) && matched.is_none() {
                matched = Some(candidate);
            }
        }
    }
    log.push(WireExchangeRecord {
        tx: padded,
        rx_frames,
        sleeps_ms: Vec::new(),
    });
    matched.ok_or_else(|| {
        DomainError::Transport("timed out waiting for matching HID++ response".into())
    })
}

impl<R: VirtualHidResponder> HidTransport for VirtualHidTransport<R> {
    fn device_info(&self) -> &DeviceInfo {
        &self.device_info
    }

    fn device_index(&self) -> u8 {
        self.device_index
    }

    fn exchange(&mut self, request: &HidppPacket) -> Result<HidppPacket, DomainError> {
        self.exchange_with_policy(request, is_retryable_hidpp_error)
    }

    fn exchange_non_idempotent(
        &mut self,
        request: &HidppPacket,
    ) -> Result<HidppPacket, DomainError> {
        exchange_once_wire(
            self.caps,
            self.sibling_short_caps,
            &mut self.responder,
            &mut self.recorded_exchanges,
            request,
        )
    }
}
