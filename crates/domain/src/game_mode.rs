//! Validated keyboard Game Mode / Disable Keys configuration (`0x4521` & `0x4522`).

use crate::DomainError;

/// `0x4521` bitmask: Caps Lock (`0x39`).
pub const GAME_MODE_CAPS_LOCK: u8 = 0x01;
/// `0x4521` bitmask: Num Lock (`0x53`).
pub const GAME_MODE_NUM_LOCK: u8 = 0x02;
/// `0x4521` bitmask: Scroll Lock (`0x47`).
pub const GAME_MODE_SCROLL_LOCK: u8 = 0x04;
/// `0x4521` bitmask: Insert (`0x49`).
pub const GAME_MODE_INSERT: u8 = 0x08;
/// `0x4521` bitmask: Windows / Super (`0xE3` / `0xE7`).
pub const GAME_MODE_WINDOWS: u8 = 0x10;
/// Union of all defined `0x4521` lock/system key disable bits.
pub const GAME_MODE_ALL_KNOWN_MASK: u8 = GAME_MODE_CAPS_LOCK
    | GAME_MODE_NUM_LOCK
    | GAME_MODE_SCROLL_LOCK
    | GAME_MODE_INSERT
    | GAME_MODE_WINDOWS;

/// Validated set of disabled keys for keyboard Game Mode (`0x4521` mask and/or `0x4522` usages).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameModeConfig {
    disabled_mask: u8,
    disabled_usages: Vec<u8>,
}

impl GameModeConfig {
    /// Creates a validated configuration for fixed mask and/or arbitrary HID usages.
    pub fn new(disabled_mask: u8, disabled_usages: Vec<u8>) -> Result<Self, DomainError> {
        if (disabled_mask & !GAME_MODE_ALL_KNOWN_MASK) != 0 {
            return Err(DomainError::Validation(format!(
                "game mode mask 0x{disabled_mask:02X} contains unknown bits outside 0x{GAME_MODE_ALL_KNOWN_MASK:02X}"
            )));
        }
        let mut seen = [false; 256];
        let mut deduped = Vec::with_capacity(disabled_usages.len());
        for usage in disabled_usages {
            if usage == 0x00 {
                return Err(DomainError::Validation(
                    "game mode HID usage 0x00 is reserved and cannot be disabled".into(),
                ));
            }
            if !seen[usize::from(usage)] {
                seen[usize::from(usage)] = true;
                deduped.push(usage);
            }
        }
        Ok(Self {
            disabled_mask,
            disabled_usages: deduped,
        })
    }

    /// Creates a mask-based configuration for `0x4521`.
    pub fn from_mask(mask: u8) -> Result<Self, DomainError> {
        Self::new(mask, Vec::new())
    }

    /// Creates a usage-list configuration for `0x4522`.
    pub fn from_usages(usages: Vec<u8>) -> Result<Self, DomainError> {
        Self::new(0, usages)
    }

    /// Returns a configuration with all keys enabled (Game Mode off).
    #[must_use]
    pub const fn off() -> Self {
        Self {
            disabled_mask: 0,
            disabled_usages: Vec::new(),
        }
    }

    /// Returns a preset disabling Windows/Super keys (`0x10` / `0xE3`, `0xE7`).
    #[must_use]
    pub fn windows_key_locked() -> Self {
        Self {
            disabled_mask: GAME_MODE_WINDOWS,
            disabled_usages: vec![0xE3, 0xE7],
        }
    }

    /// Returns the validated `0x4521` lock/system key disable bitmask (subset of `0x1F`).
    #[must_use]
    pub const fn disabled_mask(&self) -> u8 {
        self.disabled_mask
    }

    /// Returns the validated, deduplicated non-zero `0x4522` USB HID usages.
    #[must_use]
    pub fn disabled_usages(&self) -> &[u8] {
        &self.disabled_usages
    }

    /// Returns `true` when at least one mask bit or HID usage is disabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.disabled_mask != 0 || !self.disabled_usages.is_empty()
    }
}
