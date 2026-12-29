//! Nocturne v1.0 Studio Header `Inline Strip` and anchored Software Profile popover.

use core_designsystem::DesignTheme;
use ui::{OperatingMode, StudioProfileBarState};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::ManagedDevice;
use crate::workbench::layout::{HitRegion, HitTarget};
use crate::workbench::widgets::{
    draw_badge_pill, draw_primary_cta, draw_secondary_pill, measure_pill_width, measure_ui_text,
};

/// Result of rendering the `Inline Strip` row, returning its height and popover anchor rect.
pub struct InlineStripLayout {
    /// Total consumed height of the strip row including top separator.
    pub height: f32,
    /// Trigger pill rectangle for anchoring the floating profile popover.
    pub dropdown_rect: ShellRect,
}

/// Renders the compact `PROFILE · Host Mode | Onboard Mode · Sync to Onboard · Auto-backup` row.
#[allow(clippy::too_many_arguments)]
pub fn render_inline_strip(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> InlineStripLayout {
    let bar = &dev.parity.profile_bar;
    let pad_y = 8.0 * scale;
    let row_h = 34.0 * scale;
    let sep_y = y;
    canvas.draw_hline(x, sep_y, w, to_shell_color(theme.colors.border));

    let cur_y_default = sep_y + pad_y;
    let gap = 8.0 * scale;

    let kicker = "PROFILE";
    let kw = measure_ui_text(kicker, 12.0 * scale, false) + 6.0 * scale;
    let profile_lbl = bar.active_profile_label();
    let drop_w = (measure_pill_width(&profile_lbl, 12.5 * scale, 13.0 * scale, false))
        .clamp(124.0 * scale, (w * 0.34).max(124.0 * scale));
    let new_w = measure_pill_width("+ New", 12.0 * scale, 12.0 * scale, false).max(66.0 * scale);
    let dup_w =
        measure_pill_width("Duplicate", 12.0 * scale, 12.0 * scale, false).max(86.0 * scale);
    let left_total = kw + gap + drop_w + gap + new_w + gap + dup_w;

    let mode_labels = [OperatingMode::Host.label(), OperatingMode::Onboard.label()];
    let mode_widths: [f32; 2] = [
        (measure_ui_text(mode_labels[0], 12.0 * scale, false) + 26.0 * scale).ceil(),
        (measure_ui_text(mode_labels[1], 12.0 * scale, false) + 26.0 * scale).ceil(),
    ];
    let inner_pad = 3.0 * scale;
    let mode_total = mode_widths[0] + mode_widths[1] + inner_pad * 2.0;

    let sync_lbl = bar.sync_cta_label();
    let sync_w = measure_pill_width(sync_lbl, 12.0 * scale, 15.0 * scale, false).max(124.0 * scale);
    let backup_lbl = bar.backup_badge_label();
    let backup_w =
        (measure_ui_text(&backup_lbl, 12.0 * scale, false) + 26.0 * scale).max(118.0 * scale);
    let right_total = sync_w + gap + backup_w;

    let single_row = left_total + 16.0 * scale + mode_total + 16.0 * scale + right_total <= w;
    let two_row = !single_row && left_total + 16.0 * scale + right_total <= w;

    let mut cur_y = cur_y_default;
    let mut lx = x;

    canvas.draw_text_no_ellipsis(
        ShellRect::new(lx, cur_y, kw, row_h),
        kicker,
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    lx += kw + gap;

    let dropdown_rect = ShellRect::new(lx, cur_y, drop_w, row_h);
    let drop_radius = 10.0 * scale;
    canvas.fill_rounded_rect(
        dropdown_rect,
        drop_radius,
        if bar.popover_open {
            to_shell_color(theme.colors.accent_bg)
        } else {
            to_shell_color(theme.colors.surface_raised)
        },
    );
    canvas.stroke_rounded_rect(
        dropdown_rect,
        drop_radius,
        (1.1 * scale).max(0.9),
        if bar.popover_open {
            to_shell_color(theme.colors.accent_border)
        } else {
            to_shell_color(theme.colors.border_strong)
        },
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            dropdown_rect.x + 12.0 * scale,
            dropdown_rect.y,
            (dropdown_rect.w - 24.0 * scale).max(40.0 * scale),
            dropdown_rect.h,
        ),
        profile_lbl,
        12.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Center,
    );
    hits.push(HitRegion::new(
        dropdown_rect,
        HitTarget::ToggleProfilePopover,
        true,
    ));
    lx += drop_w + gap;

    draw_secondary_pill(
        canvas,
        ShellRect::new(lx, cur_y, new_w, row_h),
        "+ New",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::CreateSoftwareProfile),
        hits,
    );
    lx += new_w + gap;

    draw_secondary_pill(
        canvas,
        ShellRect::new(lx, cur_y, dup_w, row_h),
        "Duplicate",
        scale,
        theme,
        false,
        bar.active_profile().is_some(),
        Some(HitTarget::DuplicateSoftwareProfile),
        hits,
    );

    let (mode_x, mode_y, right_x, right_y) = if single_row {
        let free = w - left_total - mode_total - right_total;
        let mx = x + left_total + (free * 0.5).max(12.0 * scale);
        (mx, cur_y, x + w - right_total, cur_y)
    } else if two_row {
        cur_y += row_h + 8.0 * scale;
        (x, cur_y, x + w - right_total, cur_y_default)
    } else {
        cur_y += row_h + 8.0 * scale;
        let my = cur_y;
        cur_y += row_h + 8.0 * scale;
        (x, my, x, cur_y)
    };

    draw_operating_mode_switch(
        canvas,
        mode_x,
        mode_y,
        row_h,
        &mode_widths,
        scale,
        theme,
        bar,
        hits,
    );

    let sync_rect = ShellRect::new(right_x, right_y, sync_w, row_h);
    draw_primary_cta(
        canvas,
        sync_rect,
        sync_lbl,
        scale,
        theme,
        bar.can_sync_to_onboard(),
        false,
        None,
        Some(HitTarget::SyncProfileToOnboard),
        hits,
    );

    let backup_rect = ShellRect::new(sync_rect.right() + gap, right_y, backup_w, row_h);
    let (b_bg, b_border, b_ink) = if bar.is_flash_read_only {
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
    let clean_backup = backup_lbl.strip_prefix("● ").unwrap_or(backup_lbl.as_str());
    draw_badge_pill(
        canvas,
        backup_rect,
        clean_backup,
        scale,
        12.0 * scale,
        false,
        b_bg,
        b_border,
        b_ink,
        Some(b_ink),
    );

    let bottom = (right_y + row_h).max(mode_y + row_h).max(cur_y + row_h);
    canvas.draw_hline(x, bottom + pad_y, w, to_shell_color(theme.colors.border));

    InlineStripLayout {
        height: (bottom + pad_y) - sep_y,
        dropdown_rect,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_operating_mode_switch(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    h: f32,
    widths: &[f32; 2],
    scale: f32,
    theme: &DesignTheme,
    bar: &StudioProfileBarState,
    hits: &mut Vec<HitRegion>,
) {
    let inner_pad = 3.0 * scale;
    let total_w = widths[0] + widths[1] + inner_pad * 2.0;
    let track = ShellRect::new(x, y, total_w, h);
    canvas.fill_rounded_rect(track, h * 0.5, ShellColor::rgba(0, 0, 0, 96));
    canvas.stroke_rounded_rect(
        track,
        h * 0.5,
        (1.0 * scale).max(0.9),
        to_shell_color(theme.colors.border_strong),
    );

    let mut cx = track.x + inner_pad;
    let item_h = (h - inner_pad * 2.0).max(20.0 * scale);
    let item_y = track.y + inner_pad;
    for (idx, mode) in OperatingMode::ALL.into_iter().enumerate() {
        let w = widths[idx];
        let item_rect = ShellRect::new(cx, item_y, w, item_h);
        let active = bar.operating_mode == mode;
        let enabled = mode == OperatingMode::Host || bar.can_select_onboard_mode();
        if active {
            let fill = match mode {
                OperatingMode::Host => to_shell_color(theme.colors.success),
                OperatingMode::Onboard => to_shell_color(theme.colors.accent),
            };
            canvas.fill_rounded_rect(item_rect, item_h * 0.5, fill);
            canvas.draw_text_no_ellipsis(
                item_rect,
                mode.label(),
                12.0 * scale,
                800,
                false,
                to_shell_color(theme.colors.accent_ink),
                TextAlign::Center,
            );
        } else {
            let ink = if enabled {
                to_shell_color(theme.colors.text_secondary)
            } else {
                to_shell_color(theme.colors.text_tertiary)
            };
            canvas.draw_text_no_ellipsis(
                item_rect,
                mode.label(),
                12.0 * scale,
                700,
                false,
                ink,
                TextAlign::Center,
            );
        }
        hits.push(HitRegion::new(
            item_rect,
            HitTarget::SetOperatingMode(mode),
            enabled,
        ));
        cx += w;
    }
}

/// Renders the anchored Software Profile management popover when `bar.popover_open` is `true`.
pub fn render_profile_popover(
    canvas: &mut Canvas,
    anchor: ShellRect,
    viewport_right: f32,
    scale: f32,
    theme: &DesignTheme,
    bar: &StudioProfileBarState,
    hits: &mut Vec<HitRegion>,
) {
    if !bar.popover_open {
        return;
    }
    let visible_rows = bar.profiles.len().min(6);
    let row_h = 34.0 * scale;
    let action_h = 32.0 * scale;
    let pop_w = (320.0 * scale).min((viewport_right - anchor.x - 16.0 * scale).max(260.0 * scale));
    let pop_x = anchor
        .x
        .min((viewport_right - pop_w - 16.0 * scale).max(16.0 * scale));
    let pop_y = anchor.bottom() + 6.0 * scale;
    let pop_h =
        16.0 * scale + visible_rows as f32 * row_h + 14.0 * scale + action_h * 2.0 + 18.0 * scale;
    let pop = ShellRect::new(pop_x, pop_y, pop_w, pop_h);

    canvas.fill_rounded_rect(pop, 14.0 * scale, ShellColor::rgb(20, 27, 41));
    canvas.stroke_rounded_rect(
        pop,
        14.0 * scale,
        (1.2 * scale).max(1.0),
        to_shell_color(theme.colors.accent_border),
    );
    hits.push(HitRegion::new(pop, HitTarget::NoOp, true));

    let mut ry = pop.y + 8.0 * scale;
    for item in bar.profiles.iter().take(6) {
        let row = ShellRect::new(
            pop.x + 8.0 * scale,
            ry,
            pop.w - 16.0 * scale,
            row_h - 2.0 * scale,
        );
        let active = bar.active_profile_id.as_deref() == Some(item.id.as_str());
        if active {
            canvas.fill_rounded_rect(row, 8.0 * scale, to_shell_color(theme.colors.accent_bg));
        }
        let badge_reserve = if item.is_persistent_default {
            72.0 * scale
        } else {
            8.0 * scale
        };
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                row.x + 12.0 * scale,
                row.y,
                (row.w - badge_reserve - 16.0 * scale).max(60.0 * scale),
                row.h,
            ),
            &item.name,
            12.5 * scale,
            if active { 700 } else { 600 },
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        if item.is_persistent_default {
            let bw = 62.0 * scale;
            draw_badge_pill(
                canvas,
                ShellRect::new(
                    row.right() - bw - 8.0 * scale,
                    row.y + (row.h - 20.0 * scale) * 0.5,
                    bw,
                    20.0 * scale,
                ),
                "Default",
                scale,
                12.0 * scale,
                false,
                to_shell_color(theme.colors.success_bg),
                to_shell_color(theme.colors.success_border),
                to_shell_color(theme.colors.success),
                None,
            );
        }
        hits.push(HitRegion::new(
            row,
            HitTarget::SelectSoftwareProfile(item.id.clone()),
            true,
        ));
        ry += row_h;
    }

    ry += 4.0 * scale;
    canvas.draw_hline(
        pop.x + 10.0 * scale,
        ry,
        pop.w - 20.0 * scale,
        to_shell_color(theme.colors.border),
    );
    ry += 8.0 * scale;

    let half_w = (pop.w - 24.0 * scale) * 0.5;
    draw_secondary_pill(
        canvas,
        ShellRect::new(pop.x + 8.0 * scale, ry, half_w, action_h - 2.0 * scale),
        "+ New",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::CreateSoftwareProfile),
        hits,
    );
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            pop.x + 16.0 * scale + half_w,
            ry,
            half_w,
            action_h - 2.0 * scale,
        ),
        "Duplicate",
        scale,
        theme,
        false,
        bar.active_profile().is_some(),
        Some(HitTarget::DuplicateSoftwareProfile),
        hits,
    );
    ry += action_h + 6.0 * scale;

    let def_w = (pop.w - 24.0 * scale) * 0.64;
    let del_w = (pop.w - 24.0 * scale) - def_w - 8.0 * scale;
    draw_secondary_pill(
        canvas,
        ShellRect::new(pop.x + 8.0 * scale, ry, def_w, action_h - 2.0 * scale),
        bar.toggle_default_label(),
        scale,
        theme,
        bar.active_profile()
            .is_some_and(|p| p.is_persistent_default),
        bar.active_profile().is_some(),
        Some(HitTarget::TogglePersistentDefaultProfile),
        hits,
    );
    let del_rect = ShellRect::new(
        pop.x + 16.0 * scale + def_w,
        ry,
        del_w,
        action_h - 2.0 * scale,
    );
    let can_del = bar.can_delete_active_profile();
    let d_alpha = if can_del { 1.0 } else { 0.4 };
    canvas.fill_rounded_rect(
        del_rect,
        del_rect.h * 0.5,
        to_shell_color(theme.colors.danger_bg).with_alpha((255.0 * d_alpha) as u8),
    );
    canvas.stroke_rounded_rect(
        del_rect,
        del_rect.h * 0.5,
        (1.0 * scale).max(0.8),
        to_shell_color(theme.colors.danger_border).with_alpha((255.0 * d_alpha) as u8),
    );
    canvas.draw_text_no_ellipsis(
        del_rect,
        "Delete",
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.danger).with_alpha((255.0 * d_alpha) as u8),
        TextAlign::Center,
    );
    hits.push(HitRegion::new(
        del_rect,
        HitTarget::DeleteSoftwareProfile,
        can_del,
    ));
}
