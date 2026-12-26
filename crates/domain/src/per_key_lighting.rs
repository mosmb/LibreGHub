//! Validated per-key RGB lighting frame for HID++ 2.0 `0x8081` (`PerKeyLightingV2`).

use crate::{tkl_matrix_keys, validate_key_code, DomainError, KeyLedColor, PerKeyPreset, RgbColor};

/// A validated batch of per-key LED colors and brightness percentage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerKeyLightingFrame {
    /// Validated, deduplicated per-key LED assignments in deterministic order.
    pub entries: Vec<KeyLedColor>,
    /// Global brightness scaling percentage (`0..=100`).
    pub brightness: u8,
}

impl PerKeyLightingFrame {
    /// Constructs a validated frame, deduplicating duplicate keycodes (last entry wins).
    pub fn new(entries: Vec<KeyLedColor>, brightness: u8) -> Result<Self, DomainError> {
        if brightness > 100 {
            return Err(DomainError::Validation(format!(
                "per-key lighting brightness {brightness} exceeds 100%"
            )));
        }
        let mut slot_by_key = [usize::MAX; 256];
        let mut deduped: Vec<KeyLedColor> = Vec::with_capacity(entries.len());
        for entry in entries {
            validate_key_code(entry.key_code)?;
            let idx = usize::from(entry.key_code);
            if slot_by_key[idx] != usize::MAX {
                deduped[slot_by_key[idx]].color = entry.color;
            } else {
                slot_by_key[idx] = deduped.len();
                deduped.push(entry);
            }
        }
        Ok(Self {
            entries: deduped,
            brightness,
        })
    }

    /// Builds a TKL matrix frame for a built-in [`PerKeyPreset`].
    pub fn from_preset(
        preset: PerKeyPreset,
        accent: RgbColor,
        base: RgbColor,
        brightness: u8,
    ) -> Result<Self, DomainError> {
        let matrix = tkl_matrix_keys();
        let entries = if preset == PerKeyPreset::Off {
            let black = RgbColor::new(0, 0, 0);
            matrix
                .iter()
                .map(|&key_code| KeyLedColor {
                    key_code,
                    color: black,
                })
                .collect()
        } else {
            let highlight = preset.highlight_keys();
            matrix
                .iter()
                .map(|&key_code| KeyLedColor {
                    key_code,
                    color: if highlight.contains(&key_code) {
                        accent
                    } else {
                        base
                    },
                })
                .collect()
        };
        Self::new(entries, brightness)
    }

    /// Returns `true` when the frame contains no key assignments.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the number of unique keys in this frame.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
