//! Global Quick Find overlay and read-only Logitech G HUB import modal.

use ui::{ExpandedImportModalState, ImportAssetCategory, ImportModalPhase};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::WorkbenchController;
use crate::workbench::layout::{HitRegion, HitTarget, IMPORT_MODAL_MAX_WIDTH, QUICK_FIND_WIDTH};
use crate::workbench::widgets::{
    draw_badge_pill, draw_icon_check, draw_icon_search, draw_keycap, draw_primary_cta,
    draw_secondary_pill, measure_pill_width, measure_ui_text,
};

/// Renders the centered `560 px` Quick Find modal over a calm dark scrim.
pub fn render_quick_find_overlay(
    canvas: &mut Canvas,
    width: f32,
    height: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) {
    let Some(qf) = &ctrl.quick_find else {
        return;
    };
    let theme = &ctrl.theme;

    let modal_w = (QUICK_FIND_WIDTH * scale).min(width - 40.0 * scale);
    let filtered = qf.filtered_items();
    let max_visible = 7usize;
    let visible_count = filtered.len().min(max_visible);
    let list_h = if visible_count == 0 {
        56.0 * scale
    } else {
        visible_count as f32 * 44.0 * scale + 12.0 * scale
    };
    let header_h = 54.0 * scale;
    let footer_h = 36.0 * scale;
    let modal_h = (header_h + list_h + footer_h).min(height - 96.0 * scale);
    let modal_x = (width - modal_w) * 0.5;
    let modal_y = (78.0 * scale).min((height - modal_h) * 0.5);
    let modal = ShellRect::new(modal_x, modal_y, modal_w, modal_h);
    let radius = f32::from(theme.radius.card) * scale;

    scrim_background_texts(canvas, modal, ShellColor::rgb(5, 8, 15), 0.28);

    let full = ShellRect::new(0.0, 0.0, width, height);
    canvas.fill_rect(full, ShellColor::rgba(5, 8, 15, 184));
    hits.push(HitRegion::new(full, HitTarget::CloseQuickFind, true));

    canvas.fill_rounded_rect(modal, radius, ShellColor::rgb(19, 26, 40));
    canvas.stroke_rounded_rect(
        modal,
        radius,
        (1.2 * scale).max(1.0),
        to_shell_color(theme.colors.accent).with_alpha(92),
    );
    hits.push(HitRegion::new(modal, HitTarget::OpenQuickFind, true));

    let icon_cx = modal.x + 26.0 * scale;
    let icon_cy = modal.y + header_h * 0.5;
    draw_icon_search(
        canvas,
        icon_cx,
        icon_cy,
        7.0 * scale,
        1.5 * scale,
        to_shell_color(theme.colors.accent),
    );
    let esc_rect = ShellRect::new(
        modal.right() - 52.0 * scale,
        icon_cy - 12.0 * scale,
        36.0 * scale,
        24.0 * scale,
    );
    draw_keycap(canvas, esc_rect, "Esc", scale, theme);
    hits.push(HitRegion::new(esc_rect, HitTarget::CloseQuickFind, true));

    let input_text = if qf.query.is_empty() {
        "Jump to device, DPI, RGB, EQ, macro, backup, import."
    } else {
        qf.query.as_str()
    };
    let input_color = if qf.query.is_empty() {
        to_shell_color(theme.colors.text_tertiary)
    } else {
        to_shell_color(theme.colors.text_primary)
    };
    canvas.draw_text(
        ShellRect::new(
            modal.x + 44.0 * scale,
            modal.y,
            (esc_rect.x - modal.x - 54.0 * scale).max(80.0 * scale),
            header_h,
        ),
        input_text,
        14.0 * scale,
        if qf.query.is_empty() { 500 } else { 700 },
        false,
        input_color,
        TextAlign::Left,
        false,
    );
    canvas.draw_hline(
        modal.x,
        modal.y + header_h,
        modal.w,
        to_shell_color(theme.colors.border),
    );

    let list_top = modal.y + header_h + 6.0 * scale;
    if filtered.is_empty() {
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                modal.x + 20.0 * scale,
                list_top,
                modal.w - 40.0 * scale,
                40.0 * scale,
            ),
            "No matching gear or settings",
            13.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Center,
        );
    } else {
        let selected = qf.selected_index.min(filtered.len() - 1);
        let window_start = if selected >= max_visible {
            selected - max_visible + 1
        } else {
            0
        };
        for (offset, item) in filtered
            .iter()
            .skip(window_start)
            .take(max_visible)
            .enumerate()
        {
            let real_idx = window_start + offset;
            let row_rect = ShellRect::new(
                modal.x + 8.0 * scale,
                list_top + offset as f32 * 44.0 * scale,
                modal.w - 16.0 * scale,
                40.0 * scale,
            );
            let is_sel = real_idx == selected;
            if is_sel {
                canvas.fill_rounded_rect(
                    row_rect,
                    10.0 * scale,
                    to_shell_color(theme.colors.accent_bg),
                );
                canvas.stroke_rounded_rect(
                    row_rect,
                    10.0 * scale,
                    (1.0 * scale).max(0.8),
                    to_shell_color(theme.colors.accent_border).with_alpha(96),
                );
            }
            let sub_w = measure_ui_text(&item.subtitle, 12.0 * scale, false) + 12.0 * scale;
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    row_rect.x + 14.0 * scale,
                    row_rect.y,
                    (row_rect.w - sub_w - 28.0 * scale).max(80.0 * scale),
                    row_rect.h,
                ),
                &item.title,
                13.5 * scale,
                700,
                false,
                to_shell_color(theme.colors.text_primary),
                TextAlign::Left,
            );
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    row_rect.right() - sub_w - 10.0 * scale,
                    row_rect.y,
                    sub_w,
                    row_rect.h,
                ),
                &item.subtitle,
                12.0 * scale,
                600,
                false,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Right,
            );
            hits.push(HitRegion::new(
                row_rect,
                HitTarget::ExecuteQuickFindHit(real_idx),
                true,
            ));
        }
    }

    let foot_y = modal.bottom() - footer_h;
    canvas.draw_hline(
        modal.x,
        foot_y,
        modal.w,
        to_shell_color(theme.colors.border),
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(modal.x + 16.0 * scale, foot_y, modal.w * 0.56, footer_h),
        "Use Arrows to select · Enter to jump",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            modal.x + modal.w * 0.56,
            foot_y,
            modal.w * 0.44 - 16.0 * scale,
            footer_h,
        ),
        "Shortcut: / or Ctrl+K",
        12.0 * scale,
        600,
        true,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Right,
    );
}

/// Renders the expanded 5-category G HUB `settings.db` import modal (zero V2 notices).
pub fn render_import_modal(
    canvas: &mut Canvas,
    width: f32,
    height: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    hits: &mut Vec<HitRegion>,
) {
    if let Some(exp) = &ctrl.expanded_import_modal {
        render_expanded_import_modal(canvas, width, height, scale, ctrl, exp, hits);
        return;
    }
    let Some(modal_state) = &ctrl.import_modal else {
        return;
    };
    let theme = &ctrl.theme;

    let modal_w = (IMPORT_MODAL_MAX_WIDTH * scale).min(width - 40.0 * scale);
    let max_h = height - 64.0 * scale;
    let preview_rows = modal_state
        .preview
        .as_ref()
        .map_or(1, |p| p.rows.len().min(4));
    let wal_extra = if modal_state.preview.as_ref().is_some_and(|p| p.wal_detected) {
        48.0 * scale
    } else {
        0.0
    };
    let modal_h = (256.0 * scale + preview_rows as f32 * 70.0 * scale + wal_extra).min(max_h);
    let modal = ShellRect::new(
        (width - modal_w) * 0.5,
        (height - modal_h) * 0.5,
        modal_w,
        modal_h,
    );
    let radius = f32::from(theme.radius.lg) * scale;

    scrim_background_texts(canvas, modal, ShellColor::rgb(5, 8, 15), 0.25);

    let full = ShellRect::new(0.0, 0.0, width, height);
    canvas.fill_rect(full, ShellColor::rgba(5, 8, 15, 192));
    hits.push(HitRegion::new(full, HitTarget::CloseImportModal, true));

    canvas.fill_rounded_rect(modal, radius, ShellColor::rgb(19, 25, 38));
    canvas.stroke_rounded_rect(
        modal,
        radius,
        (1.2 * scale).max(1.0),
        to_shell_color(theme.colors.border_strong),
    );
    hits.push(HitRegion::new(modal, HitTarget::OpenImportModal, false));

    let pad_x = 24.0 * scale;
    let close_w = measure_pill_width("Close", 12.5 * scale, 16.0 * scale, false).max(68.0 * scale);
    let close_btn = ShellRect::new(
        modal.right() - pad_x - close_w,
        modal.y + 20.0 * scale,
        close_w,
        34.0 * scale,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            modal.x + pad_x,
            modal.y + 20.0 * scale,
            close_btn.x - modal.x - pad_x - 12.0 * scale,
            24.0 * scale,
        ),
        "Import from Logitech G HUB",
        19.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            modal.x + pad_x,
            modal.y + 46.0 * scale,
            close_btn.x - modal.x - pad_x - 12.0 * scale,
            18.0 * scale,
        ),
        "Read-only local copy · Your G HUB file stays untouched",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_secondary_pill(
        canvas,
        close_btn,
        "Close",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::CloseImportModal),
        hits,
    );

    let mut y = modal.y + 84.0 * scale;

    let src_h = 62.0 * scale;
    let src_bar = ShellRect::new(modal.x + pad_x, y, modal.w - pad_x * 2.0, src_h);
    canvas.fill_rounded_rect(
        src_bar,
        12.0 * scale,
        to_shell_color(theme.colors.input_well),
    );
    canvas.stroke_rounded_rect(
        src_bar,
        12.0 * scale,
        (1.0 * scale).max(0.8),
        to_shell_color(theme.colors.border),
    );

    let browse_w =
        measure_pill_width("Browse.", 12.5 * scale, 16.0 * scale, false).max(88.0 * scale);
    let browse_btn = ShellRect::new(
        src_bar.right() - 12.0 * scale - browse_w,
        src_bar.y + (src_h - 32.0 * scale) * 0.5,
        browse_w,
        32.0 * scale,
    );
    let ro_w = measure_pill_width("Read-only", 12.0 * scale, 11.0 * scale, false).max(82.0 * scale);
    let ro_pill = ShellRect::new(
        browse_btn.x - 10.0 * scale - ro_w,
        src_bar.y + (src_h - 26.0 * scale) * 0.5,
        ro_w,
        26.0 * scale,
    );
    let path_w = (ro_pill.x - src_bar.x - 24.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            src_bar.x + 14.0 * scale,
            src_bar.y + 11.0 * scale,
            path_w,
            16.0 * scale,
        ),
        "Detected local G HUB database",
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    let display_path = match &modal_state.phase {
        ImportModalPhase::NoFileFound { default_path } => default_path.as_str(),
        _ => modal_state
            .preview
            .as_ref()
            .map_or(ctrl.default_import_path.as_str(), |p| {
                p.source_label.as_str()
            }),
    };
    canvas.draw_text(
        ShellRect::new(
            src_bar.x + 14.0 * scale,
            src_bar.y + 30.0 * scale,
            path_w,
            20.0 * scale,
        ),
        display_path,
        12.0 * scale,
        700,
        true,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    draw_badge_pill(
        canvas,
        ro_pill,
        "Read-only",
        scale,
        12.0 * scale,
        false,
        to_shell_color(theme.colors.success_bg),
        to_shell_color(theme.colors.success_border),
        to_shell_color(theme.colors.success),
        None,
    );
    draw_secondary_pill(
        canvas,
        browse_btn,
        "Browse...",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::BrowseImportFile),
        hits,
    );
    y += src_h + 14.0 * scale;

    let footer_h = 68.0 * scale;
    let body_bottom = modal.bottom() - footer_h;
    match &modal_state.phase {
        ImportModalPhase::PreviewReady | ImportModalPhase::Importing => {
            if let Some(preview) = &modal_state.preview {
                if preview.wal_detected {
                    let wal =
                        ShellRect::new(modal.x + pad_x, y, modal.w - pad_x * 2.0, 36.0 * scale);
                    canvas.fill_rounded_rect(
                        wal,
                        10.0 * scale,
                        to_shell_color(theme.colors.warning_bg),
                    );
                    canvas.stroke_rounded_rect(
                        wal,
                        10.0 * scale,
                        (1.0 * scale).max(0.8),
                        to_shell_color(theme.colors.warning_border),
                    );
                    canvas.draw_text_no_ellipsis(
                        ShellRect::new(wal.x + 14.0 * scale, wal.y, wal.w - 28.0 * scale, wal.h),
                        "G HUB is currently running · Close G HUB first if recent edits are missing.",
                        12.0 * scale,
                        600,
                        false,
                        to_shell_color(theme.colors.warning_ink),
                        TextAlign::Left,
                    );
                    y += 46.0 * scale;
                }

                let row_h = 60.0 * scale;
                let row_gap = 10.0 * scale;
                let max_visible = (((body_bottom - y + row_gap) / (row_h + row_gap))
                    .floor()
                    .max(1.0) as usize)
                    .min(4);
                let total_rows = preview.rows.len();
                let max_offset = total_rows.saturating_sub(max_visible);
                let start_idx = ctrl.import_scroll_offset.min(max_offset);
                let list_top = y;
                for (idx, row) in preview
                    .rows
                    .iter()
                    .enumerate()
                    .skip(start_idx)
                    .take(max_visible)
                {
                    if y + row_h > body_bottom {
                        break;
                    }
                    let is_selected = modal_state.selected_rows.get(idx).copied().unwrap_or(false);
                    let card = ShellRect::new(modal.x + pad_x, y, modal.w - pad_x * 2.0, row_h);
                    canvas.fill_rounded_rect(card, 12.0 * scale, ShellColor::rgb(26, 33, 48));
                    canvas.stroke_rounded_rect(
                        card,
                        12.0 * scale,
                        (1.0 * scale).max(0.8),
                        if is_selected {
                            to_shell_color(theme.colors.accent_border)
                        } else {
                            to_shell_color(theme.colors.border_strong)
                        },
                    );

                    let cb_s = 20.0 * scale;
                    let cb = ShellRect::new(
                        card.x + 14.0 * scale,
                        card.y + (row_h - cb_s) * 0.5,
                        cb_s,
                        cb_s,
                    );
                    if is_selected {
                        canvas.fill_rounded_rect(
                            cb,
                            5.0 * scale,
                            to_shell_color(theme.colors.accent),
                        );
                        draw_icon_check(
                            canvas,
                            cb.x + cb_s * 0.5,
                            cb.y + cb_s * 0.5,
                            5.2 * scale,
                            1.8 * scale,
                            to_shell_color(theme.colors.accent_ink),
                        );
                    } else {
                        canvas.fill_rounded_rect(
                            cb,
                            5.0 * scale,
                            ShellColor::rgba(255, 255, 255, 10),
                        );
                        canvas.stroke_rounded_rect(
                            cb,
                            5.0 * scale,
                            (1.0 * scale).max(0.8),
                            to_shell_color(theme.colors.border_strong),
                        );
                    }

                    let name_w =
                        measure_ui_text(&row.profile_name, 14.0 * scale, false) + 6.0 * scale;
                    canvas.draw_text_no_ellipsis(
                        ShellRect::new(
                            cb.right() + 14.0 * scale,
                            card.y + 11.0 * scale,
                            name_w,
                            20.0 * scale,
                        ),
                        &row.profile_name,
                        14.0 * scale,
                        700,
                        false,
                        to_shell_color(theme.colors.text_primary),
                        TextAlign::Left,
                    );
                    let dev_pill_w =
                        measure_pill_width(&row.device_name, 12.0 * scale, 10.0 * scale, false);
                    let dev_pill_x = (cb.right() + 14.0 * scale + name_w + 8.0 * scale)
                        .min(card.right() - 14.0 * scale - dev_pill_w);
                    draw_badge_pill(
                        canvas,
                        ShellRect::new(dev_pill_x, card.y + 10.0 * scale, dev_pill_w, 22.0 * scale),
                        &row.device_name,
                        scale,
                        12.0 * scale,
                        false,
                        to_shell_color(theme.colors.accent_bg),
                        to_shell_color(theme.colors.accent_border).with_alpha(96),
                        to_shell_color(theme.colors.accent),
                        None,
                    );
                    canvas.draw_text_no_ellipsis(
                        ShellRect::new(
                            cb.right() + 14.0 * scale,
                            card.y + 33.0 * scale,
                            card.w - 64.0 * scale,
                            18.0 * scale,
                        ),
                        &row.summary_badge,
                        12.0 * scale,
                        500,
                        false,
                        to_shell_color(theme.colors.text_secondary),
                        TextAlign::Left,
                    );

                    hits.push(HitRegion::new(card, HitTarget::ToggleImportRow(idx), true));
                    y += row_h + row_gap;
                }
                if total_rows > max_visible {
                    let track_h = (body_bottom - list_top - 10.0 * scale).max(24.0 * scale);
                    let ratio = (max_visible as f32 / total_rows as f32).clamp(0.15, 0.90);
                    let thumb_h = (track_h * ratio).max(24.0 * scale);
                    let scroll_t = start_idx as f32 / max_offset.max(1) as f32;
                    let thumb_y = list_top + (track_h - thumb_h) * scroll_t;
                    canvas.fill_rounded_rect(
                        ShellRect::new(modal.right() - 10.0 * scale, thumb_y, 4.0 * scale, thumb_h),
                        2.0 * scale,
                        ShellColor::rgba(255, 255, 255, 72),
                    );
                }
            }
        }
        ImportModalPhase::NoFileFound { .. } => {
            canvas.draw_text(
                ShellRect::new(modal.x + pad_x, y + 12.0 * scale, modal.w - pad_x * 2.0, 48.0 * scale),
                "No local Logitech G HUB settings.db file was found. Choose a file manually using Browse.",
                13.0 * scale,
                500,
                false,
                to_shell_color(theme.colors.text_secondary),
                TextAlign::Left,
                true,
            );
        }
        ImportModalPhase::Complete { imported_count, .. } => {
            canvas.draw_text_no_ellipsis(
                ShellRect::new(
                    modal.x + pad_x,
                    y + 12.0 * scale,
                    modal.w - pad_x * 2.0,
                    30.0 * scale,
                ),
                format!("Imported {imported_count} profile(s) into LibreGHub."),
                14.0 * scale,
                700,
                false,
                to_shell_color(theme.colors.success),
                TextAlign::Left,
            );
        }
        ImportModalPhase::Error { message } => {
            canvas.draw_text(
                ShellRect::new(
                    modal.x + pad_x,
                    y + 12.0 * scale,
                    modal.w - pad_x * 2.0,
                    56.0 * scale,
                ),
                message,
                13.0 * scale,
                600,
                false,
                to_shell_color(theme.colors.danger),
                TextAlign::Left,
                true,
            );
        }
    }

    let foot_y = modal.bottom() - footer_h;
    canvas.draw_hline(
        modal.x,
        foot_y,
        modal.w,
        to_shell_color(theme.colors.border),
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(modal.x + pad_x, foot_y, modal.w * 0.54, footer_h),
        "Auto-backup runs before any profile is saved",
        12.5 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let selected_count = modal_state.selected_count();
    let cta_label = match &modal_state.phase {
        ImportModalPhase::PreviewReady | ImportModalPhase::Importing => {
            format!("Import {selected_count} Profiles")
        }
        ImportModalPhase::Complete { .. } => "Open Devices".to_string(),
        ImportModalPhase::NoFileFound { .. } | ImportModalPhase::Error { .. } => {
            "Browse...".to_string()
        }
    };
    let cta_enabled = match &modal_state.phase {
        ImportModalPhase::PreviewReady => selected_count > 0 && !modal_state.is_read_only,
        ImportModalPhase::Importing => false,
        _ => true,
    };
    let cta_w =
        measure_pill_width(&cta_label, 13.0 * scale, 22.0 * scale, false).max(150.0 * scale);
    draw_primary_cta(
        canvas,
        ShellRect::new(
            modal.right() - pad_x - cta_w,
            foot_y + (footer_h - 40.0 * scale) * 0.5,
            cta_w,
            40.0 * scale,
        ),
        &cta_label,
        scale,
        theme,
        cta_enabled,
        false,
        None,
        Some(HitTarget::ExecuteImport),
        hits,
    );
}

fn scrim_background_texts(
    canvas: &mut Canvas,
    modal: ShellRect,
    scrim_rgb: ShellColor,
    keep_weight: f32,
) {
    let keep = keep_weight.clamp(0.0, 1.0);
    let mix = 1.0 - keep;
    let mut kept = Vec::with_capacity(canvas.texts.len());
    for mut cmd in canvas.texts.drain(..) {
        let overlaps = cmd.rect.x < modal.right()
            && cmd.rect.right() > modal.x
            && cmd.rect.y < modal.bottom()
            && cmd.rect.bottom() > modal.y;
        if overlaps {
            continue;
        }
        cmd.color = ShellColor::rgba(
            (f32::from(cmd.color.r) * keep + f32::from(scrim_rgb.r) * mix).round() as u8,
            (f32::from(cmd.color.g) * keep + f32::from(scrim_rgb.g) * mix).round() as u8,
            (f32::from(cmd.color.b) * keep + f32::from(scrim_rgb.b) * mix).round() as u8,
            cmd.color.a,
        );
        kept.push(cmd);
    }
    canvas.texts = kept;
}

#[allow(clippy::too_many_arguments)]
fn render_expanded_import_modal(
    canvas: &mut Canvas,
    width: f32,
    height: f32,
    scale: f32,
    ctrl: &WorkbenchController,
    modal_state: &ExpandedImportModalState,
    hits: &mut Vec<HitRegion>,
) {
    let theme = &ctrl.theme;
    let visible = modal_state.visible_items();
    let max_rows = visible.len().min(6);
    let modal_w = (IMPORT_MODAL_MAX_WIDTH * scale).min(width - 40.0 * scale);
    let wal_extra = if modal_state.wal_detected {
        44.0 * scale
    } else {
        0.0
    };
    let modal_h =
        (336.0 * scale + max_rows as f32 * 58.0 * scale + wal_extra).min(height - 56.0 * scale);
    let modal = ShellRect::new(
        (width - modal_w) * 0.5,
        (height - modal_h) * 0.5,
        modal_w,
        modal_h,
    );
    let radius = f32::from(theme.radius.lg) * scale;

    scrim_background_texts(canvas, modal, ShellColor::rgb(5, 8, 15), 0.25);

    let full = ShellRect::new(0.0, 0.0, width, height);
    canvas.fill_rect(full, ShellColor::rgba(5, 8, 15, 196));
    hits.push(HitRegion::new(full, HitTarget::CloseImportModal, true));

    canvas.fill_rounded_rect(modal, radius, ShellColor::rgb(21, 27, 39));
    canvas.stroke_rounded_rect(
        modal,
        radius,
        (1.2 * scale).max(1.0),
        to_shell_color(theme.colors.accent_border),
    );
    hits.push(HitRegion::new(modal, HitTarget::NoOp, false));

    let pad_x = 24.0 * scale;
    let close_w = measure_pill_width("Close", 12.0 * scale, 15.0 * scale, false).max(68.0 * scale);
    let close_btn = ShellRect::new(
        modal.right() - pad_x - close_w,
        modal.y + 18.0 * scale,
        close_w,
        32.0 * scale,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            modal.x + pad_x,
            modal.y + 18.0 * scale,
            close_btn.x - modal.x - pad_x - 12.0 * scale,
            24.0 * scale,
        ),
        "Import from Logitech G HUB",
        19.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            modal.x + pad_x,
            modal.y + 44.0 * scale,
            close_btn.x - modal.x - pad_x - 12.0 * scale,
            18.0 * scale,
        ),
        "Read-only local copy · Your G HUB settings.db stays completely untouched",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_secondary_pill(
        canvas,
        close_btn,
        "Close",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::CloseImportModal),
        hits,
    );

    let mut y = modal.y + 76.0 * scale;
    let inner_w = modal.w - pad_x * 2.0;

    let src_h = 56.0 * scale;
    let src_bar = ShellRect::new(modal.x + pad_x, y, inner_w, src_h);
    canvas.fill_rounded_rect(
        src_bar,
        12.0 * scale,
        to_shell_color(theme.colors.input_well),
    );
    canvas.stroke_rounded_rect(
        src_bar,
        12.0 * scale,
        1.0 * scale,
        to_shell_color(theme.colors.border),
    );
    let browse_w =
        measure_pill_width("Browse...", 12.0 * scale, 14.0 * scale, false).max(88.0 * scale);
    let browse_btn = ShellRect::new(
        src_bar.right() - 12.0 * scale - browse_w,
        src_bar.y + (src_h - 30.0 * scale) * 0.5,
        browse_w,
        30.0 * scale,
    );
    let ro_w = measure_pill_width("Read-only", 12.0 * scale, 11.0 * scale, false) + 12.0 * scale;
    let ro_pill = ShellRect::new(
        browse_btn.x - 10.0 * scale - ro_w,
        src_bar.y + (src_h - 24.0 * scale) * 0.5,
        ro_w,
        24.0 * scale,
    );
    let path_w = (ro_pill.x - src_bar.x - 24.0 * scale).max(120.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            src_bar.x + 14.0 * scale,
            src_bar.y + 9.0 * scale,
            path_w,
            16.0 * scale,
        ),
        "LOCAL G HUB DATABASE",
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    canvas.draw_text(
        ShellRect::new(
            src_bar.x + 14.0 * scale,
            src_bar.y + 27.0 * scale,
            path_w,
            20.0 * scale,
        ),
        &modal_state.source_label,
        12.0 * scale,
        700,
        true,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
        false,
    );
    draw_badge_pill(
        canvas,
        ro_pill,
        "Read-only",
        scale,
        12.0 * scale,
        false,
        to_shell_color(theme.colors.success_bg),
        to_shell_color(theme.colors.success_border),
        to_shell_color(theme.colors.success),
        Some(to_shell_color(theme.colors.success)),
    );
    draw_secondary_pill(
        canvas,
        browse_btn,
        "Browse...",
        scale,
        theme,
        false,
        true,
        Some(HitTarget::BrowseImportFile),
        hits,
    );
    y += src_h + 12.0 * scale;

    if modal_state.wal_detected {
        let wal = ShellRect::new(modal.x + pad_x, y, inner_w, 34.0 * scale);
        canvas.fill_rounded_rect(wal, 10.0 * scale, to_shell_color(theme.colors.warning_bg));
        canvas.stroke_rounded_rect(
            wal,
            10.0 * scale,
            1.0 * scale,
            to_shell_color(theme.colors.warning_border),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(wal.x + 14.0 * scale, wal.y, wal.w - 28.0 * scale, wal.h),
            "G HUB is currently running · Close G HUB first if recent edits are missing.",
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.warning_ink),
            TextAlign::Left,
        );
        y += 44.0 * scale;
    }

    let tile_gap = 8.0 * scale;
    let tile_w = (inner_w - tile_gap * 4.0) / 5.0;
    let tile_h = 56.0 * scale;
    let tiles = [
        (modal_state.profile_count, "Profiles"),
        (modal_state.macro_count, "Macros"),
        (modal_state.per_key_rgb_count, "Per-Key RGB"),
        (modal_state.headset_eq_count, "Headset EQ"),
        (modal_state.app_rule_count, "App Rules"),
    ];
    for (ti, (count, label)) in tiles.into_iter().enumerate() {
        let tr = ShellRect::new(
            modal.x + pad_x + ti as f32 * (tile_w + tile_gap),
            y,
            tile_w,
            tile_h,
        );
        canvas.fill_rounded_rect(tr, 10.0 * scale, to_shell_color(theme.colors.input_well));
        canvas.stroke_rounded_rect(
            tr,
            10.0 * scale,
            1.0 * scale,
            to_shell_color(theme.colors.border),
        );
        canvas.draw_mono_numeric_text(
            ShellRect::new(
                tr.x + 12.0 * scale,
                tr.y + 8.0 * scale,
                tr.w - 24.0 * scale,
                22.0 * scale,
            ),
            count.to_string(),
            18.0 * scale,
            800,
            to_shell_color(theme.colors.accent),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                tr.x + 12.0 * scale,
                tr.y + 32.0 * scale,
                tr.w - 24.0 * scale,
                16.0 * scale,
            ),
            label,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
    }
    y += tile_h + 12.0 * scale;

    let mut fx = modal.x + pad_x;
    for cat in ImportAssetCategory::ALL {
        let fw = measure_pill_width(cat.label(), 12.0 * scale, 13.0 * scale, false);
        draw_secondary_pill(
            canvas,
            ShellRect::new(fx, y, fw, 30.0 * scale),
            cat.label(),
            scale,
            theme,
            modal_state.active_category == cat,
            true,
            Some(HitTarget::SelectImportCategory(cat)),
            hits,
        );
        fx += fw + 8.0 * scale;
    }
    y += 40.0 * scale;

    let footer_h = 62.0 * scale;
    let body_bottom = modal.bottom() - footer_h;
    let row_h = 50.0 * scale;
    let row_gap = 8.0 * scale;
    let max_fit = (((body_bottom - y + row_gap) / (row_h + row_gap))
        .floor()
        .max(1.0) as usize)
        .min(6);
    let max_offset = visible.len().saturating_sub(max_fit);
    let start_idx = ctrl.import_scroll_offset.min(max_offset);

    for item in visible.iter().skip(start_idx).take(max_fit) {
        if y + row_h > body_bottom {
            break;
        }
        let card = ShellRect::new(modal.x + pad_x, y, inner_w, row_h);
        canvas.fill_rounded_rect(card, 11.0 * scale, ShellColor::rgb(26, 33, 48));
        canvas.stroke_rounded_rect(
            card,
            11.0 * scale,
            1.0 * scale,
            if item.selected {
                to_shell_color(theme.colors.accent_border)
            } else {
                to_shell_color(theme.colors.border_strong)
            },
        );
        let cb_s = 18.0 * scale;
        let cb = ShellRect::new(
            card.x + 12.0 * scale,
            card.y + (row_h - cb_s) * 0.5,
            cb_s,
            cb_s,
        );
        if item.selected {
            canvas.fill_rounded_rect(cb, 5.0 * scale, to_shell_color(theme.colors.accent));
            draw_icon_check(
                canvas,
                cb.x + cb_s * 0.5,
                cb.y + cb_s * 0.5,
                4.8 * scale,
                1.7 * scale,
                to_shell_color(theme.colors.accent_ink),
            );
        } else {
            canvas.fill_rounded_rect(cb, 5.0 * scale, ShellColor::rgba(255, 255, 255, 10));
            canvas.stroke_rounded_rect(
                cb,
                5.0 * scale,
                1.0 * scale,
                to_shell_color(theme.colors.border_strong),
            );
        }

        let device_display = ctrl
            .devices
            .iter()
            .find(|d| d.summary.id == item.device_label)
            .map_or(item.device_label.as_str(), |d| {
                d.summary
                    .name
                    .strip_prefix("Logitech ")
                    .unwrap_or(&d.summary.name)
            });
        let dev_pw = measure_pill_width(device_display, 12.0 * scale, 10.0 * scale, false)
            .min(180.0 * scale);
        let cat_lbl = item.category.label();
        let cat_pw = measure_pill_width(cat_lbl, 12.0 * scale, 10.0 * scale, false);
        let dev_rect = ShellRect::new(
            card.right() - 12.0 * scale - dev_pw,
            card.y + 13.0 * scale,
            dev_pw,
            24.0 * scale,
        );
        let cat_rect = ShellRect::new(
            dev_rect.x - 8.0 * scale - cat_pw,
            card.y + 13.0 * scale,
            cat_pw,
            24.0 * scale,
        );
        draw_badge_pill(
            canvas,
            dev_rect,
            device_display,
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.surface_muted),
            to_shell_color(theme.colors.border_strong),
            to_shell_color(theme.colors.text_secondary),
            None,
        );
        draw_badge_pill(
            canvas,
            cat_rect,
            cat_lbl,
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border).with_alpha(96),
            to_shell_color(theme.colors.accent),
            None,
        );

        let text_w = (cat_rect.x - cb.right() - 20.0 * scale).max(120.0 * scale);
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                cb.right() + 12.0 * scale,
                card.y + 7.0 * scale,
                text_w,
                18.0 * scale,
            ),
            &item.title,
            13.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                cb.right() + 12.0 * scale,
                card.y + 26.0 * scale,
                text_w,
                16.0 * scale,
            ),
            &item.summary,
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );

        hits.push(HitRegion::new(
            card,
            HitTarget::ToggleImportRow(item.index),
            !modal_state.is_read_only,
        ));
        y += row_h + row_gap;
    }

    let foot_y = modal.bottom() - footer_h;
    canvas.draw_hline(
        modal.x,
        foot_y,
        modal.w,
        to_shell_color(theme.colors.border),
    );
    let cta_lbl = modal_state.cta_label();
    let cta_w = measure_pill_width(&cta_lbl, 12.5 * scale, 18.0 * scale, false).max(176.0 * scale);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            modal.x + pad_x,
            foot_y,
            (modal.w - pad_x * 2.0 - cta_w - 16.0 * scale).max(120.0 * scale),
            footer_h,
        ),
        modal_state.footer_message(),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_primary_cta(
        canvas,
        ShellRect::new(
            modal.right() - pad_x - cta_w,
            foot_y + (footer_h - 36.0 * scale) * 0.5,
            cta_w,
            36.0 * scale,
        ),
        &cta_lbl,
        scale,
        theme,
        modal_state.can_import(),
        false,
        None,
        Some(HitTarget::ExecuteImport),
        hits,
    );
}
