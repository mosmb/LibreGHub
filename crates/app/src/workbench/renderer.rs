//! Pure-Rust Workbench window, import modal, and System Tray popover renderer.

use core_designsystem::{ColorPalette, DesignTheme};
use domain::{
    AutoPowerOffTimeout, DeviceKind, DpiStage, HeadsetEqPreset, LiftOffDistance, LightingEffect,
    MacroStep, PerKeyPreset, PollingRate, UpdateStatus,
};
use ui::{BannerSeverity, CommitBarState, ImportModalPhase, ImportModalState, SafetyBanner};
use win32_shell::{HostMetrics, RenderedFrame, ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{rgb_to_shell, to_shell_color, Canvas};
use crate::workbench::controller::{format_button_action, ManagedDevice, WorkbenchController};
use crate::workbench::layout::{
    measure_native_text_width, ButtonActionPreset, HitRegion, HitTarget, ScrollBounds,
    DPI_SLIDER_MAX, IMPORT_MODAL_MAX_WIDTH, MAX_CONTROLS_CONTENT_WIDTH, RAIL_WIDTH,
    STACK_BREAKPOINT_WIDTH, STACK_DPI_SCALE, TITLEBAR_HEIGHT, TKL_KEYS,
};
use crate::workbench::schematics::{
    draw_headset_schematic, draw_keyboard_schematic, draw_mouse_schematic, stage_color,
};

/// Renders the primary Workbench desktop window (plus optional Import modal overlay).
#[must_use]
pub fn render_main_window(
    controller: &WorkbenchController,
    width: u32,
    height: u32,
    metrics: HostMetrics,
) -> (RenderedFrame, Vec<HitRegion>) {
    let theme = &controller.theme;
    let scale = metrics.dpi_scale.clamp(0.75, 2.5);
    let lw = width as f32 / scale;
    let stacked = lw < STACK_BREAKPOINT_WIDTH || scale >= STACK_DPI_SCALE;

    let mut canvas = Canvas::new(width, height, to_shell_color(theme.colors.background));
    let mut hits = Vec::with_capacity(64);
    let any_read_only = controller.has_any_read_only();

    let titlebar_h = TITLEBAR_HEIGHT * scale;
    let titlebar = ShellRect::new(0.0, 0.0, width as f32, titlebar_h);
    draw_titlebar(
        &mut canvas,
        titlebar,
        scale,
        theme,
        any_read_only,
        controller.draw_caption_buttons,
        stacked,
        &mut hits,
    );

    let mut body_top = titlebar_h;

    if let Some(banner) = controller
        .active_device()
        .and_then(|d| d.panel.safety_banner.as_ref())
    {
        let bh = draw_safety_banner(
            &mut canvas,
            0.0,
            body_top,
            width as f32,
            scale,
            theme,
            banner,
        );
        body_top += bh;
    }

    let body_h = (height as f32 - body_top).max(1.0);

    let mut scroll_bounds = ScrollBounds::default();
    let main_rect = if stacked {
        let rail_h = draw_stacked_rail(
            &mut canvas,
            ShellRect::new(0.0, body_top, width as f32, 78.0 * scale),
            scale,
            theme,
            controller,
            &mut hits,
        );
        ShellRect::new(
            0.0,
            body_top + rail_h,
            width as f32,
            (body_h - rail_h).max(1.0),
        )
    } else {
        let rail_w = (RAIL_WIDTH * scale).min(width as f32 * 0.30);
        let rail_rect = ShellRect::new(0.0, body_top, rail_w, body_h);
        let rail_max_scroll = draw_left_rail(
            &mut canvas,
            rail_rect,
            scale,
            theme,
            controller,
            metrics.memory_mb,
            &mut hits,
        );
        scroll_bounds.rail_rect = rail_rect;
        scroll_bounds.rail_max_scroll = rail_max_scroll;
        ShellRect::new(rail_w, body_top, (width as f32 - rail_w).max(1.0), body_h)
    };

    if let Some(device) = controller.active_device() {
        let (controls_rect, controls_max_scroll) = draw_device_workspace(
            &mut canvas,
            main_rect,
            scale,
            stacked,
            theme,
            device,
            controller,
            metrics.reduced_motion,
            &mut hits,
        );
        scroll_bounds.controls_rect = controls_rect;
        scroll_bounds.controls_max_scroll = controls_max_scroll;
    } else {
        draw_empty_workspace(&mut canvas, main_rect, scale, theme, &mut hits);
    }
    controller.set_scroll_bounds(scroll_bounds);

    if let Some(modal) = &controller.import_modal {
        hits.clear();
        canvas.texts.clear();
        draw_import_modal(
            &mut canvas,
            width as f32,
            height as f32,
            scale,
            theme,
            modal,
            &mut hits,
        );
    }

    if controller.draw_caption_buttons {
        canvas.stroke_rounded_rect(
            ShellRect::new(0.5, 0.5, width as f32 - 1.0, height as f32 - 1.0),
            0.0,
            1.0,
            ShellColor::rgba(255, 255, 255, 28),
        );
    }

    (
        RenderedFrame {
            framebuffer: canvas.fb,
            texts: canvas.texts,
            title: "LibreGHub".to_string(),
        },
        hits,
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_titlebar(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    any_read_only: bool,
    draw_caption_buttons: bool,
    stacked: bool,
    hits: &mut Vec<HitRegion>,
) {
    canvas.fill_rect(rect, to_shell_color(theme.colors.rail));
    canvas.draw_hline(
        rect.x,
        rect.bottom() - 1.0,
        rect.w,
        to_shell_color(theme.colors.border),
    );

    let pad_l = 14.0 * scale;
    let mark_sz = 18.0 * scale;
    let mark_rect = ShellRect::new(
        rect.x + pad_l,
        rect.y + (rect.h - mark_sz) * 0.5,
        mark_sz,
        mark_sz,
    );
    canvas.draw_app_mark(mark_rect, scale);

    let title_x = mark_rect.right() + 8.0 * scale;
    let title_font = 14.0 * scale;
    let title_w = measure_native_text_width("LibreGHub", title_font, false) + 4.0 * scale;
    canvas.draw_text(
        ShellRect::new(title_x, rect.y, title_w, rect.h),
        "LibreGHub",
        title_font,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );

    let pill_text = if any_read_only {
        if stacked {
            "Read-only"
        } else {
            "Read-only · HID++ unverified"
        }
    } else if stacked {
        "HID++ 2.0"
    } else {
        "HID++ 2.0 verified"
    };
    let (pill_bg, pill_border, pill_fg) = if any_read_only {
        (
            to_shell_color(theme.colors.warning_bg),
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
    let pill_font = 12.0 * scale;
    let pill_text_w = measure_native_text_width(pill_text, pill_font, false) + 8.0 * scale;
    let pill_w = pill_text_w + 26.0 * scale;
    let pill_h = 26.0 * scale;
    let pill_rect = ShellRect::new(
        title_x + title_w + 8.0 * scale,
        rect.y + (rect.h - pill_h) * 0.5,
        pill_w,
        pill_h,
    );
    canvas.fill_rounded_rect(pill_rect, 6.0 * scale, pill_bg);
    canvas.stroke_rounded_rect(pill_rect, 6.0 * scale, 1.0, pill_border);
    canvas.fill_circle(
        pill_rect.x + 11.0 * scale,
        pill_rect.y + pill_h * 0.5,
        3.2 * scale,
        pill_fg,
    );
    canvas.draw_text(
        ShellRect::new(pill_rect.x + 19.0 * scale, pill_rect.y, pill_text_w, pill_h),
        pill_text,
        pill_font,
        600,
        false,
        pill_fg,
        TextAlign::Left,
        false,
    );

    let mut right_edge = rect.right() - 10.0 * scale;
    if draw_caption_buttons {
        let cap_w = 28.0 * scale;
        let cap_h = 24.0 * scale;
        let cap_y = rect.y + (rect.h - cap_h) * 0.5;
        for glyph in ["×", "□", "—"] {
            let cap_rect = ShellRect::new(right_edge - cap_w, cap_y, cap_w, cap_h);
            canvas.draw_text(
                cap_rect,
                glyph,
                12.0 * scale,
                400,
                false,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Center,
                false,
            );
            right_edge -= cap_w + 2.0 * scale;
        }
        right_edge -= 6.0 * scale;
    }

    let btn_h = 28.0 * scale;
    let btn_y = rect.y + (rect.h - btn_h) * 0.5;
    let btn_font = 13.0 * scale;

    let tray_w =
        (measure_native_text_width("Tray", btn_font, false) + 24.0 * scale).max(58.0 * scale);
    let tray_rect = ShellRect::new(right_edge - tray_w, btn_y, tray_w, btn_h);
    draw_ghost_button(canvas, tray_rect, "Tray", btn_font, scale, theme, true);
    hits.push(HitRegion::new(tray_rect, HitTarget::MinimizeToTray, true));
    right_edge = tray_rect.x - 8.0 * scale;

    let import_label = if stacked { "Import" } else { "Import G HUB" };
    let import_w = measure_native_text_width(import_label, btn_font, false) + 24.0 * scale;
    let import_rect = ShellRect::new(right_edge - import_w, btn_y, import_w, btn_h);
    draw_ghost_button(
        canvas,
        import_rect,
        import_label,
        btn_font,
        scale,
        theme,
        true,
    );
    hits.push(HitRegion::new(
        import_rect,
        HitTarget::OpenImportModal,
        true,
    ));
}

fn draw_safety_banner(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    banner: &SafetyBanner,
) -> f32 {
    let (bg, border, ink, dot) = match banner.severity {
        BannerSeverity::Warning => (
            to_shell_color(theme.colors.warning_bg),
            to_shell_color(theme.colors.warning_border),
            to_shell_color(theme.colors.warning_ink),
            to_shell_color(theme.colors.warning),
        ),
        BannerSeverity::Error => (
            to_shell_color(theme.colors.danger_bg),
            to_shell_color(theme.colors.danger_border),
            to_shell_color(theme.colors.text_primary),
            to_shell_color(theme.colors.danger),
        ),
        BannerSeverity::Info => (
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border),
            to_shell_color(theme.colors.text_primary),
            to_shell_color(theme.colors.accent),
        ),
    };
    let h = 36.0 * scale;
    let rect = ShellRect::new(x, y, w, h);
    canvas.fill_rect(rect, to_shell_color(theme.colors.rail));
    canvas.fill_rect(rect, bg);
    canvas.draw_hline(x, rect.bottom() - 1.0, w, border);
    canvas.fill_circle(x + 18.0 * scale, y + h * 0.5, 4.0 * scale, dot);
    let msg = format!("{}: {}", banner.title, banner.detail);
    canvas.draw_text(
        ShellRect::new(x + 30.0 * scale, y, w - 44.0 * scale, h),
        msg,
        12.0 * scale,
        600,
        false,
        ink,
        TextAlign::Left,
        false,
    );
    h
}

fn draw_left_rail(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    controller: &WorkbenchController,
    memory_mb: Option<f32>,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    canvas.fill_rect(rect, to_shell_color(theme.colors.rail));
    canvas.draw_vline(
        rect.right() - 1.0,
        rect.y,
        rect.h,
        to_shell_color(theme.colors.border),
    );

    let pad = 12.0 * scale;
    let inner_w = (rect.w - pad * 2.0).max(40.0);

    canvas.draw_text(
        ShellRect::new(rect.x + pad, rect.y + pad, inner_w, 20.0 * scale),
        format!("Connected ({})", controller.devices.len()),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );

    let line_count = if memory_mb.is_some() { 3.0 } else { 2.0 };
    let footer_h = (line_count * 18.0 + 20.0) * scale;
    let footer_y = (rect.bottom() - footer_h).max(rect.y + pad + 44.0 * scale);
    let list_top = rect.y + pad + 26.0 * scale;
    let list_bottom = (footer_y - 8.0 * scale).max(list_top);
    let list_rect = ShellRect::new(rect.x, list_top, rect.w - 1.0, list_bottom - list_top);

    let mut total_content_h = 0.0f32;
    for (idx, dev) in controller.devices.iter().enumerate() {
        let tile_h = if dev.summary.battery_percentage.is_some() {
            72.0 * scale
        } else {
            60.0 * scale
        };
        total_content_h += tile_h;
        if idx + 1 < controller.devices.len() {
            total_content_h += 8.0 * scale;
        }
    }
    let max_scroll = ((total_content_h - list_rect.h).max(0.0)) / scale;
    let scroll_px = controller.rail_scroll_y.clamp(0.0, max_scroll) * scale;
    let needs_scrollbar = total_content_h > list_rect.h + 1.0;
    let tile_w = if needs_scrollbar {
        (inner_w - 8.0 * scale).max(40.0)
    } else {
        inner_w
    };

    canvas.push_clip(list_rect);
    let rail_hit_start = hits.len();
    let mut cy = list_rect.y - scroll_px;
    if controller.devices.is_empty() {
        canvas.draw_text(
            ShellRect::new(rect.x + pad, cy, inner_w, 48.0 * scale),
            "No Logitech G HID++ devices detected",
            12.0 * scale,
            400,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Left,
            true,
        );
    } else {
        for dev in &controller.devices {
            let selected =
                controller.selected_device_id.as_deref() == Some(dev.summary.id.as_str());
            let has_battery = dev.summary.battery_percentage.is_some();
            let tile_h = if has_battery {
                72.0 * scale
            } else {
                60.0 * scale
            };
            let tile = ShellRect::new(rect.x + pad, cy, tile_w, tile_h);

            if selected {
                canvas.fill_rounded_rect(tile, 9.0 * scale, to_shell_color(theme.colors.surface));
                canvas.stroke_rounded_rect(
                    tile,
                    9.0 * scale,
                    1.0,
                    to_shell_color(theme.colors.accent_border),
                );
            } else {
                canvas.fill_rounded_rect(tile, 9.0 * scale, ShellColor::rgba(255, 255, 255, 6));
            }

            let short_name = dev
                .summary
                .name
                .strip_prefix("Logitech ")
                .unwrap_or(&dev.summary.name);
            canvas.draw_text(
                ShellRect::new(
                    tile.x + 10.0 * scale,
                    tile.y + 8.0 * scale,
                    tile.w - 20.0 * scale,
                    20.0 * scale,
                ),
                short_name,
                13.0 * scale,
                600,
                false,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Left,
                false,
            );

            let meta_y = tile.y + 30.0 * scale;
            let metric_w =
                measure_native_text_width(&dev.summary.metric_label, 12.0 * scale, false)
                    .min(tile.w * 0.58)
                    .max(36.0 * scale);
            let mode_w = (tile.w - 20.0 * scale - metric_w - 6.0 * scale).max(32.0 * scale);
            canvas.draw_text(
                ShellRect::new(tile.x + 10.0 * scale, meta_y, mode_w, 18.0 * scale),
                dev.summary.connection_mode.to_string(),
                12.0 * scale,
                500,
                false,
                to_shell_color(theme.colors.text_tertiary),
                TextAlign::Left,
                false,
            );
            canvas.draw_numeric_text(
                ShellRect::new(
                    tile.right() - 10.0 * scale - metric_w,
                    meta_y,
                    metric_w,
                    18.0 * scale,
                ),
                dev.summary.metric_label.clone(),
                12.0 * scale,
                600,
                to_shell_color(dev.summary.status_color),
                TextAlign::Right,
            );

            if let Some(pct) = dev.summary.battery_percentage {
                let track = ShellRect::new(
                    tile.x + 10.0 * scale,
                    tile.y + 56.0 * scale,
                    tile.w - 20.0 * scale,
                    3.5 * scale,
                );
                canvas.fill_rounded_rect(track, 2.0 * scale, ShellColor::rgba(255, 255, 255, 20));
                let fill_w = (track.w * (f32::from(pct) / 100.0)).max(2.0);
                let fill_col =
                    to_shell_color(dev.summary.battery_color.unwrap_or(theme.colors.success));
                canvas.fill_rounded_rect(
                    ShellRect::new(track.x, track.y, fill_w, track.h),
                    2.0 * scale,
                    fill_col,
                );
            }

            hits.push(HitRegion::new(
                tile,
                HitTarget::SelectDevice(dev.summary.id.clone()),
                true,
            ));
            cy += tile_h + 8.0 * scale;
        }
    }
    canvas.pop_clip();

    let mut clipped_hits = Vec::with_capacity(hits.len().saturating_sub(rail_hit_start));
    for mut region in hits.drain(rail_hit_start..) {
        if let Some(clipped) = intersect_rect(region.rect, list_rect) {
            region.rect = clipped;
            clipped_hits.push(region);
        }
    }
    hits.extend(clipped_hits);

    if needs_scrollbar {
        draw_scrollbar_thumb(
            canvas,
            ShellRect::new(
                rect.right() - 7.0 * scale,
                list_rect.y,
                4.0 * scale,
                list_rect.h,
            ),
            scroll_px,
            list_rect.h,
            total_content_h,
            scale,
            theme,
        );
    }

    canvas.fill_rect(
        ShellRect::new(rect.x, footer_y, rect.w - 1.0, rect.bottom() - footer_y),
        to_shell_color(theme.colors.rail),
    );
    canvas.draw_hline(
        rect.x + pad,
        footer_y,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let mut fy = footer_y + 10.0 * scale;
    canvas.draw_text(
        ShellRect::new(rect.x + pad, fy, inner_w, 17.0 * scale),
        "Local-only · No account",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    fy += 18.0 * scale;
    canvas.draw_text(
        ShellRect::new(rect.x + pad, fy, inner_w, 17.0 * scale),
        "No firmware flashing",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    if let Some(mb) = memory_mb.filter(|v| v.is_finite() && *v >= 0.0) {
        fy += 18.0 * scale;
        canvas.draw_numeric_text(
            ShellRect::new(rect.x + pad, fy, inner_w, 17.0 * scale),
            format!("Memory: {mb:.1} MB"),
            12.0 * scale,
            500,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
    }

    max_scroll
}

fn draw_stacked_rail(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    controller: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    canvas.fill_rect(rect, to_shell_color(theme.colors.rail));
    canvas.draw_hline(
        rect.x,
        rect.bottom() - 1.0,
        rect.w,
        to_shell_color(theme.colors.border),
    );
    let pad = 10.0 * scale;
    canvas.draw_text(
        ShellRect::new(
            rect.x + pad,
            rect.y + 5.0 * scale,
            rect.w - pad * 2.0,
            18.0 * scale,
        ),
        format!("Connected ({})", controller.devices.len()),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    let count = controller.devices.len().max(1) as f32;
    let gap = 6.0 * scale;
    let tile_w = ((rect.w - pad * 2.0 - gap * (count - 1.0)) / count).max(60.0);
    let tile_y = rect.y + 26.0 * scale;
    let tile_h = rect.h - 34.0 * scale;

    for (i, dev) in controller.devices.iter().enumerate() {
        let selected = controller.selected_device_id.as_deref() == Some(dev.summary.id.as_str());
        let tile = ShellRect::new(
            rect.x + pad + i as f32 * (tile_w + gap),
            tile_y,
            tile_w,
            tile_h,
        );
        canvas.fill_rounded_rect(
            tile,
            7.0 * scale,
            if selected {
                to_shell_color(theme.colors.surface)
            } else {
                ShellColor::rgba(255, 255, 255, 8)
            },
        );
        canvas.stroke_rounded_rect(
            tile,
            7.0 * scale,
            1.0,
            if selected {
                to_shell_color(theme.colors.accent_border)
            } else {
                to_shell_color(theme.colors.border)
            },
        );
        let short = match dev.summary.kind {
            DeviceKind::Mouse => "G PRO X Mouse",
            DeviceKind::Keyboard => "G915 X TKL",
            DeviceKind::Headset => "G PRO X Headset",
        };
        canvas.draw_text(
            ShellRect::new(
                tile.x + 6.0 * scale,
                tile.y + 3.0 * scale,
                tile.w - 12.0 * scale,
                18.0 * scale,
            ),
            short,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
            false,
        );
        canvas.draw_numeric_text(
            ShellRect::new(
                tile.x + 6.0 * scale,
                tile.y + 22.0 * scale,
                tile.w - 12.0 * scale,
                18.0 * scale,
            ),
            dev.summary.metric_label.clone(),
            12.0 * scale,
            600,
            to_shell_color(dev.summary.status_color),
            TextAlign::Left,
        );
        hits.push(HitRegion::new(
            tile,
            HitTarget::SelectDevice(dev.summary.id.clone()),
            true,
        ));
    }
    rect.h
}

#[allow(clippy::too_many_arguments)]
fn draw_device_workspace(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    stacked: bool,
    theme: &DesignTheme,
    device: &ManagedDevice,
    controller: &WorkbenchController,
    reduced_motion: bool,
    hits: &mut Vec<HitRegion>,
) -> (ShellRect, f32) {
    let header_h = if stacked { 46.0 * scale } else { 54.0 * scale };
    let header = ShellRect::new(rect.x, rect.y, rect.w, header_h);
    canvas.draw_hline(
        header.x,
        header.bottom() - 1.0,
        header.w,
        to_shell_color(theme.colors.border),
    );
    let (id_bg, id_border, id_fg, id_text) = if device.panel.is_read_only {
        (
            to_shell_color(theme.colors.warning_bg),
            to_shell_color(theme.colors.warning_border),
            to_shell_color(theme.colors.warning),
            "Read-only".to_string(),
        )
    } else {
        (
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border),
            to_shell_color(theme.colors.accent),
            device.identity_pill.clone(),
        )
    };
    let id_font = 12.0 * scale;
    let id_w = measure_native_text_width(&id_text, id_font, true) + 22.0 * scale;
    let id_h = 26.0 * scale;
    let id_rect = ShellRect::new(
        header.right() - id_w - 18.0 * scale,
        header.y + (header.h - id_h) * 0.5,
        id_w,
        id_h,
    );
    let title_w = (id_rect.x - header.x - 30.0 * scale).max(120.0 * scale);
    canvas.draw_text(
        ShellRect::new(header.x + 18.0 * scale, header.y, title_w, header.h),
        device.summary.name.clone(),
        if stacked { 14.5 * scale } else { 18.0 * scale },
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.fill_rounded_rect(id_rect, 6.0 * scale, id_bg);
    canvas.stroke_rounded_rect(id_rect, 6.0 * scale, 1.0, id_border);
    canvas.draw_text(
        id_rect,
        id_text,
        id_font,
        600,
        true,
        id_fg,
        TextAlign::Center,
        false,
    );

    let commit_h = 48.0 * scale;
    let commit_rect = ShellRect::new(rect.x, rect.bottom() - commit_h, rect.w, commit_h);
    let split_rect = ShellRect::new(
        rect.x,
        header.bottom(),
        rect.w,
        (rect.h - header_h - commit_h).max(1.0),
    );

    let (visual_rect, controls_rect) = if stacked {
        let vh = (split_rect.h * 0.40).clamp(185.0 * scale, 240.0 * scale);
        (
            ShellRect::new(split_rect.x, split_rect.y, split_rect.w, vh),
            ShellRect::new(
                split_rect.x,
                split_rect.y + vh,
                split_rect.w,
                (split_rect.h - vh).max(1.0),
            ),
        )
    } else {
        let vw = (split_rect.w * 0.42).clamp(290.0 * scale, 400.0 * scale);
        (
            ShellRect::new(split_rect.x, split_rect.y, vw, split_rect.h),
            ShellRect::new(
                split_rect.x + vw,
                split_rect.y,
                (split_rect.w - vw).max(1.0),
                split_rect.h,
            ),
        )
    };

    canvas.fill_rect(visual_rect, to_shell_color(theme.colors.canvas));
    canvas.draw_grid(
        visual_rect,
        24.0 * scale,
        ShellColor::rgba(255, 255, 255, 6),
    );
    canvas.fill_radial_glow(
        visual_rect.x + visual_rect.w * 0.5,
        visual_rect.y + visual_rect.h * 0.48,
        visual_rect.w.min(visual_rect.h) * 0.55,
        ShellColor::rgba(56, 189, 248, 16),
    );
    if stacked {
        canvas.draw_hline(
            visual_rect.x,
            visual_rect.bottom() - 1.0,
            visual_rect.w,
            to_shell_color(theme.colors.border),
        );
    } else {
        canvas.draw_vline(
            visual_rect.right() - 1.0,
            visual_rect.y,
            visual_rect.h,
            to_shell_color(theme.colors.border),
        );
    }

    let vp = 14.0 * scale;
    let guard_h = if stacked { 26.0 * scale } else { 32.0 * scale };
    let schematic_box = ShellRect::new(
        visual_rect.x + vp,
        visual_rect.y + vp,
        (visual_rect.w - vp * 2.0).max(60.0),
        (visual_rect.h - vp * 2.0 - guard_h - 8.0 * scale).max(90.0),
    );
    canvas.fill_rounded_rect(
        schematic_box,
        10.0 * scale,
        ShellColor::rgba(8, 10, 14, 150),
    );
    canvas.stroke_rounded_rect(
        schematic_box,
        10.0 * scale,
        1.0,
        to_shell_color(theme.colors.border),
    );

    match device.summary.kind {
        DeviceKind::Mouse => {
            draw_mouse_schematic(
                canvas,
                schematic_box,
                scale,
                theme,
                device.panel.dpi.as_ref(),
                controller.selected_mouse_zone,
                hits,
            );
        }
        DeviceKind::Keyboard => {
            let preset = if device.panel.supports_per_key_rgb {
                device.panel.per_key_preset
            } else {
                PerKeyPreset::Off
            };
            draw_keyboard_schematic(
                canvas,
                schematic_box,
                scale,
                theme,
                &device.panel.lighting,
                &device.panel.button_mappings,
                controller.selected_key_index,
                preset,
                &device.panel.per_key_painted,
                device.panel.per_key_paint_mode,
                controller.animation_phase,
                reduced_motion,
                hits,
            );
        }
        DeviceKind::Headset => {
            draw_headset_schematic(
                canvas,
                schematic_box,
                scale,
                theme,
                &device.summary.connection_mode.to_string(),
                device.panel.sidetone,
                controller.animation_phase,
                reduced_motion,
            );
        }
    }

    let guard_rect = ShellRect::new(
        visual_rect.x + vp,
        schematic_box.bottom() + 8.0 * scale,
        schematic_box.w,
        guard_h,
    );
    canvas.fill_rounded_rect(
        guard_rect,
        7.0 * scale,
        to_shell_color(theme.colors.surface),
    );
    canvas.stroke_rounded_rect(
        guard_rect,
        7.0 * scale,
        1.0,
        to_shell_color(theme.colors.border),
    );
    let guard_color = if device.panel.is_read_only {
        to_shell_color(theme.colors.warning)
    } else {
        to_shell_color(theme.colors.success)
    };
    let guard_lbl_w =
        measure_native_text_width("Protocol guard", 12.0 * scale, false) + 6.0 * scale;
    canvas.draw_text(
        ShellRect::new(
            guard_rect.x + 10.0 * scale,
            guard_rect.y,
            guard_lbl_w,
            guard_rect.h,
        ),
        "Protocol guard",
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            guard_rect.x + 16.0 * scale + guard_lbl_w,
            guard_rect.y,
            (guard_rect.w - guard_lbl_w - 26.0 * scale).max(20.0),
            guard_rect.h,
        ),
        device.protocol_guard_label.clone(),
        12.0 * scale,
        600,
        false,
        guard_color,
        TextAlign::Right,
        false,
    );

    canvas.push_clip(controls_rect);
    let controls_hit_start = hits.len();
    let cp = 16.0 * scale;
    let cw = (controls_rect.w - cp * 2.0)
        .min(MAX_CONTROLS_CONTENT_WIDTH * scale)
        .max(80.0);
    let cx = controls_rect.x + (controls_rect.w - cw) * 0.5;
    let visible_h = (controls_rect.h - cp * 2.0).max(1.0);
    let content_h = controls_content_height(device, controller, scale);
    let controls_max_scroll = ((content_h - visible_h).max(0.0)) / scale;
    let clamped_scroll_y = controller.controls_scroll_y.clamp(0.0, controls_max_scroll);
    let cy_start = controls_rect.y + cp - clamped_scroll_y * scale;
    let mut cy = cy_start;
    let enabled = !device.panel.is_read_only;

    match device.summary.kind {
        DeviceKind::Mouse => {
            cy = draw_onboard_slots_card(
                canvas,
                cx,
                cy,
                cw,
                scale,
                theme,
                "Onboard Memory Slots",
                device,
                enabled,
                hits,
            );
            cy += 12.0 * scale;
            cy = draw_dpi_card(canvas, cx, cy, cw, scale, theme, device, enabled, hits);
            cy += 12.0 * scale;
            cy = draw_polling_card(canvas, cx, cy, cw, scale, theme, device, enabled, hits);
            cy += 12.0 * scale;
            cy = draw_button_mapping_card(
                canvas, cx, cy, cw, scale, theme, device, controller, enabled, hits,
            );
        }
        DeviceKind::Keyboard => {
            cy = draw_onboard_slots_card(
                canvas,
                cx,
                cy,
                cw,
                scale,
                theme,
                "Onboard Profiles",
                device,
                enabled,
                hits,
            );
            cy += 12.0 * scale;
            cy = draw_lightsync_card(canvas, cx, cy, cw, scale, theme, device, enabled, hits);
            cy += 12.0 * scale;
            if device.panel.supports_game_mode || device.panel.supports_fn_inversion {
                cy = draw_keyboard_controls_card(
                    canvas, cx, cy, cw, scale, theme, device, enabled, hits,
                );
                cy += 12.0 * scale;
            }
            cy = draw_key_remap_card(
                canvas, cx, cy, cw, scale, theme, device, controller, enabled, hits,
            );
        }
        DeviceKind::Headset => {
            if device.panel.supports_sidetone {
                cy = draw_sidetone_card(canvas, cx, cy, cw, scale, theme, device, enabled, hits);
                cy += 10.0 * scale;
            }
            if device.panel.supports_headset_eq && device.panel.headset_eq.is_some() {
                cy = draw_headset_eq_card(canvas, cx, cy, cw, scale, theme, device, enabled, hits);
                cy += 10.0 * scale;
            }
            if device.panel.supports_auto_power_off {
                cy = draw_auto_power_off_card(
                    canvas, cx, cy, cw, scale, theme, device, enabled, hits,
                );
                cy += 10.0 * scale;
            }
            if let Some(notice) = &device.panel.v2_notice {
                cy = draw_v2_notice_card(
                    canvas,
                    cx,
                    cy,
                    cw,
                    scale,
                    theme,
                    &notice.badge,
                    &notice.title,
                    &notice.body,
                );
            }
        }
    }
    cy += 12.0 * scale;
    let cy_end = draw_automation_card(canvas, cx, cy, cw, scale, theme, controller, hits);
    debug_assert!(
        ((cy_end - cy_start) - content_h).abs() < 0.5,
        "controls_content_height drifted: expected {content_h}, got {}",
        cy_end - cy_start
    );
    canvas.pop_clip();
    if content_h > visible_h + 1.0 {
        draw_scrollbar_thumb(
            canvas,
            ShellRect::new(
                controls_rect.right() - 7.0 * scale,
                controls_rect.y + 6.0 * scale,
                4.0 * scale,
                (controls_rect.h - 12.0 * scale).max(12.0),
            ),
            clamped_scroll_y * scale,
            visible_h,
            content_h,
            scale,
            theme,
        );
    }
    let mut clipped_hits = Vec::with_capacity(hits.len().saturating_sub(controls_hit_start));
    for mut region in hits.drain(controls_hit_start..) {
        if let Some(rect) = intersect_rect(region.rect, controls_rect) {
            region.rect = rect;
            clipped_hits.push(region);
        }
    }
    hits.extend(clipped_hits);

    draw_commit_bar(canvas, commit_rect, scale, theme, device, hits);
    (controls_rect, controls_max_scroll)
}

fn onboard_slots_card_h(scale: f32) -> f32 {
    122.0 * scale
}

fn dpi_card_h(device: &ManagedDevice, scale: f32) -> f32 {
    let show_y_slider = device.panel.supports_independent_xy && device.panel.independent_xy_enabled;
    let show_lod = device.panel.supports_lod;
    122.0 * scale
        + if show_y_slider { 34.0 * scale } else { 0.0 }
        + if show_lod { 34.0 * scale } else { 0.0 }
}

fn polling_card_h(scale: f32) -> f32 {
    78.0 * scale
}

fn button_mapping_card_h(scale: f32) -> f32 {
    184.0 * scale
}

fn lightsync_card_h(device: &ManagedDevice, scale: f32) -> f32 {
    if device.panel.supports_per_key_rgb {
        232.0 * scale
    } else {
        156.0 * scale
    }
}

fn keyboard_controls_card_h(device: &ManagedDevice, scale: f32) -> f32 {
    if device.panel.supports_game_mode && device.panel.supports_fn_inversion {
        112.0 * scale
    } else {
        76.0 * scale
    }
}

fn key_remap_card_h(scale: f32) -> f32 {
    146.0 * scale
}

fn sidetone_card_h(scale: f32) -> f32 {
    84.0 * scale
}

fn headset_eq_card_h(scale: f32) -> f32 {
    224.0 * scale
}

fn auto_power_off_card_h(scale: f32) -> f32 {
    74.0 * scale
}

fn v2_notice_card_h(scale: f32) -> f32 {
    84.0 * scale
}

fn automation_card_h(controller: &WorkbenchController, scale: f32) -> f32 {
    let visible_rules = controller.auto_switch_view_state().rules.len().min(4);
    let row_h = 30.0 * scale;
    let row_gap = 5.0 * scale;
    let rules_h = if visible_rules == 0 {
        26.0 * scale
    } else {
        visible_rules as f32 * row_h + (visible_rules.saturating_sub(1)) as f32 * row_gap
    };
    68.0 * scale + rules_h + 124.0 * scale
}

fn controls_content_height(
    device: &ManagedDevice,
    controller: &WorkbenchController,
    scale: f32,
) -> f32 {
    let mut h = 0.0f32;
    match device.summary.kind {
        DeviceKind::Mouse => {
            h += onboard_slots_card_h(scale) + 12.0 * scale;
            h += dpi_card_h(device, scale) + 12.0 * scale;
            h += polling_card_h(scale) + 12.0 * scale;
            h += button_mapping_card_h(scale);
        }
        DeviceKind::Keyboard => {
            h += onboard_slots_card_h(scale) + 12.0 * scale;
            h += lightsync_card_h(device, scale) + 12.0 * scale;
            if device.panel.supports_game_mode || device.panel.supports_fn_inversion {
                h += keyboard_controls_card_h(device, scale) + 12.0 * scale;
            }
            h += key_remap_card_h(scale);
        }
        DeviceKind::Headset => {
            if device.panel.supports_sidetone {
                h += sidetone_card_h(scale) + 10.0 * scale;
            }
            if device.panel.supports_headset_eq && device.panel.headset_eq.is_some() {
                h += headset_eq_card_h(scale) + 10.0 * scale;
            }
            if device.panel.supports_auto_power_off {
                h += auto_power_off_card_h(scale) + 10.0 * scale;
            }
            if device.panel.v2_notice.is_some() {
                h += v2_notice_card_h(scale);
            }
        }
    }
    h + 12.0 * scale + automation_card_h(controller, scale)
}

#[allow(clippy::too_many_arguments)]
fn draw_onboard_slots_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    heading: &str,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = onboard_slots_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.56, 22.0 * scale),
        heading,
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    let chip_txt = "Auto-backup before write";
    let chip_w = measure_native_text_width(chip_txt, 12.0 * scale, false) + 18.0 * scale;
    let chip = ShellRect::new(
        card.right() - chip_w - 14.0 * scale,
        y + 10.0 * scale,
        chip_w,
        22.0 * scale,
    );
    canvas.fill_rounded_rect(chip, 5.0 * scale, to_shell_color(theme.colors.success_bg));
    canvas.stroke_rounded_rect(
        chip,
        5.0 * scale,
        1.0,
        to_shell_color(theme.colors.success_border),
    );
    canvas.draw_text(
        chip,
        chip_txt,
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.success),
        TextAlign::Center,
        false,
    );

    let slots = &device.panel.slots;
    if !slots.is_empty() {
        let gap = 7.0 * scale;
        let tile_w =
            ((w - 28.0 * scale - gap * (slots.len() as f32 - 1.0)) / slots.len() as f32).max(60.0);
        let ty = y + 36.0 * scale;
        let th = 42.0 * scale;
        for (i, slot) in slots.iter().enumerate() {
            let tx = x + 14.0 * scale + i as f32 * (tile_w + gap);
            let tr = ShellRect::new(tx, ty, tile_w, th);
            let active = device.panel.active_slot == slot.slot;
            let fill = if active {
                to_shell_color(theme.colors.accent_bg)
            } else {
                to_shell_color(theme.colors.surface_muted)
            };
            let border = if active {
                to_shell_color(theme.colors.accent)
            } else {
                to_shell_color(theme.colors.border_strong)
            };
            let alpha_mult = if enabled { 255 } else { 115 };
            canvas.fill_rounded_rect(tr, 8.0 * scale, fill.mul_alpha_u8(alpha_mult));
            canvas.stroke_rounded_rect(tr, 8.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
            canvas.draw_text(
                ShellRect::new(
                    tr.x + 8.0 * scale,
                    tr.y + 4.0 * scale,
                    tr.w - 16.0 * scale,
                    14.0 * scale,
                ),
                format!("Slot {}", slot.slot + 1),
                12.0 * scale,
                600,
                true,
                to_shell_color(theme.colors.text_tertiary).mul_alpha_u8(alpha_mult),
                TextAlign::Left,
                false,
            );
            canvas.draw_text(
                ShellRect::new(
                    tr.x + 8.0 * scale,
                    tr.y + 20.0 * scale,
                    tr.w - 16.0 * scale,
                    17.0 * scale,
                ),
                slot.name.clone(),
                12.0 * scale,
                600,
                false,
                to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
                TextAlign::Left,
                false,
            );
            hits.push(HitRegion::new(
                tr,
                HitTarget::SelectSlot(slot.slot),
                enabled,
            ));
        }
    }

    let action_y = y + 86.0 * scale;
    let btn_h = 26.0 * scale;
    let btn_gap = 5.0 * scale;
    let btn_pad = 12.0 * scale;
    let import_w = measure_native_text_width("Import JSON", 12.0 * scale, false) + btn_pad;
    let export_w = measure_native_text_width("Export JSON", 12.0 * scale, false) + btn_pad;
    let restore_w = measure_native_text_width("Restore Latest", 12.0 * scale, false) + btn_pad;
    let import_rect = ShellRect::new(
        card.right() - 14.0 * scale - import_w,
        action_y,
        import_w,
        btn_h,
    );
    let export_rect = ShellRect::new(
        import_rect.x - btn_gap - export_w,
        action_y,
        export_w,
        btn_h,
    );
    let restore_rect = ShellRect::new(
        export_rect.x - btn_gap - restore_w,
        action_y,
        restore_w,
        btn_h,
    );

    let can_restore = enabled
        && device.panel.backup_history.can_restore
        && !device.panel.backup_history.entries.is_empty();
    let can_export = device.panel.active_profile().is_some();

    let status_text = device
        .panel
        .backup_history
        .status_message
        .clone()
        .unwrap_or_else(|| {
            let count = device.panel.backup_history.entries.len();
            if count == 0 {
                "No backups yet".to_string()
            } else if count == 1 {
                "1 backup ready".to_string()
            } else {
                format!("{count} backups ready")
            }
        });
    let status_w = (restore_rect.x - (x + 14.0 * scale) - 8.0 * scale).max(40.0 * scale);
    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, action_y, status_w, btn_h),
        status_text,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );

    draw_ghost_button(
        canvas,
        restore_rect,
        "Restore Latest",
        12.0 * scale,
        scale,
        theme,
        can_restore,
    );
    hits.push(HitRegion::new(
        restore_rect,
        HitTarget::RestoreLatestBackup,
        can_restore,
    ));

    draw_ghost_button(
        canvas,
        export_rect,
        "Export JSON",
        12.0 * scale,
        scale,
        theme,
        can_export,
    );
    hits.push(HitRegion::new(
        export_rect,
        HitTarget::ExportProfileJson,
        can_export,
    ));

    draw_ghost_button(
        canvas,
        import_rect,
        "Import JSON",
        12.0 * scale,
        scale,
        theme,
        enabled,
    );
    hits.push(HitRegion::new(
        import_rect,
        HitTarget::ImportProfileJson,
        enabled,
    ));

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_dpi_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let show_xy_toggle = device.panel.supports_independent_xy;
    let show_y_slider = show_xy_toggle && device.panel.independent_xy_enabled;
    let show_lod = device.panel.supports_lod;
    let card_h = dpi_card_h(device, scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let Some(dpi) = &device.panel.dpi else {
        return card.bottom();
    };
    let alpha_mult = if enabled { 255 } else { 115 };

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.35, 22.0 * scale),
        "DPI Stages",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );

    if show_xy_toggle {
        let linked = !device.panel.independent_xy_enabled;
        let lbl = if linked {
            "LINK X/Y: ON"
        } else {
            "LINK X/Y: OFF"
        };
        let pw = measure_native_text_width(lbl, 12.0 * scale, false) + 18.0 * scale;
        let pr = ShellRect::new(
            card.right() - pw - 14.0 * scale,
            y + 9.0 * scale,
            pw,
            23.0 * scale,
        );
        let fill = if !linked {
            to_shell_color(theme.colors.accent_bg)
        } else {
            to_shell_color(theme.colors.surface_muted)
        };
        let border = if !linked {
            to_shell_color(theme.colors.accent)
        } else {
            to_shell_color(theme.colors.border_strong)
        };
        canvas.fill_rounded_rect(pr, 6.0 * scale, fill.mul_alpha_u8(alpha_mult));
        canvas.stroke_rounded_rect(pr, 6.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
        canvas.draw_text(
            pr,
            lbl,
            12.0 * scale,
            600,
            false,
            if !linked {
                to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
            } else {
                to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
            },
            TextAlign::Center,
            false,
        );
        hits.push(HitRegion::new(pr, HitTarget::ToggleLinkXy, enabled));
    } else {
        canvas.draw_text(
            ShellRect::new(
                x + w * 0.45,
                y + 10.0 * scale,
                w * 0.55 - 14.0 * scale,
                20.0 * scale,
            ),
            format!("{} stages · 50 DPI step", dpi.stages.len()),
            12.0 * scale,
            500,
            true,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Right,
            false,
        );
    }

    let gap = 7.0 * scale;
    let chip_count = dpi.stages.len().max(1) as f32;
    let chip_w = ((w - 28.0 * scale - gap * (chip_count - 1.0)) / chip_count).max(56.0);
    let cy = y + 36.0 * scale;
    let ch = 32.0 * scale;
    for (i, stage) in dpi.stages.iter().enumerate() {
        let cr = ShellRect::new(x + 14.0 * scale + i as f32 * (chip_w + gap), cy, chip_w, ch);
        let active = stage.index == dpi.active_stage;
        let fill = if active {
            to_shell_color(theme.colors.accent_bg)
        } else {
            to_shell_color(theme.colors.surface_muted)
        };
        let border = if active {
            to_shell_color(theme.colors.accent)
        } else {
            to_shell_color(theme.colors.border_strong)
        };
        canvas.fill_rounded_rect(cr, 8.0 * scale, fill.mul_alpha_u8(alpha_mult));
        canvas.stroke_rounded_rect(cr, 8.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
        canvas.fill_circle(
            cr.x + 14.0 * scale,
            cr.y + cr.h * 0.5,
            3.5 * scale,
            stage_color(stage.index).mul_alpha_u8(alpha_mult),
        );
        let lbl = if stage.x == stage.y {
            format!("{}", stage.x)
        } else {
            format!("{}×{}", stage.x, stage.y)
        };
        canvas.draw_numeric_text(
            ShellRect::new(cr.x + 22.0 * scale, cr.y, cr.w - 28.0 * scale, cr.h),
            lbl,
            12.0 * scale,
            600,
            to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
            TextAlign::Center,
        );
        hits.push(HitRegion::new(
            cr,
            HitTarget::SelectDpiStage(stage.index),
            enabled,
        ));
    }

    let active_stage = dpi.current().unwrap_or(dpi.stages[0]);
    let readout_w = 98.0 * scale;
    let readout_h = 28.0 * scale;
    let mut row_y = y + 78.0 * scale;
    let min_dpi = f32::from(DpiStage::MIN_DPI);
    let max_dpi = f32::from(DPI_SLIDER_MAX);

    let x_prefix_w = if show_y_slider { 18.0 * scale } else { 0.0 };
    if show_y_slider {
        canvas.draw_text(
            ShellRect::new(x + 14.0 * scale, row_y, x_prefix_w, readout_h),
            "X",
            12.0 * scale,
            700,
            true,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
    }
    let track = ShellRect::new(
        x + 14.0 * scale + x_prefix_w,
        row_y + (readout_h - 6.0 * scale) * 0.5,
        (w - 28.0 * scale - x_prefix_w - readout_w - 14.0 * scale).max(60.0),
        6.0 * scale,
    );
    let ratio = ((f32::from(active_stage.x) - min_dpi) / (max_dpi - min_dpi)).clamp(0.0, 1.0);
    draw_slider(canvas, track, ratio, scale, theme, enabled);
    hits.push(HitRegion::new(
        ShellRect::new(track.x - 6.0, row_y, track.w + 12.0, readout_h),
        HitTarget::DpiSlider { track },
        enabled,
    ));

    let readout_rect = ShellRect::new(
        card.right() - readout_w - 14.0 * scale,
        row_y,
        readout_w,
        readout_h,
    );
    let readout_text = if show_y_slider {
        format!("{} X", active_stage.x)
    } else if active_stage.x == active_stage.y {
        format!("{} DPI", active_stage.x)
    } else {
        format!("{}×{}", active_stage.x, active_stage.y)
    };
    draw_numeric_readout(canvas, readout_rect, &readout_text, scale, theme, enabled);
    row_y += 34.0 * scale;

    if show_y_slider {
        canvas.draw_text(
            ShellRect::new(x + 14.0 * scale, row_y, x_prefix_w, readout_h),
            "Y",
            12.0 * scale,
            700,
            true,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
        let y_track = ShellRect::new(
            x + 14.0 * scale + x_prefix_w,
            row_y + (readout_h - 6.0 * scale) * 0.5,
            (w - 28.0 * scale - x_prefix_w - readout_w - 14.0 * scale).max(60.0),
            6.0 * scale,
        );
        let y_ratio = ((f32::from(active_stage.y) - min_dpi) / (max_dpi - min_dpi)).clamp(0.0, 1.0);
        draw_slider(canvas, y_track, y_ratio, scale, theme, enabled);
        hits.push(HitRegion::new(
            ShellRect::new(y_track.x - 6.0, row_y, y_track.w + 12.0, readout_h),
            HitTarget::DpiYSlider { track: y_track },
            enabled,
        ));
        let y_readout = ShellRect::new(
            card.right() - readout_w - 14.0 * scale,
            row_y,
            readout_w,
            readout_h,
        );
        draw_numeric_readout(
            canvas,
            y_readout,
            &format!("{} Y", active_stage.y),
            scale,
            theme,
            enabled,
        );
        row_y += 34.0 * scale;
    }

    if show_lod {
        let lod_label_w = 52.0 * scale;
        let pill_h = 24.0 * scale;
        let pill_y = row_y + 2.0 * scale;
        canvas.draw_text(
            ShellRect::new(x + 14.0 * scale, pill_y, lod_label_w, pill_h),
            "LOD:",
            12.0 * scale,
            700,
            true,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
        let current_lod = device.panel.lod;
        let pills = [
            (LiftOffDistance::Low, "LOW"),
            (LiftOffDistance::Medium, "MED"),
            (LiftOffDistance::High, "HIGH"),
        ];
        let pill_gap = 6.0 * scale;
        let pill_w = 62.0 * scale;
        for (idx, (lod_val, label)) in pills.iter().enumerate() {
            let pr = ShellRect::new(
                x + 14.0 * scale + lod_label_w + idx as f32 * (pill_w + pill_gap),
                pill_y,
                pill_w,
                pill_h,
            );
            let active = current_lod == Some(*lod_val);
            let fill = if active {
                to_shell_color(theme.colors.accent_bg)
            } else {
                to_shell_color(theme.colors.surface_muted)
            };
            let border = if active {
                to_shell_color(theme.colors.accent)
            } else {
                to_shell_color(theme.colors.border_strong)
            };
            canvas.fill_rounded_rect(pr, 6.0 * scale, fill.mul_alpha_u8(alpha_mult));
            canvas.stroke_rounded_rect(pr, 6.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
            canvas.draw_text(
                pr,
                *label,
                12.0 * scale,
                700,
                true,
                if active {
                    to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
                } else {
                    to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
                },
                TextAlign::Center,
                false,
            );
            hits.push(HitRegion::new(pr, HitTarget::SelectLod(*lod_val), enabled));
        }
    }

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_polling_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = polling_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let rates = device.panel.available_polling_rates();
    let current = device.panel.polling_rate.unwrap_or(PollingRate::Hz1000);
    let interval_ms = match current {
        PollingRate::Hz125 => "8 ms",
        PollingRate::Hz250 => "4 ms",
        PollingRate::Hz500 => "2 ms",
        PollingRate::Hz1000 => "1.0 ms",
        PollingRate::Hz2000 => "0.5 ms",
        PollingRate::Hz4000 => "0.250 ms",
        PollingRate::Hz8000 => "0.125 ms",
    };

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.5, 22.0 * scale),
        "USB Polling Rate",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_numeric_text(
        ShellRect::new(
            x + w * 0.45,
            y + 10.0 * scale,
            w * 0.55 - 14.0 * scale,
            20.0 * scale,
        ),
        format!("{interval_ms} report interval"),
        12.0 * scale,
        500,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
    );

    if !rates.is_empty() {
        let gap = 5.0 * scale;
        let btn_w =
            ((w - 28.0 * scale - gap * (rates.len() as f32 - 1.0)) / rates.len() as f32).max(36.0);
        let by = y + 36.0 * scale;
        let bh = 30.0 * scale;
        let alpha_mult = if enabled { 255 } else { 115 };
        for (i, rate) in rates.iter().copied().enumerate() {
            let br = ShellRect::new(x + 14.0 * scale + i as f32 * (btn_w + gap), by, btn_w, bh);
            let active = rate == current;
            let fill = if active {
                to_shell_color(theme.colors.accent_bg)
            } else {
                to_shell_color(theme.colors.surface_muted)
            };
            let border = if active {
                to_shell_color(theme.colors.accent)
            } else {
                to_shell_color(theme.colors.border_strong)
            };
            canvas.fill_rounded_rect(br, 7.0 * scale, fill.mul_alpha_u8(alpha_mult));
            canvas.stroke_rounded_rect(br, 7.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
            let label = match rate {
                PollingRate::Hz1000 => "1 kHz",
                PollingRate::Hz2000 => "2 kHz",
                PollingRate::Hz4000 => "4 kHz",
                PollingRate::Hz8000 => "8 kHz",
                PollingRate::Hz125 => "125 Hz",
                PollingRate::Hz250 => "250 Hz",
                PollingRate::Hz500 => "500 Hz",
            };
            canvas.draw_numeric_text(
                br,
                label,
                12.0 * scale,
                600,
                if active {
                    to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
                } else {
                    to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
                },
                TextAlign::Center,
            );
            hits.push(HitRegion::new(
                br,
                HitTarget::SelectPollingRate(rate),
                enabled,
            ));
        }
    }
    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_button_mapping_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    controller: &WorkbenchController,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = button_mapping_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.55, 22.0 * scale),
        "Button Mapping",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + w * 0.55,
            y + 10.0 * scale,
            w * 0.45 - 14.0 * scale,
            20.0 * scale,
        ),
        "5 onboard buttons",
        12.0 * scale,
        500,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
        false,
    );

    let zone = controller.selected_mouse_zone;
    let action = device
        .panel
        .button_mappings
        .iter()
        .find(|m| m.control_id == zone.control_id())
        .map(|m| &m.action);

    let kv = ShellRect::new(
        x + 14.0 * scale,
        y + 36.0 * scale,
        w - 28.0 * scale,
        36.0 * scale,
    );
    canvas.fill_rounded_rect(kv, 8.0 * scale, to_shell_color(theme.colors.surface_muted));
    canvas.stroke_rounded_rect(kv, 8.0 * scale, 1.0, to_shell_color(theme.colors.border));
    canvas.draw_text(
        ShellRect::new(
            kv.x + 10.0 * scale,
            kv.y + 2.0 * scale,
            kv.w * 0.55,
            17.0 * scale,
        ),
        zone.display_name(),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            kv.x + 10.0 * scale,
            kv.y + 18.0 * scale,
            kv.w * 0.55,
            14.0 * scale,
        ),
        "Assigned onboard action",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );

    let combo_w = (kv.w * 0.42).clamp(110.0 * scale, 175.0 * scale);
    let combo = ShellRect::new(
        kv.right() - combo_w - 6.0 * scale,
        kv.y + 5.0 * scale,
        combo_w,
        26.0 * scale,
    );
    let alpha_mult = if enabled { 255 } else { 115 };
    canvas.fill_rounded_rect(
        combo,
        7.0 * scale,
        to_shell_color(theme.colors.input_well).mul_alpha_u8(alpha_mult),
    );
    canvas.stroke_rounded_rect(
        combo,
        7.0 * scale,
        1.0,
        to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult),
    );
    canvas.draw_text(
        ShellRect::new(
            combo.x + 9.0 * scale,
            combo.y,
            combo.w - 22.0 * scale,
            combo.h,
        ),
        format_button_action(action),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(combo.right() - 18.0 * scale, combo.y, 14.0 * scale, combo.h),
        "v",
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult),
        TextAlign::Center,
        false,
    );
    hits.push(HitRegion::new(
        combo,
        HitTarget::CycleMouseButtonAction,
        enabled,
    ));

    let presets = &ButtonActionPreset::MOUSE_PRESETS;
    let pgap = 5.0 * scale;
    let ph = 24.0 * scale;
    let inner_w = w - 28.0 * scale;
    let row_split = 6usize;
    for (row_idx, row_slice) in [&presets[..row_split], &presets[row_split..]]
        .into_iter()
        .enumerate()
    {
        let py = y + (80.0 + row_idx as f32 * 30.0) * scale;
        let pw = ((inner_w - pgap * (row_slice.len().saturating_sub(1) as f32))
            / row_slice.len() as f32)
            .max(36.0 * scale);
        for (i, &preset) in row_slice.iter().enumerate() {
            let pr = ShellRect::new(x + 14.0 * scale + i as f32 * (pw + pgap), py, pw, ph);
            let active = action == Some(&preset.to_action());
            draw_mini_pill(
                canvas,
                pr,
                preset.short_label(),
                active,
                enabled,
                scale,
                theme,
            );
            hits.push(HitRegion::new(
                pr,
                HitTarget::SelectMouseActionPreset(preset),
                enabled,
            ));
        }
    }

    let my = y + 144.0 * scale;
    let mh = 26.0 * scale;
    let macro_label = format!("MACRO ({} steps)", device.panel.macro_steps.len());
    let mlabel_w = measure_native_text_width(&macro_label, 12.0 * scale, false) + 8.0 * scale;
    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, my, mlabel_w, mh),
        macro_label,
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );
    let macro_btns: [(&str, HitTarget); 5] = [
        ("+A", HitTarget::AddMacroStep(MacroStep::KeyDown(0x04))),
        ("+50ms", HitTarget::AddMacroStep(MacroStep::DelayMs(50))),
        ("-A", HitTarget::AddMacroStep(MacroStep::KeyUp(0x04))),
        ("CLEAR", HitTarget::ClearMacroSteps),
        ("SAVE", HitTarget::SaveMacroSector),
    ];
    let mx_start = x + 14.0 * scale + mlabel_w + 6.0 * scale;
    let mgap = 5.0 * scale;
    let mw = ((w - 28.0 * scale - mlabel_w - 6.0 * scale - mgap * 4.0) / 5.0).max(34.0);
    for (i, (label, target)) in macro_btns.into_iter().enumerate() {
        let mr = ShellRect::new(mx_start + i as f32 * (mw + mgap), my, mw, mh);
        let highlight = label == "SAVE" && !device.panel.macro_steps.is_empty();
        draw_mini_pill(canvas, mr, label, highlight, enabled, scale, theme);
        hits.push(HitRegion::new(mr, target, enabled));
    }
    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_lightsync_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let show_per_key = device.panel.supports_per_key_rgb;
    let card_h = lightsync_card_h(device, scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let zone = device.panel.lighting.first();
    let brightness = zone.map_or(0, |z| z.brightness);
    let (active_mode, hex_label, active_rgb) = match zone.map(|z| z.effect) {
        Some(LightingEffect::Static { color }) => (
            0u8,
            format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b),
            Some(color),
        ),
        Some(LightingEffect::Breathing { color, .. }) => (
            1u8,
            format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b),
            Some(color),
        ),
        Some(LightingEffect::ColorCycle { .. }) => (2u8, "Spectrum".to_string(), None),
        Some(LightingEffect::Off) | None => (3u8, "Off".to_string(), None),
    };

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.42, 22.0 * scale),
        "LIGHTSYNC RGB",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    let sync_label = "SYNC ALL RGB";
    let sync_w = measure_native_text_width(sync_label, 12.0 * scale, false) + 18.0 * scale;
    let sync_h = 22.0 * scale;
    let sync_rect = ShellRect::new(
        card.right() - 14.0 * scale - 74.0 * scale - 8.0 * scale - sync_w,
        y + 10.0 * scale,
        sync_w,
        sync_h,
    );
    draw_mini_pill(
        canvas,
        sync_rect,
        sync_label,
        false,
        enabled && zone.is_some(),
        scale,
        theme,
    );
    hits.push(HitRegion::new(
        sync_rect,
        HitTarget::SyncLightingAllDevices,
        enabled && zone.is_some(),
    ));
    canvas.draw_text(
        ShellRect::new(
            card.right() - 14.0 * scale - 74.0 * scale,
            y + 10.0 * scale,
            74.0 * scale,
            20.0 * scale,
        ),
        hex_label,
        12.0 * scale,
        600,
        true,
        to_shell_color(theme.colors.accent),
        TextAlign::Right,
        false,
    );

    let modes = ["Solid", "Breathing", "Color Cycle", "Off"];
    let gap = 6.0 * scale;
    let mw = ((w - 28.0 * scale - gap * 3.0) / 4.0).max(52.0);
    let my = y + 36.0 * scale;
    let mh = 30.0 * scale;
    let alpha_mult = if enabled { 255 } else { 115 };
    for (i, label) in modes.iter().enumerate() {
        let mr = ShellRect::new(x + 14.0 * scale + i as f32 * (mw + gap), my, mw, mh);
        let active = active_mode == i as u8;
        canvas.fill_rounded_rect(
            mr,
            7.0 * scale,
            if active {
                to_shell_color(theme.colors.accent_bg).mul_alpha_u8(alpha_mult)
            } else {
                to_shell_color(theme.colors.surface_muted).mul_alpha_u8(alpha_mult)
            },
        );
        canvas.stroke_rounded_rect(
            mr,
            7.0 * scale,
            1.0,
            if active {
                to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
            } else {
                to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult)
            },
        );
        canvas.draw_text(
            mr,
            *label,
            12.0 * scale,
            600,
            false,
            if active {
                to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
            } else {
                to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
            },
            TextAlign::Center,
            false,
        );
        hits.push(HitRegion::new(
            mr,
            HitTarget::SelectLightingMode(i as u8),
            enabled,
        ));
    }

    let sy = y + 76.0 * scale;
    let sz = 28.0 * scale;
    let mut sx = x + 14.0 * scale;
    let swatch_rgb = if show_per_key && device.panel.per_key_paint_mode {
        Some(device.panel.per_key_paint_color)
    } else {
        active_rgb
    };
    for (i, token) in ColorPalette::LIGHTSYNC_SWATCHES.iter().enumerate() {
        let sr = ShellRect::new(sx, sy, sz, sz);
        let col = rgb_to_shell(token.r, token.g, token.b).mul_alpha_u8(alpha_mult);
        canvas.fill_rounded_rect(sr, 7.0 * scale, col);
        let selected =
            swatch_rgb.is_some_and(|c| c.r == token.r && c.g == token.g && c.b == token.b);
        if selected {
            canvas.stroke_rounded_rect(
                sr.inset(-1.5 * scale),
                8.0 * scale,
                2.0 * scale,
                ShellColor::rgb(255, 255, 255).mul_alpha_u8(alpha_mult),
            );
        }
        hits.push(HitRegion::new(
            sr,
            HitTarget::SelectLightingSwatch(i),
            enabled,
        ));
        sx += sz + 8.0 * scale;
    }

    let by = y + 114.0 * scale;
    let readout_w = 68.0 * scale;
    let readout_h = 28.0 * scale;
    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, by, 72.0 * scale, readout_h),
        "Brightness",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        false,
    );
    let track = ShellRect::new(
        x + 88.0 * scale,
        by + (readout_h - 6.0 * scale) * 0.5,
        (w - 102.0 * scale - readout_w - 12.0 * scale).max(60.0),
        6.0 * scale,
    );
    draw_slider(
        canvas,
        track,
        f32::from(brightness) / 100.0,
        scale,
        theme,
        enabled,
    );
    hits.push(HitRegion::new(
        ShellRect::new(track.x - 6.0, by, track.w + 12.0, readout_h),
        HitTarget::BrightnessSlider { track },
        enabled,
    ));
    draw_numeric_readout(
        canvas,
        ShellRect::new(
            card.right() - readout_w - 14.0 * scale,
            by,
            readout_w,
            readout_h,
        ),
        &format!("{brightness}%"),
        scale,
        theme,
        enabled,
    );

    if show_per_key {
        let py = y + 152.0 * scale;
        let ph = 28.0 * scale;
        let pk_label = "PER-KEY 0x8081";
        let label_w = measure_native_text_width(pk_label, 12.0 * scale, false) + 6.0 * scale;
        canvas.draw_text(
            ShellRect::new(x + 14.0 * scale, py, label_w, ph),
            pk_label,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Left,
            false,
        );
        let presets = [
            ("Off", PerKeyPreset::Off),
            ("FPS", PerKeyPreset::FpsWasdZqsd),
            ("MOBA", PerKeyPreset::MobaQwer),
            ("Arrows", PerKeyPreset::ArrowsModifiers),
        ];
        let pgap = 5.0 * scale;
        let px_start = x + 14.0 * scale + label_w + 6.0 * scale;
        let pw = ((w - 28.0 * scale - label_w - 6.0 * scale - pgap * 3.0) / presets.len() as f32)
            .max(38.0);
        for (i, (label, preset)) in presets.iter().copied().enumerate() {
            let pr = ShellRect::new(px_start + i as f32 * (pw + pgap), py, pw, ph);
            let active = device.panel.per_key_preset == preset;
            canvas.fill_rounded_rect(
                pr,
                7.0 * scale,
                if active {
                    to_shell_color(theme.colors.accent_bg).mul_alpha_u8(alpha_mult)
                } else {
                    to_shell_color(theme.colors.surface_muted).mul_alpha_u8(alpha_mult)
                },
            );
            canvas.stroke_rounded_rect(
                pr,
                7.0 * scale,
                1.0,
                if active {
                    to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
                } else {
                    to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult)
                },
            );
            canvas.draw_text(
                pr,
                label,
                12.0 * scale,
                600,
                false,
                if active {
                    to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
                } else {
                    to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
                },
                TextAlign::Center,
                false,
            );
            hits.push(HitRegion::new(
                pr,
                HitTarget::SelectPerKeyPreset(preset),
                enabled,
            ));
        }

        let ty = y + 188.0 * scale;
        let th = 28.0 * scale;
        let paint_label = "PAINT";
        let paint_w = measure_native_text_width(paint_label, 12.0 * scale, false) + 20.0 * scale;
        let paint_rect = ShellRect::new(x + 14.0 * scale, ty, paint_w, th);
        draw_mini_pill(
            canvas,
            paint_rect,
            paint_label,
            device.panel.per_key_paint_mode,
            enabled,
            scale,
            theme,
        );
        hits.push(HitRegion::new(
            paint_rect,
            HitTarget::TogglePerKeyPaintMode,
            enabled,
        ));

        let save_label = "SAVE THEME";
        let save_w = measure_native_text_width(save_label, 12.0 * scale, false) + 20.0 * scale;
        let save_rect = ShellRect::new(paint_rect.right() + 6.0 * scale, ty, save_w, th);
        let can_save = enabled && !device.panel.per_key_painted.is_empty();
        draw_mini_pill(canvas, save_rect, save_label, false, can_save, scale, theme);
        hits.push(HitRegion::new(
            save_rect,
            HitTarget::SaveCustomPerKeyTheme,
            can_save,
        ));

        let mut tx = save_rect.right() + 6.0 * scale;
        for custom in device.panel.custom_themes.iter().take(3) {
            let tw = (measure_native_text_width(custom.name(), 12.0 * scale, false) + 18.0 * scale)
                .clamp(56.0 * scale, 112.0 * scale);
            if tx + tw > card.right() - 14.0 * scale {
                break;
            }
            let tr = ShellRect::new(tx, ty, tw, th);
            let active = device.panel.selected_custom_theme.as_deref() == Some(custom.name());
            draw_mini_pill(canvas, tr, custom.name(), active, enabled, scale, theme);
            hits.push(HitRegion::new(
                tr,
                HitTarget::SelectCustomPerKeyTheme(custom.name().to_string()),
                enabled,
            ));
            tx += tw + 5.0 * scale;
        }
    }

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_keyboard_controls_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = keyboard_controls_card_h(device, scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.55, 22.0 * scale),
        "Game Mode & Fn",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + w * 0.50,
            y + 10.0 * scale,
            w * 0.50 - 14.0 * scale,
            20.0 * scale,
        ),
        "0x4521/0x4522 · 0x40A3",
        12.0 * scale,
        500,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
        false,
    );

    let mut ry = y + 36.0 * scale;
    if device.panel.supports_game_mode {
        let items: [(&str, u8); 5] = [
            ("WIN KEY", 0xE3),
            ("MENU", 0x65),
            ("CAPS", 0x39),
            ("INS", 0x49),
            ("TAB", 0x2B),
        ];
        let gap = 5.0 * scale;
        let pw = ((w - 28.0 * scale - gap * 5.0) / 6.0).max(38.0);
        let ph = 26.0 * scale;
        for (i, (label, usage)) in items.into_iter().enumerate() {
            let pr = ShellRect::new(x + 14.0 * scale + i as f32 * (pw + gap), ry, pw, ph);
            let blocked = device.panel.is_game_mode_usage_disabled(usage);
            draw_mini_pill(canvas, pr, label, blocked, enabled, scale, theme);
            hits.push(HitRegion::new(
                pr,
                HitTarget::ToggleGameModeKey(usage),
                enabled,
            ));
        }
        let all_rect = ShellRect::new(x + 14.0 * scale + 5.0 * (pw + gap), ry, pw, ph);
        draw_mini_pill(
            canvas,
            all_rect,
            "ALL ON",
            !device.panel.game_mode.is_enabled(),
            enabled,
            scale,
            theme,
        );
        hits.push(HitRegion::new(
            all_rect,
            HitTarget::EnableAllGameModeKeys,
            enabled,
        ));
        ry += 34.0 * scale;
    }

    if device.panel.supports_fn_inversion {
        let inverted = device.panel.fn_inversion.is_some_and(|s| s.inverted);
        let ph = 26.0 * scale;
        canvas.draw_text(
            ShellRect::new(x + 14.0 * scale, ry, w * 0.56, ph),
            "FN LOCK (F1-F12 / MEDIA)",
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
        let toggle_w = 104.0 * scale;
        let tr = ShellRect::new(card.right() - toggle_w - 14.0 * scale, ry, toggle_w, ph);
        draw_mini_pill(
            canvas,
            tr,
            if inverted { "F1-F12 ON" } else { "MEDIA ON" },
            inverted,
            enabled,
            scale,
            theme,
        );
        hits.push(HitRegion::new(tr, HitTarget::ToggleFnInversion, enabled));
    }

    card.bottom()
}

fn draw_mini_pill(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    active: bool,
    enabled: bool,
    scale: f32,
    theme: &DesignTheme,
) {
    let alpha_mult = if enabled { 255 } else { 115 };
    canvas.fill_rounded_rect(
        rect,
        6.0 * scale,
        if active {
            to_shell_color(theme.colors.accent_bg).mul_alpha_u8(alpha_mult)
        } else {
            to_shell_color(theme.colors.surface_muted).mul_alpha_u8(alpha_mult)
        },
    );
    canvas.stroke_rounded_rect(
        rect,
        6.0 * scale,
        1.0,
        if active {
            to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
        } else {
            to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult)
        },
    );
    canvas.draw_text(
        rect,
        label,
        12.0 * scale,
        600,
        false,
        if active {
            to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
        } else {
            to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
        },
        TextAlign::Center,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_key_remap_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    controller: &WorkbenchController,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = key_remap_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let key = TKL_KEYS
        .get(controller.selected_key_index)
        .unwrap_or(&TKL_KEYS[0]);
    let action = device
        .panel
        .button_mappings
        .iter()
        .find(|m| m.control_id == key.control_id)
        .map(|m| &m.action);

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.55, 22.0 * scale),
        "Key Remap & Macros",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + w * 0.55,
            y + 10.0 * scale,
            w * 0.45 - 14.0 * scale,
            20.0 * scale,
        ),
        format!("Key: {}", key.label),
        12.0 * scale,
        600,
        true,
        to_shell_color(theme.colors.accent),
        TextAlign::Right,
        false,
    );

    let kv = ShellRect::new(
        x + 14.0 * scale,
        y + 36.0 * scale,
        w - 28.0 * scale,
        36.0 * scale,
    );
    canvas.fill_rounded_rect(kv, 8.0 * scale, to_shell_color(theme.colors.surface_muted));
    canvas.stroke_rounded_rect(kv, 8.0 * scale, 1.0, to_shell_color(theme.colors.border));
    canvas.draw_text(
        ShellRect::new(
            kv.x + 10.0 * scale,
            kv.y + 2.0 * scale,
            kv.w * 0.55,
            17.0 * scale,
        ),
        format!("{} key binding", key.label),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            kv.x + 10.0 * scale,
            kv.y + 18.0 * scale,
            kv.w * 0.55,
            14.0 * scale,
        ),
        format!(
            "{} custom bindings in profile",
            device.panel.button_mappings.len()
        ),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
        false,
    );

    let combo_w = (kv.w * 0.42).clamp(110.0 * scale, 175.0 * scale);
    let combo = ShellRect::new(
        kv.right() - combo_w - 6.0 * scale,
        kv.y + 5.0 * scale,
        combo_w,
        26.0 * scale,
    );
    let alpha_mult = if enabled { 255 } else { 115 };
    canvas.fill_rounded_rect(
        combo,
        7.0 * scale,
        to_shell_color(theme.colors.input_well).mul_alpha_u8(alpha_mult),
    );
    canvas.stroke_rounded_rect(
        combo,
        7.0 * scale,
        1.0,
        to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult),
    );
    canvas.draw_text(
        ShellRect::new(
            combo.x + 9.0 * scale,
            combo.y,
            combo.w - 22.0 * scale,
            combo.h,
        ),
        format_button_action(action),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(combo.right() - 18.0 * scale, combo.y, 14.0 * scale, combo.h),
        "v",
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult),
        TextAlign::Center,
        false,
    );
    hits.push(HitRegion::new(combo, HitTarget::CycleKeyAction, enabled));

    let presets = &ButtonActionPreset::KEY_PRESETS;
    let pgap = 5.0 * scale;
    let ph = 24.0 * scale;
    let inner_w = w - 28.0 * scale;
    let row_split = 5usize;
    for (row_idx, row_slice) in [&presets[..row_split], &presets[row_split..]]
        .into_iter()
        .enumerate()
    {
        let py = y + (80.0 + row_idx as f32 * 30.0) * scale;
        let pw = ((inner_w - pgap * (row_slice.len().saturating_sub(1) as f32))
            / row_slice.len() as f32)
            .max(36.0 * scale);
        for (i, &preset) in row_slice.iter().enumerate() {
            let pr = ShellRect::new(x + 14.0 * scale + i as f32 * (pw + pgap), py, pw, ph);
            let active = action == Some(&preset.to_action());
            draw_mini_pill(
                canvas,
                pr,
                preset.short_label(),
                active,
                enabled,
                scale,
                theme,
            );
            hits.push(HitRegion::new(
                pr,
                HitTarget::SelectKeyActionPreset(preset),
                enabled,
            ));
        }
    }
    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_sidetone_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = sidetone_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let pct = device.panel.sidetone.map_or(0, |s| s.as_percent());
    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.65, 22.0 * scale),
        "Native USB HID Sidetone",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + w * 0.60,
            y + 10.0 * scale,
            w * 0.40 - 14.0 * scale,
            22.0 * scale,
        ),
        "HID++ 0x8300",
        12.0 * scale,
        500,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
        false,
    );

    let row_y = y + 42.0 * scale;
    let readout_w = 68.0 * scale;
    let readout_h = 28.0 * scale;
    let track = ShellRect::new(
        x + 14.0 * scale,
        row_y + (readout_h - 6.0 * scale) * 0.5,
        (w - 28.0 * scale - readout_w - 14.0 * scale).max(60.0),
        6.0 * scale,
    );
    draw_slider(canvas, track, f32::from(pct) / 100.0, scale, theme, enabled);
    hits.push(HitRegion::new(
        ShellRect::new(track.x - 6.0, row_y, track.w + 12.0, readout_h),
        HitTarget::SidetoneSlider { track },
        enabled,
    ));
    draw_numeric_readout(
        canvas,
        ShellRect::new(
            card.right() - readout_w - 14.0 * scale,
            row_y,
            readout_w,
            readout_h,
        ),
        &format!("{pct}%"),
        scale,
        theme,
        enabled,
    );
    card.bottom()
}

fn format_eq_freq_label(freq_hz: u16) -> String {
    if freq_hz >= 1000 {
        let khz = freq_hz / 1000;
        if freq_hz % 1000 == 0 {
            format!("{khz} kHz")
        } else {
            format!("{:.1} kHz", f32::from(freq_hz) / 1000.0)
        }
    } else {
        format!("{freq_hz} Hz")
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_headset_eq_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = headset_eq_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let Some(eq) = &device.panel.headset_eq else {
        return card.bottom();
    };
    let alpha_mult = if enabled { 255 } else { 115 };

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.48, 22.0 * scale),
        "Hardware EQ",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + w * 0.44,
            y + 10.0 * scale,
            w * 0.56 - 14.0 * scale,
            22.0 * scale,
        ),
        format!("HID++ 0x8310 · {} bands", eq.info.band_count),
        12.0 * scale,
        500,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
        false,
    );

    let presets = [
        (HeadsetEqPreset::Flat, "Flat"),
        (HeadsetEqPreset::BassBoost, "Bass"),
        (HeadsetEqPreset::FpsFootsteps, "FPS"),
        (HeadsetEqPreset::VoiceClarity, "Voice"),
    ];
    let p_gap = 6.0 * scale;
    let p_w = ((w - 28.0 * scale - p_gap * 3.0) / 4.0).max(52.0 * scale);
    let p_y = y + 38.0 * scale;
    let p_h = 28.0 * scale;
    for (idx, (preset, label)) in presets.iter().enumerate() {
        let pr = ShellRect::new(x + 14.0 * scale + idx as f32 * (p_w + p_gap), p_y, p_w, p_h);
        let active = device.panel.headset_eq_preset == Some(*preset);
        let fill = if active {
            to_shell_color(theme.colors.accent_bg)
        } else {
            to_shell_color(theme.colors.surface_muted)
        };
        let border = if active {
            to_shell_color(theme.colors.accent)
        } else {
            to_shell_color(theme.colors.border_strong)
        };
        canvas.fill_rounded_rect(pr, 6.0 * scale, fill.mul_alpha_u8(alpha_mult));
        canvas.stroke_rounded_rect(pr, 6.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
        canvas.draw_text(
            pr,
            *label,
            12.5 * scale,
            600,
            false,
            if active {
                to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
            } else {
                to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
            },
            TextAlign::Center,
            false,
        );
        hits.push(HitRegion::new(
            pr,
            HitTarget::SelectHeadsetEqPreset(*preset),
            enabled,
        ));
    }

    let bands = eq.bands();
    let count = bands.len().max(1);
    let b_gap = 8.0 * scale;
    let col_w =
        ((w - 28.0 * scale - b_gap * (count as f32 - 1.0)) / count as f32).max(38.0 * scale);
    let gain_y = y + 74.0 * scale;
    let plus_y = y + 92.0 * scale;
    let meter_top = y + 108.0 * scale;
    let meter_h = 70.0 * scale;
    let mid_y = meter_top + meter_h * 0.5;
    let minus_y = meter_top + meter_h + 2.0 * scale;
    let freq_y = minus_y + 14.0 * scale;
    let span = f32::from(eq.info.db_max.max((-eq.info.db_min).max(1)));
    let accent_col = to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult);

    for (idx, band) in bands.iter().enumerate() {
        let bx = x + 14.0 * scale + idx as f32 * (col_w + b_gap);
        let gain_lbl = if band.gain_db > 0 {
            format!("+{}", band.gain_db)
        } else {
            format!("{}", band.gain_db)
        };
        canvas.draw_numeric_text(
            ShellRect::new(bx, gain_y, col_w, 18.0 * scale),
            gain_lbl,
            12.0 * scale,
            600,
            if band.gain_db == 0 {
                to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
            } else {
                accent_col
            },
            TextAlign::Center,
        );
        canvas.draw_text(
            ShellRect::new(bx, plus_y, col_w, 14.0 * scale),
            "+",
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_tertiary).mul_alpha_u8(alpha_mult),
            TextAlign::Center,
            false,
        );

        let bar_w = (col_w * 0.28).clamp(10.0 * scale, 16.0 * scale);
        let track = ShellRect::new(bx + (col_w - bar_w) * 0.5, meter_top, bar_w, meter_h);
        canvas.fill_rounded_rect(
            track,
            5.0 * scale,
            to_shell_color(theme.colors.surface_raised).mul_alpha_u8(alpha_mult),
        );
        canvas.stroke_rounded_rect(
            track,
            5.0 * scale,
            1.0,
            to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult),
        );
        canvas.draw_hline(
            track.x - 4.0 * scale,
            mid_y,
            track.w + 8.0 * scale,
            to_shell_color(theme.colors.text_tertiary).mul_alpha_u8(alpha_mult),
        );

        let frac = (f32::from(band.gain_db) / span).clamp(-1.0, 1.0);
        let half_travel = meter_h * 0.5 - 5.0 * scale;
        let thumb_y = mid_y - frac * half_travel;
        if frac.abs() > 0.01 {
            let fill_h = (frac.abs() * half_travel).max(2.0 * scale);
            let fill_y = if frac > 0.0 { mid_y - fill_h } else { mid_y };
            canvas.fill_rounded_rect(
                ShellRect::new(track.x + 1.5, fill_y, (track.w - 3.0).max(2.0), fill_h),
                3.0 * scale,
                accent_col,
            );
        }
        let thumb_w = bar_w + 10.0 * scale;
        let thumb_h = 7.0 * scale;
        let thumb = ShellRect::new(
            track.x + (track.w - thumb_w) * 0.5,
            thumb_y - thumb_h * 0.5,
            thumb_w,
            thumb_h,
        );
        canvas.fill_rounded_rect(thumb, thumb_h * 0.5, accent_col);
        canvas.stroke_rounded_rect(
            thumb,
            thumb_h * 0.5,
            1.0,
            to_shell_color(theme.colors.accent_ink).mul_alpha_u8(alpha_mult),
        );

        hits.push(HitRegion::new(
            ShellRect::new(bx, plus_y, col_w, mid_y - plus_y),
            HitTarget::AdjustHeadsetEqBand {
                band_index: idx,
                delta_db: 1,
            },
            enabled,
        ));
        hits.push(HitRegion::new(
            ShellRect::new(bx, mid_y, col_w, minus_y + 14.0 * scale - mid_y),
            HitTarget::AdjustHeadsetEqBand {
                band_index: idx,
                delta_db: -1,
            },
            enabled,
        ));

        canvas.draw_text(
            ShellRect::new(bx, minus_y, col_w, 14.0 * scale),
            "-",
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_tertiary).mul_alpha_u8(alpha_mult),
            TextAlign::Center,
            false,
        );
        canvas.draw_text(
            ShellRect::new(bx, freq_y, col_w, 18.0 * scale),
            format_eq_freq_label(band.frequency_hz),
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult),
            TextAlign::Center,
            false,
        );
    }

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_auto_power_off_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    enabled: bool,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let card_h = auto_power_off_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    let current = device
        .panel
        .auto_power_off
        .unwrap_or_else(AutoPowerOffTimeout::disabled);
    let alpha_mult = if enabled { 255 } else { 115 };

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.56, 22.0 * scale),
        "Auto Power Off",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + w * 0.52,
            y + 10.0 * scale,
            w * 0.48 - 14.0 * scale,
            22.0 * scale,
        ),
        format!("HID++ 0x1F20 · {current}"),
        12.0 * scale,
        500,
        true,
        to_shell_color(theme.colors.accent),
        TextAlign::Right,
        false,
    );

    let presets = [(0u8, "Off"), (5, "5m"), (15, "15m"), (30, "30m")];
    let gap = 6.0 * scale;
    let btn_w = ((w - 28.0 * scale - gap * 3.0) / 4.0).max(48.0);
    let by = y + 36.0 * scale;
    let bh = 28.0 * scale;
    for (idx, (mins, label)) in presets.iter().enumerate() {
        let br = ShellRect::new(x + 14.0 * scale + idx as f32 * (btn_w + gap), by, btn_w, bh);
        let target = AutoPowerOffTimeout::new(*mins);
        let active = current == target;
        let fill = if active {
            to_shell_color(theme.colors.accent_bg)
        } else {
            to_shell_color(theme.colors.surface_muted)
        };
        let border = if active {
            to_shell_color(theme.colors.accent)
        } else {
            to_shell_color(theme.colors.border_strong)
        };
        canvas.fill_rounded_rect(br, 7.0 * scale, fill.mul_alpha_u8(alpha_mult));
        canvas.stroke_rounded_rect(br, 7.0 * scale, 1.0, border.mul_alpha_u8(alpha_mult));
        canvas.draw_text(
            br,
            *label,
            12.5 * scale,
            600,
            false,
            if active {
                to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
            } else {
                to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
            },
            TextAlign::Center,
            false,
        );
        hits.push(HitRegion::new(
            br,
            HitTarget::SelectAutoPowerOff(target),
            enabled,
        ));
    }

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_automation_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    controller: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let view = controller.auto_switch_view_state();
    let visible_rules = view.rules.len().min(4);
    let row_h = 30.0 * scale;
    let row_gap = 5.0 * scale;
    let card_h = automation_card_h(controller, scale);
    let card = ShellRect::new(x, y, w, card_h);
    draw_card_frame(canvas, card, scale, theme);

    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, y + 10.0 * scale, w * 0.65, 22.0 * scale),
        "Automation & Startup",
        14.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );

    let toggle_w = 54.0 * scale;
    let toggle_h = 24.0 * scale;
    let master_rect = ShellRect::new(
        card.right() - toggle_w - 14.0 * scale,
        y + 9.0 * scale,
        toggle_w,
        toggle_h,
    );
    draw_toggle_pill(canvas, master_rect, view.enabled, scale, theme);
    hits.push(HitRegion::new(
        master_rect,
        HitTarget::ToggleAutoSwitch,
        true,
    ));

    let status_y = y + 36.0 * scale;
    canvas.fill_circle(
        x + 18.0 * scale,
        status_y + 9.0 * scale,
        3.5 * scale,
        to_shell_color(view.status_color),
    );
    let max_fg_pill_w = (w - 134.0 * scale)
        .max(0.0)
        .min((w - 28.0 * scale).max(0.0));
    let fg_pill_w = view.foreground_process.as_deref().map_or(0.0, |proc_name| {
        (measure_native_text_width(proc_name, 12.0 * scale, true) + 18.0 * scale).min(max_fg_pill_w)
    });
    let status_w = (w
        - 44.0 * scale
        - if fg_pill_w > 0.0 {
            fg_pill_w + 8.0 * scale
        } else {
            0.0
        })
    .max(40.0 * scale);
    canvas.draw_text(
        ShellRect::new(x + 28.0 * scale, status_y, status_w, 20.0 * scale),
        view.status_label,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        false,
    );
    if fg_pill_w > 0.0 {
        if let Some(proc_name) = &view.foreground_process {
            let pr = ShellRect::new(
                card.right() - fg_pill_w - 14.0 * scale,
                status_y,
                fg_pill_w,
                20.0 * scale,
            );
            canvas.fill_rounded_rect(pr, 5.0 * scale, to_shell_color(theme.colors.input_well));
            canvas.stroke_rounded_rect(pr, 5.0 * scale, 1.0, to_shell_color(theme.colors.border));
            canvas.draw_text(
                pr,
                proc_name.clone(),
                12.0 * scale,
                500,
                true,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Center,
                false,
            );
        }
    }

    let mut ry = y + 64.0 * scale;
    if visible_rules == 0 {
        canvas.draw_text(
            ShellRect::new(x + 14.0 * scale, ry, w - 28.0 * scale, 22.0 * scale),
            "No auto-switch rules configured",
            12.0 * scale,
            400,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Left,
            false,
        );
    } else {
        for rule in view.rules.iter().take(4) {
            let rr = ShellRect::new(x + 14.0 * scale, ry, w - 28.0 * scale, row_h);
            let bg = if rule.is_active {
                to_shell_color(theme.colors.success_bg)
            } else {
                to_shell_color(theme.colors.surface_muted)
            };
            let bd = if rule.is_active {
                to_shell_color(theme.colors.success_border)
            } else {
                to_shell_color(theme.colors.border)
            };
            canvas.fill_rounded_rect(rr, 7.0 * scale, bg);
            canvas.stroke_rounded_rect(rr, 7.0 * scale, 1.0, bd);
            canvas.fill_circle(
                rr.x + 11.0 * scale,
                rr.y + rr.h * 0.5,
                3.5 * scale,
                to_shell_color(rule.badge_color),
            );
            let name_txt = format!("{} ({})", rule.display_name, rule.process_name);
            let summary_w = (rr.w * 0.44).max(70.0);
            canvas.draw_text(
                ShellRect::new(
                    rr.x + 22.0 * scale,
                    rr.y,
                    (rr.w - summary_w - 30.0 * scale).max(40.0),
                    rr.h,
                ),
                name_txt,
                12.0 * scale,
                600,
                false,
                to_shell_color(if rule.enabled {
                    theme.colors.text_primary
                } else {
                    theme.colors.text_tertiary
                }),
                TextAlign::Left,
                false,
            );
            canvas.draw_text(
                ShellRect::new(rr.right() - summary_w - 8.0 * scale, rr.y, summary_w, rr.h),
                rule.summary_label.clone(),
                12.0 * scale,
                500,
                false,
                to_shell_color(if rule.is_active {
                    theme.colors.success
                } else {
                    theme.colors.text_secondary
                }),
                TextAlign::Right,
                false,
            );
            hits.push(HitRegion::new(
                rr,
                HitTarget::ToggleAutoSwitchRule(rule.id.clone()),
                true,
            ));
            ry += row_h + row_gap;
        }
    }

    let alert_div_y = card.bottom() - 118.0 * scale;
    canvas.draw_hline(
        x + 14.0 * scale,
        alert_div_y,
        w - 28.0 * scale,
        to_shell_color(theme.colors.border),
    );
    let alert_y = alert_div_y + 7.0 * scale;
    let alert_h = 24.0 * scale;
    canvas.draw_text(
        ShellRect::new(x + 14.0 * scale, alert_y, w * 0.40, alert_h),
        "Low Battery Alert",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    let alert_cfg = controller.preferences.battery_alert;
    let alert_options: [(&str, Option<u8>); 4] = [
        ("Off", None),
        ("10%", Some(10)),
        ("15%", Some(15)),
        ("20%", Some(20)),
    ];
    let pill_w = 48.0 * scale;
    let pill_gap = 5.0 * scale;
    let total_pills_w = pill_w * 4.0 + pill_gap * 3.0;
    let mut px = card.right() - 14.0 * scale - total_pills_w;
    for (label, value) in alert_options {
        let pr = ShellRect::new(px, alert_y, pill_w, alert_h);
        let active = match value {
            None => !alert_cfg.enabled,
            Some(pct) => alert_cfg.enabled && alert_cfg.threshold_percent == pct,
        };
        draw_mini_pill(canvas, pr, label, active, true, scale, theme);
        hits.push(HitRegion::new(
            pr,
            HitTarget::SelectBatteryAlertThreshold(value),
            true,
        ));
        px += pill_w + pill_gap;
    }

    let div_y = card.bottom() - 80.0 * scale;
    canvas.draw_hline(
        x + 14.0 * scale,
        div_y,
        w - 28.0 * scale,
        to_shell_color(theme.colors.border),
    );
    let startup_y = div_y + 8.0 * scale;
    let startup_label = if cfg!(windows) {
        "Start with Windows (tray)"
    } else {
        "Start at Login (tray)"
    };
    canvas.draw_text(
        ShellRect::new(
            x + 14.0 * scale,
            startup_y,
            w - toggle_w - 36.0 * scale,
            toggle_h,
        ),
        startup_label,
        13.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    let startup_rect = ShellRect::new(
        card.right() - toggle_w - 14.0 * scale,
        startup_y,
        toggle_w,
        toggle_h,
    );
    draw_toggle_pill(canvas, startup_rect, view.start_with_windows, scale, theme);
    hits.push(HitRegion::new(
        startup_rect,
        HitTarget::ToggleStartWithWindows,
        true,
    ));

    let update_div_y = card.bottom() - 42.0 * scale;
    canvas.draw_hline(
        x + 14.0 * scale,
        update_div_y,
        w - 28.0 * scale,
        to_shell_color(theme.colors.border),
    );
    let update_y = update_div_y + 7.0 * scale;
    let update_h = 26.0 * scale;
    let btn_label = "Check updates";
    let btn_font = 12.5 * scale;
    let btn_w = measure_native_text_width(btn_label, btn_font, false) + 24.0 * scale;
    let btn_rect = ShellRect::new(
        card.right() - btn_w - 14.0 * scale,
        update_y,
        btn_w,
        update_h,
    );
    draw_ghost_button(canvas, btn_rect, btn_label, btn_font, scale, theme, true);
    hits.push(HitRegion::new(btn_rect, HitTarget::CheckForUpdates, true));

    let (update_text, update_color) = match &controller.update_status {
        None => (
            "Updates: manual only".to_string(),
            theme.colors.text_tertiary,
        ),
        Some(UpdateStatus::UpToDate { current }) => {
            (format!("Up to date (v{current})"), theme.colors.success)
        }
        Some(UpdateStatus::UpdateAvailable { latest, .. }) => {
            (format!("Update v{latest} available"), theme.colors.accent)
        }
        Some(UpdateStatus::CheckFailed { .. }) => {
            ("Update check failed".to_string(), theme.colors.warning)
        }
    };
    canvas.draw_text(
        ShellRect::new(
            x + 14.0 * scale,
            update_y,
            (w - btn_w - 38.0 * scale).max(40.0 * scale),
            update_h,
        ),
        update_text,
        12.0 * scale,
        500,
        false,
        to_shell_color(update_color),
        TextAlign::Left,
        false,
    );

    card.bottom()
}

fn draw_toggle_pill(
    canvas: &mut Canvas,
    rect: ShellRect,
    on: bool,
    scale: f32,
    theme: &DesignTheme,
) {
    let (bg, bd, fg, label) = if on {
        (
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent),
            to_shell_color(theme.colors.accent),
            "ON",
        )
    } else {
        (
            to_shell_color(theme.colors.surface_muted),
            to_shell_color(theme.colors.border_strong),
            to_shell_color(theme.colors.text_tertiary),
            "OFF",
        )
    };
    canvas.fill_rounded_rect(rect, 6.0 * scale, bg);
    canvas.stroke_rounded_rect(rect, 6.0 * scale, 1.0, bd);
    canvas.draw_text(
        rect,
        label,
        12.0 * scale,
        600,
        false,
        fg,
        TextAlign::Center,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_v2_notice_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    badge: &str,
    title: &str,
    body: &str,
) -> f32 {
    let card_h = v2_notice_card_h(scale);
    let card = ShellRect::new(x, y, w, card_h);
    canvas.fill_rounded_rect(card, 9.0 * scale, ShellColor::rgba(255, 255, 255, 7));
    canvas.stroke_dashed_rounded_rect(
        card,
        9.0 * scale,
        1.0,
        5.0 * scale,
        4.0 * scale,
        ShellColor::rgba(255, 255, 255, 46),
    );
    let badge_rect = ShellRect::new(
        x + 12.0 * scale,
        y + 11.0 * scale,
        30.0 * scale,
        20.0 * scale,
    );
    canvas.fill_rounded_rect(
        badge_rect,
        4.0 * scale,
        to_shell_color(theme.colors.accent_bg),
    );
    canvas.stroke_rounded_rect(
        badge_rect,
        4.0 * scale,
        1.0,
        to_shell_color(theme.colors.accent_border),
    );
    canvas.draw_text(
        badge_rect,
        badge,
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.accent),
        TextAlign::Center,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            badge_rect.right() + 8.0 * scale,
            y + 10.0 * scale,
            w - 62.0 * scale,
            22.0 * scale,
        ),
        title,
        13.5 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.draw_text(
        ShellRect::new(
            x + 12.0 * scale,
            y + 36.0 * scale,
            w - 24.0 * scale,
            44.0 * scale,
        ),
        body,
        12.0 * scale,
        400,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        true,
    );
    card.bottom()
}

fn draw_commit_bar(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    device: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) {
    canvas.fill_rect(rect, to_shell_color(theme.colors.rail));
    canvas.draw_hline(rect.x, rect.y, rect.w, to_shell_color(theme.colors.border));

    let dot_col = to_shell_color(device.panel.commit_bar.accent_color(theme));
    let status = device
        .panel
        .commit_bar
        .status_message(device.panel.last_backup_label.as_deref());

    canvas.fill_circle(
        rect.x + 18.0 * scale,
        rect.y + rect.h * 0.5,
        4.0 * scale,
        dot_col,
    );

    if matches!(device.panel.commit_bar, CommitBarState::DirectWrite) {
        canvas.draw_text(
            ShellRect::new(
                rect.x + 30.0 * scale,
                rect.y,
                rect.w - 154.0 * scale,
                rect.h,
            ),
            status,
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
        canvas.draw_text(
            ShellRect::new(rect.right() - 124.0 * scale, rect.y, 108.0 * scale, rect.h),
            "Zero telemetry",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Right,
            false,
        );
        return;
    }

    let primary_label = device.panel.commit_bar.primary_button_label();
    let can_write = device.panel.commit_bar.can_write();
    let can_revert = device.panel.commit_bar.can_revert();

    let btn_h = 30.0 * scale;
    let btn_y = rect.y + (rect.h - btn_h) * 0.5;
    let primary_w = measure_native_text_width(primary_label, 12.5 * scale, false) + 28.0 * scale;
    let primary_rect = ShellRect::new(
        rect.right() - primary_w - 16.0 * scale,
        btn_y,
        primary_w,
        btn_h,
    );
    draw_primary_button(
        canvas,
        primary_rect,
        primary_label,
        12.5 * scale,
        scale,
        theme,
        can_write,
    );
    hits.push(HitRegion::new(
        primary_rect,
        HitTarget::CommitOnboard,
        can_write,
    ));

    let mut status_right = primary_rect.x - 14.0 * scale;
    if can_revert {
        let rev_w = measure_native_text_width("Revert", 12.5 * scale, false) + 24.0 * scale;
        let rev_rect = ShellRect::new(primary_rect.x - rev_w - 8.0 * scale, btn_y, rev_w, btn_h);
        draw_ghost_button(canvas, rev_rect, "Revert", 12.5 * scale, scale, theme, true);
        hits.push(HitRegion::new(rev_rect, HitTarget::RevertChanges, true));
        status_right = rev_rect.x - 12.0 * scale;
    }

    canvas.draw_text(
        ShellRect::new(
            rect.x + 30.0 * scale,
            rect.y,
            (status_right - rect.x - 30.0 * scale).max(60.0),
            rect.h,
        ),
        status,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        false,
    );
}

fn draw_empty_workspace(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    hits: &mut Vec<HitRegion>,
) {
    let cw = (440.0 * scale).min(rect.w - 40.0 * scale);
    let ch = 168.0 * scale;
    let card = ShellRect::new(
        rect.x + (rect.w - cw) * 0.5,
        rect.y + (rect.h - ch) * 0.5,
        cw,
        ch,
    );
    draw_card_frame(canvas, card, scale, theme);
    canvas.draw_text(
        ShellRect::new(
            card.x + 24.0 * scale,
            card.y + 22.0 * scale,
            card.w - 48.0 * scale,
            26.0 * scale,
        ),
        "No supported Logitech G devices connected",
        15.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Center,
        false,
    );
    canvas.draw_text(
        ShellRect::new(card.x + 24.0 * scale, card.y + 54.0 * scale, card.w - 48.0 * scale, 42.0 * scale),
        "Connect a device via USB or LIGHTSPEED receiver, or run Import G HUB to preview local profiles.",
        12.0 * scale,
        400,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Center,
        true,
    );
    let btn_y = card.bottom() - 48.0 * scale;
    let rescan = ShellRect::new(
        card.x + card.w * 0.5 - 118.0 * scale,
        btn_y,
        110.0 * scale,
        30.0 * scale,
    );
    let import = ShellRect::new(
        card.x + card.w * 0.5 + 8.0 * scale,
        btn_y,
        110.0 * scale,
        30.0 * scale,
    );
    draw_primary_button(
        canvas,
        rescan,
        "Rescan HID",
        12.0 * scale,
        scale,
        theme,
        true,
    );
    draw_ghost_button(
        canvas,
        import,
        "Import G HUB",
        12.0 * scale,
        scale,
        theme,
        true,
    );
    hits.push(HitRegion::new(rescan, HitTarget::RescanDevices, true));
    hits.push(HitRegion::new(import, HitTarget::OpenImportModal, true));
}

#[allow(clippy::too_many_arguments)]
fn draw_import_modal(
    canvas: &mut Canvas,
    width: f32,
    height: f32,
    scale: f32,
    theme: &DesignTheme,
    modal: &ImportModalState,
    hits: &mut Vec<HitRegion>,
) {
    canvas.fill_rect(
        ShellRect::new(0.0, 0.0, width, height),
        ShellColor::rgba(7, 9, 13, 198),
    );

    let mw = (IMPORT_MODAL_MAX_WIDTH * scale).min(width - 40.0 * scale);
    let mh = (500.0 * scale).min(height - 48.0 * scale);
    let card = ShellRect::new((width - mw) * 0.5, (height - mh) * 0.5, mw, mh);

    canvas.fill_rounded_rect(
        ShellRect::new(card.x, card.y + 10.0 * scale, card.w, card.h),
        12.0 * scale,
        ShellColor::rgba(0, 0, 0, 145),
    );
    canvas.fill_rounded_rect(card, 12.0 * scale, to_shell_color(theme.colors.surface));
    canvas.stroke_rounded_rect(card, 12.0 * scale, 1.0, ShellColor::rgba(255, 255, 255, 36));

    let pad = 20.0 * scale;
    let inner_w = card.w - pad * 2.0;

    let headline = modal.preview.as_ref().map_or_else(
        || "Import Logitech G HUB settings.db".to_string(),
        |p| p.headline.clone(),
    );
    let close_w = 98.0 * scale;
    let close_rect = ShellRect::new(
        card.right() - pad - close_w,
        card.y + 17.0 * scale,
        close_w,
        26.0 * scale,
    );
    let badge_label = "Read-only SQLite";
    let badge_w = measure_native_text_width(badge_label, 12.0 * scale, false) + 20.0 * scale;
    let badge_rect = ShellRect::new(
        close_rect.x - 10.0 * scale - badge_w,
        card.y + 19.0 * scale,
        badge_w,
        22.0 * scale,
    );
    canvas.draw_text(
        ShellRect::new(
            card.x + pad,
            card.y + 16.0 * scale,
            (badge_rect.x - (card.x + pad) - 12.0 * scale).max(80.0 * scale),
            28.0 * scale,
        ),
        headline,
        18.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    canvas.fill_rounded_rect(
        badge_rect,
        6.0 * scale,
        to_shell_color(theme.colors.accent_bg),
    );
    canvas.stroke_rounded_rect(
        badge_rect,
        6.0 * scale,
        1.0,
        to_shell_color(theme.colors.accent_border),
    );
    canvas.draw_text(
        badge_rect,
        badge_label,
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.accent),
        TextAlign::Center,
        false,
    );
    draw_ghost_button(
        canvas,
        close_rect,
        "← Back",
        12.0 * scale,
        scale,
        theme,
        true,
    );
    hits.push(HitRegion::new(
        close_rect,
        HitTarget::CloseImportModal,
        true,
    ));

    let mut cy = card.y + 54.0 * scale;
    canvas.draw_hline(card.x, cy, card.w, to_shell_color(theme.colors.border));
    cy += 12.0 * scale;

    if let Some(preview) = &modal.preview {
        let src_h = 54.0 * scale;
        let src = ShellRect::new(card.x + pad, cy, inner_w, src_h);
        canvas.fill_rounded_rect(src, 8.0 * scale, to_shell_color(theme.colors.input_well));
        canvas.stroke_rounded_rect(src, 8.0 * scale, 1.0, to_shell_color(theme.colors.border));
        let browse_w = 68.0 * scale;
        let browse = ShellRect::new(
            src.right() - 12.0 * scale - browse_w,
            src.y + 13.0 * scale,
            browse_w,
            26.0 * scale,
        );
        let untouched_label = "File untouched";
        let untouched_w =
            measure_native_text_width(untouched_label, 12.0 * scale, false) + 20.0 * scale;
        let untouched = ShellRect::new(
            browse.x - 8.0 * scale - untouched_w,
            src.y + 15.0 * scale,
            untouched_w,
            22.0 * scale,
        );
        let src_text_w = (untouched.x - (src.x + 12.0 * scale) - 10.0 * scale).max(80.0 * scale);
        canvas.draw_text(
            ShellRect::new(
                src.x + 12.0 * scale,
                src.y + 7.0 * scale,
                src_text_w,
                16.0 * scale,
            ),
            "Detected local SQLite database (opened read-only)",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
        let kb = preview.source_bytes / 1024;
        canvas.draw_text(
            ShellRect::new(
                src.x + 12.0 * scale,
                src.y + 26.0 * scale,
                src_text_w,
                18.0 * scale,
            ),
            format!("{} ({kb} KB)", preview.source_label),
            12.0 * scale,
            500,
            true,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
            false,
        );
        canvas.fill_rounded_rect(
            untouched,
            6.0 * scale,
            to_shell_color(theme.colors.success_bg),
        );
        canvas.stroke_rounded_rect(
            untouched,
            6.0 * scale,
            1.0,
            to_shell_color(theme.colors.success_border),
        );
        canvas.draw_text(
            untouched,
            untouched_label,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.success),
            TextAlign::Center,
            false,
        );
        draw_ghost_button(
            canvas,
            browse,
            "Browse...",
            12.0 * scale,
            scale,
            theme,
            true,
        );
        hits.push(HitRegion::new(browse, HitTarget::BrowseImportFile, true));
        cy = src.bottom() + 10.0 * scale;

        for warning in &preview.warnings {
            let (bg, border, fg) = match warning.severity {
                BannerSeverity::Warning => (
                    to_shell_color(theme.colors.warning_bg),
                    to_shell_color(theme.colors.warning_border),
                    to_shell_color(theme.colors.warning_ink),
                ),
                BannerSeverity::Error => (
                    to_shell_color(theme.colors.danger_bg),
                    to_shell_color(theme.colors.danger_border),
                    to_shell_color(theme.colors.danger),
                ),
                BannerSeverity::Info => (
                    ShellColor::rgba(255, 255, 255, 7),
                    to_shell_color(theme.colors.border),
                    to_shell_color(theme.colors.text_secondary),
                ),
            };
            let warning_text = format!("{} · {}", warning.title, warning.detail);
            let wraps = measure_native_text_width(&warning_text, 12.0 * scale, false)
                > (inner_w - 24.0 * scale);
            let wh = if wraps { 44.0 * scale } else { 32.0 * scale };
            let wr = ShellRect::new(card.x + pad, cy, inner_w, wh);
            canvas.fill_rounded_rect(wr, 7.0 * scale, bg);
            canvas.stroke_rounded_rect(wr, 7.0 * scale, 1.0, border);
            let ty = if wraps { wr.y + 6.0 * scale } else { wr.y };
            let th = if wraps { wh - 10.0 * scale } else { wh };
            canvas.draw_text(
                ShellRect::new(wr.x + 12.0 * scale, ty, wr.w - 24.0 * scale, th),
                warning_text,
                12.0 * scale,
                500,
                false,
                fg,
                TextAlign::Left,
                wraps,
            );
            cy = wr.bottom() + 8.0 * scale;
        }

        for (idx, row) in preview.rows.iter().enumerate() {
            if cy + 54.0 * scale > card.bottom() - 64.0 * scale {
                break;
            }
            let checked = modal.selected_rows.get(idx).copied().unwrap_or(false);
            let rr = ShellRect::new(card.x + pad, cy, inner_w, 50.0 * scale);
            canvas.fill_rounded_rect(rr, 9.0 * scale, to_shell_color(theme.colors.surface_muted));
            canvas.stroke_rounded_rect(
                rr,
                9.0 * scale,
                1.0,
                if checked {
                    to_shell_color(theme.colors.accent_border)
                } else {
                    to_shell_color(theme.colors.border)
                },
            );
            let cb = ShellRect::new(
                rr.x + 12.0 * scale,
                rr.y + 16.0 * scale,
                18.0 * scale,
                18.0 * scale,
            );
            if checked {
                canvas.fill_rounded_rect(cb, 4.0 * scale, to_shell_color(theme.colors.accent));
                canvas.draw_text(
                    cb,
                    "✓",
                    12.0 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.accent_ink),
                    TextAlign::Center,
                    false,
                );
            } else {
                canvas.fill_rounded_rect(cb, 4.0 * scale, to_shell_color(theme.colors.input_well));
                canvas.stroke_rounded_rect(
                    cb,
                    4.0 * scale,
                    1.0,
                    to_shell_color(theme.colors.border_strong),
                );
            }
            canvas.draw_text(
                ShellRect::new(
                    cb.right() + 10.0 * scale,
                    rr.y + 6.0 * scale,
                    rr.w * 0.50,
                    18.0 * scale,
                ),
                row.profile_name.clone(),
                12.5 * scale,
                600,
                false,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Left,
                false,
            );
            canvas.draw_text(
                ShellRect::new(
                    cb.right() + 10.0 * scale,
                    rr.y + 26.0 * scale,
                    rr.w - 190.0 * scale,
                    16.0 * scale,
                ),
                format!("Slot {} · {}", row.slot + 1, row.summary_badge),
                12.0 * scale,
                500,
                true,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Left,
                false,
            );
            let dtag_w =
                measure_native_text_width(&row.device_name, 12.0 * scale, false) + 18.0 * scale;
            let dtag = ShellRect::new(
                rr.right() - dtag_w - 12.0 * scale,
                rr.y + 14.0 * scale,
                dtag_w,
                21.0 * scale,
            );
            canvas.fill_rounded_rect(dtag, 5.0 * scale, to_shell_color(theme.colors.accent_bg));
            canvas.stroke_rounded_rect(
                dtag,
                5.0 * scale,
                1.0,
                to_shell_color(theme.colors.accent_border),
            );
            canvas.draw_text(
                dtag,
                row.device_name.clone(),
                12.0 * scale,
                600,
                false,
                to_shell_color(theme.colors.accent),
                TextAlign::Center,
                false,
            );
            hits.push(HitRegion::new(
                rr,
                HitTarget::ToggleImportRow(idx),
                !modal.is_read_only,
            ));
            cy = rr.bottom() + 8.0 * scale;
        }
    } else if let ImportModalPhase::NoFileFound { default_path } = &modal.phase {
        let box_rect = ShellRect::new(card.x + pad, cy + 40.0 * scale, inner_w, 120.0 * scale);
        draw_card_frame(canvas, box_rect, scale, theme);
        canvas.draw_text(
            ShellRect::new(
                box_rect.x + 20.0 * scale,
                box_rect.y + 24.0 * scale,
                box_rect.w - 40.0 * scale,
                22.0 * scale,
            ),
            "No Logitech G HUB settings.db found at default path",
            13.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Center,
            false,
        );
        canvas.draw_text(
            ShellRect::new(
                box_rect.x + 20.0 * scale,
                box_rect.y + 52.0 * scale,
                box_rect.w - 40.0 * scale,
                40.0 * scale,
            ),
            default_path.clone(),
            12.0 * scale,
            500,
            true,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Center,
            true,
        );
    } else if let Some(err) = &modal.error_banner {
        let er = ShellRect::new(card.x + pad, cy + 20.0 * scale, inner_w, 72.0 * scale);
        canvas.fill_rounded_rect(er, 8.0 * scale, to_shell_color(theme.colors.danger_bg));
        canvas.stroke_rounded_rect(
            er,
            8.0 * scale,
            1.0,
            to_shell_color(theme.colors.danger_border),
        );
        canvas.draw_text(
            ShellRect::new(
                er.x + 14.0 * scale,
                er.y + 12.0 * scale,
                er.w - 28.0 * scale,
                18.0 * scale,
            ),
            err.title.clone(),
            12.5 * scale,
            600,
            false,
            to_shell_color(theme.colors.danger),
            TextAlign::Left,
            false,
        );
        canvas.draw_text(
            ShellRect::new(
                er.x + 14.0 * scale,
                er.y + 34.0 * scale,
                er.w - 28.0 * scale,
                28.0 * scale,
            ),
            err.detail.clone(),
            12.0 * scale,
            400,
            true,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
            true,
        );
    }

    let footer_h = 54.0 * scale;
    let footer = ShellRect::new(card.x, card.bottom() - footer_h, card.w, footer_h);
    canvas.fill_rect(footer, to_shell_color(theme.colors.rail));
    canvas.draw_hline(
        footer.x,
        footer.y,
        footer.w,
        to_shell_color(theme.colors.border),
    );

    let cta_label = modal.primary_cta_label();
    let cta_w = measure_native_text_width(&cta_label, 12.5 * scale, false) + 28.0 * scale;
    let cta_rect = ShellRect::new(
        footer.right() - cta_w - pad,
        footer.y + (footer_h - 32.0 * scale) * 0.5,
        cta_w,
        32.0 * scale,
    );
    let cta_enabled = match modal.phase {
        ImportModalPhase::PreviewReady => modal.can_import(),
        ImportModalPhase::NoFileFound { .. }
        | ImportModalPhase::Error { .. }
        | ImportModalPhase::Complete { .. } => true,
        ImportModalPhase::Importing => false,
    };
    draw_primary_button(
        canvas,
        cta_rect,
        &cta_label,
        12.0 * scale,
        scale,
        theme,
        cta_enabled,
    );
    hits.push(HitRegion::new(
        cta_rect,
        HitTarget::ExecuteImport,
        cta_enabled,
    ));

    let dot_color = if modal.is_read_only {
        to_shell_color(theme.colors.warning)
    } else {
        to_shell_color(theme.colors.success)
    };
    canvas.fill_circle(
        footer.x + pad + 4.0 * scale,
        footer.y + footer_h * 0.5,
        3.8 * scale,
        dot_color,
    );
    canvas.draw_text(
        ShellRect::new(
            footer.x + pad + 14.0 * scale,
            footer.y,
            (cta_rect.x - footer.x - pad - 24.0 * scale).max(60.0),
            footer_h,
        ),
        modal.footer_message(),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        false,
    );
}

/// Renders the compact `352 px` Windows System Tray popover flyout.
#[must_use]
pub fn render_tray_popover(
    controller: &WorkbenchController,
    width: u32,
    height: u32,
    metrics: HostMetrics,
) -> (RenderedFrame, Vec<HitRegion>) {
    let theme = &controller.theme;
    let scale = metrics.dpi_scale.clamp(0.75, 2.5);
    let tray = controller.tray_popover_view(metrics.memory_mb);

    let mut canvas = Canvas::new(width, height, to_shell_color(theme.colors.surface));
    let mut hits = Vec::with_capacity(24);
    let w = width as f32;
    let h = height as f32;

    canvas.stroke_rounded_rect(
        ShellRect::new(0.5, 0.5, w - 1.0, h - 1.0),
        12.0 * scale,
        1.0,
        ShellColor::rgba(255, 255, 255, 34),
    );

    let header_h = 44.0 * scale;
    let mark = ShellRect::new(
        14.0 * scale,
        (header_h - 18.0 * scale) * 0.5,
        18.0 * scale,
        18.0 * scale,
    );
    canvas.draw_app_mark(mark, scale);
    canvas.draw_text(
        ShellRect::new(mark.right() + 8.0 * scale, 0.0, 120.0 * scale, header_h),
        tray.title,
        13.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    let st_w = measure_native_text_width(&tray.status_label, 12.0 * scale, false) + 20.0 * scale;
    let st_rect = ShellRect::new(
        w - st_w - 14.0 * scale,
        (header_h - 22.0 * scale) * 0.5,
        st_w,
        22.0 * scale,
    );
    let (st_bg, st_bd) = if tray.has_read_only_device {
        (
            to_shell_color(theme.colors.warning_bg),
            to_shell_color(theme.colors.warning_border),
        )
    } else {
        (
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
        )
    };
    canvas.fill_rounded_rect(st_rect, 6.0 * scale, st_bg);
    canvas.stroke_rounded_rect(st_rect, 6.0 * scale, 1.0, st_bd);
    canvas.draw_text(
        st_rect,
        tray.status_label,
        12.0 * scale,
        600,
        false,
        to_shell_color(tray.status_color),
        TextAlign::Center,
        false,
    );
    canvas.draw_hline(0.0, header_h, w, to_shell_color(theme.colors.border));

    let mut cy = header_h + 10.0 * scale;
    let pad = 12.0 * scale;
    let rw = w - pad * 2.0;

    for row in &tray.rows {
        let row_h = match row.kind {
            DeviceKind::Mouse => 94.0 * scale,
            DeviceKind::Keyboard => 58.0 * scale,
            DeviceKind::Headset => 38.0 * scale,
        };
        let rr = ShellRect::new(pad, cy, rw, row_h);
        canvas.fill_rounded_rect(rr, 8.0 * scale, ShellColor::rgba(255, 255, 255, 9));
        canvas.stroke_rounded_rect(rr, 8.0 * scale, 1.0, to_shell_color(theme.colors.border));

        let title_str = match &row.active_slot_name {
            Some(slot_name) => format!("{} · {}", row.short_name, slot_name),
            None => row.short_name.clone(),
        };
        canvas.draw_text(
            ShellRect::new(
                rr.x + 10.0 * scale,
                rr.y + 7.0 * scale,
                rr.w - 94.0 * scale,
                18.0 * scale,
            ),
            title_str,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
            false,
        );
        canvas.draw_numeric_text(
            ShellRect::new(
                rr.right() - 90.0 * scale,
                rr.y + 7.0 * scale,
                80.0 * scale,
                18.0 * scale,
            ),
            row.status_label.clone(),
            12.0 * scale,
            600,
            to_shell_color(row.status_color),
            TextAlign::Right,
        );

        let alpha_mult = if row.controls_enabled { 255 } else { 115 };
        match row.kind {
            DeviceKind::Mouse => {
                let mut dx = rr.x + 10.0 * scale;
                let dy = rr.y + 30.0 * scale;
                let dh = 26.0 * scale;
                let dw = ((rr.w - 20.0 * scale - 18.0 * scale)
                    / row.dpi_stages.len().max(1) as f32)
                    .min(72.0 * scale);
                for &(idx, dpi) in &row.dpi_stages {
                    let dr = ShellRect::new(dx, dy, dw, dh);
                    let active = row.active_dpi_stage == Some(idx);
                    canvas.fill_rounded_rect(
                        dr,
                        6.0 * scale,
                        if active {
                            to_shell_color(theme.colors.accent_bg).mul_alpha_u8(alpha_mult)
                        } else {
                            to_shell_color(theme.colors.surface_muted).mul_alpha_u8(alpha_mult)
                        },
                    );
                    canvas.stroke_rounded_rect(
                        dr,
                        6.0 * scale,
                        1.0,
                        if active {
                            to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
                        } else {
                            to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult)
                        },
                    );
                    canvas.fill_circle(
                        dr.x + 10.0 * scale,
                        dr.y + dh * 0.5,
                        2.8 * scale,
                        stage_color(idx).mul_alpha_u8(alpha_mult),
                    );
                    canvas.draw_numeric_text(
                        ShellRect::new(dr.x + 16.0 * scale, dr.y, dr.w - 20.0 * scale, dh),
                        format!("{dpi}"),
                        12.0 * scale,
                        600,
                        to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
                        TextAlign::Center,
                    );
                    hits.push(HitRegion::new(
                        dr,
                        HitTarget::TraySelectDpi {
                            device_id: row.device_id.clone(),
                            stage_index: idx,
                        },
                        row.controls_enabled,
                    ));
                    dx += dw + 6.0 * scale;
                }

                let mut sx = rr.x + 10.0 * scale;
                let sy = rr.y + 62.0 * scale;
                let sh = 24.0 * scale;
                for (slot, label) in &row.slot_labels {
                    let sw = 58.0 * scale;
                    let sr = ShellRect::new(sx, sy, sw, sh);
                    let active = row.active_slot == Some(*slot);
                    canvas.fill_rounded_rect(
                        sr,
                        6.0 * scale,
                        if active {
                            to_shell_color(theme.colors.accent_bg).mul_alpha_u8(alpha_mult)
                        } else {
                            to_shell_color(theme.colors.surface_muted).mul_alpha_u8(alpha_mult)
                        },
                    );
                    canvas.stroke_rounded_rect(
                        sr,
                        6.0 * scale,
                        1.0,
                        if active {
                            to_shell_color(theme.colors.accent_border).mul_alpha_u8(alpha_mult)
                        } else {
                            to_shell_color(theme.colors.border).mul_alpha_u8(alpha_mult)
                        },
                    );
                    canvas.draw_text(
                        sr,
                        label.clone(),
                        12.0 * scale,
                        600,
                        false,
                        if active {
                            to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult)
                        } else {
                            to_shell_color(theme.colors.text_secondary).mul_alpha_u8(alpha_mult)
                        },
                        TextAlign::Center,
                        false,
                    );
                    hits.push(HitRegion::new(
                        sr,
                        HitTarget::TraySelectSlot {
                            device_id: row.device_id.clone(),
                            slot: *slot,
                        },
                        row.controls_enabled,
                    ));
                    sx += sw + 6.0 * scale;
                }
            }
            DeviceKind::Keyboard => {
                let rgb_txt = match (row.rgb_enabled, row.rgb_brightness) {
                    (Some(true), Some(b)) => format!("{} · RGB {b}%", row.connection_mode),
                    _ => format!("{} · RGB Off", row.connection_mode),
                };
                canvas.draw_text(
                    ShellRect::new(
                        rr.x + 10.0 * scale,
                        rr.y + 29.0 * scale,
                        rr.w - 94.0 * scale,
                        20.0 * scale,
                    ),
                    rgb_txt,
                    12.0 * scale,
                    500,
                    false,
                    to_shell_color(theme.colors.text_secondary),
                    TextAlign::Left,
                    false,
                );
                if let Some(toggle_lbl) = row.rgb_toggle_label {
                    let tb = ShellRect::new(
                        rr.right() - 78.0 * scale,
                        rr.y + 27.0 * scale,
                        68.0 * scale,
                        24.0 * scale,
                    );
                    draw_ghost_button(
                        &mut canvas,
                        tb,
                        toggle_lbl,
                        12.0 * scale,
                        scale,
                        theme,
                        row.controls_enabled,
                    );
                    hits.push(HitRegion::new(
                        tb,
                        HitTarget::TrayToggleRgb {
                            device_id: row.device_id.clone(),
                        },
                        row.controls_enabled,
                    ));
                }
            }
            DeviceKind::Headset => {}
        }
        cy = rr.bottom() + 8.0 * scale;
    }

    let footer_h = 48.0 * scale;
    let footer = ShellRect::new(0.0, h - footer_h, w, footer_h);
    canvas.fill_rect(footer, ShellColor::rgba(0, 0, 0, 62));
    canvas.draw_hline(0.0, footer.y, w, to_shell_color(theme.colors.border));

    let open_rect = ShellRect::new(
        10.0 * scale,
        footer.y + 9.0 * scale,
        134.0 * scale,
        30.0 * scale,
    );
    let import_rect = ShellRect::new(
        w - 122.0 * scale,
        footer.y + 9.0 * scale,
        60.0 * scale,
        30.0 * scale,
    );
    let quit_rect = ShellRect::new(
        w - 56.0 * scale,
        footer.y + 9.0 * scale,
        46.0 * scale,
        30.0 * scale,
    );
    draw_primary_button(
        &mut canvas,
        open_rect,
        tray.open_label,
        12.0 * scale,
        scale,
        theme,
        true,
    );
    draw_ghost_button(
        &mut canvas,
        import_rect,
        tray.import_label,
        12.0 * scale,
        scale,
        theme,
        true,
    );
    draw_ghost_button(
        &mut canvas,
        quit_rect,
        tray.quit_label,
        12.0 * scale,
        scale,
        theme,
        true,
    );
    hits.push(HitRegion::new(open_rect, HitTarget::TrayOpenMain, true));
    hits.push(HitRegion::new(import_rect, HitTarget::TrayOpenImport, true));
    hits.push(HitRegion::new(quit_rect, HitTarget::TrayQuit, true));

    (
        RenderedFrame {
            framebuffer: canvas.fb,
            texts: canvas.texts,
            title: "LibreGHub Tray".to_string(),
        },
        hits,
    )
}

fn draw_scrollbar_thumb(
    canvas: &mut Canvas,
    track: ShellRect,
    scroll_px: f32,
    visible_h: f32,
    content_h: f32,
    scale: f32,
    theme: &DesignTheme,
) {
    if content_h <= visible_h || track.h <= 8.0 {
        return;
    }
    let ratio = (visible_h / content_h).clamp(0.08, 1.0);
    let thumb_h = (track.h * ratio).max(24.0 * scale).min(track.h);
    let max_scroll = (content_h - visible_h).max(1.0);
    let max_thumb_y = (track.h - thumb_h).max(0.0);
    let thumb_y = track.y + (scroll_px / max_scroll).clamp(0.0, 1.0) * max_thumb_y;
    canvas.fill_rounded_rect(
        ShellRect::new(track.x, thumb_y, track.w, thumb_h),
        track.w * 0.5,
        to_shell_color(theme.colors.text_tertiary).with_alpha(120),
    );
}

fn draw_card_frame(canvas: &mut Canvas, rect: ShellRect, scale: f32, theme: &DesignTheme) {
    canvas.fill_rounded_rect(rect, 10.0 * scale, to_shell_color(theme.colors.surface));
    canvas.stroke_rounded_rect(rect, 10.0 * scale, 1.0, to_shell_color(theme.colors.border));
}

fn draw_slider(
    canvas: &mut Canvas,
    track: ShellRect,
    ratio: f32,
    scale: f32,
    theme: &DesignTheme,
    enabled: bool,
) {
    let r = track.h * 0.5;
    let alpha_mult = if enabled { 255 } else { 115 };
    canvas.fill_rounded_rect(
        track,
        r,
        to_shell_color(theme.colors.surface_raised).mul_alpha_u8(alpha_mult),
    );
    let fill_w = (track.w * ratio.clamp(0.0, 1.0)).max(track.h);
    let accent = to_shell_color(theme.colors.accent).mul_alpha_u8(alpha_mult);
    canvas.fill_rounded_rect(ShellRect::new(track.x, track.y, fill_w, track.h), r, accent);
    let thumb_x = track.x + track.w * ratio.clamp(0.0, 1.0);
    let thumb_y = track.y + r;
    canvas.fill_circle(thumb_x, thumb_y, 7.5 * scale, accent);
    canvas.fill_circle(
        thumb_x,
        thumb_y,
        3.0 * scale,
        to_shell_color(theme.colors.accent_ink).mul_alpha_u8(alpha_mult),
    );
}

fn draw_numeric_readout(
    canvas: &mut Canvas,
    rect: ShellRect,
    text: &str,
    scale: f32,
    theme: &DesignTheme,
    enabled: bool,
) {
    let alpha_mult = if enabled { 255 } else { 115 };
    canvas.fill_rounded_rect(
        rect,
        7.0 * scale,
        to_shell_color(theme.colors.input_well).mul_alpha_u8(alpha_mult),
    );
    canvas.stroke_rounded_rect(
        rect,
        7.0 * scale,
        1.0,
        to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult),
    );
    canvas.draw_mono_numeric_text(
        ShellRect::new(rect.x + 8.0 * scale, rect.y, rect.w - 16.0 * scale, rect.h),
        text,
        13.0 * scale,
        700,
        to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
        TextAlign::Right,
    );
}

fn draw_primary_button(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    size_px: f32,
    scale: f32,
    theme: &DesignTheme,
    enabled: bool,
) {
    if enabled {
        canvas.fill_rounded_rect(rect, 8.0 * scale, to_shell_color(theme.colors.accent));
        canvas.draw_text(
            rect,
            label,
            size_px,
            700,
            false,
            to_shell_color(theme.colors.accent_ink),
            TextAlign::Center,
            false,
        );
    } else {
        canvas.fill_rounded_rect(
            rect,
            8.0 * scale,
            to_shell_color(theme.colors.surface_muted),
        );
        canvas.stroke_rounded_rect(rect, 8.0 * scale, 1.0, to_shell_color(theme.colors.border));
        canvas.draw_text(
            rect,
            label,
            size_px,
            600,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Center,
            false,
        );
    }
}

fn draw_ghost_button(
    canvas: &mut Canvas,
    rect: ShellRect,
    label: &str,
    size_px: f32,
    scale: f32,
    theme: &DesignTheme,
    enabled: bool,
) {
    let alpha_mult = if enabled { 255 } else { 115 };
    canvas.fill_rounded_rect(
        rect,
        6.0 * scale,
        to_shell_color(theme.colors.surface_muted).mul_alpha_u8(alpha_mult),
    );
    canvas.stroke_rounded_rect(
        rect,
        6.0 * scale,
        1.0,
        to_shell_color(theme.colors.border_strong).mul_alpha_u8(alpha_mult),
    );
    canvas.draw_text(
        rect,
        label,
        size_px,
        600,
        false,
        to_shell_color(theme.colors.text_primary).mul_alpha_u8(alpha_mult),
        TextAlign::Center,
        false,
    );
}

fn intersect_rect(a: ShellRect, b: ShellRect) -> Option<ShellRect> {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = a.right().min(b.right());
    let y1 = a.bottom().min(b.bottom());
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some(ShellRect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

trait MulAlphaU8 {
    fn mul_alpha_u8(self, factor: u8) -> ShellColor;
}

impl MulAlphaU8 for ShellColor {
    #[inline]
    fn mul_alpha_u8(self, factor: u8) -> ShellColor {
        let a = ((u16::from(self.a) * u16::from(factor)) / 255) as u8;
        ShellColor::rgba(self.r, self.g, self.b, a)
    }
}
