//! Headless PNG screenshot generator producing all 7 Workbench verification previews.

use std::fs;
use std::path::{Path, PathBuf};

use domain::PollingRate;
use win32_shell::{HostMetrics, RenderedFrame};

use crate::workbench::canvas::Canvas;
use crate::workbench::controller::WorkbenchController;
use crate::workbench::layout::TRAY_POPOVER_WIDTH;
use crate::workbench::png::write_png_file;
use crate::workbench::renderer::{render_main_window, render_tray_popover};
use crate::workbench::vector_font::rasterize_text_commands;

/// Exact filenames produced by [`render_all_previews`].
pub const PREVIEW_FILES: [&str; 7] = [
    "mouse.png",
    "keyboard.png",
    "headset.png",
    "readonly.png",
    "import-modal.png",
    "tray-popover.png",
    "mouse-200dpi.png",
];

/// Renders all 7 Workbench PNG previews into `output_dir` and returns their paths.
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

    // 1. mouse.png (dirty state showcasing `Revert` + `Backup & Write Onboard` commit bar)
    let mut mouse = WorkbenchController::new_mock();
    mouse.draw_caption_buttons = true;
    if let Some(dev) = mouse.active_device_mut() {
        let _ = dev.panel.set_polling_rate(PollingRate::Hz2000);
    }
    let (frame, _) = render_main_window(&mouse, 1040, 680, base_metrics);
    written.push(flush_preview(output_dir, "mouse.png", frame)?);

    // 2. keyboard.png (G915 X LIGHTSPEED TKL with live LIGHTSYNC RGB + custom bind dots)
    let mut kb = WorkbenchController::new_mock();
    kb.draw_caption_buttons = true;
    kb.select_device("g915-x-lightspeed-tkl");
    let (frame, _) = render_main_window(&kb, 1040, 680, base_metrics);
    written.push(flush_preview(output_dir, "keyboard.png", frame)?);

    // 3. headset.png (G PRO X acoustic sidetone waves + V2 notice card)
    let mut hs = WorkbenchController::new_mock();
    hs.draw_caption_buttons = true;
    hs.select_device("g-pro-x-headset");
    let (frame, _) = render_main_window(&hs, 1040, 680, base_metrics);
    written.push(flush_preview(output_dir, "headset.png", frame)?);

    // 4. readonly.png (fail-closed amber read-only safety lock active)
    let mut ro = WorkbenchController::new_mock();
    ro.draw_caption_buttons = true;
    ro.lock_active_read_only("unrecognized feature 0x8100 schema version");
    let (frame, _) = render_main_window(&ro, 1040, 680, base_metrics);
    written.push(flush_preview(output_dir, "readonly.png", frame)?);

    // 5. import-modal.png (G HUB settings.db import modal with WAL warning & checklist)
    let mut imp = WorkbenchController::new_mock();
    imp.draw_caption_buttons = true;
    imp.open_import_modal();
    let (frame, _) = render_main_window(&imp, 1040, 680, base_metrics);
    written.push(flush_preview(output_dir, "import-modal.png", frame)?);

    // 6. tray-popover.png (`352 px` compact taskbar-anchored System Tray popover)
    let tray = WorkbenchController::new_mock();
    let pop_h = 330u32;
    let (frame, _) = render_tray_popover(&tray, TRAY_POPOVER_WIDTH as u32, pop_h, base_metrics);
    written.push(flush_preview(output_dir, "tray-popover.png", frame)?);

    // 7. mouse-200dpi.png (`200%` DPI scale stacked single-column layout)
    let mut hi_dpi = WorkbenchController::new_mock();
    hi_dpi.draw_caption_buttons = true;
    let hi_metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 2.0,
    };
    let (frame, _) = render_main_window(&hi_dpi, 1040, 1460, hi_metrics);
    written.push(flush_preview(output_dir, "mouse-200dpi.png", frame)?);

    Ok(written)
}

fn flush_preview(output_dir: &Path, name: &str, frame: RenderedFrame) -> Result<PathBuf, String> {
    let path = output_dir.join(name);
    let mut text_canvas = Canvas::from_framebuffer(frame.framebuffer);
    rasterize_text_commands(&mut text_canvas, &frame.texts);
    write_png_file(&path, &text_canvas.fb)?;
    Ok(path)
}
