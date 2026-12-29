//! Dynamic RAM-only LIGHTSYNC generators (`ScreenSampler`, `AudioVisualizer`, `MultiDeviceSyncAnimator`).

use std::collections::BTreeMap;

use domain::RgbColor;

/// Minimum interval between emitted RAM RGB frames (`34 ms` ≈ `29.4 Hz`, strictly `<= 30 Hz`).
pub const MIN_FRAME_INTERVAL_MS: u64 = 34;

/// Pure downsampler turning RGBA capture buffers into smooth per-zone or per-key RGB frames.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScreenSampler;

impl ScreenSampler {
    /// Averages `zone_count` horizontal slices of an RGBA buffer into RGB colors.
    #[must_use]
    pub fn sample_zones(
        rgba: &[u8],
        width: usize,
        height: usize,
        zone_count: usize,
    ) -> Vec<RgbColor> {
        if zone_count == 0 || width == 0 || height == 0 {
            return Vec::new();
        }
        let expected = width.saturating_mul(height).saturating_mul(4);
        if rgba.len() < expected || expected == 0 {
            return vec![RgbColor::new(0, 0, 0); zone_count];
        }
        (0..zone_count)
            .map(|zone| {
                let x_start = (zone * width) / zone_count;
                let x_end = (((zone + 1) * width) / zone_count)
                    .max(x_start + 1)
                    .min(width);
                average_rect_rgba(rgba, width, x_start, 0, x_end, height)
            })
            .collect()
    }

    /// Averages a `cols x rows` grid over an RGBA buffer (useful for per-key keyboards).
    #[must_use]
    pub fn sample_border_grid(
        rgba: &[u8],
        width: usize,
        height: usize,
        cols: usize,
        rows: usize,
    ) -> Vec<RgbColor> {
        if cols == 0 || rows == 0 || width == 0 || height == 0 {
            return Vec::new();
        }
        let expected = width.saturating_mul(height).saturating_mul(4);
        if rgba.len() < expected || expected == 0 {
            return vec![RgbColor::new(0, 0, 0); cols.saturating_mul(rows)];
        }
        let mut out = Vec::with_capacity(cols.saturating_mul(rows));
        for row in 0..rows {
            let y_start = (row * height) / rows;
            let y_end = (((row + 1) * height) / rows).max(y_start + 1).min(height);
            for col in 0..cols {
                let x_start = (col * width) / cols;
                let x_end = (((col + 1) * width) / cols).max(x_start + 1).min(width);
                out.push(average_rect_rgba(
                    rgba, width, x_start, y_start, x_end, y_end,
                ));
            }
        }
        out
    }
}

fn average_rect_rgba(
    rgba: &[u8],
    width: usize,
    x_start: usize,
    y_start: usize,
    x_end: usize,
    y_end: usize,
) -> RgbColor {
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut count = 0u64;
    for y in y_start..y_end {
        let row_base = y * width * 4;
        for x in x_start..x_end {
            let idx = row_base + x * 4;
            sum_r += u64::from(rgba[idx]);
            sum_g += u64::from(rgba[idx + 1]);
            sum_b += u64::from(rgba[idx + 2]);
            count += 1;
        }
    }
    if count == 0 {
        return RgbColor::new(0, 0, 0);
    }
    RgbColor::new(
        (sum_r / count) as u8,
        (sum_g / count) as u8,
        (sum_b / count) as u8,
    )
}

/// Pure reactive audio peak/band energy mapper producing per-zone or per-key RGB frames.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioVisualizer;

impl AudioVisualizer {
    /// Maps normalized audio energy bands (`0.0..=1.0`, NaN-safe) into `target_count` RGB colors.
    #[must_use]
    pub fn render_bands(
        bands: &[f32],
        target_count: usize,
        low_color: RgbColor,
        peak_color: RgbColor,
    ) -> Vec<RgbColor> {
        if target_count == 0 {
            return Vec::new();
        }
        if bands.is_empty() {
            return vec![RgbColor::new(0, 0, 0); target_count];
        }
        (0..target_count)
            .map(|idx| {
                let band_idx = (idx * bands.len()) / target_count;
                let raw = bands[band_idx];
                let energy = if raw.is_finite() {
                    raw.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                scale_rgb(lerp_rgb(low_color, peak_color, energy), energy)
            })
            .collect()
    }
}

/// Synchronization pattern shared across mouse, keyboard, and headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncPattern {
    /// Phase-locked rainbow hue wave (`120°` offsets across devices).
    Wave {
        /// Full wave cycle duration in milliseconds (`>= 100`).
        speed_ms: u16,
    },
    /// Synchronized breathing pulse on a fixed color.
    Breathing {
        /// Base color pulsed across all devices.
        color: RgbColor,
        /// Full breathing period in milliseconds (`>= 100`).
        speed_ms: u16,
    },
}

/// Phase-locked RGB frame emitted for a Logitech G trio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiDeviceFrame {
    /// Mouse RAM color frame.
    pub mouse: RgbColor,
    /// Keyboard RAM color frame.
    pub keyboard: RgbColor,
    /// Headset RAM color frame.
    pub headset: RgbColor,
}

/// Deterministic phase-locked RGB animator across mouse, keyboard, and headset.
#[derive(Debug, Clone, Copy, Default)]
pub struct MultiDeviceSyncAnimator;

impl MultiDeviceSyncAnimator {
    /// Samples a synchronized frame at monotonic timestamp `now_ms`.
    #[must_use]
    pub fn sample_trio(pattern: SyncPattern, now_ms: u64) -> MultiDeviceFrame {
        match pattern {
            SyncPattern::Wave { speed_ms } => {
                let period = u64::from(speed_ms.max(100));
                let phase = ((now_ms % period) as f32) / (period as f32);
                MultiDeviceFrame {
                    mouse: hsv_to_rgb(phase, 1.0, 1.0),
                    keyboard: hsv_to_rgb((phase + 1.0 / 3.0).fract(), 1.0, 1.0),
                    headset: hsv_to_rgb((phase + 2.0 / 3.0).fract(), 1.0, 1.0),
                }
            }
            SyncPattern::Breathing { color, speed_ms } => {
                let period = u64::from(speed_ms.max(100));
                let phase = ((now_ms % period) as f32) / (period as f32);
                let wave = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
                let c = scale_rgb(color, wave.clamp(0.0, 1.0));
                MultiDeviceFrame {
                    mouse: c,
                    keyboard: c,
                    headset: c,
                }
            }
        }
    }
}

/// Rate-limiter (`<= 30 Hz`) and unchanged-frame suppressor eliminating redundant USB TX.
#[derive(Debug, Clone)]
pub struct FrameRateLimiter {
    min_interval_ms: u64,
    last_emit_ms: BTreeMap<String, u64>,
    last_frame: BTreeMap<String, Vec<RgbColor>>,
}

impl Default for FrameRateLimiter {
    fn default() -> Self {
        Self::new(MIN_FRAME_INTERVAL_MS)
    }
}

impl FrameRateLimiter {
    /// Creates a rate limiter enforcing at least `min_interval_ms` between frames per device.
    #[must_use]
    pub fn new(min_interval_ms: u64) -> Self {
        Self {
            min_interval_ms: min_interval_ms.max(MIN_FRAME_INTERVAL_MS),
            last_emit_ms: BTreeMap::new(),
            last_frame: BTreeMap::new(),
        }
    }

    /// Returns `Some(frame)` only when rate-limit window elapsed AND frame differs from last emit.
    pub fn filter_frame(
        &mut self,
        device_id: &str,
        now_ms: u64,
        frame: Vec<RgbColor>,
    ) -> Option<Vec<RgbColor>> {
        if let Some(&prev_ms) = self.last_emit_ms.get(device_id) {
            if now_ms.saturating_sub(prev_ms) < self.min_interval_ms {
                return None;
            }
        }
        if self.last_frame.get(device_id) == Some(&frame) {
            return None;
        }
        self.last_emit_ms.insert(device_id.to_string(), now_ms);
        self.last_frame.insert(device_id.to_string(), frame.clone());
        Some(frame)
    }

    /// Clears cached frame state (for example on profile switch or reconnect).
    pub fn reset(&mut self) {
        self.last_emit_ms.clear();
        self.last_frame.clear();
    }
}

fn lerp_rgb(a: RgbColor, b: RgbColor, t: f32) -> RgbColor {
    let inv = 1.0 - t;
    RgbColor::new(
        (f32::from(a.r) * inv + f32::from(b.r) * t)
            .round()
            .clamp(0.0, 255.0) as u8,
        (f32::from(a.g) * inv + f32::from(b.g) * t)
            .round()
            .clamp(0.0, 255.0) as u8,
        (f32::from(a.b) * inv + f32::from(b.b) * t)
            .round()
            .clamp(0.0, 255.0) as u8,
    )
}

fn scale_rgb(c: RgbColor, factor: f32) -> RgbColor {
    let f = factor.clamp(0.0, 1.0);
    RgbColor::new(
        (f32::from(c.r) * f).round().clamp(0.0, 255.0) as u8,
        (f32::from(c.g) * f).round().clamp(0.0, 255.0) as u8,
        (f32::from(c.b) * f).round().clamp(0.0, 255.0) as u8,
    )
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> RgbColor {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let sector = h6.floor() as u8;
    let f = h6 - f32::from(sector);
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match sector {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    RgbColor::new(
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}
