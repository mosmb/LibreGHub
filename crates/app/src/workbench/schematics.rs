//! Nocturne vector hardware illustrations and interactive device schematics.

use core_designsystem::DesignTheme;
use domain::{
    ButtonMapping, DpiConfig, GameModeConfig, KeyLedColor, KeyboardLayout, LightingConfig,
    LightingEffect, PerKeyPreset, SidetoneLevel,
};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{rgb_to_shell, to_shell_color, Canvas};
use crate::workbench::layout::{
    tkl_control_to_hid_usage, HitRegion, HitTarget, MouseZone, TKL_KEYS, TKL_MAX_WIDTH,
};
use crate::workbench::widgets::{measure_ui_text, nocturne_stage_color};

/// Returns the Nocturne indicator LED color for a zero-based DPI stage index.
#[must_use]
pub fn stage_color(stage_index: u8) -> ShellColor {
    nocturne_stage_color(stage_index)
}

/// Draws a minimalist top-down Nocturne mouse silhouette centered in `bounds`.
pub fn draw_hero_mouse_art(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    height: f32,
    scale: f32,
    led_color: ShellColor,
    wheel_accent: ShellColor,
) {
    let mh = height.max(48.0 * scale);
    let mw = mh * 0.50;
    let body = ShellRect::new(cx - mw * 0.5, cy - mh * 0.5, mw, mh);
    let radius = mw * 0.48;

    canvas.fill_rounded_rect(
        ShellRect::new(body.x + 2.0 * scale, body.y + 6.0 * scale, body.w, body.h),
        radius,
        ShellColor::rgba(0, 0, 0, 88),
    );

    let sb_w = (mw * 0.11).max(3.5 * scale);
    let sb_h = mh * 0.14;
    let sb_x = body.x - sb_w * 0.46;
    for top_frac in [0.35_f32, 0.52_f32] {
        let sb = ShellRect::new(sb_x, body.y + mh * top_frac, sb_w, sb_h);
        canvas.fill_rounded_rect(sb, 3.0 * scale, ShellColor::rgb(42, 52, 70));
        canvas.stroke_rounded_rect(
            sb,
            3.0 * scale,
            (1.0 * scale).max(0.8),
            ShellColor::rgba(255, 255, 255, 42),
        );
    }

    canvas.fill_rounded_rect_gradient(
        body,
        radius,
        ShellColor::rgb(31, 41, 58),
        ShellColor::rgb(17, 23, 35),
    );
    canvas.stroke_rounded_rect(
        body,
        radius,
        (1.5 * scale).max(1.0),
        ShellColor::rgba(255, 255, 255, 58),
    );

    let seam_y = body.y + mh * 0.40;
    canvas.draw_line(
        cx,
        body.y + mh * 0.04,
        cx,
        seam_y,
        (1.1 * scale).max(0.9),
        ShellColor::rgba(255, 255, 255, 36),
    );
    canvas.draw_line(
        body.x + mw * 0.09,
        seam_y,
        body.right() - mw * 0.09,
        seam_y,
        (1.0 * scale).max(0.8),
        ShellColor::rgba(255, 255, 255, 26),
    );

    let ww = (mw * 0.17).max(6.0 * scale);
    let wh = mh * 0.17;
    let wheel = ShellRect::new(cx - ww * 0.5, body.y + mh * 0.11, ww, wh);
    canvas.fill_rounded_rect(wheel, ww * 0.48, ShellColor::rgb(12, 16, 24));
    canvas.stroke_rounded_rect(wheel, ww * 0.48, (1.8 * scale).max(1.2), wheel_accent);

    let led_y = body.y + mh * 0.51;
    canvas.fill_radial_glow(cx, led_y, mw * 0.38, led_color.with_alpha(90));
    canvas.fill_circle(cx, led_y, (4.2 * scale).max(2.6), led_color);

    let g_cy = body.y + mh * 0.77;
    let g_r = mw * 0.16;
    let g_col = ShellColor::rgba(255, 255, 255, 96);
    canvas.stroke_arc(
        cx,
        g_cy,
        g_r,
        0.55,
        std::f32::consts::TAU - 0.55,
        (1.8 * scale).max(1.1),
        g_col,
    );
    canvas.draw_line(
        cx,
        g_cy,
        cx + g_r * 0.96,
        g_cy,
        (1.8 * scale).max(1.1),
        g_col,
    );
}

/// Draws a compact decorative Nocturne TKL keyboard miniature (for Home Hero & gear cards).
pub fn draw_hero_keyboard_art(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    width: f32,
    scale: f32,
    accent: ShellColor,
    lights_on: bool,
) {
    let kw = width.max(96.0 * scale);
    let kh = kw * 0.36;
    let chassis = ShellRect::new(cx - kw * 0.5, cy - kh * 0.5, kw, kh);
    canvas.fill_rounded_rect_gradient(
        chassis,
        (10.0 * scale).max(6.0),
        ShellColor::rgb(24, 32, 48),
        ShellColor::rgb(13, 18, 29),
    );
    canvas.stroke_rounded_rect(
        chassis,
        (10.0 * scale).max(6.0),
        (1.2 * scale).max(0.9),
        ShellColor::rgba(255, 255, 255, 48),
    );

    let rows = 5usize;
    let cols = 12usize;
    let pad_x = kw * 0.06;
    let pad_y = kh * 0.12;
    let gap = (2.6 * scale).max(1.6);
    let cell_w = (kw - pad_x * 2.0 - gap * (cols - 1) as f32) / cols as f32;
    let cell_h = (kh - pad_y * 2.0 - gap * (rows - 1) as f32) / rows as f32;

    for r in 0..rows {
        for c in 0..cols {
            if r == rows - 1 && (4..8).contains(&c) {
                continue;
            }
            let kx = chassis.x + pad_x + c as f32 * (cell_w + gap);
            let ky = chassis.y + pad_y + r as f32 * (cell_h + gap);
            let w = if r == rows - 1 && c == 3 {
                cell_w * 5.0 + gap * 4.0
            } else {
                cell_w
            };
            let key_rect = ShellRect::new(kx, ky, w, cell_h);
            canvas.fill_rounded_rect(
                key_rect,
                (2.2 * scale).max(1.5),
                ShellColor::rgb(23, 30, 46),
            );
            if lights_on {
                let is_wasd = (r == 2 && c == 2) || (r == 3 && (1..=3).contains(&c));
                let led = if is_wasd {
                    ShellColor::rgb(86, 230, 165)
                } else {
                    accent.with_alpha(175)
                };
                canvas.fill_rect(
                    ShellRect::new(
                        kx + 1.5,
                        ky + cell_h - 1.8 * scale,
                        (w - 3.0).max(1.0),
                        (1.6 * scale).max(1.1),
                    ),
                    led,
                );
            }
        }
    }
}

/// Draws a minimalist Nocturne headset silhouette with concentric sidetone rings.
pub fn draw_hero_headset_art(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    radius: f32,
    scale: f32,
    accent: ShellColor,
    sidetone_percent: u8,
) {
    let r = radius.max(24.0 * scale);
    let wave_strength = f32::from(sidetone_percent) / 100.0;
    if wave_strength > 0.02 {
        canvas.fill_radial_glow(
            cx,
            cy + r * 0.14,
            r * 1.45,
            accent.with_alpha((wave_strength * 44.0).round() as u8),
        );
        for i in 0..2 {
            let ring_r = r * (1.02 + i as f32 * 0.24);
            let alpha = ((wave_strength * (0.42 - i as f32 * 0.14)) * 255.0)
                .round()
                .clamp(12.0, 110.0) as u8;
            canvas.stroke_circle(
                cx,
                cy + r * 0.10,
                ring_r,
                (1.4 * scale).max(1.0),
                accent.with_alpha(alpha),
            );
        }
    }

    canvas.stroke_arc(
        cx,
        cy + r * 0.12,
        r * 0.88,
        std::f32::consts::PI,
        std::f32::consts::TAU,
        (7.2 * scale).max(4.5),
        ShellColor::rgb(64, 78, 98),
    );
    canvas.stroke_arc(
        cx,
        cy + r * 0.12,
        r * 0.94,
        std::f32::consts::PI,
        std::f32::consts::TAU,
        (1.2 * scale).max(0.9),
        ShellColor::rgba(255, 255, 255, 42),
    );

    let cup_w = (r * 0.44).max(14.0 * scale);
    let cup_h = (r * 0.86).max(26.0 * scale);
    let left_cup = ShellRect::new(cx - r * 0.88 - cup_w * 0.5, cy + r * 0.04, cup_w, cup_h);
    let right_cup = ShellRect::new(cx + r * 0.88 - cup_w * 0.5, cy + r * 0.04, cup_w, cup_h);

    for cup in [left_cup, right_cup] {
        canvas.fill_rounded_rect_gradient(
            cup,
            cup_w * 0.46,
            ShellColor::rgb(46, 56, 74),
            ShellColor::rgb(21, 27, 39),
        );
        canvas.stroke_rounded_rect(
            cup,
            cup_w * 0.46,
            (1.3 * scale).max(1.0),
            ShellColor::rgba(255, 255, 255, 56),
        );
        let bar_w = (cup_w * 0.34).max(4.0 * scale);
        let bar_h = cup_h * 0.52;
        let bar = ShellRect::new(
            cup.x + (cup.w - bar_w) * 0.5,
            cup.y + (cup.h - bar_h) * 0.5,
            bar_w,
            bar_h,
        );
        canvas.fill_rounded_rect(bar, bar_w * 0.5, accent);
    }

    let mic_end_x = cx - r * 0.14;
    let mic_end_y = left_cup.bottom() + r * 0.24;
    canvas.draw_line(
        left_cup.x + cup_w * 0.45,
        left_cup.bottom() - cup_h * 0.14,
        mic_end_x,
        mic_end_y,
        (3.2 * scale).max(2.0),
        ShellColor::rgb(96, 112, 134),
    );
    canvas.fill_circle(mic_end_x, mic_end_y, (4.8 * scale).max(3.0), accent);
}

/// Renders the calm Mouse `Sensitivity` visual card preview (no duplicated battery/connection).
pub fn draw_mouse_studio_visual(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    dpi: Option<&DpiConfig>,
) {
    let active_stage = dpi.map_or(0, |d| d.active_stage);
    let led_color = stage_color(active_stage);
    let cx = bounds.x + bounds.w * 0.5;
    let cy = bounds.y + bounds.h * 0.5;
    let mh = (bounds.h * 0.78).min(198.0 * scale);

    canvas.fill_radial_glow(cx, cy, mh * 0.80, led_color.with_alpha(26));
    draw_hero_mouse_art(
        canvas,
        cx,
        cy,
        mh,
        scale,
        led_color,
        to_shell_color(theme.colors.accent),
    );
}

/// Renders the interactive top-down mouse schematic for `Buttons & Macros`.
pub fn draw_mouse_button_schematic(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    dpi: Option<&DpiConfig>,
    selected_zone: MouseZone,
    hits: &mut Vec<HitRegion>,
) {
    let active_stage = dpi.map_or(0, |d| d.active_stage);
    let led_color = stage_color(active_stage);
    let accent = to_shell_color(theme.colors.accent);
    let accent_fill = accent.with_alpha(72);
    let idle_fill = ShellColor::rgba(255, 255, 255, 10);
    let idle_stroke = ShellColor::rgba(255, 255, 255, 36);

    let cx = bounds.x + bounds.w * 0.5;
    let cy = bounds.y + bounds.h * 0.5;
    let mh = (bounds.h * 0.84).min(248.0 * scale);
    let mw = mh * 0.50;
    let body = ShellRect::new(cx - mw * 0.5, cy - mh * 0.5, mw, mh);

    canvas.fill_radial_glow(cx, body.y + mh * 0.52, mw * 0.74, led_color.with_alpha(22));
    canvas.fill_rounded_rect_gradient(
        body,
        mw * 0.48,
        ShellColor::rgb(31, 41, 58),
        ShellColor::rgb(17, 23, 35),
    );
    canvas.stroke_rounded_rect(
        body,
        mw * 0.48,
        (1.5 * scale).max(1.0),
        ShellColor::rgba(255, 255, 255, 52),
    );

    let seam_y = body.y + mh * 0.40;
    canvas.draw_line(
        body.x + mw * 0.08,
        seam_y,
        body.right() - mw * 0.08,
        seam_y,
        (1.0 * scale).max(0.8),
        ShellColor::rgba(255, 255, 255, 26),
    );
    canvas.draw_line(
        cx,
        body.y + mh * 0.04,
        cx,
        seam_y,
        (1.1 * scale).max(0.9),
        ShellColor::rgba(255, 255, 255, 34),
    );

    let lmb = ShellRect::new(body.x + mw * 0.11, body.y + mh * 0.06, mw * 0.35, mh * 0.31);
    let lmb_sel = selected_zone == MouseZone::Lmb;
    canvas.fill_rounded_rect(
        lmb,
        mw * 0.16,
        if lmb_sel { accent_fill } else { idle_fill },
    );
    canvas.stroke_rounded_rect(
        lmb,
        mw * 0.16,
        if lmb_sel { 1.8 * scale } else { 1.0 * scale },
        if lmb_sel { accent } else { idle_stroke },
    );
    hits.push(HitRegion::new(
        lmb,
        HitTarget::SelectMouseZone(MouseZone::Lmb),
        true,
    ));

    let rmb = ShellRect::new(cx + mw * 0.04, body.y + mh * 0.06, mw * 0.35, mh * 0.31);
    let rmb_sel = selected_zone == MouseZone::Rmb;
    canvas.fill_rounded_rect(
        rmb,
        mw * 0.16,
        if rmb_sel { accent_fill } else { idle_fill },
    );
    canvas.stroke_rounded_rect(
        rmb,
        mw * 0.16,
        if rmb_sel { 1.8 * scale } else { 1.0 * scale },
        if rmb_sel { accent } else { idle_stroke },
    );
    hits.push(HitRegion::new(
        rmb,
        HitTarget::SelectMouseZone(MouseZone::Rmb),
        true,
    ));

    let ww = (mw * 0.16).max(6.0 * scale);
    let wh = mh * 0.17;
    let mid = ShellRect::new(cx - ww * 0.5, body.y + mh * 0.11, ww, wh);
    let mid_sel = selected_zone == MouseZone::Mid;
    canvas.fill_rounded_rect(
        mid,
        ww * 0.48,
        if mid_sel {
            accent_fill.with_alpha(140)
        } else {
            ShellColor::rgb(12, 16, 24)
        },
    );
    canvas.stroke_rounded_rect(
        mid,
        ww * 0.48,
        if mid_sel { 2.0 * scale } else { 1.3 * scale },
        if mid_sel {
            accent
        } else {
            ShellColor::rgba(255, 255, 255, 65)
        },
    );
    hits.push(HitRegion::new(
        mid.inset(-3.0 * scale),
        HitTarget::SelectMouseZone(MouseZone::Mid),
        true,
    ));

    let g5 = ShellRect::new(body.x - mw * 0.06, body.y + mh * 0.35, mw * 0.12, mh * 0.14);
    let g5_sel = selected_zone == MouseZone::G5;
    canvas.fill_rounded_rect(
        g5,
        4.0 * scale,
        if g5_sel {
            accent
        } else {
            ShellColor::rgb(46, 54, 72)
        },
    );
    canvas.stroke_rounded_rect(
        g5,
        4.0 * scale,
        (1.4 * scale).max(1.0),
        if g5_sel {
            ShellColor::rgb(224, 242, 254)
        } else {
            idle_stroke
        },
    );
    hits.push(HitRegion::new(
        g5.inset(-5.0 * scale),
        HitTarget::SelectMouseZone(MouseZone::G5),
        true,
    ));

    let g4 = ShellRect::new(body.x - mw * 0.06, body.y + mh * 0.53, mw * 0.12, mh * 0.14);
    let g4_sel = selected_zone == MouseZone::G4;
    canvas.fill_rounded_rect(
        g4,
        4.0 * scale,
        if g4_sel {
            accent
        } else {
            ShellColor::rgb(46, 54, 72)
        },
    );
    canvas.stroke_rounded_rect(
        g4,
        4.0 * scale,
        (1.4 * scale).max(1.0),
        if g4_sel {
            ShellColor::rgb(224, 242, 254)
        } else {
            idle_stroke
        },
    );
    hits.push(HitRegion::new(
        g4.inset(-5.0 * scale),
        HitTarget::SelectMouseZone(MouseZone::G4),
        true,
    ));

    let led_y = body.y + mh * 0.51;
    canvas.fill_radial_glow(cx, led_y, 16.0 * scale, led_color.with_alpha(95));
    canvas.fill_circle(cx, led_y, (4.0 * scale).max(2.6), led_color);

    if bounds.w >= 230.0 * scale {
        let lbl_font = 12.0 * scale;
        let label_col = |zone: MouseZone| {
            if zone == selected_zone {
                accent
            } else {
                to_shell_color(theme.colors.text_secondary)
            }
        };
        let line_col = |zone: MouseZone| {
            if zone == selected_zone {
                accent.with_alpha(190)
            } else {
                ShellColor::rgba(255, 255, 255, 38)
            }
        };

        let left_edge = (body.x - 16.0 * scale).max(bounds.x + 48.0 * scale);
        let right_edge = (body.right() + 16.0 * scale).min(bounds.right() - 56.0 * scale);

        let lmb_y = lmb.y + lmb.h * 0.42;
        canvas.draw_line(
            lmb.x + 4.0 * scale,
            lmb_y,
            left_edge,
            lmb_y,
            1.0 * scale,
            line_col(MouseZone::Lmb),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                bounds.x,
                lmb_y - 10.0 * scale,
                (left_edge - bounds.x - 6.0 * scale).max(30.0),
                20.0 * scale,
            ),
            "LMB",
            lbl_font,
            700,
            false,
            label_col(MouseZone::Lmb),
            TextAlign::Right,
        );

        let g5_y = g5.y + g5.h * 0.5;
        canvas.draw_line(
            g5.x - 2.0 * scale,
            g5_y,
            left_edge,
            g5_y,
            1.0 * scale,
            line_col(MouseZone::G5),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                bounds.x,
                g5_y - 10.0 * scale,
                (left_edge - bounds.x - 6.0 * scale).max(30.0),
                20.0 * scale,
            ),
            "G5",
            lbl_font,
            700,
            false,
            label_col(MouseZone::G5),
            TextAlign::Right,
        );

        let g4_y = g4.y + g4.h * 0.5;
        canvas.draw_line(
            g4.x - 2.0 * scale,
            g4_y,
            left_edge,
            g4_y,
            1.0 * scale,
            line_col(MouseZone::G4),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                bounds.x,
                g4_y - 10.0 * scale,
                (left_edge - bounds.x - 6.0 * scale).max(30.0),
                20.0 * scale,
            ),
            "G4",
            lbl_font,
            700,
            false,
            label_col(MouseZone::G4),
            TextAlign::Right,
        );

        let rmb_y = rmb.y + rmb.h * 0.22;
        canvas.draw_line(
            rmb.right() - 4.0 * scale,
            rmb_y,
            right_edge,
            rmb_y,
            1.0 * scale,
            line_col(MouseZone::Rmb),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_edge + 6.0 * scale,
                rmb_y - 10.0 * scale,
                (bounds.right() - right_edge - 6.0 * scale).max(34.0),
                20.0 * scale,
            ),
            "RMB",
            lbl_font,
            700,
            false,
            label_col(MouseZone::Rmb),
            TextAlign::Left,
        );

        let mid_anchor_y = mid.y + mid.h * 0.72;
        let mid_y = mid_anchor_y.max(rmb_y + 26.0 * scale);
        canvas.draw_line(
            mid.right() + 2.0 * scale,
            mid_anchor_y,
            right_edge,
            mid_y,
            1.0 * scale,
            line_col(MouseZone::Mid),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_edge + 6.0 * scale,
                mid_y - 10.0 * scale,
                (bounds.right() - right_edge - 6.0 * scale).max(46.0),
                20.0 * scale,
            ),
            "Middle",
            lbl_font,
            700,
            false,
            label_col(MouseZone::Mid),
            TextAlign::Left,
        );
    }
}

/// Renders the interactive Nocturne TKL keyboard schematic locked to `max_width = 960 px`.
#[allow(clippy::too_many_arguments)]
pub fn draw_tkl_studio_schematic(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    lighting: &[LightingConfig],
    per_key_preset: PerKeyPreset,
    per_key_painted: &[KeyLedColor],
    per_key_paint_mode: bool,
    game_mode: Option<&GameModeConfig>,
    mappings: &[ButtonMapping],
    selected_key_index: usize,
    animation_phase: f32,
    reduced_motion: bool,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> ShellRect {
    draw_tkl_studio_schematic_layout(
        canvas,
        bounds,
        scale,
        theme,
        KeyboardLayout::Ansi,
        lighting,
        per_key_preset,
        per_key_painted,
        per_key_paint_mode,
        game_mode,
        mappings,
        selected_key_index,
        animation_phase,
        reduced_motion,
        enabled,
        hits,
    )
}

/// Renders the interactive Nocturne TKL schematic using the selected physical [`KeyboardLayout`].
#[allow(clippy::too_many_arguments)]
pub fn draw_tkl_studio_schematic_layout(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    layout: KeyboardLayout,
    lighting: &[LightingConfig],
    per_key_preset: PerKeyPreset,
    per_key_painted: &[KeyLedColor],
    per_key_paint_mode: bool,
    game_mode: Option<&GameModeConfig>,
    mappings: &[ButtonMapping],
    selected_key_index: usize,
    animation_phase: f32,
    reduced_motion: bool,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> ShellRect {
    let accent = to_shell_color(theme.colors.accent);
    let amber = to_shell_color(theme.colors.warning);
    let (rgb_color, rgb_alpha) = resolve_lighting_glow(lighting, animation_phase, reduced_motion);

    let max_chassis_w = (TKL_MAX_WIDTH * scale).min(bounds.w);
    let chassis_w = max_chassis_w.max(320.0 * scale).min(bounds.w);
    let inner_pad = (12.0 * scale).max(8.0);
    let key_gap = (4.5 * scale).max(2.6);
    let unit_w = ((chassis_w - inner_pad * 2.0) / 18.0).max(12.0);
    let key_h = (unit_w * 0.64).clamp(20.0 * scale, 34.0 * scale);
    let row_step = key_h + key_gap;
    let chassis_h = (inner_pad * 2.0 + row_step * 6.0 - key_gap).min(bounds.h);

    let chassis_x = bounds.x + (bounds.w - chassis_w) * 0.5;
    let chassis_y = bounds.y + (bounds.h - chassis_h) * 0.5;
    let chassis = ShellRect::new(chassis_x, chassis_y, chassis_w, chassis_h);

    if rgb_alpha > 0.04 {
        canvas.fill_radial_glow(
            chassis.x + chassis.w * 0.5,
            chassis.y + chassis.h * 0.55,
            chassis.w * 0.42,
            rgb_color.with_alpha((rgb_alpha * 34.0).round() as u8),
        );
    }

    canvas.fill_rounded_rect_gradient(
        chassis,
        (14.0 * scale).max(8.0),
        ShellColor::rgb(16, 22, 34),
        ShellColor::rgb(11, 15, 25),
    );
    canvas.stroke_rounded_rect(
        chassis,
        (14.0 * scale).max(8.0),
        (1.2 * scale).max(1.0),
        ShellColor::rgba(255, 255, 255, 42),
    );

    let actual_row_step = ((chassis_h - inner_pad * 2.0 + key_gap) / 6.0).max(16.0);
    let actual_key_h = (actual_row_step - key_gap).max(12.0);
    let highlight_keys = per_key_preset.highlight_keys();
    let preset_accent = rgb_color;

    for (idx, spec) in TKL_KEYS.iter().enumerate() {
        let kx = chassis.x + inner_pad + spec.col_u * unit_w + key_gap * 0.5;
        let ky = chassis.y + inner_pad + f32::from(spec.row) * actual_row_step;
        let kw = (spec.width_u * unit_w - key_gap).max(10.0);
        let kh = actual_key_h;
        let key_rect = ShellRect::new(kx, ky, kw, kh);

        let is_selected = idx == selected_key_index;
        let hid_usage = tkl_control_to_hid_usage(spec.control_id);
        let painted_color = hid_usage.and_then(|usage| {
            per_key_painted
                .iter()
                .find(|entry| entry.key_code == usage)
                .map(|entry| rgb_to_shell(entry.color.r, entry.color.g, entry.color.b))
        });
        let is_preset_key = per_key_preset != PerKeyPreset::Off
            && !highlight_keys.is_empty()
            && hid_usage.is_some_and(|usage| highlight_keys.contains(&usage));
        let is_game_mode_blocked = game_mode
            .is_some_and(|gm| hid_usage.is_some_and(|usage| gm.disabled_usages().contains(&usage)));
        let has_bind = mappings.iter().any(|m| m.control_id == spec.control_id);
        let key_accent = painted_color.unwrap_or(preset_accent);
        let key_r = (7.0 * scale).min(kh * 0.28).max(3.5);

        let fill = if let Some(paint) = painted_color {
            paint.with_alpha(86)
        } else if is_selected && per_key_paint_mode {
            accent.with_alpha(64)
        } else if is_preset_key {
            preset_accent.with_alpha(44)
        } else if is_game_mode_blocked {
            amber.with_alpha(24)
        } else {
            ShellColor::rgb(23, 30, 46)
        };
        let stroke = if is_selected {
            accent
        } else if is_game_mode_blocked {
            amber.with_alpha(190)
        } else if painted_color.is_some() || is_preset_key {
            key_accent
        } else {
            ShellColor::rgba(255, 255, 255, 34)
        };
        let stroke_w =
            if is_selected || is_game_mode_blocked || painted_color.is_some() || is_preset_key {
                (1.4 * scale).max(1.0)
            } else {
                (0.95 * scale).max(0.8)
            };

        canvas.fill_rounded_rect(key_rect, key_r, fill);
        canvas.stroke_rounded_rect(key_rect, key_r, stroke_w, stroke);

        let bar_h = (3.0 * scale).clamp(1.6, 3.6);
        if painted_color.is_some() || is_preset_key {
            canvas.fill_rect(
                ShellRect::new(
                    kx + 3.0 * scale,
                    ky + kh - bar_h - 1.2,
                    (kw - 6.0 * scale).max(1.0),
                    bar_h,
                ),
                key_accent,
            );
        } else if rgb_alpha > 0.02 && !is_game_mode_blocked {
            canvas.fill_rect(
                ShellRect::new(
                    kx + 3.0 * scale,
                    ky + kh - bar_h - 1.2,
                    (kw - 6.0 * scale).max(1.0),
                    bar_h,
                ),
                rgb_color.with_alpha((rgb_alpha * 220.0).round().clamp(0.0, 255.0) as u8),
            );
        }

        if has_bind {
            canvas.fill_circle(
                key_rect.right() - 4.2 * scale,
                key_rect.y + 4.2 * scale,
                (2.3 * scale).max(1.8),
                accent,
            );
        }

        let is_arrow = matches!(spec.control_id, 0x014C | 0x0155 | 0x0156 | 0x0157);
        let legend_color = if is_game_mode_blocked {
            amber
        } else if is_selected {
            ShellColor::rgb(255, 255, 255)
        } else {
            ShellColor::rgba(232, 238, 248, 224)
        };
        if is_arrow {
            let acx = kx + kw * 0.5;
            let acy = ky + (kh - bar_h) * 0.5;
            let ar = (3.4 * scale).min(kh * 0.16).max(2.2);
            let at = (1.3 * scale).max(1.0);
            match spec.control_id {
                0x014C => {
                    canvas.draw_line(acx, acy + ar, acx, acy - ar, at, legend_color);
                    canvas.draw_line(
                        acx - ar * 0.68,
                        acy - ar * 0.22,
                        acx,
                        acy - ar,
                        at,
                        legend_color,
                    );
                    canvas.draw_line(
                        acx + ar * 0.68,
                        acy - ar * 0.22,
                        acx,
                        acy - ar,
                        at,
                        legend_color,
                    );
                }
                0x0156 => {
                    canvas.draw_line(acx, acy - ar, acx, acy + ar, at, legend_color);
                    canvas.draw_line(
                        acx - ar * 0.68,
                        acy + ar * 0.22,
                        acx,
                        acy + ar,
                        at,
                        legend_color,
                    );
                    canvas.draw_line(
                        acx + ar * 0.68,
                        acy + ar * 0.22,
                        acx,
                        acy + ar,
                        at,
                        legend_color,
                    );
                }
                0x0155 => {
                    canvas.draw_line(acx + ar, acy, acx - ar, acy, at, legend_color);
                    canvas.draw_line(
                        acx - ar * 0.22,
                        acy - ar * 0.68,
                        acx - ar,
                        acy,
                        at,
                        legend_color,
                    );
                    canvas.draw_line(
                        acx - ar * 0.22,
                        acy + ar * 0.68,
                        acx - ar,
                        acy,
                        at,
                        legend_color,
                    );
                }
                _ => {
                    canvas.draw_line(acx - ar, acy, acx + ar, acy, at, legend_color);
                    canvas.draw_line(
                        acx + ar * 0.22,
                        acy - ar * 0.68,
                        acx + ar,
                        acy,
                        at,
                        legend_color,
                    );
                    canvas.draw_line(
                        acx + ar * 0.22,
                        acy + ar * 0.68,
                        acx + ar,
                        acy,
                        at,
                        legend_color,
                    );
                }
            }
        } else {
            let display_legend = if layout != KeyboardLayout::Ansi {
                match (layout, hid_usage) {
                    (
                        KeyboardLayout::Azerty,
                        Some(u @ (0x14 | 0x1A | 0x04 | 0x1D | 0x33 | 0x10 | 0x1E..=0x27)),
                    ) => ui::key_legend_for_layout(layout, u),
                    (KeyboardLayout::Qwertz, Some(u @ (0x1C | 0x1D))) => {
                        ui::key_legend_for_layout(layout, u)
                    }
                    (_, Some(0xE6)) => "AltGr",
                    _ => pretty_key_legend(spec.label),
                }
            } else {
                pretty_key_legend(spec.label)
            };
            let unit_w_txt = measure_ui_text(display_legend, 1.0, false).max(0.45);
            let max_by_w = (kw - 4.0 * scale).max(4.0) / unit_w_txt;
            let max_by_h = (kh - bar_h - 4.0 * scale).max(4.0) * 0.56;
            let key_font = max_by_w.min(max_by_h).clamp(6.0 * scale, 10.5 * scale);
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    kx + 1.0,
                    ky + 1.0,
                    (kw - 2.0).max(2.0),
                    (kh - bar_h - 1.0).max(4.0),
                ),
                display_legend,
                key_font,
                700,
                false,
                legend_color,
                TextAlign::Center,
            );
        }

        if is_game_mode_blocked {
            let sy = ky + (kh - bar_h) * 0.5;
            canvas.draw_line(
                kx + kw * 0.16,
                sy,
                kx + kw * 0.84,
                sy,
                (1.4 * scale).max(1.0),
                amber,
            );
        }

        hits.push(HitRegion::new(
            key_rect,
            HitTarget::SelectTklKey(idx),
            enabled,
        ));
    }

    chassis
}

/// Converts compact matrix keys into calm human keycap legends.
#[must_use]
fn pretty_key_legend(raw: &str) -> &str {
    match raw {
        "ESC" => "Esc",
        "ENT" => "Enter",
        "SHF" => "Shift",
        "CTL" => "Ctrl",
        "WIN" => "Win",
        "ALT" => "Alt",
        "MNU" => "Menu",
        "SPACE" => "Space",
        "TAB" => "Tab",
        "CAP" => "Caps",
        "BSP" => "Bksp",
        "FN" => "Fn",
        other => other,
    }
}

/// Renders the calm Headset `Acoustic Monitor` visual card art (no duplicated header).
pub fn draw_headset_studio_visual(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    sidetone: Option<SidetoneLevel>,
    animation_phase: f32,
    reduced_motion: bool,
) {
    let pct = sidetone.map_or(0, SidetoneLevel::as_percent);
    let emerald = to_shell_color(theme.colors.success);
    let cx = bounds.x + bounds.w * 0.5;
    let cy = bounds.y + bounds.h * 0.48;
    let r = (bounds.h * 0.30).min(bounds.w * 0.28).min(64.0 * scale);
    let pulse = if reduced_motion || pct == 0 {
        0.0
    } else {
        (animation_phase * std::f32::consts::TAU).sin() * 2.5 * scale
    };
    draw_hero_headset_art(canvas, cx, cy, r + pulse, scale, emerald, pct);
}

fn resolve_lighting_glow(
    lighting: &[LightingConfig],
    animation_phase: f32,
    reduced_motion: bool,
) -> (ShellColor, f32) {
    let Some(zone) = lighting.first() else {
        return (ShellColor::rgb(127, 212, 255), 0.0);
    };
    let brightness = f32::from(zone.brightness) / 100.0;
    match zone.effect {
        LightingEffect::Off => (ShellColor::rgb(127, 212, 255), 0.0),
        LightingEffect::Static { color } => (rgb_to_shell(color.r, color.g, color.b), brightness),
        LightingEffect::Breathing { color, .. } => {
            let breath = if reduced_motion {
                1.0
            } else {
                0.42 + 0.58 * (0.5 + 0.5 * (animation_phase * std::f32::consts::TAU).sin())
            };
            (rgb_to_shell(color.r, color.g, color.b), brightness * breath)
        }
        LightingEffect::ColorCycle { .. } => {
            let hue = if reduced_motion {
                198.0
            } else {
                (animation_phase * 360.0) % 360.0
            };
            (hsv_to_rgb(hue, 0.78, 0.96), brightness)
        }
    }
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> ShellColor {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h as i32).rem_euclid(360) {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    ShellColor::rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}
