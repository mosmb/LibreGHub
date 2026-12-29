//! Nocturne v1.0 Mouse Studio renderers (Multi-Stage DPI, Advanced Sensor, G-Shift & 4-Mode Macros).

use core_designsystem::DesignTheme;
use domain::{LiftOffDistance, MacroPlaybackMode, MacroStep, PollingRate, SmartShiftMode};
use ui::{ActionCategory, AssignmentLayer, MacroPlaybackModeKind, MacroSequenceLane};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::{ManagedDevice, WorkbenchController};
use crate::workbench::layout::{ButtonActionPreset, HitRegion, HitTarget, MouseZone};
use crate::workbench::schematics::{
    draw_mouse_button_schematic, draw_mouse_studio_visual, stage_color,
};
use crate::workbench::widgets::{
    draw_badge_pill, draw_filter_pill, draw_primary_cta, draw_secondary_pill, draw_segmented,
    draw_settings_card, draw_slider, draw_toggle, measure_pill_width, measure_segmented_width,
    measure_ui_text, nocturne_stage_color,
};

/// Renders Mouse Studio `Sensitivity` tab matching Nocturne v1.0 `Inline Strip` SPEC §2.3.
#[allow(clippy::too_many_arguments)]
pub fn render_mouse_sensitivity_v1(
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
    let host_mode = dev.parity.profile_bar.operating_mode == ui::OperatingMode::Host;
    let enabled = host_mode || !dev.panel.is_read_only;
    let gap = 18.0 * scale;

    let adv = &dev.parity.advanced_sensor;
    let has_adv =
        adv.has_any_capability() || dev.panel.supports_independent_xy || dev.panel.supports_lod;
    let adv_expanded = has_adv && ctrl.advanced_sensor_expanded;
    let adv_h = if !has_adv {
        0.0
    } else if adv_expanded {
        let mut h = 58.0;
        if adv.angle_snapping.is_some() {
            h += 42.0;
        }
        if adv.smart_shift.is_some() {
            h += 74.0;
        }
        if dev.panel.supports_independent_xy {
            h += 38.0;
            if dev.panel.independent_xy_enabled {
                h += 40.0;
            }
        }
        if adv.lod.is_some() || dev.panel.supports_lod {
            h += 44.0;
        }
        (h + 8.0) * scale
    } else {
        66.0 * scale
    };

    let dpi_row_h = 224.0 * scale;
    let poll_row_h = 72.0 * scale;
    let right_h = dpi_row_h + poll_row_h + adv_h;
    let left_h = if stacked {
        256.0 * scale
    } else {
        320.0 * scale
    };

    let (left_card, right_card) = if stacked {
        (
            ShellRect::new(x, y, w, left_h),
            ShellRect::new(x, y + left_h + gap, w, right_h),
        )
    } else {
        let lw = (w * 0.27).clamp(260.0 * scale, 330.0 * scale);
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
            136.0 * scale,
            22.0 * scale,
        ),
        "SENSOR PREVIEW",
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    let sensor_badge = if dev.summary.name.contains("PRO") {
        "HERO 2 Sensor"
    } else {
        "Optical Sensor"
    };
    let sbw = measure_pill_width(sensor_badge, 12.0 * scale, 10.0 * scale, false);
    draw_badge_pill(
        canvas,
        ShellRect::new(
            left_card.right() - 16.0 * scale - sbw,
            left_card.y + 15.0 * scale,
            sbw,
            24.0 * scale,
        ),
        sensor_badge,
        scale,
        12.0 * scale,
        false,
        to_shell_color(theme.colors.accent_bg),
        to_shell_color(theme.colors.accent_border).with_alpha(96),
        to_shell_color(theme.colors.accent),
        None,
    );

    draw_mouse_studio_visual(
        canvas,
        ShellRect::new(
            left_card.x + 16.0 * scale,
            left_card.y + 48.0 * scale,
            left_card.w - 32.0 * scale,
            left_card.h - 104.0 * scale,
        ),
        scale,
        theme,
        dev.parity
            .dpi_editor
            .as_ref()
            .map(|e| &e.config)
            .or(dev.panel.dpi.as_ref()),
    );

    let hz = dev.panel.polling_rate.map_or(1000, PollingRate::as_hz);
    let poll_short = match hz {
        1000 => "1k Hz".to_string(),
        2000 => "2k Hz".to_string(),
        4000 => "4k Hz".to_string(),
        8000 => "8k Hz".to_string(),
        other => format!("{other} Hz"),
    };
    let (stage_num, cur_dpi_x, cur_dpi_y, max_dpi) = if let Some(ed) = &dev.parity.dpi_editor {
        let st = ed.current_stage();
        (
            ed.selected_stage + 1,
            st.map_or(800, |s| s.x),
            st.map_or(800, |s| s.y),
            ed.max_dpi,
        )
    } else {
        let st = dev.panel.dpi.as_ref().and_then(|d| d.current());
        let sn = dev.panel.dpi.as_ref().map_or(1, |d| d.active_stage + 1);
        (sn, st.map_or(800, |s| s.x), st.map_or(800, |s| s.y), 25_600)
    };
    let live_lbl = if dev.panel.independent_xy_enabled && cur_dpi_x != cur_dpi_y {
        format!("Stage {stage_num} · {cur_dpi_x}×{cur_dpi_y} · {poll_short}")
    } else {
        format!("Stage {stage_num} · {cur_dpi_x} DPI · {poll_short}")
    };
    let live_w = (measure_ui_text(&live_lbl, 12.0 * scale, true) + 32.0 * scale)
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
        Some(stage_color(stage_num.saturating_sub(1))),
    );

    draw_settings_card(canvas, right_card, scale, theme);
    let pad_x = 22.0 * scale;
    let inner_w = right_card.w - pad_x * 2.0;

    let stage_header = dev
        .parity
        .dpi_editor
        .as_ref()
        .map_or_else(|| "DPI Stages".to_string(), |e| e.stage_count_label());
    let can_add = dev
        .parity
        .dpi_editor
        .as_ref()
        .is_some_and(|e| e.can_add_stage());
    let can_rem = dev
        .parity
        .dpi_editor
        .as_ref()
        .is_some_and(|e| e.can_remove_stage());

    let rem_w = measure_pill_width("− Remove", 12.0 * scale, 12.0 * scale, false).max(88.0 * scale);
    let add_w =
        measure_pill_width("+ Add Stage", 12.0 * scale, 12.0 * scale, false).max(102.0 * scale);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            right_card.right() - pad_x - rem_w,
            right_card.y + 18.0 * scale,
            rem_w,
            30.0 * scale,
        ),
        "− Remove",
        scale,
        theme,
        false,
        enabled && can_rem,
        Some(HitTarget::RemoveDpiStage),
        hits,
    );
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            right_card.right() - pad_x - rem_w - 8.0 * scale - add_w,
            right_card.y + 18.0 * scale,
            add_w,
            30.0 * scale,
        ),
        "+ Add Stage",
        scale,
        theme,
        can_add && enabled,
        enabled && can_add,
        Some(HitTarget::AddDpiStage),
        hits,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            right_card.y + 17.0 * scale,
            inner_w - rem_w - add_w - 24.0 * scale,
            22.0 * scale,
        ),
        stage_header,
        16.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            right_card.y + 40.0 * scale,
            inner_w - rem_w - add_w - 24.0 * scale,
            18.0 * scale,
        ),
        "Select a stage to tune sensitivity, mark Default, or pick DPI Shift",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let mut sx = right_card.x + pad_x;
    let sy = right_card.y + 68.0 * scale;
    let card_h = 72.0 * scale;
    if let Some(ed) = &dev.parity.dpi_editor {
        for stage in &ed.config.stages {
            let sw = ((inner_w - 4.0 * 8.0 * scale) / 5.0).clamp(96.0 * scale, 134.0 * scale);
            let sr = ShellRect::new(sx, sy, sw, card_h);
            let is_sel = stage.index == ed.selected_stage;
            let is_def = stage.index == ed.default_stage;
            let is_shift = ed.dpi_shift_stage == Some(stage.index);

            canvas.fill_rounded_rect(
                sr,
                12.0 * scale,
                if is_sel {
                    to_shell_color(theme.colors.accent_bg)
                } else {
                    to_shell_color(theme.colors.input_well)
                },
            );
            canvas.stroke_rounded_rect(
                sr,
                12.0 * scale,
                if is_sel { 1.4 * scale } else { 1.0 * scale },
                if is_sel {
                    to_shell_color(theme.colors.accent_border)
                } else {
                    to_shell_color(theme.colors.border_strong)
                },
            );
            canvas.fill_circle(
                sr.x + 12.0 * scale,
                sr.y + 14.0 * scale,
                3.5 * scale,
                nocturne_stage_color(stage.index),
            );
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    sr.x + 20.0 * scale,
                    sr.y + 6.0 * scale,
                    sw - 26.0 * scale,
                    16.0 * scale,
                ),
                format!("Stage {}", stage.index + 1),
                12.0 * scale,
                600,
                false,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Left,
            );
            canvas.draw_mono_numeric_text(
                ShellRect::new(
                    sr.x + 10.0 * scale,
                    sr.y + 24.0 * scale,
                    sw - 20.0 * scale,
                    22.0 * scale,
                ),
                stage.x.to_string(),
                15.0 * scale,
                800,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Left,
            );
            if is_def || is_shift {
                let (tag_lbl, bg, brd, ink) = if is_def {
                    (
                        "Default",
                        to_shell_color(theme.colors.success_bg),
                        to_shell_color(theme.colors.success_border),
                        to_shell_color(theme.colors.success),
                    )
                } else {
                    (
                        "DPI Shift",
                        to_shell_color(theme.colors.warning_bg),
                        to_shell_color(theme.colors.warning_border),
                        to_shell_color(theme.colors.warning),
                    )
                };
                draw_badge_pill(
                    canvas,
                    ShellRect::new(
                        sr.x + 8.0 * scale,
                        sr.y + 48.0 * scale,
                        sw - 16.0 * scale,
                        18.0 * scale,
                    ),
                    tag_lbl,
                    scale,
                    11.0 * scale,
                    false,
                    bg,
                    brd,
                    ink,
                    None,
                );
            }
            hits.push(HitRegion::new(
                sr,
                HitTarget::SelectDpiStage(stage.index),
                enabled,
            ));
            sx += sw + 8.0 * scale;
        }
    }

    let readout = if dev.panel.independent_xy_enabled && cur_dpi_x != cur_dpi_y {
        format!("{cur_dpi_x}×{cur_dpi_y}")
    } else {
        format!("{cur_dpi_x} DPI")
    };
    let readout_w = measure_ui_text(&readout, 15.0 * scale, true) + 14.0 * scale;
    let slider_y = right_card.y + 148.0 * scale;
    let track = ShellRect::new(
        right_card.x + pad_x,
        slider_y,
        (inner_w - readout_w - 14.0 * scale).max(120.0 * scale),
        24.0 * scale,
    );
    let ratio = (f32::from(cur_dpi_x) - 50.0) / f32::from(max_dpi.max(100) - 50);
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

    let foot_y = right_card.y + 184.0 * scale;
    let q_lbl = "QUICK";
    let q_lbl_w = measure_ui_text(q_lbl, 12.0 * scale, false) + 10.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(right_card.x + pad_x, foot_y, q_lbl_w, 30.0 * scale),
        q_lbl,
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    let mut px = right_card.x + pad_x + q_lbl_w;
    for preset_dpi in [400u16, 800, 1600, 3200] {
        let lbl = preset_dpi.to_string();
        let pw = measure_pill_width(&lbl, 12.0 * scale, 11.0 * scale, true).max(52.0 * scale);
        draw_secondary_pill(
            canvas,
            ShellRect::new(px, foot_y, pw, 30.0 * scale),
            &lbl,
            scale,
            theme,
            cur_dpi_x == preset_dpi,
            enabled,
            Some(HitTarget::SetActiveDpiPreset(preset_dpi)),
            hits,
        );
        px += pw + 6.0 * scale;
    }

    let is_cur_def = dev
        .parity
        .dpi_editor
        .as_ref()
        .is_some_and(|e| e.selected_stage == e.default_stage);
    let is_cur_shift = dev
        .parity
        .dpi_editor
        .as_ref()
        .is_some_and(|e| e.dpi_shift_stage == Some(e.selected_stage));
    let shift_lbl = if is_cur_shift {
        "◎ DPI Shift Stage"
    } else {
        "Set as DPI Shift"
    };
    let def_lbl = if is_cur_def {
        "★ Default Stage"
    } else {
        "Set as Default"
    };
    let shift_w = measure_pill_width(shift_lbl, 12.0 * scale, 11.0 * scale, false);
    let def_w = measure_pill_width(def_lbl, 12.0 * scale, 11.0 * scale, false);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            right_card.right() - pad_x - shift_w,
            foot_y,
            shift_w,
            30.0 * scale,
        ),
        shift_lbl,
        scale,
        theme,
        is_cur_shift,
        enabled,
        Some(HitTarget::MarkDpiShiftStage),
        hits,
    );
    let def_rect = ShellRect::new(
        right_card.right() - pad_x - shift_w - 8.0 * scale - def_w,
        foot_y,
        def_w,
        30.0 * scale,
    );
    if is_cur_def {
        draw_badge_pill(
            canvas,
            def_rect,
            def_lbl,
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
            None,
        );
        hits.push(HitRegion::new(
            def_rect,
            HitTarget::MarkDefaultDpiStage,
            enabled,
        ));
    } else {
        draw_secondary_pill(
            canvas,
            def_rect,
            def_lbl,
            scale,
            theme,
            false,
            enabled,
            Some(HitTarget::MarkDefaultDpiStage),
            hits,
        );
    }

    let poll_y = right_card.y + dpi_row_h;
    canvas.draw_hline(
        right_card.x + pad_x,
        poll_y,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let response_ms = 1000.0 / (hz.max(1) as f32);
    let cur = dev.panel.polling_rate;
    let high_speed =
        cur.is_some_and(PollingRate::is_high_speed) || dev.panel.high_speed_polling_supported;
    let (seg_opts, seg_pad): (Vec<(&str, bool, HitTarget)>, f32) = if high_speed {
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
            9.0 * scale,
        )
    } else {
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
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            right_card.x + pad_x,
            poll_y + 20.0 * scale,
            (seg_x - right_card.x - pad_x - 12.0 * scale).max(100.0 * scale),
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
            (seg_x - right_card.x - pad_x - 12.0 * scale).max(100.0 * scale),
            18.0 * scale,
        ),
        format!("Report speed · {response_ms:.1} ms response"),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_segmented(
        canvas,
        seg_x,
        poll_y + (poll_row_h - 36.0 * scale) * 0.5,
        36.0 * scale,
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
        let toggle_lbl = if adv_expanded { "Hide ▴" } else { "Show ▾" };
        let bw =
            measure_pill_width(toggle_lbl, 12.0 * scale, 14.0 * scale, false).max(80.0 * scale);
        draw_secondary_pill(
            canvas,
            ShellRect::new(
                right_card.right() - pad_x - bw,
                ay + 19.0 * scale,
                bw,
                32.0 * scale,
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
                ay + 16.0 * scale,
                inner_w - bw - 16.0 * scale,
                20.0 * scale,
            ),
            "Advanced Sensor & Scroll",
            15.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        let summary = adv.collapsed_summary();
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                right_card.x + pad_x,
                ay + 39.0 * scale,
                inner_w - bw - 16.0 * scale,
                18.0 * scale,
            ),
            if summary.is_empty() {
                "Independent X/Y sensitivity and lift-off distance".to_string()
            } else {
                summary
            },
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        if adv_expanded {
            ay += 58.0 * scale;
            if let Some(snapping) = adv.angle_snapping {
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 4.0 * scale,
                        inner_w - 80.0 * scale,
                        18.0 * scale,
                    ),
                    "Angle Snapping",
                    13.0 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 21.0 * scale,
                        inner_w - 80.0 * scale,
                        16.0 * scale,
                    ),
                    "Straighten slight horizontal cursor drift in hardware",
                    12.0 * scale,
                    500,
                    false,
                    to_shell_color(theme.colors.text_secondary),
                    TextAlign::Left,
                );
                draw_toggle(
                    canvas,
                    right_card.right() - pad_x - 52.0 * scale,
                    ay + 18.0 * scale,
                    scale,
                    theme,
                    snapping,
                    enabled,
                    false,
                    Some(HitTarget::ToggleAngleSnapping),
                    hits,
                );
                ay += 42.0 * scale;
            }
            if let Some(ss) = adv.smart_shift {
                let ss_opts = [
                    (
                        "Ratchet",
                        ss.mode == SmartShiftMode::Ratchet,
                        HitTarget::SelectSmartShiftMode(SmartShiftMode::Ratchet),
                    ),
                    (
                        "Free-Spin",
                        ss.mode == SmartShiftMode::FreeSpin,
                        HitTarget::SelectSmartShiftMode(SmartShiftMode::FreeSpin),
                    ),
                ];
                let ssw = measure_segmented_width(
                    &["Ratchet", "Free-Spin"],
                    scale,
                    13.0 * scale,
                    12.0 * scale,
                );
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 4.0 * scale,
                        inner_w - ssw - 16.0 * scale,
                        18.0 * scale,
                    ),
                    "SmartShift Scroll Wheel",
                    13.0 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 21.0 * scale,
                        inner_w - ssw - 16.0 * scale,
                        16.0 * scale,
                    ),
                    "Switch between ratchet and free-spin scroll automatically",
                    12.0 * scale,
                    500,
                    false,
                    to_shell_color(theme.colors.text_secondary),
                    TextAlign::Left,
                );
                draw_segmented(
                    canvas,
                    right_card.right() - pad_x - ssw,
                    ay + 4.0 * scale,
                    30.0 * scale,
                    scale,
                    theme,
                    &ss_opts,
                    13.0 * scale,
                    12.0 * scale,
                    enabled,
                    hits,
                );
                let th_lbl = format!("Threshold · {}", ss.auto_disengage_threshold);
                let rw = measure_ui_text(&th_lbl, 12.0 * scale, true) + 12.0 * scale;
                draw_slider(
                    canvas,
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 42.0 * scale,
                        (inner_w - rw - 16.0 * scale).max(100.0 * scale),
                        24.0 * scale,
                    ),
                    (f32::from(ss.auto_disengage_threshold) - 1.0) / 254.0,
                    scale,
                    theme,
                    enabled,
                    None,
                    |track| HitTarget::SmartShiftThresholdSlider { track },
                    hits,
                );
                canvas.draw_mono_numeric_text(
                    ShellRect::new(
                        right_card.right() - pad_x - rw,
                        ay + 42.0 * scale,
                        rw,
                        24.0 * scale,
                    ),
                    th_lbl,
                    12.0 * scale,
                    700,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Right,
                );
                ay += 74.0 * scale;
            }
            if dev.panel.supports_independent_xy {
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 8.0 * scale,
                        inner_w - 80.0 * scale,
                        20.0 * scale,
                    ),
                    "Independent X / Y DPI",
                    13.0 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                draw_toggle(
                    canvas,
                    right_card.right() - pad_x - 52.0 * scale,
                    ay + 18.0 * scale,
                    scale,
                    theme,
                    dev.panel.independent_xy_enabled,
                    enabled,
                    false,
                    Some(HitTarget::ToggleLinkXy),
                    hits,
                );
                ay += 38.0 * scale;
                if dev.panel.independent_xy_enabled {
                    let y_lbl = format!("Y Axis · {cur_dpi_y} DPI");
                    let rw = measure_ui_text(&y_lbl, 12.0 * scale, true) + 12.0 * scale;
                    let ry = (f32::from(cur_dpi_y) - 50.0) / f32::from(max_dpi.max(100) - 50);
                    draw_slider(
                        canvas,
                        ShellRect::new(
                            right_card.x + pad_x,
                            ay + 6.0 * scale,
                            (inner_w - rw - 16.0 * scale).max(100.0 * scale),
                            24.0 * scale,
                        ),
                        ry,
                        scale,
                        theme,
                        enabled,
                        None,
                        |track| HitTarget::DpiYSlider { track },
                        hits,
                    );
                    canvas.draw_mono_numeric_text(
                        ShellRect::new(
                            right_card.right() - pad_x - rw,
                            ay + 6.0 * scale,
                            rw,
                            24.0 * scale,
                        ),
                        y_lbl,
                        12.0 * scale,
                        700,
                        to_shell_color(theme.colors.text_primary),
                        TextAlign::Right,
                    );
                    ay += 40.0 * scale;
                }
            }
            if adv.lod.is_some() || dev.panel.supports_lod {
                let cur_lod = adv.lod.or(dev.panel.lod);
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
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        right_card.x + pad_x,
                        ay + 10.0 * scale,
                        inner_w - lw - 16.0 * scale,
                        20.0 * scale,
                    ),
                    "Lift-off Distance",
                    13.0 * scale,
                    700,
                    false,
                    to_shell_color(theme.colors.text_primary),
                    TextAlign::Left,
                );
                draw_segmented(
                    canvas,
                    right_card.right() - pad_x - lw,
                    ay + 4.0 * scale,
                    32.0 * scale,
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

/// Renders Mouse Studio `Assignments & Macros` tab with `Primary | G-Shift` & `4-Mode Macro Builder`.
#[allow(clippy::too_many_arguments)]
pub fn render_mouse_buttons_v1(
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
    let host_mode = dev.parity.profile_bar.operating_mode == ui::OperatingMode::Host;
    let enabled = host_mode || !dev.panel.is_read_only;
    let gap = 18.0 * scale;
    let pad_x = 20.0 * scale;
    let lw = (w * 0.27).clamp(260.0 * scale, 330.0 * scale);
    let rw = if stacked { w } else { w - lw - gap };
    let left_h = 468.0 * scale;
    let action_h = 196.0 * scale;
    let is_seq = dev.parity.macro_builder.mode_kind() == MacroPlaybackModeKind::Sequence;
    let mode_labels_pre: Vec<&str> = MacroPlaybackModeKind::ALL
        .iter()
        .map(|m| m.label())
        .collect();
    let mode_w_pre = measure_segmented_width(&mode_labels_pre, scale, 12.0 * scale, 12.0 * scale);
    let stack_modes_pre = rw - mode_w_pre - pad_x * 2.0 < 180.0 * scale;
    let macro_h =
        (if is_seq { 236.0 } else { 196.0 } + if stack_modes_pre { 40.0 } else { 0.0 }) * scale;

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
    let layer = dev.parity.assignment_layer;
    let layer_col = if layer == AssignmentLayer::GShift {
        to_shell_color(theme.colors.success)
    } else {
        to_shell_color(theme.colors.accent)
    };
    let layer_bg = if layer == AssignmentLayer::GShift {
        to_shell_color(theme.colors.success_bg)
    } else {
        to_shell_color(theme.colors.accent_bg)
    };
    let layer_brd = if layer == AssignmentLayer::GShift {
        to_shell_color(theme.colors.success_border)
    } else {
        to_shell_color(theme.colors.accent_border)
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            left_card.x + 16.0 * scale,
            left_card.y + 14.0 * scale,
            left_card.w - 82.0 * scale,
            18.0 * scale,
        ),
        "CLICK BUTTON TO REMAP",
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            left_card.x + 16.0 * scale,
            left_card.y + 34.0 * scale,
            left_card.w - 82.0 * scale,
            18.0 * scale,
        ),
        layer.subtitle(),
        12.0 * scale,
        500,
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
        layer_bg,
        layer_brd,
        layer_col,
        None,
    );

    let ly = left_card.y + 62.0 * scale;
    draw_layer_switch(
        canvas,
        left_card.x + 16.0 * scale,
        ly,
        left_card.w - 32.0 * scale,
        34.0 * scale,
        scale,
        theme,
        layer,
        hits,
    );

    draw_mouse_button_schematic(
        canvas,
        ShellRect::new(
            left_card.x + 12.0 * scale,
            ly + 42.0 * scale,
            left_card.w - 24.0 * scale,
            232.0 * scale,
        ),
        scale,
        theme,
        dev.parity
            .dpi_editor
            .as_ref()
            .map(|e| &e.config)
            .or(dev.panel.dpi.as_ref()),
        zone,
        hits,
    );

    let mut bx = left_card.x + 16.0 * scale;
    let mut by = left_card.bottom() - 108.0 * scale;
    for mz in MouseZone::ALL {
        let bound = dev
            .parity
            .assignment_label_for(mz.control_id())
            .unwrap_or_else(|| "Default".to_string());
        let lbl = format!("{}: {bound}", mz.short_label());
        let bw = measure_pill_width(&lbl, 12.0 * scale, 9.0 * scale, false)
            .min(left_card.w - 32.0 * scale);
        if bx + bw > left_card.right() - 16.0 * scale && bx > left_card.x + 16.0 * scale {
            bx = left_card.x + 16.0 * scale;
            by += 32.0 * scale;
        }
        draw_secondary_pill(
            canvas,
            ShellRect::new(bx, by, bw, 26.0 * scale),
            &lbl,
            scale,
            theme,
            mz == zone,
            true,
            Some(HitTarget::SelectMouseZone(mz)),
            hits,
        );
        bx += bw + 6.0 * scale;
    }

    draw_settings_card(canvas, action_card, scale, theme);
    let current_lbl = dev
        .parity
        .assignment_label_for(zone.control_id())
        .unwrap_or_else(|| "Default".to_string());
    let reset_w = measure_pill_width("Reset to Default", 12.0 * scale, 14.0 * scale, false)
        .max(126.0 * scale);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            action_card.right() - pad_x - reset_w,
            action_card.y + 16.0 * scale,
            reset_w,
            32.0 * scale,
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
            action_card.y + 15.0 * scale,
            action_card.w - reset_w - pad_x * 2.0 - 8.0 * scale,
            22.0 * scale,
        ),
        format!("{} · {}", zone.short_label(), layer.label()),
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
            action_card.w - reset_w - pad_x * 2.0 - 8.0 * scale,
            18.0 * scale,
        ),
        format!("Current action: {current_lbl}"),
        12.5 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let mut cx = action_card.x + pad_x;
    let cy = action_card.y + 70.0 * scale;
    for cat in ActionCategory::ALL {
        let cw = measure_pill_width(cat.label(), 12.0 * scale, 13.0 * scale, false);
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

    let presets = ButtonActionPreset::mouse_presets_for(ctrl.selected_action_category);
    let mut px = action_card.x + pad_x;
    let mut py = cy + 40.0 * scale;
    for preset in presets {
        let pw = measure_pill_width(preset.display_label(), 12.0 * scale, 12.0 * scale, false);
        if px + pw > action_card.right() - pad_x && px > action_card.x + pad_x {
            px = action_card.x + pad_x;
            py += 36.0 * scale;
        }
        let active =
            dev.parity.assignment_for(zone.control_id()) == Some(&preset.to_assignment_action());
        draw_secondary_pill(
            canvas,
            ShellRect::new(px, py, pw, 30.0 * scale),
            preset.display_label(),
            scale,
            theme,
            active,
            enabled,
            Some(HitTarget::SelectMouseActionPreset(*preset)),
            hits,
        );
        px += pw + 6.0 * scale;
    }

    draw_settings_card(canvas, macro_card, scale, theme);
    let mb = &dev.parity.macro_builder;
    let mode_labels: Vec<&str> = MacroPlaybackModeKind::ALL
        .iter()
        .map(|m| m.label())
        .collect();
    let mode_w = measure_segmented_width(&mode_labels, scale, 12.0 * scale, 12.0 * scale);
    let mode_opts: Vec<(&str, bool, HitTarget)> = MacroPlaybackModeKind::ALL
        .into_iter()
        .map(|k| {
            (
                k.label(),
                mb.mode_kind() == k,
                HitTarget::SelectMacroPlaybackMode(k),
            )
        })
        .collect();
    let stack_modes = macro_card.w - mode_w - pad_x * 2.0 < 180.0 * scale;
    let title_w = if stack_modes {
        macro_card.w - pad_x * 2.0
    } else {
        (macro_card.w - mode_w - pad_x * 2.0 - 12.0 * scale).max(160.0 * scale)
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            macro_card.x + pad_x,
            macro_card.y + 15.0 * scale,
            title_w,
            20.0 * scale,
        ),
        "4-Mode Macro Builder",
        15.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            macro_card.x + pad_x,
            macro_card.y + 38.0 * scale,
            title_w,
            18.0 * scale,
        ),
        mb.subtitle_label(),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    let (seg_x, seg_y) = if stack_modes {
        (macro_card.x + pad_x, macro_card.y + 62.0 * scale)
    } else {
        (
            macro_card.right() - pad_x - mode_w,
            macro_card.y + 16.0 * scale,
        )
    };
    draw_segmented(
        canvas,
        seg_x,
        seg_y,
        34.0 * scale,
        scale,
        theme,
        &mode_opts,
        12.0 * scale,
        12.0 * scale,
        enabled,
        hits,
    );

    let well_y = if stack_modes {
        macro_card.y + 104.0 * scale
    } else {
        macro_card.y + 68.0 * scale
    };
    let well_h = if is_seq { 104.0 * scale } else { 64.0 * scale };
    let well_w = macro_card.w - pad_x * 2.0;

    if let MacroPlaybackMode::Sequence {
        press,
        while_held,
        release,
    } = &mb.playback_mode
    {
        let lane_gap = 10.0 * scale;
        let lane_w = (well_w - lane_gap * 2.0) / 3.0;
        let lanes = [
            (MacroSequenceLane::Press, press),
            (MacroSequenceLane::WhileHeld, while_held),
            (MacroSequenceLane::Release, release),
        ];
        for (i, (lane, steps)) in lanes.iter().enumerate() {
            let lr = ShellRect::new(
                macro_card.x + pad_x + i as f32 * (lane_w + lane_gap),
                well_y,
                lane_w,
                well_h,
            );
            let active = mb.active_lane == *lane;
            canvas.fill_rounded_rect(lr, 12.0 * scale, to_shell_color(theme.colors.input_well));
            canvas.stroke_rounded_rect(
                lr,
                12.0 * scale,
                if active { 1.3 * scale } else { 1.0 * scale },
                if active {
                    to_shell_color(theme.colors.accent_border)
                } else {
                    to_shell_color(theme.colors.border)
                },
            );
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    lr.x + 12.0 * scale,
                    lr.y + 8.0 * scale,
                    lr.w - 24.0 * scale,
                    16.0 * scale,
                ),
                lane.label(),
                12.0 * scale,
                700,
                false,
                if active {
                    to_shell_color(theme.colors.accent)
                } else {
                    to_shell_color(theme.colors.text_tertiary)
                },
                TextAlign::Left,
            );
            let mut sx = lr.x + 10.0 * scale;
            let mut sy = lr.y + 30.0 * scale;
            for step in steps.iter().take(4) {
                let lbl = human_macro_step_v1(*step);
                let is_delay = matches!(step, MacroStep::DelayMs(_));
                let sw = measure_pill_width(&lbl, 12.0 * scale, 9.0 * scale, false)
                    .min(lr.w - 20.0 * scale);
                if sx + sw > lr.right() - 10.0 * scale && sx > lr.x + 10.0 * scale {
                    sx = lr.x + 10.0 * scale;
                    sy += 30.0 * scale;
                }
                if sy + 24.0 * scale <= lr.bottom() - 4.0 * scale {
                    draw_badge_pill(
                        canvas,
                        ShellRect::new(sx, sy, sw, 24.0 * scale),
                        &lbl,
                        scale,
                        12.0 * scale,
                        false,
                        if is_delay {
                            to_shell_color(theme.colors.accent_bg)
                        } else {
                            to_shell_color(theme.colors.surface_muted)
                        },
                        if is_delay {
                            to_shell_color(theme.colors.accent_border)
                        } else {
                            to_shell_color(theme.colors.border_strong)
                        },
                        if is_delay {
                            to_shell_color(theme.colors.accent)
                        } else {
                            to_shell_color(theme.colors.text_primary)
                        },
                        None,
                    );
                }
                sx += sw + 6.0 * scale;
            }
            hits.push(HitRegion::new(
                lr,
                HitTarget::SelectMacroSequenceLane(*lane),
                enabled,
            ));
        }
    } else {
        let well = ShellRect::new(macro_card.x + pad_x, well_y, well_w, well_h);
        canvas.fill_rounded_rect(well, 12.0 * scale, to_shell_color(theme.colors.input_well));
        canvas.stroke_rounded_rect(
            well,
            12.0 * scale,
            1.0 * scale,
            to_shell_color(theme.colors.border),
        );
        if mb.steps.is_empty() {
            canvas.draw_text_no_ellipsis(
                well,
                "No macro steps yet · Use + Key Step or + 25 ms Delay below",
                12.0 * scale,
                500,
                false,
                to_shell_color(theme.colors.text_tertiary),
                TextAlign::Center,
            );
        } else {
            let mut sx = well.x + 12.0 * scale;
            for step in &mb.steps {
                let lbl = human_macro_step_v1(*step);
                let sw = measure_pill_width(&lbl, 12.0 * scale, 10.0 * scale, false);
                if sx + sw > well.right() - 12.0 * scale {
                    break;
                }
                let is_delay = matches!(step, MacroStep::DelayMs(_));
                draw_badge_pill(
                    canvas,
                    ShellRect::new(sx, well.y + 18.0 * scale, sw, 26.0 * scale),
                    &lbl,
                    scale,
                    12.0 * scale,
                    false,
                    if is_delay {
                        to_shell_color(theme.colors.accent_bg)
                    } else {
                        to_shell_color(theme.colors.surface_muted)
                    },
                    to_shell_color(theme.colors.border_strong),
                    to_shell_color(theme.colors.text_primary),
                    None,
                );
                sx += sw + 8.0 * scale;
            }
        }
    }

    let foot_y = macro_card.bottom() - 48.0 * scale;
    let mut fx = macro_card.x + pad_x;
    for (lbl, target) in [
        (
            "+ Key Step",
            HitTarget::AddMacroStep(MacroStep::KeyDown(0x10)),
        ),
        (
            "+ Release Key",
            HitTarget::AddMacroStep(MacroStep::KeyUp(0x10)),
        ),
        (
            "+ 25 ms Delay",
            HitTarget::AddMacroStep(MacroStep::DelayMs(25)),
        ),
        ("Clear", HitTarget::ClearMacroSteps),
    ] {
        let bw = measure_pill_width(lbl, 12.0 * scale, 12.0 * scale, false);
        draw_secondary_pill(
            canvas,
            ShellRect::new(fx, foot_y, bw, 32.0 * scale),
            lbl,
            scale,
            theme,
            false,
            enabled,
            Some(target),
            hits,
        );
        fx += bw + 8.0 * scale;
    }

    let save_w =
        measure_pill_width("Save Macro", 12.5 * scale, 18.0 * scale, false).max(114.0 * scale);
    let save_target = if host_mode {
        HitTarget::SaveSoftwareMacro
    } else {
        HitTarget::SaveMacroSector
    };
    draw_primary_cta(
        canvas,
        ShellRect::new(
            macro_card.right() - pad_x - save_w,
            foot_y,
            save_w,
            32.0 * scale,
        ),
        "Save Macro",
        scale,
        theme,
        enabled,
        false,
        None,
        Some(save_target),
        hits,
    );

    left_card.bottom().max(macro_card.bottom())
}

#[allow(clippy::too_many_arguments)]
fn draw_layer_switch(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scale: f32,
    theme: &DesignTheme,
    active_layer: AssignmentLayer,
    hits: &mut Vec<HitRegion>,
) {
    let track = ShellRect::new(x, y, w, h);
    canvas.fill_rounded_rect(track, h * 0.5, ShellColor::rgba(0, 0, 0, 96));
    canvas.stroke_rounded_rect(
        track,
        h * 0.5,
        1.0 * scale,
        to_shell_color(theme.colors.border_strong),
    );
    let inner_pad = 3.0 * scale;
    let half_w = (w - inner_pad * 2.0) * 0.5;
    let item_h = h - inner_pad * 2.0;
    for (idx, layer) in AssignmentLayer::ALL.into_iter().enumerate() {
        let ir = ShellRect::new(
            x + inner_pad + idx as f32 * half_w,
            y + inner_pad,
            half_w,
            item_h,
        );
        let active = active_layer == layer;
        if active {
            let fill = if layer == AssignmentLayer::GShift {
                to_shell_color(theme.colors.success)
            } else {
                to_shell_color(theme.colors.accent)
            };
            canvas.fill_rounded_rect(ir, item_h * 0.5, fill);
            canvas.draw_text_no_ellipsis(
                ir,
                layer.label(),
                12.0 * scale,
                800,
                false,
                to_shell_color(theme.colors.accent_ink),
                TextAlign::Center,
            );
        } else {
            canvas.draw_text_no_ellipsis(
                ir,
                layer.label(),
                12.0 * scale,
                700,
                false,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Center,
            );
        }
        hits.push(HitRegion::new(
            ir,
            HitTarget::SelectAssignmentLayer(layer),
            true,
        ));
    }
}

fn human_macro_step_v1(step: MacroStep) -> String {
    match step {
        MacroStep::KeyDown(0xE0) => "Press Ctrl".to_string(),
        MacroStep::KeyUp(0xE0) => "Release Ctrl".to_string(),
        MacroStep::KeyDown(0x10) => "Press Shift + M".to_string(),
        MacroStep::KeyUp(0x10) => "Release Shift + M".to_string(),
        MacroStep::KeyDown(usage) => format!("Press {usage}"),
        MacroStep::KeyUp(usage) => format!("Release {usage}"),
        MacroStep::MouseDown(btn) => format!("Mouse {btn} Down"),
        MacroStep::MouseUp(btn) => format!("Mouse {btn} Up"),
        MacroStep::ConsumerDown(code) => format!("Media {code}"),
        MacroStep::ConsumerUp(code) => format!("Media Up {code}"),
        MacroStep::DelayMs(ms) => format!("Wait {ms} ms"),
    }
}
