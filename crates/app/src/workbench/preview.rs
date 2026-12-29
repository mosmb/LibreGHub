//! Headless PNG screenshot generator producing all 15 locked UI v2 Nocturne previews.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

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

    let base_metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(PREVIEW_FILES.len())
        .max(1);
    let next_job = AtomicUsize::new(0);

    let per_worker: Vec<Vec<(usize, Result<PathBuf, String>)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..worker_count)
            .map(|_| {
                let next_job = &next_job;
                scope.spawn(move || {
                    let mut out = Vec::new();
                    loop {
                        let idx = next_job.fetch_add(1, Ordering::Relaxed);
                        if idx >= PREVIEW_FILES.len() {
                            break;
                        }
                        out.push((idx, render_preview_job(idx, output_dir, base_metrics)));
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });

    let mut ordered: Vec<Option<Result<PathBuf, String>>> =
        (0..PREVIEW_FILES.len()).map(|_| None).collect();
    for batch in per_worker {
        for (idx, res) in batch {
            ordered[idx] = Some(res);
        }
    }

    let mut written = Vec::with_capacity(PREVIEW_FILES.len());
    for (idx, slot) in ordered.into_iter().enumerate() {
        let res = slot.ok_or_else(|| {
            format!(
                "preview worker did not produce output for {}",
                PREVIEW_FILES[idx]
            )
        })?;
        written.push(res?);
    }
    Ok(written)
}

fn render_preview_job(
    idx: usize,
    output_dir: &Path,
    base_metrics: HostMetrics,
) -> Result<PathBuf, String> {
    let name = PREVIEW_FILES[idx];
    let frame = match idx {
        0 => {
            let home = WorkbenchController::new_mock();
            render_main_window(&home, 1280, 800, base_metrics).0
        }
        1 => {
            let home = WorkbenchController::new_mock();
            render_main_window(&home, 1920, 1080, base_metrics).0
        }
        2 => {
            let mut mouse = WorkbenchController::new_mock();
            mouse.navigate(Route::DeviceStudio {
                device_id: "g-pro-x-lightspeed".to_string(),
                tab: StudioTab::MouseSensitivity,
            });
            if let Some(dev) = mouse.active_device_mut() {
                let _ = dev.panel.set_polling_rate(PollingRate::Hz1000);
                let _ = dev.panel.set_active_dpi_stage(2);
            }
            render_main_window(&mouse, 1280, 800, base_metrics).0
        }
        3 => {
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
            render_main_window(&buttons, 1280, 800, base_metrics).0
        }
        4 => {
            let mut kb = WorkbenchController::new_mock();
            kb.navigate(Route::DeviceStudio {
                device_id: "g915-x-lightspeed-tkl".to_string(),
                tab: StudioTab::KeyboardLighting,
            });
            if let Some(dev) = kb.active_device_mut() {
                let _ = dev.panel.set_per_key_preset(PerKeyPreset::FpsWasdZqsd);
            }
            render_main_window(&kb, 1280, 800, base_metrics).0
        }
        5 => {
            let mut kb = WorkbenchController::new_mock();
            kb.navigate(Route::DeviceStudio {
                device_id: "g915-x-lightspeed-tkl".to_string(),
                tab: StudioTab::KeyboardLighting,
            });
            if let Some(dev) = kb.active_device_mut() {
                let _ = dev.panel.set_per_key_preset(PerKeyPreset::FpsWasdZqsd);
            }
            render_main_window(&kb, 1920, 1080, base_metrics).0
        }
        6 => {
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
            render_main_window(&hs, 1280, 800, base_metrics).0
        }
        7 => {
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
            render_main_window(&hs10, 1280, 800, base_metrics).0
        }
        8 => {
            let mut auto = WorkbenchController::new_mock();
            auto.navigate(Route::Automation);
            let _ = auto.update_foreground_process(Some("cs2.exe"));
            render_main_window(&auto, 1280, 800, base_metrics).0
        }
        9 => {
            let mut settings = WorkbenchController::new_mock();
            settings.navigate(Route::Settings);
            render_main_window(&settings, 1280, 800, base_metrics).0
        }
        10 => {
            let mut qf = WorkbenchController::new_mock();
            qf.open_quick_find();
            render_main_window(&qf, 1280, 800, base_metrics).0
        }
        11 => {
            let mut imp = WorkbenchController::new_mock();
            imp.open_import_modal();
            render_main_window(&imp, 1280, 800, base_metrics).0
        }
        12 => {
            let tray = WorkbenchController::new_mock();
            let pop_h = desired_tray_height(&tray);
            render_tray_popover(&tray, TRAY_POPOVER_WIDTH as u32, pop_h, base_metrics).0
        }
        13 => {
            let mut ro = WorkbenchController::new_mock();
            ro.navigate(Route::DeviceStudio {
                device_id: "g-pro-x-lightspeed".to_string(),
                tab: StudioTab::MouseSensitivity,
            });
            ro.lock_active_read_only("unrecognized feature 0x8100 schema version");
            render_main_window(&ro, 1280, 800, base_metrics).0
        }
        14 => {
            let mut empty = WorkbenchController::new_mock();
            empty.devices.clear();
            empty.selected_device_id = None;
            render_main_window(&empty, 1280, 800, base_metrics).0
        }
        _ => return Err(format!("unknown preview index {idx}")),
    };
    flush_preview(output_dir, name, frame)
}

fn flush_preview(output_dir: &Path, name: &str, frame: RenderedFrame) -> Result<PathBuf, String> {
    let path = output_dir.join(name);
    let mut text_canvas = Canvas::from_framebuffer(frame.framebuffer);
    rasterize_text_commands(&mut text_canvas, &frame.texts);
    write_png_file(&path, &text_canvas.fb)?;
    Ok(path)
}
