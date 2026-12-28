//! Nocturne Home screen renderer (Hero Showcase, Your Gear grid, Quick Actions, Empty State).

use core_designsystem::DesignTheme;
use domain::{DeviceKind, DpiConfig, HeadsetEqPreset, LightingEffect};
use ui::{human_color_name, Route};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::{ManagedDevice, WorkbenchController};
use crate::workbench::layout::{HitRegion, HitTarget};
use crate::workbench::schematics::{
    draw_hero_headset_art, draw_hero_keyboard_art, draw_hero_mouse_art, stage_color,
};
use crate::workbench::widgets::{
    battery_badge_colors, connection_word, draw_badge_pill, draw_icon_bolt, draw_icon_import,
    draw_icon_sun, draw_icon_tile, draw_primary_cta, draw_secondary_pill, draw_settings_card,
    draw_toggle, measure_pill_width, measure_ui_text, short_device_name,
};

/// Renders either the centered Empty State or the full Home Hero + Gear + Quick Actions layout.
/// Returns the total logical content height rendered (before viewport clipping).
pub fn render_home(
    canvas: &mut Canvas,
    content: ShellRect,
    scroll_y: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    if ctrl.devices.is_empty() {
        render_empty_state(canvas, content, scale, theme, hits);
        return content.h / scale;
    }

    let mut y = content.y - scroll_y * scale;
    let start_y = y;

    let hero_idx = ctrl.hero_device_index.min(ctrl.devices.len() - 1);
    let hero_dev = &ctrl.devices[hero_idx];
    let hero_h = (218.0 * scale).max(204.0 * scale);
    let hero_rect = ShellRect::new(content.x, y, content.w, hero_h);
    render_hero_card(
        canvas,
        hero_rect,
        scale,
        theme,
        hero_dev,
        hero_idx,
        ctrl.devices.len(),
        hits,
    );
    y += hero_h + 22.0 * scale;

    let gear_header_h = 26.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(content.x, y, content.w * 0.65, gear_header_h),
        "Your gear",
        f32::from(theme.typography.heading.size_px) * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let count_lbl = format!("{} connected", ctrl.devices.len());
    let count_w = measure_ui_text(&count_lbl, 12.5 * scale, false) + 4.0 * scale;
    canvas.draw_numeric_text(
        ShellRect::new(content.right() - count_w, y, count_w, gear_header_h),
        count_lbl,
        12.5 * scale,
        600,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
    );
    y += gear_header_h + 12.0 * scale;

    let logical_w = content.w / scale;
    let cols = if logical_w >= 860.0 {
        3usize
    } else if logical_w >= 540.0 {
        2usize
    } else {
        1usize
    };
    let gap = 16.0 * scale;
    let card_w = (content.w - gap * (cols - 1) as f32) / cols as f32;
    let card_h = 224.0 * scale;
    let rows = ctrl.devices.len().div_ceil(cols);

    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            if let Some(dev) = ctrl.devices.get(idx) {
                let cx = content.x + c as f32 * (card_w + gap);
                let cy = y + r as f32 * (card_h + gap);
                let card_rect = ShellRect::new(cx, cy, card_w, card_h);
                let is_focused = idx == hero_idx;
                render_gear_card(canvas, card_rect, scale, theme, dev, is_focused, hits);
            }
        }
    }
    y += rows as f32 * (card_h + gap) - gap + 22.0 * scale;

    canvas.draw_text_no_ellipsis(
        ShellRect::new(content.x, y, content.w, gear_header_h),
        "Quick actions",
        f32::from(theme.typography.heading.size_px) * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    y += gear_header_h + 12.0 * scale;

    let qa_cols = if logical_w >= 860.0 { 3usize } else { 1usize };
    let qa_h = 84.0 * scale;
    let qa_w = (content.w - gap * (qa_cols - 1) as f32) / qa_cols as f32;

    let primary_color_name = primary_rgb_color_name(ctrl);
    let any_ro = ctrl.has_any_read_only();
    let sync_sub = format!("Match every RGB device to {primary_color_name}");
    let rule_count = ctrl
        .auto_switch_config
        .rules
        .iter()
        .filter(|r| r.enabled)
        .count();
    let auto_sub = if ctrl.auto_switch_config.enabled {
        format!("{rule_count} game rules active")
    } else {
        "Auto-switch paused".to_string()
    };

    let tile_size = 38.0 * scale;
    let sync_rect = if qa_cols == 3 {
        ShellRect::new(content.x, y, qa_w, qa_h)
    } else {
        ShellRect::new(content.x, y, content.w, qa_h)
    };
    let auto_rect = if qa_cols == 3 {
        ShellRect::new(content.x + qa_w + gap, y, qa_w, qa_h)
    } else {
        ShellRect::new(content.x, y + qa_h + 12.0 * scale, content.w, qa_h)
    };
    let imp_rect = if qa_cols == 3 {
        ShellRect::new(content.x + (qa_w + gap) * 2.0, y, qa_w, qa_h)
    } else {
        ShellRect::new(content.x, y + (qa_h + 12.0 * scale) * 2.0, content.w, qa_h)
    };

    draw_settings_card(canvas, sync_rect, scale, theme);
    let t1 = ShellRect::new(
        sync_rect.x + 14.0 * scale,
        sync_rect.y + (sync_rect.h - tile_size) * 0.5,
        tile_size,
        tile_size,
    );
    draw_icon_tile(
        canvas,
        t1,
        scale,
        theme,
        to_shell_color(theme.colors.accent),
    );
    draw_icon_sun(
        canvas,
        t1.x + t1.w * 0.5,
        t1.y + t1.h * 0.5,
        8.5 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );
    let sync_btn_w =
        measure_pill_width("Sync", 12.5 * scale, 16.0 * scale, false).max(62.0 * scale);
    let sync_btn = ShellRect::new(
        sync_rect.right() - 14.0 * scale - sync_btn_w,
        sync_rect.y + (sync_rect.h - 34.0 * scale) * 0.5,
        sync_btn_w,
        34.0 * scale,
    );
    let sync_text_w = (sync_btn.x - t1.right() - 22.0 * scale).max(60.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            t1.right() + 12.0 * scale,
            sync_rect.y + 18.0 * scale,
            sync_text_w,
            20.0 * scale,
        ),
        "Sync all lighting",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text(
        ShellRect::new(
            t1.right() + 12.0 * scale,
            sync_rect.y + 40.0 * scale,
            sync_text_w,
            32.0 * scale,
        ),
        sync_sub,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        true,
    );
    draw_secondary_pill(
        canvas,
        sync_btn,
        "Sync",
        scale,
        theme,
        false,
        !any_ro,
        Some(HitTarget::SyncLightingAllDevices),
        hits,
    );

    draw_settings_card(canvas, auto_rect, scale, theme);
    let t2 = ShellRect::new(
        auto_rect.x + 14.0 * scale,
        auto_rect.y + (auto_rect.h - tile_size) * 0.5,
        tile_size,
        tile_size,
    );
    draw_icon_tile(
        canvas,
        t2,
        scale,
        theme,
        to_shell_color(theme.colors.accent),
    );
    draw_icon_bolt(
        canvas,
        t2.x + t2.w * 0.5,
        t2.y + t2.h * 0.5,
        8.5 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );
    let toggle_x = auto_rect.right() - 14.0 * scale - 52.0 * scale;
    let auto_text_w = (toggle_x - t2.right() - 22.0 * scale).max(60.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            t2.right() + 12.0 * scale,
            auto_rect.y + 18.0 * scale,
            auto_text_w,
            20.0 * scale,
        ),
        "Auto-switch",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text(
        ShellRect::new(
            t2.right() + 12.0 * scale,
            auto_rect.y + 40.0 * scale,
            auto_text_w,
            26.0 * scale,
        ),
        auto_sub,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        true,
    );
    draw_toggle(
        canvas,
        toggle_x,
        auto_rect.y + auto_rect.h * 0.5,
        scale,
        theme,
        ctrl.auto_switch_config.enabled,
        true,
        false,
        Some(HitTarget::ToggleAutoSwitch),
        hits,
    );

    draw_settings_card(canvas, imp_rect, scale, theme);
    let t3 = ShellRect::new(
        imp_rect.x + 14.0 * scale,
        imp_rect.y + (imp_rect.h - tile_size) * 0.5,
        tile_size,
        tile_size,
    );
    draw_icon_tile(
        canvas,
        t3,
        scale,
        theme,
        to_shell_color(theme.colors.accent),
    );
    draw_icon_import(
        canvas,
        t3.x + t3.w * 0.5,
        t3.y + t3.h * 0.5,
        8.0 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );
    let imp_btn_w =
        measure_pill_width("Import", 12.5 * scale, 16.0 * scale, false).max(74.0 * scale);
    let imp_btn = ShellRect::new(
        imp_rect.right() - 14.0 * scale - imp_btn_w,
        imp_rect.y + (imp_rect.h - 34.0 * scale) * 0.5,
        imp_btn_w,
        34.0 * scale,
    );
    let imp_text_w = (imp_btn.x - t3.right() - 22.0 * scale).max(60.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            t3.right() + 12.0 * scale,
            imp_rect.y + 18.0 * scale,
            imp_text_w,
            20.0 * scale,
        ),
        "Import from G HUB",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text(
        ShellRect::new(
            t3.right() + 12.0 * scale,
            imp_rect.y + 40.0 * scale,
            imp_text_w,
            32.0 * scale,
        ),
        "Copy profiles without editing G HUB",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        true,
    );
    draw_secondary_pill(
        canvas,
        imp_btn,
        "Import",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::OpenImportModal),
        hits,
    );

    let total_bottom = imp_rect.bottom() + 24.0 * scale;
    (total_bottom - start_y) / scale
}

#[allow(clippy::too_many_arguments)]
fn render_hero_card(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    dev: &ManagedDevice,
    hero_idx: usize,
    total_devices: usize,
    hits: &mut Vec<HitRegion>,
) {
    let radius = f32::from(theme.radius.lg) * scale;
    let accent = device_accent(dev, theme);
    let art_cx = rect.right() - rect.w * 0.21;
    let art_cy = rect.y + rect.h * 0.50;

    canvas.push_clip(rect);
    canvas.fill_rounded_rect_gradient(
        rect,
        radius,
        ShellColor::rgb(16, 22, 36),
        ShellColor::rgb(22, 38, 58),
    );
    canvas.fill_radial_glow(art_cx, art_cy, 240.0 * scale, accent.with_alpha(82));
    canvas.fill_radial_glow(
        art_cx - 72.0 * scale,
        art_cy + 40.0 * scale,
        180.0 * scale,
        to_shell_color(theme.colors.success).with_alpha(28),
    );
    canvas.pop_clip();
    canvas.stroke_rounded_rect(
        rect,
        radius,
        (1.0 * scale).max(1.0),
        to_shell_color(theme.colors.border_strong),
    );

    match dev.summary.kind {
        DeviceKind::Mouse => {
            let led = stage_color(dev.panel.dpi.as_ref().map_or(0, |d| d.active_stage));
            draw_hero_mouse_art(canvas, art_cx, art_cy, rect.h * 0.72, scale, led, accent);
        }
        DeviceKind::Keyboard => {
            let lights_on = dev
                .panel
                .lighting
                .iter()
                .any(|z| !matches!(z.effect, LightingEffect::Off) && z.brightness > 0);
            draw_hero_keyboard_art(
                canvas,
                art_cx,
                art_cy,
                (rect.w * 0.26).min(248.0 * scale),
                scale,
                accent,
                lights_on,
            );
        }
        DeviceKind::Headset => {
            let st = dev.panel.sidetone.map_or(0, |s| s.as_percent());
            draw_hero_headset_art(
                canvas,
                art_cx,
                art_cy,
                rect.h * 0.27,
                scale,
                to_shell_color(theme.colors.success),
                st,
            );
        }
    }

    let pad_x = 30.0 * scale;
    let left_w = (rect.w * 0.62).max(260.0 * scale);
    let kind_upper = match dev.summary.kind {
        DeviceKind::Mouse => "MOUSE",
        DeviceKind::Keyboard => "KEYBOARD",
        DeviceKind::Headset => "HEADSET",
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(rect.x + pad_x, rect.y + 34.0 * scale, left_w, 18.0 * scale),
        format!("ACTIVE GEAR · {kind_upper}"),
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.accent),
        TextAlign::Left,
    );

    let title = short_device_name(&dev.summary.name);
    let title_px = f32::from(theme.typography.hero_title.size_px) * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(rect.x + pad_x, rect.y + 56.0 * scale, left_w, 38.0 * scale),
        title,
        title_px,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );

    let status_line = hero_status_line(dev);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(rect.x + pad_x, rect.y + 98.0 * scale, left_w, 22.0 * scale),
        status_line,
        14.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let btn_y = rect.y + 136.0 * scale;
    let btn_h = 40.0 * scale;
    let mut bx = rect.x + pad_x;

    let configure_w = (measure_ui_text("Configure", 13.0 * scale, false)
        + measure_ui_text("ENTER", 10.5 * scale, true)
        + 76.0 * scale)
        .max(156.0 * scale);
    draw_primary_cta(
        canvas,
        ShellRect::new(bx, btn_y, configure_w, btn_h),
        "Configure",
        scale,
        theme,
        true,
        true,
        Some("ENTER"),
        Some(HitTarget::Navigate(Route::device_studio_for(
            dev.summary.id.clone(),
            dev.summary.kind,
        ))),
        hits,
    );
    bx += configure_w + 12.0 * scale;

    if let Some(qa_label) = hero_quick_action_label(dev) {
        let qa_w = measure_pill_width(&qa_label, 13.0 * scale, 18.0 * scale, false);
        if bx + qa_w <= rect.right() - pad_x {
            draw_secondary_pill(
                canvas,
                ShellRect::new(bx, btn_y, qa_w, btn_h),
                &qa_label,
                scale,
                theme,
                false,
                !dev.panel.is_read_only,
                Some(HitTarget::HeroQuickAction(dev.summary.id.clone())),
                hits,
            );
            bx += qa_w + 12.0 * scale;
        }
    }

    let spec_text = hero_spec_pill_text(dev);
    let spec_w = measure_ui_text(&spec_text, 12.0 * scale, true) + 36.0 * scale;
    if bx + spec_w <= rect.right() - 140.0 * scale {
        draw_badge_pill(
            canvas,
            ShellRect::new(bx, btn_y + 4.0 * scale, spec_w, 32.0 * scale),
            &spec_text,
            scale,
            12.0 * scale,
            true,
            ShellColor::rgba(0, 0, 0, 92),
            to_shell_color(theme.colors.border_strong),
            to_shell_color(theme.colors.text_primary),
            Some(if dev.panel.is_read_only {
                to_shell_color(theme.colors.read_only)
            } else {
                to_shell_color(theme.colors.success)
            }),
        );
    }

    let dot_count = total_devices.min(5);
    if dot_count > 1 {
        let mut dx = rect.right() - 26.0 * scale;
        let dy = rect.bottom() - 20.0 * scale;
        for i in (0..dot_count).rev() {
            let active = i == hero_idx.min(dot_count - 1);
            let dw = if active { 22.0 * scale } else { 7.0 * scale };
            let dh = 7.0 * scale;
            let dot_rect = ShellRect::new(dx - dw, dy - dh * 0.5, dw, dh);
            canvas.fill_rounded_rect(
                dot_rect,
                dh * 0.5,
                if active {
                    to_shell_color(theme.colors.primary_cta)
                } else {
                    ShellColor::rgba(255, 255, 255, 64)
                },
            );
            hits.push(HitRegion::new(
                dot_rect.inset(-6.0 * scale),
                HitTarget::SelectHeroDevice(i),
                true,
            ));
            dx -= dw + 6.0 * scale;
        }
    }
}

fn render_gear_card(
    canvas: &mut Canvas,
    rect: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    dev: &ManagedDevice,
    focused: bool,
    hits: &mut Vec<HitRegion>,
) {
    let radius = f32::from(theme.radius.card) * scale;
    let accent = device_accent(dev, theme);

    canvas.fill_rounded_rect(rect, radius, ShellColor::rgb(20, 27, 41));
    if focused {
        canvas.stroke_rounded_rect(
            rect.inset(-1.5 * scale),
            radius + 1.5 * scale,
            (2.0 * scale).max(1.5),
            accent.with_alpha(52),
        );
        canvas.stroke_rounded_rect(
            rect,
            radius,
            (1.6 * scale).max(1.2),
            to_shell_color(theme.colors.accent),
        );
    } else {
        canvas.stroke_rounded_rect(
            rect,
            radius,
            (1.0 * scale).max(1.0),
            to_shell_color(theme.colors.border_strong),
        );
    }

    let pad = 12.0 * scale;
    let well = ShellRect::new(
        rect.x + pad,
        rect.y + pad,
        rect.w - pad * 2.0,
        108.0 * scale,
    );
    canvas.push_clip(well);
    canvas.fill_rounded_rect_gradient(
        well,
        12.0 * scale,
        ShellColor::rgb(17, 23, 35),
        ShellColor::rgb(13, 18, 28),
    );
    canvas.fill_radial_glow(
        well.x + well.w * 0.5,
        well.y + well.h * 0.5,
        well.h * 0.95,
        accent.with_alpha(38),
    );
    canvas.pop_clip();
    canvas.stroke_rounded_rect(
        well,
        12.0 * scale,
        (1.0 * scale).max(0.8),
        to_shell_color(theme.colors.border),
    );

    let art_cx = well.x + well.w * 0.5;
    let art_cy = well.y + well.h * 0.5;
    match dev.summary.kind {
        DeviceKind::Mouse => {
            let led = stage_color(dev.panel.dpi.as_ref().map_or(0, |d| d.active_stage));
            draw_hero_mouse_art(canvas, art_cx, art_cy, well.h * 0.72, scale, led, accent);
        }
        DeviceKind::Keyboard => {
            let lights_on = dev
                .panel
                .lighting
                .iter()
                .any(|z| !matches!(z.effect, LightingEffect::Off) && z.brightness > 0);
            draw_hero_keyboard_art(
                canvas,
                art_cx,
                art_cy,
                (well.w * 0.56).min(156.0 * scale),
                scale,
                accent,
                lights_on,
            );
        }
        DeviceKind::Headset => {
            let st = dev.panel.sidetone.map_or(0, |s| s.as_percent());
            draw_hero_headset_art(
                canvas,
                art_cx,
                art_cy,
                well.h * 0.25,
                scale,
                to_shell_color(theme.colors.success),
                st,
            );
        }
    }

    let meta_y = well.bottom() + 12.0 * scale;
    let kind_str = match dev.summary.kind {
        DeviceKind::Mouse => "MOUSE",
        DeviceKind::Keyboard => "KEYBOARD",
        DeviceKind::Headset => "HEADSET",
    };
    let conn_str = connection_word(dev.summary.connection_mode).to_uppercase();
    let meta_lbl = format!("{kind_str} · {conn_str}");
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            rect.x + 14.0 * scale,
            meta_y,
            rect.w - 92.0 * scale,
            16.0 * scale,
        ),
        meta_lbl,
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );

    let (pill_lbl, pill_bg, pill_border, pill_ink) = if dev.panel.is_read_only {
        (
            "Read-only".to_string(),
            to_shell_color(theme.colors.warning).with_alpha(38),
            to_shell_color(theme.colors.warning_border),
            to_shell_color(theme.colors.warning),
        )
    } else if let Some(pct) = dev.summary.battery_percentage {
        let (bg, border, ink) = battery_badge_colors(pct, theme);
        (format!("{pct}%"), bg, border, ink)
    } else {
        (
            "USB".to_string(),
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border),
            to_shell_color(theme.colors.accent),
        )
    };
    let pw = measure_pill_width(&pill_lbl, 12.0 * scale, 10.0 * scale, false).max(46.0 * scale);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            rect.right() - 14.0 * scale - pw,
            meta_y + 2.0 * scale,
            pw,
            22.0 * scale,
        ),
        &pill_lbl,
        scale,
        12.0 * scale,
        false,
        pill_bg,
        pill_border,
        pill_ink,
        None,
    );

    canvas.draw_text(
        ShellRect::new(
            rect.x + 14.0 * scale,
            meta_y + 18.0 * scale,
            rect.w - 28.0 * scale - pw,
            22.0 * scale,
        ),
        short_device_name(&dev.summary.name),
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );

    let row_y = rect.bottom() - 44.0 * scale;
    let spec_lbl = gear_spec_chip(dev);
    let sw = measure_pill_width(&spec_lbl, 12.0 * scale, 11.0 * scale, true);
    draw_badge_pill(
        canvas,
        ShellRect::new(rect.x + 14.0 * scale, row_y + 2.0 * scale, sw, 28.0 * scale),
        &spec_lbl,
        scale,
        12.0 * scale,
        true,
        ShellColor::rgba(255, 255, 255, 14),
        to_shell_color(theme.colors.border),
        to_shell_color(theme.colors.text_primary),
        None,
    );

    let cfg_w = measure_pill_width("Configure", 12.5 * scale, 16.0 * scale, false);
    let cfg_rect = ShellRect::new(
        rect.right() - 14.0 * scale - cfg_w,
        row_y,
        cfg_w,
        32.0 * scale,
    );
    if focused {
        draw_primary_cta(
            canvas,
            cfg_rect,
            "Configure",
            scale,
            theme,
            true,
            false,
            None,
            None,
            hits,
        );
    } else {
        draw_secondary_pill(
            canvas,
            cfg_rect,
            "Configure",
            scale,
            theme,
            false,
            true,
            None,
            hits,
        );
    }

    hits.push(HitRegion::new(
        rect,
        HitTarget::Navigate(Route::device_studio_for(
            dev.summary.id.clone(),
            dev.summary.kind,
        )),
        true,
    ));
}

fn render_empty_state(
    canvas: &mut Canvas,
    content: ShellRect,
    scale: f32,
    theme: &DesignTheme,
    hits: &mut Vec<HitRegion>,
) {
    let cx = content.x + content.w * 0.5;
    let cy = content.y + content.h * 0.46;

    let tile_s = 76.0 * scale;
    let tile = ShellRect::new(cx - tile_s * 0.5, cy - 118.0 * scale, tile_s, tile_s);
    canvas.fill_rounded_rect(
        tile,
        22.0 * scale,
        to_shell_color(theme.colors.surface_muted),
    );
    canvas.stroke_rounded_rect(
        tile,
        22.0 * scale,
        (1.2 * scale).max(1.0),
        to_shell_color(theme.colors.border_strong),
    );
    draw_hero_mouse_art(
        canvas,
        cx,
        tile.y + tile.h * 0.5,
        42.0 * scale,
        scale,
        to_shell_color(theme.colors.accent),
        to_shell_color(theme.colors.accent),
    );

    canvas.draw_text_no_ellipsis(
        ShellRect::new(content.x, cy - 22.0 * scale, content.w, 30.0 * scale),
        "No Logitech G gear detected",
        22.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Center,
    );

    let body_w = (content.w * 0.68).min(520.0 * scale);
    canvas.draw_text(
        ShellRect::new(cx - body_w * 0.5, cy + 16.0 * scale, body_w, 46.0 * scale),
        "Plug in a Logitech G mouse, keyboard, or headset via USB or wireless receiver. LibreGHub detects supported gear automatically.",
        13.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Center,
        true,
    );

    let btn_y = cy + 78.0 * scale;
    let btn_h = 40.0 * scale;
    let scan_w =
        measure_pill_width("Scan Again", 13.0 * scale, 22.0 * scale, false).max(126.0 * scale);
    let imp_w = measure_pill_width("Import from G HUB", 13.0 * scale, 20.0 * scale, false)
        .max(162.0 * scale);
    let total_w = scan_w + 12.0 * scale + imp_w;
    let start_x = cx - total_w * 0.5;

    draw_primary_cta(
        canvas,
        ShellRect::new(start_x, btn_y, scan_w, btn_h),
        "Scan Again",
        scale,
        theme,
        true,
        false,
        None,
        Some(HitTarget::RescanDevices),
        hits,
    );
    draw_secondary_pill(
        canvas,
        ShellRect::new(start_x + scan_w + 12.0 * scale, btn_y, imp_w, btn_h),
        "Import from G HUB",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::OpenImportModal),
        hits,
    );
}

fn device_accent(dev: &ManagedDevice, theme: &DesignTheme) -> ShellColor {
    if dev.panel.is_read_only {
        return to_shell_color(theme.colors.read_only);
    }
    match dev.summary.kind {
        DeviceKind::Keyboard => match dev.panel.lighting.first().map(|z| z.effect) {
            Some(LightingEffect::Static { color } | LightingEffect::Breathing { color, .. }) => {
                ShellColor::rgb(color.r, color.g, color.b)
            }
            _ => to_shell_color(theme.colors.accent),
        },
        DeviceKind::Headset => to_shell_color(theme.colors.success),
        DeviceKind::Mouse => to_shell_color(theme.colors.accent),
    }
}

fn hero_status_line(dev: &ManagedDevice) -> String {
    let conn = connection_word(dev.summary.connection_mode);
    let mut parts = Vec::new();
    if let Some(pct) = dev.summary.battery_percentage {
        parts.push(format!("{pct}% battery"));
    }
    parts.push(conn.to_string());
    match dev.summary.kind {
        DeviceKind::Mouse => {
            if let Some(rate) = dev.panel.polling_rate {
                parts.push(format!("{} Hz", rate.as_hz()));
            }
        }
        DeviceKind::Keyboard => {
            if let Some(z) = dev.panel.lighting.first() {
                if !matches!(z.effect, LightingEffect::Off) {
                    parts.push(format!("{}% brightness", z.brightness));
                }
            }
        }
        DeviceKind::Headset => {
            if let Some(st) = dev.panel.sidetone {
                parts.push(format!("Sidetone {}%", st.as_percent()));
            }
        }
    }
    parts.join(" · ")
}

fn hero_quick_action_label(dev: &ManagedDevice) -> Option<String> {
    match dev.summary.kind {
        DeviceKind::Mouse => {
            let dpi = dev.panel.dpi.as_ref().and_then(DpiConfig::current)?;
            Some(format!("Quick DPI · {}", dpi.x))
        }
        DeviceKind::Keyboard => {
            let on = dev
                .panel
                .lighting
                .iter()
                .any(|z| !matches!(z.effect, LightingEffect::Off) && z.brightness > 0);
            Some(if on { "Lights Off" } else { "Lights On" }.to_string())
        }
        DeviceKind::Headset if dev.panel.supports_headset_eq => {
            let name = eq_short_name(dev.panel.headset_eq_preset);
            Some(format!("EQ · {name}"))
        }
        DeviceKind::Headset => None,
    }
}

fn hero_spec_pill_text(dev: &ManagedDevice) -> String {
    if dev.panel.is_read_only {
        return "Read-only protection".to_string();
    }
    let profile_name = dev
        .panel
        .active_profile()
        .map(|p| p.name.as_str())
        .unwrap_or("Onboard");
    match dev.summary.kind {
        DeviceKind::Mouse => {
            if let Some(dpi) = dev.panel.dpi.as_ref().and_then(DpiConfig::current) {
                format!("{} DPI · {profile_name}", dpi.x)
            } else {
                profile_name.to_string()
            }
        }
        DeviceKind::Keyboard => {
            let mode = lighting_mode_name(dev.panel.lighting.first().map(|z| z.effect));
            format!("{mode} · {profile_name}")
        }
        DeviceKind::Headset => {
            if let Some(st) = dev.panel.sidetone {
                format!(
                    "Sidetone {}% · {}",
                    st.as_percent(),
                    eq_short_name(dev.panel.headset_eq_preset)
                )
            } else {
                eq_short_name(dev.panel.headset_eq_preset).to_string()
            }
        }
    }
}

fn gear_spec_chip(dev: &ManagedDevice) -> String {
    match dev.summary.kind {
        DeviceKind::Mouse => dev
            .panel
            .dpi
            .as_ref()
            .and_then(DpiConfig::current)
            .map_or_else(|| "Mouse".to_string(), |s| format!("{} DPI", s.x)),
        DeviceKind::Keyboard => {
            lighting_mode_name(dev.panel.lighting.first().map(|z| z.effect)).to_string()
        }
        DeviceKind::Headset => {
            if dev.panel.supports_headset_eq {
                format!("{} EQ", eq_short_name(dev.panel.headset_eq_preset))
            } else if let Some(st) = dev.panel.sidetone {
                format!("Sidetone {}%", st.as_percent())
            } else {
                "USB Audio".to_string()
            }
        }
    }
}

fn lighting_mode_name(effect: Option<LightingEffect>) -> &'static str {
    match effect {
        Some(LightingEffect::Static { .. }) => "Solid",
        Some(LightingEffect::Breathing { .. }) => "Breathing",
        Some(LightingEffect::ColorCycle { .. }) => "Color Cycle",
        Some(LightingEffect::Off) | None => "Off",
    }
}

fn eq_short_name(preset: Option<HeadsetEqPreset>) -> &'static str {
    match preset {
        Some(HeadsetEqPreset::Flat) => "Flat",
        Some(HeadsetEqPreset::BassBoost) => "Bass",
        Some(HeadsetEqPreset::FpsFootsteps) => "FPS",
        Some(HeadsetEqPreset::VoiceClarity) => "Voice",
        None => "Custom",
    }
}

fn primary_rgb_color_name(ctrl: &WorkbenchController) -> &'static str {
    for dev in &ctrl.devices {
        if let Some(zone) = dev.panel.lighting.first() {
            if let LightingEffect::Static { color } | LightingEffect::Breathing { color, .. } =
                zone.effect
            {
                return human_color_name(color);
            }
        }
    }
    "Sky Blue"
}
