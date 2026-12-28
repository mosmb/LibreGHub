//! Headless PNG screenshot generator producing all 15 locked UI v2 Nocturne previews.

use std::fs;
use std::path::{Path, PathBuf};

use domain::{
    HeadsetEqConfig, HeadsetEqInfo, HeadsetEqPreset, MacroStep, PerKeyPreset, PollingRate,
};
use hidpp::{DeviceSession, MockTransport};
use ui::{ActionCategory, Route, StudioTab};
use win32_shell::{HostMetrics, RenderedFrame};

use crate::workbench::canvas::Canvas;
use crate::workbench::controller::WorkbenchController;
use crate::workbench::layout::TRAY_POPOVER_WIDTH;
use crate::workbench::png::write_png_file;
use crate::workbench::renderer::{desired_tray_height, render_main_window, render_tray_popover};
use crate::workbench::vector_font::rasterize_text_commands;

/// Exact filenames produced by [`render_all_previews`].
pub const PREVIEW_FILES: [&str; 15] = [
    "01-home-1280x800.png",
    "02-home-1920x1080.png",
    "03-mouse-sensitivity-1280x800.png",
    "04-mouse-buttons-1280x800.png",
    "05-keyboard-lighting-1280x800.png",
    "06-keyboard-lighting-1920x1080.png",
    "07-headset-sound-1280x800.png",
    "08-headset-10band-1280x800.png",
    "09-automation-1280x800.png",
    "10-settings-1280x800.png",
    "11-quickfind-1280x800.png",
    "12-import-modal-1280x800.png",
    "13-tray-popover.png",
    "14-readonly-1280x800.png",
    "15-empty-1280x800.png",
];

/// Renders all 15 UI v2 Nocturne PNG previews into `output_dir` and returns their paths.
pub fn render_all_previews(output_dir: &Path) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(output_dir).map_err(|err| {
        format!(
            "failed to create preview dir {}: {err}",
            output_dir.display()
        )
    })?;

    let mut written = Vec::with_capacity(PREVIEW_FILES.len());
    let base_metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };

    let home = WorkbenchController::new_mock();
    let (frame, _) = render_main_window(&home, 1280, 800, base_metrics);
    written.push(flush_preview(output_dir, "01-home-1280x800.png", frame)?);
    let (frame, _) = render_main_window(&home, 1920, 1080, base_metrics);
    written.push(flush_preview(output_dir, "02-home-1920x1080.png", frame)?);

    let mut mouse = WorkbenchController::new_mock();
    mouse.navigate(Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: StudioTab::MouseSensitivity,
    });
    if let Some(dev) = mouse.active_device_mut() {
        let _ = dev.panel.set_polling_rate(PollingRate::Hz1000);
        let _ = dev.panel.set_active_dpi_stage(2);
    }
    let (frame, _) = render_main_window(&mouse, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "03-mouse-sensitivity-1280x800.png",
        frame,
    )?);

    let mut buttons = WorkbenchController::new_mock();
    buttons.navigate(Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: StudioTab::MouseButtons,
    });
    buttons.selected_action_category = ActionCategory::Shortcuts;
    if let Some(dev) = buttons.active_device_mut() {
        let _ = dev.panel.add_macro_step(MacroStep::KeyDown(0x10));
        let _ = dev.panel.add_macro_step(MacroStep::DelayMs(25));
        let _ = dev.panel.add_macro_step(MacroStep::KeyUp(0x10));
    }
    let (frame, _) = render_main_window(&buttons, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "04-mouse-buttons-1280x800.png",
        frame,
    )?);

    let mut kb = WorkbenchController::new_mock();
    kb.navigate(Route::DeviceStudio {
        device_id: "g915-x-lightspeed-tkl".to_string(),
        tab: StudioTab::KeyboardLighting,
    });
    if let Some(dev) = kb.active_device_mut() {
        let _ = dev.panel.set_per_key_preset(PerKeyPreset::FpsWasdZqsd);
    }
    let (frame, _) = render_main_window(&kb, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "05-keyboard-lighting-1280x800.png",
        frame,
    )?);
    let (frame, _) = render_main_window(&kb, 1920, 1080, base_metrics);
    written.push(flush_preview(
        output_dir,
        "06-keyboard-lighting-1920x1080.png",
        frame,
    )?);

    let mut hs = WorkbenchController::new_mock();
    hs.navigate(Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: StudioTab::HeadsetSound,
    });
    if let Some(dev) = hs.active_device_mut() {
        let _ = dev
            .panel
            .apply_headset_eq_preset(HeadsetEqPreset::FpsFootsteps);
    }
    let (frame, _) = render_main_window(&hs, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "07-headset-sound-1280x800.png",
        frame,
    )?);

    let mut hs10 = WorkbenchController::new_mock();
    let mut extra_mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    let _ = extra_mouse.discover();
    hs10.add_hydrated_mock_session(extra_mouse);
    let mut extra_kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    let _ = extra_kb.discover();
    hs10.add_hydrated_mock_session(extra_kb);
    hs10.navigate(Route::DeviceStudio {
        device_id: "g-pro-x-headset".to_string(),
        tab: StudioTab::HeadsetSound,
    });
    if let Ok(info) = HeadsetEqInfo::new(
        10,
        -12,
        12,
        vec![32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    ) {
        if let Ok(cfg) = HeadsetEqConfig::new(info, vec![-2, 1, 3, 6, 4, 2, 0, 3, 5, 2]) {
            if let Some(dev) = hs10.active_device_mut() {
                dev.panel.hydrate_headset_eq(cfg);
                dev.panel.headset_eq_preset = Some(HeadsetEqPreset::FpsFootsteps);
            }
        }
    }
    let (frame, _) = render_main_window(&hs10, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "08-headset-10band-1280x800.png",
        frame,
    )?);

    let mut auto = WorkbenchController::new_mock();
    auto.navigate(Route::Automation);
    let _ = auto.update_foreground_process(Some("cs2.exe"));
    let (frame, _) = render_main_window(&auto, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "09-automation-1280x800.png",
        frame,
    )?);

    let mut settings = WorkbenchController::new_mock();
    settings.navigate(Route::Settings);
    let (frame, _) = render_main_window(&settings, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "10-settings-1280x800.png",
        frame,
    )?);

    let mut qf = WorkbenchController::new_mock();
    qf.open_quick_find();
    let (frame, _) = render_main_window(&qf, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "11-quickfind-1280x800.png",
        frame,
    )?);

    let mut imp = WorkbenchController::new_mock();
    imp.open_import_modal();
    let (frame, _) = render_main_window(&imp, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "12-import-modal-1280x800.png",
        frame,
    )?);

    let tray = WorkbenchController::new_mock();
    let pop_h = desired_tray_height(&tray);
    let (frame, _) = render_tray_popover(&tray, TRAY_POPOVER_WIDTH as u32, pop_h, base_metrics);
    written.push(flush_preview(output_dir, "13-tray-popover.png", frame)?);

    let mut ro = WorkbenchController::new_mock();
    ro.navigate(Route::DeviceStudio {
        device_id: "g-pro-x-lightspeed".to_string(),
        tab: StudioTab::MouseSensitivity,
    });
    ro.lock_active_read_only("unrecognized feature 0x8100 schema version");
    let (frame, _) = render_main_window(&ro, 1280, 800, base_metrics);
    written.push(flush_preview(
        output_dir,
        "14-readonly-1280x800.png",
        frame,
    )?);

    let mut empty = WorkbenchController::new_mock();
    empty.devices.clear();
    empty.selected_device_id = None;
    let (frame, _) = render_main_window(&empty, 1280, 800, base_metrics);
    written.push(flush_preview(output_dir, "15-empty-1280x800.png", frame)?);

    Ok(written)
}

fn flush_preview(output_dir: &Path, name: &str, frame: RenderedFrame) -> Result<PathBuf, String> {
    let path = output_dir.join(name);
    let mut text_canvas = Canvas::from_framebuffer(frame.framebuffer);
    rasterize_text_commands(&mut text_canvas, &frame.texts);
    write_png_file(&path, &text_canvas.fb)?;
    Ok(path)
}
