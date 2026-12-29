//! Nocturne Rail + Hero shell renderer delegating screen bodies to focused modules.

use domain::{DeviceKind, LightingEffect};
use ui::{BannerSeverity, Route, SafetyBanner, StudioTab};
use win32_shell::{HostMetrics, RenderedFrame, ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::WorkbenchController;
use crate::workbench::controller_parity::battery_badge_for_device;
use crate::workbench::home_renderer::render_home;
use crate::workbench::layout::{
    HitRegion, HitTarget, ScrollBounds, BOTTOM_BAR_HEIGHT, CONTENT_MAX_WIDTH, RAIL_COLLAPSED_WIDTH,
    RAIL_EXPANDED_WIDTH, READ_ONLY_BANNER_HEIGHT, TOP_BAR_HEIGHT,
};
use crate::workbench::overlays_renderer::{render_import_modal, render_quick_find_overlay};
use crate::workbench::settings_renderer::{render_automation, render_settings};
use crate::workbench::studio_renderer::render_device_studio;
pub use crate::workbench::tray_renderer::{desired_tray_height, render_tray_popover};
use crate::workbench::widgets::{
    connection_word, draw_badge_pill, draw_icon_bolt, draw_icon_gear, draw_icon_grid,
    draw_icon_home, draw_icon_search, draw_icon_sidebar, draw_icon_tray, draw_keycap,
    draw_nocturne_brand_mark, draw_primary_cta, draw_secondary_pill, measure_pill_width,
    measure_ui_text, short_device_name,
};

/// Renders the complete Nocturne desktop window into a framebuffer + text commands + hit map.
pub fn render_main_window(
    ctrl: &WorkbenchController,
    width: u32,
    height: u32,
    metrics: HostMetrics,
) -> (RenderedFrame, Vec<HitRegion>) {
    let scale = metrics.dpi_scale.clamp(1.0, 2.5);
    let theme = &ctrl.theme;
    let w = width as f32;
    let h = height as f32;
    let mut canvas = Canvas::new(width, height, to_shell_color(theme.colors.canvas));
    let mut hits = Vec::new();

    let accent = active_shell_accent(ctrl);
    canvas.fill_radial_glow(w * 0.84, h * 0.08, 560.0 * scale, accent.with_alpha(34));
    canvas.fill_radial_glow(
        w * 0.22,
        0.0,
        440.0 * scale,
        to_shell_color(theme.colors.accent).with_alpha(16),
    );

    let any_ro = ctrl.has_any_read_only();
    let banner_h = if any_ro {
        READ_ONLY_BANNER_HEIGHT * scale
    } else {
        0.0
    };
    if any_ro {
        let strip = ShellRect::new(0.0, 0.0, w, banner_h);
        canvas.fill_rect(strip, to_shell_color(theme.colors.warning_bg));
        canvas.draw_hline(
            0.0,
            banner_h - 1.0,
            w,
            to_shell_color(theme.colors.warning_border),
        );
        let dot_x = 22.0 * scale;
        let dot_y = banner_h * 0.5;
        canvas.fill_circle(
            dot_x,
            dot_y,
            (4.0 * scale).max(2.8),
            to_shell_color(theme.colors.warning),
        );
        let badge_lbl = ui::StudioProfileBarState::ZERO_BRICK_GUARD_BADGE;
        let badge_w = measure_pill_width(badge_lbl, 12.0 * scale, 11.0 * scale, false);
        let badge_rect = ShellRect::new(
            w - 22.0 * scale - badge_w,
            (banner_h - 24.0 * scale) * 0.5,
            badge_w,
            24.0 * scale,
        );
        draw_badge_pill(
            &mut canvas,
            badge_rect,
            badge_lbl,
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
            None,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                dot_x + 14.0 * scale,
                0.0,
                (badge_rect.x - dot_x - 28.0 * scale).max(120.0 * scale),
                banner_h,
            ),
            ui::StudioProfileBarState::FLASH_READ_ONLY_BANNER_DETAIL,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.warning_ink),
            TextAlign::Left,
        );
    }

    let rail_w = (if ctrl.rail_expanded {
        RAIL_EXPANDED_WIDTH
    } else {
        RAIL_COLLAPSED_WIDTH
    }) * scale;
    let rail_rect = ShellRect::new(0.0, banner_h, rail_w, (h - banner_h).max(0.0));
    render_left_rail(&mut canvas, rail_rect, scale, ctrl, &mut hits);

    let top_bar_h = TOP_BAR_HEIGHT * scale;
    let top_rect = ShellRect::new(rail_w, banner_h, (w - rail_w).max(0.0), top_bar_h);
    render_top_bar(&mut canvas, top_rect, scale, ctrl, &mut hits);

    let bottom_h = BOTTOM_BAR_HEIGHT * scale;
    let bottom_rect = ShellRect::new(rail_w, h - bottom_h, (w - rail_w).max(0.0), bottom_h);
    render_bottom_bar(&mut canvas, bottom_rect, scale, ctrl, any_ro);

    let viewport = ShellRect::new(
        rail_w,
        top_rect.bottom(),
        (w - rail_w).max(0.0),
        (bottom_rect.y - top_rect.bottom()).max(0.0),
    );
    let inset_x = 24.0 * scale;
    let avail_w = (viewport.w - inset_x * 2.0).max(120.0);
    let inner_w = avail_w.min(CONTENT_MAX_WIDTH * scale);
    let inner_x = viewport.x + (viewport.w - inner_w) * 0.5;
    let mut content_top = viewport.y + 16.0 * scale;
    let mut content_viewport = viewport;
    if let Some(inline_banner) = active_inline_banner(ctrl) {
        let rendered_h = render_inline_safety_banner(
            &mut canvas,
            ShellRect::new(inner_x, viewport.y + 12.0 * scale, inner_w, 0.0),
            scale,
            theme,
            inline_banner,
        );
        let after_banner = viewport.y + 12.0 * scale + rendered_h + 12.0 * scale;
        content_top = after_banner;
        content_viewport = ShellRect::new(
            viewport.x,
            after_banner - 4.0 * scale,
            viewport.w,
            (bottom_rect.y - (after_banner - 4.0 * scale)).max(40.0),
        );
    }
    let content_rect = ShellRect::new(
        inner_x,
        content_top,
        inner_w,
        (bottom_rect.y - content_top - 8.0 * scale).max(60.0),
    );

    canvas.push_clip(content_viewport);
    let hits_before_content = hits.len();
    let total_logical_h = match &ctrl.route {
        Route::Home => render_home(
            &mut canvas,
            content_rect,
            ctrl.controls_scroll_y,
            scale,
            ctrl,
            &mut hits,
        ),
        Route::DeviceStudio { device_id, tab } => render_device_studio(
            &mut canvas,
            content_rect,
            ctrl.controls_scroll_y,
            scale,
            metrics.reduced_motion,
            ctrl,
            device_id,
            *tab,
            &mut hits,
        ),
        Route::Automation => render_automation(
            &mut canvas,
            content_rect,
            ctrl.controls_scroll_y,
            scale,
            ctrl,
            &mut hits,
        ),
        Route::Settings => render_settings(
            &mut canvas,
            content_rect,
            ctrl.controls_scroll_y,
            scale,
            ctrl,
            &mut hits,
        ),
    };
    canvas.pop_clip();

    clip_hit_regions(&mut hits[hits_before_content..], content_viewport);

    let visible_logical_h = (content_viewport.h - 16.0 * scale).max(1.0) / scale;
    let max_scroll = (total_logical_h - visible_logical_h).max(0.0);
    ctrl.set_scroll_bounds(ScrollBounds {
        rail_rect,
        rail_max_scroll: 0.0,
        controls_rect: content_viewport,
        controls_max_scroll: max_scroll,
    });
    if max_scroll > 1.0 {
        let track_h = (content_viewport.h - 20.0 * scale).max(24.0);
        let ratio = (visible_logical_h / total_logical_h.max(1.0)).clamp(0.10, 0.90);
        let thumb_h = (track_h * ratio).max(28.0 * scale);
        let scroll_t = (ctrl.controls_scroll_y / max_scroll).clamp(0.0, 1.0);
        let thumb_y = content_viewport.y + 10.0 * scale + (track_h - thumb_h) * scroll_t;
        let thumb = ShellRect::new(
            content_viewport.right() - 8.0 * scale,
            thumb_y,
            4.0 * scale,
            thumb_h,
        );
        canvas.fill_rounded_rect(thumb, 2.0 * scale, ShellColor::rgba(255, 255, 255, 52));
    }

    let show_pending_bar = match &ctrl.route {
        Route::DeviceStudio { device_id, .. } => ctrl
            .devices
            .iter()
            .find(|d| d.summary.id == *device_id)
            .is_some_and(|d| d.panel.is_dirty && !d.panel.is_read_only),
        _ => false,
    };
    if show_pending_bar {
        render_pending_changes_bar(&mut canvas, viewport, bottom_rect.y, scale, ctrl, &mut hits);
    }

    if let Some(msg) = &ctrl.saved_toast {
        let toast_bottom = if show_pending_bar {
            bottom_rect.y - 12.0 * scale - 52.0 * scale - 10.0 * scale
        } else {
            bottom_rect.y - 16.0 * scale
        };
        render_saved_toast(
            &mut canvas,
            viewport,
            toast_bottom,
            scale,
            ctrl,
            msg,
            &mut hits,
        );
    }

    if ctrl.import_modal.is_some() {
        render_import_modal(&mut canvas, w, h, scale, ctrl, &mut hits);
    }
    if ctrl.quick_find.is_some() {
        render_quick_find_overlay(&mut canvas, w, h, scale, ctrl, &mut hits);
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

fn render_left_rail(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) {
    let theme = &ctrl.theme;
    canvas.fill_rect(rect, to_shell_color(theme.colors.rail));
    canvas.draw_vline(
        rect.right() - 1.0,
        rect.y,
        rect.h,
        to_shell_color(theme.colors.border),
    );

    let expanded = ctrl.rail_expanded;
    let mark_s = 34.0 * scale;
    let mark_x = if expanded {
        rect.x + 18.0 * scale
    } else {
        rect.x + (rect.w - mark_s) * 0.5
    };
    let mark_y = rect.y + 16.0 * scale;
    draw_nocturne_brand_mark(
        canvas,
        ShellRect::new(mark_x, mark_y, mark_s, mark_s),
        scale,
    );
    if expanded {
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                mark_x + mark_s + 12.0 * scale,
                mark_y,
                130.0 * scale,
                mark_s,
            ),
            "LibreGHub",
            15.5 * scale,
            800,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
    }

    let btn_s = 40.0 * scale;
    let toggle_rect = if expanded {
        ShellRect::new(
            rect.right() - 14.0 * scale - 32.0 * scale,
            mark_y + 1.0 * scale,
            32.0 * scale,
            32.0 * scale,
        )
    } else {
        ShellRect::new(
            rect.x + (rect.w - btn_s) * 0.5,
            mark_y + mark_s + 16.0 * scale,
            btn_s,
            btn_s,
        )
    };
    draw_icon_sidebar(
        canvas,
        toggle_rect.x + toggle_rect.w * 0.5,
        toggle_rect.y + toggle_rect.h * 0.5,
        8.5 * scale,
        1.4 * scale,
        to_shell_color(theme.colors.text_secondary),
    );
    hits.push(HitRegion::new(toggle_rect, HitTarget::ToggleSidebar, true));

    let first_device_route = ctrl.devices.first().map_or(Route::Home, |d| {
        let id = ctrl
            .selected_device_id
            .clone()
            .unwrap_or_else(|| d.summary.id.clone());
        let target_dev = ctrl
            .devices
            .iter()
            .find(|x| x.summary.id == id)
            .unwrap_or(d);
        Route::DeviceStudio {
            device_id: target_dev.summary.id.clone(),
            tab: StudioTab::default_for_kind(target_dev.summary.kind),
        }
    });

    let nav_items: [(&str, Route, bool, u8); 4] = [
        ("Home", Route::Home, matches!(ctrl.route, Route::Home), 0),
        (
            "Devices",
            first_device_route,
            matches!(ctrl.route, Route::DeviceStudio { .. }),
            1,
        ),
        (
            "Automation",
            Route::Automation,
            matches!(ctrl.route, Route::Automation),
            2,
        ),
        (
            "Settings",
            Route::Settings,
            matches!(ctrl.route, Route::Settings),
            3,
        ),
    ];

    let mut ny = if expanded {
        mark_y + mark_s + 26.0 * scale
    } else {
        toggle_rect.bottom() + 18.0 * scale
    };
    let item_h = 46.0 * scale;
    let item_gap = 8.0 * scale;

    for (label, target_route, active, icon_kind) in nav_items {
        let item_rect = if expanded {
            ShellRect::new(rect.x + 12.0 * scale, ny, rect.w - 24.0 * scale, item_h)
        } else {
            ShellRect::new(
                rect.x + (rect.w - 46.0 * scale) * 0.5,
                ny,
                46.0 * scale,
                46.0 * scale,
            )
        };
        if active {
            canvas.fill_rounded_rect(item_rect, 11.0 * scale, ShellColor::rgb(23, 32, 48));
            canvas.stroke_rounded_rect(
                item_rect,
                11.0 * scale,
                (1.0 * scale).max(0.9),
                to_shell_color(theme.colors.accent).with_alpha(72),
            );
        }
        let icon_col = if active {
            to_shell_color(theme.colors.accent)
        } else {
            to_shell_color(theme.colors.text_secondary)
        };
        let icx = if expanded {
            item_rect.x + 22.0 * scale
        } else {
            item_rect.x + item_rect.w * 0.5
        };
        let icy = item_rect.y + item_rect.h * 0.5;
        let ir = 9.0 * scale;
        let it = (1.5 * scale).max(1.2);
        match icon_kind {
            0 => draw_icon_home(canvas, icx, icy, ir, it, icon_col),
            1 => draw_icon_grid(canvas, icx, icy, ir, it, icon_col),
            2 => draw_icon_bolt(canvas, icx, icy, ir, it, icon_col),
            _ => draw_icon_gear(canvas, icx, icy, ir, it, icon_col),
        }
        if expanded {
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    item_rect.x + 42.0 * scale,
                    item_rect.y,
                    item_rect.w - 50.0 * scale,
                    item_rect.h,
                ),
                label,
                13.5 * scale,
                if active { 700 } else { 600 },
                false,
                if active {
                    to_shell_color(theme.colors.text_primary)
                } else {
                    to_shell_color(theme.colors.text_secondary)
                },
                TextAlign::Left,
            );
        }
        hits.push(HitRegion::new(
            item_rect,
            HitTarget::Navigate(target_route),
            true,
        ));
        ny += item_h + item_gap;
    }

    let tray_rect = if expanded {
        ShellRect::new(
            rect.x + 12.0 * scale,
            rect.bottom() - 56.0 * scale,
            rect.w - 24.0 * scale,
            42.0 * scale,
        )
    } else {
        ShellRect::new(
            rect.x + (rect.w - 44.0 * scale) * 0.5,
            rect.bottom() - 54.0 * scale,
            44.0 * scale,
            44.0 * scale,
        )
    };
    let tray_cx = if expanded {
        tray_rect.x + 22.0 * scale
    } else {
        tray_rect.x + tray_rect.w * 0.5
    };
    draw_icon_tray(
        canvas,
        tray_cx,
        tray_rect.y + tray_rect.h * 0.5,
        8.5 * scale,
        (1.4 * scale).max(1.1),
        to_shell_color(theme.colors.text_secondary),
    );
    if expanded {
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                tray_rect.x + 42.0 * scale,
                tray_rect.y,
                tray_rect.w - 50.0 * scale,
                tray_rect.h,
            ),
            "Minimize to Tray",
            13.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
    }
    hits.push(HitRegion::new(tray_rect, HitTarget::MinimizeToTray, true));
}

fn render_top_bar(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) {
    let theme = &ctrl.theme;
    canvas.fill_rect(rect, ShellColor::rgba(11, 15, 26, 224));
    canvas.draw_hline(
        rect.x,
        rect.bottom() - 1.0,
        rect.w,
        to_shell_color(theme.colors.border),
    );

    let (title, subtitle, studio_badge) = match &ctrl.route {
        Route::Home => (
            "Home".to_string(),
            format!("{} devices", ctrl.devices.len()),
            None,
        ),
        Route::DeviceStudio { device_id, .. } => {
            if let Some(dev) = ctrl.devices.iter().find(|d| d.summary.id == *device_id) {
                let conn = connection_word(dev.summary.connection_mode);
                let badge = battery_badge_for_device(dev, ctrl);
                let sub = if badge.wired_usb {
                    String::new()
                } else {
                    conn.to_string()
                };
                (
                    short_device_name(&dev.summary.name).to_string(),
                    sub,
                    Some(badge),
                )
            } else {
                (
                    "Devices".to_string(),
                    "No device selected".to_string(),
                    None,
                )
            }
        }
        Route::Automation => (
            "Automation".to_string(),
            ctrl.auto_switch_view_state().status_label,
            None,
        ),
        Route::Settings => ("Settings".to_string(), "Local-only".to_string(), None),
    };

    let pad_x = 24.0 * scale;
    let title_px = f32::from(theme.typography.page_title.size_px) * scale;
    let title_w = (measure_ui_text(&title, title_px, false) + 12.0 * scale).min(rect.w * 0.56);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(rect.x + pad_x, rect.y, title_w, rect.h),
        title,
        title_px,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let mut sub_x = rect.x + pad_x + title_w + 6.0 * scale;
    let show_search = !matches!(ctrl.route, Route::Settings);
    let search_reserve = if show_search { 304.0 * scale } else { pad_x };
    if !subtitle.is_empty() {
        let sub_w = (measure_ui_text(&subtitle, 12.5 * scale, false) + 10.0 * scale)
            .min((rect.right() - search_reserve - sub_x).max(40.0 * scale));
        canvas.draw_text(
            ShellRect::new(sub_x, rect.y + 4.0 * scale, sub_w, rect.h - 4.0 * scale),
            subtitle,
            12.5 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
            false,
        );
        sub_x += sub_w + 6.0 * scale;
    }
    if let Some(badge) = studio_badge {
        let clean = badge
            .label
            .strip_prefix("● ")
            .unwrap_or(badge.label.as_str());
        let bw = (measure_ui_text(clean, 12.0 * scale, true) + 32.0 * scale)
            .min((rect.right() - search_reserve - sub_x).max(60.0 * scale));
        if sub_x + bw <= rect.right() - search_reserve {
            draw_badge_pill(
                canvas,
                ShellRect::new(
                    sub_x,
                    rect.y + (rect.h - 26.0 * scale) * 0.5,
                    bw,
                    26.0 * scale,
                ),
                clean,
                scale,
                12.0 * scale,
                true,
                to_shell_color(badge.bg_color),
                to_shell_color(badge.border_color),
                to_shell_color(badge.fg_color),
                Some(to_shell_color(badge.fg_color)),
            );
        }
    }

    if show_search {
        let sw = (280.0 * scale).min(rect.w * 0.34);
        let sh = 38.0 * scale;
        let search_rect = ShellRect::new(
            rect.right() - pad_x - sw,
            rect.y + (rect.h - sh) * 0.5,
            sw,
            sh,
        );
        canvas.fill_rounded_rect(search_rect, 10.0 * scale, ShellColor::rgba(5, 8, 15, 184));
        canvas.stroke_rounded_rect(
            search_rect,
            10.0 * scale,
            (1.0 * scale).max(0.9),
            to_shell_color(theme.colors.border_strong),
        );
        draw_icon_search(
            canvas,
            search_rect.x + 18.0 * scale,
            search_rect.y + sh * 0.5,
            6.5 * scale,
            1.4 * scale,
            to_shell_color(theme.colors.text_secondary),
        );
        let cap = ShellRect::new(
            search_rect.right() - 32.0 * scale,
            search_rect.y + (sh - 22.0 * scale) * 0.5,
            22.0 * scale,
            22.0 * scale,
        );
        draw_keycap(canvas, cap, "/", scale, theme);
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                search_rect.x + 34.0 * scale,
                search_rect.y,
                (cap.x - search_rect.x - 40.0 * scale).max(40.0),
                sh,
            ),
            "Search gear or settings",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        hits.push(HitRegion::new(search_rect, HitTarget::OpenQuickFind, true));
    }
}

fn render_bottom_bar(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    ctrl: &WorkbenchController,
    any_ro: bool,
) {
    let theme = &ctrl.theme;
    canvas.fill_rect(rect, ShellColor::rgba(10, 14, 24, 242));
    canvas.draw_hline(rect.x, rect.y, rect.w, to_shell_color(theme.colors.border));

    let pad_x = 24.0 * scale;
    let cy = rect.y + rect.h * 0.5;
    let cap_h = 20.0 * scale;
    let mut hx = rect.x + pad_x;

    let hints = [
        ("Arrows", "Move"),
        ("Enter", "Select"),
        ("/", "Search"),
        ("Esc", "Back"),
    ];
    for (key, desc) in hints {
        let kw = (measure_ui_text(key, 10.5 * scale, true) + 12.0 * scale).max(22.0 * scale);
        draw_keycap(
            canvas,
            ShellRect::new(hx, cy - cap_h * 0.5, kw, cap_h),
            key,
            scale,
            theme,
        );
        hx += kw + 6.0 * scale;
        let dw = measure_ui_text(desc, 12.0 * scale, false) + 10.0 * scale;
        canvas.draw_text_no_ellipsis(
            ShellRect::new(hx, rect.y, dw, rect.h),
            desc,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        hx += dw + 10.0 * scale;
    }

    let status_text = format!(
        "LOCAL · {} DEVICES · {} | NOCTURNE",
        ctrl.devices.len(),
        ctrl.active_operating_mode().status_bar_label()
    );
    let sw = measure_ui_text(&status_text, 12.0 * scale, true) + 6.0 * scale;
    let dot_col = if any_ro {
        to_shell_color(theme.colors.warning)
    } else {
        to_shell_color(theme.colors.success)
    };
    canvas.fill_circle(
        rect.right() - pad_x - sw - 12.0 * scale,
        cy,
        (3.5 * scale).max(2.6),
        dot_col,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(rect.right() - pad_x - sw, rect.y, sw, rect.h),
        status_text,
        12.0 * scale,
        600,
        true,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Right,
    );
}

fn render_pending_changes_bar(
    canvas: &mut Canvas,
    viewport: ShellRect,
    bottom_y: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) {
    let theme = &ctrl.theme;
    let bar_h = 52.0 * scale;
    let label_left = "Unsaved changes";
    let label_mid = "· Auto-backup enabled";
    let revert_w =
        measure_pill_width("Revert", 12.5 * scale, 16.0 * scale, false).max(74.0 * scale);
    let save_w =
        measure_pill_width("Save to Device", 13.0 * scale, 20.0 * scale, false).max(142.0 * scale);
    let left_w = measure_ui_text(label_left, 13.0 * scale, false)
        + measure_ui_text(label_mid, 12.5 * scale, false)
        + 36.0 * scale;
    let bar_w = (left_w + revert_w + save_w + 56.0 * scale).min(viewport.w - 32.0 * scale);
    let bar = ShellRect::new(
        viewport.x + (viewport.w - bar_w) * 0.5,
        bottom_y - 12.0 * scale - bar_h,
        bar_w,
        bar_h,
    );

    cull_overlapping_texts(canvas, bar);
    hits.push(HitRegion::new(bar, HitTarget::NoOp, false));

    canvas.fill_rounded_rect(bar, bar_h * 0.5, ShellColor::rgb(23, 32, 49));
    canvas.stroke_rounded_rect(
        bar,
        bar_h * 0.5,
        (1.2 * scale).max(1.0),
        to_shell_color(theme.colors.accent_border).with_alpha(115),
    );

    let cy = bar.y + bar.h * 0.5;
    canvas.fill_circle(
        bar.x + 20.0 * scale,
        cy,
        (3.8 * scale).max(2.6),
        to_shell_color(theme.colors.accent),
    );
    let lw = measure_ui_text(label_left, 13.0 * scale, false) + 6.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(bar.x + 32.0 * scale, bar.y, lw, bar.h),
        label_left,
        13.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            bar.x + 32.0 * scale + lw,
            bar.y,
            (bar.w - lw - revert_w - save_w - 64.0 * scale).max(20.0),
            bar.h,
        ),
        label_mid,
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let save_rect = ShellRect::new(
        bar.right() - 10.0 * scale - save_w,
        cy - 18.0 * scale,
        save_w,
        36.0 * scale,
    );
    let revert_rect = ShellRect::new(
        save_rect.x - 10.0 * scale - revert_w,
        cy - 18.0 * scale,
        revert_w,
        36.0 * scale,
    );
    draw_secondary_pill(
        canvas,
        revert_rect,
        "Revert",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::RevertChanges),
        hits,
    );
    draw_primary_cta(
        canvas,
        save_rect,
        "Save to Device",
        scale,
        theme,
        true,
        false,
        None,
        Some(HitTarget::CommitOnboard),
        hits,
    );
}

fn render_saved_toast(
    canvas: &mut Canvas,
    viewport: ShellRect,
    toast_bottom: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    msg: &str,
    hits: &mut Vec<HitRegion>,
) {
    let theme = &ctrl.theme;
    let tw =
        (measure_ui_text(msg, 12.5 * scale, false) + 46.0 * scale).min(viewport.w - 40.0 * scale);
    let th = 38.0 * scale;
    let toast = ShellRect::new(
        viewport.right() - 24.0 * scale - tw,
        toast_bottom - th,
        tw,
        th,
    );
    cull_overlapping_texts(canvas, toast);
    hits.push(HitRegion::new(toast, HitTarget::NoOp, false));
    canvas.fill_rounded_rect(toast, 12.0 * scale, ShellColor::rgb(17, 30, 32));
    canvas.stroke_rounded_rect(
        toast,
        12.0 * scale,
        (1.0 * scale).max(0.9),
        to_shell_color(theme.colors.success_border),
    );
    canvas.fill_circle(
        toast.x + 16.0 * scale,
        toast.y + toast.h * 0.5,
        (3.8 * scale).max(2.6),
        to_shell_color(theme.colors.success),
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            toast.x + 28.0 * scale,
            toast.y,
            toast.w - 38.0 * scale,
            toast.h,
        ),
        msg,
        12.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.success),
        TextAlign::Left,
    );
}

fn active_shell_accent(ctrl: &WorkbenchController) -> ShellColor {
    let theme = &ctrl.theme;
    if let Route::DeviceStudio { device_id, .. } = &ctrl.route {
        if let Some(dev) = ctrl.devices.iter().find(|d| d.summary.id == *device_id) {
            return match dev.summary.kind {
                DeviceKind::Keyboard => match dev.panel.lighting.first().map(|z| z.effect) {
                    Some(
                        LightingEffect::Static { color } | LightingEffect::Breathing { color, .. },
                    ) => ShellColor::rgb(color.r, color.g, color.b),
                    _ => to_shell_color(theme.colors.accent),
                },
                DeviceKind::Headset => to_shell_color(theme.colors.success),
                DeviceKind::Mouse => to_shell_color(theme.colors.accent),
            };
        }
    }
    to_shell_color(theme.colors.accent)
}

fn active_inline_banner(ctrl: &WorkbenchController) -> Option<&SafetyBanner> {
    let is_actionable = |banner: &SafetyBanner, is_read_only: bool| -> bool {
        match banner.severity {
            BannerSeverity::Error => true,
            BannerSeverity::Warning => !(is_read_only && banner.title == "Read-only safety mode"),
            BannerSeverity::Info => false,
        }
    };
    if let Some(banner) = ctrl.shell_error_banner.as_ref() {
        if is_actionable(banner, false) {
            return Some(banner);
        }
    }
    if let Route::DeviceStudio { device_id, .. } = &ctrl.route {
        if let Some(dev) = ctrl.devices.iter().find(|d| d.summary.id == *device_id) {
            return dev
                .panel
                .safety_banner
                .as_ref()
                .filter(|b| is_actionable(b, dev.panel.is_read_only));
        }
    }
    if let Some(dev) = ctrl.active_device() {
        if let Some(b) = dev
            .panel
            .safety_banner
            .as_ref()
            .filter(|b| is_actionable(b, dev.panel.is_read_only))
        {
            return Some(b);
        }
    }
    ctrl.devices.iter().find_map(|d| {
        d.panel
            .safety_banner
            .as_ref()
            .filter(|b| is_actionable(b, d.panel.is_read_only))
    })
}

fn render_inline_safety_banner(
    canvas: &mut Canvas,
    bounds: ShellRect,
    scale: f32,
    theme: &core_designsystem::DesignTheme,
    banner: &SafetyBanner,
) -> f32 {
    let (bg, border, dot_col, body_col) = if banner.severity == BannerSeverity::Error {
        (
            to_shell_color(theme.colors.danger_bg),
            to_shell_color(theme.colors.danger_border),
            to_shell_color(theme.colors.danger),
            to_shell_color(theme.colors.text_primary),
        )
    } else {
        (
            to_shell_color(theme.colors.warning_bg),
            to_shell_color(theme.colors.warning_border),
            to_shell_color(theme.colors.warning),
            to_shell_color(theme.colors.warning_ink),
        )
    };
    let text_x = bounds.x + 36.0 * scale;
    let text_w = (bounds.w - 52.0 * scale).max(100.0 * scale);
    let detail_needed_w = measure_ui_text(&banner.detail, 12.5 * scale, false);
    let detail_lines = (detail_needed_w / text_w).ceil().clamp(1.0, 2.0);
    let banner_h = (36.0 + detail_lines * 18.0) * scale;
    let rect = ShellRect::new(bounds.x, bounds.y, bounds.w, banner_h);
    canvas.fill_rounded_rect(rect, 12.0 * scale, bg);
    canvas.stroke_rounded_rect(rect, 12.0 * scale, (1.0 * scale).max(0.9), border);
    canvas.fill_circle(
        bounds.x + 18.0 * scale,
        bounds.y + 20.0 * scale,
        (4.2 * scale).max(3.0),
        dot_col,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(text_x, bounds.y + 10.0 * scale, text_w, 20.0 * scale),
        &banner.title,
        13.5 * scale,
        800,
        false,
        dot_col,
        TextAlign::Left,
    );
    canvas.draw_text(
        ShellRect::new(
            text_x,
            bounds.y + 30.0 * scale,
            text_w,
            detail_lines * 18.0 * scale,
        ),
        &banner.detail,
        12.5 * scale,
        500,
        false,
        body_col,
        TextAlign::Left,
        detail_lines > 1.0,
    );
    banner_h
}

fn cull_overlapping_texts(canvas: &mut Canvas, rect: ShellRect) {
    canvas.texts.retain(|cmd| {
        !(cmd.rect.x < rect.right()
            && cmd.rect.right() > rect.x
            && cmd.rect.y < rect.bottom()
            && cmd.rect.bottom() > rect.y)
    });
}

fn clip_hit_regions(regions: &mut [HitRegion], clip: ShellRect) {
    for region in regions {
        let x0 = region.rect.x.max(clip.x);
        let y0 = region.rect.y.max(clip.y);
        let x1 = region.rect.right().min(clip.right());
        let y1 = region.rect.bottom().min(clip.bottom());
        if x1 <= x0 || y1 <= y0 {
            region.rect = ShellRect::new(0.0, 0.0, 0.0, 0.0);
        } else {
            region.rect = ShellRect::new(x0, y0, x1 - x0, y1 - y0);
        }
    }
}
