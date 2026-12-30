//! Integration tests for the `libreghub-cli` argument parser, resolver, safety guards, and runner.

use app::cli::{
    execute_cli, parse_args, resolve_device_selector, run_cli_args, CliBackend, CliCommand,
    LodLevel, MockCliBackend, EXIT_OK, EXIT_RUNTIME, EXIT_USAGE,
};
use data::{parse_json, JsonValue};
use domain::{LightingEffect, PerKeyPreset, PollingRate, RgbColor, SidetoneLevel};
use hidpp::{codec::onboard_profiles::OnboardMode, DeviceSession, FeatureId, MockTransport};

fn parse_ok_json(stdout: &str) -> JsonValue {
    let val = parse_json(stdout).unwrap_or_else(|e| panic!("invalid JSON: {e}\nraw: {stdout}"));
    assert_eq!(
        val.get("ok").and_then(JsonValue::as_bool),
        Some(true),
        "expected ok=true in {stdout}"
    );
    val
}

fn parse_err_json(stdout: &str) -> String {
    let val = parse_json(stdout).unwrap_or_else(|e| panic!("invalid JSON: {e}\nraw: {stdout}"));
    assert_eq!(
        val.get("ok").and_then(JsonValue::as_bool),
        Some(false),
        "expected ok=false in {stdout}"
    );
    val.get("error")
        .and_then(JsonValue::as_str)
        .expect("missing error string")
        .to_string()
}

fn count_onboard_flash_writes(requests: &[hidpp::HidppPacket], onboard_idx: u8) -> usize {
    requests
        .iter()
        .filter(|pkt| {
            pkt.feature_index() == onboard_idx && matches!(pkt.function_id(), 0x06..=0x08)
        })
        .count()
}

fn read_only_mock_mouse() -> MockTransport {
    let mut t = MockTransport::g_pro_x_lightspeed();
    t.state_mut().info.read_only_reason = Some("firmware safety lock SN: TEST999".to_string());
    t
}

fn read_only_mock_keyboard() -> MockTransport {
    let mut t = MockTransport::g915_x_lightspeed_tkl();
    t.state_mut().info.read_only_reason = Some("read-only test lock".to_string());
    t
}

fn read_only_mock_headset() -> MockTransport {
    let mut t = MockTransport::g_pro_x_headset();
    t.state_mut().info.read_only_reason = Some("read-only headset lock".to_string());
    t
}

#[test]
fn parses_global_flags_before_and_after_subcommand() {
    let a = parse_args(&["--mock", "--json", "--device", "g915", "set-rgb", "off"]).unwrap();
    assert!(a.mock);
    assert!(a.json);
    assert_eq!(a.device.as_deref(), Some("g915"));
    assert_eq!(
        a.command,
        CliCommand::SetRgb {
            effect: LightingEffect::Off,
            brightness: None,
            zone: None,
        }
    );

    let b = parse_args(&[
        "set-dpi",
        "1600x1200",
        "--lod=high",
        "--device=mouse",
        "--mock",
        "--json",
    ])
    .unwrap();
    assert!(b.mock);
    assert!(b.json);
    assert_eq!(b.device.as_deref(), Some("mouse"));
    assert_eq!(
        b.command,
        CliCommand::SetDpi {
            dpi_x: 1600,
            dpi_y: 1200,
            lod: Some(LodLevel::High),
        }
    );
}

#[test]
fn parses_help_version_and_rgb_variants() {
    assert_eq!(parse_args(&["-h"]).unwrap().command, CliCommand::Help);
    assert_eq!(parse_args(&["--help"]).unwrap().command, CliCommand::Help);
    assert_eq!(parse_args(&["-V"]).unwrap().command, CliCommand::Version);
    assert_eq!(
        parse_args(&["--version"]).unwrap().command,
        CliCommand::Version
    );

    let shorthand = parse_args(&["set-rgb", "#FF00AA"]).unwrap();
    assert_eq!(
        shorthand.command,
        CliCommand::SetRgb {
            effect: LightingEffect::Static {
                color: RgbColor::new(255, 0, 170),
            },
            brightness: None,
            zone: None,
        }
    );

    let breathing = parse_args(&[
        "set-rgb",
        "breathing",
        "112233",
        "--period",
        "3200",
        "--brightness",
        "75",
        "--zone",
        "1",
    ])
    .unwrap();
    assert_eq!(
        breathing.command,
        CliCommand::SetRgb {
            effect: LightingEffect::Breathing {
                color: RgbColor::new(0x11, 0x22, 0x33),
                period_ms: 3200,
            },
            brightness: Some(75),
            zone: Some(1),
        }
    );

    let cycle = parse_args(&["set-rgb", "cycle", "--period=4500"]).unwrap();
    assert_eq!(
        cycle.command,
        CliCommand::SetRgb {
            effect: LightingEffect::ColorCycle { period_ms: 4500 },
            brightness: None,
            zone: None,
        }
    );
}

#[test]
fn rejects_invalid_arguments_with_exit_code_2_and_json_envelope() {
    let cases: &[&[&str]] = &[
        &[],
        &["bogus"],
        &["--unknown-flag", "list"],
        &["--device", "", "list"],
        &["set-dpi", "49"],
        &["set-dpi", "32001"],
        &["set-dpi", "abc"],
        &["set-dpi", "1600", "--lod", "ultra"],
        &["set-polling", "333"],
        &["set-polling", "1000", "--lod", "low"],
        &["set-profile", "0"],
        &["set-profile", "6"],
        &["set-rgb", "static", "not-a-color"],
        &["set-rgb", "static", "#FF00AA", "--period", "1000"],
        &["set-rgb", "breathing", "#FF00AA", "--period", "10"],
        &["set-rgb", "off", "--brightness", "101"],
        &["set-sidetone", "101"],
        &["set-sidetone", "-5"],
    ];

    for &argv in cases {
        let out = run_cli_args(argv);
        assert_eq!(
            out.exit_code, EXIT_USAGE,
            "expected exit 2 for {argv:?}, got {} (stdout={}, stderr={})",
            out.exit_code, out.stdout, out.stderr
        );
        assert!(!out.stderr.is_empty(), "expected stderr for {argv:?}");

        let mut json_argv = argv.to_vec();
        json_argv.push("--json");
        let jout = run_cli_args(&json_argv);
        assert_eq!(
            jout.exit_code, EXIT_USAGE,
            "expected exit 2 for {json_argv:?}"
        );
        assert!(
            jout.stderr.is_empty(),
            "expected empty stderr for --json {json_argv:?}"
        );
        let msg = parse_err_json(&jout.stdout);
        assert!(!msg.is_empty());
    }
}

#[test]
fn mock_list_and_battery_emit_expected_text_and_json() {
    let list_json = run_cli_args(&["--mock", "--json", "list"]);
    assert_eq!(list_json.exit_code, EXIT_OK);
    let root = parse_ok_json(&list_json.stdout);
    assert_eq!(
        root.get("command").and_then(JsonValue::as_str),
        Some("list")
    );
    assert_eq!(root.get("mode").and_then(JsonValue::as_str), Some("mock"));
    let devices = root.get("devices").and_then(JsonValue::as_array).unwrap();
    assert_eq!(devices.len(), 3);

    let mouse = &devices[0];
    assert_eq!(
        mouse.get("id").and_then(JsonValue::as_str),
        Some("g-pro-x-lightspeed")
    );
    assert_eq!(mouse.get("kind").and_then(JsonValue::as_str), Some("mouse"));
    assert_eq!(
        mouse.get("usb_id").and_then(JsonValue::as_str),
        Some("046d:c094")
    );
    assert_eq!(
        mouse.get("connection").and_then(JsonValue::as_str),
        Some("LIGHTSPEED")
    );
    assert_eq!(
        mouse.get("battery_percent").and_then(JsonValue::as_i64),
        Some(87)
    );
    assert_eq!(
        mouse.get("charging").and_then(JsonValue::as_str),
        Some("discharging")
    );
    assert_eq!(mouse.get("dpi_x").and_then(JsonValue::as_i64), Some(800));
    assert_eq!(mouse.get("dpi_y").and_then(JsonValue::as_i64), Some(800));
    assert_eq!(
        mouse.get("polling_hz").and_then(JsonValue::as_i64),
        Some(1000)
    );
    assert_eq!(
        mouse.get("read_only").and_then(JsonValue::as_bool),
        Some(false)
    );
    let caps = mouse
        .get("capabilities")
        .and_then(JsonValue::as_array)
        .unwrap();
    assert!(!caps.is_empty());

    let list_text = run_cli_args(&["--mock", "list", "--device", "g915"]);
    assert_eq!(list_text.exit_code, EXIT_OK);
    assert!(list_text.stdout.contains("g915-x-lightspeed-tkl"));
    assert!(!list_text.stdout.contains("g-pro-x-lightspeed"));

    let bat_json = run_cli_args(&["--mock", "battery", "--json"]);
    assert_eq!(bat_json.exit_code, EXIT_OK);
    let bat_root = parse_ok_json(&bat_json.stdout);
    let bat_devs = bat_root
        .get("devices")
        .and_then(JsonValue::as_array)
        .unwrap();
    assert_eq!(bat_devs.len(), 3);
    assert_eq!(
        bat_devs[1]
            .get("battery_percent")
            .and_then(JsonValue::as_i64),
        Some(62)
    );

    let bat_single = run_cli_args(&["--mock", "battery", "--device", "headset"]);
    assert_eq!(bat_single.exit_code, EXIT_OK);
    assert!(bat_single.stdout.contains("100%"));
}

#[test]
fn device_resolution_handles_id_substring_kind_index_and_ambiguity() {
    let backend = MockCliBackend::new_mock();
    let devs = backend.list_devices();

    assert_eq!(
        resolve_device_selector(devs, "g-pro-x-lightspeed").unwrap(),
        0
    );
    assert_eq!(resolve_device_selector(devs, "G915").unwrap(), 1);
    assert_eq!(resolve_device_selector(devs, "headset").unwrap(), 2);
    assert_eq!(resolve_device_selector(devs, "mouse").unwrap(), 0);
    assert_eq!(resolve_device_selector(devs, "2").unwrap(), 1);
    assert!(resolve_device_selector(devs, "4").is_err());
    assert!(resolve_device_selector(devs, "0").is_err());

    let ambig = resolve_device_selector(devs, "pro x").unwrap_err();
    assert!(ambig.contains("g-pro-x-lightspeed"), "got: {ambig}");
    assert!(ambig.contains("g-pro-x-headset"), "got: {ambig}");

    let out = run_cli_args(&["--mock", "--json", "set-profile", "2"]);
    assert_eq!(out.exit_code, EXIT_RUNTIME);
    let err = parse_err_json(&out.stdout);
    assert!(err.contains("g-pro-x-lightspeed"));
    assert!(err.contains("g915-x-lightspeed-tkl"));

    let mismatch = run_cli_args(&["--mock", "--json", "--device", "g915", "set-dpi", "800"]);
    assert_eq!(mismatch.exit_code, EXIT_RUNTIME);
    let mismatch_err = parse_err_json(&mismatch.stdout);
    assert!(mismatch_err.contains("does not support"));

    let two_mice = MockCliBackend::from_sessions(
        "mock",
        vec![
            DeviceSession::new(MockTransport::g_pro_x_lightspeed()),
            DeviceSession::new(MockTransport::g_pro_x_lightspeed()),
        ],
    );
    let opts = parse_args(&["set-dpi", "1600", "--json"]).unwrap();
    let mut two_mice = two_mice;
    let ambig_dpi = execute_cli(&opts, &mut two_mice);
    assert_eq!(ambig_dpi.exit_code, EXIT_RUNTIME);
    let msg = parse_err_json(&ambig_dpi.stdout);
    assert!(msg.contains("g-pro-x-lightspeed"));
    assert!(msg.contains("g-pro-x-lightspeed-2"));
}

#[test]
fn write_subcommands_apply_end_to_end_on_mock_devices() {
    let mut backend = MockCliBackend::new_mock();

    let dpi_opts = parse_args(&["set-dpi", "1600x1200", "--lod", "high", "--json"]).unwrap();
    let dpi_out = execute_cli(&dpi_opts, &mut backend);
    assert_eq!(dpi_out.exit_code, EXIT_OK);
    let dpi_json = parse_ok_json(&dpi_out.stdout);
    assert_eq!(
        dpi_json.get("dpi_x").and_then(JsonValue::as_i64),
        Some(1600)
    );
    assert_eq!(
        dpi_json.get("dpi_y").and_then(JsonValue::as_i64),
        Some(1200)
    );
    assert_eq!(
        dpi_json.get("lod").and_then(JsonValue::as_str),
        Some("high")
    );
    assert_eq!(backend.list_devices()[0].dpi.unwrap().x, 1600);
    assert_eq!(backend.list_devices()[0].dpi.unwrap().y, 1200);

    let poll_opts = parse_args(&["set-polling", "8000", "--json"]).unwrap();
    let poll_out = execute_cli(&poll_opts, &mut backend);
    assert_eq!(poll_out.exit_code, EXIT_OK);
    let poll_json = parse_ok_json(&poll_out.stdout);
    assert_eq!(
        poll_json.get("polling_hz").and_then(JsonValue::as_i64),
        Some(8000)
    );
    assert_eq!(
        backend.list_devices()[0].polling_rate,
        Some(PollingRate::Hz8000)
    );

    let rgb_opts = parse_args(&[
        "set-rgb",
        "breathing",
        "#00FF88",
        "--period",
        "3000",
        "--brightness",
        "60",
        "--zone",
        "1",
        "--json",
    ])
    .unwrap();
    let rgb_out = execute_cli(&rgb_opts, &mut backend);
    assert_eq!(rgb_out.exit_code, EXIT_OK);
    let rgb_json = parse_ok_json(&rgb_out.stdout);
    assert_eq!(
        rgb_json.get("effect").and_then(JsonValue::as_str),
        Some("breathing")
    );
    assert_eq!(
        rgb_json.get("color").and_then(JsonValue::as_str),
        Some("#00FF88")
    );
    assert_eq!(
        rgb_json.get("period_ms").and_then(JsonValue::as_i64),
        Some(3000)
    );
    assert_eq!(
        rgb_json.get("brightness").and_then(JsonValue::as_i64),
        Some(60)
    );
    assert_eq!(rgb_json.get("zone").and_then(JsonValue::as_i64), Some(1));

    let side_opts = parse_args(&["set-sidetone", "65", "--json"]).unwrap();
    let side_out = execute_cli(&side_opts, &mut backend);
    assert_eq!(side_out.exit_code, EXIT_OK);
    let side_json = parse_ok_json(&side_out.stdout);
    assert_eq!(
        side_json
            .get("sidetone_percent")
            .and_then(JsonValue::as_i64),
        Some(65)
    );
    assert_eq!(
        backend.list_devices()[2].sidetone,
        SidetoneLevel::new(65).ok()
    );
}

#[test]
fn set_profile_switches_mode_and_slot_without_flash_writes() {
    let mut mouse = MockTransport::g_pro_x_lightspeed();
    mouse.state_mut().onboard_mode = OnboardMode::Host;
    let kb = MockTransport::g915_x_lightspeed_tkl();
    let onboard_idx_mouse = mouse
        .state()
        .features
        .iter()
        .position(|&f| f == FeatureId::ONBOARD_PROFILES)
        .unwrap() as u8
        + 1;
    let onboard_idx_kb = kb
        .state()
        .features
        .iter()
        .position(|&f| f == FeatureId::ONBOARD_PROFILES)
        .unwrap() as u8
        + 1;

    let mut backend = MockCliBackend::from_sessions(
        "mock",
        vec![DeviceSession::new(mouse), DeviceSession::new(kb)],
    );
    backend.clear_recorded_requests(0);
    backend.clear_recorded_requests(1);

    let mouse_opts = parse_args(&["--device", "mouse", "set-profile", "2", "--json"]).unwrap();
    let out = execute_cli(&mouse_opts, &mut backend);
    assert_eq!(out.exit_code, EXIT_OK);
    assert_eq!(backend.list_devices()[0].active_profile_slot, Some(2));
    let mouse_reqs = backend.recorded_requests(0).unwrap();
    assert_eq!(count_onboard_flash_writes(mouse_reqs, onboard_idx_mouse), 0);
    assert!(mouse_reqs
        .iter()
        .any(|p| p.feature_index() == onboard_idx_mouse && p.function_id() == 0x01));
    assert!(mouse_reqs
        .iter()
        .any(|p| p.feature_index() == onboard_idx_mouse && p.function_id() == 0x03));

    let kb_opts = parse_args(&["--device", "g915", "set-profile", "3", "--json"]).unwrap();
    let kb_out = execute_cli(&kb_opts, &mut backend);
    assert_eq!(kb_out.exit_code, EXIT_OK);
    assert_eq!(backend.list_devices()[1].active_profile_slot, Some(3));
    let kb_reqs = backend.recorded_requests(1).unwrap();
    assert_eq!(count_onboard_flash_writes(kb_reqs, onboard_idx_kb), 0);

    backend.clear_recorded_requests(1);
    let oob_opts = parse_args(&["--device", "g915", "set-profile", "4", "--json"]).unwrap();
    let oob_out = execute_cli(&oob_opts, &mut backend);
    assert_eq!(oob_out.exit_code, EXIT_RUNTIME);
    let err = parse_err_json(&oob_out.stdout);
    assert!(err.contains("exceeds device profile count"));
    assert_eq!(
        count_onboard_flash_writes(backend.recorded_requests(1).unwrap(), onboard_idx_kb),
        0
    );
}

#[test]
fn read_only_devices_block_all_writes_with_zero_tx_and_redact_serials() {
    let mut backend = MockCliBackend::from_sessions(
        "mock",
        vec![
            DeviceSession::new(read_only_mock_mouse()),
            DeviceSession::new(read_only_mock_keyboard()),
            DeviceSession::new(read_only_mock_headset()),
        ],
    );
    for idx in 0..3 {
        assert!(backend.list_devices()[idx].read_only);
        backend.clear_recorded_requests(idx);
    }

    let commands: &[(&[&str], usize)] = &[
        (&["--device", "mouse", "set-dpi", "1600", "--json"], 0),
        (
            &[
                "--device", "mouse", "set-dpi", "1600", "--lod", "low", "--json",
            ],
            0,
        ),
        (&["--device", "mouse", "set-polling", "500", "--json"], 0),
        (&["--device", "mouse", "set-profile", "2", "--json"], 0),
        (
            &["--device", "g915", "set-rgb", "static", "#FF00AA", "--json"],
            1,
        ),
        (&["--device", "headset", "set-sidetone", "50", "--json"], 2),
    ];

    for &(argv, dev_idx) in commands {
        let opts = parse_args(argv).unwrap();
        let out = execute_cli(&opts, &mut backend);
        assert_eq!(out.exit_code, EXIT_RUNTIME, "expected exit 1 for {argv:?}");
        let msg = parse_err_json(&out.stdout);
        assert!(
            !msg.contains("TEST999"),
            "serial token leaked in error message: {msg}"
        );
        assert_eq!(
            backend.recorded_requests(dev_idx).unwrap().len(),
            0,
            "expected 0 TX packets for read-only device on {argv:?}"
        );
    }

    let list_opts = parse_args(&["list", "--json"]).unwrap();
    let list_out = execute_cli(&list_opts, &mut backend);
    assert_eq!(list_out.exit_code, EXIT_OK);
    assert!(!list_out.stdout.contains("TEST999"));
}

fn feature_index_of(transport: &MockTransport, id: FeatureId) -> Option<u8> {
    transport
        .state()
        .features
        .iter()
        .position(|&f| f == id)
        .map(|pos| pos as u8 + 1)
}

#[test]
fn set_dpi_lod_rejected_with_zero_write_tx_on_2201_only_mouse() {
    let mut mouse = MockTransport::g_pro_x_lightspeed();
    mouse
        .state_mut()
        .features
        .retain(|&f| f != FeatureId::EXTENDED_ADJUSTABLE_DPI);
    let dpi_2201_idx = feature_index_of(&mouse, FeatureId::ADJUSTABLE_DPI).unwrap();

    let mut backend = MockCliBackend::from_sessions("mock", vec![DeviceSession::new(mouse)]);
    backend.clear_recorded_requests(0);

    let opts = parse_args(&["set-dpi", "1600", "--lod", "low", "--json"]).unwrap();
    let out = execute_cli(&opts, &mut backend);
    assert_eq!(out.exit_code, EXIT_RUNTIME);
    let err = parse_err_json(&out.stdout);
    assert!(err.contains("0x2202"), "got: {err}");

    let reqs = backend.recorded_requests(0).unwrap();
    assert_eq!(
        reqs.iter()
            .filter(|p| p.feature_index() == dpi_2201_idx && p.function_id() == 0x03)
            .count(),
        0,
        "expected 0 write TX on 0x2201-only mouse"
    );
    assert!(reqs.is_empty(), "expected 0 total TX, got {reqs:?}");
}

#[test]
fn set_dpi_lod_rejected_with_zero_write_tx_when_sensor_lacks_lod() {
    let mut mouse = MockTransport::g_pro_x_lightspeed();
    mouse.state_mut().dpi_supports_lod = false;
    let dpi_2201_idx = feature_index_of(&mouse, FeatureId::ADJUSTABLE_DPI).unwrap();
    let dpi_2202_idx = feature_index_of(&mouse, FeatureId::EXTENDED_ADJUSTABLE_DPI).unwrap();

    let mut backend = MockCliBackend::from_sessions("mock", vec![DeviceSession::new(mouse)]);
    backend.clear_recorded_requests(0);

    let opts = parse_args(&["set-dpi", "1600", "--lod", "medium", "--json"]).unwrap();
    let out = execute_cli(&opts, &mut backend);
    assert_eq!(out.exit_code, EXIT_RUNTIME);
    let err = parse_err_json(&out.stdout);
    assert!(err.to_ascii_lowercase().contains("lod"), "got: {err}");

    let reqs = backend.recorded_requests(0).unwrap();
    assert_eq!(
        reqs.iter()
            .filter(
                |p| (p.feature_index() == dpi_2202_idx && p.function_id() == 0x06)
                    || (p.feature_index() == dpi_2201_idx && p.function_id() == 0x03)
            )
            .count(),
        0,
        "expected 0 DPI write TX when !supports_lod, got {reqs:?}"
    );
}

#[test]
fn set_dpi_asymmetric_rejected_and_symmetric_encodes_zero_y_when_no_independent_y() {
    let mut mouse = MockTransport::g_pro_x_lightspeed();
    mouse.state_mut().dpi_independent_y = false;
    mouse.state_mut().dpi_supports_lod = true;
    let dpi_2201_idx = feature_index_of(&mouse, FeatureId::ADJUSTABLE_DPI).unwrap();
    let dpi_2202_idx = feature_index_of(&mouse, FeatureId::EXTENDED_ADJUSTABLE_DPI).unwrap();

    let mut backend = MockCliBackend::from_sessions("mock", vec![DeviceSession::new(mouse)]);

    for argv in [
        &["set-dpi", "1600x1200", "--json"][..],
        &["set-dpi", "1600x1200", "--lod", "low", "--json"][..],
    ] {
        backend.clear_recorded_requests(0);
        let opts = parse_args(argv).unwrap();
        let out = execute_cli(&opts, &mut backend);
        assert_eq!(out.exit_code, EXIT_RUNTIME, "expected exit 1 for {argv:?}");
        let err = parse_err_json(&out.stdout);
        assert!(
            err.to_ascii_lowercase().contains("independent"),
            "got: {err}"
        );

        let reqs = backend.recorded_requests(0).unwrap();
        assert_eq!(
            reqs.iter()
                .filter(
                    |p| (p.feature_index() == dpi_2202_idx && p.function_id() == 0x06)
                        || (p.feature_index() == dpi_2201_idx && p.function_id() == 0x03)
                )
                .count(),
            0,
            "expected 0 DPI write TX for {argv:?}, got {reqs:?}"
        );
    }

    backend.clear_recorded_requests(0);
    let sym_opts = parse_args(&["set-dpi", "1600", "--lod", "low", "--json"]).unwrap();
    let sym_out = execute_cli(&sym_opts, &mut backend);
    assert_eq!(
        sym_out.exit_code, EXIT_OK,
        "stdout={} stderr={}",
        sym_out.stdout, sym_out.stderr
    );
    let sym_json = parse_ok_json(&sym_out.stdout);
    assert_eq!(
        sym_json.get("dpi_x").and_then(JsonValue::as_i64),
        Some(1600)
    );
    assert_eq!(
        sym_json.get("dpi_y").and_then(JsonValue::as_i64),
        Some(1600)
    );
    assert_eq!(sym_json.get("lod").and_then(JsonValue::as_str), Some("low"));

    let write_pkts: Vec<_> = backend
        .recorded_requests(0)
        .unwrap()
        .iter()
        .filter(|p| p.feature_index() == dpi_2202_idx && p.function_id() == 0x06)
        .collect();
    assert_eq!(write_pkts.len(), 1, "expected exactly 1 0x2202 write TX");
    let payload = write_pkts[0].payload();
    assert_eq!(payload[0], 0x00);
    assert_eq!(&payload[1..3], &1600u16.to_be_bytes());
    assert_eq!(payload[3..5], [0x00, 0x00]);
    assert_eq!(payload[5], LodLevel::Low.as_wire_byte());
}

#[test]
fn set_keys_parses_presets_bases_and_group_overrides_and_enforces_safety() {
    let parsed_preset = parse_args(&[
        "set-keys",
        "--preset",
        "moba",
        "--accent",
        "#FF3B5C",
        "--base",
        "#10121C",
        "--brightness",
        "80",
    ])
    .unwrap();
    assert_eq!(
        parsed_preset.command,
        CliCommand::SetKeys {
            preset: Some(PerKeyPreset::MobaQwer),
            base: Some(RgbColor::new(0x10, 0x12, 0x1C)),
            accent: Some(RgbColor::new(0xFF, 0x3B, 0x5C)),
            brightness: Some(80),
            overrides: Vec::new(),
            theme: None,
            save_theme: None,
        }
    );

    let parsed_overrides = parse_args(&[
        "set-keys",
        "WASD=#00FFAA",
        "ESC=#FF2244",
        "0x2C=#FFFFFF",
        "--base",
        "#101420",
    ])
    .unwrap();
    match parsed_overrides.command {
        CliCommand::SetKeys {
            preset,
            base,
            overrides,
            ..
        } => {
            assert!(preset.is_none());
            assert_eq!(base, Some(RgbColor::new(0x10, 0x14, 0x20)));
            assert_eq!(overrides.len(), 6);
        }
        other => panic!("unexpected command: {other:?}"),
    }

    for invalid in [
        &["set-keys"][..],
        &["set-keys", "--base", "#101420"][..],
        &["set-keys", "NOT_A_KEY=#FF0000"][..],
        &["set-keys", "0x00=#FF0000"][..],
        &["set-keys", "0xFF=#FF0000"][..],
        &["set-keys", "WASD=nothex"][..],
        &["set-keys", "--preset", "bogus"][..],
        &["set-keys", "--preset", "fps", "--lod", "low"][..],
        &["set-rgb", "off", "--preset", "fps"][..],
    ] {
        let out = run_cli_args(invalid);
        assert_eq!(out.exit_code, EXIT_USAGE, "expected exit 2 for {invalid:?}");
    }

    let fps_out = run_cli_args(&["--mock", "set-keys", "--preset", "fps", "--json"]);
    assert_eq!(fps_out.exit_code, EXIT_OK);
    let fps_json = parse_ok_json(&fps_out.stdout);
    assert_eq!(
        fps_json.get("command").and_then(JsonValue::as_str),
        Some("set-keys")
    );
    assert_eq!(
        fps_json.get("device").and_then(JsonValue::as_str),
        Some("g915-x-lightspeed-tkl")
    );
    assert_eq!(
        fps_json.get("preset").and_then(JsonValue::as_str),
        Some("fps-wasd-zqsd")
    );
    assert_eq!(
        fps_json.get("applied").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert!(
        fps_json
            .get("key_count")
            .and_then(JsonValue::as_i64)
            .unwrap()
            > 10
    );

    let custom_out = run_cli_args(&[
        "--mock",
        "set-keys",
        "ZQSD=#00FFAA",
        "0x2C=#FFFFFF",
        "--brightness",
        "75",
        "--json",
    ]);
    assert_eq!(custom_out.exit_code, EXIT_OK);
    let custom_json = parse_ok_json(&custom_out.stdout);
    assert_eq!(custom_json.get("preset"), Some(&JsonValue::Null));
    assert_eq!(
        custom_json.get("key_count").and_then(JsonValue::as_i64),
        Some(5)
    );
    assert_eq!(
        custom_json.get("brightness").and_then(JsonValue::as_i64),
        Some(75)
    );

    let kb = MockTransport::g915_x_lightspeed_tkl();
    let per_key_idx = feature_index_of(&kb, FeatureId::PER_KEY_LIGHTING).unwrap();
    let onboard_idx = feature_index_of(&kb, FeatureId::ONBOARD_PROFILES).unwrap();
    let rgb_idx = feature_index_of(&kb, FeatureId::RGB_EFFECTS).unwrap();
    let mut kb_backend = MockCliBackend::from_sessions("mock", vec![DeviceSession::new(kb)]);
    kb_backend.clear_recorded_requests(0);
    let opts = parse_args(&["set-keys", "--preset", "fps", "--json"]).unwrap();
    let kb_out = execute_cli(&opts, &mut kb_backend);
    assert_eq!(kb_out.exit_code, EXIT_OK);
    let reqs = kb_backend.recorded_requests(0).unwrap();
    assert_eq!(count_onboard_flash_writes(reqs, onboard_idx), 0);
    assert!(reqs
        .iter()
        .any(|p| p.feature_index() == rgb_idx && p.function_id() == 0x05));
    assert!(reqs
        .iter()
        .any(|p| p.feature_index() == per_key_idx && p.function_id() == 0x07));

    let mut ro_backend =
        MockCliBackend::from_sessions("mock", vec![DeviceSession::new(read_only_mock_keyboard())]);
    ro_backend.clear_recorded_requests(0);
    let opts = parse_args(&["set-keys", "--preset", "fps", "--json"]).unwrap();
    let ro_out = execute_cli(&opts, &mut ro_backend);
    assert_eq!(ro_out.exit_code, EXIT_RUNTIME);
    assert_eq!(ro_backend.recorded_requests(0).unwrap().len(), 0);

    let no_per_key = run_cli_args(&[
        "--mock", "--device", "mouse", "set-keys", "--preset", "fps", "--json",
    ]);
    assert_eq!(no_per_key.exit_code, EXIT_RUNTIME);
    assert!(parse_err_json(&no_per_key.stdout).contains("does not support"));
}

#[test]
fn parses_and_executes_lot_b_eq_and_auto_off_commands() {
    let eq_neg = parse_args(&["set-eq", "-2,0,2,4,2", "--json"]).unwrap();
    assert_eq!(
        eq_neg.command,
        CliCommand::SetEq {
            preset: None,
            gains_db: Some(vec![-2, 0, 2, 4, 2]),
            persistence: hidpp::codec::equalizer::EqGainPersistence::VolatileAndNonVolatile,
        }
    );

    let eq_flag =
        parse_args(&["set-eq", "--gains", "-3,-1,1,4,3", "--persistence", "ram"]).unwrap();
    assert_eq!(
        eq_flag.command,
        CliCommand::SetEq {
            preset: None,
            gains_db: Some(vec![-3, -1, 1, 4, 3]),
            persistence: hidpp::codec::equalizer::EqGainPersistence::Volatile,
        }
    );

    let eq_preset = parse_args(&["set-eq", "--preset", "fps", "--persistence=eeprom"]).unwrap();
    assert_eq!(
        eq_preset.command,
        CliCommand::SetEq {
            preset: Some(domain::HeadsetEqPreset::FpsFootsteps),
            gains_db: None,
            persistence: hidpp::codec::equalizer::EqGainPersistence::NonVolatileOnly,
        }
    );

    assert!(parse_args(&["set-eq", "--preset", "fps", "--persistence", "bogus"]).is_err());
    assert!(parse_args(&["get-eq", "--persistence", "ram"]).is_err());
    assert!(parse_args(&["set-eq", "--preset", "fps", "0,0,0,0,0"]).is_err());
    assert!(parse_args(&["set-eq", "--base", "#FFFFFF", "0,0,0,0,0"]).is_err());
    assert!(parse_args(&["set-auto-off", "300"]).is_err());
    assert!(parse_args(&["restore-backup", "--slot", "6"]).is_err());

    let get_out = run_cli_args(&["--mock", "get-eq", "--json"]);
    assert_eq!(get_out.exit_code, EXIT_OK);
    let get_json = parse_ok_json(&get_out.stdout);
    assert_eq!(
        get_json.get("band_count").and_then(JsonValue::as_i64),
        Some(5)
    );
    assert_eq!(
        get_json
            .get("capabilities")
            .and_then(|c| c.get("stored_as_gains"))
            .and_then(JsonValue::as_bool),
        Some(true)
    );
    assert!(get_json
        .get("ram_gains_db")
        .and_then(JsonValue::as_array)
        .is_some());
    assert!(get_json
        .get("eeprom_gains_db")
        .and_then(JsonValue::as_array)
        .is_some());

    let mut eq_backend = MockCliBackend::new_mock();
    let ram_out = execute_cli(
        &parse_args(&["set-eq", "1,2,3,4,5", "--persistence", "ram", "--json"]).unwrap(),
        &mut eq_backend,
    );
    assert_eq!(ram_out.exit_code, EXIT_OK);
    let after_ram = execute_cli(&parse_args(&["get-eq", "--json"]).unwrap(), &mut eq_backend);
    let after_ram_json = parse_ok_json(&after_ram.stdout);
    assert_eq!(
        after_ram_json
            .get("ram_gains_db")
            .and_then(JsonValue::as_array)
            .map(|arr| arr.iter().filter_map(JsonValue::as_i64).collect::<Vec<_>>()),
        Some(vec![1, 2, 3, 4, 5])
    );
    assert_eq!(
        after_ram_json
            .get("eeprom_gains_db")
            .and_then(JsonValue::as_array)
            .map(|arr| arr.iter().filter_map(JsonValue::as_i64).collect::<Vec<_>>()),
        Some(vec![0, 0, 0, 0, 0])
    );
    let ee_out = execute_cli(
        &parse_args(&[
            "set-eq",
            "-1,-2,-3,-4,-5",
            "--persistence",
            "eeprom",
            "--json",
        ])
        .unwrap(),
        &mut eq_backend,
    );
    assert_eq!(ee_out.exit_code, EXIT_OK);
    let after_ee = execute_cli(&parse_args(&["get-eq", "--json"]).unwrap(), &mut eq_backend);
    let after_ee_json = parse_ok_json(&after_ee.stdout);
    assert_eq!(
        after_ee_json
            .get("ram_gains_db")
            .and_then(JsonValue::as_array)
            .map(|arr| arr.iter().filter_map(JsonValue::as_i64).collect::<Vec<_>>()),
        Some(vec![1, 2, 3, 4, 5])
    );
    assert_eq!(
        after_ee_json
            .get("eeprom_gains_db")
            .and_then(JsonValue::as_array)
            .map(|arr| arr.iter().filter_map(JsonValue::as_i64).collect::<Vec<_>>()),
        Some(vec![-1, -2, -3, -4, -5])
    );

    let set_out = run_cli_args(&["--mock", "set-eq", "-2,0,2,4,2", "--json"]);
    assert_eq!(set_out.exit_code, EXIT_OK);
    let set_json = parse_ok_json(&set_out.stdout);
    assert_eq!(
        set_json
            .get("gains_db")
            .and_then(JsonValue::as_array)
            .map(|arr| arr.iter().filter_map(JsonValue::as_i64).collect::<Vec<_>>()),
        Some(vec![-2, 0, 2, 4, 2])
    );

    let preset_out = run_cli_args(&["--mock", "set-eq", "--preset", "voice", "--json"]);
    assert_eq!(preset_out.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&preset_out.stdout)
            .get("preset")
            .and_then(JsonValue::as_str),
        Some("voice_clarity")
    );

    let auto_off = run_cli_args(&["--mock", "set-auto-off", "30", "--json"]);
    assert_eq!(auto_off.exit_code, EXIT_OK);
    let ao_json = parse_ok_json(&auto_off.stdout);
    assert_eq!(ao_json.get("minutes").and_then(JsonValue::as_i64), Some(30));
    assert_eq!(
        ao_json.get("disabled").and_then(JsonValue::as_bool),
        Some(false)
    );

    let auto_never = run_cli_args(&["--mock", "set-auto-off", "never", "--json"]);
    assert_eq!(auto_never.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&auto_never.stdout)
            .get("disabled")
            .and_then(JsonValue::as_bool),
        Some(true)
    );

    let mut ro_hs =
        MockCliBackend::from_sessions("mock", vec![DeviceSession::new(read_only_mock_headset())]);
    ro_hs.clear_recorded_requests(0);
    let ro_eq = execute_cli(
        &parse_args(&["set-eq", "--preset", "bass", "--json"]).unwrap(),
        &mut ro_hs,
    );
    assert_eq!(ro_eq.exit_code, EXIT_RUNTIME);
    assert_eq!(ro_hs.recorded_requests(0).unwrap().len(), 0);

    let ro_ao = execute_cli(
        &parse_args(&["set-auto-off", "15", "--json"]).unwrap(),
        &mut ro_hs,
    );
    assert_eq!(ro_ao.exit_code, EXIT_RUNTIME);
    assert_eq!(ro_hs.recorded_requests(0).unwrap().len(), 0);

    let bad_count = run_cli_args(&["--mock", "set-eq", "0,1", "--json"]);
    assert_eq!(bad_count.exit_code, EXIT_USAGE);
}

#[test]
fn executes_backup_restore_and_portable_profile_export_import_cli() {
    let dir = std::env::temp_dir().join(format!("libreghub-cli-lot-b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let export_path = dir.join("mouse-profile.json");
    let export_str = export_path.display().to_string();

    let list_bkp = run_cli_args(&["--mock", "backups", "--json"]);
    assert_eq!(list_bkp.exit_code, EXIT_OK);
    let bkp_json = parse_ok_json(&list_bkp.stdout);
    assert_eq!(
        bkp_json
            .get("backups")
            .and_then(JsonValue::as_array)
            .map(<[JsonValue]>::len),
        Some(1)
    );

    let restore_out = run_cli_args(&[
        "--mock",
        "--device",
        "mouse",
        "restore-backup",
        "--slot",
        "1",
        "--json",
    ]);
    assert_eq!(restore_out.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&restore_out.stdout)
            .get("slot")
            .and_then(JsonValue::as_i64),
        Some(1)
    );

    let exp_out = run_cli_args(&[
        "--mock",
        "--device",
        "mouse",
        "export-profile",
        &export_str,
        "--json",
    ]);
    assert_eq!(exp_out.exit_code, EXIT_OK);
    assert!(export_path.is_file());

    let imp_out = run_cli_args(&[
        "--mock",
        "--device",
        "mouse",
        "import-profile",
        &export_str,
        "--json",
    ]);
    assert_eq!(imp_out.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&imp_out.stdout)
            .get("slot")
            .and_then(JsonValue::as_i64),
        Some(1)
    );

    let mut ro_mouse =
        MockCliBackend::from_sessions("mock", vec![DeviceSession::new(read_only_mock_mouse())]);
    ro_mouse.clear_recorded_requests(0);
    let ro_imp = execute_cli(
        &parse_args(&["import-profile", &export_str, "--json"]).unwrap(),
        &mut ro_mouse,
    );
    assert_eq!(ro_imp.exit_code, EXIT_RUNTIME);
    assert_eq!(ro_mouse.recorded_requests(0).unwrap().len(), 0);

    let ro_restore = execute_cli(
        &parse_args(&["restore-backup", "--slot", "1", "--json"]).unwrap(),
        &mut ro_mouse,
    );
    assert_eq!(ro_restore.exit_code, EXIT_RUNTIME);
    assert_eq!(ro_mouse.recorded_requests(0).unwrap().len(), 0);

    let mut writable_mouse = MockCliBackend::from_sessions(
        "mock",
        vec![DeviceSession::new(MockTransport::g_pro_x_lightspeed())],
    );
    assert!(matches!(
        writable_mouse.restore_backup(0, Some(0)),
        Err(domain::DomainError::Validation(_))
    ));

    let slot_zero = run_cli_args(&["--mock", "restore-backup", "--slot", "0", "--json"]);
    assert_eq!(slot_zero.exit_code, EXIT_USAGE);

    let auto_off_oob = run_cli_args(&["--mock", "set-auto-off", "256", "--json"]);
    assert_eq!(auto_off_oob.exit_code, EXIT_USAGE);

    let eq_gains_eq = run_cli_args(&["--mock", "set-eq", "--gains=-2,0,2,4,2", "--json"]);
    assert_eq!(eq_gains_eq.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&eq_gains_eq.stdout)
            .get("gains_db")
            .and_then(JsonValue::as_array)
            .map(|arr| arr.iter().filter_map(JsonValue::as_i64).collect::<Vec<_>>()),
        Some(vec![-2, 0, 2, 4, 2])
    );

    let mut kb_only = MockCliBackend::from_sessions(
        "mock",
        vec![DeviceSession::new(MockTransport::g915_x_lightspeed_tkl())],
    );
    kb_only.clear_recorded_requests(0);
    let cross_dev = execute_cli(
        &parse_args(&["import-profile", &export_str, "--json"]).unwrap(),
        &mut kb_only,
    );
    assert_eq!(cross_dev.exit_code, EXIT_RUNTIME);
    assert_eq!(kb_only.recorded_requests(0).unwrap().len(), 0);
    assert!(parse_err_json(&cross_dev.stdout).contains("targets device"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn executes_lot_d_button_gamemode_fn_inversion_and_themes_cli() {
    let parsed_btn = parse_args(&[
        "--device",
        "mouse",
        "set-button",
        "g5",
        "key:ctrl+c",
        "--macro",
        "key:0x04,delay:50,key-up:0x04",
        "--sector",
        "6",
    ])
    .expect("parse set-button");
    match parsed_btn.command {
        CliCommand::SetButton {
            control_id,
            action,
            macro_steps,
            macro_sector,
        } => {
            assert_eq!(control_id, 0x0056);
            assert_eq!(
                action,
                domain::ButtonAction::KeyCombo {
                    modifiers: 0x01,
                    usage: 0x06,
                }
            );
            assert_eq!(macro_sector, Some(6));
            assert_eq!(macro_steps.as_ref().map(Vec::len), Some(3));
        }
        other => panic!("unexpected command: {other:?}"),
    }

    for invalid in [
        &["set-button"][..],
        &["set-button", "g5", "bogus-action"][..],
        &["set-gamemode"][..],
        &["set-gamemode", "--disable", "win", "--enable-all"][..],
        &["set-fn-inversion", "maybe"][..],
        &["set-keys", "--theme"][..],
        &["set-keys", "--theme", "Raid", "--preset", "fps"][..],
        &["set-keys", "--theme", "Raid", "--base", "#101420"][..],
        &["set-keys", "--theme", "Raid", "--accent", "#38BDF8"][..],
    ] {
        assert_eq!(
            run_cli_args(invalid).exit_code,
            EXIT_USAGE,
            "expected exit 2 for {invalid:?}"
        );
    }

    let btn_out = run_cli_args(&[
        "--mock",
        "--device",
        "mouse",
        "set-button",
        "g4",
        "media:play",
        "--json",
    ]);
    assert_eq!(btn_out.exit_code, EXIT_OK, "{}", btn_out.stdout);
    let btn_json = parse_ok_json(&btn_out.stdout);
    assert_eq!(
        btn_json.get("command").and_then(JsonValue::as_str),
        Some("set-button")
    );

    let gm_out = run_cli_args(&[
        "--mock",
        "--device",
        "keyboard",
        "set-gamemode",
        "--disable",
        "win,menu,caps",
        "--json",
    ]);
    assert_eq!(gm_out.exit_code, EXIT_OK, "{}", gm_out.stdout);
    assert_eq!(
        parse_ok_json(&gm_out.stdout)
            .get("enabled")
            .and_then(JsonValue::as_bool),
        Some(true)
    );

    let gm_reset = run_cli_args(&[
        "--mock",
        "--device",
        "keyboard",
        "set-gamemode",
        "--enable-all",
        "--json",
    ]);
    assert_eq!(gm_reset.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&gm_reset.stdout)
            .get("enabled")
            .and_then(JsonValue::as_bool),
        Some(false)
    );

    let fn_set = run_cli_args(&[
        "--mock",
        "--device",
        "keyboard",
        "set-fn-inversion",
        "on",
        "--json",
    ]);
    assert_eq!(fn_set.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&fn_set.stdout)
            .get("inverted")
            .and_then(JsonValue::as_bool),
        Some(true)
    );

    let list_json = parse_ok_json(&run_cli_args(&["--mock", "list", "--json"]).stdout);
    let devices = list_json
        .get("devices")
        .and_then(JsonValue::as_array)
        .unwrap();
    assert_eq!(
        devices[1].get("fn_inversion").and_then(JsonValue::as_bool),
        Some(false)
    );

    let theme_path = std::env::temp_dir().join(format!(
        "libreghub-cli-lot-d-themes-{}.json",
        std::process::id()
    ));
    let mut backend = MockCliBackend::new_mock();
    backend.set_per_key_theme_store(data::FilePerKeyThemeStore::new(&theme_path));

    let save_out = execute_cli(
        &parse_args(&[
            "--device",
            "keyboard",
            "set-keys",
            "W=#38BDF8",
            "A=#34D399",
            "--save-theme",
            "Raid",
            "--json",
        ])
        .unwrap(),
        &mut backend,
    );
    assert_eq!(save_out.exit_code, EXIT_OK, "{}", save_out.stdout);

    let themes_out = execute_cli(
        &parse_args(&["list-themes", "--json"]).unwrap(),
        &mut backend,
    );
    assert_eq!(themes_out.exit_code, EXIT_OK);
    assert!(themes_out.stdout.contains("Raid"));

    let load_out = execute_cli(
        &parse_args(&[
            "--device", "keyboard", "set-keys", "--theme", "raid", "--json",
        ])
        .unwrap(),
        &mut backend,
    );
    assert_eq!(load_out.exit_code, EXIT_OK, "{}", load_out.stdout);
    assert_eq!(
        parse_ok_json(&load_out.stdout)
            .get("key_count")
            .and_then(JsonValue::as_i64),
        Some(2)
    );
    let _ = std::fs::remove_file(&theme_path);

    let mut ro_kb =
        MockCliBackend::from_sessions("mock", vec![DeviceSession::new(read_only_mock_keyboard())]);
    ro_kb.clear_recorded_requests(0);
    for argv in [
        &["set-gamemode", "--disable", "win", "--json"][..],
        &["set-fn-inversion", "on", "--json"][..],
        &["set-button", "g5", "dpi-shift", "--json"][..],
    ] {
        let out = execute_cli(&parse_args(argv).unwrap(), &mut ro_kb);
        assert_eq!(out.exit_code, EXIT_RUNTIME, "expected exit 1 for {argv:?}");
        assert_eq!(ro_kb.recorded_requests(0).unwrap().len(), 0);
    }

    let mut macro_ptr_backend = MockCliBackend::new_mock();
    let ptr_out = execute_cli(
        &parse_args(&[
            "--device",
            "mouse",
            "set-button",
            "g5",
            "macro:6:0",
            "--json",
        ])
        .unwrap(),
        &mut macro_ptr_backend,
    );
    assert_eq!(ptr_out.exit_code, EXIT_OK, "{}", ptr_out.stdout);

    let mut restore_backend = MockCliBackend::new_mock();
    let macro_btn = execute_cli(
        &parse_args(&[
            "--device",
            "mouse",
            "set-button",
            "g5",
            "dpi-shift",
            "--macro",
            "key:0x04,delay:50,key-up:0x04",
            "--json",
        ])
        .unwrap(),
        &mut restore_backend,
    );
    assert_eq!(macro_btn.exit_code, EXIT_OK, "{}", macro_btn.stdout);
    let restore_out = execute_cli(
        &parse_args(&["--device", "mouse", "restore-backup", "--json"]).unwrap(),
        &mut restore_backend,
    );
    assert_eq!(restore_out.exit_code, EXIT_OK, "{}", restore_out.stdout);
    assert_ne!(
        parse_ok_json(&restore_out.stdout)
            .get("slot")
            .and_then(JsonValue::as_i64),
        Some(7),
        "restore-backup without --slot must skip macro sector backups"
    );
}

#[test]
fn lot_e_cli_sync_rgb_set_battery_alert_and_daemon_once() {
    let mut backend = MockCliBackend::new_mock();

    let sync_out = execute_cli(
        &parse_args(&[
            "sync-rgb",
            "#38BDF8",
            "--mode",
            "solid",
            "--brightness",
            "80",
            "--json",
        ])
        .unwrap(),
        &mut backend,
    );
    assert_eq!(sync_out.exit_code, EXIT_OK, "{}", sync_out.stdout);
    let sync_json = parse_ok_json(&sync_out.stdout);
    assert_eq!(
        sync_json.get("command").and_then(JsonValue::as_str),
        Some("sync-rgb")
    );
    assert_eq!(sync_json.get("synced").and_then(JsonValue::as_i64), Some(1));
    assert_eq!(
        sync_json.get("skipped").and_then(JsonValue::as_i64),
        Some(2)
    );
    assert_eq!(sync_json.get("failed").and_then(JsonValue::as_i64), Some(0));

    let prefs_path =
        std::env::temp_dir().join(format!("libreghub-cli-prefs-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&prefs_path);
    backend.set_preferences_store(data::FilePreferencesStore::new(&prefs_path));
    let alert_out = execute_cli(
        &parse_args(&["set-battery-alert", "20", "--json"]).unwrap(),
        &mut backend,
    );
    assert_eq!(alert_out.exit_code, EXIT_OK, "{}", alert_out.stdout);
    let alert_json = parse_ok_json(&alert_out.stdout);
    assert_eq!(
        alert_json.get("enabled").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(
        alert_json
            .get("threshold_percent")
            .and_then(JsonValue::as_i64),
        Some(20)
    );
    assert_eq!(
        alert_json.get("persisted").and_then(JsonValue::as_bool),
        Some(true)
    );
    let loaded = data::FilePreferencesStore::new(&prefs_path).load().unwrap();
    assert_eq!(loaded.battery_alert.threshold_percent, 20);
    let _ = std::fs::remove_file(&prefs_path);

    let off_out = execute_cli(
        &parse_args(&["set-battery-alert", "off", "--json"]).unwrap(),
        &mut backend,
    );
    assert_eq!(off_out.exit_code, EXIT_OK, "{}", off_out.stdout);
    assert_eq!(
        parse_ok_json(&off_out.stdout)
            .get("enabled")
            .and_then(JsonValue::as_bool),
        Some(false)
    );

    assert!(parse_args(&["set-battery-alert", "4"]).is_err());
    assert!(parse_args(&["set-battery-alert", "51"]).is_err());
    assert!(parse_args(&["daemon"]).is_err());

    let daemon_out = execute_cli(
        &parse_args(&["daemon", "--once", "--mock", "--json"]).unwrap(),
        &mut backend,
    );
    assert_eq!(daemon_out.exit_code, EXIT_OK, "{}", daemon_out.stdout);
    let daemon_json = parse_ok_json(&daemon_out.stdout);
    assert_eq!(
        daemon_json.get("command").and_then(JsonValue::as_str),
        Some("daemon")
    );
    assert_eq!(
        daemon_json
            .get("devices_checked")
            .and_then(JsonValue::as_i64),
        Some(3)
    );
    assert_eq!(
        daemon_json
            .get("alerts_emitted")
            .and_then(JsonValue::as_i64),
        Some(0)
    );

    let mut ro_backend =
        MockCliBackend::from_sessions("mock", vec![DeviceSession::new(read_only_mock_keyboard())]);
    ro_backend.clear_recorded_requests(0);
    let ro_sync = execute_cli(
        &parse_args(&["sync-rgb", "#FF0000", "--json"]).unwrap(),
        &mut ro_backend,
    );
    assert_eq!(ro_sync.exit_code, EXIT_RUNTIME);
    assert_eq!(ro_backend.recorded_requests(0).unwrap().len(), 0);
}

#[test]
fn cli_daemon_once_evaluates_auto_switch_skips_read_only_and_gates_virtual_mode() {
    use domain::{AppProfileRule, AutoSwitchConfig, DpiStage};

    let mut config = AutoSwitchConfig::default();
    config
        .upsert_rule(
            AppProfileRule::new(
                "cs2-all",
                "cs2.exe",
                "CS2",
                "*",
                None,
                Some(DpiStage::symmetric(0, 1200).unwrap()),
                Some(PollingRate::Hz2000),
                None,
                true,
            )
            .unwrap(),
        )
        .unwrap();

    let mut backend = MockCliBackend::from_sessions(
        "virtual",
        vec![
            DeviceSession::new(MockTransport::g_pro_x_lightspeed()),
            DeviceSession::new(read_only_mock_mouse()),
        ],
    );
    backend.set_auto_switch_config(config);
    backend.set_foreground_process_override(Some("C:\\Games\\CS2.EXE".to_string()));
    backend.clear_recorded_requests(0);
    backend.clear_recorded_requests(1);

    let out = execute_cli(
        &parse_args(&["daemon", "--once", "--json"]).unwrap(),
        &mut backend,
    );
    assert_eq!(out.exit_code, EXIT_OK, "{}", out.stdout);
    let json = parse_ok_json(&out.stdout);
    assert_eq!(
        json.get("mode").and_then(JsonValue::as_str),
        Some("virtual")
    );
    assert_eq!(
        json.get("foreground_app").and_then(JsonValue::as_str),
        Some("cs2.exe")
    );
    assert_eq!(
        json.get("auto_switch_applied").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(backend.list_devices()[0].dpi.map(|d| d.x), Some(1200));
    assert_eq!(
        backend.list_devices()[0].polling_rate,
        Some(PollingRate::Hz2000)
    );
    let ro_non_battery_writes = backend
        .recorded_requests(1)
        .unwrap()
        .iter()
        .filter(|pkt| {
            let ro_session = backend.session(1).unwrap();
            let is_dpi = ro_session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some_and(|i| pkt.feature_index() == i)
                || ro_session
                    .features()
                    .index_of(FeatureId::ADJUSTABLE_DPI)
                    .is_some_and(|i| pkt.feature_index() == i);
            let is_poll = ro_session
                .features()
                .index_of(FeatureId::EXTENDED_REPORT_RATE)
                .is_some_and(|i| pkt.feature_index() == i)
                || ro_session
                    .features()
                    .index_of(FeatureId::REPORT_RATE)
                    .is_some_and(|i| pkt.feature_index() == i);
            is_dpi || is_poll
        })
        .count();
    assert_eq!(ro_non_battery_writes, 0);

    let mut non_matching =
        MockCliBackend::from_sessions("virtual", vec![DeviceSession::new(read_only_mock_mouse())]);
    let mut ro_config = AutoSwitchConfig::default();
    ro_config
        .upsert_rule(
            AppProfileRule::new(
                "ro-only",
                "cs2.exe",
                "CS2 RO",
                "*",
                None,
                Some(DpiStage::symmetric(0, 1600).unwrap()),
                None,
                None,
                true,
            )
            .unwrap(),
        )
        .unwrap();
    non_matching.set_auto_switch_config(ro_config);
    non_matching.set_foreground_process_override(Some("cs2.exe".to_string()));
    non_matching.clear_recorded_requests(0);
    let ro_out = execute_cli(
        &parse_args(&["daemon", "--once", "--json"]).unwrap(),
        &mut non_matching,
    );
    assert_eq!(ro_out.exit_code, EXIT_OK);
    let ro_json = parse_ok_json(&ro_out.stdout);
    assert_eq!(
        ro_json
            .get("auto_switch_applied")
            .and_then(JsonValue::as_bool),
        Some(false)
    );
    let ro_dpi_tx = non_matching
        .recorded_requests(0)
        .unwrap()
        .iter()
        .filter(|pkt| {
            let s = non_matching.session(0).unwrap();
            s.features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some_and(|i| pkt.feature_index() == i)
                || s.features()
                    .index_of(FeatureId::ADJUSTABLE_DPI)
                    .is_some_and(|i| pkt.feature_index() == i)
        })
        .count();
    assert_eq!(ro_dpi_tx, 0);
}

#[test]
fn parse_sync_rgb_rejects_conflicting_modes_and_unexpected_positionals() {
    for invalid in [
        vec!["sync-rgb", "cycle", "--mode", "solid"],
        vec!["sync-rgb", "cycle", "--mode", "breathing"],
        vec!["sync-rgb", "cycle", "--mode", "off"],
        vec!["sync-rgb", "off", "--mode", "cycle"],
        vec!["sync-rgb", "off", "--mode", "solid"],
        vec!["sync-rgb", "bogus", "--mode", "off"],
        vec!["sync-rgb", "#FF0000", "--mode", "off"],
        vec!["sync-rgb", "bogus", "--mode", "cycle"],
        vec!["sync-rgb", "#FF0000", "--mode", "cycle"],
    ] {
        assert!(
            parse_args(&invalid).is_err(),
            "expected parse error for {:?}",
            invalid
        );
    }

    assert_eq!(
        run_cli_args(&["sync-rgb", "bogus", "--mode", "off"]).exit_code,
        EXIT_USAGE
    );
    assert_eq!(
        run_cli_args(&["sync-rgb", "bogus", "--mode", "cycle"]).exit_code,
        EXIT_USAGE
    );
    assert_eq!(
        run_cli_args(&["sync-rgb", "cycle", "--mode", "solid"]).exit_code,
        EXIT_USAGE
    );
}

#[test]
fn check_update_and_bug_report_path_safety_work_offline() {
    let parsed = parse_args(&["check-update", "--mock", "--json"]).expect("parse check-update");
    assert_eq!(parsed.command, CliCommand::CheckUpdate);

    for invalid in [
        &["check-update", "extra"][..],
        &["check-update", "--device", "mouse"][..],
        &["check-update", "--lod", "low"][..],
    ] {
        assert_eq!(
            run_cli_args(invalid).exit_code,
            EXIT_USAGE,
            "expected exit 2 for {invalid:?}"
        );
    }

    let ok_out = run_cli_args(&["check-update", "--mock", "--json"]);
    assert_eq!(ok_out.exit_code, EXIT_OK, "{}", ok_out.stdout);
    let json = parse_ok_json(&ok_out.stdout);
    assert_eq!(
        json.get("command").and_then(JsonValue::as_str),
        Some("check-update")
    );
    assert_eq!(
        json.get("current").and_then(JsonValue::as_str),
        Some(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        json.get("update_available").and_then(JsonValue::as_bool),
        Some(false)
    );

    let avail = app::MockUpdateChecker::update_available(
        "v99.0.0",
        "https://github.com/mosmb/LibreGHub/releases/tag/v99.0.0",
    );
    let avail_out = app::run_check_update_with(&parsed, &avail);
    assert_eq!(avail_out.exit_code, EXIT_OK);
    let avail_json = parse_ok_json(&avail_out.stdout);
    assert_eq!(
        avail_json.get("status").and_then(JsonValue::as_str),
        Some("update_available")
    );
    assert_eq!(
        avail_json.get("release_url").and_then(JsonValue::as_str),
        Some("https://github.com/mosmb/LibreGHub/releases/tag/v99.0.0")
    );

    let spoofed = app::MockUpdateChecker::update_available(
        "v99.0.0",
        "https://evil.example/mosmb/LibreGHub/releases/tag/v99.0.0",
    );
    let spoof_out = app::run_check_update_with(&parsed, &spoofed);
    assert_eq!(spoof_out.exit_code, EXIT_RUNTIME);

    assert!(app::write_bug_report_atomic(std::path::Path::new(""), "x").is_err());
    assert!(app::write_bug_report_atomic(std::path::Path::new("../escape.md"), "x").is_err());
    assert!(app::write_bug_report_atomic(std::path::Path::new("dir/"), "x").is_err());

    let dir = std::env::temp_dir().join(format!("libreghub-bug-report-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let target = dir.join("report.md");
    app::write_bug_report_atomic(&target, "hello report").expect("atomic write");
    assert_eq!(
        std::fs::read_to_string(&target).expect("read report"),
        "hello report"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_wave2_parity_commands_json_and_usage_errors() {
    let profiles = run_cli_args(&["--mock", "--json", "profiles"]);
    assert_eq!(profiles.exit_code, EXIT_OK);
    let p_json = parse_ok_json(&profiles.stdout);
    assert!(p_json.get("count").and_then(JsonValue::as_i64).unwrap_or(0) >= 3);

    let applied = run_cli_args(&["--mock", "--json", "apply-profile", "fps-pro"]);
    assert_eq!(applied.exit_code, EXIT_OK);
    let a_json = parse_ok_json(&applied.stdout);
    assert_eq!(
        a_json.get("dpi_applied").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(
        a_json
            .get("smart_shift_applied")
            .and_then(JsonValue::as_bool),
        Some(true)
    );

    let copied = run_cli_args(&["--mock", "--json", "copy-to-onboard", "fps-pro", "1"]);
    assert_eq!(copied.exit_code, EXIT_OK);
    let c_json = parse_ok_json(&copied.stdout);
    assert_eq!(c_json.get("slot").and_then(JsonValue::as_i64), Some(1));
    assert_eq!(
        c_json.get("backup_slot").and_then(JsonValue::as_i64),
        Some(1)
    );
    assert_eq!(
        c_json.get("verified_name").and_then(JsonValue::as_str),
        Some("Onboard Slot 1")
    );

    let angle = run_cli_args(&["--mock", "--json", "set-angle-snapping", "on"]);
    assert_eq!(angle.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&angle.stdout)
            .get("enabled")
            .and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(
        run_cli_args(&["--mock", "--json", "set-angle-snapping", "maybe"]).exit_code,
        EXIT_USAGE
    );

    let ss = run_cli_args(&[
        "--mock",
        "--json",
        "set-smartshift",
        "freespin",
        "--threshold",
        "24",
    ]);
    assert_eq!(ss.exit_code, EXIT_OK);
    let ss_json = parse_ok_json(&ss.stdout);
    assert_eq!(
        ss_json.get("mode").and_then(JsonValue::as_str),
        Some("free_spin")
    );
    assert_eq!(
        ss_json.get("threshold").and_then(JsonValue::as_i64),
        Some(24)
    );
    assert_eq!(
        run_cli_args(&[
            "--mock",
            "--json",
            "set-smartshift",
            "ratchet",
            "--threshold",
            "0"
        ])
        .exit_code,
        EXIT_USAGE
    );

    let wave = run_cli_args(&["--mock", "--json", "set-rgb", "wave", "--zone", "0"]);
    assert_eq!(wave.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&wave.stdout)
            .get("effect")
            .and_then(JsonValue::as_str),
        Some("wave")
    );
    assert_eq!(
        run_cli_args(&[
            "--mock",
            "--json",
            "set-rgb",
            "starlight",
            "#FFEEAA",
            "--sky",
            "#001122",
            "--zone",
            "1",
        ])
        .exit_code,
        EXIT_OK
    );
    assert_eq!(
        run_cli_args(&["--mock", "--json", "set-rgb", "ripple", "#38BDF8"]).exit_code,
        EXIT_OK
    );
    assert_eq!(
        run_cli_args(&["--mock", "--json", "set-rgb", "screen-sampler"]).exit_code,
        EXIT_OK
    );
    assert_eq!(
        run_cli_args(&["--mock", "--json", "set-rgb", "audio-viz"]).exit_code,
        EXIT_OK
    );

    let dir = std::env::temp_dir().join(format!("libreghub-apo-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    for (target, file) in [
        ("apo", "dsp.txt"),
        ("pipewire", "filter-chain.conf"),
        ("coreaudio", "au.json"),
    ] {
        let out_path = dir.join(file);
        let out_str = out_path.to_string_lossy().to_string();
        let res = run_cli_args(&[
            "--mock",
            "--json",
            "export-apo",
            "broadcaster",
            "--out",
            &out_str,
            "--target",
            target,
        ]);
        assert_eq!(res.exit_code, EXIT_OK, "export-apo failed for {target}");
        assert!(out_path.is_file());
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        run_cli_args(&["--mock", "--json", "export-apo", "broadcaster"]).exit_code,
        EXIT_USAGE
    );

    let est = run_cli_args(&["--mock", "--json", "battery-estimate"]);
    assert_eq!(est.exit_code, EXIT_OK);
    let est_json = parse_ok_json(&est.stdout);
    let devs = est_json
        .get("devices")
        .and_then(JsonValue::as_array)
        .expect("devices array");
    assert!(!devs.is_empty());
}

#[test]
fn cli_wave2_targeting_read_only_and_strict_flag_validation() {
    let apply_kb = run_cli_args(&["--mock", "--json", "apply-profile", "wave-cyan"]);
    assert_eq!(apply_kb.exit_code, EXIT_OK, "{}", apply_kb.stdout);
    let apply_kb_json = parse_ok_json(&apply_kb.stdout);
    assert_eq!(
        apply_kb_json.get("device_id").and_then(JsonValue::as_str),
        Some("g915-x-lightspeed-tkl")
    );
    assert_eq!(
        apply_kb_json
            .get("zones_applied")
            .and_then(JsonValue::as_i64),
        Some(1)
    );

    let copy_kb_ro = run_cli_args(&["--mock", "--json", "copy-to-onboard", "wave-cyan", "1"]);
    assert_eq!(copy_kb_ro.exit_code, EXIT_RUNTIME, "{}", copy_kb_ro.stdout);
    assert!(
        copy_kb_ro.stdout.contains("g915-x-lightspeed-tkl")
            || copy_kb_ro.stdout.contains("read-only")
            || copy_kb_ro.stdout.contains("format")
            || copy_kb_ro.stdout.contains("onboard"),
        "expected keyboard target error, got: {}",
        copy_kb_ro.stdout
    );

    let mut mismatch_backend = MockCliBackend::new_mock();
    mismatch_backend.clear_recorded_requests(1);
    let mismatch = execute_cli(
        &parse_args(&[
            "--device",
            "keyboard",
            "copy-to-onboard",
            "fps-pro",
            "1",
            "--json",
        ])
        .unwrap(),
        &mut mismatch_backend,
    );
    assert_eq!(mismatch.exit_code, EXIT_RUNTIME, "{}", mismatch.stdout);
    assert_eq!(mismatch_backend.recorded_requests(1).unwrap().len(), 0);

    let mut copy_backend = MockCliBackend::new_mock();
    let active_before = copy_backend.list_devices()[0].active_profile_slot;
    let copy_slot2 = execute_cli(
        &parse_args(&["--json", "copy-to-onboard", "fps-pro", "2"]).unwrap(),
        &mut copy_backend,
    );
    assert_eq!(copy_slot2.exit_code, EXIT_OK, "{}", copy_slot2.stdout);
    assert_eq!(
        copy_backend.list_devices()[0].active_profile_slot,
        active_before
    );

    let mut two_rgb = MockCliBackend::from_sessions(
        "mock",
        vec![
            DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()),
            DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()),
        ],
    );
    let ambig = execute_cli(
        &parse_args(&["--json", "set-rgb", "wave"]).unwrap(),
        &mut two_rgb,
    );
    assert_eq!(ambig.exit_code, EXIT_RUNTIME, "{}", ambig.stdout);

    let mut ro_kb =
        MockCliBackend::from_sessions("mock", vec![DeviceSession::new(read_only_mock_keyboard())]);
    for argv in [
        &["--json", "set-rgb", "screen-sampler"][..],
        &["--json", "set-rgb", "audio-viz"][..],
    ] {
        let out = execute_cli(&parse_args(argv).unwrap(), &mut ro_kb);
        assert_eq!(out.exit_code, EXIT_RUNTIME, "expected exit 1 for {argv:?}");
    }

    let mut no_rgb = MockCliBackend::from_sessions(
        "mock",
        vec![DeviceSession::new(MockTransport::g_pro_x_lightspeed())],
    );
    for argv in [
        &["--json", "set-rgb", "screen-sampler"][..],
        &["--json", "set-rgb", "audio-viz"][..],
    ] {
        let out = execute_cli(&parse_args(argv).unwrap(), &mut no_rgb);
        assert_eq!(out.exit_code, EXIT_RUNTIME, "expected exit 1 for {argv:?}");
    }

    let extra_positionals: &[&[&str]] = &[
        &["set-rgb", "wave", "foo"],
        &["set-rgb", "screen-sampler", "bogus"],
        &["set-rgb", "audio-viz", "bogus"],
        &["set-rgb", "starlight", "#FFF", "extra"],
        &["set-rgb", "ripple", "#FFF", "extra"],
    ];
    for &argv in extra_positionals {
        let out = run_cli_args(argv);
        assert_eq!(
            out.exit_code, EXIT_USAGE,
            "expected EXIT_USAGE for {argv:?}, got {}: {}",
            out.exit_code, out.stderr
        );
    }

    let invalid_flags: &[&[&str]] = &[
        &["profiles", "--threshold", "5"],
        &["profiles", "--lod", "low"],
        &["profiles", "--out", "a.txt"],
        &["apply-profile", "fps-pro", "--threshold", "5"],
        &["apply-profile", "fps-pro", "--out", "a.txt"],
        &["copy-to-onboard", "fps-pro", "1", "--slot", "2"],
        &["copy-to-onboard", "fps-pro", "1", "--target", "apo"],
        &["set-angle-snapping", "on", "--threshold", "5"],
        &["set-angle-snapping", "on", "--direction", "left-to-right"],
        &["set-smartshift", "ratchet", "--out", "a.txt"],
        &["set-smartshift", "ratchet", "--sky", "#000000"],
        &[
            "export-apo",
            "broadcaster",
            "--out",
            "a.txt",
            "--threshold",
            "5",
        ],
        &[
            "export-apo",
            "broadcaster",
            "--out",
            "a.txt",
            "--brightness",
            "50",
        ],
        &["battery-estimate", "--threshold", "5"],
        &["battery-estimate", "--target", "apo"],
        &["list", "--threshold", "5"],
        &["battery", "--direction", "left-to-right"],
        &["set-dpi", "800", "--sky", "#000000"],
        &["set-polling", "1000", "--out", "a.txt"],
        &["set-profile", "1", "--target", "apo"],
        &[
            "set-rgb",
            "static",
            "#FFFFFF",
            "--direction",
            "left-to-right",
        ],
        &["set-rgb", "static", "#FFFFFF", "--sky", "#001122"],
        &["set-rgb", "wave", "--sky", "#001122"],
        &[
            "set-rgb",
            "ripple",
            "#FFFFFF",
            "--direction",
            "left-to-right",
        ],
        &["set-rgb", "screen-sampler", "--period", "500"],
        &["set-rgb", "audio-viz", "--period", "500"],
        &["set-sidetone", "50", "--threshold", "5"],
        &["set-eq", "--preset", "fps", "--target", "apo"],
        &["sync-rgb", "#FFFFFF", "--out", "a.txt"],
        &["daemon", "--once", "--direction", "left-to-right"],
    ];
    for &argv in invalid_flags {
        let out = run_cli_args(argv);
        assert_eq!(
            out.exit_code, EXIT_USAGE,
            "expected EXIT_USAGE for {argv:?}, got {}: {}",
            out.exit_code, out.stderr
        );
    }
}

#[test]
fn cli_daemon_once_executes_full_payload_auto_switch_and_skips_read_only() {
    use domain::{
        AppProfileRule, AutoSwitchConfig, CustomPerKeyTheme, HeadsetEqPreset, KeyLedColor,
        RgbColor, SoftwareProfile,
    };

    let theme_path = std::env::temp_dir().join(format!(
        "libreghub-cli-daemon-full-themes-{}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&theme_path);
    let mut theme_store = data::FilePerKeyThemeStore::new(&theme_path);
    theme_store
        .upsert_theme(
            CustomPerKeyTheme::new(
                "cs2-theme".to_string(),
                vec![KeyLedColor::new(0x1A, RgbColor::new(0xFF, 0x00, 0x00)).unwrap()],
            )
            .unwrap(),
        )
        .unwrap();

    let mut sw_mouse = SoftwareProfile::new("sw-fps", "g-pro-x-lightspeed", "SW FPS").unwrap();
    sw_mouse.angle_snapping = Some(true);

    let mut config = AutoSwitchConfig::default();
    let mut mouse_rule = AppProfileRule::for_software_profile(
        "r-mouse",
        "cs2.exe",
        "CS2 Mouse",
        "g-pro-x-lightspeed",
        "sw-fps",
        true,
    )
    .unwrap();
    mouse_rule.target_software_profile_id = Some("sw-fps".into());
    config.upsert_rule(mouse_rule).unwrap();

    let mut kb_rule = AppProfileRule::for_software_profile(
        "r-kb",
        "cs2.exe",
        "CS2 KB",
        "g915-x-lightspeed-tkl",
        "unused",
        true,
    )
    .unwrap();
    kb_rule.target_software_profile_id = None;
    kb_rule.target_per_key_theme = Some("cs2-theme".into());
    kb_rule.target_game_mode = Some(true);
    config.upsert_rule(kb_rule).unwrap();

    let mut hs_rule = AppProfileRule::for_software_profile(
        "r-hs",
        "cs2.exe",
        "CS2 HS",
        "g-pro-x-headset",
        "unused",
        true,
    )
    .unwrap();
    hs_rule.target_software_profile_id = None;
    hs_rule.target_eq_preset = Some(HeadsetEqPreset::FpsFootsteps);
    config.upsert_rule(hs_rule).unwrap();

    let mut backend = MockCliBackend::from_sessions(
        "virtual",
        vec![
            DeviceSession::new(MockTransport::g_pro_x_lightspeed()),
            DeviceSession::new(MockTransport::g915_x_lightspeed_tkl()),
            DeviceSession::new(MockTransport::g_pro_x_headset()),
        ],
    );
    backend.set_theme_store(theme_store);
    backend.set_auto_switch_config(config);
    backend.set_software_profiles(vec![sw_mouse]);
    backend.set_foreground_process_override(Some("cs2.exe".into()));

    let out = execute_cli(
        &parse_args(&["daemon", "--once", "--json"]).unwrap(),
        &mut backend,
    );
    let _ = std::fs::remove_file(&theme_path);
    assert_eq!(out.exit_code, EXIT_OK, "{}", out.stdout);
    let json = parse_ok_json(&out.stdout);
    assert_eq!(
        json.get("auto_switch_applied").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert!(
        backend
            .session(0)
            .unwrap()
            .transport()
            .state()
            .angle_snapping
    );
    assert!(
        !backend
            .session(1)
            .unwrap()
            .transport()
            .state()
            .per_key_leds
            .is_empty(),
        "expected per-key theme applied on keyboard"
    );
    assert!(
        !backend
            .session(1)
            .unwrap()
            .transport()
            .state()
            .disabled_key_usages
            .is_empty()
            || backend
                .session(1)
                .unwrap()
                .transport()
                .state()
                .disable_keys_mask
                != 0,
        "expected game mode enabled on keyboard"
    );
    let hs_eq = backend
        .session(2)
        .unwrap()
        .transport()
        .state()
        .headset_eq
        .as_ref()
        .expect("headset EQ state");
    assert_eq!(
        hs_eq.gains_db,
        HeadsetEqPreset::FpsFootsteps.gains_for(&hs_eq.info),
        "expected headset EQ preset applied"
    );

    let mut ro_backend =
        MockCliBackend::from_sessions("virtual", vec![DeviceSession::new(read_only_mock_mouse())]);
    let mut ro_cfg = AutoSwitchConfig::default();
    let ro_rule =
        AppProfileRule::for_software_profile("r-ro", "cs2.exe", "CS2 RO", "*", "sw-fps", true)
            .unwrap();
    ro_cfg.upsert_rule(ro_rule).unwrap();
    ro_backend.set_auto_switch_config(ro_cfg);
    ro_backend.set_software_profiles(vec![SoftwareProfile::new(
        "sw-fps",
        "g-pro-x-lightspeed",
        "SW FPS",
    )
    .unwrap()]);
    ro_backend.set_foreground_process_override(Some("cs2.exe".into()));
    ro_backend.clear_recorded_requests(0);
    let ro_out = execute_cli(
        &parse_args(&["daemon", "--once", "--json"]).unwrap(),
        &mut ro_backend,
    );
    assert_eq!(ro_out.exit_code, EXIT_OK);
    assert_eq!(
        parse_ok_json(&ro_out.stdout)
            .get("auto_switch_applied")
            .and_then(JsonValue::as_bool),
        Some(false)
    );
    assert!(ro_backend.recorded_requests(0).unwrap().iter().all(|pkt| {
        let s = ro_backend.session(0).unwrap();
        s.features()
            .index_of(FeatureId::ANGLE_SNAPPING)
            .is_none_or(|i| pkt.feature_index() != i)
    }));
}
