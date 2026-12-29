//! Nocturne v1.0 Keyboard Studio renderers (9-Effect LIGHTSYNC, Layouts, M-Banks, Game Mode Picker).

use core_designsystem::{ColorPalette, DesignTheme};
use domain::{KeyboardLayout, WaveDirection};
use ui::{
    key_legend_for_layout, wave_direction_label, ActionCategory, ExtendedLightingEffectChoice,
    InactivityDimTimeout, KeyboardInteractionMode, KeyboardMBank, LightingZoneTarget,
};
use win32_shell::{ShellColor, ShellRect, TextAlign};

use crate::workbench::canvas::{rgb_to_shell, to_shell_color, Canvas};
use crate::workbench::controller::{format_button_action, ManagedDevice, WorkbenchController};
use crate::workbench::layout::{
    tkl_control_to_hid_usage, ButtonActionPreset, HitRegion, HitTarget, TKL_KEYS,
};
use crate::workbench::schematics::draw_tkl_studio_schematic_layout;
use crate::workbench::widgets::{
    draw_badge_pill, draw_filter_pill, draw_primary_cta, draw_secondary_pill, draw_segmented,
    draw_settings_card, draw_slider, draw_toggle, measure_pill_width, measure_segmented_width,
    measure_ui_text,
};

/// Renders Keyboard Studio `Lighting` tab matching Nocturne v1.0 SPEC §2.4.
#[allow(clippy::too_many_arguments)]
pub fn render_keyboard_lighting_v1(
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
    let host_mode = dev.parity.profile_bar.operating_mode == ui::OperatingMode::Host;
    let enabled = host_mode || !dev.panel.is_read_only;
    let pad_x = 20.0 * scale;
    let kb = &dev.parity.keyboard;

    let preview_h = 262.0 * scale;
    let preview_card = ShellRect::new(x, y, w, preview_h);
    draw_settings_card(canvas, preview_card, scale, theme);

    let paint_active = dev.panel.per_key_paint_mode;
    let paint_w = measure_pill_width("Paint Keys", 12.0 * scale, 14.0 * scale, false);
    if paint_active {
        draw_primary_cta(
            canvas,
            ShellRect::new(
                preview_card.right() - pad_x - paint_w,
                preview_card.y + 14.0 * scale,
                paint_w,
                30.0 * scale,
            ),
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
            ShellRect::new(
                preview_card.right() - pad_x - paint_w,
                preview_card.y + 14.0 * scale,
                paint_w,
                30.0 * scale,
            ),
            "Paint Keys",
            scale,
            theme,
            false,
            enabled,
            Some(HitTarget::TogglePerKeyPaintMode),
            hits,
        );
    }

    let layout_w = draw_layout_toggle(
        canvas,
        preview_card.right() - pad_x - paint_w - 10.0 * scale,
        preview_card.y + 14.0 * scale,
        30.0 * scale,
        scale,
        theme,
        kb.layout,
        hits,
    );

    let title = if paint_active {
        "Paint Keys · Click any key"
    } else {
        "Live LIGHTSYNC Preview"
    };
    let title_w = measure_ui_text(title, 13.5 * scale, false) + 10.0 * scale;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 17.0 * scale,
            title_w,
            24.0 * scale,
        ),
        title,
        13.5 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    let badge_lbl = kb.preview_badge_label();
    let badge_w = measure_pill_width(&badge_lbl, 12.0 * scale, 11.0 * scale, false).min(
        (preview_card.w - pad_x * 2.0 - title_w - paint_w - layout_w - 30.0 * scale)
            .max(64.0 * scale),
    );
    let (bbg, bbrd, bink) = if kb.effect.is_ram_only() {
        (
            to_shell_color(theme.colors.success_bg),
            to_shell_color(theme.colors.success_border),
            to_shell_color(theme.colors.success),
        )
    } else {
        (
            to_shell_color(theme.colors.accent_bg),
            to_shell_color(theme.colors.accent_border).with_alpha(96),
            to_shell_color(theme.colors.accent),
        )
    };
    draw_badge_pill(
        canvas,
        ShellRect::new(
            preview_card.x + pad_x + title_w + 4.0 * scale,
            preview_card.y + 17.0 * scale,
            badge_w,
            24.0 * scale,
        ),
        &badge_lbl,
        scale,
        12.0 * scale,
        false,
        bbg,
        bbrd,
        bink,
        None,
    );

    draw_tkl_studio_schematic_layout(
        canvas,
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 52.0 * scale,
            preview_card.w - pad_x * 2.0,
            preview_h - 64.0 * scale,
        ),
        scale,
        theme,
        kb.layout,
        &dev.panel.lighting,
        dev.panel.per_key_preset,
        &dev.panel.per_key_painted,
        dev.panel.per_key_paint_mode,
        None,
        &dev.panel.button_mappings,
        ctrl.selected_key_index,
        ctrl.animation_phase,
        reduced_motion,
        enabled,
        hits,
    );

    let r1_h = 84.0 * scale;
    let r2_stack = w - pad_x * 2.0 < 780.0 * scale;
    let r2_h = if r2_stack { 92.0 * scale } else { 52.0 * scale };
    let r3_h = 50.0 * scale;
    let r4_h = 50.0 * scale;
    let r5_h = if dev.panel.supports_per_key_rgb {
        if w - pad_x * 2.0 < 760.0 * scale {
            84.0 * scale
        } else {
            48.0 * scale
        }
    } else {
        0.0
    };
    let r6_h = if dev.panel.supports_per_key_rgb {
        48.0 * scale
    } else {
        0.0
    };
    let settings_card = ShellRect::new(
        x,
        preview_card.bottom() + 10.0 * scale,
        w,
        r1_h + r2_h + r3_h + r4_h + r5_h + r6_h,
    );
    draw_settings_card(canvas, settings_card, scale, theme);
    let inner_w = w - pad_x * 2.0;

    let r1 = settings_card.y;
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r1 + 8.0 * scale,
            inner_w * 0.55,
            20.0 * scale,
        ),
        "LIGHTSYNC Effect",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r1 + 27.0 * scale,
            inner_w * 0.60,
            16.0 * scale,
        ),
        kb.effect_subtitle(),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    if kb.effect == ExtendedLightingEffectChoice::Wave {
        let dirs = [
            WaveDirection::LeftToRight,
            WaveDirection::RightToLeft,
            WaveDirection::RadialOut,
        ];
        let d_labels: Vec<&str> = dirs.iter().map(|d| wave_direction_label(*d)).collect();
        let dw = measure_segmented_width(&d_labels, scale, 11.0 * scale, 12.0 * scale);
        let d_opts: Vec<(&str, bool, HitTarget)> = dirs
            .into_iter()
            .map(|d| {
                (
                    wave_direction_label(d),
                    kb.wave_direction == d,
                    HitTarget::SelectWaveDirection(d),
                )
            })
            .collect();
        draw_segmented(
            canvas,
            settings_card.right() - pad_x - dw,
            r1 + 14.0 * scale,
            32.0 * scale,
            scale,
            theme,
            &d_opts,
            11.0 * scale,
            12.0 * scale,
            enabled,
            hits,
        );
    } else if kb.effect == ExtendedLightingEffectChoice::Starlight {
        let slbl = kb.star_color_label();
        let sw = measure_ui_text(&slbl, 12.0 * scale, false) + 14.0 * scale;
        let start_x = settings_card.right() - pad_x - 5.0 * 24.0 * scale;
        canvas.draw_text_no_ellipsis(
            ShellRect::new(start_x - sw, r1 + 18.0 * scale, sw, 22.0 * scale),
            slbl,
            12.0 * scale,
            600,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Right,
        );
        for (idx, token) in ColorPalette::LIGHTSYNC_SWATCHES.iter().take(5).enumerate() {
            let sr = ShellRect::new(
                start_x + idx as f32 * 24.0 * scale,
                r1 + 18.0 * scale,
                20.0 * scale,
                20.0 * scale,
            );
            canvas.fill_rounded_rect(sr, 6.0 * scale, rgb_to_shell(token.r, token.g, token.b));
            hits.push(HitRegion::new(
                sr,
                HitTarget::SelectStarlightSwatch(idx),
                enabled,
            ));
        }
    }

    let mut ex = settings_card.x + pad_x;
    let mut ey = r1 + 48.0 * scale;
    for effect in ExtendedLightingEffectChoice::ALL {
        let ew = measure_pill_width(effect.label(), 12.0 * scale, 11.0 * scale, false);
        if ex + ew > settings_card.right() - pad_x && ex > settings_card.x + pad_x {
            ex = settings_card.x + pad_x;
            ey += 34.0 * scale;
        }
        draw_secondary_pill(
            canvas,
            ShellRect::new(ex, ey, ew, 30.0 * scale),
            effect.label(),
            scale,
            theme,
            kb.effect == effect,
            enabled,
            Some(HitTarget::SelectExtendedLightingEffect(effect)),
            hits,
        );
        ex += ew + 6.0 * scale;
    }

    let r2 = r1 + r1_h;
    canvas.draw_hline(
        settings_card.x + pad_x,
        r2,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let r2_text_w = if r2_stack {
        inner_w
    } else {
        let pct_w_pre = 50.0 * scale;
        let sl_w_pre = 180.0 * scale;
        let sw_total_pre = 7.0 * 28.0 * scale + 6.0 * 8.0 * scale;
        (inner_w - pct_w_pre - 12.0 * scale - sl_w_pre - 22.0 * scale - sw_total_pre - 14.0 * scale)
            .max(120.0 * scale)
    };
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r2 + 8.0 * scale,
            r2_text_w,
            18.0 * scale,
        ),
        "Color & Brightness",
        14.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r2 + 27.0 * scale,
            r2_text_w,
            16.0 * scale,
        ),
        kb.color_label(),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    let pct_w = 50.0 * scale;
    let sl_w = 180.0 * scale;
    let sw_size = 28.0 * scale;
    let sw_gap = 8.0 * scale;
    let (mut swx, sw_y, sl_x, sl_y) = if r2_stack {
        (
            settings_card.x + pad_x,
            r2 + 52.0 * scale,
            settings_card.right() - pad_x - pct_w - 12.0 * scale - sl_w,
            r2 + 54.0 * scale,
        )
    } else {
        let sx0 = settings_card.right() - pad_x - pct_w - 12.0 * scale - sl_w;
        (
            sx0 - 22.0 * scale - (7.0 * sw_size + 6.0 * sw_gap),
            r2 + (r2_h - sw_size) * 0.5,
            sx0,
            r2 + (r2_h - 24.0 * scale) * 0.5,
        )
    };
    for (idx, token) in ColorPalette::LIGHTSYNC_SWATCHES.iter().enumerate() {
        let sr = ShellRect::new(swx, sw_y, sw_size, sw_size);
        let is_sel = token.r == kb.color.r && token.g == kb.color.g && token.b == kb.color.b;
        canvas.fill_rounded_rect(sr, 9.0 * scale, rgb_to_shell(token.r, token.g, token.b));
        canvas.stroke_rounded_rect(
            sr,
            9.0 * scale,
            if is_sel { 2.0 * scale } else { 1.0 * scale },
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
    draw_slider(
        canvas,
        ShellRect::new(sl_x, sl_y, sl_w, 24.0 * scale),
        f32::from(kb.brightness) / 100.0,
        scale,
        theme,
        enabled && kb.effect != ExtendedLightingEffectChoice::Off,
        None,
        |track| HitTarget::BrightnessSlider { track },
        hits,
    );
    canvas.draw_mono_numeric_text(
        ShellRect::new(
            settings_card.right() - pad_x - pct_w,
            sl_y,
            pct_w,
            24.0 * scale,
        ),
        format!("{}%", kb.brightness),
        14.0 * scale,
        800,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Right,
    );

    let r3 = r2 + r2_h;
    canvas.draw_hline(
        settings_card.x + pad_x,
        r3,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let z_labels: Vec<&str> = LightingZoneTarget::ALL.iter().map(|z| z.label()).collect();
    let zw = measure_segmented_width(&z_labels, scale, 11.0 * scale, 12.0 * scale);
    let z_opts: Vec<(&str, bool, HitTarget)> = LightingZoneTarget::ALL
        .into_iter()
        .map(|z| (z.label(), kb.zone == z, HitTarget::SelectLightingZone(z)))
        .collect();
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r3 + 7.0 * scale,
            inner_w - zw - 16.0 * scale,
            18.0 * scale,
        ),
        "Per-Zone Target",
        14.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r3 + 26.0 * scale,
            inner_w - zw - 16.0 * scale,
            16.0 * scale,
        ),
        "Apply independent lighting to key groups or logo",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_segmented(
        canvas,
        settings_card.right() - pad_x - zw,
        r3 + (r3_h - 34.0 * scale) * 0.5,
        34.0 * scale,
        scale,
        theme,
        &z_opts,
        11.0 * scale,
        12.0 * scale,
        enabled,
        hits,
    );

    let r4 = r3 + r3_h;
    canvas.draw_hline(
        settings_card.x + pad_x,
        r4,
        inner_w,
        to_shell_color(theme.colors.border),
    );
    let dim_labels: Vec<&str> = InactivityDimTimeout::ALL
        .iter()
        .map(|t| t.label())
        .collect();
    let dim_w = measure_segmented_width(&dim_labels, scale, 12.0 * scale, 12.0 * scale);
    let dim_opts: Vec<(&str, bool, HitTarget)> = InactivityDimTimeout::ALL
        .into_iter()
        .map(|t| {
            (
                t.label(),
                kb.inactivity_dim == t,
                HitTarget::SelectInactivityDim(t),
            )
        })
        .collect();
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r4 + 7.0 * scale,
            inner_w - dim_w - 16.0 * scale,
            18.0 * scale,
        ),
        "Inactivity Dim Timer",
        14.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            settings_card.x + pad_x,
            r4 + 26.0 * scale,
            inner_w - dim_w - 16.0 * scale,
            16.0 * scale,
        ),
        "Lower LED brightness automatically to extend wireless battery",
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );
    draw_segmented(
        canvas,
        settings_card.right() - pad_x - dim_w,
        r4 + (r4_h - 34.0 * scale) * 0.5,
        34.0 * scale,
        scale,
        theme,
        &dim_opts,
        12.0 * scale,
        12.0 * scale,
        enabled,
        hits,
    );

    if dev.panel.supports_per_key_rgb {
        let r5 = r4 + r4_h;
        canvas.draw_hline(
            settings_card.x + pad_x,
            r5,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r5 + 6.0 * scale,
                260.0 * scale,
                18.0 * scale,
            ),
            "Quick Key Zones",
            14.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r5 + 24.0 * scale,
                260.0 * scale,
                16.0 * scale,
            ),
            "Highlight gaming clusters in one click",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        let zones = [
            ("FPS (WASD / ZQSD)", domain::PerKeyPreset::FpsWasdZqsd),
            ("MOBA (QWER)", domain::PerKeyPreset::MobaQwer),
            ("Arrows & Modifiers", domain::PerKeyPreset::ArrowsModifiers),
            ("Clear", domain::PerKeyPreset::Off),
        ];
        let mut zx = settings_card.right() - pad_x;
        let zy = if w - pad_x * 2.0 < 760.0 * scale {
            r5 + 46.0 * scale
        } else {
            r5 + (r5_h - 30.0 * scale) * 0.5
        };
        for (lbl, preset) in zones.into_iter().rev() {
            let zw = measure_pill_width(lbl, 12.0 * scale, 12.0 * scale, false);
            zx -= zw;
            draw_secondary_pill(
                canvas,
                ShellRect::new(zx, zy, zw, 30.0 * scale),
                lbl,
                scale,
                theme,
                dev.panel.per_key_preset == preset && preset != domain::PerKeyPreset::Off,
                enabled,
                Some(HitTarget::SelectPerKeyPreset(preset)),
                hits,
            );
            zx -= 8.0 * scale;
        }

        let r6 = r5 + r5_h;
        canvas.draw_hline(
            settings_card.x + pad_x,
            r6,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r6 + 6.0 * scale,
                260.0 * scale,
                18.0 * scale,
            ),
            "Saved Themes",
            14.0 * scale,
            700,
            false,
            to_shell_color(theme.colors.text_primary),
            TextAlign::Left,
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                settings_card.x + pad_x,
                r6 + 24.0 * scale,
                260.0 * scale,
                16.0 * scale,
            ),
            "Switch between your custom color layouts",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        let save_w = measure_pill_width("+ Save Theme", 12.0 * scale, 13.0 * scale, false);
        let mut tx = settings_card.right() - pad_x - save_w;
        draw_secondary_pill(
            canvas,
            ShellRect::new(tx, r6 + (r6_h - 30.0 * scale) * 0.5, save_w, 30.0 * scale),
            "+ Save Theme",
            scale,
            theme,
            true,
            enabled,
            Some(HitTarget::SaveCustomPerKeyTheme),
            hits,
        );
        for custom in dev.panel.custom_themes.iter().rev().take(3) {
            let tw =
                measure_pill_width(custom.name(), 12.0 * scale, 12.0 * scale, false) + 8.0 * scale;
            tx -= tw + 8.0 * scale;
            let tr = ShellRect::new(tx, r6 + (r6_h - 30.0 * scale) * 0.5, tw, 30.0 * scale);
            draw_badge_pill(
                canvas,
                tr,
                custom.name(),
                scale,
                12.0 * scale,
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

    settings_card.bottom()
}

/// Renders Keyboard Studio `Keys & Game Mode` tab matching Nocturne v1.0 SPEC §2.4.
#[allow(clippy::too_many_arguments)]
pub fn render_keyboard_keys_v1(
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
    let host_mode = dev.parity.profile_bar.operating_mode == ui::OperatingMode::Host;
    let enabled = host_mode || !dev.panel.is_read_only;
    let pad_x = 20.0 * scale;
    let kb = &dev.parity.keyboard;

    let preview_h = 266.0 * scale;
    let preview_card = ShellRect::new(x, y, w, preview_h);
    draw_settings_card(canvas, preview_card, scale, theme);

    let mut lx = preview_card.x + pad_x;
    if kb.supports_m_keys {
        let m_opts: Vec<(&str, bool, HitTarget)> = KeyboardMBank::ALL
            .into_iter()
            .map(|b| (b.label(), kb.m_bank == b, HitTarget::SelectKeyboardMBank(b)))
            .collect();
        let mw = draw_segmented(
            canvas,
            lx,
            preview_card.y + 14.0 * scale,
            30.0 * scale,
            scale,
            theme,
            &m_opts,
            10.0 * scale,
            12.0 * scale,
            enabled,
            hits,
        );
        lx += mw + 10.0 * scale;
    }

    let remap_active = kb.interaction_mode == KeyboardInteractionMode::RemapKeys;
    let r_w = measure_pill_width("Remap Keys", 12.0 * scale, 12.0 * scale, false);
    let g_w = measure_pill_width("Custom Game Mode Picker", 12.0 * scale, 12.0 * scale, false);
    let r_rect = ShellRect::new(lx, preview_card.y + 14.0 * scale, r_w, 30.0 * scale);
    let g_rect = ShellRect::new(
        r_rect.right() + 6.0 * scale,
        preview_card.y + 14.0 * scale,
        g_w,
        30.0 * scale,
    );
    if remap_active {
        draw_badge_pill(
            canvas,
            r_rect,
            "Remap Keys",
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.accent),
            to_shell_color(theme.colors.accent),
            to_shell_color(theme.colors.accent_ink),
            None,
        );
        hits.push(HitRegion::new(
            r_rect,
            HitTarget::SelectKeyboardInteractionMode(KeyboardInteractionMode::RemapKeys),
            enabled,
        ));
        draw_secondary_pill(
            canvas,
            g_rect,
            "Custom Game Mode Picker",
            scale,
            theme,
            false,
            enabled,
            Some(HitTarget::SelectKeyboardInteractionMode(
                KeyboardInteractionMode::CustomGameModePicker,
            )),
            hits,
        );
    } else {
        draw_secondary_pill(
            canvas,
            r_rect,
            "Remap Keys",
            scale,
            theme,
            false,
            enabled,
            Some(HitTarget::SelectKeyboardInteractionMode(
                KeyboardInteractionMode::RemapKeys,
            )),
            hits,
        );
        draw_badge_pill(
            canvas,
            g_rect,
            "Custom Game Mode Picker",
            scale,
            12.0 * scale,
            false,
            to_shell_color(theme.colors.warning),
            to_shell_color(theme.colors.warning),
            to_shell_color(theme.colors.accent_ink),
            None,
        );
        hits.push(HitRegion::new(
            g_rect,
            HitTarget::SelectKeyboardInteractionMode(KeyboardInteractionMode::CustomGameModePicker),
            enabled,
        ));
    }

    draw_layout_toggle(
        canvas,
        preview_card.right() - pad_x,
        preview_card.y + 14.0 * scale,
        30.0 * scale,
        scale,
        theme,
        kb.layout,
        hits,
    );

    let key_idx = ctrl.selected_key_index.min(TKL_KEYS.len() - 1);
    let key_spec = &TKL_KEYS[key_idx];
    let display_key = tkl_control_to_hid_usage(key_spec.control_id)
        .map_or(key_spec.label, |u| key_legend_for_layout(kb.layout, u));
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 52.0 * scale,
            preview_card.w - pad_x * 2.0,
            18.0 * scale,
        ),
        kb.mode_cue_line(display_key),
        12.0 * scale,
        500,
        false,
        if remap_active {
            to_shell_color(theme.colors.text_secondary)
        } else {
            to_shell_color(theme.colors.warning)
        },
        TextAlign::Left,
    );

    draw_tkl_studio_schematic_layout(
        canvas,
        ShellRect::new(
            preview_card.x + pad_x,
            preview_card.y + 76.0 * scale,
            w - pad_x * 2.0,
            preview_h - 88.0 * scale,
        ),
        scale,
        theme,
        kb.layout,
        &dev.panel.lighting,
        dev.panel.per_key_preset,
        &dev.panel.per_key_painted,
        false,
        Some(&kb.game_mode),
        &dev.panel.button_mappings,
        key_idx,
        ctrl.animation_phase,
        reduced_motion,
        enabled,
        hits,
    );

    let chips = kb.game_mode_chips();
    let blocklist_h = 78.0 * scale;
    let block_card = ShellRect::new(x, preview_card.bottom() + 10.0 * scale, w, blocklist_h);
    draw_settings_card(canvas, block_card, scale, theme);
    let inner_w = w - pad_x * 2.0;

    let en_w =
        measure_pill_width("Enable All", 12.0 * scale, 14.0 * scale, false).max(94.0 * scale);
    draw_secondary_pill(
        canvas,
        ShellRect::new(
            block_card.right() - pad_x - en_w,
            block_card.y + 14.0 * scale,
            en_w,
            30.0 * scale,
        ),
        "Enable All",
        scale,
        theme,
        false,
        enabled && !chips.is_empty(),
        Some(HitTarget::EnableAllGameModeKeys),
        hits,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            block_card.x + pad_x,
            block_card.y + 14.0 * scale,
            inner_w - en_w - 16.0 * scale,
            20.0 * scale,
        ),
        "Custom Game Mode Blocklist",
        15.0 * scale,
        700,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            block_card.x + pad_x,
            block_card.y + 34.0 * scale,
            inner_w - en_w - 16.0 * scale,
            16.0 * scale,
        ),
        format!("{} keys blocked when Game Mode is enabled", chips.len()),
        12.0 * scale,
        500,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Left,
    );

    if chips.is_empty() {
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                block_card.x + pad_x,
                block_card.y + 62.0 * scale,
                inner_w,
                22.0 * scale,
            ),
            "No keys blocked · Switch to Custom Game Mode Picker above and click any key",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_tertiary),
            TextAlign::Left,
        );
    } else {
        let mut cx = block_card.x + pad_x;
        let cy = block_card.y + 46.0 * scale;
        for chip in chips {
            let lbl = format!("{} ×", chip.label);
            let cw = measure_pill_width(&lbl, 12.0 * scale, 11.0 * scale, true);
            let cr = ShellRect::new(cx, cy, cw, 26.0 * scale);
            draw_badge_pill(
                canvas,
                cr,
                &lbl,
                scale,
                12.0 * scale,
                true,
                to_shell_color(theme.colors.warning_bg),
                to_shell_color(theme.colors.warning_border),
                to_shell_color(theme.colors.warning),
                None,
            );
            hits.push(HitRegion::new(
                cr,
                HitTarget::ToggleGameModeKey(chip.usage),
                enabled,
            ));
            cx += cw + 8.0 * scale;
        }
    }

    let key_presets = ButtonActionPreset::key_presets_for(ctrl.selected_action_category);
    let inner_w_pre = w - pad_x * 2.0;
    let mut test_x = 0.0_f32;
    let mut preset_rows = 1usize;
    for p in key_presets {
        let pw = measure_pill_width(p.display_label(), 12.0 * scale, 12.0 * scale, false);
        if test_x > 0.0 && test_x + pw > inner_w_pre {
            preset_rows += 1;
            test_x = pw + 6.0 * scale;
        } else {
            test_x += pw + 6.0 * scale;
        }
    }
    let extra_preset_h = preset_rows.saturating_sub(1) as f32 * 34.0 * scale;
    let action_h = 114.0 * scale
        + extra_preset_h
        + if dev.panel.supports_fn_inversion {
            54.0 * scale
        } else {
            0.0
        };
    let action_card = ShellRect::new(x, block_card.bottom() + 10.0 * scale, w, action_h);
    draw_settings_card(canvas, action_card, scale, theme);

    let current_binding = dev
        .panel
        .button_mappings
        .iter()
        .find(|m| m.control_id == key_spec.control_id)
        .map(|m| &m.action);
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            action_card.x + pad_x,
            action_card.y + 15.0 * scale,
            inner_w * 0.55,
            22.0 * scale,
        ),
        format!("{display_key} Key Action ({})", kb.m_bank.label()),
        15.0 * scale,
        800,
        false,
        to_shell_color(theme.colors.text_primary),
        TextAlign::Left,
    );
    canvas.draw_text_no_ellipsis(
        ShellRect::new(
            action_card.x + pad_x + inner_w * 0.45,
            action_card.y + 17.0 * scale,
            inner_w * 0.55,
            20.0 * scale,
        ),
        format!("Current: {}", format_button_action(current_binding)),
        12.0 * scale,
        600,
        false,
        to_shell_color(theme.colors.text_secondary),
        TextAlign::Right,
    );

    let mut cx = action_card.x + pad_x;
    for cat in ActionCategory::ALL {
        let cw = measure_pill_width(cat.label(), 12.0 * scale, 12.0 * scale, false);
        draw_filter_pill(
            canvas,
            ShellRect::new(cx, action_card.y + 46.0 * scale, cw, 28.0 * scale),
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
    let mut py = action_card.y + 78.0 * scale;
    for preset in key_presets {
        let pw = measure_pill_width(preset.display_label(), 12.0 * scale, 12.0 * scale, false);
        if px + pw > action_card.right() - pad_x && px > action_card.x + pad_x {
            px = action_card.x + pad_x;
            py += 34.0 * scale;
        }
        let active = current_binding.is_some_and(|a| *a == preset.to_action());
        draw_secondary_pill(
            canvas,
            ShellRect::new(px, py, pw, 28.0 * scale),
            preset.display_label(),
            scale,
            theme,
            active,
            enabled,
            Some(HitTarget::SelectKeyActionPreset(*preset)),
            hits,
        );
        px += pw + 6.0 * scale;
    }

    if dev.panel.supports_fn_inversion {
        let fy = action_card.y + 114.0 * scale + extra_preset_h;
        canvas.draw_hline(
            action_card.x + pad_x,
            fy,
            inner_w,
            to_shell_color(theme.colors.border),
        );
        canvas.draw_text_no_ellipsis(
            ShellRect::new(
                action_card.x + pad_x,
                fy + 12.0 * scale,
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
                action_card.x + pad_x,
                fy + 34.0 * scale,
                inner_w - 80.0 * scale,
                18.0 * scale,
            ),
            "Use media shortcuts on F1-F12 without holding Fn",
            12.0 * scale,
            500,
            false,
            to_shell_color(theme.colors.text_secondary),
            TextAlign::Left,
        );
        let inverted = dev.panel.fn_inversion.is_some_and(|s| s.inverted);
        draw_toggle(
            canvas,
            action_card.right() - pad_x - 52.0 * scale,
            fy + 32.0 * scale,
            scale,
            theme,
            inverted,
            enabled,
            false,
            Some(HitTarget::ToggleFnInversion),
            hits,
        );
    }

    action_card.bottom()
}

#[allow(clippy::too_many_arguments)]
fn draw_layout_toggle(
    canvas: &mut Canvas,
    right_x: f32,
    y: f32,
    h: f32,
    scale: f32,
    theme: &DesignTheme,
    active: KeyboardLayout,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let layouts = [
        ("ANSI", KeyboardLayout::Ansi),
        ("ISO", KeyboardLayout::Iso),
        ("AZERTY", KeyboardLayout::Azerty),
        ("QWERTZ", KeyboardLayout::Qwertz),
    ];
    let labels: Vec<&str> = layouts.iter().map(|(l, _)| *l).collect();
    let total_w = measure_segmented_width(&labels, scale, 9.0 * scale, 12.0 * scale);
    let opts: Vec<(&str, bool, HitTarget)> = layouts
        .into_iter()
        .map(|(lbl, l)| (lbl, active == l, HitTarget::SelectKeyboardLayout(l)))
        .collect();
    draw_segmented(
        canvas,
        right_x - total_w,
        y,
        h,
        scale,
        theme,
        &opts,
        9.0 * scale,
        12.0 * scale,
        true,
        hits,
    )
}
