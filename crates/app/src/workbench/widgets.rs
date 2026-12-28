//! Reusable Nocturne 2D Canvas widgets, vector icons, and text-sizing helpers.

use core_designsystem::{ColorPalette, DesignTheme};
use domain::ConnectionMode;
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::layout::{measure_native_text_width, HitRegion, HitTarget};
use crate::workbench::vector_font::measure_text_width;

/// Returns a conservative width estimate covering both native OS sans/mono and preview vector font.
#[must_use]
pub fn measure_ui_text(text: &str, size_px: f32, monospace: bool) -> f32 {
    measure_native_text_width(text, size_px, monospace)
        .max(measure_text_width(text, size_px, monospace))
}

/// Computes pill width guaranteed to fit `label` without truncation at any DPI scale.
#[must_use]
pub fn measure_pill_width(label: &str, size_px: f32, pad_x: f32, monospace: bool) -> f32 {
    (measure_ui_text(label, size_px, monospace) + pad_x * 2.0 + 4.0).ceil()
}

/// Strips redundant `Logitech ` vendor prefixes for clean Nocturne headings.
#[must_use]
pub fn short_device_name(full_name: &str) -> &str {
    full_name.strip_prefix("Logitech ").unwrap_or(full_name)
}

/// Human-readable transport name without protocol jargon.
#[must_use]
pub const fn connection_word(mode: ConnectionMode) -> &'static str {
    match mode {
        ConnectionMode::WiredUsb => "USB",
        ConnectionMode::Lightspeed => "Wireless",
        ConnectionMode::Bluetooth => "Bluetooth",
    }
}

/// Draws the `34x34 px` mint-to-sky rounded `L` brand mark.
pub fn draw_nocturne_brand_mark(canvas: &mut Canvas, rect: ShellRect, scale: f32) {
    let radius = (rect.w * 0.29).max(5.0 * scale);
    canvas.fill_rounded_rect_gradient(
        rect,
        radius,
        ShellColor::rgb(86, 230, 165),
        ShellColor::rgb(127, 212, 255),
    );
    let ink = ShellColor::rgb(10, 13, 20);
    let lw = (rect.w * 0.14).max(1.8);
    let x = rect.x + rect.w * 0.34;
    let top = rect.y + rect.h * 0.26;
    let bottom = rect.y + rect.h * 0.74;
    canvas.fill_rect(ShellRect::new(x, top, lw, bottom - top), ink);
    canvas.fill_rect(ShellRect::new(x, bottom - lw, rect.w * 0.36, lw), ink);
}

/// Draws a standard `16 px` radius Nocturne card (`#151B27` with crisp `1 px` seam).
pub fn draw_settings_card(canvas: &mut Canvas, rect: ShellRect, scale: f32, theme: &DesignTheme) {
    let radius = f32::from(theme.radius.card) * scale;
    canvas.fill_rounded_rect(rect, radius, to_shell_color(theme.colors.surface));
    canvas.stroke_rounded_rect(
        rect,
        radius,
        (1.0 * scale).max(1.0),
        to_shell_color(theme.colors.border_strong),
    );
}

/// Draws an uppercase section kicker (`AUTO-SWITCH PROFILES`, `GENERAL`, etc.).
pub fn draw_section_kicker(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    scale: f32,
    theme: &DesignTheme,
) {
    canvas.draw_text_no_ellipsis(
        rect,
        label,
        f32::from(theme.typography.label.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
}

/// Draws a high-contrast solid white primary CTA pill (`Configure`, `Save to Device`, `Import`).
#[allow(clippy::too_many_arguments)]
pub fn draw_primary_cta(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    scale: f32,
    theme: &DesignTheme,
    enabled: bool,
    with_play_icon: bool,
    keycap: Option<&str>,
    target: Option<HitTarget>,
    hits: &mut Vec<HitRegion>,
) {
    let fill = if enabled {
        to_shell_color(theme.colors.primary_cta)
    } else {
        to_shell_color(theme.colors.primary_cta).with_alpha(96)
    };
    let ink = if enabled {
        to_shell_color(theme.colors.accent_ink)
    } else {
        to_shell_color(theme.colors.accent_ink).with_alpha(150)
    };
    let radius = rect.h * 0.5;
    canvas.fill_rounded_rect(rect, radius, fill);

    let font_px = f32::from(theme.typography.body.size_px) * scale;
    if !with_play_icon && keycap.is_none() {
        canvas.draw_text_no_ellipsis(rect, label, font_px, 700, false, ink, TextAlign::Center);
        if let Some(t) = target {
            hits.push(HitRegion::new(rect, t, enabled));
        }
        return;
    }
    let play_w = if with_play_icon { 14.0 * scale } else { 0.0 };
    let cap_w = keycap.map_or(0.0, |k| {
        measure_ui_text(k, 10.5 * scale, true) + 12.0 * scale + 8.0 * scale
    });
    let text_w = measure_ui_text(label, font_px, false);
    let total_w = play_w + text_w + cap_w;
    let mut x = rect.x + ((rect.w - total_w) * 0.5).max(10.0 * scale);
    let cy = rect.y + rect.h * 0.5;

    if with_play_icon {
        draw_icon_play(canvas, x + 4.0 * scale, cy, 4.5 * scale, ink);
        x += play_w;
    }

    canvas.draw_text_no_ellipsis(
        ShellRect::new(x, rect.y, text_w + 4.0 * scale, rect.h),
        label,
        font_px,
        700,
        false,
        ink,
        TextAlign::Left,
    );
    x += text_w + 8.0 * scale;

    if let Some(cap) = keycap {
        let kw = measure_ui_text(cap, 10.5 * scale, true) + 10.0 * scale;
        let kh = (20.0 * scale).min(rect.h - 10.0 * scale);
        let cap_rect = ShellRect::new(x, cy - kh * 0.5, kw, kh);
        canvas.fill_rounded_rect(cap_rect, 5.0 * scale, ShellColor::rgba(10, 13, 20, 30));
        canvas.stroke_rounded_rect(
            cap_rect,
            5.0 * scale,
            (1.0 * scale).max(0.8),
            ShellColor::rgba(10, 13, 20, 56),
        );
        canvas.draw_text_no_ellipsis(
            cap_rect,
            cap,
            10.5 * scale,
            700,
            true,
            ink,
            TextAlign::Center,
        );
    }

    if let Some(t) = target {
        hits.push(HitRegion::new(rect, t, enabled));
    }
}

/// Draws a translucent secondary pill button (`Quick DPI · 1600`, `Revert`, `Browse...`, etc.).
#[allow(clippy::too_many_arguments)]
pub fn draw_secondary_pill(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    scale: f32,
    theme: &DesignTheme,
    active: bool,
    enabled: bool,
    target: Option<HitTarget>,
    hits: &mut Vec<HitRegion>,
) {
    let radius = rect.h * 0.5;
    let alpha_mul = if enabled { 1.0 } else { 0.42 };
    let (bg, border, text) = if active {
        (
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border),
            to_shell_color(theme.colors.text_primary),
        )
    } else {
        (
            ShellColor::rgba(255, 255, 255, (14.0 * alpha_mul) as u8),
            to_shell_color(theme.colors.border_strong)
                .with_alpha((f32::from(theme.colors.border_strong.a) * alpha_mul) as u8),
            to_shell_color(theme.colors.text_primary).with_alpha((240.0 * alpha_mul) as u8),
        )
    };
    canvas.fill_rounded_rect(rect, radius, bg);
    canvas.stroke_rounded_rect(rect, radius, (1.0 * scale).max(1.0), border);
    canvas.draw_text_no_ellipsis(
        rect,
        label,
        f32::from(theme.typography.body.size_px) * scale,
        700,
        false,
        text,
        TextAlign::Center,
    );
    if let Some(t) = target {
        hits.push(HitRegion::new(rect, t, enabled));
    }
}

/// Draws a rounded-control filter/tab pill (`Sensitivity`, `Lighting`, `Standard`, etc.).
#[allow(clippy::too_many_arguments)]
pub fn draw_filter_pill(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    scale: f32,
    theme: &DesignTheme,
    active: bool,
    enabled: bool,
    chevron_left: bool,
    target: Option<HitTarget>,
    hits: &mut Vec<HitRegion>,
) {
    let radius = f32::from(theme.radius.control) * scale;
    let alpha = if enabled { 1.0 } else { 0.42 };
    let (bg, border, ink) = if active {
        (
            to_shell_color(theme.colors.surface_raised),
            to_shell_color(theme.colors.border_strong).with_alpha(92),
            to_shell_color(theme.colors.text_primary),
        )
    } else {
        (
            ShellColor::rgba(255, 255, 255, (10.0 * alpha) as u8),
            to_shell_color(theme.colors.border_strong)
                .with_alpha((f32::from(theme.colors.border_strong.a) * alpha) as u8),
            to_shell_color(theme.colors.text_secondary).with_alpha((220.0 * alpha) as u8),
        )
    };
    canvas.fill_rounded_rect(rect, radius, bg);
    canvas.stroke_rounded_rect(
        rect,
        radius,
        if active {
            (1.3 * scale).max(1.0)
        } else {
            (1.0 * scale).max(1.0)
        },
        border,
    );

    let font_px = f32::from(theme.typography.body.size_px) * scale;
    if chevron_left {
        let icon_x = rect.x + 14.0 * scale;
        let cy = rect.y + rect.h * 0.5;
        draw_icon_chevron_left(canvas, icon_x, cy, 4.0 * scale, ink);
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                rect.x + 22.0 * scale,
                rect.y,
                (rect.w - 30.0 * scale).max(10.0),
                rect.h,
            ),
            label,
            font_px,
            700,
            false,
            ink,
            TextAlign::Left,
        );
    } else {
        canvas.draw_text_no_ellipsis(
            rect,
            label,
            font_px,
            if active { 700 } else { 600 },
            false,
            ink,
            TextAlign::Center,
        );
    }

    if let Some(t) = target {
        hits.push(HitRegion::new(rect, t, enabled));
    }
}

/// Draws a status/spec pill with optional leading colored dot.
#[allow(clippy::too_many_arguments)]
pub fn draw_badge_pill(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    scale: f32,
    size_px: f32,
    monospace: bool,
    bg: ShellColor,
    border: ShellColor,
    text_color: ShellColor,
    dot_color: Option<ShellColor>,
) {
    let radius = rect.h * 0.5;
    canvas.fill_rounded_rect(rect, radius, bg);
    if border.a > 0 {
        canvas.stroke_rounded_rect(rect, radius, (1.0 * scale).max(1.0), border);
    }
    if let Some(dot) = dot_color {
        let dot_r = (3.2 * scale).max(2.5);
        let dot_x = rect.x + 11.0 * scale;
        let cy = rect.y + rect.h * 0.5;
        canvas.fill_circle(dot_x, cy, dot_r, dot);
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                rect.x + 19.0 * scale,
                rect.y,
                (rect.w - 27.0 * scale).max(8.0),
                rect.h,
            ),
            label,
            size_px,
            700,
            monospace,
            text_color,
            TextAlign::Left,
        );
    } else {
        canvas.draw_text_no_ellipsis(
            rect,
            label,
            size_px,
            700,
            monospace,
            text_color,
            TextAlign::Center,
        );
    }
}

/// Draws a compact monochrome keycap hint badge (`Arrows`, `Enter`, `/`, `Esc`).
pub fn draw_keycap(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    scale: f32,
    theme: &DesignTheme,
) {
    let radius = f32::from(theme.radius.xs) * scale;
    canvas.fill_rounded_rect(rect, radius, ShellColor::rgba(255, 255, 255, 16));
    canvas.stroke_rounded_rect(
        rect,
        radius,
        (1.0 * scale).max(0.9),
        to_shell_color(theme.colors.border_strong),
    );
    canvas.draw_text_no_ellipsis(
        rect,
        label,
        10.5 * scale,
        700,
        true,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Center,
    );
}

/// Draws an OpenNOW toggle switch (`52x30` standard or `42x24` compact tray variant).
#[allow(clippy::too_many_arguments)]
pub fn draw_toggle(
    canvas: &mut Canvas,
    x: f32,
    cy: f32,
    scale: f32,
    theme: &DesignTheme,
    on: bool,
    enabled: bool,
    compact: bool,
    target: Option<HitTarget>,
    hits: &mut Vec<HitRegion>,
) -> ShellRect {
    let w = (if compact { 42.0 } else { 52.0 }) * scale;
    let h = (if compact { 24.0 } else { 30.0 }) * scale;
    let thumb_d = (if compact { 18.0 } else { 24.0 }) * scale;
    let pad = (h - thumb_d) * 0.5;
    let rect = ShellRect::new(x, cy - h * 0.5, w, h);
    let alpha = if enabled { 1.0 } else { 0.42 };

    let track_color = if on {
        to_shell_color(theme.colors.accent).with_alpha((255.0 * alpha) as u8)
    } else {
        to_shell_color(theme.colors.surface_raised).with_alpha((36.0 * alpha) as u8)
    };
    let thumb_color = if on {
        to_shell_color(theme.colors.accent_ink).with_alpha((255.0 * alpha) as u8)
    } else {
        ShellColor::rgba(255, 255, 255, (166.0 * alpha) as u8)
    };

    canvas.fill_rounded_rect(rect, h * 0.5, track_color);
    if !on {
        canvas.stroke_rounded_rect(
            rect,
            h * 0.5,
            (1.0 * scale).max(0.9),
            to_shell_color(theme.colors.border_strong).with_alpha((33.0 * alpha) as u8),
        );
    }
    let tx = if on {
        rect.right() - pad - thumb_d
    } else {
        rect.x + pad
    };
    canvas.fill_circle(tx + thumb_d * 0.5, cy, thumb_d * 0.5, thumb_color);

    if let Some(t) = target {
        hits.push(HitRegion::new(rect, t, enabled));
    }
    rect
}

/// Draws an OpenNOW horizontal slider (`8 px` track, `#7FD4FF` left fill, `22 px` white thumb).
#[allow(clippy::too_many_arguments)]
pub fn draw_slider(
    canvas: &mut Canvas,
    track: ShellRect,
    ratio: f32,
    scale: f32,
    theme: &DesignTheme,
    enabled: bool,
    fill_color: Option<ShellColor>,
    make_target: impl FnOnce(ShellRect) -> HitTarget,
    hits: &mut Vec<HitRegion>,
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let alpha = if enabled { 1.0 } else { 0.42 };
    let cy = track.y + track.h * 0.5;
    let th = (8.0 * scale).max(4.0);
    let bar = ShellRect::new(track.x, cy - th * 0.5, track.w, th);
    let accent = fill_color.unwrap_or_else(|| to_shell_color(theme.colors.accent));

    canvas.fill_rounded_rect(
        bar,
        th * 0.5,
        to_shell_color(theme.colors.surface_raised).with_alpha((36.0 * alpha) as u8),
    );
    let fill_w = (bar.w * clamped).max(if clamped > 0.01 { th } else { 0.0 });
    if fill_w > 0.5 {
        canvas.fill_rounded_rect(
            ShellRect::new(bar.x, bar.y, fill_w, bar.h),
            th * 0.5,
            accent.with_alpha((255.0 * alpha) as u8),
        );
    }

    let thumb_r = 11.0 * scale;
    let tx = bar.x + bar.w * clamped;
    canvas.fill_circle(
        tx,
        cy,
        thumb_r,
        ShellColor::rgba(255, 255, 255, (255.0 * alpha) as u8),
    );
    canvas.stroke_circle(
        tx,
        cy,
        thumb_r,
        (2.0 * scale).max(1.5),
        accent.with_alpha((255.0 * alpha) as u8),
    );

    let hit_pad_y = 10.0 * scale;
    let hit_rect = ShellRect::new(
        track.x - 10.0 * scale,
        cy - thumb_r - hit_pad_y * 0.5,
        track.w + 20.0 * scale,
        thumb_r * 2.0 + hit_pad_y,
    );
    hits.push(HitRegion::new(hit_rect, make_target(track), enabled));
}

/// Draws an OpenNOW pill segmented control track (`125 Hz · 250 Hz · 500 Hz · 1 kHz`).
#[allow(clippy::too_many_arguments)]
pub fn draw_segmented(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    h: f32,
    scale: f32,
    theme: &DesignTheme,
    options: &[(&str, bool, HitTarget)],
    pad_x: f32,
    font_px: f32,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let inner_pad = 4.0 * scale;
    let widths: Vec<f32> = options
        .iter()
        .map(|(lbl, _, _)| (measure_ui_text(lbl, font_px, false) + pad_x * 2.0).ceil())
        .collect();
    let total_w = widths.iter().sum::<f32>() + inner_pad * 2.0;
    let track = ShellRect::new(x, y, total_w, h);
    let alpha = if enabled { 1.0 } else { 0.42 };

    canvas.fill_rounded_rect(track, h * 0.5, ShellColor::rgba(0, 0, 0, 96));
    canvas.stroke_rounded_rect(
        track,
        h * 0.5,
        (1.0 * scale).max(1.0),
        to_shell_color(theme.colors.border_strong).with_alpha((33.0 * alpha) as u8),
    );

    let mut cx = track.x + inner_pad;
    let item_h = (h - inner_pad * 2.0).max(18.0 * scale);
    let item_y = track.y + inner_pad;
    for ((label, active, target), w) in options.iter().zip(widths.iter()) {
        let item_rect = ShellRect::new(cx, item_y, *w, item_h);
        if *active {
            canvas.fill_rounded_rect(
                item_rect,
                item_h * 0.5,
                to_shell_color(theme.colors.accent).with_alpha((255.0 * alpha) as u8),
            );
            canvas.draw_text_no_ellipsis(
                item_rect,
                *label,
                font_px,
                800,
                false,
                to_shell_color(theme.colors.accent_ink).with_alpha((255.0 * alpha) as u8),
                TextAlign::Center,
            );
        } else {
            canvas.draw_text_no_ellipsis(
                item_rect,
                *label,
                font_px,
                700,
                false,
                to_shell_color(theme.colors.text_secondary).with_alpha((195.0 * alpha) as u8),
                TextAlign::Center,
            );
        }
        hits.push(HitRegion::new(item_rect, target.clone(), enabled));
        cx += *w;
    }

    total_w
}

/// Computes the exact rendered width of [`draw_segmented`].
#[must_use]
pub fn measure_segmented_width(labels: &[&str], scale: f32, pad_x: f32, font_px: f32) -> f32 {
    let inner_pad = 4.0 * scale;
    let sum: f32 = labels
        .iter()
        .map(|lbl| (measure_ui_text(lbl, font_px, false) + pad_x * 2.0).ceil())
        .sum();
    sum + inner_pad * 2.0
}

/// Draws a rounded `12 px` tinted icon container used in Quick Actions, Automation, and Settings.
pub fn draw_icon_tile(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    tint: ShellColor,
) {
    let radius = f32::from(theme.radius.md) * scale;
    canvas.fill_rounded_rect(rect, radius, tint.with_alpha(26));
    canvas.stroke_rounded_rect(rect, radius, (1.0 * scale).max(0.9), tint.with_alpha(64));
}

/// Returns the semantic battery pill colors (`> 30%` mint, `16..=30%` amber, `<= 15%` coral).
#[must_use]
pub fn battery_badge_colors(
    percent: u8,
    theme: &DesignTheme,
) -> (ShellColor, ShellColor, ShellColor) {
    if percent <= 15 {
        (
            to_shell_color(theme.colors.danger_bg),
            to_shell_color(theme.colors.danger_border),
            to_shell_color(theme.colors.danger),
        )
    } else if percent <= 30 {
        (
            to_shell_color(theme.colors.warning).with_alpha(38),
            to_shell_color(theme.colors.warning_border),
            to_shell_color(theme.colors.warning),
        )
    } else {
        (
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
        )
    }
}

/// Returns the DPI stage dot color from Nocturne palette indices `0..=4`.
#[must_use]
pub fn nocturne_stage_color(stage_index: u8) -> ShellColor {
    let swatch = ColorPalette::LIGHTSYNC_SWATCHES[usize::from(stage_index) % 5];
    to_shell_color(swatch)
}

/// Draws the sidebar collapse/expand rectangle icon.
pub fn draw_icon_sidebar(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    let rect = ShellRect::new(cx - r, cy - r * 0.82, r * 2.0, r * 1.64);
    canvas.stroke_rounded_rect(rect, r * 0.28, t, color);
    canvas.draw_line(
        rect.x + rect.w * 0.36,
        rect.y + t * 0.5,
        rect.x + rect.w * 0.36,
        rect.bottom() - t * 0.5,
        t,
        color,
    );
}

/// Draws a minimalist house icon (`Home`).
pub fn draw_icon_home(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.draw_line(cx - r, cy - r * 0.08, cx, cy - r * 0.88, t, color);
    canvas.draw_line(cx, cy - r * 0.88, cx + r, cy - r * 0.08, t, color);
    canvas.draw_line(
        cx - r * 0.72,
        cy - r * 0.24,
        cx - r * 0.72,
        cy + r * 0.82,
        t,
        color,
    );
    canvas.draw_line(
        cx + r * 0.72,
        cy - r * 0.24,
        cx + r * 0.72,
        cy + r * 0.82,
        t,
        color,
    );
    canvas.draw_line(
        cx - r * 0.72,
        cy + r * 0.82,
        cx + r * 0.72,
        cy + r * 0.82,
        t,
        color,
    );
}

/// Draws a 4-square grid icon (`Devices`).
pub fn draw_icon_grid(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    let s = r * 0.72;
    let gap = r * 0.16;
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let rx = if dx < 0.0 { cx - gap - s } else { cx + gap };
        let ry = if dy < 0.0 { cy - gap - s } else { cy + gap };
        canvas.stroke_rounded_rect(ShellRect::new(rx, ry, s, s), r * 0.2, t, color);
    }
}

/// Draws a lightning bolt icon (`Automation`).
pub fn draw_icon_bolt(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.draw_line(
        cx + r * 0.18,
        cy - r * 0.92,
        cx - r * 0.56,
        cy + r * 0.08,
        t,
        color,
    );
    canvas.draw_line(
        cx - r * 0.56,
        cy + r * 0.08,
        cx + r * 0.08,
        cy + r * 0.08,
        t,
        color,
    );
    canvas.draw_line(
        cx + r * 0.08,
        cy + r * 0.08,
        cx - r * 0.20,
        cy + r * 0.92,
        t,
        color,
    );
    canvas.draw_line(
        cx - r * 0.20,
        cy + r * 0.92,
        cx + r * 0.58,
        cy - r * 0.10,
        t,
        color,
    );
    canvas.draw_line(
        cx + r * 0.58,
        cy - r * 0.10,
        cx - r * 0.04,
        cy - r * 0.10,
        t,
        color,
    );
    canvas.draw_line(
        cx - r * 0.04,
        cy - r * 0.10,
        cx + r * 0.18,
        cy - r * 0.92,
        t,
        color,
    );
}

/// Draws a crisp gear icon (`Settings`).
pub fn draw_icon_gear(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.stroke_circle(cx, cy, r * 0.62, t, color);
    canvas.stroke_circle(cx, cy, r * 0.26, t, color);
    for i in 0..8 {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
        let x0 = cx + ang.cos() * r * 0.66;
        let y0 = cy + ang.sin() * r * 0.66;
        let x1 = cx + ang.cos() * r * 0.96;
        let y1 = cy + ang.sin() * r * 0.96;
        canvas.draw_line(x0, y0, x1, y1, t * 1.15, color);
    }
}

/// Draws a tray / dock-window icon.
pub fn draw_icon_tray(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    let outer = ShellRect::new(cx - r, cy - r * 0.80, r * 2.0, r * 1.60);
    canvas.stroke_rounded_rect(outer, r * 0.28, t, color);
    let inner = ShellRect::new(cx + r * 0.14, cy + r * 0.04, r * 0.64, r * 0.52);
    canvas.fill_rounded_rect(inner, r * 0.14, color);
}

/// Draws a magnifying glass icon (`Search`).
pub fn draw_icon_search(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.stroke_circle(cx - r * 0.15, cy - r * 0.15, r * 0.62, t, color);
    canvas.draw_line(
        cx + r * 0.30,
        cy + r * 0.30,
        cx + r * 0.86,
        cy + r * 0.86,
        t * 1.1,
        color,
    );
}

/// Draws a left chevron (`<`).
pub fn draw_icon_chevron_left(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, color: ShellColor) {
    let t = (r * 0.38).max(1.2);
    canvas.draw_line(cx + r * 0.45, cy - r * 0.9, cx - r * 0.45, cy, t, color);
    canvas.draw_line(cx - r * 0.45, cy, cx + r * 0.45, cy + r * 0.9, t, color);
}

/// Draws a small filled right-pointing play triangle.
pub fn draw_icon_play(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, color: ShellColor) {
    let rows = (r * 2.0).ceil() as i32;
    for i in 0..=rows {
        let fy = -r + (i as f32 / rows.max(1) as f32) * (r * 2.0);
        let t = 1.0 - (fy.abs() / r.max(0.5));
        let half_w = t * r * 1.05;
        let x0 = cx - r * 0.55;
        let x1 = x0 + half_w * 1.5;
        if x1 > x0 {
            canvas.draw_line(x0, cy + fy, x1, cy + fy, 1.3, color);
        }
    }
}

/// Draws a sun/lighting-sync icon.
pub fn draw_icon_sun(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.stroke_circle(cx, cy, r * 0.40, t, color);
    for i in 0..8 {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
        canvas.draw_line(
            cx + ang.cos() * r * 0.64,
            cy + ang.sin() * r * 0.64,
            cx + ang.cos() * r * 0.92,
            cy + ang.sin() * r * 0.92,
            t,
            color,
        );
    }
}

/// Draws a download/import tray arrow icon.
pub fn draw_icon_import(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.draw_line(cx, cy - r * 0.85, cx, cy + r * 0.25, t, color);
    canvas.draw_line(cx - r * 0.42, cy - r * 0.14, cx, cy + r * 0.28, t, color);
    canvas.draw_line(cx + r * 0.42, cy - r * 0.14, cx, cy + r * 0.28, t, color);
    canvas.draw_line(
        cx - r * 0.78,
        cy + r * 0.40,
        cx - r * 0.78,
        cy + r * 0.80,
        t,
        color,
    );
    canvas.draw_line(
        cx - r * 0.78,
        cy + r * 0.80,
        cx + r * 0.78,
        cy + r * 0.80,
        t,
        color,
    );
    canvas.draw_line(
        cx + r * 0.78,
        cy + r * 0.80,
        cx + r * 0.78,
        cy + r * 0.40,
        t,
        color,
    );
}

/// Draws a privacy/safety shield outline icon.
pub fn draw_icon_shield(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.draw_line(cx, cy - r * 0.90, cx - r * 0.74, cy - r * 0.56, t, color);
    canvas.draw_line(cx, cy - r * 0.90, cx + r * 0.74, cy - r * 0.56, t, color);
    canvas.draw_line(
        cx - r * 0.74,
        cy - r * 0.56,
        cx - r * 0.64,
        cy + r * 0.18,
        t,
        color,
    );
    canvas.draw_line(
        cx + r * 0.74,
        cy - r * 0.56,
        cx + r * 0.64,
        cy + r * 0.18,
        t,
        color,
    );
    canvas.draw_line(cx - r * 0.64, cy + r * 0.18, cx, cy + r * 0.90, t, color);
    canvas.draw_line(cx + r * 0.64, cy + r * 0.18, cx, cy + r * 0.90, t, color);
}

/// Draws a crisp checkbox checkmark.
pub fn draw_icon_check(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, color: ShellColor) {
    canvas.draw_line(
        cx - r * 0.68,
        cy + r * 0.04,
        cx - r * 0.14,
        cy + r * 0.58,
        t,
        color,
    );
    canvas.draw_line(
        cx - r * 0.14,
        cy + r * 0.58,
        cx + r * 0.74,
        cy - r * 0.48,
        t,
        color,
    );
}
