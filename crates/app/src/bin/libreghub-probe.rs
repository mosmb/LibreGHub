//! Strictly read-only diagnostic CLI for inspecting Logitech HID++ 2.0 devices.
//!
//! Never emits any write command, never flashes firmware, and never prints device
//! serial numbers or host usernames.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use app::bug_report::{
    collect_live_bug_report, collect_mock_bug_report, format_bug_report_json,
    format_bug_report_markdown, host_redaction_secrets, write_bug_report_atomic,
};
use app::selftest::{run_wire_self_test, SelfTestReport};
use data::{serialize_json, JsonValue};
use domain::{PollingRate, SidetoneLevel};
use hid_windows::{redact_sensitive_text, sanitize_device_label, NativeHidTransport};
use hidpp::{
    codec::{
        auto_power_off::MIN_AUTO_POWER_OFF_VERSION, disable_keys::GameModeCapabilities,
        equalizer::EqCapabilities,
    },
    DeviceSession, FeatureId, FeatureSafetyPolicy, HidTransport, MockTransport,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeFeature {
    index: u8,
    id_hex: String,
    version: u8,
    known_readable: bool,
    known_writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeOnboardProfiles {
    memory_model_id: u8,
    profile_format_id: u8,
    writable_format: bool,
    profile_count: u8,
    sector_count: u8,
    sector_size: u16,
    mode: Option<String>,
    active_profile_sector: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeLightingZone {
    zone_id: u8,
    location_hex: String,
    effect_ids_hex: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeHeadsetEq {
    band_count: u8,
    db_min: i8,
    db_max: i8,
    capabilities: EqCapabilities,
    frequencies_hz: Vec<u16>,
    ram_gains_db: Option<Vec<i8>>,
    eeprom_gains_db: Option<Vec<i8>>,
    gains_db: Vec<i8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeGameMode {
    mode: String,
    supported_mask_hex: Option<String>,
    max_disabled: Option<u8>,
    disabled_mask_hex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeFnInversion {
    feature_id: String,
    inverted: bool,
    default_inverted: Option<bool>,
    host_index: Option<u8>,
    capabilities_hex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeDevice {
    name: String,
    device_kind: String,
    usb_id: String,
    model_id_hex: Option<String>,
    transport_flags_hex: Option<String>,
    interface_label: String,
    has_sibling_short: bool,
    device_index_hex: String,
    protocol_version: Option<String>,
    battery_percent: Option<u8>,
    charging_state: Option<String>,
    battery_feature: Option<String>,
    current_dpi_x: Option<u16>,
    current_dpi_y: Option<u16>,
    dpi_independent_y: Option<bool>,
    dpi_supports_lod: Option<bool>,
    dpi_supported_summary: Option<String>,
    polling_rate_hz: Option<u16>,
    supported_polling_rates_hz: Vec<u16>,
    onboard_profiles: Option<ProbeOnboardProfiles>,
    lighting_zones: Vec<ProbeLightingZone>,
    sidetone_percent: Option<u8>,
    headset_eq: Option<ProbeHeadsetEq>,
    auto_power_off_minutes: Option<u8>,
    game_mode: Option<ProbeGameMode>,
    fn_inversion: Option<ProbeFnInversion>,
    read_only_mode: bool,
    read_only_reason: Option<String>,
    features: Vec<ProbeFeature>,
    error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeReport {
    mode: String,
    read_only: bool,
    interfaces_found: usize,
    devices: Vec<ProbeDevice>,
    notes: Vec<String>,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut use_mock = false;
    let mut use_self_test = false;
    let mut use_bug_report = false;
    let mut as_json = false;
    let mut out_path: Option<PathBuf> = None;

    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "--mock" => use_mock = true,
            "--self-test" => use_self_test = true,
            "--bug-report" => use_bug_report = true,
            "--json" => as_json = true,
            "--out" => {
                idx += 1;
                let Some(val) = args.get(idx) else {
                    eprintln!("Error: --out requires a file path argument.");
                    return ExitCode::FAILURE;
                };
                if val.trim().is_empty() {
                    eprintln!("Error: --out path must not be empty.");
                    return ExitCode::FAILURE;
                }
                out_path = Some(PathBuf::from(val));
            }
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                print_help();
                return ExitCode::FAILURE;
            }
        }
        idx += 1;
    }

    if use_mock && use_self_test {
        eprintln!("Error: --mock and --self-test are mutually exclusive.");
        return ExitCode::FAILURE;
    }
    if use_bug_report && use_self_test {
        eprintln!("Error: --bug-report and --self-test are mutually exclusive.");
        return ExitCode::FAILURE;
    }
    if out_path.is_some() && !use_bug_report {
        eprintln!("Error: --out is only valid with --bug-report.");
        return ExitCode::FAILURE;
    }

    if use_bug_report {
        let secrets = host_redaction_secrets();
        let secret_refs: Vec<&str> = secrets.iter().map(String::as_str).collect();
        let report = if use_mock {
            collect_mock_bug_report(&secret_refs)
        } else {
            collect_live_bug_report(&secret_refs)
        };
        let content = if as_json {
            format_bug_report_json(&report)
        } else {
            format_bug_report_markdown(&report)
        };
        if let Some(path) = out_path {
            if let Err(err) = write_bug_report_atomic(&path, &content) {
                eprintln!("Error: failed to write bug report: {err}");
                return ExitCode::FAILURE;
            }
            println!(
                "Anonymized bug report written ({} bytes, read_only=true).",
                content.len()
            );
        } else {
            print!("{content}");
        }
        return ExitCode::SUCCESS;
    }

    if use_self_test {
        let report = run_wire_self_test();
        if as_json {
            print!("{}", format_self_test_json(&report));
        } else {
            print!("{}", format_self_test_text(&report));
        }
        return if report.all_passed() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    let report = if use_mock {
        run_mock_probe()
    } else {
        run_live_probe()
    };

    if as_json {
        print!("{}", format_json_report(&report));
    } else {
        print!("{}", format_text_report(&report));
    }

    ExitCode::SUCCESS
}

fn print_help() {
    println!("libreghub-probe (read-only HID++ 2.0 diagnostic)");
    println!();
    println!("USAGE:");
    println!("  libreghub-probe [--mock | --self-test | --bug-report [--out <file>]] [--json]");
    println!();
    println!("FLAGS:");
    println!("  --mock        Inspect the 3 built-in mock devices instead of live USB HID.");
    println!("  --self-test   Run all 34 raw-wire virtual HID bus self-validation scenarios.");
    println!("  --bug-report  Emit an anonymized read-only GitHub issue Markdown + JSON report.");
    println!("  --out <file>  Write --bug-report output atomically to <file> (no '..' traversal).");
    println!("  --json        Emit shareable JSON with serial numbers and usernames omitted.");
    println!("  --help        Show this help message.");
}

fn format_self_test_text(report: &SelfTestReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "LibreGHub Raw-Wire Self-Test ({}/{} passed, {} frames, {} checks)\n",
        report.passed_count(),
        report.scenarios.len(),
        report.total_frames_exchanged(),
        report.total_checks_passed(),
    ));
    for scenario in &report.scenarios {
        let status = if scenario.passed { "PASS" } else { "FAIL" };
        out.push_str(&format!(
            "  [{status}] {} ({} frames, {} checks) - {}\n",
            scenario.id, scenario.frames_exchanged, scenario.checks_passed, scenario.detail
        ));
    }
    out
}

fn format_self_test_json(report: &SelfTestReport) -> String {
    let scenarios = report
        .scenarios
        .iter()
        .map(|s| {
            JsonValue::Object(vec![
                ("id".into(), JsonValue::String(s.id.clone())),
                ("title".into(), JsonValue::String(s.title.clone())),
                ("passed".into(), JsonValue::Bool(s.passed)),
                (
                    "frames_exchanged".into(),
                    JsonValue::Int(s.frames_exchanged as i64),
                ),
                (
                    "checks_passed".into(),
                    JsonValue::Int(s.checks_passed as i64),
                ),
                ("detail".into(), JsonValue::String(s.detail.clone())),
            ])
        })
        .collect();
    let root = JsonValue::Object(vec![
        ("mode".into(), JsonValue::String("self-test".into())),
        ("all_passed".into(), JsonValue::Bool(report.all_passed())),
        (
            "passed_count".into(),
            JsonValue::Int(report.passed_count() as i64),
        ),
        (
            "total_scenarios".into(),
            JsonValue::Int(report.scenarios.len() as i64),
        ),
        (
            "total_frames_exchanged".into(),
            JsonValue::Int(report.total_frames_exchanged() as i64),
        ),
        (
            "total_checks_passed".into(),
            JsonValue::Int(report.total_checks_passed() as i64),
        ),
        ("scenarios".into(), JsonValue::Array(scenarios)),
    ]);
    serialize_json(&root)
}

fn run_mock_probe() -> ProbeReport {
    let fixtures = [
        (
            MockTransport::g_pro_x_lightspeed(),
            "046d:c547 up=0xFF00 u=0x0002 in=20 out=20 (mock)",
        ),
        (
            MockTransport::g915_x_lightspeed_tkl(),
            "046d:c54b up=0xFF00 u=0x0002 in=20 out=20 (mock)",
        ),
        (
            MockTransport::g_pro_x_headset(),
            "046d:0aaa up=0xFF00 u=0x0002 in=20 out=20 (mock)",
        ),
    ];

    let mut devices = Vec::with_capacity(fixtures.len());
    for (transport, iface_label) in fixtures {
        let mut session = DeviceSession::new(transport);
        devices.push(probe_session_in_place(&mut session, iface_label, false));
    }

    ProbeReport {
        mode: "mock".to_string(),
        read_only: true,
        interfaces_found: devices.len(),
        devices,
        notes: vec!["No write commands were sent.".to_string()],
    }
}

fn run_live_probe() -> ProbeReport {
    let interfaces = match NativeHidTransport::enumerate_interfaces() {
        Ok(list) => list,
        Err(err) => {
            return ProbeReport {
                mode: "live".to_string(),
                read_only: true,
                interfaces_found: 0,
                devices: Vec::new(),
                notes: vec![redact_sensitive_text(&err.to_string())],
            };
        }
    };

    let interfaces_found = interfaces.len();
    let mut devices = Vec::new();
    let mut notes = Vec::new();

    if interfaces.is_empty() {
        notes.push(
            "No Logitech (0x046D) HID++ vendor interfaces (0xFF00/0xFF43) detected.".to_string(),
        );
    }

    for iface in &interfaces {
        let has_sibling_short = iface.sibling_short_path.is_some();
        match NativeHidTransport::probe_device_indices(iface) {
            Ok(indices) if indices.is_empty() => {
                notes.push(format!(
                    "No responsive HID++ 2.0 device on interface {}.",
                    iface.safe_label
                ));
            }
            Ok(indices) => {
                for (dev_idx, _ver) in indices {
                    match NativeHidTransport::open(iface, dev_idx) {
                        Ok(transport) => {
                            let mut session = DeviceSession::new(transport);
                            devices.push(probe_session_in_place(
                                &mut session,
                                &iface.safe_label,
                                has_sibling_short,
                            ));
                        }
                        Err(err) => {
                            notes.push(format!(
                                "Failed to open {} (idx 0x{dev_idx:02X}): {}",
                                iface.safe_label,
                                redact_sensitive_text(&err.to_string())
                            ));
                        }
                    }
                }
            }
            Err(err) => {
                notes.push(format!(
                    "Probe failed on {}: {}",
                    iface.safe_label,
                    redact_sensitive_text(&err.to_string())
                ));
            }
        }
    }

    notes.push("No write commands were sent.".to_string());
    ProbeReport {
        mode: "live".to_string(),
        read_only: true,
        interfaces_found,
        devices,
        notes,
    }
}

fn probe_session_in_place<T: HidTransport>(
    session: &mut DeviceSession<T>,
    interface_label: &str,
    has_sibling_short: bool,
) -> ProbeDevice {
    let device_index = session.transport().device_index();
    let usb_id = session.transport().device_info().usb_id.to_string();
    let fallback_name = sanitize_device_label(&session.transport().device_info().name);
    let fallback_kind = format!("{:?}", session.transport().device_info().kind);

    match session.discover() {
        Ok(table) => {
            let features = table
                .iter()
                .map(|entry| ProbeFeature {
                    index: entry.index,
                    id_hex: entry.feature_id.to_string(),
                    version: entry.version,
                    known_readable: FeatureSafetyPolicy::is_readable(entry.feature_id),
                    known_writable: FeatureSafetyPolicy::is_writable(entry.feature_id),
                })
                .collect();

            let has_fw_info = session
                .features()
                .index_of(FeatureId::DEVICE_FW_VERSION)
                .is_some();
            let has_ext_dpi = session
                .features()
                .index_of(FeatureId::EXTENDED_ADJUSTABLE_DPI)
                .is_some();
            let has_std_dpi = session
                .features()
                .index_of(FeatureId::ADJUSTABLE_DPI)
                .is_some();
            let has_rate = session
                .features()
                .index_of(FeatureId::EXTENDED_REPORT_RATE)
                .is_some()
                || session
                    .features()
                    .index_of(FeatureId::REPORT_RATE)
                    .is_some();
            let has_onboard = session
                .features()
                .index_of(FeatureId::ONBOARD_PROFILES)
                .is_some();
            let has_lighting = session
                .features()
                .index_of(FeatureId::RGB_EFFECTS)
                .is_some()
                || session.features().index_of(FeatureId::COLOR_LEDS).is_some();
            let has_sidetone = session.features().index_of(FeatureId::SIDETONE).is_some();
            let has_eq = session.features().index_of(FeatureId::EQUALIZER).is_some();
            let has_auto_off = session
                .features()
                .get(FeatureId::ADC_MEASUREMENT)
                .is_some_and(|e| e.version >= MIN_AUTO_POWER_OFF_VERSION);
            let has_game_mode = session
                .features()
                .index_of(FeatureId::DISABLE_KEYS_BY_USAGE)
                .is_some()
                || session
                    .features()
                    .index_of(FeatureId::DISABLE_KEYS)
                    .is_some();
            let fn_inversion_fid = session
                .features()
                .index_of(FeatureId::FN_INVERSION_MULTI_HOST)
                .map(|_| FeatureId::FN_INVERSION_MULTI_HOST)
                .or_else(|| {
                    session
                        .features()
                        .index_of(FeatureId::NEW_FN_INVERSION)
                        .map(|_| FeatureId::NEW_FN_INVERSION)
                })
                .or_else(|| {
                    session
                        .features()
                        .index_of(FeatureId::FN_INVERSION)
                        .map(|_| FeatureId::FN_INVERSION)
                });

            let identified = session.identify_device();
            let name = sanitize_device_label(&identified.name);
            let device_kind = format!("{:?}", identified.kind);
            let hw = if has_fw_info {
                session.read_hardware_identity().ok()
            } else {
                None
            };
            let model_id_hex = hw.as_ref().map(|h| h.model_id_hex.clone());
            let transport_flags_hex = hw.as_ref().map(|h| format!("0x{:04X}", h.transport_flags));

            let battery_pair = session.read_battery_with_source().ok();
            let battery_feature = battery_pair.as_ref().map(|(fid, _)| fid.to_string());
            let battery_percent = battery_pair.as_ref().map(|(_, b)| b.percentage);
            let charging_state = battery_pair
                .as_ref()
                .map(|(_, b)| format!("{:?}", b.charging_state));

            let dpi_stage = if has_ext_dpi || has_std_dpi {
                session.read_dpi().ok().and_then(|cfg| cfg.current())
            } else {
                None
            };
            let dpi_caps = if has_ext_dpi {
                session.read_dpi_capabilities().ok()
            } else {
                None
            };
            let dpi_supported_summary = if let Some(caps) = dpi_caps {
                Some(format!(
                    "0x2202 (independent_y={}, lod={})",
                    caps.supports_independent_y, caps.supports_lod
                ))
            } else if has_std_dpi {
                Some("0x2201".to_string())
            } else {
                None
            };

            let polling_rate_hz = if has_rate {
                session.read_polling_rate().ok().map(PollingRate::as_hz)
            } else {
                None
            };
            let supported_polling_rates_hz = if has_rate {
                session
                    .read_supported_polling_rates()
                    .ok()
                    .map(|list| list.into_iter().map(PollingRate::as_hz).collect())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            let onboard_profiles = if has_onboard {
                session.read_onboard_description().ok().map(|desc| {
                    let mode = session.get_onboard_mode().ok().map(|m| format!("{m:?}"));
                    let active_profile_sector = session.get_current_profile_sector().ok();
                    ProbeOnboardProfiles {
                        memory_model_id: desc.memory_model_id,
                        profile_format_id: desc.profile_format_id,
                        writable_format: desc.is_writable_format(),
                        profile_count: desc.profile_count,
                        sector_count: desc.sector_count,
                        sector_size: desc.sector_size,
                        mode,
                        active_profile_sector,
                    }
                })
            } else {
                None
            };

            let lighting_zones = if has_lighting {
                session
                    .discover_lighting_zones()
                    .ok()
                    .map(|zones| {
                        zones
                            .into_iter()
                            .map(|z| ProbeLightingZone {
                                zone_id: z.zone_id,
                                location_hex: format!("0x{:04X}", z.location),
                                effect_ids_hex: z
                                    .effects
                                    .into_iter()
                                    .map(|e| format!("0x{:04X}", e.effect_id))
                                    .collect(),
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            let sidetone_percent = if has_sidetone {
                session.read_sidetone().ok().map(SidetoneLevel::as_percent)
            } else {
                None
            };
            let headset_eq = if has_eq {
                session
                    .read_equalizer_diagnostics()
                    .ok()
                    .map(|diag| ProbeHeadsetEq {
                        band_count: diag.header.band_count,
                        db_min: diag.header.db_min,
                        db_max: diag.header.db_max,
                        capabilities: diag.header.capabilities,
                        gains_db: diag.active_gains_db().unwrap_or(&[]).to_vec(),
                        frequencies_hz: diag.frequencies_hz,
                        ram_gains_db: diag.ram_gains_db,
                        eeprom_gains_db: diag.eeprom_gains_db,
                    })
            } else {
                None
            };
            let auto_power_off_minutes = if has_auto_off {
                session.read_auto_power_off().ok().map(|t| t.as_minutes())
            } else {
                None
            };
            let game_mode = if has_game_mode {
                session
                    .read_game_mode_capabilities()
                    .ok()
                    .map(|caps| match caps {
                        GameModeCapabilities::Mask(mask) => {
                            let active = session
                                .read_game_mode()
                                .ok()
                                .map(|cfg| format!("0x{:02X}", cfg.disabled_mask()));
                            ProbeGameMode {
                                mode: "mask".to_string(),
                                supported_mask_hex: Some(format!("0x{mask:02X}")),
                                max_disabled: None,
                                disabled_mask_hex: active,
                            }
                        }
                        GameModeCapabilities::ByUsage { max_disabled } => ProbeGameMode {
                            mode: "by_usage".to_string(),
                            supported_mask_hex: None,
                            max_disabled: Some(max_disabled),
                            disabled_mask_hex: None,
                        },
                    })
            } else {
                None
            };
            let fn_inversion = fn_inversion_fid.and_then(|fid| {
                session
                    .read_fn_inversion(None)
                    .ok()
                    .map(|state| ProbeFnInversion {
                        feature_id: fid.to_string(),
                        inverted: state.inverted,
                        default_inverted: state.default_inverted,
                        host_index: state.host_index,
                        capabilities_hex: state.capabilities.map(|c| format!("0x{c:02X}")),
                    })
            });

            let protocol_version = session
                .protocol_version()
                .map(|v| format!("{}.{}", v.major, v.minor));

            ProbeDevice {
                name,
                device_kind,
                usb_id,
                model_id_hex,
                transport_flags_hex,
                interface_label: interface_label.to_string(),
                has_sibling_short,
                device_index_hex: format!("0x{device_index:02X}"),
                protocol_version,
                battery_percent,
                charging_state,
                battery_feature,
                current_dpi_x: dpi_stage.map(|s| s.x),
                current_dpi_y: dpi_stage.map(|s| s.y),
                dpi_independent_y: dpi_caps.map(|c| c.supports_independent_y),
                dpi_supports_lod: dpi_caps.map(|c| c.supports_lod),
                dpi_supported_summary,
                polling_rate_hz,
                supported_polling_rates_hz,
                onboard_profiles,
                lighting_zones,
                sidetone_percent,
                headset_eq,
                auto_power_off_minutes,
                game_mode,
                fn_inversion,
                read_only_mode: session.is_read_only(),
                read_only_reason: session.read_only_reason().map(redact_sensitive_text),
                features,
                error: None,
            }
        }
        Err(err) => ProbeDevice {
            name: fallback_name,
            device_kind: fallback_kind,
            usb_id,
            model_id_hex: None,
            transport_flags_hex: None,
            interface_label: interface_label.to_string(),
            has_sibling_short,
            device_index_hex: format!("0x{device_index:02X}"),
            protocol_version: None,
            battery_percent: None,
            charging_state: None,
            battery_feature: None,
            current_dpi_x: None,
            current_dpi_y: None,
            dpi_independent_y: None,
            dpi_supports_lod: None,
            dpi_supported_summary: None,
            polling_rate_hz: None,
            supported_polling_rates_hz: Vec::new(),
            onboard_profiles: None,
            lighting_zones: Vec::new(),
            sidetone_percent: None,
            headset_eq: None,
            auto_power_off_minutes: None,
            game_mode: None,
            fn_inversion: None,
            read_only_mode: true,
            read_only_reason: session.read_only_reason().map(redact_sensitive_text),
            features: Vec::new(),
            error: Some(redact_sensitive_text(&err.to_string())),
        },
    }
}

fn format_text_report(report: &ProbeReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "LibreGHub Read-Only Probe (mode: {}, read_only: {})\n",
        report.mode, report.read_only
    ));
    out.push_str(&format!(
        "Interfaces inspected: {}\n",
        report.interfaces_found
    ));
    out.push_str(&format!("Devices discovered:   {}\n", report.devices.len()));

    for dev in &report.devices {
        out.push('\n');
        out.push_str(&format!(
            "- {} [{}] ({}, idx {})\n",
            dev.name, dev.device_kind, dev.usb_id, dev.device_index_hex
        ));
        if let Some(model) = &dev.model_id_hex {
            let flags = dev.transport_flags_hex.as_deref().unwrap_or("n/a");
            out.push_str(&format!("  model_id:  {model} (transport {flags})\n"));
        }
        out.push_str(&format!(
            "  interface: {} (sibling_short: {})\n",
            dev.interface_label, dev.has_sibling_short
        ));
        out.push_str(&format!(
            "  protocol:  {}\n",
            dev.protocol_version.as_deref().unwrap_or("unknown")
        ));
        match (
            dev.battery_percent,
            dev.charging_state.as_deref(),
            dev.battery_feature.as_deref(),
        ) {
            (Some(pct), Some(state), Some(feat)) => {
                out.push_str(&format!("  battery:   {pct}% ({state}, via {feat})\n"));
            }
            (Some(pct), Some(state), None) => {
                out.push_str(&format!("  battery:   {pct}% ({state})\n"));
            }
            _ => {
                out.push_str("  battery:   n/a\n");
            }
        }
        if let (Some(dx), Some(dy)) = (dev.current_dpi_x, dev.current_dpi_y) {
            let summary = dev.dpi_supported_summary.as_deref().unwrap_or("unknown");
            out.push_str(&format!("  dpi:       {dx}x{dy} [{summary}]\n"));
        }
        if let Some(hz) = dev.polling_rate_hz {
            out.push_str(&format!(
                "  polling:   {hz} Hz (supported: {:?})\n",
                dev.supported_polling_rates_hz
            ));
        }
        if let Some(ob) = &dev.onboard_profiles {
            let mode = ob.mode.as_deref().unwrap_or("n/a");
            let active = ob
                .active_profile_sector
                .map_or_else(|| "n/a".to_string(), |s| format!("0x{s:04X}"));
            out.push_str(&format!(
                "  onboard:   model={} format={} writable={} profiles={} sectors={}x{}B mode={} active={}\n",
                ob.memory_model_id,
                ob.profile_format_id,
                ob.writable_format,
                ob.profile_count,
                ob.sector_count,
                ob.sector_size,
                mode,
                active
            ));
        }
        if !dev.lighting_zones.is_empty() {
            let zones_desc: Vec<String> = dev
                .lighting_zones
                .iter()
                .map(|z| {
                    format!(
                        "z{}(loc={}, effects=[{}])",
                        z.zone_id,
                        z.location_hex,
                        z.effect_ids_hex.join(",")
                    )
                })
                .collect();
            out.push_str(&format!("  lighting:  {}\n", zones_desc.join(", ")));
        }
        if let Some(pct) = dev.sidetone_percent {
            out.push_str(&format!("  sidetone:  {pct}%\n"));
        }
        if let Some(eq) = &dev.headset_eq {
            let fmt_gains = |gains: Option<&[i8]>| -> String {
                match gains {
                    Some(list) => list
                        .iter()
                        .zip(eq.frequencies_hz.iter())
                        .map(|(g, f)| format!("{f}Hz={g:+}dB"))
                        .collect::<Vec<_>>()
                        .join(", "),
                    None => "unsupported".to_string(),
                }
            };
            out.push_str(&format!(
                "  eq:        {} bands [{}..={} dB] caps=0x{:02X} (stored_as_gains={}, stored_as_coefficients={})\n",
                eq.band_count,
                eq.db_min,
                eq.db_max,
                eq.capabilities.raw,
                eq.capabilities.stored_as_gains,
                eq.capabilities.stored_as_coefficients,
            ));
            out.push_str(&format!(
                "             ram:    {}\n",
                fmt_gains(eq.ram_gains_db.as_deref())
            ));
            out.push_str(&format!(
                "             eeprom: {}\n",
                fmt_gains(eq.eeprom_gains_db.as_deref())
            ));
        }
        if let Some(mins) = dev.auto_power_off_minutes {
            if mins == 0 {
                out.push_str("  auto_off:  Never (0 min)\n");
            } else {
                out.push_str(&format!("  auto_off:  {mins} min\n"));
            }
        }
        if let Some(gm) = &dev.game_mode {
            match gm.mode.as_str() {
                "mask" => {
                    let caps = gm.supported_mask_hex.as_deref().unwrap_or("n/a");
                    let active = gm.disabled_mask_hex.as_deref().unwrap_or("n/a");
                    out.push_str(&format!(
                        "  game_mode: 0x4521 mask caps={caps} active={active}\n"
                    ));
                }
                _ => {
                    let max_d = gm.max_disabled.unwrap_or(0);
                    out.push_str(&format!(
                        "  game_mode: 0x4522 by_usage max_disabled={max_d}\n"
                    ));
                }
            }
        }
        if let Some(fn_inv) = &dev.fn_inversion {
            out.push_str(&format!(
                "  fn_lock:   {} inverted={}\n",
                fn_inv.feature_id, fn_inv.inverted
            ));
        }
        if let Some(reason) = &dev.read_only_reason {
            out.push_str(&format!("  safety:    read-only ({reason})\n"));
        } else {
            out.push_str("  safety:    verified (probe stayed read-only)\n");
        }
        if let Some(err) = &dev.error {
            out.push_str(&format!("  error:     {err}\n"));
        }
        out.push_str(&format!("  features ({}):\n", dev.features.len()));
        for feat in &dev.features {
            let status = if feat.known_writable {
                "known-rw"
            } else if feat.known_readable {
                "known-ro"
            } else {
                "unknown"
            };
            out.push_str(&format!(
                "    [{:02}] {} v{} ({})\n",
                feat.index, feat.id_hex, feat.version, status
            ));
        }
    }

    if !report.notes.is_empty() {
        out.push('\n');
        for note in &report.notes {
            out.push_str(&format!("Note: {note}\n"));
        }
    }
    out
}

fn format_json_report(report: &ProbeReport) -> String {
    let devices_json = report
        .devices
        .iter()
        .map(|dev| {
            let features_json = dev
                .features
                .iter()
                .map(|feat| {
                    JsonValue::Object(vec![
                        ("index".into(), JsonValue::Int(i64::from(feat.index))),
                        ("id".into(), JsonValue::String(feat.id_hex.clone())),
                        ("version".into(), JsonValue::Int(i64::from(feat.version))),
                        (
                            "known_readable".into(),
                            JsonValue::Bool(feat.known_readable),
                        ),
                        (
                            "known_writable".into(),
                            JsonValue::Bool(feat.known_writable),
                        ),
                    ])
                })
                .collect();

            let rates_json = dev
                .supported_polling_rates_hz
                .iter()
                .map(|&hz| JsonValue::Int(i64::from(hz)))
                .collect();

            let onboard_json = dev.onboard_profiles.as_ref().map_or(JsonValue::Null, |ob| {
                JsonValue::Object(vec![
                    (
                        "memory_model_id".into(),
                        JsonValue::Int(i64::from(ob.memory_model_id)),
                    ),
                    (
                        "profile_format_id".into(),
                        JsonValue::Int(i64::from(ob.profile_format_id)),
                    ),
                    (
                        "writable_format".into(),
                        JsonValue::Bool(ob.writable_format),
                    ),
                    (
                        "profile_count".into(),
                        JsonValue::Int(i64::from(ob.profile_count)),
                    ),
                    (
                        "sector_count".into(),
                        JsonValue::Int(i64::from(ob.sector_count)),
                    ),
                    (
                        "sector_size".into(),
                        JsonValue::Int(i64::from(ob.sector_size)),
                    ),
                    ("mode".into(), opt_str(&ob.mode)),
                    (
                        "active_profile_sector".into(),
                        ob.active_profile_sector
                            .map_or(JsonValue::Null, |s| JsonValue::Int(i64::from(s))),
                    ),
                ])
            });

            let lighting_json = dev
                .lighting_zones
                .iter()
                .map(|zone| {
                    let effects = zone
                        .effect_ids_hex
                        .iter()
                        .map(|eid| JsonValue::String(eid.clone()))
                        .collect();
                    JsonValue::Object(vec![
                        ("zone_id".into(), JsonValue::Int(i64::from(zone.zone_id))),
                        (
                            "location_hex".into(),
                            JsonValue::String(zone.location_hex.clone()),
                        ),
                        ("effect_ids_hex".into(), JsonValue::Array(effects)),
                    ])
                })
                .collect();

            JsonValue::Object(vec![
                ("name".into(), JsonValue::String(dev.name.clone())),
                (
                    "device_kind".into(),
                    JsonValue::String(dev.device_kind.clone()),
                ),
                ("usb_id".into(), JsonValue::String(dev.usb_id.clone())),
                ("model_id_hex".into(), opt_str(&dev.model_id_hex)),
                (
                    "transport_flags_hex".into(),
                    opt_str(&dev.transport_flags_hex),
                ),
                (
                    "interface".into(),
                    JsonValue::String(dev.interface_label.clone()),
                ),
                (
                    "has_sibling_short".into(),
                    JsonValue::Bool(dev.has_sibling_short),
                ),
                (
                    "device_index".into(),
                    JsonValue::String(dev.device_index_hex.clone()),
                ),
                ("protocol_version".into(), opt_str(&dev.protocol_version)),
                (
                    "battery_percent".into(),
                    dev.battery_percent
                        .map_or(JsonValue::Null, |p| JsonValue::Int(i64::from(p))),
                ),
                ("charging_state".into(), opt_str(&dev.charging_state)),
                ("battery_feature".into(), opt_str(&dev.battery_feature)),
                (
                    "current_dpi_x".into(),
                    dev.current_dpi_x
                        .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                ),
                (
                    "current_dpi_y".into(),
                    dev.current_dpi_y
                        .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                ),
                (
                    "dpi_independent_y".into(),
                    dev.dpi_independent_y
                        .map_or(JsonValue::Null, JsonValue::Bool),
                ),
                (
                    "dpi_supports_lod".into(),
                    dev.dpi_supports_lod
                        .map_or(JsonValue::Null, JsonValue::Bool),
                ),
                (
                    "dpi_supported_summary".into(),
                    opt_str(&dev.dpi_supported_summary),
                ),
                (
                    "polling_rate_hz".into(),
                    dev.polling_rate_hz
                        .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                ),
                (
                    "supported_polling_rates_hz".into(),
                    JsonValue::Array(rates_json),
                ),
                ("onboard_profiles".into(), onboard_json),
                ("lighting_zones".into(), JsonValue::Array(lighting_json)),
                (
                    "sidetone_percent".into(),
                    dev.sidetone_percent
                        .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                ),
                (
                    "headset_eq".into(),
                    dev.headset_eq.as_ref().map_or(JsonValue::Null, |eq| {
                        let freqs = eq
                            .frequencies_hz
                            .iter()
                            .map(|&f| JsonValue::Int(i64::from(f)))
                            .collect();
                        let opt_gains = |g: &Option<Vec<i8>>| match g {
                            Some(list) => JsonValue::Array(
                                list.iter().map(|&v| JsonValue::Int(i64::from(v))).collect(),
                            ),
                            None => JsonValue::Null,
                        };
                        let gains = eq
                            .gains_db
                            .iter()
                            .map(|&g| JsonValue::Int(i64::from(g)))
                            .collect();
                        let caps = JsonValue::Object(vec![
                            (
                                "raw".into(),
                                JsonValue::String(format!("0x{:02X}", eq.capabilities.raw)),
                            ),
                            (
                                "stored_as_gains".into(),
                                JsonValue::Bool(eq.capabilities.stored_as_gains),
                            ),
                            (
                                "stored_as_coefficients".into(),
                                JsonValue::Bool(eq.capabilities.stored_as_coefficients),
                            ),
                        ]);
                        JsonValue::Object(vec![
                            (
                                "band_count".into(),
                                JsonValue::Int(i64::from(eq.band_count)),
                            ),
                            ("db_min".into(), JsonValue::Int(i64::from(eq.db_min))),
                            ("db_max".into(), JsonValue::Int(i64::from(eq.db_max))),
                            ("capabilities".into(), caps),
                            ("frequencies_hz".into(), JsonValue::Array(freqs)),
                            ("ram_gains_db".into(), opt_gains(&eq.ram_gains_db)),
                            ("eeprom_gains_db".into(), opt_gains(&eq.eeprom_gains_db)),
                            ("gains_db".into(), JsonValue::Array(gains)),
                        ])
                    }),
                ),
                (
                    "auto_power_off_minutes".into(),
                    dev.auto_power_off_minutes
                        .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                ),
                (
                    "game_mode".into(),
                    dev.game_mode.as_ref().map_or(JsonValue::Null, |gm| {
                        JsonValue::Object(vec![
                            ("mode".into(), JsonValue::String(gm.mode.clone())),
                            ("supported_mask_hex".into(), opt_str(&gm.supported_mask_hex)),
                            (
                                "max_disabled".into(),
                                gm.max_disabled
                                    .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                            ),
                            ("disabled_mask_hex".into(), opt_str(&gm.disabled_mask_hex)),
                        ])
                    }),
                ),
                (
                    "fn_inversion".into(),
                    dev.fn_inversion.as_ref().map_or(JsonValue::Null, |fi| {
                        JsonValue::Object(vec![
                            (
                                "feature_id".into(),
                                JsonValue::String(fi.feature_id.clone()),
                            ),
                            ("inverted".into(), JsonValue::Bool(fi.inverted)),
                            (
                                "default_inverted".into(),
                                fi.default_inverted.map_or(JsonValue::Null, JsonValue::Bool),
                            ),
                            (
                                "host_index".into(),
                                fi.host_index
                                    .map_or(JsonValue::Null, |v| JsonValue::Int(i64::from(v))),
                            ),
                            ("capabilities_hex".into(), opt_str(&fi.capabilities_hex)),
                        ])
                    }),
                ),
                ("read_only_mode".into(), JsonValue::Bool(dev.read_only_mode)),
                ("read_only_reason".into(), opt_str(&dev.read_only_reason)),
                ("error".into(), opt_str(&dev.error)),
                ("features".into(), JsonValue::Array(features_json)),
            ])
        })
        .collect();

    let notes_json = report
        .notes
        .iter()
        .map(|note| JsonValue::String(note.clone()))
        .collect();

    let root = JsonValue::Object(vec![
        ("mode".into(), JsonValue::String(report.mode.clone())),
        ("read_only".into(), JsonValue::Bool(report.read_only)),
        (
            "interfaces_found".into(),
            JsonValue::Int(report.interfaces_found as i64),
        ),
        ("devices".into(), JsonValue::Array(devices_json)),
        ("notes".into(), JsonValue::Array(notes_json)),
    ]);

    serialize_json(&root)
}

fn opt_str(value: &Option<String>) -> JsonValue {
    value
        .as_ref()
        .map_or(JsonValue::Null, |s| JsonValue::String(s.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::parse_json;

    fn is_allowed_read_only_call(feature_id: FeatureId, fn_id: u8) -> bool {
        matches!(
            (feature_id, fn_id),
            (FeatureId::ROOT, 0x00 | 0x01)
                | (FeatureId::FEATURE_SET, 0x00 | 0x01)
                | (FeatureId::DEVICE_FW_VERSION, 0x00)
                | (FeatureId::DEVICE_NAME, 0x00..=0x02)
                | (FeatureId::BATTERY_STATUS, 0x00)
                | (FeatureId::BATTERY_VOLTAGE, 0x00)
                | (FeatureId::UNIFIED_BATTERY, 0x01)
                | (FeatureId::ADC_MEASUREMENT, 0x00 | 0x01)
                | (FeatureId::ADJUSTABLE_DPI, 0x00..=0x02)
                | (FeatureId::EXTENDED_ADJUSTABLE_DPI, 0x01 | 0x05)
                | (FeatureId::REPORT_RATE, 0x00 | 0x01)
                | (FeatureId::EXTENDED_REPORT_RATE, 0x01 | 0x02)
                | (FeatureId::COLOR_LEDS, 0x00..=0x02)
                | (FeatureId::RGB_EFFECTS, 0x00)
                | (FeatureId::ONBOARD_PROFILES, 0x00 | 0x02 | 0x04)
                | (FeatureId::SIDETONE, 0x00)
                | (FeatureId::EQUALIZER, 0x00..=0x02)
                | (FeatureId::DISABLE_KEYS, 0x00 | 0x01)
                | (FeatureId::DISABLE_KEYS_BY_USAGE, 0x00)
                | (FeatureId::FN_INVERSION, 0x00)
                | (FeatureId::NEW_FN_INVERSION, 0x00)
                | (FeatureId::FN_INVERSION_MULTI_HOST, 0x00)
        )
    }

    #[test]
    fn mock_probe_reports_all_three_devices_read_only() {
        let report = run_mock_probe();
        assert!(report.read_only);
        assert_eq!(report.devices.len(), 3);
        assert!(report.devices.iter().all(|d| d.error.is_none()));
        assert!(report.devices.iter().all(|d| !d.features.is_empty()));

        let text = format_text_report(&report);
        assert!(text.contains("Logitech G PRO X LIGHTSPEED"));
        assert!(text.contains("Logitech G915 X LIGHTSPEED TKL"));
        assert!(text.contains("Logitech G PRO X"));
        assert!(text.contains("No write commands were sent."));
        for forbidden in ["DEADBEEF", "CAFEBABE", "11223344", "deadbeef", "cafebabe"] {
            assert!(!text.contains(forbidden));
        }

        let json_str = format_json_report(&report);
        for forbidden in ["DEADBEEF", "CAFEBABE", "11223344", "deadbeef", "cafebabe"] {
            assert!(!json_str.contains(forbidden));
        }
        let parsed = parse_json(&json_str).expect("valid JSON output");
        assert_eq!(
            parsed.get("read_only").and_then(JsonValue::as_bool),
            Some(true)
        );
        let devices = parsed
            .get("devices")
            .and_then(JsonValue::as_array)
            .expect("devices array");
        assert_eq!(devices.len(), 3);

        let mouse = &devices[0];
        assert_eq!(
            mouse.get("model_id_hex").and_then(JsonValue::as_str),
            Some("409300000000")
        );
        assert_eq!(
            mouse.get("battery_feature").and_then(JsonValue::as_str),
            Some("0x1001")
        );
        assert_eq!(
            mouse.get("current_dpi_x").and_then(JsonValue::as_i64),
            Some(800)
        );
        assert!(mouse
            .get("supported_polling_rates_hz")
            .and_then(JsonValue::as_array)
            .is_some_and(|r| !r.is_empty()));
        assert_eq!(
            mouse
                .get("onboard_profiles")
                .and_then(|v| v.get("writable_format"))
                .and_then(JsonValue::as_bool),
            Some(true)
        );

        let kb = &devices[1];
        assert_eq!(
            kb.get("battery_feature").and_then(JsonValue::as_str),
            Some("0x1004")
        );
        assert!(kb
            .get("lighting_zones")
            .and_then(JsonValue::as_array)
            .is_some_and(|z| !z.is_empty()));
        assert_eq!(
            kb.get("onboard_profiles")
                .and_then(|v| v.get("writable_format"))
                .and_then(JsonValue::as_bool),
            Some(false)
        );
        assert_eq!(
            kb.get("game_mode")
                .and_then(|v| v.get("mode"))
                .and_then(JsonValue::as_str),
            Some("by_usage")
        );
        assert_eq!(
            kb.get("fn_inversion")
                .and_then(|v| v.get("feature_id"))
                .and_then(JsonValue::as_str),
            Some("0x40A3")
        );

        let hs = &devices[2];
        assert_eq!(
            hs.get("battery_feature").and_then(JsonValue::as_str),
            Some("0x1F20")
        );
        assert_eq!(
            hs.get("sidetone_percent").and_then(JsonValue::as_i64),
            Some(40)
        );
        assert_eq!(
            hs.get("headset_eq")
                .and_then(|v| v.get("band_count"))
                .and_then(JsonValue::as_i64),
            Some(5)
        );
        assert_eq!(
            hs.get("headset_eq")
                .and_then(|v| v.get("capabilities"))
                .and_then(|c| c.get("stored_as_gains"))
                .and_then(JsonValue::as_bool),
            Some(true)
        );
        assert_eq!(
            hs.get("headset_eq")
                .and_then(|v| v.get("ram_gains_db"))
                .and_then(JsonValue::as_array)
                .map(<[JsonValue]>::len),
            Some(5)
        );
        assert_eq!(
            hs.get("headset_eq")
                .and_then(|v| v.get("eeprom_gains_db"))
                .and_then(JsonValue::as_array)
                .map(<[JsonValue]>::len),
            Some(5)
        );
        assert_eq!(
            hs.get("auto_power_off_minutes").and_then(JsonValue::as_i64),
            Some(15)
        );
    }

    #[test]
    fn mock_probe_emits_zero_write_commands() {
        let fixtures = [
            (
                MockTransport::g_pro_x_lightspeed(),
                "046d:c547 up=0xFF00 u=0x0002 in=20 out=20 (mock)",
            ),
            (
                MockTransport::g915_x_lightspeed_tkl(),
                "046d:c54b up=0xFF00 u=0x0002 in=20 out=20 (mock)",
            ),
            (
                MockTransport::g_pro_x_headset(),
                "046d:0aaa up=0xFF00 u=0x0002 in=20 out=20 (mock)",
            ),
        ];

        for (transport, label) in fixtures {
            let mut session = DeviceSession::new(transport);
            let _ = probe_session_in_place(&mut session, label, false);
            for req in session.transport().recorded_requests() {
                let fid = match req.feature_index() {
                    0 => FeatureId::ROOT,
                    idx => session
                        .features()
                        .iter()
                        .find(|entry| entry.index == idx)
                        .map(|entry| entry.feature_id)
                        .unwrap_or_else(|| panic!("unknown feature index {idx}")),
                };
                assert!(
                    is_allowed_read_only_call(fid, req.function_id()),
                    "non-read-only request emitted during probe: feature={fid} fn=0x{:02X}",
                    req.function_id()
                );
            }
        }
    }

    #[test]
    fn self_test_json_parses_and_reports_all_passed() {
        let report = run_wire_self_test();
        let json_str = format_self_test_json(&report);
        let parsed = parse_json(&json_str).expect("valid self-test JSON output");
        assert_eq!(
            parsed.get("all_passed").and_then(JsonValue::as_bool),
            Some(true)
        );
        assert_eq!(
            parsed.get("total_scenarios").and_then(JsonValue::as_i64),
            Some(34)
        );
        assert_eq!(
            parsed
                .get("scenarios")
                .and_then(JsonValue::as_array)
                .map(<[JsonValue]>::len),
            Some(34)
        );
    }

    #[test]
    fn mock_bug_report_has_no_pii_and_emits_zero_writes() {
        let secrets = ["alice_secret", "workstation-xyz"];
        let report = collect_mock_bug_report(&secrets);
        assert!(report.read_only);
        assert_eq!(report.libreghub_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(report.devices.len(), 3);
        let markdown = format_bug_report_markdown(&report);
        assert!(markdown.contains("```json"));
        assert!(markdown.contains("Logitech G PRO X LIGHTSPEED"));
        for forbidden in ["DEADBEEF", "CAFEBABE", "11223344", "deadbeef", "cafebabe"] {
            assert!(!markdown.contains(forbidden));
        }

        let fixtures = [
            (
                MockTransport::g_pro_x_lightspeed(),
                "046d:c547 up=0xFF00 u=0x0002 in=20 out=20 (mock)",
            ),
            (
                MockTransport::g915_x_lightspeed_tkl(),
                "046d:c54b up=0xFF00 u=0x0002 in=20 out=20 (mock)",
            ),
            (
                MockTransport::g_pro_x_headset(),
                "046d:0aaa up=0xFF00 u=0x0002 in=20 out=20 (mock)",
            ),
        ];
        for (transport, label) in fixtures {
            let mut session = DeviceSession::new(transport);
            let _ = app::bug_report::collect_bug_report_from_session(&mut session, label, &[]);
            for req in session.transport().recorded_requests() {
                let fid = match req.feature_index() {
                    0 => FeatureId::ROOT,
                    idx => session
                        .features()
                        .iter()
                        .find(|entry| entry.index == idx)
                        .map(|entry| entry.feature_id)
                        .unwrap_or_else(|| panic!("unknown feature index {idx}")),
                };
                assert!(
                    is_allowed_read_only_call(fid, req.function_id()),
                    "non-read-only request emitted during bug report: feature={fid} fn=0x{:02X}",
                    req.function_id()
                );
            }
        }
    }
}
