//! Nocturne Device Studio renderer (Mouse, Keyboard, Headset, and shared Profiles tabs).

use core_designsystem::{ColorPalette, DesignTheme};
use domain::{
    AutoPowerOffTimeout, DeviceKind, HeadsetEqPreset, LiftOffDistance, LightingEffect, MacroStep,
    PerKeyPreset, PollingRate, RgbColor,
};
use ui::{human_color_name, ActionCategory, Route, StudioTab};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{rgb_to_shell, to_shell_color, Canvas};
use crate::workbench::controller::{format_button_action, ManagedDevice, WorkbenchController};
use crate::workbench::layout::{
    ButtonActionPreset, HitRegion, HitTarget, DPI_SLIDER_MAX, STUDIO_STACK_WIDTH, TKL_KEYS,
};
use crate::workbench::schematics::{
    draw_headset_studio_visual, draw_mouse_button_schematic, draw_mouse_studio_visual,
    draw_tkl_studio_schematic, stage_color,
};
use crate::workbench::widgets::{
    draw_badge_pill, draw_filter_pill, draw_primary_cta, draw_secondary_pill, draw_segmented,
    draw_settings_card, draw_slider, draw_toggle, measure_pill_width, measure_segmented_width,
    measure_ui_text, nocturne_stage_color, short_device_name,
};

/// Renders the Device Studio subheader + active tab body, returning total logical height.
#[allow(clippy::too_many_arguments)]
pub fn render_device_studio(
    canvas: &mut Canvas,
    content: ShellRect,
    scroll_y: f32,
    scale: f32,
    reduced_motion: bool,
    ctrl: &WorkbenchController,
    device_id: &str,
    tab: StudioTab,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let Some(dev) = ctrl.devices.iter().find(|d| d.summary.id == device_id) else {
        canvas.draw_text_no_ellipsis(
            content,
            "Select a device from Home",
            15.0 * scale,
            700,
            false,
            to_shell_color(ctrl.theme.colors.text_secondary),
            TextAlign::Center,
        );
        return content.h / scale;
    };

    let theme = &ctrl.theme;
    let start_y = content.y - scroll_y * scale;
    let mut y = start_y;

    let sub_h = render_studio_subheader(canvas, content, y, scale, ctrl, dev, tab, hits);
    y += sub_h + 18.0 * scale;

    let body_w = content.w;
    let logical_win_w = body_w / scale;
    let stacked = logical_win_w < (STUDIO_STACK_WIDTH - 120.0) || scale >= 1.5;

    let bottom = match (dev.summary.kind, tab) {
        (DeviceKind::Mouse, StudioTab::MouseSensitivity) => render_mouse_sensitivity(
            canvas, content.x, y, body_w, stacked, scale, ctrl, dev, hits,
        ),
        (DeviceKind::Mouse, StudioTab::MouseButtons) => render_mouse_buttons(
            canvas, content.x, y, body_w, stacked, scale, ctrl, dev, hits,
        ),
        (DeviceKind::Keyboard, StudioTab::KeyboardLighting) => render_keyboard_lighting(
            canvas,
            content.x,
            y,
            body_w,
            scale,
            reduced_motion,
            ctrl,
            dev,
            hits,
        ),
        (DeviceKind::Keyboard, StudioTab::KeyboardKeys) => render_keyboard_keys(
            canvas,
            content.x,
            y,
            body_w,
            scale,
            reduced_motion,
            ctrl,
            dev,
            hits,
        ),
        (DeviceKind::Headset, StudioTab::HeadsetSound) => render_headset_sound(
            canvas,
            content.x,
            y,
            body_w,
            stacked,
            scale,
            reduced_motion,
            ctrl,
            dev,
            hits,
        ),
        (DeviceKind::Headset, StudioTab::HeadsetPower) => {
            render_headset_power(canvas, content.x, y, body_w, scale, theme, dev, hits)
        }
        (_, StudioTab::Profiles) => {
            render_profiles_tab(canvas, content.x, y, body_w, scale, theme, dev, hits)
        }
        (DeviceKind::Mouse, _) => render_mouse_sensitivity(
            canvas, content.x, y, body_w, stacked, scale, ctrl, dev, hits,
        ),
        (DeviceKind::Keyboard, _) => render_keyboard_lighting(
            canvas,
            content.x,
            y,
            body_w,
            scale,
            reduced_motion,
            ctrl,
            dev,
            hits,
        ),
        (DeviceKind::Headset, _) => render_headset_sound(
            canvas,
            content.x,
            y,
            body_w,
            stacked,
            scale,
            reduced_motion,
            ctrl,
            dev,
            hits,
        ),
    };

    let pending_pad = if dev.panel.is_dirty && !dev.panel.is_read_only {
        76.0 * scale
    } else {
        24.0 * scale
    };
    (bottom + pending_pad - start_y) / scale
}

#[allow(clippy::too_many_arguments)]
fn render_studio_subheader(
    canvas: &mut Canvas,
    content: ShellRect,
    y: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    dev: &ManagedDevice,
    active_tab: StudioTab,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let pill_h = 36.0 * scale;
    let gap = 8.0 * scale;

    let mut lx = content.x;
    let home_w = (measure_ui_text("Home", 13.0 * scale, false) + 42.0 * scale).max(86.0 * scale);
    draw_filter_pill(
        canvas,
        ShellRect::new(lx, y, home_w, pill_h),
        "Home",
        scale,
        theme,
        false,
        true,
        true,
        Some(HitTarget::Navigate(Route::Home)),
        hits,
    );
    lx += home_w + gap;

    let supports_profiles = dev.panel.supports_onboard_profiles && !dev.panel.slots.is_empty();
    let supports_power =
        dev.panel.supports_auto_power_off || dev.summary.battery_percentage.is_some();
    let tabs = StudioTab::tabs_for_device(dev.summary.kind, supports_profiles, supports_power);
    for t in tabs {
        let tw = measure_pill_width(t.label(), 13.0 * scale, 16.0 * scale, false);
        draw_filter_pill(
            canvas,
            ShellRect::new(lx, y, tw, pill_h),
            t.label(),
            scale,
            theme,
            t == active_tab,
            true,
            false,
            Some(HitTarget::SelectStudioTab(t)),
            hits,
        );
        lx += tw + gap;
    }

    let multi_same_kind = |kind: DeviceKind| -> bool {
        ctrl.devices
            .iter()
            .filter(|d| d.summary.kind == kind)
            .count()
            > 1
    };
    let show_overflow = ctrl.devices.len() > 4;
    let mut switcher_specs: Vec<(String, Option<u8>, bool, HitTarget)> = Vec::new();
    for d in ctrl.devices.iter().take(4) {
        let base_name = if multi_same_kind(d.summary.kind) {
            compact_model_name(&d.summary.name)
        } else {
            match d.summary.kind {
                DeviceKind::Mouse => "Mouse".to_string(),
                DeviceKind::Keyboard => "Keyboard".to_string(),
                DeviceKind::Headset => "Headset".to_string(),
            }
        };
        let is_cur = d.summary.id == dev.summary.id;
        switcher_specs.push((
            base_name,
            d.summary.battery_percentage,
            is_cur,
            HitTarget::Navigate(Route::device_studio_for(
                d.summary.id.clone(),
                d.summary.kind,
            )),
        ));
    }
    if show_overflow {
        switcher_specs.push((
            format!("All Gear ({})", ctrl.devices.len()),
            None,
            false,
            HitTarget::Navigate(Route::Home),
        ));
    }

    let mut total_sw = 0.0_f32;
    let pill_widths: Vec<f32> = switcher_specs
        .iter()
        .map(|(lbl, bat, _, _)| {
            let extra = bat.map_or(0.0, |p| {
                measure_ui_text(&format!("{p}%"), 12.0 * scale, true) + 8.0 * scale
            });
            (measure_ui_text(lbl, 12.5 * scale, false) + extra + 26.0 * scale).ceil()
        })
        .collect();
    for (i, w) in pill_widths.iter().enumerate() {
        total_sw += *w;
        if i + 1 < pill_widths.len() {
            total_sw += gap;
        }
    }

    let (mut rx, ry) = if lx + 12.0 * scale + total_sw <= content.right() {
        (content.right() - total_sw, y)
    } else {
        (content.x, y + pill_h + 10.0 * scale)
    };

    for ((lbl, bat, is_cur, target), w) in switcher_specs.into_iter().zip(pill_widths.iter()) {
        let r = ShellRect::new(rx, ry, *w, pill_h);
        let radius = f32::from(theme.radius.control) * scale;
        canvas.fill_rounded_rect(
            r,
            radius,
            if is_cur {
                to_shell_color(theme.colors.accent_bg)
            } else {
                ShellColor::rgba(255, 255, 255, 10)
            },
        );
        canvas.stroke_rounded_rect(
            r,
            radius,
            if is_cur {
                (1.3 * scale).max(1.0)
            } else {
                (1.0 * scale).max(0.8)
            },
            if is_cur {
                to_shell_color(theme.colors.accent_border)
            } else {
                to_shell_color(theme.colors.border_strong)
            },
        );
        if let Some(pct) = bat {
            let bat_str = format!("{pct}%");
            let bat_w = measure_ui_text(&bat_str, 12.0 * scale, true) + 2.0 * scale;
            let bat_col = if pct <= 15 {
                to_shell_color(theme.colors.danger)
            } else if pct <= 30 {
                to_shell_color(theme.colors.warning)
            } else {
                to_shell_color(theme.colors.success)
            };
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    r.x + 12.0 * scale,
                    r.y,
                    (r.w - bat_w - 22.0 * scale).max(20.0),
                    r.h,
                ),
                lbl,
                12.5 * scale,
                700,
                false,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Left,
            );
            canvas.draw_mono_numeric_text(
                ShellRect::new(r.right() - 12.0 * scale - bat_w, r.y, bat_w, r.h),
                bat_str,
                12.0 * scale,
                700,
                bat_col,
                TextAlign::Right,
            );
        } else {
            canvas.draw_text_no_ellipsis(
                r,
                lbl,
                12.5 * scale,
                700,
                false,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Center,
            );
        }
        hits.push(HitRegion::new(r, target, true));
        rx += *w + gap;
    }

    (ry + pill_h) - y
}

#[allow(clippy::too_many_arguments)]
fn render_mouse_sensitivity(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    stacked: bool,
    scale: f32,
    ctrl: &WorkbenchController,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let enabled = !dev.panel.is_read_only;
    let gap = 18.0 * scale;

    let has_adv = dev.panel.supports_independent_xy || dev.panel.supports_lod;
    let adv_expanded = has_adv && ctrl.advanced_sensor_expanded;
    let adv_h = if !has_adv {
        0.0
    } else if adv_expanded {
        let xy_h = if dev.panel.supports_independent_xy && dev.panel.independent_xy_enabled {
            58.0
        } else {
            0.0
        };
        let lod_h = if dev.panel.supports_lod { 56.0 } else { 0.0 };
        let split_h = if dev.panel.supports_independent_xy {
            50.0
        } else {
            0.0
        };
        (68.0 + split_h + xy_h + lod_h + 14.0) * scale
    } else {
        72.0 * scale
    };

    let dpi_row_h = 186.0 * scale;
    let poll_row_h = 84.0 * scale;
    let right_h = dpi_row_h + poll_row_h + adv_h;
    let left_h = if stacked {
        256.0 * scale
    } else {
        300.0 * scale.max(1.0)
    };

    let (left_card, right_card) = if stacked {
        (
            ShellRect::new(x, y, w, left_h),
            ShellRect::new(x, y + left_h + gap, w, right_h),
        )
    } else {
        let lw = (w * 0.28).clamp(260.0 * scale, 340.0 * scale);
        (
            ShellRect::new(x, y, lw, left_h),
            ShellRect::new(x + lw + gap, y, w - lw - gap, right_h),
        )
    };

    draw_settings_card(canvas, left_card, scale, theme);
    let slot_name = dev
        .panel
        .active_profile()
        .map(|p| p.name.as_str())
        .unwrap_or("Onboard");
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            left_card.x + 18.0 * scale,
            left_card.y + 18.0 * scale,
            118.0 * scale,
            22.0 * scale,
        ),
        "Active profile",
        13.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    let spw =
        measure_pill_width(slot_name, 12.0 * scale, 11.0 * scale, false).min(left_card.w * 0.56);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            left_card.right() - 16.0 * scale - spw,
            left_card.y + 16.0 * scale,
            spw,
            26.0 * scale,
        ),
        slot_name,
        scale,
        12.0 * scale,
        false,
        to_shell_color(theme.colors.accent_bg),
        to_shell_color(theme.colors.accent_border).with_alpha(96),
        to_shell_color(theme.colors.accent),
        None,
    );

    let art_area = ShellRect::new(
        left_card.x + 16.0 * scale,
        left_card.y + 46.0 * scale,
        left_card.w - 32.0 * scale,
        left_card.h - 102.0 * scale,
    );
    draw_mouse_studio_visual(canvas, art_area, scale, theme, dev.panel.dpi.as_ref());

    let (stage_num, cur_dpi_x, cur_dpi_y) = dev
        .panel
        .dpi
        .as_ref()
        .and_then(|d| d.current().map(|s| (d.active_stage + 1, s.x, s.y)))
        .unwrap_or((1, 800, 800));
    let hz = dev.panel.polling_rate.map_or(1000, PollingRate::as_hz);
    let live_lbl = if dev.panel.independent_xy_enabled && cur_dpi_x != cur_dpi_y {
        format!("Stage {stage_num} · {cur_dpi_x}x{cur_dpi_y} · {hz} Hz")
    } else {
        format!("Stage {stage_num} · {cur_dpi_x} DPI · {hz} Hz")
    };
    let live_w = (measure_ui_text(&live_lbl, 12.0 * scale, true) + 34.0 * scale)
        .min(left_card.w - 28.0 * scale);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            left_card.x + (left_card.w - live_w) * 0.5,
            left_card.bottom() - 46.0 * scale,
            live_w,
            30.0 * scale,
        ),
        &live_lbl,
        scale,
        12.0 * scale,
        true,
        ShellColor::rgba(0, 0, 0, 96),
        to_shell_color(theme.colors.border_strong),
        to_shell_color(theme.colors.text_primary),
        Some(stage_color(stage_num.saturating_sub(1))),
    );

    draw_settings_card(canvas, right_card, scale, theme);
    let pad_x = 22.0 * scale;
    let inner_w = right_card.w - pad_x * 2.0;

    let stage_count = dev.panel.dpi.as_ref().map_or(0, |d| d.stages.len());
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            right_card.y + 18.0 * scale,
            inner_w * 0.55,
            22.0 * scale,
        ),
        "DPI Stages",
        16.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let stages_meta = format!("{stage_count} onboard stages · 50 DPI step");
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x + inner_w * 0.45,
            right_card.y + 19.0 * scale,
            inner_w * 0.55,
            20.0 * scale,
        ),
        stages_meta,
        12.0 * scale,
        600,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            right_card.y + 40.0 * scale,
            inner_w,
            18.0 * scale,
        ),
        "Switch sensitivity presets with one click",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let mut sx = right_card.x + pad_x;
    let sy = right_card.y + 68.0 * scale;
    if let Some(dpi) = &dev.panel.dpi {
        for stage in &dpi.stages {
            let lbl = format!("{}  {}", stage.index + 1, stage.x);
            let sw = (measure_ui_text(&lbl, 12.5 * scale, true) + 34.0 * scale).max(76.0 * scale);
            let r = ShellRect::new(sx, sy, sw, 34.0 * scale);
            let active = stage.index == dpi.active_stage;
            draw_badge_pill(
                canvas,
                r,
                &lbl,
                scale,
                12.5 * scale,
                true,
                if active {
                    to_shell_color(theme.colors.accent_bg)
                } else {
                    to_shell_color(theme.colors.input_well)
                },
                if active {
                    to_shell_color(theme.colors.accent_border)
                } else {
                    to_shell_color(theme.colors.border_strong)
                },
                to_shell_color(theme.colors.text_primary),
                Some(nocturne_stage_color(stage.index)),
            );
            hits.push(HitRegion::new(
                r,
                HitTarget::SelectDpiStage(stage.index),
                enabled,
            ));
            sx += sw + 8.0 * scale;
        }
    }

    let readout = if dev.panel.independent_xy_enabled && cur_dpi_x != cur_dpi_y {
        format!("{cur_dpi_x} × {cur_dpi_y}")
    } else {
        format!("{cur_dpi_x} DPI")
    };
    let readout_w = measure_ui_text(&readout, 15.0 * scale, true) + 14.0 * scale;
    let slider_y = right_card.y + 114.0 * scale;
    let track = ShellRect::new(
        right_card.x + pad_x,
        slider_y,
        (inner_w - readout_w - 14.0 * scale).max(120.0 * scale),
        24.0 * scale,
    );
    let ratio = (f32::from(cur_dpi_x) - 50.0) / f32::from(DPI_SLIDER_MAX - 50);
    draw_slider(
        canvas,
        track,
        ratio,
        scale,
        theme,
        enabled,
        None,
        |tr| HitTarget::DpiSlider { track: tr },
        hits,
    );
    canvas.draw_mono_numeric_text(
        ShellRect::new(
            right_card.right() - pad_x - readout_w,
            slider_y,
            readout_w,
            24.0 * scale,
        ),
        readout,
        15.0 * scale,
        800,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Right,
    );

    let qp_y = right_card.y + 148.0 * scale;
    let qp_lbl_w = measure_ui_text("Quick presets", 12.5 * scale, false) + 12.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(right_card.x + pad_x, qp_y, qp_lbl_w, 28.0 * scale),
        "Quick presets",
        12.5 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    let mut px = right_card.x + pad_x + qp_lbl_w;
    for preset_dpi in [400u16, 800, 1600, 3200] {
        let lbl = preset_dpi.to_string();
        let pw = measure_pill_width(&lbl, 12.0 * scale, 12.0 * scale, true).max(52.0 * scale);
        let active = cur_dpi_x == preset_dpi;
        draw_secondary_pill(
            canvas,
            ShellRect::new(px, qp_y, pw, 28.0 * scale),
            &lbl,
            scale,
            theme,
            active,
            enabled,
            Some(HitTarget::SetActiveDpiPreset(preset_dpi)),
            hits,
        );
        px += pw + 8.0 * scale;
    }

    let poll_y = right_card.y + dpi_row_h;
    canvas.draw_hline(
        right_card.x + pad_x,
        poll_y,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let response_ms = 1000.0 / (hz.max(1) as f32);
    let poll_sub = format!("Report speed · {response_ms:.1} ms response");

    let high_speed = dev
        .panel
        .polling_rate
        .is_some_and(PollingRate::is_high_speed)
        || dev.panel.high_speed_polling_supported;
    let (seg_opts, seg_pad): (Vec<(&str, bool, HitTarget)>, f32) = if high_speed {
        let cur = dev.panel.polling_rate;
        (
            vec![
                (
                    "125",
                    cur == Some(PollingRate::Hz125),
                    HitTarget::SelectPollingRate(PollingRate::Hz125),
                ),
                (
                    "250",
                    cur == Some(PollingRate::Hz250),
                    HitTarget::SelectPollingRate(PollingRate::Hz250),
                ),
                (
                    "500",
                    cur == Some(PollingRate::Hz500),
                    HitTarget::SelectPollingRate(PollingRate::Hz500),
                ),
                (
                    "1k",
                    cur == Some(PollingRate::Hz1000),
                    HitTarget::SelectPollingRate(PollingRate::Hz1000),
                ),
                (
                    "2k",
                    cur == Some(PollingRate::Hz2000),
                    HitTarget::SelectPollingRate(PollingRate::Hz2000),
                ),
                (
                    "4k",
                    cur == Some(PollingRate::Hz4000),
                    HitTarget::SelectPollingRate(PollingRate::Hz4000),
                ),
                (
                    "8k Hz",
                    cur == Some(PollingRate::Hz8000),
                    HitTarget::SelectPollingRate(PollingRate::Hz8000),
                ),
            ],
            9.5 * scale,
        )
    } else {
        let cur = dev.panel.polling_rate;
        (
            vec![
                (
                    "125 Hz",
                    cur == Some(PollingRate::Hz125),
                    HitTarget::SelectPollingRate(PollingRate::Hz125),
                ),
                (
                    "250 Hz",
                    cur == Some(PollingRate::Hz250),
                    HitTarget::SelectPollingRate(PollingRate::Hz250),
                ),
                (
                    "500 Hz",
                    cur == Some(PollingRate::Hz500),
                    HitTarget::SelectPollingRate(PollingRate::Hz500),
                ),
                (
                    "1 kHz",
                    cur == Some(PollingRate::Hz1000),
                    HitTarget::SelectPollingRate(PollingRate::Hz1000),
                ),
            ],
            12.0 * scale,
        )
    };
    let labels: Vec<&str> = seg_opts.iter().map(|(l, _, _)| *l).collect();
    let seg_w = measure_segmented_width(&labels, scale, seg_pad, 12.0 * scale);
    let seg_x = right_card.right() - pad_x - seg_w;
    let pt_w = (seg_x - right_card.x - pad_x - 12.0 * scale).max(120.0 * scale);

    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            poll_y + 20.0 * scale,
            pt_w,
            22.0 * scale,
        ),
        "Polling Rate",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            poll_y + 44.0 * scale,
            pt_w,
            18.0 * scale,
        ),
        poll_sub,
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_segmented(
        canvas,
        seg_x,
        poll_y + (poll_row_h - 38.0 * scale) * 0.5,
        38.0 * scale,
        scale,
        theme,
        &seg_opts,
        seg_pad,
        12.0 * scale,
        enabled,
        hits,
    );

    if has_adv {
        let mut ay = poll_y + poll_row_h;
        canvas.draw_hline(
            right_card.x + pad_x,
            ay,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        let toggle_lbl = if adv_expanded { "Hide" } else { "Show" };
        let bw =
            measure_pill_width(toggle_lbl, 12.5 * scale, 18.0 * scale, false).max(74.0 * scale);
        draw_secondary_pill(
            canvas,
            ShellRect::new(
                right_card.right() - pad_x - bw,
                ay + 19.0 * scale,
                bw,
                34.0 * scale,
            ),
            toggle_lbl,
            scale,
            theme,
            adv_expanded,
            true,
            Some(HitTarget::ToggleAdvancedSensor),
            hits,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ay + 17.0 * scale,
                inner_w - bw - 16.0 * scale,
                20.0 * scale,
            ),
            "Advanced Sensor",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ay + 39.0 * scale,
                inner_w - bw - 16.0 * scale,
                18.0 * scale,
            ),
            "Independent X/Y sensitivity and lift-off distance",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        if adv_expanded {
            ay += 68.0 * scale;
            if dev.panel.supports_independent_xy {
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 12.0 * scale,
                        inner_w - 80.0 * scale,
                        24.0 * scale,
                    ),
                    "Independent X / Y DPI",
                    13.5 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                draw_toggle(
                    canvas,
                    right_card.right() - pad_x - 52.0 * scale,
                    ay + 24.0 * scale,
                    scale,
                    theme,
                    dev.panel.independent_xy_enabled,
                    enabled,
                    false,
                    Some(HitTarget::ToggleLinkXy),
                    hits,
                );
                ay += 50.0 * scale;
                if dev.panel.independent_xy_enabled {
                    let y_lbl = format!("Y Axis · {cur_dpi_y} DPI");
                    let rw = measure_ui_text(&y_lbl, 13.0 * scale, true) + 12.0 * scale;
                    let tr = ShellRect::new(
                        right_card.x + pad_x,
                        ay + 12.0 * scale,
                        (inner_w - rw - 16.0 * scale).max(100.0 * scale),
                        24.0 * scale,
                    );
                    let ry = (f32::from(cur_dpi_y) - 50.0) / f32::from(DPI_SLIDER_MAX - 50);
                    draw_slider(
                        canvas,
                        tr,
                        ry,
                        scale,
                        theme,
                        enabled,
                        None,
                        |t| HitTarget::DpiYSlider { track: t },
                        hits,
                    );
                    canvas.draw_mono_numeric_text(
                        ShellRect::new(
                            right_card.right() - pad_x - rw,
                            ay + 12.0 * scale,
                            rw,
                            24.0 * scale,
                        ),
                        y_lbl,
                        13.0 * scale,
                        700,
                        to_shell_color(theme.colors.text_primary),
                        TextAlign::Right,
                    );
                    ay += 58.0 * scale;
                }
            }
            if dev.panel.supports_lod {
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 14.0 * scale,
                        inner_w * 0.45,
                        24.0 * scale,
                    ),
                    "Lift-off Distance",
                    13.5 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                let cur_lod = dev.panel.lod;
                let lod_opts = [
                    (
                        "Low",
                        cur_lod == Some(LiftOffDistance::Low),
                        HitTarget::SelectLod(LiftOffDistance::Low),
                    ),
                    (
                        "Medium",
                        cur_lod == Some(LiftOffDistance::Medium),
                        HitTarget::SelectLod(LiftOffDistance::Medium),
                    ),
                    (
                        "High",
                        cur_lod == Some(LiftOffDistance::High),
                        HitTarget::SelectLod(LiftOffDistance::High),
                    ),
                ];
                let lw = measure_segmented_width(
                    &["Low", "Medium", "High"],
                    scale,
                    14.0 * scale,
                    12.0 * scale,
                );
                draw_segmented(
                    canvas,
                    right_card.right() - pad_x - lw,
                    ay + 8.0 * scale,
                    36.0 * scale,
                    scale,
                    theme,
                    &lod_opts,
                    14.0 * scale,
                    12.0 * scale,
                    enabled,
                    hits,
                );
            }
        }
    }

    left_card.bottom().max(right_card.bottom())
}

#[allow(clippy::too_many_arguments)]
fn render_mouse_buttons(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    stacked: bool,
    scale: f32,
    ctrl: &WorkbenchController,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let enabled = !dev.panel.is_read_only;
    let gap = 18.0 * scale;
    let pad_x = 22.0 * scale;
    let left_h = 336.0 * scale;

    let lw = (w * 0.28).clamp(260.0 * scale, 340.0 * scale);
    let rw = if stacked { w } else { w - lw - gap };
    let right_inner_w = (rw - pad_x * 2.0).max(120.0 * scale);

    let cat_labels: Vec<&str> = ActionCategory::ALL.iter().map(|c| c.label()).collect();
    let cats_h = wrap_pill_rows_height(
        &cat_labels,
        right_inner_w,
        12.5 * scale,
        14.0 * scale,
        32.0 * scale,
        6.0 * scale,
        8.0 * scale,
    );
    let presets = ButtonActionPreset::mouse_presets_for(ctrl.selected_action_category);
    let preset_labels: Vec<&str> = presets.iter().map(|p| p.display_label()).collect();
    let presets_h = wrap_pill_rows_height(
        &preset_labels,
        right_inner_w,
        12.5 * scale,
        14.0 * scale,
        32.0 * scale,
        6.0 * scale,
        8.0 * scale,
    );
    let action_cats_y_off = 72.0 * scale;
    let action_presets_y_off = action_cats_y_off + cats_h + 14.0 * scale;
    let action_h = action_presets_y_off + presets_h + 18.0 * scale;

    let save_w =
        measure_pill_width("Save Macro", 12.5 * scale, 18.0 * scale, false).max(112.0 * scale);
    let clr_w = measure_pill_width("Clear", 12.5 * scale, 14.0 * scale, false).max(66.0 * scale);
    let dly_w = measure_pill_width("+ 25 ms Delay", 12.5 * scale, 14.0 * scale, false);
    let rel_w = measure_pill_width("+ Release Key", 12.5 * scale, 14.0 * scale, false);
    let key_w = measure_pill_width("+ Key Step", 12.5 * scale, 14.0 * scale, false);
    let macro_btn_widths = [key_w, rel_w, dly_w, clr_w, save_w];
    let btn_gap = 8.0 * scale;
    let macro_btns_total_w: f32 =
        macro_btn_widths.iter().sum::<f32>() + btn_gap * (macro_btn_widths.len() - 1) as f32;
    let title_min_w = 240.0 * scale;
    let stack_macro_btns = right_inner_w < title_min_w + macro_btns_total_w + 16.0 * scale;
    let macro_btn_rows_h = if stack_macro_btns {
        wrap_width_rows_height(
            &macro_btn_widths,
            right_inner_w,
            34.0 * scale,
            6.0 * scale,
            btn_gap,
        )
    } else {
        34.0 * scale
    };
    let macro_well_y_off = if stack_macro_btns {
        68.0 * scale + macro_btn_rows_h + 14.0 * scale
    } else {
        72.0 * scale
    };
    let step_labels: Vec<String> = dev
        .panel
        .macro_steps
        .iter()
        .map(|s| human_macro_step(*s))
        .collect();
    let step_well_h = if step_labels.is_empty() {
        56.0 * scale
    } else {
        let refs: Vec<&str> = step_labels.iter().map(String::as_str).collect();
        let chips_h = wrap_pill_rows_height(
            &refs,
            (right_inner_w - 24.0 * scale).max(80.0 * scale),
            12.0 * scale,
            11.0 * scale,
            28.0 * scale,
            6.0 * scale,
            8.0 * scale,
        );
        (chips_h + 26.0 * scale).max(56.0 * scale)
    };
    let macro_h = macro_well_y_off + step_well_h + 20.0 * scale;

    let (left_card, action_card, macro_card) = if stacked {
        (
            ShellRect::new(x, y, w, left_h),
            ShellRect::new(x, y + left_h + gap, w, action_h),
            ShellRect::new(x, y + left_h + gap + action_h + gap, w, macro_h),
        )
    } else {
        (
            ShellRect::new(x, y, lw, left_h),
            ShellRect::new(x + lw + gap, y, rw, action_h),
            ShellRect::new(x + lw + gap, y + action_h + gap, rw, macro_h),
        )
    };

    draw_settings_card(canvas, left_card, scale, theme);
    let zone = ctrl.selected_mouse_zone;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            left_card.x + 18.0 * scale,
            left_card.y + 16.0 * scale,
            left_card.w - 86.0 * scale,
            22.0 * scale,
        ),
        "Click any button to remap",
        13.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_badge_pill(
        canvas,
        ShellRect::new(
            left_card.right() - 62.0 * scale,
            left_card.y + 14.0 * scale,
            46.0 * scale,
            24.0 * scale,
        ),
        zone.short_label(),
        scale,
        12.0 * scale,
        true,
        to_shell_color(theme.colors.accent_bg),
        to_shell_color(theme.colors.accent_border).with_alpha(96),
        to_shell_color(theme.colors.accent),
        None,
    );
    draw_mouse_button_schematic(
        canvas,
        ShellRect::new(
            left_card.x + 12.0 * scale,
            left_card.y + 44.0 * scale,
            left_card.w - 24.0 * scale,
            left_card.h - 56.0 * scale,
        ),
        scale,
        theme,
        dev.panel.dpi.as_ref(),
        zone,
        hits,
    );

    draw_settings_card(canvas, action_card, scale, theme);
    let current_binding = dev
        .panel
        .button_mappings
        .iter()
        .find(|m| m.control_id == zone.control_id())
        .map(|m| &m.action);
    let current_action_str = format_button_action(current_binding);

    let reset_w = measure_pill_width("Reset to Default", 12.5 * scale, 16.0 * scale, false)
        .max(134.0 * scale);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            action_card.right() - pad_x - reset_w,
            action_card.y + 18.0 * scale,
            reset_w,
            34.0 * scale,
        ),
        "Reset to Default",
        scale,
        theme,
        false,
        enabled,
        Some(HitTarget::SelectMouseActionPreset(
            ButtonActionPreset::Default,
        )),
        hits,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            action_card.x + pad_x,
            action_card.y + 16.0 * scale,
            (action_card.w - reset_w - pad_x * 2.0 - 8.0 * scale).max(80.0 * scale),
            22.0 * scale,
        ),
        zone.display_name(),
        16.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            action_card.x + pad_x,
            action_card.y + 39.0 * scale,
            (action_card.w - reset_w - pad_x * 2.0 - 8.0 * scale).max(80.0 * scale),
            18.0 * scale,
        ),
        format!("Current action: {current_action_str}"),
        12.5 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let mut cx = action_card.x + pad_x;
    let mut cy = action_card.y + action_cats_y_off;
    for cat in ActionCategory::ALL {
        let cw = measure_pill_width(cat.label(), 12.5 * scale, 14.0 * scale, false);
        if cx + cw > action_card.right() - pad_x && cx > action_card.x + pad_x {
            cx = action_card.x + pad_x;
            cy += 38.0 * scale;
        }
        draw_filter_pill(
            canvas,
            ShellRect::new(cx, cy, cw, 32.0 * scale),
            cat.label(),
            scale,
            theme,
            ctrl.selected_action_category == cat,
            true,
            false,
            Some(HitTarget::SelectActionCategory(cat)),
            hits,
        );
        cx += cw + 8.0 * scale;
    }

    let mut px = action_card.x + pad_x;
    let mut py = action_card.y + action_presets_y_off;
    for preset in presets {
        let lbl = preset.display_label();
        let pw = measure_pill_width(lbl, 12.5 * scale, 14.0 * scale, false);
        if px + pw > action_card.right() - pad_x && px > action_card.x + pad_x {
            px = action_card.x + pad_x;
            py += 38.0 * scale;
        }
        let active = current_binding.is_some_and(|a| *a == preset.to_action())
            || (current_binding.is_none() && *preset == ButtonActionPreset::Default);
        if active {
            draw_primary_cta(
                canvas,
                ShellRect::new(px, py, pw, 32.0 * scale),
                lbl,
                scale,
                theme,
                enabled,
                false,
                None,
                Some(HitTarget::SelectMouseActionPreset(*preset)),
                hits,
            );
        } else {
            draw_secondary_pill(
                canvas,
                ShellRect::new(px, py, pw, 32.0 * scale),
                lbl,
                scale,
                theme,
                false,
                enabled,
                Some(HitTarget::SelectMouseActionPreset(*preset)),
                hits,
            );
        }
        px += pw + 8.0 * scale;
    }

    draw_settings_card(canvas, macro_card, scale, theme);
    let title_w = if stack_macro_btns {
        right_inner_w
    } else {
        (right_inner_w - macro_btns_total_w - 16.0 * scale).max(title_min_w)
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            macro_card.x + pad_x,
            macro_card.y + 16.0 * scale,
            title_w,
            20.0 * scale,
        ),
        "Macro Builder · Slot 1",
        15.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            macro_card.x + pad_x,
            macro_card.y + 39.0 * scale,
            title_w,
            18.0 * scale,
        ),
        "Chain keystrokes and delays for any button",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let macro_buttons: [(&str, f32, bool, bool, HitTarget); 5] = [
        (
            "+ Key Step",
            key_w,
            false,
            enabled,
            HitTarget::AddMacroStep(MacroStep::KeyDown(0x10)),
        ),
        (
            "+ Release Key",
            rel_w,
            false,
            enabled,
            HitTarget::AddMacroStep(MacroStep::KeyUp(0x10)),
        ),
        (
            "+ 25 ms Delay",
            dly_w,
            false,
            enabled,
            HitTarget::AddMacroStep(MacroStep::DelayMs(25)),
        ),
        (
            "Clear",
            clr_w,
            false,
            enabled && !dev.panel.macro_steps.is_empty(),
            HitTarget::ClearMacroSteps,
        ),
        (
            "Save Macro",
            save_w,
            true,
            enabled && !dev.panel.macro_steps.is_empty(),
            HitTarget::SaveMacroSector,
        ),
    ];

    if stack_macro_btns {
        let mut bx = macro_card.x + pad_x;
        let mut by = macro_card.y + 68.0 * scale;
        for (lbl, bw, primary, is_en, target) in macro_buttons {
            if bx + bw > macro_card.right() - pad_x && bx > macro_card.x + pad_x {
                bx = macro_card.x + pad_x;
                by += 40.0 * scale;
            }
            let br = ShellRect::new(bx, by, bw, 34.0 * scale);
            if primary {
                draw_primary_cta(
                    canvas,
                    br,
                    lbl,
                    scale,
                    theme,
                    is_en,
                    false,
                    None,
                    Some(target),
                    hits,
                );
            } else {
                draw_secondary_pill(
                    canvas,
                    br,
                    lbl,
                    scale,
                    theme,
                    false,
                    is_en,
                    Some(target),
                    hits,
                );
            }
            bx += bw + btn_gap;
        }
    } else {
        let mut bx = macro_card.right() - pad_x - macro_btns_total_w;
        let by = macro_card.y + 18.0 * scale;
        for (lbl, bw, primary, is_en, target) in macro_buttons {
            let br = ShellRect::new(bx, by, bw, 34.0 * scale);
            if primary {
                draw_primary_cta(
                    canvas,
                    br,
                    lbl,
                    scale,
                    theme,
                    is_en,
                    false,
                    None,
                    Some(target),
                    hits,
                );
            } else {
                draw_secondary_pill(
                    canvas,
                    br,
                    lbl,
                    scale,
                    theme,
                    false,
                    is_en,
                    Some(target),
                    hits,
                );
            }
            bx += bw + btn_gap;
        }
    }

    let well = ShellRect::new(
        macro_card.x + pad_x,
        macro_card.y + macro_well_y_off,
        right_inner_w,
        step_well_h,
    );
    canvas.fill_rounded_rect(well, 10.0 * scale, to_shell_color(theme.colors.input_well));
    canvas.stroke_rounded_rect(
        well,
        10.0 * scale,
        (1.0 * scale).max(0.8),
        to_shell_color(theme.colors.border),
    );
    if step_labels.is_empty() {
        canvas.draw_text_no_ellipsis(
            well,
            "No macro steps added yet · Click + Key Step, + Release Key, or + 25 ms Delay",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Center,
        );
    } else {
        let mut mx = well.x + 12.0 * scale;
        let mut my = well.y + 13.0 * scale;
        for lbl in &step_labels {
            let mw = measure_pill_width(lbl, 12.0 * scale, 11.0 * scale, true);
            if mx + mw > well.right() - 12.0 * scale && mx > well.x + 12.0 * scale {
                mx = well.x + 12.0 * scale;
                my += 34.0 * scale;
            }
            draw_badge_pill(
                canvas,
                ShellRect::new(mx, my, mw, 28.0 * scale),
                lbl,
                scale,
                12.0 * scale,
                true,
                to_shell_color(theme.colors.surface_muted),
                to_shell_color(theme.colors.border_strong),
                to_shell_color(theme.colors.text_primary),
                None,
            );
            mx += mw + 8.0 * scale;
        }
    }

    left_card.bottom().max(macro_card.bottom())
}

#[allow(clippy::too_many_arguments)]
fn render_keyboard_lighting(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    reduced_motion: bool,
    ctrl: &WorkbenchController,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let enabled = !dev.panel.is_read_only;
    let pad_x = 20.0 * scale;

    let preview_h = 312.0 * scale;
    let preview_card = ShellRect::new(x, y, w, preview_h);
    draw_settings_card(canvas, preview_card, scale, theme);

    let zone = dev.panel.lighting.first().copied();
    let mode_idx = match zone.map(|z| z.effect) {
        Some(LightingEffect::Static { .. }) => 0u8,
        Some(LightingEffect::Breathing { .. }) => 1,
        Some(LightingEffect::ColorCycle { .. }) => 2,
        Some(LightingEffect::Off) | None => 3,
    };
    let brightness = zone.map_or(0, |z| z.brightness);
    let base_rgb = match zone.map(|z| z.effect) {
        Some(LightingEffect::Static { color } | LightingEffect::Breathing { color, .. }) => color,
        _ => RgbColor::new(127, 212, 255),
    };
    let mode_name = match mode_idx {
        0 => "Solid",
        1 => "Breathing",
        2 => "Color Cycle",
        _ => "Off",
    };

    let sync_w = measure_pill_width("Sync to All Devices", 12.5 * scale, 16.0 * scale, false);
    let paint_w = measure_pill_width("Paint Keys", 12.5 * scale, 16.0 * scale, false);
    let paint_active = dev.panel.per_key_paint_mode;

    draw_secondary_pill(
        canvas,
        ShellRect::new(
            preview_card.right() - pad_x - sync_w,
            preview_card.y + 14.0 * scale,
            sync_w,
            32.0 * scale,
        ),
        "Sync to All Devices",
        scale,
        theme,
        false,
        enabled,
        Some(HitTarget::SyncLightingAllDevices),
        hits,
    );
    if dev.panel.supports_per_key_rgb {
        let px = preview_card.right() - pad_x - sync_w - 8.0 * scale - paint_w;
        if paint_active {
            draw_primary_cta(
                canvas,
                ShellRect::new(px, preview_card.y + 14.0 * scale, paint_w, 32.0 * scale),
                "Paint Keys",
                scale,
                theme,
                enabled,
                false,
                None,
                Some(HitTarget::TogglePerKeyPaintMode),
                hits,
            );
        } else {
            draw_secondary_pill(
                canvas,
                ShellRect::new(px, preview_card.y + 14.0 * scale, paint_w, 32.0 * scale),
                "Paint Keys",
                scale,
                theme,
                false,
                enabled,
                Some(HitTarget::TogglePerKeyPaintMode),
                hits,
            );
        }
    }

    let caption = if paint_active {
        "Paint Keys active · Click any key to color it"
    } else {
        "Live keyboard lighting preview"
    };
    let cap_w = measure_ui_text(caption, 13.0 * scale, false) + 8.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 18.0 * scale,
            cap_w,
            24.0 * scale,
        ),
        caption,
        13.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    let badge_lbl = if mode_idx == 3 {
        "Off".to_string()
    } else {
        format!("{mode_name} · {brightness}%")
    };
    let bw = measure_pill_width(&badge_lbl, 12.0 * scale, 11.0 * scale, true);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            preview_card.x + pad_x + cap_w + 6.0 * scale,
            preview_card.y + 17.0 * scale,
            bw,
            24.0 * scale,
        ),
        &badge_lbl,
        scale,
        12.0 * scale,
        true,
        to_shell_color(theme.colors.accent_bg),
        to_shell_color(theme.colors.accent_border).with_alpha(96),
        to_shell_color(theme.colors.accent),
        None,
    );

    draw_tkl_studio_schematic(
        canvas,
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 56.0 * scale,
            preview_card.w - pad_x * 2.0,
            preview_h - 70.0 * scale,
        ),
        scale,
        theme,
        &dev.panel.lighting,
        dev.panel.per_key_preset,
        &dev.panel.per_key_painted,
        dev.panel.per_key_paint_mode,
        Some(&dev.panel.game_mode),
        &dev.panel.button_mappings,
        ctrl.selected_key_index,
        ctrl.animation_phase,
        reduced_motion,
        enabled,
        hits,
    );

    let row_h = 62.0 * scale;
    let inner_w = w - pad_x * 2.0;
    let mode_labels = ["Solid", "Breathing", "Color Cycle", "Off"];
    let mw = measure_segmented_width(&mode_labels, scale, 13.0 * scale, 12.0 * scale);
    let r1_stack = inner_w < 240.0 * scale + mw + 16.0 * scale;
    let r1_h = if r1_stack { 104.0 * scale } else { row_h };

    let sw_size = 28.0 * scale;
    let sw_gap = 8.0 * scale;
    let sw_total = 7.0 * sw_size + 6.0 * sw_gap;
    let pct_w = 48.0 * scale;
    let slider_w = 180.0 * scale;
    let r2_right_w = sw_total + 20.0 * scale + slider_w + 12.0 * scale + pct_w;
    let r2_stack = inner_w < 250.0 * scale + r2_right_w + 16.0 * scale;
    let r2_slider_below_swatches = r2_stack && inner_w < r2_right_w;
    let r2_h = if r2_slider_below_swatches {
        142.0 * scale
    } else if r2_stack {
        104.0 * scale
    } else {
        row_h
    };

    let zones = [
        ("FPS (WASD / ZQSD)", PerKeyPreset::FpsWasdZqsd),
        ("MOBA (QWER)", PerKeyPreset::MobaQwer),
        ("Arrows & Modifiers", PerKeyPreset::ArrowsModifiers),
        ("Clear", PerKeyPreset::Off),
    ];
    let zone_widths: Vec<f32> = zones
        .iter()
        .map(|(lbl, _)| {
            measure_pill_width(lbl, 12.5 * scale, 14.0 * scale, false).max(52.0 * scale)
        })
        .collect();
    let zones_total_w: f32 =
        zone_widths.iter().sum::<f32>() + 8.0 * scale * (zones.len() - 1) as f32;
    let r3_stack = inner_w < 260.0 * scale + zones_total_w + 16.0 * scale;
    let r3_h = if r3_stack {
        60.0 * scale
            + wrap_width_rows_height(
                &zone_widths,
                inner_w,
                32.0 * scale,
                6.0 * scale,
                8.0 * scale,
            )
            + 14.0 * scale
    } else {
        row_h
    };

    let save_theme_w = measure_pill_width("+ Save Theme", 12.5 * scale, 14.0 * scale, false);
    let custom_slice: Vec<_> = dev.panel.custom_themes.iter().rev().take(3).collect();
    let mut theme_widths: Vec<f32> = custom_slice
        .iter()
        .map(|c| measure_ui_text(c.name(), 12.5 * scale, false) + 34.0 * scale)
        .collect();
    theme_widths.push(save_theme_w);
    let themes_total_w: f32 =
        theme_widths.iter().sum::<f32>() + 8.0 * scale * (theme_widths.len() - 1) as f32;
    let r4_stack = inner_w < 250.0 * scale + themes_total_w + 16.0 * scale;
    let r4_h = if r4_stack {
        60.0 * scale
            + wrap_width_rows_height(
                &theme_widths,
                inner_w,
                32.0 * scale,
                6.0 * scale,
                8.0 * scale,
            )
            + 14.0 * scale
    } else {
        row_h
    };

    let total_settings_h = if dev.panel.supports_per_key_rgb {
        r1_h + r2_h + r3_h + r4_h
    } else {
        r1_h + r2_h
    };
    let settings_card =
        ShellRect::new(x, preview_card.bottom() + 14.0 * scale, w, total_settings_h);
    draw_settings_card(canvas, settings_card, scale, theme);

    let r1 = settings_card.y;
    let mode_opts = [
        ("Solid", mode_idx == 0, HitTarget::SelectLightingMode(0)),
        ("Breathing", mode_idx == 1, HitTarget::SelectLightingMode(1)),
        (
            "Color Cycle",
            mode_idx == 2,
            HitTarget::SelectLightingMode(2),
        ),
        ("Off", mode_idx == 3, HitTarget::SelectLightingMode(3)),
    ];
    let r1_text_w = if r1_stack {
        inner_w
    } else {
        (inner_w - mw - 16.0 * scale).max(120.0 * scale)
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r1 + 11.0 * scale,
            r1_text_w,
            20.0 * scale,
        ),
        "Lighting Mode",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r1 + 33.0 * scale,
            r1_text_w,
            18.0 * scale,
        ),
        "Choose an ambient effect or turn lights off",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    let (seg_x, seg_y) = if r1_stack {
        (settings_card.x + pad_x, r1 + 58.0 * scale)
    } else {
        (
            settings_card.right() - pad_x - mw,
            r1 + (r1_h - 36.0 * scale) * 0.5,
        )
    };
    draw_segmented(
        canvas,
        seg_x,
        seg_y,
        36.0 * scale,
        scale,
        theme,
        &mode_opts,
        13.0 * scale,
        12.0 * scale,
        enabled,
        hits,
    );

    let r2 = r1 + r1_h;
    canvas.draw_hline(
        settings_card.x + pad_x,
        r2,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let color_sub = if paint_active {
        format!(
            "Brush color: {}",
            human_color_name(dev.panel.per_key_paint_color)
        )
    } else {
        format!("Base color: {}", human_color_name(base_rgb))
    };
    let r2_text_w = if r2_stack {
        inner_w
    } else {
        (inner_w - r2_right_w - 16.0 * scale).max(160.0 * scale)
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r2 + 11.0 * scale,
            r2_text_w,
            20.0 * scale,
        ),
        "Color & Brightness",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r2 + 33.0 * scale,
            r2_text_w,
            18.0 * scale,
        ),
        color_sub,
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let pct_lbl = format!("{brightness}%");
    let (sw_start_x, sw_y, eff_slider_x, eff_slider_w, slider_row_y) = if r2_slider_below_swatches {
        let sw_x0 = settings_card.x + pad_x;
        let sw_y0 = r2 + 60.0 * scale;
        let sl_y0 = r2 + 100.0 * scale;
        let sl_w0 = (inner_w - pct_w - 12.0 * scale).max(100.0 * scale);
        (sw_x0, sw_y0, sw_x0, sl_w0, sl_y0)
    } else if r2_stack {
        let sl_x0 = settings_card.right() - pad_x - pct_w - 12.0 * scale - slider_w;
        (
            settings_card.x + pad_x,
            r2 + 62.0 * scale,
            sl_x0,
            slider_w,
            r2 + 64.0 * scale,
        )
    } else {
        let sl_x0 = settings_card.right() - pad_x - pct_w - 12.0 * scale - slider_w;
        (
            sl_x0 - 20.0 * scale - sw_total,
            r2 + (r2_h - sw_size) * 0.5,
            sl_x0,
            slider_w,
            r2 + (r2_h - 24.0 * scale) * 0.5,
        )
    };
    draw_slider(
        canvas,
        ShellRect::new(eff_slider_x, slider_row_y, eff_slider_w, 24.0 * scale),
        f32::from(brightness) / 100.0,
        scale,
        theme,
        enabled && mode_idx != 3,
        None,
        |tr| HitTarget::BrightnessSlider { track: tr },
        hits,
    );
    canvas.draw_mono_numeric_text(
        ShellRect::new(
            settings_card.right() - pad_x - pct_w,
            slider_row_y,
            pct_w,
            24.0 * scale,
        ),
        pct_lbl,
        14.0 * scale,
        800,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Right,
    );

    let mut swx = sw_start_x;
    let active_swatch_rgb = if paint_active {
        dev.panel.per_key_paint_color
    } else {
        base_rgb
    };
    for (idx, token) in ColorPalette::LIGHTSYNC_SWATCHES.iter().enumerate() {
        let sr = ShellRect::new(swx, sw_y, sw_size, sw_size);
        let is_sel = token.r == active_swatch_rgb.r
            && token.g == active_swatch_rgb.g
            && token.b == active_swatch_rgb.b;
        let col = rgb_to_shell(token.r, token.g, token.b);
        canvas.fill_rounded_rect(sr, 9.0 * scale, col);
        canvas.stroke_rounded_rect(
            sr,
            9.0 * scale,
            if is_sel {
                (2.2 * scale).max(1.8)
            } else {
                (1.0 * scale).max(0.8)
            },
            if is_sel {
                ShellColor::rgb(255, 255, 255)
            } else {
                ShellColor::rgba(255, 255, 255, 42)
            },
        );
        hits.push(HitRegion::new(
            sr,
            HitTarget::SelectLightingSwatch(idx),
            enabled,
        ));
        swx += sw_size + sw_gap;
    }

    if dev.panel.supports_per_key_rgb {
        let r3 = r2 + r2_h;
        canvas.draw_hline(
            settings_card.x + pad_x,
            r3,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        let r3_text_w = if r3_stack {
            inner_w
        } else {
            (inner_w - zones_total_w - 16.0 * scale).max(160.0 * scale)
        };
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r3 + 11.0 * scale,
                r3_text_w,
                20.0 * scale,
            ),
            "Quick Key Zones",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r3 + 33.0 * scale,
                r3_text_w,
                18.0 * scale,
            ),
            "Highlight gaming clusters in one click",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );

        if r3_stack {
            let mut zx = settings_card.x + pad_x;
            let mut zy = r3 + 60.0 * scale;
            for ((lbl, preset), zw) in zones.iter().zip(zone_widths.iter()) {
                if zx + *zw > settings_card.right() - pad_x && zx > settings_card.x + pad_x {
                    zx = settings_card.x + pad_x;
                    zy += 38.0 * scale;
                }
                draw_secondary_pill(
                    canvas,
                    ShellRect::new(zx, zy, *zw, 32.0 * scale),
                    lbl,
                    scale,
                    theme,
                    dev.panel.per_key_preset == *preset && *preset != PerKeyPreset::Off,
                    enabled,
                    Some(HitTarget::SelectPerKeyPreset(*preset)),
                    hits,
                );
                zx += *zw + 8.0 * scale;
            }
        } else {
            let mut zx = settings_card.right() - pad_x;
            for ((lbl, preset), zw) in zones.iter().zip(zone_widths.iter()).rev() {
                zx -= *zw;
                draw_secondary_pill(
                    canvas,
                    ShellRect::new(zx, r3 + (r3_h - 32.0 * scale) * 0.5, *zw, 32.0 * scale),
                    lbl,
                    scale,
                    theme,
                    dev.panel.per_key_preset == *preset && *preset != PerKeyPreset::Off,
                    enabled,
                    Some(HitTarget::SelectPerKeyPreset(*preset)),
                    hits,
                );
                zx -= 8.0 * scale;
            }
        }

        let r4 = r3 + r3_h;
        canvas.draw_hline(
            settings_card.x + pad_x,
            r4,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        let r4_text_w = if r4_stack {
            inner_w
        } else {
            (inner_w - themes_total_w - 16.0 * scale).max(160.0 * scale)
        };
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r4 + 11.0 * scale,
                r4_text_w,
                20.0 * scale,
            ),
            "Saved Themes",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r4 + 33.0 * scale,
                r4_text_w,
                18.0 * scale,
            ),
            "Switch between your custom color layouts",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );

        if r4_stack {
            let mut tx = settings_card.x + pad_x;
            let mut ty = r4 + 60.0 * scale;
            for (i, custom) in custom_slice.iter().enumerate() {
                let tw = theme_widths[i];
                if tx + tw > settings_card.right() - pad_x && tx > settings_card.x + pad_x {
                    tx = settings_card.x + pad_x;
                    ty += 38.0 * scale;
                }
                let tr = ShellRect::new(tx, ty, tw, 32.0 * scale);
                draw_badge_pill(
                    canvas,
                    tr,
                    custom.name(),
                    scale,
                    12.5 * scale,
                    false,
                    ShellColor::rgba(255, 255, 255, 12),
                    to_shell_color(theme.colors.border_strong),
                    to_shell_color(theme.colors.text_primary),
                    Some(to_shell_color(theme.colors.accent)),
                );
                hits.push(HitRegion::new(
                    tr,
                    HitTarget::SelectCustomPerKeyTheme(custom.name().to_string()),
                    enabled,
                ));
                tx += tw + 8.0 * scale;
            }
            if tx + save_theme_w > settings_card.right() - pad_x && tx > settings_card.x + pad_x {
                tx = settings_card.x + pad_x;
                ty += 38.0 * scale;
            }
            draw_secondary_pill(
                canvas,
                ShellRect::new(tx, ty, save_theme_w, 32.0 * scale),
                "+ Save Theme",
                scale,
                theme,
                true,
                enabled,
                Some(HitTarget::SaveCustomPerKeyTheme),
                hits,
            );
        } else {
            let mut tx = settings_card.right() - pad_x - save_theme_w;
            draw_secondary_pill(
                canvas,
                ShellRect::new(
                    tx,
                    r4 + (r4_h - 32.0 * scale) * 0.5,
                    save_theme_w,
                    32.0 * scale,
                ),
                "+ Save Theme",
                scale,
                theme,
                true,
                enabled,
                Some(HitTarget::SaveCustomPerKeyTheme),
                hits,
            );
            for (i, custom) in custom_slice.iter().enumerate() {
                let tw = theme_widths[i];
                tx -= tw + 8.0 * scale;
                let tr = ShellRect::new(tx, r4 + (r4_h - 32.0 * scale) * 0.5, tw, 32.0 * scale);
                draw_badge_pill(
                    canvas,
                    tr,
                    custom.name(),
                    scale,
                    12.5 * scale,
                    false,
                    ShellColor::rgba(255, 255, 255, 12),
                    to_shell_color(theme.colors.border_strong),
                    to_shell_color(theme.colors.text_primary),
                    Some(to_shell_color(theme.colors.accent)),
                );
                hits.push(HitRegion::new(
                    tr,
                    HitTarget::SelectCustomPerKeyTheme(custom.name().to_string()),
                    enabled,
                ));
            }
        }
    }

    settings_card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn render_keyboard_keys(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    reduced_motion: bool,
    ctrl: &WorkbenchController,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let enabled = !dev.panel.is_read_only;
    let pad_x = 20.0 * scale;

    let preview_h = 300.0 * scale;
    let preview_card = ShellRect::new(x, y, w, preview_h);
    draw_settings_card(canvas, preview_card, scale, theme);

    let key_idx = ctrl.selected_key_index.min(TKL_KEYS.len() - 1);
    let key_spec = &TKL_KEYS[key_idx];
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 16.0 * scale,
            w - pad_x * 2.0,
            22.0 * scale,
        ),
        format!("Selected key: {} · Click any key to remap", key_spec.label),
        13.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_tkl_studio_schematic(
        canvas,
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 46.0 * scale,
            w - pad_x * 2.0,
            preview_h - 60.0 * scale,
        ),
        scale,
        theme,
        &dev.panel.lighting,
        dev.panel.per_key_preset,
        &dev.panel.per_key_painted,
        false,
        Some(&dev.panel.game_mode),
        &dev.panel.button_mappings,
        key_idx,
        ctrl.animation_phase,
        reduced_motion,
        enabled,
        hits,
    );

    let inner_w = (w - pad_x * 2.0).max(120.0 * scale);
    let cat_labels: Vec<&str> = ActionCategory::ALL.iter().map(|c| c.label()).collect();
    let cats_h = wrap_pill_rows_height(
        &cat_labels,
        inner_w,
        12.0 * scale,
        12.0 * scale,
        30.0 * scale,
        6.0 * scale,
        8.0 * scale,
    );
    let key_presets = ButtonActionPreset::key_presets_for(ctrl.selected_action_category);
    let preset_labels: Vec<&str> = key_presets.iter().map(|p| p.display_label()).collect();
    let presets_h = wrap_pill_rows_height(
        &preset_labels,
        inner_w,
        12.5 * scale,
        13.0 * scale,
        30.0 * scale,
        6.0 * scale,
        8.0 * scale,
    );
    let cats_y_off = 46.0 * scale;
    let presets_y_off = cats_y_off + cats_h + 10.0 * scale;
    let action_row_h = presets_y_off + presets_h + 16.0 * scale;

    let gm_items = [("Win", 0xE3u8), ("Menu", 0x65), ("Alt", 0xE2)];
    let enable_w = measure_pill_width("Enable All", 12.5 * scale, 14.0 * scale, false);
    let mut gm_widths: Vec<f32> = gm_items
        .iter()
        .map(|(lbl, _)| measure_pill_width(lbl, 12.5 * scale, 14.0 * scale, false))
        .collect();
    gm_widths.push(enable_w);
    let gm_total_w: f32 =
        gm_widths.iter().sum::<f32>() + 8.0 * scale * (gm_widths.len() - 1) as f32;
    let gm_stack = inner_w < 250.0 * scale + gm_total_w + 16.0 * scale;
    let gm_h = if !dev.panel.supports_game_mode {
        0.0
    } else if gm_stack {
        62.0 * scale
            + wrap_width_rows_height(&gm_widths, inner_w, 32.0 * scale, 6.0 * scale, 8.0 * scale)
            + 14.0 * scale
    } else {
        72.0 * scale
    };
    let fn_h = if dev.panel.supports_fn_inversion {
        68.0 * scale
    } else {
        0.0
    };
    let card = ShellRect::new(
        x,
        preview_card.bottom() + 14.0 * scale,
        w,
        action_row_h + gm_h + fn_h,
    );
    draw_settings_card(canvas, card, scale, theme);

    let current_binding = dev
        .panel
        .button_mappings
        .iter()
        .find(|m| m.control_id == key_spec.control_id)
        .map(|m| &m.action);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            card.y + 16.0 * scale,
            inner_w * 0.52,
            22.0 * scale,
        ),
        format!("{} Key Action", key_spec.label),
        15.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x + inner_w * 0.48,
            card.y + 17.0 * scale,
            inner_w * 0.52,
            20.0 * scale,
        ),
        format!("Current: {}", format_button_action(current_binding)),
        12.5 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Right,
    );

    let mut cx = card.x + pad_x;
    let mut cy = card.y + cats_y_off;
    for cat in ActionCategory::ALL {
        let cw = measure_pill_width(cat.label(), 12.0 * scale, 12.0 * scale, false);
        if cx + cw > card.right() - pad_x && cx > card.x + pad_x {
            cx = card.x + pad_x;
            cy += 36.0 * scale;
        }
        draw_filter_pill(
            canvas,
            ShellRect::new(cx, cy, cw, 30.0 * scale),
            cat.label(),
            scale,
            theme,
            ctrl.selected_action_category == cat,
            true,
            false,
            Some(HitTarget::SelectActionCategory(cat)),
            hits,
        );
        cx += cw + 8.0 * scale;
    }
    let mut px = card.x + pad_x;
    let mut py = card.y + presets_y_off;
    for preset in key_presets {
        let lbl = preset.display_label();
        let pw = measure_pill_width(lbl, 12.5 * scale, 13.0 * scale, false);
        if px + pw > card.right() - pad_x && px > card.x + pad_x {
            px = card.x + pad_x;
            py += 36.0 * scale;
        }
        let active = current_binding.is_some_and(|a| *a == preset.to_action())
            || (current_binding.is_none() && *preset == ButtonActionPreset::Default);
        draw_secondary_pill(
            canvas,
            ShellRect::new(px, py, pw, 30.0 * scale),
            lbl,
            scale,
            theme,
            active,
            enabled,
            Some(HitTarget::SelectKeyActionPreset(*preset)),
            hits,
        );
        px += pw + 8.0 * scale;
    }

    let mut ry = card.y + action_row_h;
    if dev.panel.supports_game_mode {
        canvas.draw_hline(
            card.x + pad_x,
            ry,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        let gm_text_w = if gm_stack {
            inner_w
        } else {
            (inner_w - gm_total_w - 16.0 * scale).max(160.0 * scale)
        };
        canvas.draw_text_no_ellipsis(
            ShellRect::new(card.x + pad_x, ry + 14.0 * scale, gm_text_w, 20.0 * scale),
            "Game Mode",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(card.x + pad_x, ry + 36.0 * scale, gm_text_w, 18.0 * scale),
            "Disable keys to avoid accidental hits",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        let disabled = dev.panel.game_mode.disabled_usages();
        if gm_stack {
            let mut gx = card.x + pad_x;
            let mut gy = ry + 62.0 * scale;
            for (i, (lbl, usage)) in gm_items.iter().enumerate() {
                let bw = gm_widths[i];
                if gx + bw > card.right() - pad_x && gx > card.x + pad_x {
                    gx = card.x + pad_x;
                    gy += 38.0 * scale;
                }
                draw_secondary_pill(
                    canvas,
                    ShellRect::new(gx, gy, bw, 32.0 * scale),
                    lbl,
                    scale,
                    theme,
                    disabled.contains(usage),
                    enabled,
                    Some(HitTarget::ToggleGameModeKey(*usage)),
                    hits,
                );
                gx += bw + 8.0 * scale;
            }
            if gx + enable_w > card.right() - pad_x && gx > card.x + pad_x {
                gx = card.x + pad_x;
                gy += 38.0 * scale;
            }
            draw_secondary_pill(
                canvas,
                ShellRect::new(gx, gy, enable_w, 32.0 * scale),
                "Enable All",
                scale,
                theme,
                false,
                enabled,
                Some(HitTarget::EnableAllGameModeKeys),
                hits,
            );
        } else {
            let mut gx = card.right() - pad_x - enable_w;
            draw_secondary_pill(
                canvas,
                ShellRect::new(gx, ry + 20.0 * scale, enable_w, 32.0 * scale),
                "Enable All",
                scale,
                theme,
                false,
                enabled,
                Some(HitTarget::EnableAllGameModeKeys),
                hits,
            );
            for (i, (lbl, usage)) in gm_items.iter().enumerate().rev() {
                let bw = gm_widths[i];
                gx -= bw + 8.0 * scale;
                draw_secondary_pill(
                    canvas,
                    ShellRect::new(gx, ry + 20.0 * scale, bw, 32.0 * scale),
                    lbl,
                    scale,
                    theme,
                    disabled.contains(usage),
                    enabled,
                    Some(HitTarget::ToggleGameModeKey(*usage)),
                    hits,
                );
            }
        }
        ry += gm_h;
    }

    if dev.panel.supports_fn_inversion {
        canvas.draw_hline(
            card.x + pad_x,
            ry,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                card.x + pad_x,
                ry + 13.0 * scale,
                inner_w - 80.0 * scale,
                20.0 * scale,
            ),
            "Fn Key Inversion",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                card.x + pad_x,
                ry + 35.0 * scale,
                inner_w - 80.0 * scale,
                18.0 * scale,
            ),
            "Use media shortcuts on F1-F12 without holding Fn",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        let inverted = dev.panel.fn_inversion.is_some_and(|s| s.inverted);
        draw_toggle(
            canvas,
            card.right() - pad_x - 52.0 * scale,
            ry + fn_h * 0.5,
            scale,
            theme,
            inverted,
            enabled,
            false,
            Some(HitTarget::ToggleFnInversion),
            hits,
        );
    }

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn render_headset_sound(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    stacked: bool,
    scale: f32,
    reduced_motion: bool,
    ctrl: &WorkbenchController,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let enabled = !dev.panel.is_read_only;
    let gap = 18.0 * scale;

    let has_sidetone = dev.panel.supports_sidetone;
    let has_eq = dev.panel.supports_headset_eq && dev.panel.headset_eq.is_some();
    let st_h = if has_sidetone { 78.0 * scale } else { 0.0 };
    let eq_h = if has_eq { 296.0 * scale } else { 0.0 };
    let right_h = (st_h + eq_h).max(96.0 * scale);
    let left_h = if stacked {
        246.0 * scale
    } else {
        292.0 * scale
    };

    let (left_card, right_card) = if stacked {
        (
            ShellRect::new(x, y, w, left_h),
            ShellRect::new(x, y + left_h + gap, w, right_h),
        )
    } else {
        let lw = (w * 0.28).clamp(260.0 * scale, 340.0 * scale);
        (
            ShellRect::new(x, y, lw, left_h),
            ShellRect::new(x + lw + gap, y, w - lw - gap, right_h),
        )
    };

    draw_settings_card(canvas, left_card, scale, theme);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            left_card.x + 18.0 * scale,
            left_card.y + 18.0 * scale,
            left_card.w - 110.0 * scale,
            22.0 * scale,
        ),
        "Acoustic Monitor",
        13.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    if has_eq {
        let preset_pill = format!("{} EQ", eq_short_label(dev.panel.headset_eq_preset));
        let pw = measure_pill_width(&preset_pill, 12.0 * scale, 11.0 * scale, false);
        draw_badge_pill(
            canvas,
            ShellRect::new(
                left_card.right() - 16.0 * scale - pw,
                left_card.y + 15.0 * scale,
                pw,
                26.0 * scale,
            ),
            &preset_pill,
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
            None,
        );
    }

    draw_headset_studio_visual(
        canvas,
        ShellRect::new(
            left_card.x + 18.0 * scale,
            left_card.y + 46.0 * scale,
            left_card.w - 36.0 * scale,
            left_card.h - 102.0 * scale,
        ),
        scale,
        theme,
        dev.panel.sidetone,
        ctrl.animation_phase,
        reduced_motion,
    );

    let st_pct = dev.panel.sidetone.map_or(0, |s| s.as_percent());
    let live_lbl = match dev.panel.auto_power_off {
        Some(t) if dev.panel.supports_auto_power_off => {
            format!("Sidetone {st_pct}% · Auto Sleep {t}")
        }
        _ => format!("Sidetone {st_pct}%"),
    };
    let live_w = (measure_ui_text(&live_lbl, 12.0 * scale, true) + 34.0 * scale)
        .min(left_card.w - 24.0 * scale);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            left_card.x + (left_card.w - live_w) * 0.5,
            left_card.bottom() - 46.0 * scale,
            live_w,
            30.0 * scale,
        ),
        &live_lbl,
        scale,
        12.0 * scale,
        true,
        ShellColor::rgba(0, 0, 0, 96),
        to_shell_color(theme.colors.border_strong),
        to_shell_color(theme.colors.text_primary),
        Some(to_shell_color(theme.colors.success)),
    );

    draw_settings_card(canvas, right_card, scale, theme);
    let pad_x = 22.0 * scale;
    let inner_w = right_card.w - pad_x * 2.0;
    let mut ry = right_card.y;

    if has_sidetone {
        let pct_str = format!("{st_pct}%");
        let pct_w = 50.0 * scale;
        let sl_w = (inner_w * 0.34).clamp(140.0 * scale, 220.0 * scale);
        let sl_x = right_card.right() - pad_x - pct_w - 14.0 * scale - sl_w;
        let label_w = (sl_x - right_card.x - pad_x - 12.0 * scale).max(120.0 * scale);
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ry + 16.0 * scale,
                label_w,
                22.0 * scale,
            ),
            "Sidetone",
            15.0 * scale,
            800,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ry + 40.0 * scale,
                label_w,
                18.0 * scale,
            ),
            "Hear your own voice naturally through the headset",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        draw_slider(
            canvas,
            ShellRect::new(sl_x, ry + (st_h - 24.0 * scale) * 0.5, sl_w, 24.0 * scale),
            f32::from(st_pct) / 100.0,
            scale,
            theme,
            enabled,
            None,
            |tr| HitTarget::SidetoneSlider { track: tr },
            hits,
        );
        canvas.draw_mono_numeric_text(
            ShellRect::new(
                right_card.right() - pad_x - pct_w,
                ry + (st_h - 24.0 * scale) * 0.5,
                pct_w,
                24.0 * scale,
            ),
            pct_str,
            15.0 * scale,
            800,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Right,
        );
        ry += st_h;
    }

    if let Some(eq) = dev.panel.headset_eq.as_ref().filter(|_| has_eq) {
        if has_sidetone {
            canvas.draw_hline(
                right_card.x + pad_x,
                ry,
                inner_w,
                to_shell_color(theme.colors.border),
            );
        }
        let cur_preset = dev.panel.headset_eq_preset;
        let eq_opts = [
            (
                "Flat",
                cur_preset == Some(HeadsetEqPreset::Flat),
                HitTarget::SelectHeadsetEqPreset(HeadsetEqPreset::Flat),
            ),
            (
                "Bass",
                cur_preset == Some(HeadsetEqPreset::BassBoost),
                HitTarget::SelectHeadsetEqPreset(HeadsetEqPreset::BassBoost),
            ),
            (
                "FPS",
                cur_preset == Some(HeadsetEqPreset::FpsFootsteps),
                HitTarget::SelectHeadsetEqPreset(HeadsetEqPreset::FpsFootsteps),
            ),
            (
                "Voice",
                cur_preset == Some(HeadsetEqPreset::VoiceClarity),
                HitTarget::SelectHeadsetEqPreset(HeadsetEqPreset::VoiceClarity),
            ),
        ];
        let seg_w = measure_segmented_width(
            &["Flat", "Bass", "FPS", "Voice"],
            scale,
            14.0 * scale,
            12.0 * scale,
        );
        draw_segmented(
            canvas,
            right_card.right() - pad_x - seg_w,
            ry + 18.0 * scale,
            36.0 * scale,
            scale,
            theme,
            &eq_opts,
            14.0 * scale,
            12.0 * scale,
            enabled,
            hits,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ry + 16.0 * scale,
                inner_w - seg_w - 14.0 * scale,
                22.0 * scale,
            ),
            "Equalizer",
            15.0 * scale,
            800,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ry + 38.0 * scale,
                inner_w - seg_w - 14.0 * scale,
                18.0 * scale,
            ),
            "Tune headset sound profile directly on hardware",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );

        let well = ShellRect::new(
            right_card.x + pad_x,
            ry + 68.0 * scale,
            inner_w,
            206.0 * scale,
        );
        canvas.fill_rounded_rect(well, 12.0 * scale, to_shell_color(theme.colors.input_well));
        canvas.stroke_rounded_rect(
            well,
            12.0 * scale,
            (1.0 * scale).max(0.8),
            to_shell_color(theme.colors.border),
        );

        let n = eq.gains_db.len().max(1);
        let compact = n > 5;
        let col_w = (well.w - 20.0 * scale) / n as f32;
        let track_top = well.y + 38.0 * scale;
        let track_h = 128.0 * scale;
        let track_mid = track_top + track_h * 0.5;
        let min_db = f32::from(eq.info.db_min.min(-1));
        let max_db = f32::from(eq.info.db_max.max(1));
        let db_span = (max_db - min_db).max(2.0);
        let accent = to_shell_color(theme.colors.accent);

        for (i, &gain_db) in eq.gains_db.iter().enumerate() {
            let cx = well.x + 10.0 * scale + (i as f32 + 0.5) * col_w;
            let gain_txt = if compact {
                if gain_db > 0 {
                    format!("+{gain_db}")
                } else {
                    format!("{gain_db}")
                }
            } else if gain_db > 0 {
                format!("+{gain_db} dB")
            } else {
                format!("{gain_db} dB")
            };
            canvas.draw_mono_numeric_text(
                ShellRect::new(
                    cx - col_w * 0.48,
                    well.y + 11.0 * scale,
                    col_w * 0.96,
                    18.0 * scale,
                ),
                gain_txt,
                if compact { 11.0 * scale } else { 12.0 * scale },
                700,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Center,
            );

            let tr_w = (6.0 * scale).max(3.5);
            let track_rect = ShellRect::new(cx - tr_w * 0.5, track_top, tr_w, track_h);
            canvas.fill_rounded_rect(
                track_rect,
                tr_w * 0.5,
                to_shell_color(theme.colors.surface_raised),
            );

            let norm = ((max_db - f32::from(gain_db)) / db_span).clamp(0.0, 1.0);
            let thumb_y = track_top + norm * track_h;
            let fill_y0 = thumb_y.min(track_mid);
            let fill_h = (thumb_y - track_mid).abs();
            if fill_h > 1.0 {
                canvas.fill_rounded_rect(
                    ShellRect::new(cx - tr_w * 0.5, fill_y0, tr_w, fill_h),
                    tr_w * 0.5,
                    accent,
                );
            }

            let thumb_r = 10.0 * scale;
            canvas.fill_circle(cx, thumb_y, thumb_r, ShellColor::rgb(255, 255, 255));
            canvas.stroke_circle(cx, thumb_y, thumb_r, (2.5 * scale).max(1.8), accent);

            let hit_rect = ShellRect::new(
                cx - (col_w * 0.42).max(18.0 * scale),
                track_top - 10.0 * scale,
                (col_w * 0.84).max(36.0 * scale),
                track_h + 20.0 * scale,
            );
            hits.push(HitRegion::new(
                hit_rect,
                HitTarget::HeadsetEqBandSlider {
                    band_index: i,
                    track: ShellRect::new(cx, track_top, tr_w, track_h),
                },
                enabled,
            ));

            let freq_hz = eq.info.frequencies_hz.get(i).copied().unwrap_or(1000);
            let freq_lbl = format_eq_freq(freq_hz, compact);
            canvas.draw_mono_numeric_text(
                ShellRect::new(
                    cx - col_w * 0.48,
                    track_top + track_h + 12.0 * scale,
                    col_w * 0.96,
                    18.0 * scale,
                ),
                freq_lbl,
                if compact { 11.0 * scale } else { 12.0 * scale },
                600,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Center,
            );
        }
    }

    if !has_sidetone && !has_eq {
        canvas.draw_text_no_ellipsis(
            right_card,
            "No adjustable sound controls reported by this headset.",
            13.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Center,
        );
    }

    left_card.bottom().max(right_card.bottom())
}

#[allow(clippy::too_many_arguments)]
fn render_headset_power(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let enabled = !dev.panel.is_read_only;
    let pad_x = 22.0 * scale;
    let row_h = 78.0 * scale;
    let rows = if dev.panel.supports_auto_power_off {
        2
    } else {
        1
    };
    let card = ShellRect::new(x, y, w, row_h * rows as f32);
    draw_settings_card(canvas, card, scale, theme);
    let mut ry = card.y;

    if dev.panel.supports_auto_power_off {
        let cur = dev.panel.auto_power_off;
        let t0 = AutoPowerOffTimeout::disabled();
        let t5 = AutoPowerOffTimeout::new(5);
        let t15 = AutoPowerOffTimeout::new(15);
        let t30 = AutoPowerOffTimeout::new(30);
        let t60 = AutoPowerOffTimeout::new(60);
        let opts = [
            ("Off", cur == Some(t0), HitTarget::SelectAutoPowerOff(t0)),
            ("5 min", cur == Some(t5), HitTarget::SelectAutoPowerOff(t5)),
            (
                "15 min",
                cur == Some(t15),
                HitTarget::SelectAutoPowerOff(t15),
            ),
            (
                "30 min",
                cur == Some(t30),
                HitTarget::SelectAutoPowerOff(t30),
            ),
            (
                "60 min",
                cur == Some(t60),
                HitTarget::SelectAutoPowerOff(t60),
            ),
        ];
        let seg_w = measure_segmented_width(
            &["Off", "5 min", "15 min", "30 min", "60 min"],
            scale,
            12.0 * scale,
            12.0 * scale,
        );
        draw_segmented(
            canvas,
            card.right() - pad_x - seg_w,
            ry + (row_h - 36.0 * scale) * 0.5,
            36.0 * scale,
            scale,
            theme,
            &opts,
            12.0 * scale,
            12.0 * scale,
            enabled,
            hits,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                card.x + pad_x,
                ry + 18.0 * scale,
                w - pad_x * 2.0 - seg_w - 16.0 * scale,
                22.0 * scale,
            ),
            "Auto Sleep",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                card.x + pad_x,
                ry + 41.0 * scale,
                w - pad_x * 2.0 - seg_w - 16.0 * scale,
                18.0 * scale,
            ),
            "Turn off headset audio automatically after inactivity",
            12.5 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        ry += row_h;
        canvas.draw_hline(
            card.x + pad_x,
            ry,
            w - pad_x * 2.0,
            to_shell_color(theme.colors.border),
        );
    }

    let (status_desc, pill_lbl) = if let Some(pct) = dev.summary.battery_percentage {
        (format!("{pct}% battery · Wireless"), format!("{pct}%"))
    } else {
        (
            "Connected directly over USB · Always powered".to_string(),
            "USB Active".to_string(),
        )
    };
    let pw = measure_pill_width(&pill_lbl, 12.0 * scale, 12.0 * scale, false);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - pw,
            ry + (row_h - 28.0 * scale) * 0.5,
            pw,
            28.0 * scale,
        ),
        &pill_lbl,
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
            card.x + pad_x,
            ry + 18.0 * scale,
            w - pad_x * 2.0 - pw - 16.0 * scale,
            22.0 * scale,
        ),
        "Power & Connection",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            ry + 41.0 * scale,
            w - pad_x * 2.0 - pw - 16.0 * scale,
            18.0 * scale,
        ),
        status_desc,
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn render_profiles_tab(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let enabled = !dev.panel.is_read_only;
    let gap = 16.0 * scale;
    let slots = &dev.panel.slots;
    let cols = if w / scale >= 760.0 {
        slots.len().clamp(1, 3)
    } else {
        1
    };
    let card_w = (w - gap * (cols - 1) as f32) / cols as f32;
    let card_h = 104.0 * scale;
    let rows = slots.len().div_ceil(cols.max(1));

    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            if let Some(slot) = slots.get(idx) {
                let cr = ShellRect::new(
                    x + c as f32 * (card_w + gap),
                    y + r as f32 * (card_h + gap),
                    card_w,
                    card_h,
                );
                let active = slot.slot == dev.panel.active_slot;
                canvas.fill_rounded_rect(
                    cr,
                    f32::from(theme.radius.card) * scale,
                    if active {
                        to_shell_color(theme.colors.surface_muted)
                    } else {
                        to_shell_color(theme.colors.surface)
                    },
                );
                canvas.stroke_rounded_rect(
                    cr,
                    f32::from(theme.radius.card) * scale,
                    if active {
                        (1.5 * scale).max(1.2)
                    } else {
                        (1.0 * scale).max(0.8)
                    },
                    if active {
                        to_shell_color(theme.colors.accent)
                    } else {
                        to_shell_color(theme.colors.border_strong)
                    },
                );
                let kicker = format!("Profile {}", slot.slot + 1);
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        cr.x + 16.0 * scale,
                        cr.y + 14.0 * scale,
                        cr.w - 100.0 * scale,
                        18.0 * scale,
                    ),
                    kicker,
                    12.0 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_tertiary),
                    TextAlign::Left,
                );
                if active {
                    draw_badge_pill(
                        canvas,
                        ShellRect::new(
                            cr.right() - 84.0 * scale,
                            cr.y + 12.0 * scale,
                            70.0 * scale,
                            22.0 * scale,
                        ),
                        "Active",
                        scale,
                        12.0 * scale,
                        false,
                        to_shell_color(theme.colors.success_bg),
                        to_shell_color(theme.colors.success_border),
                        to_shell_color(theme.colors.success),
                        Some(to_shell_color(theme.colors.success)),
                    );
                }
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        cr.x + 16.0 * scale,
                        cr.y + 38.0 * scale,
                        cr.w - 32.0 * scale,
                        22.0 * scale,
                    ),
                    &slot.name,
                    15.5 * scale,
                    800,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                let summary = slot_factual_summary(slot);
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        cr.x + 16.0 * scale,
                        cr.y + 66.0 * scale,
                        cr.w - 32.0 * scale,
                        18.0 * scale,
                    ),
                    summary,
                    12.0 * scale,
                    600,
                    true,
                    to_shell_color(theme.colors.text_secondary),
                    TextAlign::Left,
                );
                hits.push(HitRegion::new(
                    cr,
                    HitTarget::SelectSlot(slot.slot),
                    enabled,
                ));
            }
        }
    }

    let transfer_y = y + rows.max(1) as f32 * (card_h + gap) + 6.0 * scale;
    let row_h = 74.0 * scale;
    let card = ShellRect::new(x, transfer_y, w, row_h * 2.0);
    draw_settings_card(canvas, card, scale, theme);
    let pad_x = 22.0 * scale;

    let backup_sub = dev.panel.last_backup_label.as_deref().map_or_else(
        || "No backup saved yet".to_string(),
        |b| format!("Automatic safety snapshot: {b}"),
    );
    let rb_w = measure_pill_width("Restore Backup", 12.5 * scale, 16.0 * scale, false);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - rb_w,
            card.y + (row_h - 34.0 * scale) * 0.5,
            rb_w,
            34.0 * scale,
        ),
        "Restore Backup",
        scale,
        theme,
        false,
        enabled && dev.panel.last_backup_label.is_some(),
        Some(HitTarget::RestoreLatestBackup),
        hits,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            card.y + 16.0 * scale,
            w - pad_x * 2.0 - rb_w - 16.0 * scale,
            22.0 * scale,
        ),
        "Restore Last Backup",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text(
        ShellRect::new(
            card.x + pad_x,
            card.y + 40.0 * scale,
            w - pad_x * 2.0 - rb_w - 16.0 * scale,
            18.0 * scale,
        ),
        backup_sub,
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
        false,
    );

    let r2 = card.y + row_h;
    canvas.draw_hline(
        card.x + pad_x,
        r2,
        w - pad_x * 2.0,
        to_shell_color(theme.colors.border),
    );
    let imp_w = measure_pill_width("Import JSON", 12.5 * scale, 16.0 * scale, false);
    let exp_w = measure_pill_width("Export JSON", 12.5 * scale, 16.0 * scale, false);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - imp_w,
            r2 + (row_h - 34.0 * scale) * 0.5,
            imp_w,
            34.0 * scale,
        ),
        "Import JSON",
        scale,
        theme,
        false,
        enabled,
        Some(HitTarget::ImportProfileJson),
        hits,
    );
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - imp_w - 8.0 * scale - exp_w,
            r2 + (row_h - 34.0 * scale) * 0.5,
            exp_w,
            34.0 * scale,
        ),
        "Export JSON",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::ExportProfileJson),
        hits,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            r2 + 16.0 * scale,
            w - pad_x * 2.0 - imp_w - exp_w - 28.0 * scale,
            22.0 * scale,
        ),
        "Portable Profile File",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            r2 + 40.0 * scale,
            w - pad_x * 2.0 - imp_w - exp_w - 28.0 * scale,
            18.0 * scale,
        ),
        "Export or import this profile as a JSON file",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    card.bottom()
}

fn compact_model_name(full_name: &str) -> String {
    short_device_name(full_name)
        .split_whitespace()
        .filter(|tok| {
            !tok.eq_ignore_ascii_case("LIGHTSPEED") && !tok.eq_ignore_ascii_case("Headset")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn slot_factual_summary(slot: &domain::OnboardProfile) -> String {
    if let Some(dpi) = &slot.dpi {
        let cur = dpi
            .stages
            .iter()
            .find(|s| s.index == dpi.active_stage)
            .map_or(800, |s| s.x);
        let hz = slot.polling_rate.map_or(1000, PollingRate::as_hz);
        format!("{cur} DPI · {hz} Hz · {} stages", dpi.stages.len())
    } else if let Some(z) = slot.lighting.first() {
        let (mode, name) = match z.effect {
            LightingEffect::Static { color } => ("Solid", human_color_name(color)),
            LightingEffect::Breathing { color, .. } => ("Breathing", human_color_name(color)),
            LightingEffect::ColorCycle { .. } => ("Color Cycle", "Spectrum"),
            LightingEffect::Off => ("Off", "Dark"),
        };
        if matches!(z.effect, LightingEffect::Off) {
            "Lights Off".to_string()
        } else {
            format!("{mode} {name} · {}%", z.brightness)
        }
    } else {
        "Onboard profile".to_string()
    }
}

fn human_macro_step(step: MacroStep) -> String {
    match step {
        MacroStep::KeyDown(0x10) => "Press M".to_string(),
        MacroStep::KeyUp(0x10) => "Release M".to_string(),
        MacroStep::KeyDown(usage) => format!("Press Key {usage}"),
        MacroStep::KeyUp(usage) => format!("Release Key {usage}"),
        MacroStep::MouseDown(btn) => format!("Press Mouse {btn}"),
        MacroStep::MouseUp(btn) => format!("Release Mouse {btn}"),
        MacroStep::ConsumerDown(code) => format!("Media Down {code}"),
        MacroStep::ConsumerUp(code) => format!("Media Up {code}"),
        MacroStep::DelayMs(ms) => format!("Wait {ms} ms"),
    }
}

fn eq_short_label(preset: Option<HeadsetEqPreset>) -> &'static str {
    match preset {
        Some(HeadsetEqPreset::Flat) => "Flat",
        Some(HeadsetEqPreset::BassBoost) => "Bass",
        Some(HeadsetEqPreset::FpsFootsteps) => "FPS",
        Some(HeadsetEqPreset::VoiceClarity) => "Voice",
        None => "Custom",
    }
}

fn wrap_width_rows_height(
    widths: &[f32],
    max_w: f32,
    row_h: f32,
    row_gap: f32,
    col_gap: f32,
) -> f32 {
    if widths.is_empty() {
        return 0.0;
    }
    let mut rows = 1usize;
    let mut cur_w = 0.0_f32;
    for &w in widths {
        let needed = if cur_w > 0.0 { col_gap + w } else { w };
        if cur_w > 0.0 && cur_w + needed > max_w {
            rows += 1;
            cur_w = w;
        } else {
            cur_w += needed;
        }
    }
    rows as f32 * row_h + rows.saturating_sub(1) as f32 * row_gap
}

fn wrap_pill_rows_height(
    labels: &[&str],
    max_w: f32,
    font_px: f32,
    pad: f32,
    row_h: f32,
    row_gap: f32,
    col_gap: f32,
) -> f32 {
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| measure_pill_width(l, font_px, pad, false))
        .collect();
    wrap_width_rows_height(&widths, max_w, row_h, row_gap, col_gap)
}

fn format_eq_freq(hz: u16, compact: bool) -> String {
    if hz >= 1000 {
        let khz = f32::from(hz) / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            let val = khz.round() as u16;
            if compact {
                format!("{val}k")
            } else {
                format!("{val} kHz")
            }
        } else if compact {
            format!("{khz:.1}k")
        } else {
            format!("{khz:.1} kHz")
        }
    } else if compact {
        format!("{hz}")
    } else {
        format!("{hz} Hz")
    }
}
