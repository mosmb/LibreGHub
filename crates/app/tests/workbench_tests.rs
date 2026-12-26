//! Integration tests for the Workbench layout, hit-testing, safety invariants, and PNG previews.

use std::fs;
use std::path::PathBuf;

use app::{render_all_previews, WorkbenchController, PREVIEW_FILES};
use domain::PollingRate;
use win32_shell::{HostMetrics, ShellCallbacks, ShellEvent, WindowKind};

#[test]
fn mock_controller_enforces_backup_before_write_and_revert() {
    let mut controller = WorkbenchController::new_mock();
    assert_eq!(controller.devices.len(), 3);
    assert_eq!(
        controller.selected_device_id.as_deref(),
        Some("g-pro-x-lightspeed")
    );

    // Mutate polling rate -> dirty state enables commit & revert.
    if let Some(dev) = controller.active_device_mut() {
        dev.panel
            .set_polling_rate(PollingRate::Hz2000)
            .expect("high-speed polling supported");
        assert!(dev.panel.is_dirty);
        assert!(dev.panel.commit_bar.can_write());
        assert!(dev.panel.commit_bar.can_revert());
    }

    // Revert restores clean state.
    if let Some(dev) = controller.active_device_mut() {
        dev.panel.revert();
        assert!(!dev.panel.is_dirty);
        assert_eq!(dev.panel.polling_rate, Some(PollingRate::Hz1000));
    }

    // Modify again and commit -> pre-write backup succeeds and updates commit bar label.
    if let Some(dev) = controller.active_device_mut() {
        dev.panel
            .set_polling_rate(PollingRate::Hz4000)
            .expect("4kHz supported");
    }
    controller.commit_active_onboard();
    let dev = controller.active_device().expect("active device");
    assert!(!dev.panel.is_dirty);
    assert!(dev
        .panel
        .last_backup_label
        .as_deref()
        .is_some_and(|s| s.starts_with("slot-0-ts-")));
}

#[test]
fn read_only_safety_lock_disables_all_write_controls() {
    let mut controller = WorkbenchController::new_mock();
    controller.lock_active_read_only("unrecognized feature 0x8100 schema version");
    assert!(controller.has_any_read_only());

    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 1.0,
    };
    let frame = controller.render_main(1040, 680, metrics);
    assert_eq!(frame.framebuffer.width, 1040);
    assert_eq!(frame.framebuffer.height, 680);

    // Every write action attempted while locked must fail closed.
    let dev = controller.active_device_mut().expect("active device");
    assert!(dev.panel.set_polling_rate(PollingRate::Hz2000).is_err());
    assert!(dev.panel.select_slot(1).is_err());
    assert!(!dev.panel.commit_bar.can_write());
    assert!(!dev.panel.commit_bar.can_revert());

    // Opening import modal preserves read-only lock and blocks import CTA.
    controller.open_import_modal();
    let modal = controller.import_modal.as_ref().expect("import modal open");
    assert!(modal.is_read_only);
    assert!(!modal.can_import());
}

#[test]
fn device_switching_and_tray_popover_render_cleanly() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(12.2),
        reduced_motion: false,
        dpi_scale: 1.0,
    };

    // Switch through all 3 devices and verify render output dimensions.
    for id in [
        "g-pro-x-lightspeed",
        "g915-x-lightspeed-tkl",
        "g-pro-x-headset",
    ] {
        controller.select_device(id);
        assert_eq!(controller.selected_device_id.as_deref(), Some(id));
        let frame = controller.render_main(1040, 680, metrics);
        assert_eq!(frame.framebuffer.width, 1040);
        assert_eq!(frame.framebuffer.height, 680);
        assert!(!frame.texts.is_empty());
    }

    // Popover renders cleanly at 352 px wide.
    let pop_h = controller.desired_popover_height();
    let pop_frame = controller.render_popover(352, pop_h, metrics);
    assert_eq!(pop_frame.framebuffer.width, 352);
    assert_eq!(pop_frame.framebuffer.height, pop_h);

    // Escape closes import modal cleanly.
    controller.open_import_modal();
    assert!(controller.import_modal.is_some());
    let _ = controller.handle_event(ShellEvent::KeyDown { vk: 0x1B });
    assert!(controller.import_modal.is_none());

    // Window close quits cleanly.
    let action = controller.handle_event(ShellEvent::WindowClose);
    assert_eq!(action, win32_shell::ShellAction::Quit);

    // Pointer event outside regions is harmless.
    let _ = controller.handle_event(ShellEvent::PointerDown {
        window: WindowKind::Main,
        x: -10.0,
        y: -10.0,
    });
}

#[test]
fn headless_preview_renders_all_seven_valid_pngs() {
    let dir = std::env::temp_dir().join(format!("libreghub-preview-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let paths: Vec<PathBuf> = render_all_previews(&dir).expect("render previews");
    assert_eq!(paths.len(), PREVIEW_FILES.len());

    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    for expected in PREVIEW_FILES {
        let p = dir.join(expected);
        let bytes = fs::read(&p).expect("png file exists");
        assert!(bytes.len() > 1024, "{} unexpectedly small", expected);
        assert_eq!(&bytes[..8], &PNG_SIG, "{} missing PNG signature", expected);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn two_hundred_dpi_stacked_layout_renders_without_panic() {
    let mut controller = WorkbenchController::new_mock();
    let metrics = HostMetrics {
        memory_mb: Some(11.4),
        reduced_motion: true,
        dpi_scale: 2.0,
    };
    let frame = controller.render_main(1040, 1180, metrics);
    assert_eq!(frame.framebuffer.width, 1040);
    assert_eq!(frame.framebuffer.height, 1180);
    assert!(frame.texts.iter().any(|t| t.text.contains("Connected (3)")));
}
