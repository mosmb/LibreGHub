//! Nocturne Automation and Settings screens (`SettingsSection` / `SettingsRow` pattern).

use domain::{LightingEffect, UpdateStatus};
use ui::human_color_name;
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::WorkbenchController;
use crate::workbench::layout::{HitRegion, HitTarget};
use crate::workbench::widgets::{
    draw_badge_pill, draw_icon_bolt, draw_icon_import, draw_icon_shield, draw_icon_sun,
    draw_icon_tile, draw_primary_cta, draw_secondary_pill, draw_section_kicker, draw_segmented,
    draw_settings_card, draw_toggle, measure_pill_width, measure_segmented_width,
    short_device_name,
};

/// Renders `Route::Automation` with AUTO-SWITCH PROFILES and MULTI-DEVICE LIGHTING cards.
pub fn render_automation(
    canvas: &mut Canvas,
    content: ShellRect,
    scroll_y: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let view = ctrl.auto_switch_view_state();
    let start_y = content.y - scroll_y * scale;
    let mut y = start_y;

    draw_section_kicker(
        canvas,
        ShellRect::new(content.x, y, content.w, 22.0 * scale),
        "AUTO-SWITCH PROFILES",
        scale,
        theme,
    );
    y += 28.0 * scale;

    let master_h = 74.0 * scale;
    let osd_h = 68.0 * scale;
    let rule_header_h = 46.0 * scale;
    let row_h = 68.0 * scale;
    let editor_h = 122.0 * scale;
    let editing_id = ctrl.editing_rule.as_ref().map(|e| e.rule_id.as_str());
    let has_open_editor = editing_id.is_some_and(|id| view.rules.iter().any(|r| r.id == id));
    let card_h = master_h
        + osd_h
        + rule_header_h
        + view.rules.len() as f32 * row_h
        + if has_open_editor {
            editor_h + 12.0 * scale
        } else {
            0.0
        };
    let card = ShellRect::new(content.x, y, content.w, card_h);
    draw_settings_card(canvas, card, scale, theme);

    let pad_x = 20.0 * scale;
    let tile_s = 38.0 * scale;
    let t_rect = ShellRect::new(
        card.x + pad_x,
        card.y + (master_h - tile_s) * 0.5,
        tile_s,
        tile_s,
    );
    draw_icon_tile(
        canvas,
        t_rect,
        scale,
        theme,
        to_shell_color(theme.colors.accent),
    );
    draw_icon_bolt(
        canvas,
        t_rect.x + tile_s * 0.5,
        t_rect.y + tile_s * 0.5,
        8.5 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );
    let master_toggle_x = card.right() - pad_x - 52.0 * scale;
    let master_text_w = (master_toggle_x - t_rect.right() - 24.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            t_rect.right() + 14.0 * scale,
            card.y + 16.0 * scale,
            master_text_w,
            20.0 * scale,
        ),
        "Automatic Profile Switching",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            t_rect.right() + 14.0 * scale,
            card.y + 38.0 * scale,
            master_text_w,
            20.0 * scale,
        ),
        "Switch full Software Profiles (DPI, G-Shift, RGB, EQ & Game Mode) when an app focuses",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_toggle(
        canvas,
        master_toggle_x,
        card.y + master_h * 0.5,
        scale,
        theme,
        view.enabled,
        true,
        false,
        Some(HitTarget::ToggleAutoSwitch),
        hits,
    );

    let osd_y = card.y + master_h;
    canvas.draw_hline(
        card.x + pad_x,
        osd_y,
        card.w - pad_x * 2.0,
        to_shell_color(theme.colors.border),
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            osd_y + 14.0 * scale,
            master_text_w + tile_s,
            20.0 * scale,
        ),
        "On-Screen Switch Notification (OSD)",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            osd_y + 36.0 * scale,
            master_text_w + tile_s,
            20.0 * scale,
        ),
        "Show a brief corner banner whenever a profile or DPI stage changes",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_toggle(
        canvas,
        master_toggle_x,
        osd_y + osd_h * 0.5,
        scale,
        theme,
        ctrl.osd_notifications_enabled,
        true,
        false,
        Some(HitTarget::ToggleOsdNotification),
        hits,
    );

    let rh_y = osd_y + osd_h;
    canvas.draw_hline(
        card.x + pad_x,
        rh_y,
        card.w - pad_x * 2.0,
        to_shell_color(theme.colors.border),
    );
    let add_w =
        measure_pill_width("+ Add Rule", 12.0 * scale, 13.0 * scale, false).max(98.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            rh_y,
            card.w - pad_x * 2.0 - add_w - 16.0 * scale,
            rule_header_h,
        ),
        format!("AUTO-SWITCH RULES ({})", view.rules.len()),
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - add_w,
            rh_y + (rule_header_h - 30.0 * scale) * 0.5,
            add_w,
            30.0 * scale,
        ),
        "+ Add Rule",
        scale,
        theme,
        true,
        true,
        Some(HitTarget::AddAutoSwitchRule),
        hits,
    );

    let mut ry = rh_y + rule_header_h;
    for rule in &view.rules {
        canvas.draw_hline(
            card.x + pad_x,
            ry,
            card.w - pad_x * 2.0,
            to_shell_color(theme.colors.border),
        );
        let alpha = if view.enabled { 1.0 } else { 0.50 };
        let mono_rect = ShellRect::new(card.x + pad_x, ry + (row_h - tile_s) * 0.5, tile_s, tile_s);
        let mono = monogram(&rule.display_name);
        canvas.fill_rounded_rect(
            mono_rect,
            10.0 * scale,
            to_shell_color(theme.colors.surface_muted).with_alpha((255.0 * alpha) as u8),
        );
        canvas.stroke_rounded_rect(
            mono_rect,
            10.0 * scale,
            (1.0 * scale).max(0.8),
            to_shell_color(theme.colors.border_strong).with_alpha((33.0 * alpha) as u8),
        );
        canvas.draw_text_no_ellipsis(
            mono_rect,
            mono,
            12.5 * scale,
            800,
            true,
            to_shell_color(theme.colors.text_primary).with_alpha((255.0 * alpha) as u8),
            TextAlign::Center,
        );

        let is_editing = editing_id == Some(rule.id.as_str());
        let domain_rule = ctrl
            .auto_switch_config
            .rules
            .iter()
            .find(|r| r.id == rule.id);
        let payload_lbl = domain_rule.map_or_else(
            || rule.summary_label.clone(),
            |dr| {
                let pname = dr
                    .target_software_profile_id
                    .as_deref()
                    .and_then(|id| ctrl.resolve_profile_name(id));
                let fp = ui::full_payload_rule_summary(dr, pname.as_deref());
                if fp == "Keep current" {
                    rule.summary_label.clone()
                } else {
                    fp
                }
            },
        );
        let toggle_x = card.right() - pad_x - 52.0 * scale;
        let edit_lbl = if is_editing { "Close" } else { "Edit" };
        let edit_w =
            measure_pill_width(edit_lbl, 12.0 * scale, 13.0 * scale, false).max(62.0 * scale);
        let edit_rect = ShellRect::new(
            toggle_x - 10.0 * scale - edit_w,
            ry + (row_h - 30.0 * scale) * 0.5,
            edit_w,
            30.0 * scale,
        );
        draw_secondary_pill(
            canvas,
            edit_rect,
            edit_lbl,
            scale,
            theme,
            is_editing,
            true,
            Some(HitTarget::EditAutoSwitchRule(rule.id.clone())),
            hits,
        );

        let sum_w = (measure_pill_width(&payload_lbl, 12.0 * scale, 12.0 * scale, false)
            + if rule.is_active { 14.0 * scale } else { 0.0 })
        .min((edit_rect.x - mono_rect.right() - 180.0 * scale).max(110.0 * scale));
        let sum_rect = ShellRect::new(
            edit_rect.x - 10.0 * scale - sum_w,
            ry + (row_h - 28.0 * scale) * 0.5,
            sum_w,
            28.0 * scale,
        );
        draw_badge_pill(
            canvas,
            sum_rect,
            &payload_lbl,
            scale,
            12.0 * scale,
            false,
            if rule.is_active {
                to_shell_color(theme.colors.success_bg)
            } else {
                ShellColor::rgba(0, 0, 0, (96.0 * alpha) as u8)
            },
            if rule.is_active {
                to_shell_color(theme.colors.success_border)
            } else {
                to_shell_color(theme.colors.border_strong).with_alpha((33.0 * alpha) as u8)
            },
            if rule.is_active {
                to_shell_color(theme.colors.success)
            } else {
                to_shell_color(theme.colors.text_primary).with_alpha((255.0 * alpha) as u8)
            },
            if rule.is_active {
                Some(to_shell_color(theme.colors.success).with_alpha((255.0 * alpha) as u8))
            } else {
                None
            },
        );

        let text_w = (sum_rect.x - mono_rect.right() - 20.0 * scale).max(80.0 * scale);
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                mono_rect.right() + 14.0 * scale,
                ry + 13.0 * scale,
                text_w,
                20.0 * scale,
            ),
            &rule.display_name,
            f32::from(theme.typography.title.size_px) * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary).with_alpha((255.0 * alpha) as u8),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                mono_rect.right() + 14.0 * scale,
                ry + 35.0 * scale,
                text_w,
                18.0 * scale,
            ),
            &rule.process_name,
            12.5 * scale,
            500,
            true,
            to_shell_color(theme.colors.text_tertiary).with_alpha((128.0 * alpha) as u8),
            TextAlign::Left,
        );

        draw_toggle(
            canvas,
            toggle_x,
            ry + row_h * 0.5,
            scale,
            theme,
            rule.enabled,
            view.enabled,
            false,
            Some(HitTarget::ToggleAutoSwitchRule(rule.id.clone())),
            hits,
        );
        ry += row_h;

        if is_editing {
            if let Some(editor) = &ctrl.editing_rule {
                let well = ShellRect::new(
                    card.x + pad_x,
                    ry + 2.0 * scale,
                    card.w - pad_x * 2.0,
                    editor_h,
                );
                canvas.fill_rounded_rect(
                    well,
                    12.0 * scale,
                    to_shell_color(theme.colors.input_well),
                );
                canvas.stroke_rounded_rect(
                    well,
                    12.0 * scale,
                    (1.1 * scale).max(0.9),
                    to_shell_color(theme.colors.accent_border),
                );

                let col_gap = 12.0 * scale;
                let col_w = (well.w - 32.0 * scale - col_gap * 2.0) / 3.0;
                let prof_lbl = editor
                    .target_software_profile_id
                    .as_deref()
                    .and_then(|id| ctrl.resolve_profile_name(id))
                    .unwrap_or_else(|| "Keep Current".to_string());
                let theme_lbl = editor
                    .target_per_key_theme
                    .clone()
                    .unwrap_or_else(|| "Keep Current".to_string());
                let eq_lbl = match editor.target_eq_preset {
                    Some(domain::HeadsetEqPreset::FpsFootsteps) => "FPS".to_string(),
                    Some(domain::HeadsetEqPreset::VoiceClarity) => "Voice".to_string(),
                    Some(domain::HeadsetEqPreset::BassBoost) => "Bass".to_string(),
                    Some(domain::HeadsetEqPreset::Flat) => "Flat".to_string(),
                    None => "Keep Current".to_string(),
                };
                let cols = [
                    (
                        "TARGET SOFTWARE PROFILE",
                        prof_lbl,
                        HitTarget::CycleRuleProfile,
                    ),
                    (
                        "PER-KEY LIGHTING THEME",
                        theme_lbl,
                        HitTarget::CycleRuleTheme,
                    ),
                    ("HEADSET EQ PRESET", eq_lbl, HitTarget::CycleRuleEq),
                ];
                for (ci, (kicker, val, target)) in cols.into_iter().enumerate() {
                    let cx = well.x + 16.0 * scale + ci as f32 * (col_w + col_gap);
                    canvas.draw_text_no_ellipsis(
                        ShellRect::new(cx, well.y + 12.0 * scale, col_w, 16.0 * scale),
                        kicker,
                        12.0 * scale,
                        700,
                        false,
                        to_shell_color(theme.colors.text_tertiary),
                        TextAlign::Left,
                    );
                    let box_r = ShellRect::new(cx, well.y + 32.0 * scale, col_w, 34.0 * scale);
                    canvas.fill_rounded_rect(
                        box_r,
                        9.0 * scale,
                        to_shell_color(theme.colors.surface_muted),
                    );
                    canvas.stroke_rounded_rect(
                        box_r,
                        9.0 * scale,
                        1.0 * scale,
                        to_shell_color(theme.colors.border_strong),
                    );
                    canvas.draw_text_no_ellipsis(
                        ShellRect::new(
                            box_r.x + 12.0 * scale,
                            box_r.y,
                            box_r.w - 24.0 * scale,
                            box_r.h,
                        ),
                        val,
                        12.5 * scale,
                        700,
                        false,
                        to_shell_color(theme.colors.text_primary),
                        TextAlign::Left,
                    );
                    hits.push(HitRegion::new(box_r, target, true));
                }

                let foot_y = well.y + 78.0 * scale;
                let gm_lbl = if editor.target_game_mode {
                    "✓ Enable Custom Game Mode blocklist on launch"
                } else {
                    "Enable Custom Game Mode blocklist on launch"
                };
                let gm_w = measure_pill_width(gm_lbl, 12.0 * scale, 12.0 * scale, false);
                draw_secondary_pill(
                    canvas,
                    ShellRect::new(well.x + 16.0 * scale, foot_y, gm_w, 32.0 * scale),
                    gm_lbl,
                    scale,
                    theme,
                    editor.target_game_mode,
                    true,
                    Some(HitTarget::ToggleRuleGameMode),
                    hits,
                );
                let save_w = measure_pill_width("Save Rule", 12.5 * scale, 16.0 * scale, false)
                    .max(104.0 * scale);
                let del_w = measure_pill_width("Delete Rule", 12.0 * scale, 14.0 * scale, false)
                    .max(98.0 * scale);
                draw_primary_cta(
                    canvas,
                    ShellRect::new(
                        well.right() - 16.0 * scale - save_w,
                        foot_y,
                        save_w,
                        32.0 * scale,
                    ),
                    "Save Rule",
                    scale,
                    theme,
                    true,
                    false,
                    None,
                    Some(HitTarget::SaveAutoSwitchRule(rule.id.clone())),
                    hits,
                );
                draw_secondary_pill(
                    canvas,
                    ShellRect::new(
                        well.right() - 16.0 * scale - save_w - 8.0 * scale - del_w,
                        foot_y,
                        del_w,
                        32.0 * scale,
                    ),
                    "Delete Rule",
                    scale,
                    theme,
                    false,
                    true,
                    Some(HitTarget::DeleteAutoSwitchRule(rule.id.clone())),
                    hits,
                );
                ry += editor_h + 12.0 * scale;
            }
        }
    }

    y += card_h + 24.0 * scale;

    draw_section_kicker(
        canvas,
        ShellRect::new(content.x, y, content.w, 20.0 * scale),
        "MULTI-DEVICE LIGHTING",
        scale,
        theme,
    );
    y += 28.0 * scale;

    let sync_h = 80.0 * scale;
    let sync_card = ShellRect::new(content.x, y, content.w, sync_h);
    draw_settings_card(canvas, sync_card, scale, theme);

    let st = ShellRect::new(
        sync_card.x + pad_x,
        sync_card.y + (sync_h - tile_s) * 0.5,
        tile_s,
        tile_s,
    );
    draw_icon_tile(
        canvas,
        st,
        scale,
        theme,
        to_shell_color(theme.colors.accent),
    );
    draw_icon_sun(
        canvas,
        st.x + tile_s * 0.5,
        st.y + tile_s * 0.5,
        8.5 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );

    let (mode_name, color_name) = primary_lighting_description(ctrl);
    let desc = if let Some(summary) = &ctrl.last_lighting_sync_summary {
        summary.clone()
    } else {
        format!("Apply {mode_name} ({color_name}) across every connected RGB device")
    };
    let btn_w =
        measure_pill_width("Sync All Lights", 13.0 * scale, 22.0 * scale, false).max(146.0 * scale);
    let btn = ShellRect::new(
        sync_card.right() - pad_x - btn_w,
        sync_card.y + (sync_h - 38.0 * scale) * 0.5,
        btn_w,
        38.0 * scale,
    );
    let text_w = (btn.x - st.right() - 24.0 * scale).max(100.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            st.right() + 14.0 * scale,
            sync_card.y + 19.0 * scale,
            text_w,
            20.0 * scale,
        ),
        "Sync All Lighting",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            st.right() + 14.0 * scale,
            sync_card.y + 42.0 * scale,
            text_w,
            20.0 * scale,
        ),
        desc,
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_primary_cta(
        canvas,
        btn,
        "Sync All Lights",
        scale,
        theme,
        !ctrl.has_any_read_only(),
        false,
        None,
        Some(HitTarget::SyncLightingAllDevices),
        hits,
    );

    (sync_card.bottom() + 24.0 * scale - start_y) / scale
}

/// Renders `Route::Settings` with GENERAL, MIGRATION, and UPDATES & SAFETY cards.
pub fn render_settings(
    canvas: &mut Canvas,
    content: ShellRect,
    scroll_y: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let theme = &ctrl.theme;
    let start_y = content.y - scroll_y * scale;
    let mut y = start_y;
    let pad_x = 20.0 * scale;
    let row_h = 74.0 * scale;
    let tile_s = 38.0 * scale;

    draw_section_kicker(
        canvas,
        ShellRect::new(content.x, y, content.w, 20.0 * scale),
        "GENERAL",
        scale,
        theme,
    );
    y += 28.0 * scale;
    let general_card = ShellRect::new(content.x, y, content.w, row_h * 2.0);
    draw_settings_card(canvas, general_card, scale, theme);

    let toggle_x = general_card.right() - pad_x - 52.0 * scale;
    let text_w = (toggle_x - general_card.x - pad_x - 16.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            general_card.x + pad_x,
            general_card.y + 16.0 * scale,
            text_w,
            20.0 * scale,
        ),
        "Start with OS",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            general_card.x + pad_x,
            general_card.y + 39.0 * scale,
            text_w,
            20.0 * scale,
        ),
        "Launch LibreGHub minimized to the system tray at login",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_toggle(
        canvas,
        toggle_x,
        general_card.y + row_h * 0.5,
        scale,
        theme,
        ctrl.start_with_windows,
        true,
        false,
        Some(HitTarget::ToggleStartWithWindows),
        hits,
    );

    let ry2 = general_card.y + row_h;
    canvas.draw_hline(
        general_card.x + pad_x,
        ry2,
        general_card.w - pad_x * 2.0,
        to_shell_color(theme.colors.border),
    );
    let alert_active = if ctrl.preferences.battery_alert.enabled {
        Some(ctrl.preferences.battery_alert.threshold_percent)
    } else {
        None
    };
    let opts = [
        (
            "Off",
            alert_active.is_none(),
            HitTarget::SelectBatteryAlertThreshold(None),
        ),
        (
            "10%",
            alert_active == Some(10),
            HitTarget::SelectBatteryAlertThreshold(Some(10)),
        ),
        (
            "15%",
            alert_active == Some(15),
            HitTarget::SelectBatteryAlertThreshold(Some(15)),
        ),
        (
            "20%",
            alert_active == Some(20),
            HitTarget::SelectBatteryAlertThreshold(Some(20)),
        ),
    ];
    let seg_w = measure_segmented_width(
        &["Off", "10%", "15%", "20%"],
        scale,
        14.0 * scale,
        12.5 * scale,
    );
    let seg_x = general_card.right() - pad_x - seg_w;
    let r2_text_w = (seg_x - general_card.x - pad_x - 16.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            general_card.x + pad_x,
            ry2 + 16.0 * scale,
            r2_text_w,
            20.0 * scale,
        ),
        "Low-Battery Alert",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            general_card.x + pad_x,
            ry2 + 39.0 * scale,
            r2_text_w,
            20.0 * scale,
        ),
        "Show a quiet desktop notification when wireless gear runs low",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_segmented(
        canvas,
        seg_x,
        ry2 + (row_h - 38.0 * scale) * 0.5,
        38.0 * scale,
        scale,
        theme,
        &opts,
        14.0 * scale,
        12.5 * scale,
        true,
        hits,
    );

    y += general_card.h + 24.0 * scale;

    draw_section_kicker(
        canvas,
        ShellRect::new(content.x, y, content.w, 20.0 * scale),
        "MIGRATION",
        scale,
        theme,
    );
    y += 28.0 * scale;
    let mig_card = ShellRect::new(content.x, y, content.w, 80.0 * scale);
    draw_settings_card(canvas, mig_card, scale, theme);

    let mt = ShellRect::new(
        mig_card.x + pad_x,
        mig_card.y + (mig_card.h - tile_s) * 0.5,
        tile_s,
        tile_s,
    );
    draw_icon_tile(
        canvas,
        mt,
        scale,
        theme,
        to_shell_color(theme.colors.accent),
    );
    draw_icon_import(
        canvas,
        mt.x + tile_s * 0.5,
        mt.y + tile_s * 0.5,
        8.5 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );
    let imp_w = measure_pill_width("Import from G HUB", 13.0 * scale, 22.0 * scale, false)
        .max(168.0 * scale);
    let imp_btn = ShellRect::new(
        mig_card.right() - pad_x - imp_w,
        mig_card.y + (mig_card.h - 38.0 * scale) * 0.5,
        imp_w,
        38.0 * scale,
    );
    let m_text_w = (imp_btn.x - mt.right() - 24.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            mt.right() + 14.0 * scale,
            mig_card.y + 19.0 * scale,
            m_text_w,
            20.0 * scale,
        ),
        "Import from Logitech G HUB",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            mt.right() + 14.0 * scale,
            mig_card.y + 42.0 * scale,
            m_text_w,
            20.0 * scale,
        ),
        "Read profiles from your local settings.db file without modifying it",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_primary_cta(
        canvas,
        imp_btn,
        "Import from G HUB",
        scale,
        theme,
        true,
        false,
        None,
        Some(HitTarget::OpenImportModal),
        hits,
    );

    y += mig_card.h + 24.0 * scale;

    draw_section_kicker(
        canvas,
        ShellRect::new(content.x, y, content.w, 20.0 * scale),
        "UPDATES & SAFETY",
        scale,
        theme,
    );
    y += 28.0 * scale;

    let diag_extra_h = if ctrl.diagnostics_expanded {
        (ctrl.devices.len().max(1) as f32 * 30.0 + 62.0) * scale
    } else {
        0.0
    };
    let safety_card_h = row_h * 3.0 + diag_extra_h;
    let safety_card = ShellRect::new(content.x, y, content.w, safety_card_h);
    draw_settings_card(canvas, safety_card, scale, theme);

    let update_status_text = match &ctrl.update_status {
        None => "Ready to check".to_string(),
        Some(UpdateStatus::UpToDate { current }) => format!("Up to date ({current})"),
        Some(UpdateStatus::UpdateAvailable { latest, .. }) => format!("Update v{latest} available"),
        Some(UpdateStatus::CheckFailed { .. }) => "Could not check right now".to_string(),
    };
    let upd_w =
        measure_pill_width("Check Now", 12.5 * scale, 18.0 * scale, false).max(106.0 * scale);
    let upd_btn = ShellRect::new(
        safety_card.right() - pad_x - upd_w,
        safety_card.y + (row_h - 34.0 * scale) * 0.5,
        upd_w,
        34.0 * scale,
    );
    let u_text_w = (upd_btn.x - safety_card.x - pad_x - 16.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            safety_card.x + pad_x,
            safety_card.y + 16.0 * scale,
            u_text_w,
            20.0 * scale,
        ),
        "Check for Updates",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            safety_card.x + pad_x,
            safety_card.y + 39.0 * scale,
            u_text_w,
            20.0 * scale,
        ),
        format!(
            "Manual check only · LibreGHub never connects in the background ({update_status_text})"
        ),
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_secondary_pill(
        canvas,
        upd_btn,
        "Check Now",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::CheckForUpdates),
        hits,
    );

    let sy2 = safety_card.y + row_h;
    canvas.draw_hline(
        safety_card.x + pad_x,
        sy2,
        safety_card.w - pad_x * 2.0,
        to_shell_color(theme.colors.border),
    );
    let sh_tile = ShellRect::new(
        safety_card.x + pad_x,
        sy2 + (row_h - tile_s) * 0.5,
        tile_s,
        tile_s,
    );
    draw_icon_tile(
        canvas,
        sh_tile,
        scale,
        theme,
        to_shell_color(theme.colors.success),
    );
    draw_icon_shield(
        canvas,
        sh_tile.x + tile_s * 0.5,
        sh_tile.y + tile_s * 0.5,
        8.5 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.success),
    );
    let local_w =
        measure_pill_width("Local Only", 12.0 * scale, 12.0 * scale, false).max(88.0 * scale);
    let local_rect = ShellRect::new(
        safety_card.right() - pad_x - local_w,
        sy2 + (row_h - 28.0 * scale) * 0.5,
        local_w,
        28.0 * scale,
    );
    let l_text_w = (local_rect.x - sh_tile.right() - 24.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            sh_tile.right() + 14.0 * scale,
            sy2 + 16.0 * scale,
            l_text_w,
            20.0 * scale,
        ),
        "Local-Only Privacy & Hardware Safety",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(sh_tile.right() + 14.0 * scale, sy2 + 39.0 * scale, l_text_w, 20.0 * scale),
        "Zero accounts, zero telemetry, automatic backup before every write, never flashes firmware",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_badge_pill(
        canvas,
        local_rect,
        "Local Only",
        scale,
        12.0 * scale,
        false,
        to_shell_color(theme.colors.success_bg),
        to_shell_color(theme.colors.success_border),
        to_shell_color(theme.colors.success),
        None,
    );

    let sy3 = sy2 + row_h;
    canvas.draw_hline(
        safety_card.x + pad_x,
        sy3,
        safety_card.w - pad_x * 2.0,
        to_shell_color(theme.colors.border),
    );
    let diag_lbl = if ctrl.diagnostics_expanded {
        "Hide"
    } else {
        "Show"
    };
    let diag_w = measure_pill_width(diag_lbl, 12.5 * scale, 18.0 * scale, false).max(74.0 * scale);
    let diag_btn = ShellRect::new(
        safety_card.right() - pad_x - diag_w,
        sy3 + (row_h - 34.0 * scale) * 0.5,
        diag_w,
        34.0 * scale,
    );
    let d_text_w = (diag_btn.x - safety_card.x - pad_x - 16.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            safety_card.x + pad_x,
            sy3 + 16.0 * scale,
            d_text_w,
            20.0 * scale,
        ),
        "Hardware Diagnostics",
        f32::from(theme.typography.title.size_px) * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            safety_card.x + pad_x,
            sy3 + 39.0 * scale,
            d_text_w,
            20.0 * scale,
        ),
        "Technical device identifiers and anonymized bug report export",
        f32::from(theme.typography.body.size_px) * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_secondary_pill(
        canvas,
        diag_btn,
        diag_lbl,
        scale,
        theme,
        ctrl.diagnostics_expanded,
        true,
        Some(HitTarget::ToggleHardwareDiagnostics),
        hits,
    );

    if ctrl.diagnostics_expanded {
        let mut dy = sy3 + row_h;
        let well_h = diag_extra_h - 16.0 * scale;
        let well = ShellRect::new(
            safety_card.x + pad_x,
            dy,
            safety_card.w - pad_x * 2.0,
            well_h,
        );
        canvas.fill_rounded_rect(well, 12.0 * scale, to_shell_color(theme.colors.input_well));
        canvas.stroke_rounded_rect(
            well,
            12.0 * scale,
            (1.0 * scale).max(0.8),
            to_shell_color(theme.colors.border),
        );
        dy += 12.0 * scale;
        if ctrl.devices.is_empty() {
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    well.x + 14.0 * scale,
                    dy,
                    well.w - 28.0 * scale,
                    22.0 * scale,
                ),
                "No devices connected",
                12.0 * scale,
                600,
                true,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Left,
            );
            dy += 28.0 * scale;
        } else {
            for dev in &ctrl.devices {
                let status = if dev.panel.is_read_only {
                    dev.panel
                        .read_only_reason
                        .as_deref()
                        .unwrap_or("Read-only safety lock")
                        .to_string()
                } else {
                    "Protocol verified".to_string()
                };
                let line = format!(
                    "{} · {} · {}",
                    short_device_name(&dev.summary.name),
                    dev.identity_pill,
                    status
                );
                canvas.draw_text_no_ellipsis(
                    ShellRect::new(
                        well.x + 14.0 * scale,
                        dy,
                        well.w - 28.0 * scale,
                        22.0 * scale,
                    ),
                    line,
                    12.0 * scale,
                    600,
                    true,
                    if dev.panel.is_read_only {
                        to_shell_color(theme.colors.warning)
                    } else {
                        to_shell_color(theme.colors.text_secondary)
                    },
                    TextAlign::Left,
                );
                dy += 28.0 * scale;
            }
        }
        let exp_w = measure_pill_width(
            "Export Anonymized Report",
            12.5 * scale,
            18.0 * scale,
            false,
        )
        .max(200.0 * scale);
        draw_secondary_pill(
            canvas,
            ShellRect::new(well.x + 14.0 * scale, dy + 2.0 * scale, exp_w, 32.0 * scale),
            "Export Anonymized Report",
            scale,
            theme,
            false,
            true,
            Some(HitTarget::ExportBugReport),
            hits,
        );
    }

    (safety_card.bottom() + 24.0 * scale - start_y) / scale
}

fn monogram(name: &str) -> String {
    let letters: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if letters.is_empty() {
        "AP".to_string()
    } else {
        letters
    }
}

fn primary_lighting_description(ctrl: &WorkbenchController) -> (&'static str, &'static str) {
    for dev in &ctrl.devices {
        if let Some(zone) = dev.panel.lighting.first() {
            return match zone.effect {
                LightingEffect::Static { color } => ("Solid", human_color_name(color)),
                LightingEffect::Breathing { color, .. } => ("Breathing", human_color_name(color)),
                LightingEffect::ColorCycle { .. } => ("Color Cycle", "Spectrum"),
                LightingEffect::Off => ("Off", "Dark"),
            };
        }
    }
    ("Solid", "Sky Blue")
}
