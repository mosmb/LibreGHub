//! Keyboard Fn-key inversion state (`0x40A0`, `0x40A2`, `0x40A3`).

/// Read or desired state of keyboard `F1..=F12` vs media/special key inversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FnInversionState {
    /// Whether `F1..=F12` inversion is currently active.
    pub inverted: bool,
    /// Power-on default inversion reported by `0x40A3`, if available.
    pub default_inverted: Option<bool>,
    /// Host slot reported by `0x40A3` (`0xFF` denotes the current host on requests).
    pub host_index: Option<u8>,
    /// Capability flags byte reported by `0x40A3`, if available.
    pub capabilities: Option<u8>,
}

impl FnInversionState {
    /// Sentinel host index selecting the currently active host on `0x40A3`.
    pub const CURRENT_HOST: u8 = 0xFF;

    /// Constructs state for single-host features (`0x40A0` / `0x40A2`).
    #[must_use]
    pub const fn simple(inverted: bool) -> Self {
        Self {
            inverted,
            default_inverted: None,
            host_index: None,
            capabilities: None,
        }
    }

    /// Constructs state for multi-host `0x40A3`.
    #[must_use]
    pub const fn multi_host(
        host_index: u8,
        inverted: bool,
        default_inverted: bool,
        capabilities: u8,
    ) -> Self {
        Self {
            inverted,
            default_inverted: Some(default_inverted),
            host_index: Some(host_index),
            capabilities: Some(capabilities),
        }
    }
}
