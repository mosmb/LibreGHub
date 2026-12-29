//! Collapsible Headset Studio `Mic & Voice DSP` card and Open Audio Bridge footer.

use core_designsystem::DesignTheme;
use ui::{AudioBridgeTarget, MicDspPreset};
use win32_shell::{ShellRect, TextAlign};

use crate::workbench::canvas::{to_shell_color, Canvas};
use crate::workbench::controller::ManagedDevice;
use crate::workbench::layout::{HitRegion, HitTarget};
use crate::workbench::widgets::{
    draw_badge_pill, draw_primary_cta, draw_secondary_pill, draw_settings_card, draw_slider,
    measure_pill_width, measure_ui_text,
};

/// Renders the collapsible `Mic & Voice DSP` card below the hardware EQ card. Returns bottom Y.
#[allow(clippy::too_many_arguments)]
pub fn render_mic_dsp_card(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    scale: f32,
    theme: &DesignTheme,
    dev: &ManagedDevice,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let dsp = &dev.parity.mic_dsp;
    let pad_x = 22.0 * scale;
    let inner_w = (w - pad_x * 2.0).max(160.0 * scale);
    let header_h = 44.0 * scale;

    let card_h = if dsp.expanded {
        header_h + 32.0 * scale + 5.0 * 24.0 * scale + 60.0 * scale
    } else {
        header_h
    };
    let card = ShellRect::new(x, y, w, card_h);
    draw_settings_card(canvas, card, scale, theme);

    let toggle_lbl = if dsp.expanded { "Hide" } else { "Show" };
    let tw = measure_pill_width(toggle_lbl, 12.0 * scale, 16.0 * scale, false).max(74.0 * scale);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - tw,
            card.y + (header_h - 32.0 * scale) * 0.5,
            tw,
            32.0 * scale,
        ),
        toggle_lbl,
        scale,
        theme,
        dsp.expanded,
        true,
        Some(HitTarget::ToggleMicDspCard),
        hits,
    );
    if let Some(active_preset) = dsp.selected_preset {
        let p_lbl = active_preset.label();
        let pw = measure_pill_width(p_lbl, 12.0 * scale, 12.0 * scale, false);
        draw_badge_pill(
            canvas,
            ShellRect::new(
                card.right() - pad_x - tw - 10.0 * scale - pw,
                card.y + (header_h - 26.0 * scale) * 0.5,
                pw,
                26.0 * scale,
            ),
            p_lbl,
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
            None,
        );
    }

    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            card.y + 8.0 * scale,
            inner_w - tw - 130.0 * scale,
            18.0 * scale,
        ),
        "Mic & Voice DSP",
        14.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let sub = if dsp.expanded {
        "Studio voice filters exported via open OS audio bridge".to_string()
    } else {
        dsp.collapsed_summary()
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            card.x + pad_x,
            card.y + 26.0 * scale,
            inner_w - tw - 20.0 * scale,
            16.0 * scale,
        ),
        sub,
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    if !dsp.expanded {
        return card.bottom();
    }

    let mut cy = card.y + header_h;
    canvas.draw_hline(
        card.x + pad_x,
        cy,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    cy += 6.0 * scale;

    let pk = "PRESET";
    let pkw = measure_ui_text(pk, 12.0 * scale, false) + 10.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(card.x + pad_x, cy, pkw, 28.0 * scale),
        pk,
        12.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_tertiary),
        TextAlign::Left,
    );
    let mut px = card.x + pad_x + pkw + 6.0 * scale;
    for preset in MicDspPreset::ALL {
        let pw = measure_pill_width(preset.label(), 12.0 * scale, 12.0 * scale, false);
        let active = dsp.selected_preset == Some(preset);
        let pr = ShellRect::new(px, cy, pw, 28.0 * scale);
        if active {
            draw_badge_pill(
                canvas,
                pr,
                preset.label(),
                scale,
                12.0 * scale,
                false,
                to_shell_color(theme.colors.success_bg),
                to_shell_color(theme.colors.success_border),
                to_shell_color(theme.colors.success),
                None,
            );
            hits.push(HitRegion::new(
                pr,
                HitTarget::SelectMicDspPreset(preset),
                true,
            ));
        } else {
            draw_secondary_pill(
                canvas,
                pr,
                preset.label(),
                scale,
                theme,
                false,
                true,
                Some(HitTarget::SelectMicDspPreset(preset)),
                hits,
            );
        }
        px += pw + 8.0 * scale;
    }
    cy += 30.0 * scale;

    let label_col_w = 148.0 * scale;
    let val_col_w = 72.0 * scale;
    let sl_x = card.x + pad_x + label_col_w;
    let sl_w = (inner_w - label_col_w - val_col_w - 16.0 * scale).max(100.0 * scale);

    let rows: [(&str, String, f32, u8); 5] = [
        (
            "Mic Gain",
            dsp.mic_gain_label(),
            (f32::from(dsp.preset.mic_gain_db) + 12.0) / 24.0,
            0,
        ),
        (
            "High-Pass Filter",
            dsp.high_pass_label(),
            f32::from(dsp.preset.high_pass_hz) / 250.0,
            1,
        ),
        (
            "Noise Gate",
            dsp.noise_gate_label(),
            (f32::from(dsp.preset.noise_gate_db) + 80.0) / 80.0,
            2,
        ),
        (
            "Compressor Ratio",
            dsp.compressor_label(),
            (f32::from(dsp.preset.compressor_ratio) - 1.0) / 9.0,
            3,
        ),
        (
            "De-Esser",
            dsp.de_esser_label(),
            f32::from(dsp.preset.de_esser_level) / 100.0,
            4,
        ),
    ];

    for (label, value, ratio, kind) in rows {
        canvas.draw_text_no_ellipsis(
            ShellRect::new(card.x + pad_x, cy, label_col_w - 8.0 * scale, 26.0 * scale),
            label,
            12.5 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        draw_slider(
            canvas,
            ShellRect::new(sl_x, cy + 1.0 * scale, sl_w, 24.0 * scale),
            ratio,
            scale,
            theme,
            true,
            None,
            |track| match kind {
                0 => HitTarget::MicDspGainSlider { track },
                1 => HitTarget::MicDspHighPassSlider { track },
                2 => HitTarget::MicDspNoiseGateSlider { track },
                3 => HitTarget::MicDspCompressorSlider { track },
                _ => HitTarget::MicDspDeEsserSlider { track },
            },
            hits,
        );
        canvas.draw_mono_numeric_text(
            ShellRect::new(
                card.right() - pad_x - val_col_w,
                cy,
                val_col_w,
                26.0 * scale,
            ),
            value,
            12.5 * scale,
            700,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Right,
        );
        cy += 24.0 * scale;
    }

    cy += 3.0 * scale;
    canvas.draw_hline(
        card.x + pad_x,
        cy,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    cy += 6.0 * scale;

    canvas.draw_text_no_ellipsis(
        ShellRect::new(card.x + pad_x, cy, inner_w * 0.55, 20.0 * scale),
        "Open Audio Bridge",
        13.5 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let bridge_status = dsp.export_status_label();
    let bsw = measure_pill_width(&bridge_status, 12.0 * scale, 12.0 * scale, false) + 12.0 * scale;
    let exported = dsp.exported_filename.is_some();
    let (sbg, sborder, sink) = if exported {
        (
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
        )
    } else {
        (
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border),
            to_shell_color(theme.colors.accent),
        )
    };
    draw_badge_pill(
        canvas,
        ShellRect::new(
            card.right() - pad_x - bsw,
            cy - 2.0 * scale,
            bsw,
            24.0 * scale,
        ),
        &bridge_status,
        scale,
        12.0 * scale,
        false,
        sbg,
        sborder,
        sink,
        Some(sink),
    );
    cy += 24.0 * scale;

    let mut bx = card.x + pad_x;
    for target in AudioBridgeTarget::ALL {
        let short_lbl = match target {
            AudioBridgeTarget::EqualizerApo => "Equalizer APO",
            AudioBridgeTarget::PipeWire => "PipeWire",
            AudioBridgeTarget::CoreAudio => "CoreAudio",
        };
        let bw = measure_pill_width(short_lbl, 12.0 * scale, 11.0 * scale, false);
        draw_secondary_pill(
            canvas,
            ShellRect::new(bx, cy + 2.0 * scale, bw, 32.0 * scale),
            short_lbl,
            scale,
            theme,
            dsp.bridge_target == target,
            true,
            Some(HitTarget::SelectAudioBridgeTarget(target)),
            hits,
        );
        bx += bw + 8.0 * scale;
    }

    let cta_lbl = dsp.bridge_target.export_cta_label();
    let cta_w = measure_pill_width(cta_lbl, 12.5 * scale, 16.0 * scale, false).max(166.0 * scale);
    draw_primary_cta(
        canvas,
        ShellRect::new(
            card.right() - pad_x - cta_w,
            cy + 2.0 * scale,
            cta_w,
            32.0 * scale,
        ),
        cta_lbl,
        scale,
        theme,
        true,
        false,
        None,
        Some(HitTarget::ExportAudioBridgeConfig),
        hits,
    );

    card.bottom()
}
