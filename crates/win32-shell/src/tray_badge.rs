//! Pure-Rust helpers for tray badge rendering, tooltip sanitization, process names, and startup commands.

use crate::types::{FrameBuffer, ShellColor, TrayBadgeState};

const MAX_TOOLTIP_UTF16_UNITS: usize = 127;
const DEFAULT_TOOLTIP: &str = "LibreGHub";

const BADGE_BG: ShellColor = ShellColor::rgb(0x14, 0x19, 0x23);
const BADGE_BORDER: ShellColor = ShellColor::rgb(0x33, 0x41, 0x55);
const TRACK_BG: ShellColor = ShellColor::rgb(0x24, 0x2D, 0x3E);
const TEXT_WHITE: ShellColor = ShellColor::rgb(0xF8, 0xFA, 0xFC);
const CHARGING_GREEN: ShellColor = ShellColor::rgb(0x22, 0xC5, 0x5E);
const READ_ONLY_AMBER: ShellColor = ShellColor::rgb(245, 158, 11);

/// Extracts the normalized lowercase filename after the last `\` or `/`.
///
/// Trims surrounding whitespace and NUL characters and returns `None` when the
/// basename is empty or contains any control character.
#[must_use]
pub fn normalize_process_basename(full_path: &str) -> Option<String> {
    let trimmed = full_path.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    let base = trimmed
        .rsplit(['\\', '/'])
        .next()?
        .trim_matches(|c: char| c.is_whitespace() || c == '\0');
    if base.is_empty() || base.chars().any(char::is_control) {
        return None;
    }
    Some(base.to_lowercase())
}

/// Formats a Windows `Run` registry command line launching the executable minimized.
///
/// Rejects empty paths, trailing backslashes, control characters, and embedded double quotes.
pub fn format_startup_command(exe_path: &str) -> Result<String, String> {
    let trimmed = exe_path.trim();
    if trimmed.is_empty() {
        return Err("Executable path must not be empty.".to_string());
    }
    if trimmed.ends_with('\\') || trimmed.chars().any(|c| c.is_control() || c == '"') {
        return Err(
            "Executable path contains forbidden control, quote, or trailing backslash characters."
                .to_string(),
        );
    }
    Ok(format!("\"{trimmed}\" --minimized"))
}

/// Sanitizes and truncates tray tooltip text to fit `NOTIFYICONDATAW.szTip[128]`.
///
/// Strips control characters, falls back to `"LibreGHub"` when empty, and truncates
/// cleanly on UTF-8 character boundaries to at most 127 UTF-16 code units.
#[must_use]
pub fn format_tray_tooltip(text: &str) -> String {
    let cleaned: String = text.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return DEFAULT_TOOLTIP.to_string();
    }
    let mut out = String::new();
    let mut units = 0usize;
    for ch in trimmed.chars() {
        let ch_units = ch.len_utf16();
        if units + ch_units > MAX_TOOLTIP_UTF16_UNITS {
            break;
        }
        out.push(ch);
        units += ch_units;
    }
    if out.is_empty() {
        DEFAULT_TOOLTIP.to_string()
    } else {
        out
    }
}

/// Renders a crisp `size x size` (clamped to `16..=64`) RGBA8 System Tray badge icon.
#[must_use]
pub fn render_tray_icon_rgba(state: &TrayBadgeState, size: u32) -> FrameBuffer {
    let s = size.clamp(16, 64);
    let mut fb = FrameBuffer::new(s, s, ShellColor::rgba(0, 0, 0, 0));

    draw_rounded_badge(&mut fb, s);

    if let Some(raw_pct) = state.battery_percent {
        let pct = raw_pct.min(100);
        let label = if pct == 100 {
            "FL".to_string()
        } else {
            format!("{pct:02}")
        };
        let scale = (s.saturating_sub(6) / 9).max(1);
        let text_w = 7 * scale;
        let text_h = 5 * scale;
        let text_x = s.saturating_sub(text_w) / 2;
        let bar_h = (s / 8).clamp(2, 5);
        let bar_margin_x = (s / 8).max(2);
        let bar_margin_b = (s / 10).max(2);
        let bar_y = s.saturating_sub(bar_margin_b + bar_h);
        let avail_h = bar_y.saturating_sub(2);
        let text_y = 2 + avail_h.saturating_sub(text_h) / 2;

        draw_text_3x5(&mut fb, &label, text_x, text_y, scale, TEXT_WHITE);
        draw_progress_bar(
            &mut fb,
            bar_margin_x,
            bar_y,
            s.saturating_sub(bar_margin_x * 2),
            bar_h,
            pct,
            state.accent_color,
        );
    } else {
        draw_g_emblem(&mut fb, s, state.accent_color);
    }

    if state.is_charging {
        let dot_r = (s / 10).clamp(2, 4) as i32;
        let cx = if state.is_read_only {
            s as i32 - dot_r * 3 - 4
        } else {
            s as i32 - dot_r - 2
        };
        let cy = dot_r + 2;
        draw_filled_circle(&mut fb, cx, cy, dot_r, CHARGING_GREEN);
    }

    if state.is_read_only {
        let dot_r = (s / 10).clamp(2, 4) as i32;
        let cx = s as i32 - dot_r - 2;
        let cy = dot_r + 2;
        draw_filled_circle(&mut fb, cx, cy, dot_r, READ_ONLY_AMBER);
    }

    fb
}

fn set_px(fb: &mut FrameBuffer, x: u32, y: u32, color: ShellColor) {
    if x >= fb.width || y >= fb.height {
        return;
    }
    let idx = ((y * fb.width + x) * 4) as usize;
    if idx + 3 < fb.pixels.len() {
        fb.pixels[idx] = color.r;
        fb.pixels[idx + 1] = color.g;
        fb.pixels[idx + 2] = color.b;
        fb.pixels[idx + 3] = color.a;
    }
}

fn draw_rounded_badge(fb: &mut FrameBuffer, size: u32) {
    let half = (size as f32 - 1.0) * 0.5;
    let radius = (size as f32 * 0.22).max(3.0);
    let inner_half = (size as f32 * 0.5) - radius;

    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - half).abs() - inner_half;
            let dy = (y as f32 - half).abs() - inner_half;
            let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0);
            if dist <= radius {
                let color = if dist >= radius - 1.15 {
                    BADGE_BORDER
                } else {
                    BADGE_BG
                };
                set_px(fb, x, y, color);
            }
        }
    }
}

fn draw_filled_circle(fb: &mut FrameBuffer, cx: i32, cy: i32, r: i32, color: ShellColor) {
    let r2 = r * r;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                let x = cx + dx;
                let y = cy + dy;
                if x >= 0 && y >= 0 {
                    set_px(fb, x as u32, y as u32, color);
                }
            }
        }
    }
}

fn draw_progress_bar(
    fb: &mut FrameBuffer,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    pct: u8,
    accent: ShellColor,
) {
    let fill_w = (w * u32::from(pct.min(100)) + 50) / 100;
    for py in y..y.saturating_add(h) {
        for px in x..x.saturating_add(w) {
            let col = if px < x.saturating_add(fill_w) {
                accent
            } else {
                TRACK_BG
            };
            set_px(fb, px, py, col);
        }
    }
}

fn draw_text_3x5(fb: &mut FrameBuffer, text: &str, x: u32, y: u32, scale: u32, color: ShellColor) {
    let mut cursor_x = x;
    for ch in text.chars() {
        let rows = glyph_3x5(ch);
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..3u32 {
                if (row >> (2 - rx)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            set_px(
                                fb,
                                cursor_x + rx * scale + sx,
                                y + (ry as u32) * scale + sy,
                                color,
                            );
                        }
                    }
                }
            }
        }
        cursor_x = cursor_x.saturating_add(4 * scale);
    }
}

fn glyph_3x5(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        _ => [0; 5],
    }
}

fn draw_g_emblem(fb: &mut FrameBuffer, size: u32, color: ShellColor) {
    const GLYPH_G: [u8; 7] = [
        0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
    ];
    let scale = (size / 11).max(1);
    let gw = 5 * scale;
    let gh = 7 * scale;
    let ox = size.saturating_sub(gw) / 2;
    let oy = size.saturating_sub(gh) / 2;

    for (ry, row) in GLYPH_G.iter().enumerate() {
        for rx in 0..5u32 {
            if (row >> (4 - rx)) & 1 == 1 {
                for sy in 0..scale {
                    for sx in 0..scale {
                        set_px(
                            fb,
                            ox + rx * scale + sx,
                            oy + (ry as u32) * scale + sy,
                            color,
                        );
                    }
                }
            }
        }
    }
}
