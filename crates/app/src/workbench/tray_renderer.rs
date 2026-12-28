//! Nocturne compact System Tray popover renderer (`356 px` wide).

use domain::DeviceKind;
use win32_shell::{HostMetrics, RenderedFrame, ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::WorkbenchController;
use crate::workbench::layout::{HitRegion, HitTarget};
use crate::workbench::widgets::{
    battery_badge_colors, connection_word, draw_badge_pill, draw_nocturne_brand_mark,
    draw_primary_cta, draw_secondary_pill, draw_toggle, measure_pill_width,
};

/// Computes the exact logical tray popover height for the current device list.
#[must_use]
pub fn desired_tray_height(ctrl: &WorkbenchController) -> u32 {
    let view = ctrl.tray_popover_view(None);
    let mut h = 62.0_f32;
    for row in &view.rows {
        h += match row.kind {
            DeviceKind::Mouse => 104.0,
            DeviceKind::Keyboard => 70.0,
            DeviceKind::Headset => 66.0,
        };
        h += 8.0;
    }
    if view.rows.is_empty() {
        h += 54.0;
    }
    h += 60.0;
    h.ceil() as u32
}

/// Renders the Nocturne dark System Tray flyout (`356 px` logical width).
pub fn render_tray_popover(
    ctrl: &WorkbenchController,
    width: u32,
    height: u32,
    metrics: HostMetrics,
) -> (RenderedFrame, Vec<HitRegion>) {
    let scale = metrics.dpi_scale.clamp(1.0, 2.5);
    let theme = &ctrl.theme;
    let w = width as f32;
    let h = height as f32;
    let mut canvas = Canvas::new(width, height, ShellColor::rgb(20, 26, 39));
    let mut hits = Vec::new();
    let view = ctrl.tray_popover_view(metrics.memory_mb);

    let outer = ShellRect::new(0.0, 0.0, w, h);
    let radius = f32::from(theme.radius.card) * scale;
    canvas.fill_rounded_rect(outer, radius, ShellColor::rgb(20, 26, 39));
    canvas.stroke_rounded_rect(
        outer,
        radius,
        (1.2 * scale).max(1.0),
        ShellColor::rgba(255, 255, 255, 41),
    );

    let pad = 14.0 * scale;

    let mark_s = 24.0 * scale;
    draw_nocturne_brand_mark(
        &mut canvas,
        ShellRect::new(pad, 14.0 * scale, mark_s, mark_s),
        scale,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            pad + mark_s + 10.0 * scale,
            14.0 * scale,
            140.0 * scale,
            mark_s,
        ),
        view.title,
        15.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let status_w =
        measure_pill_width(&view.status_label, 12.0 * scale, 11.0 * scale, false).max(66.0 * scale);
    let (sbg, sborder, sink) = if view.has_read_only_device {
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
    };
    draw_badge_pill(
        &mut canvas,
        ShellRect::new(w - pad - status_w, 14.0 * scale, status_w, 24.0 * scale),
        &view.status_label,
        scale,
        12.0 * scale,
        false,
        sbg,
        sborder,
        sink,
        None,
    );

    let mut y = 50.0 * scale;
    for row in &view.rows {
        let card_h = match row.kind {
            DeviceKind::Mouse => 98.0 * scale,
            DeviceKind::Keyboard => 64.0 * scale,
            DeviceKind::Headset => 60.0 * scale,
        };
        let card = ShellRect::new(pad, y, w - pad * 2.0, card_h);
        canvas.fill_rounded_rect(card, 12.0 * scale, ShellColor::rgb(26, 34, 50));
        canvas.stroke_rounded_rect(
            card,
            12.0 * scale,
            (1.0 * scale).max(0.8),
            to_shell_color(theme.colors.border_strong),
        );

        let rx = card.x + 12.0 * scale;
        let rw = card.w - 24.0 * scale;

        let right_lbl = match row.kind {
            DeviceKind::Headset => row
                .headset_eq_preset
                .clone()
                .or_else(|| row.battery_label.clone())
                .unwrap_or_else(|| connection_word(row.connection_mode).to_string()),
            _ => row
                .battery_label
                .clone()
                .unwrap_or_else(|| row.status_label.clone()),
        };
        let right_col = if row.is_read_only {
            to_shell_color(theme.colors.read_only)
        } else if let Some(pct) = row.battery_percentage {
            battery_badge_colors(pct, theme).2
        } else {
            to_shell_color(theme.colors.accent)
        };
        let right_w = measure_pill_width(&right_lbl, 12.0 * scale, 2.0 * scale, true);
        canvas.draw_text(
            ShellRect::new(
                rx,
                card.y + 8.0 * scale,
                (rw - right_w - 6.0 * scale).max(80.0 * scale),
                20.0 * scale,
            ),
            &row.short_name,
            13.0 * scale,
            800,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
            false,
        );
        canvas.draw_mono_numeric_text(
            ShellRect::new(
                card.right() - 12.0 * scale - right_w,
                card.y + 8.0 * scale,
                right_w,
                20.0 * scale,
            ),
            right_lbl,
            12.0 * scale,
            700,
            right_col,
            TextAlign::Right,
        );

        match row.kind {
            DeviceKind::Mouse => {
                let mut cx = rx;
                let cy = card.y + 34.0 * scale;
                for &(stage_idx, dpi_val) in row.dpi_stages.iter().take(4) {
                    let lbl = dpi_val.to_string();
                    let cw =
                        measure_pill_width(&lbl, 12.0 * scale, 8.0 * scale, true).max(40.0 * scale);
                    let chip = ShellRect::new(cx, cy, cw, 24.0 * scale);
                    let active = row.active_dpi_stage == Some(stage_idx);
                    canvas.fill_rounded_rect(
                        chip,
                        7.0 * scale,
                        if active {
                            to_shell_color(theme.colors.accent)
                        } else {
                            ShellColor::rgba(255, 255, 255, 16)
                        },
                    );
                    canvas.draw_text_no_ellipsis(
                        chip,
                        lbl,
                        12.0 * scale,
                        700,
                        true,
                        if active {
                            to_shell_color(theme.colors.accent_ink)
                        } else {
                            to_shell_color(theme.colors.text_primary)
                        },
                        TextAlign::Center,
                    );
                    hits.push(HitRegion::new(
                        chip,
                        HitTarget::TraySelectDpi {
                            device_id: row.device_id.clone(),
                            stage_index: stage_idx,
                        },
                        row.controls_enabled,
                    ));
                    cx += cw + 6.0 * scale;
                }

                let mut sx = rx;
                let sy = card.y + 64.0 * scale;
                for (slot_idx, slot_lbl) in row.slot_labels.iter().take(3) {
                    let compact_lbl = format!("P{}", slot_idx + 1);
                    let sw = measure_pill_width(&compact_lbl, 12.0 * scale, 10.0 * scale, false)
                        .max(38.0 * scale);
                    let chip = ShellRect::new(sx, sy, sw, 24.0 * scale);
                    let active = row.active_slot == Some(*slot_idx);
                    canvas.fill_rounded_rect(
                        chip,
                        7.0 * scale,
                        if active {
                            to_shell_color(theme.colors.accent_bg)
                        } else {
                            ShellColor::rgba(255, 255, 255, 12)
                        },
                    );
                    canvas.stroke_rounded_rect(
                        chip,
                        7.0 * scale,
                        (1.0 * scale).max(0.8),
                        if active {
                            to_shell_color(theme.colors.accent_border)
                        } else {
                            to_shell_color(theme.colors.border)
                        },
                    );
                    canvas.draw_text_no_ellipsis(
                        chip,
                        if slot_lbl.starts_with("Slot") {
                            &compact_lbl
                        } else {
                            slot_lbl.as_str()
                        },
                        12.0 * scale,
                        700,
                        false,
                        if active {
                            to_shell_color(theme.colors.accent)
                        } else {
                            to_shell_color(theme.colors.text_secondary)
                        },
                        TextAlign::Center,
                    );
                    hits.push(HitRegion::new(
                        chip,
                        HitTarget::TraySelectSlot {
                            device_id: row.device_id.clone(),
                            slot: *slot_idx,
                        },
                        row.controls_enabled,
                    ));
                    sx += sw + 6.0 * scale;
                }
            }
            DeviceKind::Keyboard => {
                let lights_lbl = row.lights_label.as_deref().unwrap_or("Lights Off");
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(rx, card.y + 32.0 * scale, rw - 54.0 * scale, 22.0 * scale),
                    lights_lbl,
                    12.0 * scale,
                    600,
                    false,
                    to_shell_color(theme.colors.text_secondary),
                    TextAlign::Left,
                );
                if let Some(rgb_on) = row.rgb_enabled {
                    draw_toggle(
                        &mut canvas,
                        card.right() - 12.0 * scale - 42.0 * scale,
                        card.y + 43.0 * scale,
                        scale,
                        theme,
                        rgb_on,
                        row.controls_enabled,
                        true,
                        Some(HitTarget::TrayToggleRgb {
                            device_id: row.device_id.clone(),
                        }),
                        &mut hits,
                    );
                }
            }
            DeviceKind::Headset => {
                let conn = connection_word(row.connection_mode);
                let sub = match row.sidetone_percent {
                    Some(st) => format!("{conn} · Sidetone {st}%"),
                    None => conn.to_string(),
                };
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(rx, card.y + 32.0 * scale, rw, 20.0 * scale),
                    sub,
                    12.0 * scale,
                    500,
                    false,
                    to_shell_color(theme.colors.text_secondary),
                    TextAlign::Left,
                );
            }
        }

        y += card_h + 8.0 * scale;
    }

    if view.rows.is_empty() {
        canvas.draw_text_no_ellipsis(
            ShellRect::new(pad, y + 8.0 * scale, w - pad * 2.0, 28.0 * scale),
            "No Logitech G gear detected",
            12.5 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Center,
        );
    }

    let foot_h = 56.0 * scale;
    let foot_y = h - foot_h;
    canvas.fill_rounded_rect(
        ShellRect::new(0.0, foot_y, w, foot_h),
        radius,
        ShellColor::rgb(14, 19, 31),
    );
    canvas.fill_rect(
        ShellRect::new(0.0, foot_y, w, 12.0 * scale),
        ShellColor::rgb(14, 19, 31),
    );
    canvas.draw_hline(0.0, foot_y, w, to_shell_color(theme.colors.border));

    let btn_y = foot_y + (foot_h - 34.0 * scale) * 0.5;
    let open_w =
        measure_pill_width(view.open_label, 12.5 * scale, 16.0 * scale, false).max(132.0 * scale);
    let quit_w =
        measure_pill_width(view.quit_label, 12.5 * scale, 14.0 * scale, false).max(58.0 * scale);
    let imp_w =
        measure_pill_width(view.import_label, 12.5 * scale, 14.0 * scale, false).max(68.0 * scale);

    draw_primary_cta(
        &mut canvas,
        ShellRect::new(pad, btn_y, open_w, 34.0 * scale),
        view.open_label,
        scale,
        theme,
        true,
        false,
        None,
        Some(HitTarget::TrayOpenMain),
        &mut hits,
    );
    draw_secondary_pill(
        &mut canvas,
        ShellRect::new(w - pad - quit_w, btn_y, quit_w, 34.0 * scale),
        view.quit_label,
        scale,
        theme,
        false,
        true,
        Some(HitTarget::TrayQuit),
        &mut hits,
    );
    draw_secondary_pill(
        &mut canvas,
        ShellRect::new(
            w - pad - quit_w - 8.0 * scale - imp_w,
            btn_y,
            imp_w,
            34.0 * scale,
        ),
        view.import_label,
        scale,
        theme,
        false,
        true,
        Some(HitTarget::TrayOpenImport),
        &mut hits,
    );

    (
        RenderedFrame {
            framebuffer: canvas.fb,
            texts: canvas.texts,
            title: view.title.to_string(),
        },
        hits,
    )
}
