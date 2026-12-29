//! Nocturne Device Studio renderer (Mouse, Keyboard, Headset, and shared Profiles tabs).

use core_designsystem::DesignTheme;
use domain::{AutoPowerOffTimeout, DeviceKind, HeadsetEqPreset, LightingEffect, PollingRate};
use ui::{human_color_name, Route, StudioTab};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::{ManagedDevice, WorkbenchController};
use crate::workbench::headset_dsp_renderer::render_mic_dsp_card;
use crate::workbench::inline_strip::{render_inline_strip, render_profile_popover};
use crate::workbench::keyboard_studio_v1::{render_keyboard_keys_v1, render_keyboard_lighting_v1};
use crate::workbench::layout::{HitRegion, HitTarget, STUDIO_STACK_WIDTH};
use crate::workbench::mouse_studio_v1::{render_mouse_buttons_v1, render_mouse_sensitivity_v1};
use crate::workbench::schematics::draw_headset_studio_visual;
use crate::workbench::widgets::{
    draw_badge_pill, draw_filter_pill, draw_secondary_pill, draw_segmented, draw_settings_card,
    draw_slider, measure_pill_width, measure_segmented_width, measure_ui_text, short_device_name,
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
    y += sub_h + 10.0 * scale;

    let strip = render_inline_strip(canvas, content.x, y, content.w, scale, theme, dev, hits);
    y += strip.height + 16.0 * scale;

    let body_w = content.w;
    let logical_win_w = body_w / scale;
    let stacked = logical_win_w < (STUDIO_STACK_WIDTH - 120.0) || scale >= 1.5;

    let bottom = match (dev.summary.kind, tab) {
        (DeviceKind::Mouse, StudioTab::MouseSensitivity) => render_mouse_sensitivity_v1(
            canvas, content.x, y, body_w, stacked, scale, ctrl, dev, hits,
        ),
        (DeviceKind::Mouse, StudioTab::MouseButtons) => render_mouse_buttons_v1(
            canvas, content.x, y, body_w, stacked, scale, ctrl, dev, hits,
        ),
        (DeviceKind::Keyboard, StudioTab::KeyboardLighting) => render_keyboard_lighting_v1(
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
        (DeviceKind::Keyboard, StudioTab::KeyboardKeys) => render_keyboard_keys_v1(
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
        (DeviceKind::Headset, StudioTab::HeadsetSound) => {
            let b = render_headset_sound(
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
            );
            render_mic_dsp_card(
                canvas,
                content.x,
                b + 10.0 * scale,
                body_w,
                scale,
                theme,
                dev,
                hits,
            )
        }
        (DeviceKind::Headset, StudioTab::HeadsetPower) => {
            render_headset_power(canvas, content.x, y, body_w, scale, theme, dev, hits)
        }
        (_, StudioTab::Profiles) => {
            render_profiles_tab(canvas, content.x, y, body_w, scale, theme, dev, hits)
        }
        (DeviceKind::Mouse, _) => render_mouse_sensitivity_v1(
            canvas, content.x, y, body_w, stacked, scale, ctrl, dev, hits,
        ),
        (DeviceKind::Keyboard, _) => render_keyboard_lighting_v1(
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
        (DeviceKind::Headset, _) => {
            let b = render_headset_sound(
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
            );
            render_mic_dsp_card(
                canvas,
                content.x,
                b + 10.0 * scale,
                body_w,
                scale,
                theme,
                dev,
                hits,
            )
        }
    };

    render_profile_popover(
        canvas,
        strip.dropdown_rect,
        content.right(),
        scale,
        theme,
        &dev.parity.profile_bar,
        hits,
    );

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
    let st_h = if has_sidetone { 48.0 * scale } else { 0.0 };
    let eq_h = if has_eq { 188.0 * scale } else { 0.0 };
    let right_h = (st_h + eq_h).max(96.0 * scale);
    let left_h = if stacked {
        220.0 * scale
    } else {
        236.0 * scale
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
                ry + 9.0 * scale,
                label_w,
                20.0 * scale,
            ),
            "Sidetone",
            14.5 * scale,
            800,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ry + 30.0 * scale,
                label_w,
                16.0 * scale,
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
            ry + 10.0 * scale,
            32.0 * scale,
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
                ry + 9.0 * scale,
                inner_w - seg_w - 14.0 * scale,
                20.0 * scale,
            ),
            "Equalizer",
            14.5 * scale,
            800,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ry + 29.0 * scale,
                inner_w - seg_w - 14.0 * scale,
                16.0 * scale,
            ),
            "Tune headset sound profile directly on hardware",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );

        let well = ShellRect::new(
            right_card.x + pad_x,
            ry + 48.0 * scale,
            inner_w,
            132.0 * scale,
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
        let track_top = well.y + 28.0 * scale;
        let track_h = 74.0 * scale;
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

fn eq_short_label(preset: Option<HeadsetEqPreset>) -> &'static str {
    match preset {
        Some(HeadsetEqPreset::Flat) => "Flat",
        Some(HeadsetEqPreset::BassBoost) => "Bass",
        Some(HeadsetEqPreset::FpsFootsteps) => "FPS",
        Some(HeadsetEqPreset::VoiceClarity) => "Voice",
        None => "Custom",
    }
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
