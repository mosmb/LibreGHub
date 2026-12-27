//! Backwards-compatible alias exporting [`NativeHidTransport`] as [`WindowsHidTransport`].

pub use crate::native_transport::{
    NativeHidTransport as WindowsHidTransport, DEFAULT_IO_TIMEOUT_MS,
};
