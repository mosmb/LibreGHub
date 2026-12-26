//! Typed domain errors across validation, safety, protocol, and storage layers.

use std::fmt;

/// Error type shared across domain, protocol, data, and UI boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// Input value violates a domain invariant.
    Validation(String),
    /// Device does not support the requested capability or feature.
    UnsupportedFeature(String),
    /// Requested packet or payload length violates protocol constraints.
    InvalidPacketLength {
        /// Expected byte length.
        expected: usize,
        /// Observed byte length.
        actual: usize,
    },
    /// Unrecognized or malformed HID++ packet framing.
    InvalidPacket(String),
    /// Transport or device reported a protocol error code.
    Protocol {
        /// HID++ error code byte.
        code: u8,
        /// Short diagnostic message.
        message: String,
    },
    /// Device session failed closed into read-only mode.
    ReadOnlyMode {
        /// Reason writes were disabled.
        reason: String,
    },
    /// Mandatory pre-write onboard profile backup failed, so write was aborted.
    BackupFailed(String),
    /// Local storage or serialization failure.
    Storage(String),
    /// Underlying transport error.
    Transport(String),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(msg) => write!(f, "validation error: {msg}"),
            Self::UnsupportedFeature(msg) => write!(f, "unsupported feature: {msg}"),
            Self::InvalidPacketLength { expected, actual } => {
                write!(
                    f,
                    "invalid packet length: expected {expected} bytes, got {actual}"
                )
            }
            Self::InvalidPacket(msg) => write!(f, "invalid packet: {msg}"),
            Self::Protocol { code, message } => {
                write!(f, "HID++ protocol error 0x{code:02X}: {message}")
            }
            Self::ReadOnlyMode { reason } => write!(f, "device is in read-only mode: {reason}"),
            Self::BackupFailed(msg) => write!(f, "pre-write backup failed: {msg}"),
            Self::Storage(msg) => write!(f, "storage error: {msg}"),
            Self::Transport(msg) => write!(f, "transport error: {msg}"),
        }
    }
}

impl std::error::Error for DomainError {}
