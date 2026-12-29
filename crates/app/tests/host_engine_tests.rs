//! Behavior tests for `host_engine`: G-Shift, DPI Shift, 4-mode macros, dynamic LIGHTSYNC, and full auto-switch.

use app::{
    apply_software_profile_to_session, AudioVisualizer, ButtonDispatcher, DispatchEvent,
    FrameRateLimiter, MacroScheduler, MultiDeviceSyncAnimator, ScreenSampler,
    SoftwareProfileAutoSwitcher, SyncPattern, GKEY_VIRTUAL_CID_BASE, MIN_FRAME_INTERVAL_MS,
};
use domain::{
    AppProfileRule, AssignmentAction, AssignmentBinding, AutoSwitchConfig, DpiConfig, DpiStage,
    ExtendedLightingEffect, MacroPlaybackMode, MacroStep, PollingRate, RgbColor, SmartShiftConfig,
    SmartShiftMode, SoftwareMacro, SoftwareProfile, WaveDirection, ZoneLightingConfig,
};
use hidpp::{DeviceSession, HidppPacket, MockTransport, ReportId};

fn mouse_profile_with_layers() -> SoftwareProfile {
    let mut profile = SoftwareProfile::new("fps", "g-pro-x-lightspeed", "FPS").unwrap();
    profile.dpi = Some(
        DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).unwrap(),
                DpiStage::symmetric(1, 800).unwrap(),
                DpiStage::symmetric(2, 1600).unwrap(),
            ],
        )
        .unwrap(),
    );
    profile.dpi_shift_stage = Some(0);
    profile.angle_snapping = Some(true);
    profile.smart_shift = Some(SmartShiftConfig::new(SmartShiftMode::FreeSpin, 22).unwrap());
    profile.polling_rate = Some(PollingRate::Hz2000);
    profile.primary_assignments = vec![
        AssignmentBinding::new(
            0x0053,
            AssignmentAction::Keystroke {
                modifiers: 0,
                usage: 0x04,
            },
        )
        .unwrap(),
        AssignmentBinding::new(0x0056, AssignmentAction::GShift).unwrap(),
        AssignmentBinding::new(0x00FD, AssignmentAction::DpiShift).unwrap(),
        AssignmentBinding::new(
            GKEY_VIRTUAL_CID_BASE | 1,
            AssignmentAction::MacroRef("m1".into()),
        )
        .unwrap(),
    ];
    profile.gshift_assignments =
        vec![AssignmentBinding::new(0x0053, AssignmentAction::MediaControl(0x00E9)).unwrap()];
    profile
}

#[test]
fn button_dispatcher_gshift_and_dpi_shift_never_stick_keys() {
    let mut dispatcher = ButtonDispatcher::new();
    dispatcher.set_profile(Some(mouse_profile_with_layers()));
    assert_eq!(dispatcher.active_dpi_stage(), Some(1));

    assert_eq!(
        dispatcher.handle_control_event(0x0056, true),
        vec![DispatchEvent::LayerChanged {
            gshift_active: true
        }]
    );
    assert_eq!(
        dispatcher.handle_control_event(0x0053, true),
        vec![DispatchEvent::MediaControl {
            usage: 0x00E9,
            pressed: true
        }]
    );
    assert_eq!(
        dispatcher.handle_control_event(0x0056, false),
        vec![DispatchEvent::LayerChanged {
            gshift_active: false
        }]
    );
    assert_eq!(
        dispatcher.handle_control_event(0x0053, false),
        vec![DispatchEvent::MediaControl {
            usage: 0x00E9,
            pressed: false
        }]
    );

    assert_eq!(
        dispatcher.handle_control_event(0x00FD, true),
        vec![DispatchEvent::DpiStageChange { stage_index: 0 }]
    );
    assert_eq!(dispatcher.active_dpi_stage(), Some(0));
    assert_eq!(
        dispatcher.handle_control_event(0x00FD, false),
        vec![DispatchEvent::DpiStageChange { stage_index: 1 }]
    );
    assert_eq!(dispatcher.active_dpi_stage(), Some(1));

    let btn_pkt = HidppPacket::new(
        ReportId::Long,
        0x01,
        0x05,
        0x00,
        0x00,
        &[0x00, 0x53, 0x00, 0x00],
    )
    .unwrap();
    assert_eq!(
        dispatcher.handle_diverted_buttons_packet(&btn_pkt).unwrap(),
        vec![DispatchEvent::Keystroke {
            modifiers: 0,
            usage: 0x04,
            pressed: true
        }]
    );
    let gkey_pkt = HidppPacket::new(ReportId::Long, 0x02, 0x09, 0x00, 0x00, &[0x01]).unwrap();
    assert_eq!(
        dispatcher.handle_gkey_event_packet(&gkey_pkt).unwrap(),
        vec![DispatchEvent::MacroTrigger {
            macro_id: "m1".into(),
            pressed: true
        }]
    );
}

#[test]
fn macro_scheduler_supports_all_four_playback_modes_with_clean_cancel() {
    let mut sched = MacroScheduler::new();

    let once = SoftwareMacro::new(
        "once",
        "Once",
        MacroPlaybackMode::NoRepeat,
        vec![
            MacroStep::KeyDown(0x04),
            MacroStep::DelayMs(20),
            MacroStep::KeyUp(0x04),
        ],
        0,
    )
    .unwrap();
    assert!(sched.trigger_press(&once, 0));
    assert_eq!(sched.poll(10).len(), 1);
    assert_eq!(sched.poll(20).len(), 1);
    assert_eq!(sched.active_count(), 0);

    let hold = SoftwareMacro::new(
        "hold",
        "Hold",
        MacroPlaybackMode::RepeatWhileHolding,
        vec![MacroStep::KeyDown(0x05), MacroStep::KeyUp(0x05)],
        50,
    )
    .unwrap();
    assert!(sched.trigger_press(&hold, 100));
    assert_eq!(sched.poll(100).len(), 2);
    assert_eq!(sched.poll(150).len(), 2);
    sched.trigger_release("hold", 160);
    assert!(sched.poll(300).is_empty());

    let toggle = SoftwareMacro::new(
        "tog",
        "Toggle",
        MacroPlaybackMode::Toggle,
        vec![MacroStep::KeyDown(0x06), MacroStep::KeyUp(0x06)],
        40,
    )
    .unwrap();
    assert!(sched.trigger_press(&toggle, 0));
    assert_eq!(sched.poll(0).len(), 2);
    sched.trigger_release("tog", 10);
    assert_eq!(sched.poll(40).len(), 2);
    assert!(sched.trigger_press(&toggle, 45));
    assert_eq!(sched.active_count(), 0);

    let seq = SoftwareMacro::new(
        "seq",
        "Sequence",
        MacroPlaybackMode::Sequence {
            press: vec![MacroStep::KeyDown(0x07)],
            while_held: vec![MacroStep::KeyDown(0x08), MacroStep::KeyUp(0x08)],
            release: vec![MacroStep::KeyUp(0x07)],
        },
        Vec::new(),
        30,
    )
    .unwrap();
    assert!(sched.trigger_press(&seq, 0));
    let first = sched.poll(0);
    assert_eq!(first.len(), 3);
    assert_eq!(first[0].step, MacroStep::KeyDown(0x07));
    sched.trigger_release("seq", 10);
    let end = sched.poll(10);
    assert_eq!(end.len(), 1);
    assert_eq!(end[0].step, MacroStep::KeyUp(0x07));
    assert_eq!(sched.active_count(), 0);
}

#[test]
fn macro_scheduler_sequence_press_and_release_only_never_drops_release() {
    let mut sched = MacroScheduler::new();

    let press_and_release = SoftwareMacro::new(
        "seq-pr",
        "PressRelease",
        MacroPlaybackMode::Sequence {
            press: vec![MacroStep::KeyDown(0x09)],
            while_held: Vec::new(),
            release: vec![MacroStep::KeyUp(0x09)],
        },
        Vec::new(),
        0,
    )
    .unwrap();
    assert!(sched.trigger_press(&press_and_release, 0));
    let pressed = sched.poll(0);
    assert_eq!(pressed.len(), 1);
    assert_eq!(pressed[0].step, MacroStep::KeyDown(0x09));
    assert_eq!(sched.active_count(), 1);
    assert!(sched.poll(100).is_empty());
    sched.trigger_release("seq-pr", 120);
    let released = sched.poll(120);
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].step, MacroStep::KeyUp(0x09));
    assert_eq!(released[0].at_ms, 120);
    assert_eq!(sched.active_count(), 0);
}

#[test]
fn macro_scheduler_sequence_release_only_waits_for_release() {
    let mut sched = MacroScheduler::new();

    let release_only = SoftwareMacro::new(
        "seq-rel",
        "ReleaseOnly",
        MacroPlaybackMode::Sequence {
            press: Vec::new(),
            while_held: Vec::new(),
            release: vec![MacroStep::KeyDown(0x0A), MacroStep::KeyUp(0x0A)],
        },
        Vec::new(),
        0,
    )
    .unwrap();
    assert!(sched.trigger_press(&release_only, 0));
    assert!(sched.poll(0).is_empty());
    assert_eq!(sched.active_count(), 1);
    assert!(sched.poll(50).is_empty());
    sched.trigger_release("seq-rel", 75);
    let emitted = sched.poll(75);
    assert_eq!(emitted.len(), 2);
    assert_eq!(emitted[0].step, MacroStep::KeyDown(0x0A));
    assert_eq!(emitted[1].step, MacroStep::KeyUp(0x0A));
    assert_eq!(emitted[0].at_ms, 75);
    assert_eq!(sched.active_count(), 0);
}

#[test]
fn macro_scheduler_repeat_while_holding_finishes_in_flight_iteration_on_release() {
    let mut sched = MacroScheduler::new();

    let held = SoftwareMacro::new(
        "hold-mid",
        "HoldMid",
        MacroPlaybackMode::RepeatWhileHolding,
        vec![
            MacroStep::KeyDown(0x0B),
            MacroStep::DelayMs(30),
            MacroStep::KeyUp(0x0B),
        ],
        50,
    )
    .unwrap();
    assert!(sched.trigger_press(&held, 0));
    let start = sched.poll(0);
    assert_eq!(start.len(), 1);
    assert_eq!(start[0].step, MacroStep::KeyDown(0x0B));
    sched.trigger_release("hold-mid", 10);
    assert_eq!(sched.active_count(), 1);
    let trailing = sched.poll(30);
    assert_eq!(trailing.len(), 1);
    assert_eq!(trailing[0].step, MacroStep::KeyUp(0x0B));
    assert_eq!(sched.active_count(), 0);
    assert!(sched.poll(200).is_empty());
}

#[test]
fn dynamic_lightsync_rate_limits_and_skips_unchanged_frames() {
    let mut rgba = vec![0u8; 4 * 2 * 4];
    for x in 0..2 {
        for y in 0..2 {
            let idx = (y * 4 + x) * 4;
            rgba[idx] = 255;
            rgba[idx + 3] = 255;
            let idx2 = (y * 4 + x + 2) * 4;
            rgba[idx2 + 2] = 255;
            rgba[idx2 + 3] = 255;
        }
    }
    let zones = ScreenSampler::sample_zones(&rgba, 4, 2, 2);
    assert_eq!(
        zones,
        vec![RgbColor::new(255, 0, 0), RgbColor::new(0, 0, 255)]
    );

    let audio = AudioVisualizer::render_bands(
        &[0.0, f32::NAN, 1.5],
        3,
        RgbColor::new(0, 255, 0),
        RgbColor::new(255, 0, 0),
    );
    assert_eq!(audio[0], RgbColor::new(0, 0, 0));
    assert_eq!(audio[1], RgbColor::new(0, 0, 0));
    assert_eq!(audio[2], RgbColor::new(255, 0, 0));

    let trio = MultiDeviceSyncAnimator::sample_trio(SyncPattern::Wave { speed_ms: 3000 }, 0);
    assert_ne!(trio.mouse, trio.keyboard);
    assert_ne!(trio.keyboard, trio.headset);

    let mut limiter = FrameRateLimiter::default();
    assert!(limiter.filter_frame("kb", 0, zones.clone()).is_some());
    assert!(limiter
        .filter_frame("kb", MIN_FRAME_INTERVAL_MS - 1, zones.clone())
        .is_none());
    assert!(limiter
        .filter_frame("kb", MIN_FRAME_INTERVAL_MS + 10, zones)
        .is_none());
    assert!(limiter
        .filter_frame("kb", MIN_FRAME_INTERVAL_MS + 10, audio)
        .is_some());
}

#[test]
fn software_profile_applier_and_auto_switcher_skip_read_only_with_zero_tx() {
    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().unwrap();
    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().unwrap();
    let mut ro_mock = MockTransport::g915_x_lightspeed_tkl();
    ro_mock.state_mut().info.read_only_reason = Some("locked".into());
    let mut ro = DeviceSession::new(ro_mock);
    ro.discover().unwrap();
    ro.transport_mut().clear_recorded_requests();

    let fps_profile = mouse_profile_with_layers();
    let mut kb_wave = SoftwareProfile::new("wave", "g915-x-lightspeed-tkl", "Wave").unwrap();
    kb_wave.lighting_zones = vec![ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed_ms: 1200,
        },
        90,
        None,
    )
    .unwrap()];

    let summary_ro = apply_software_profile_to_session(&mut ro, &kb_wave, &[]).unwrap();
    assert!(summary_ro.read_only_skipped);
    assert!(ro.transport().recorded_requests().is_empty());

    let mut default_mouse = SoftwareProfile::new("desk", "g-pro-x-lightspeed", "Desktop").unwrap();
    default_mouse.is_persistent_default = true;
    default_mouse.angle_snapping = Some(false);
    default_mouse.dpi =
        Some(DpiConfig::new(0, vec![DpiStage::symmetric(0, 1200).unwrap()]).unwrap());

    let rule = AppProfileRule::for_software_profile(
        "r-cs2",
        "cs2.exe",
        "CS2",
        "g-pro-x-lightspeed",
        "fps",
        true,
    )
    .unwrap();
    let mut switcher = SoftwareProfileAutoSwitcher::new(
        AutoSwitchConfig {
            enabled: true,
            restore_default_on_exit: true,
            rules: vec![rule],
        },
        vec![fps_profile, default_mouse],
        Vec::new(),
    );
    let mut sessions = vec![("g-pro-x-lightspeed".to_string(), mouse)];
    let entered = switcher
        .evaluate_and_apply(Some("cs2.exe"), &mut sessions)
        .unwrap();
    assert_eq!(entered.len(), 1);
    assert!(entered[0].1.dpi_applied);
    assert!(entered[0].1.angle_snapping_applied);
    assert!(entered[0].1.smart_shift_applied);
    assert!(sessions[0].1.read_angle_snapping().unwrap());

    let exited = switcher
        .evaluate_and_apply(Some("notepad.exe"), &mut sessions)
        .unwrap();
    assert_eq!(exited.len(), 1);
    assert!(!sessions[0].1.read_angle_snapping().unwrap());
}
