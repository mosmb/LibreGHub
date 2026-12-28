//! Interactive vector hardware schematics for the Workbench visual pane.

use core_designsystem::DesignTheme;
use domain::{
    ButtonMapping, DpiConfig, KeyLedColor, LightingConfig, LightingEffect, PerKeyPreset,
    SidetoneLevel,
};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{rgb_to_shell, to_shell_color, Canvas};
use crate::workbench::layout::{
    measure_native_text_width, tkl_control_to_hid_usage, HitRegion, HitTarget, MouseZone, TKL_KEYS,
};

/// Colors used for DPI stage LED dots (matching `SPEC.md` semantic signal rule).
pub const DPI_STAGE_COLORS: [ShellColor; 5] = [
    ShellColor::rgb(248, 250, 252),
    ShellColor::rgb(56, 189, 248),
    ShellColor::rgb(52, 211, 153),
    ShellColor::rgb(251, 191, 36),
    ShellColor::rgb(248, 113, 113),
];

/// Returns the indicator LED color for a zero-based DPI stage index.
#[must_use]
pub fn stage_color(stage_index: u8) -> ShellColor {
    DPI_STAGE_COLORS[usize::from(stage_index) % DPI_STAGE_COLORS.len()]
}

/// Renders the interactive top-down G PRO X LIGHTSPEED mouse schematic.
#[allow(clippy::too_many_arguments)]
pub fn draw_mouse_schematic(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    dpi: Option<&DpiConfig>,
    selected_zone: MouseZone,
    hits: &mut Vec<HitRegion>,
) {
    let pad = 12.0 * scale;
    let active_stage = dpi.map_or(0, |d| d.active_stage);
    let led_color = stage_color(active_stage);

    let header_font = 12.0 * scale;
    let stage_lbl = format!("LED ● Stage {}", active_stage + 1);
    let right_w = (measure_native_text_width(&stage_lbl, header_font, false) + 6.0 * scale)
        .min(bounds.w * 0.44);
    let left_w = (bounds.w - pad * 2.0 - right_w - 8.0 * scale).max(60.0 * scale);
    canvas.draw_text(
        ShellRect::new(bounds.x + pad, bounds.y + 8.0 * scale, left_w, 20.0 * scale),
        "Button map · click a zone",
        header_font,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    canvas.draw_numeric_text(
        ShellRect::new(
            bounds.right() - pad - right_w,
            bounds.y + 8.0 * scale,
            right_w,
            20.0 * scale,
        ),
        stage_lbl,
        header_font,
        600,
        led_color,
        TextAlign::Right,
    );

    let area = ShellRect::new(
        bounds.x + pad,
        bounds.y + 30.0 * scale,
        (bounds.w - pad * 2.0).max(60.0),
        (bounds.h - 42.0 * scale).max(80.0),
    );
    let cx = area.x + area.w * 0.5;
    let cy = area.y + area.h * 0.52;
    let mh = (area.h * 0.86).min(290.0 * scale);
    let mw = mh * 0.52;
    let body = ShellRect::new(cx - mw * 0.5, cy - mh * 0.5, mw, mh);

    canvas.fill_radial_glow(cx, body.y + mh * 0.72, mw * 0.72, led_color.with_alpha(26));

    canvas.fill_rounded_rect(
        ShellRect::new(body.x + 2.0 * scale, body.y + 6.0 * scale, body.w, body.h),
        mw * 0.48,
        ShellColor::rgba(0, 0, 0, 90),
    );

    canvas.fill_rounded_rect_gradient(
        body,
        mw * 0.48,
        ShellColor::rgb(35, 41, 54),
        ShellColor::rgb(17, 20, 28),
    );
    canvas.stroke_rounded_rect(
        body,
        mw * 0.48,
        1.5 * scale,
        ShellColor::rgba(255, 255, 255, 46),
    );

    let seam_y = body.y + mh * 0.41;
    canvas.draw_line(
        body.x + mw * 0.08,
        seam_y,
        body.right() - mw * 0.08,
        seam_y,
        1.1 * scale,
        ShellColor::rgba(255, 255, 255, 28),
    );
    canvas.draw_line(
        cx,
        body.y + mh * 0.03,
        cx,
        seam_y,
        1.2 * scale,
        ShellColor::rgba(255, 255, 255, 34),
    );

    let accent = to_shell_color(theme.colors.accent);
    let accent_fill = ShellColor::rgba(accent.r, accent.g, accent.b, 72);
    let idle_fill = ShellColor::rgba(255, 255, 255, 10);
    let idle_stroke = ShellColor::rgba(255, 255, 255, 34);

    let lmb = ShellRect::new(body.x + mw * 0.11, body.y + mh * 0.06, mw * 0.35, mh * 0.32);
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

    let rmb = ShellRect::new(cx + mw * 0.04, body.y + mh * 0.06, mw * 0.35, mh * 0.32);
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

    let wheel_w = mw * 0.15;
    let wheel_h = mh * 0.16;
    let mid = ShellRect::new(cx - wheel_w * 0.5, body.y + mh * 0.12, wheel_w, wheel_h);
    let mid_sel = selected_zone == MouseZone::Mid;
    canvas.fill_rounded_rect(
        mid,
        wheel_w * 0.45,
        if mid_sel {
            accent_fill.with_alpha(130)
        } else {
            ShellColor::rgb(14, 17, 23)
        },
    );
    canvas.stroke_rounded_rect(
        mid,
        wheel_w * 0.45,
        if mid_sel { 1.8 * scale } else { 1.2 * scale },
        if mid_sel {
            accent
        } else {
            ShellColor::rgba(255, 255, 255, 65)
        },
    );
    for i in 1..=3 {
        let ny = mid.y + mid.h * (i as f32 / 4.0);
        canvas.draw_line(
            mid.x + 2.5 * scale,
            ny,
            mid.right() - 2.5 * scale,
            ny,
            1.0 * scale,
            ShellColor::rgba(255, 255, 255, 45),
        );
    }
    hits.push(HitRegion::new(
        mid,
        HitTarget::SelectMouseZone(MouseZone::Mid),
        true,
    ));

    let g5 = ShellRect::new(
        body.x - mw * 0.045,
        body.y + mh * 0.36,
        mw * 0.10,
        mh * 0.15,
    );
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
        1.2 * scale,
        if g5_sel {
            ShellColor::rgb(224, 242, 254)
        } else {
            idle_stroke
        },
    );
    hits.push(HitRegion::new(
        g5.inset(-4.0 * scale),
        HitTarget::SelectMouseZone(MouseZone::G5),
        true,
    ));

    let g4 = ShellRect::new(
        body.x - mw * 0.045,
        body.y + mh * 0.54,
        mw * 0.10,
        mh * 0.15,
    );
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
        1.2 * scale,
        if g4_sel {
            ShellColor::rgb(224, 242, 254)
        } else {
            idle_stroke
        },
    );
    hits.push(HitRegion::new(
        g4.inset(-4.0 * scale),
        HitTarget::SelectMouseZone(MouseZone::G4),
        true,
    ));

    let led_y = body.y + mh * 0.48;
    canvas.fill_radial_glow(cx, led_y, 18.0 * scale, led_color.with_alpha(90));
    canvas.fill_circle(cx, led_y, 4.2 * scale, led_color);
    canvas.stroke_circle(
        cx,
        body.y + mh * 0.72,
        mw * 0.14,
        1.6 * scale,
        ShellColor::rgba(255, 255, 255, 28),
    );

    if area.w >= 210.0 * scale && mh >= 115.0 * scale {
        let callout_col = |zone: MouseZone| {
            if zone == selected_zone {
                accent
            } else {
                to_shell_color(theme.colors.text_tertiary)
            }
        };
        let line_col = |zone: MouseZone| {
            if zone == selected_zone {
                accent.with_alpha(190)
            } else {
                ShellColor::rgba(255, 255, 255, 38)
            }
        };

        let left_x = area.x + 2.0 * scale;
        let right_x = area.right() - 44.0 * scale;

        draw_callout(
            canvas,
            lmb.x + 6.0 * scale,
            lmb.y + lmb.h * 0.38,
            left_x + 36.0 * scale,
            lmb.y + lmb.h * 0.38,
            ShellRect::new(
                left_x,
                lmb.y + lmb.h * 0.38 - 10.0 * scale,
                34.0 * scale,
                20.0 * scale,
            ),
            "LMB",
            scale,
            line_col(MouseZone::Lmb),
            callout_col(MouseZone::Lmb),
            TextAlign::Left,
        );
        draw_callout(
            canvas,
            rmb.right() - 6.0 * scale,
            rmb.y + rmb.h * 0.38,
            right_x - 2.0 * scale,
            rmb.y + rmb.h * 0.38,
            ShellRect::new(
                right_x,
                rmb.y + rmb.h * 0.38 - 10.0 * scale,
                42.0 * scale,
                20.0 * scale,
            ),
            "RMB",
            scale,
            line_col(MouseZone::Rmb),
            callout_col(MouseZone::Rmb),
            TextAlign::Right,
        );
        draw_callout(
            canvas,
            mid.right(),
            mid.y + mid.h * 0.80,
            right_x - 2.0 * scale,
            mid.y + mid.h * 0.80,
            ShellRect::new(
                right_x,
                mid.y + mid.h * 0.80 - 10.0 * scale,
                42.0 * scale,
                20.0 * scale,
            ),
            "MID",
            scale,
            line_col(MouseZone::Mid),
            callout_col(MouseZone::Mid),
            TextAlign::Right,
        );
        draw_callout(
            canvas,
            g5.x,
            g5.y + g5.h * 0.5,
            left_x + 28.0 * scale,
            g5.y + g5.h * 0.5,
            ShellRect::new(
                left_x,
                g5.y + g5.h * 0.5 - 10.0 * scale,
                28.0 * scale,
                20.0 * scale,
            ),
            "G5",
            scale,
            line_col(MouseZone::G5),
            callout_col(MouseZone::G5),
            TextAlign::Left,
        );
        draw_callout(
            canvas,
            g4.x,
            g4.y + g4.h * 0.5,
            left_x + 28.0 * scale,
            g4.y + g4.h * 0.5,
            ShellRect::new(
                left_x,
                g4.y + g4.h * 0.5 - 10.0 * scale,
                28.0 * scale,
                20.0 * scale,
            ),
            "G4",
            scale,
            line_col(MouseZone::G4),
            callout_col(MouseZone::G4),
            TextAlign::Left,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_callout(
    canvas: &mut Canvas,
    from_x: f32,
    from_y: f32,
    to_x: f32,
    to_y: f32,
    label_rect: ShellRect,
    label: &str,
    scale: f32,
    line_color: ShellColor,
    text_color: ShellColor,
    align: TextAlign,
) {
    canvas.draw_line(from_x, from_y, to_x, to_y, 1.0 * scale, line_color);
    canvas.fill_circle(from_x, from_y, 2.2 * scale, line_color);
    canvas.draw_text(
        label_rect,
        label,
        12.0 * scale,
        600,
        true,
        text_color,
        align,
        false,
    );
}

/// Renders the interactive brushed-aluminum G915 X LIGHTSPEED TKL keycap schematic.
#[allow(clippy::too_many_arguments)]
pub fn draw_keyboard_schematic(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    lighting: &[LightingConfig],
    mappings: &[ButtonMapping],
    selected_key_index: usize,
    per_key_preset: PerKeyPreset,
    per_key_painted: &[KeyLedColor],
    per_key_paint_mode: bool,
    animation_phase: f32,
    reduced_motion: bool,
    hits: &mut Vec<HitRegion>,
) {
    let pad = 12.0 * scale;
    let header_font = 12.0 * scale;
    let right_lbl = "● = custom bind";
    let right_w = (measure_native_text_width(right_lbl, header_font, false) + 6.0 * scale)
        .min(bounds.w * 0.46);
    let left_w = (bounds.w - pad * 2.0 - right_w - 8.0 * scale).max(60.0 * scale);
    canvas.draw_text(
        ShellRect::new(bounds.x + pad, bounds.y + 8.0 * scale, left_w, 20.0 * scale),
        "G915 X TKL · click a key",
        header_font,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            bounds.right() - pad - right_w,
            bounds.y + 8.0 * scale,
            right_w,
            20.0 * scale,
        ),
        right_lbl,
        header_font,
        600,
        false,
        to_shell_color(theme.colors.accent),
        TextAlign::Right,
        false,
    );

    let (rgb_color, rgb_alpha) = resolve_lighting_glow(lighting, animation_phase, reduced_motion);

    let chassis = ShellRect::new(
        bounds.x + pad,
        bounds.y + 42.0 * scale,
        (bounds.w - pad * 2.0).max(160.0),
        (bounds.h - 68.0 * scale)
            .min(186.0 * scale)
            .max(118.0 * scale),
    );

    if rgb_alpha > 0.04 {
        canvas.fill_radial_glow(
            chassis.x + chassis.w * 0.5,
            chassis.y + chassis.h * 0.55,
            chassis.w * 0.60,
            rgb_color.with_alpha((rgb_alpha * 34.0).round() as u8),
        );
    }

    canvas.fill_rounded_rect_gradient(
        chassis,
        10.0 * scale,
        ShellColor::rgb(33, 37, 47),
        ShellColor::rgb(20, 23, 30),
    );
    canvas.stroke_rounded_rect(
        chassis,
        10.0 * scale,
        1.2 * scale,
        ShellColor::rgba(255, 255, 255, 42),
    );

    let strip_y = chassis.y + 6.0 * scale;
    let mut mx = chassis.x + 10.0 * scale;
    for (idx, lbl) in ["M1", "M2", "M3"].iter().enumerate() {
        let mr = ShellRect::new(mx, strip_y, 22.0 * scale, 13.0 * scale);
        let active = idx == 0;
        canvas.fill_rounded_rect(
            mr,
            3.0 * scale,
            if active {
                to_shell_color(theme.colors.accent_bg)
            } else {
                ShellColor::rgb(16, 19, 25)
            },
        );
        canvas.stroke_rounded_rect(
            mr,
            3.0 * scale,
            1.0 * scale,
            if active {
                to_shell_color(theme.colors.accent_border)
            } else {
                ShellColor::rgba(255, 255, 255, 24)
            },
        );
        canvas.draw_text(
            mr,
            *lbl,
            8.0 * scale,
            600,
            true,
            if active {
                to_shell_color(theme.colors.accent)
            } else {
                to_shell_color(theme.colors.text_tertiary)
            },
            TextAlign::Center,
            false,
        );
        mx += 26.0 * scale;
    }
    canvas.draw_text(
        ShellRect::new(mx + 2.0 * scale, strip_y, 30.0 * scale, 13.0 * scale),
        "· MR",
        8.5 * scale,
        600,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            chassis.x + chassis.w * 0.55,
            strip_y,
            chassis.w * 0.45 - 10.0 * scale,
            13.0 * scale,
        ),
        "Low-Profile TKL",
        8.5 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
        false,
    );

    let inner_x = chassis.x + 8.0 * scale;
    let inner_y = chassis.y + 24.0 * scale;
    let inner_w = (chassis.w - 16.0 * scale).max(100.0);
    let inner_h = (chassis.h - 32.0 * scale).max(80.0);
    let total_units = 18.0f32;
    let key_u = inner_w / total_units;
    let row_h = (inner_h - 5.0 * 3.0 * scale) / 6.0;
    let gap = (2.0 * scale).max(1.0);
    let accent = to_shell_color(theme.colors.accent);

    let highlight_keys = per_key_preset.highlight_keys();
    let preset_accent = if rgb_alpha > 0.04 { rgb_color } else { accent };

    for (idx, spec) in TKL_KEYS.iter().enumerate() {
        let kx = inner_x + spec.col_u * key_u + gap * 0.5;
        let ky = inner_y + f32::from(spec.row) * (row_h + 3.0 * scale);
        let kw = (spec.width_u * key_u - gap).max(4.0);
        let kh = row_h.max(8.0);
        let key_rect = ShellRect::new(kx, ky, kw, kh);

        let is_selected = idx == selected_key_index;
        let hid_usage = tkl_control_to_hid_usage(spec.control_id);
        let painted_color = hid_usage.and_then(|usage| {
            per_key_painted
                .iter()
                .find(|entry| entry.key_code == usage)
                .map(|entry| rgb_to_shell(entry.color.r, entry.color.g, entry.color.b))
        });
        let is_preset_key = painted_color.is_none()
            && !highlight_keys.is_empty()
            && hid_usage.is_some_and(|usage| highlight_keys.contains(&usage));
        let key_accent = painted_color.unwrap_or(preset_accent);
        let has_bind = mappings.iter().any(|m| m.control_id == spec.control_id);

        canvas.fill_rounded_rect(
            key_rect,
            3.5 * scale,
            if let Some(paint) = painted_color {
                paint.with_alpha(92)
            } else if is_selected {
                accent.with_alpha(58)
            } else if is_preset_key {
                preset_accent.with_alpha(46)
            } else {
                ShellColor::rgb(21, 25, 34)
            },
        );
        canvas.stroke_rounded_rect(
            key_rect,
            3.5 * scale,
            if is_selected || is_preset_key || painted_color.is_some() {
                1.4 * scale
            } else {
                0.9 * scale
            },
            if is_selected {
                accent
            } else if painted_color.is_some() || is_preset_key {
                key_accent
            } else {
                ShellColor::rgba(255, 255, 255, 30)
            },
        );

        if painted_color.is_some() || is_preset_key {
            let bar_h = (2.4 * scale).max(1.8);
            canvas.fill_rect(
                ShellRect::new(
                    kx + 2.0 * scale,
                    ky + kh - bar_h - 1.0,
                    (kw - 4.0 * scale).max(1.0),
                    bar_h,
                ),
                key_accent,
            );
        } else if rgb_alpha > 0.02 {
            let bar_h = (2.0 * scale).max(1.4);
            let bar_color =
                rgb_color.with_alpha((rgb_alpha * 230.0).round().clamp(0.0, 255.0) as u8);
            canvas.fill_rect(
                ShellRect::new(
                    kx + 2.0 * scale,
                    ky + kh - bar_h - 1.0,
                    (kw - 4.0 * scale).max(1.0),
                    bar_h,
                ),
                bar_color,
            );
        }

        if has_bind {
            canvas.fill_circle(
                key_rect.right() - 3.6 * scale,
                key_rect.y + 3.6 * scale,
                (1.9 * scale).max(1.5),
                accent,
            );
        }

        if kw >= 10.0 * scale && (spec.label.len() <= 3 || spec.label == "SPACE") {
            let unit_w = measure_native_text_width(spec.label, 1.0, false).max(0.5);
            let max_by_w = (kw - 1.5 * scale) / unit_w;
            let max_by_h = (kh - 3.0 * scale) * 0.46;
            let key_font = max_by_w.min(max_by_h).clamp(5.2 * scale, 8.2 * scale);
            let legend_color = if spec.label == "SPACE" {
                ShellColor::rgba(220, 228, 240, 140)
            } else if is_selected {
                ShellColor::rgb(241, 244, 249)
            } else {
                ShellColor::rgba(220, 228, 240, 210)
            };
            canvas.draw_text_no_ellipsis(
                ShellRect::new(kx, ky, kw, kh - 2.0 * scale),
                spec.label,
                key_font,
                600,
                false,
                legend_color,
                TextAlign::Center,
            );
        }

        hits.push(HitRegion::new(key_rect, HitTarget::SelectTklKey(idx), true));
    }

    let legend_y = chassis.bottom() + 10.0 * scale;
    let mode_label = match lighting.first().map(|z| z.effect) {
        Some(LightingEffect::Static { .. }) => "Mode: Solid",
        Some(LightingEffect::Breathing { .. }) => "Mode: Breathing",
        Some(LightingEffect::ColorCycle { .. }) => "Mode: Color Cycle",
        Some(LightingEffect::Off) | None => "Mode: Off",
    };
    let full_legend = if per_key_paint_mode {
        format!(
            "{mode_label} · 0x8081: PAINT ({} keys)",
            per_key_painted.len()
        )
    } else if !per_key_painted.is_empty() && per_key_preset == PerKeyPreset::Off {
        format!(
            "{mode_label} · 0x8081: Custom ({} keys)",
            per_key_painted.len()
        )
    } else if per_key_preset == PerKeyPreset::Off {
        mode_label.to_string()
    } else {
        format!("{mode_label} · 0x8081: {}", per_key_preset.label())
    };
    canvas.draw_text(
        ShellRect::new(bounds.x + pad, legend_y, bounds.w - pad * 2.0, 18.0 * scale),
        full_legend,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Center,
        false,
    );
}

fn resolve_lighting_glow(
    lighting: &[LightingConfig],
    animation_phase: f32,
    reduced_motion: bool,
) -> (ShellColor, f32) {
    let Some(zone) = lighting.first() else {
        return (ShellColor::rgb(56, 189, 248), 0.0);
    };
    let brightness = f32::from(zone.brightness) / 100.0;
    match zone.effect {
        LightingEffect::Off => (ShellColor::rgb(56, 189, 248), 0.0),
        LightingEffect::Static { color } => (rgb_to_shell(color.r, color.g, color.b), brightness),
        LightingEffect::Breathing { color, .. } => {
            let breath = if reduced_motion {
                1.0
            } else {
                0.4 + 0.6 * (0.5 + 0.5 * (animation_phase * std::f32::consts::TAU).sin())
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

/// Renders the G PRO X headset acoustic monitor vector schematic with sidetone waves.
#[allow(clippy::too_many_arguments)]
pub fn draw_headset_schematic(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    connection_label: &str,
    sidetone: Option<SidetoneLevel>,
    animation_phase: f32,
    reduced_motion: bool,
) {
    let pad = 12.0 * scale;
    let pct = sidetone.map_or(0, SidetoneLevel::as_percent);
    let status_text = if pct > 0 {
        format!("Live sidetone · {pct}%")
    } else {
        "Sidetone 0%".to_string()
    };
    let status_color = if pct > 0 {
        to_shell_color(theme.colors.success)
    } else {
        to_shell_color(theme.colors.text_secondary)
    };

    let header_font = 12.0 * scale;
    let right_w = measure_native_text_width(&status_text, header_font, false) + 4.0 * scale;
    let left_label = "G PRO X · Acoustic monitor";
    let left_needed = measure_native_text_width(left_label, header_font, false) + 4.0 * scale;
    let available = (bounds.w - pad * 2.0).max(80.0 * scale);

    if left_needed + 10.0 * scale + right_w <= available {
        canvas.draw_text(
            ShellRect::new(
                bounds.x + pad,
                bounds.y + 8.0 * scale,
                left_needed,
                20.0 * scale,
            ),
            left_label,
            header_font,
            600,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Left,
            false,
        );
        canvas.draw_numeric_text(
            ShellRect::new(
                bounds.right() - pad - right_w,
                bounds.y + 8.0 * scale,
                right_w,
                20.0 * scale,
            ),
            status_text,
            header_font,
            600,
            status_color,
            TextAlign::Right,
        );
    } else {
        canvas.draw_text(
            ShellRect::new(
                bounds.x + pad,
                bounds.y + 6.0 * scale,
                available,
                18.0 * scale,
            ),
            left_label,
            header_font,
            600,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Left,
            false,
        );
        canvas.draw_numeric_text(
            ShellRect::new(
                bounds.x + pad,
                bounds.y + 24.0 * scale,
                available,
                18.0 * scale,
            ),
            status_text,
            header_font,
            600,
            status_color,
            TextAlign::Left,
        );
    }

    let cx = bounds.x + bounds.w * 0.5;
    let cy = bounds.y + bounds.h * 0.54;
    let r = (bounds.h * 0.24).min(68.0 * scale);

    let pill_y = if left_needed + 10.0 * scale + right_w <= available {
        bounds.y + 38.0 * scale
    } else {
        bounds.y + 48.0 * scale
    };
    let pill_w = (measure_native_text_width(connection_label, 12.0 * scale, false) + 24.0 * scale)
        .max(76.0 * scale);
    let pill = ShellRect::new(cx - pill_w * 0.5, pill_y, pill_w, 24.0 * scale);
    canvas.fill_rounded_rect(pill, 12.0 * scale, to_shell_color(theme.colors.accent_bg));
    canvas.stroke_rounded_rect(
        pill,
        12.0 * scale,
        1.0 * scale,
        to_shell_color(theme.colors.accent_border),
    );
    canvas.draw_text(
        pill,
        connection_label,
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.accent),
        TextAlign::Center,
        false,
    );

    let wave_strength = (f32::from(pct) / 100.0) * 0.9;
    let emerald = to_shell_color(theme.colors.success);
    if wave_strength > 0.02 {
        let pulse = if reduced_motion {
            0.0
        } else {
            (animation_phase * std::f32::consts::TAU).sin() * 3.0 * scale
        };
        canvas.fill_radial_glow(
            cx,
            cy + 8.0 * scale,
            r * 1.45,
            emerald.with_alpha((wave_strength * 38.0).round() as u8),
        );
        for i in 0..3 {
            let offset = (i as f32) * 14.0 * scale + pulse * (i as f32 * 0.4 + 0.4);
            let alpha = ((wave_strength * (1.0 - i as f32 * 0.26)) * 230.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            canvas.stroke_arc(
                cx - r * 0.92,
                cy + 14.0 * scale,
                16.0 * scale + offset,
                std::f32::consts::PI * 0.72,
                std::f32::consts::PI * 1.28,
                1.8 * scale,
                emerald.with_alpha(alpha),
            );
            canvas.stroke_arc(
                cx + r * 0.92,
                cy + 14.0 * scale,
                16.0 * scale + offset,
                -std::f32::consts::PI * 0.28,
                std::f32::consts::PI * 0.28,
                1.8 * scale,
                emerald.with_alpha(alpha),
            );
        }
    }

    canvas.stroke_arc(
        cx,
        cy + 12.0 * scale,
        r,
        std::f32::consts::PI,
        std::f32::consts::TAU,
        10.0 * scale,
        ShellColor::rgb(42, 49, 64),
    );
    canvas.stroke_arc(
        cx,
        cy + 12.0 * scale,
        r + 5.0 * scale,
        std::f32::consts::PI,
        std::f32::consts::TAU,
        1.2 * scale,
        ShellColor::rgba(255, 255, 255, 42),
    );

    let cup_w = 30.0 * scale;
    let cup_h = 56.0 * scale;
    let left_cup = ShellRect::new(cx - r - cup_w * 0.48, cy + 4.0 * scale, cup_w, cup_h);
    let right_cup = ShellRect::new(cx + r - cup_w * 0.52, cy + 4.0 * scale, cup_w, cup_h);

    for cup in [left_cup, right_cup] {
        canvas.fill_rounded_rect_gradient(
            cup,
            12.0 * scale,
            ShellColor::rgb(38, 44, 58),
            ShellColor::rgb(18, 22, 30),
        );
        canvas.stroke_rounded_rect(
            cup,
            12.0 * scale,
            1.4 * scale,
            ShellColor::rgba(255, 255, 255, 48),
        );
    }
    canvas.fill_circle(
        left_cup.x + cup_w * 0.5,
        left_cup.y + cup_h * 0.5,
        7.5 * scale,
        ShellColor::rgb(16, 19, 26),
    );
    canvas.fill_circle(
        right_cup.x + cup_w * 0.5,
        right_cup.y + cup_h * 0.5,
        7.5 * scale,
        ShellColor::rgb(16, 19, 26),
    );

    canvas.draw_line(
        left_cup.x + cup_w * 0.45,
        left_cup.bottom() - 8.0 * scale,
        cx - 14.0 * scale,
        left_cup.bottom() + 26.0 * scale,
        3.2 * scale,
        ShellColor::rgb(52, 60, 76),
    );
    let mic_color = if pct > 0 {
        emerald
    } else {
        ShellColor::rgb(110, 122, 144)
    };
    canvas.fill_circle(
        cx - 14.0 * scale,
        left_cup.bottom() + 26.0 * scale,
        5.2 * scale,
        ShellColor::rgb(38, 44, 58),
    );
    canvas.fill_circle(
        cx - 14.0 * scale,
        left_cup.bottom() + 26.0 * scale,
        2.8 * scale,
        mic_color,
    );
}
