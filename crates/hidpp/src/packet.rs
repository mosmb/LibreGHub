//! Validated HID++ 2.0 wire packet with strict length enforcement.

use domain::DomainError;

use crate::ReportId;

/// Default software ID nibble used by LibreGHub in outgoing requests.
pub const DEFAULT_SOFTWARE_ID: u8 = 0x0A;

/// Error response marker byte emitted at feature index slot by HID++ 2.0 devices.
pub const HIDPP_ERROR_INDEX: u8 = 0xFF;

/// Error response marker byte emitted at sub-ID slot by HID++ 1.0 devices.
pub const HIDPP10_ERROR_INDEX: u8 = 0x8F;

/// A validated HID++ 2.0 frame whose length always matches its [`ReportId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidppPacket {
    report_id: ReportId,
    device_index: u8,
    feature_index: u8,
    function_id: u8,
    software_id: u8,
    payload: Vec<u8>,
}

impl HidppPacket {
    /// Builds a validated packet, zero-padding shorter payloads or rejecting oversized ones.
    pub fn new(
        report_id: ReportId,
        device_index: u8,
        feature_index: u8,
        function_id: u8,
        software_id: u8,
        params: &[u8],
    ) -> Result<Self, DomainError> {
        if function_id > 0x0F {
            return Err(DomainError::InvalidPacket(format!(
                "function_id 0x{function_id:02X} exceeds 4-bit range"
            )));
        }
        if software_id > 0x0F {
            return Err(DomainError::InvalidPacket(format!(
                "software_id 0x{software_id:02X} exceeds 4-bit range"
            )));
        }
        let max_payload = report_id.payload_len();
        if params.len() > max_payload {
            return Err(DomainError::InvalidPacketLength {
                expected: max_payload,
                actual: params.len(),
            });
        }
        let mut payload = vec![0u8; max_payload];
        payload[..params.len()].copy_from_slice(params);
        Ok(Self {
            report_id,
            device_index,
            feature_index,
            function_id,
            software_id,
            payload,
        })
    }

    /// Builds a packet with an exact payload slice matching [`ReportId::payload_len`].
    pub fn new_exact(
        report_id: ReportId,
        device_index: u8,
        feature_index: u8,
        function_id: u8,
        software_id: u8,
        payload: &[u8],
    ) -> Result<Self, DomainError> {
        let expected = report_id.payload_len();
        if payload.len() != expected {
            return Err(DomainError::InvalidPacketLength {
                expected,
                actual: payload.len(),
            });
        }
        Self::new(
            report_id,
            device_index,
            feature_index,
            function_id,
            software_id,
            payload,
        )
    }

    /// Decodes a raw HID++ 2.0 frame, rejecting any mismatched report length.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DomainError> {
        let first = *bytes
            .first()
            .ok_or_else(|| DomainError::InvalidPacket("empty HID++ frame".into()))?;
        let report_id = ReportId::from_byte(first)?;
        let expected = report_id.frame_len();
        if bytes.len() != expected {
            return Err(DomainError::InvalidPacketLength {
                expected,
                actual: bytes.len(),
            });
        }
        let fn_sw = bytes[3];
        Ok(Self {
            report_id,
            device_index: bytes[1],
            feature_index: bytes[2],
            function_id: (fn_sw >> 4) & 0x0F,
            software_id: fn_sw & 0x0F,
            payload: bytes[ReportId::HEADER_LEN..].to_vec(),
        })
    }

    /// Encodes this packet into exact-length wire bytes.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.report_id.frame_len());
        out.push(self.report_id.as_byte());
        out.push(self.device_index);
        out.push(self.feature_index);
        out.push(((self.function_id & 0x0F) << 4) | (self.software_id & 0x0F));
        out.extend_from_slice(&self.payload);
        out
    }

    /// Returns the report ID.
    #[must_use]
    pub const fn report_id(&self) -> ReportId {
        self.report_id
    }

    /// Returns the device index byte.
    #[must_use]
    pub const fn device_index(&self) -> u8 {
        self.device_index
    }

    /// Returns the dynamic feature index byte.
    #[must_use]
    pub const fn feature_index(&self) -> u8 {
        self.feature_index
    }

    /// Returns the 4-bit function ID.
    #[must_use]
    pub const fn function_id(&self) -> u8 {
        self.function_id
    }

    /// Returns the 4-bit software ID.
    #[must_use]
    pub const fn software_id(&self) -> u8 {
        self.software_id
    }

    /// Returns the validated payload slice.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// Converts a HID++ 2.0 (`0xFF`) or HID++ 1.0 (`0x8F`) error response frame
    /// into [`DomainError::Protocol`].
    pub fn check_error(&self) -> Result<(), DomainError> {
        if self.feature_index == HIDPP_ERROR_INDEX {
            // Wire layout: [report_id, device_idx, 0xFF, feature_idx, (fn<<4)|sw, error_code, 0x00]
            let code = self.payload.get(1).copied().unwrap_or(0);
            let message = match code {
                0x01 => "unknown error",
                0x02 => "invalid argument",
                0x03 => "out of range",
                0x04 => "hardware error",
                0x05 => "Logitech internal error",
                0x06 => "invalid feature index",
                0x07 => "invalid function ID",
                0x08 => "device busy",
                0x09 => "unsupported feature",
                _ => "unspecified protocol error",
            };
            return Err(DomainError::Protocol {
                code,
                message: message.to_string(),
            });
        }
        if self.feature_index == HIDPP10_ERROR_INDEX {
            // Wire layout: [0x10, device_idx, 0x8F, sub_id, address, error_code, 0x00]
            let code = self.payload.get(1).copied().unwrap_or(0);
            let message = match code {
                0x01 => "invalid sub-ID",
                0x02 => "invalid address",
                0x03 => "invalid value",
                0x04 => "connect fail",
                0x05 => "too many devices",
                0x06 => "already exists",
                0x07 => "busy",
                0x08 => "unknown device",
                0x09 => "device offline / resource error",
                0x0A => "request unavailable",
                0x0B => "invalid parameter value",
                0x0C => "wrong PIN code",
                _ => "unspecified HID++ 1.0 protocol error",
            };
            return Err(DomainError::Protocol {
                code,
                message: message.to_string(),
            });
        }
        Ok(())
    }
}
