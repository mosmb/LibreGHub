//! CLI command execution, device resolution, and text/JSON formatting.

use std::path::Path;

use data::{
    export_profile_to_file, serialize_json, AudioBridgeExporter, AudioBridgeTarget, JsonValue,
};
use domain::{
    estimate_battery_hours, tkl_matrix_keys, AcousticDspPreset, AutoPowerOffTimeout,
    BatteryAlertConfig, BatteryAlertTracker, ButtonAction, CustomPerKeyTheme, DeviceCapability,
    DeviceKind, DpiStage, ExtendedLightingEffect, GameModeConfig, HeadsetEqConfig, HeadsetEqPreset,
    KeyLedColor, LightingConfig, LightingEffect, LightingSyncOutcome, MacroStep,
    PerKeyLightingFrame, PerKeyPreset, RgbColor, SmartShiftConfig, UpdateStatus,
    ZoneLightingConfig,
};
use hid_windows::redact_sensitive_text;
use hidpp::codec::equalizer::EqGainPersistence;

use crate::cli::args::{
    help_text, version_text, CliCommand, CliOptions, LodLevel, DEFAULT_PER_KEY_ACCENT,
    DEFAULT_PER_KEY_BASE, DEFAULT_RGB_BRIGHTNESS, EXIT_OK, EXIT_RUNTIME, EXIT_USAGE,
};
use crate::cli::backend::{CliBackend, CliDeviceSnapshot, LiveCliBackend, MockCliBackend};
use crate::update_check::{
    current_package_version, CurlUpdateChecker, MockUpdateChecker, UpdateChecker,
};

/// Rendered result of a `libreghub-cli` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutput {
    /// Process exit code (`0` ok, `1` runtime/device/read-only, `2` usage/validation).
    pub exit_code: u8,
    /// Text to write to stdout.
    pub stdout: String,
    /// Text to write to stderr.
    pub stderr: String,
}

impl CliOutput {
    /// Formats a successful response for stdout.
    #[must_use]
    pub fn ok_stdout(text: String) -> Self {
        Self {
            exit_code: EXIT_OK,
            stdout: text,
            stderr: String::new(),
        }
    }

    /// Formats an error response (JSON on stdout when `json` is true, else stderr).
    #[must_use]
    pub fn error(exit_code: u8, json: bool, message: &str) -> Self {
        let safe = redact_sensitive_text(message);
        if json {
            let root = JsonValue::Object(vec![
                ("ok".into(), JsonValue::Bool(false)),
                ("error".into(), JsonValue::String(safe)),
            ]);
            Self {
                exit_code,
                stdout: serialize_json(&root),
                stderr: String::new(),
            }
        } else {
            Self {
                exit_code,
                stdout: String::new(),
                stderr: format!("Error: {safe}\n"),
            }
        }
    }
}

/// Parses raw arguments and runs against either [`MockCliBackend`] or [`LiveCliBackend`].
#[must_use]
pub fn run_cli_args<S: AsRef<str>>(args: &[S]) -> CliOutput {
    let options = match crate::cli::args::parse_args(args) {
        Ok(opts) => opts,
        Err(err) => return CliOutput::error(EXIT_USAGE, err.json, &err.message),
    };

    match options.command {
        CliCommand::Help => return CliOutput::ok_stdout(help_text()),
        CliCommand::Version => return CliOutput::ok_stdout(version_text()),
        CliCommand::CheckUpdate => {
            if options.mock {
                let checker = MockUpdateChecker::up_to_date(&current_package_version());
                return run_check_update_with(&options, &checker);
            }
            return run_check_update_with(&options, &CurlUpdateChecker);
        }
        _ => {}
    }

    if options.mock {
        let mut backend = MockCliBackend::new_mock();
        execute_cli(&options, &mut backend)
    } else {
        match LiveCliBackend::new_live() {
            Ok(mut backend) => execute_cli(&options, &mut backend),
            Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
        }
    }
}

/// Executes a parsed [`CliOptions`] against any [`CliBackend`].
pub fn execute_cli<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    match &options.command {
        CliCommand::Help => CliOutput::ok_stdout(help_text()),
        CliCommand::Version => CliOutput::ok_stdout(version_text()),
        CliCommand::List => run_list(options, backend),
        CliCommand::Battery => run_battery(options, backend),
        CliCommand::SetDpi { dpi_x, dpi_y, lod } => {
            run_set_dpi(options, backend, *dpi_x, *dpi_y, *lod)
        }
        CliCommand::SetPolling { rate } => run_set_polling(options, backend, *rate),
        CliCommand::SetProfile { slot } => run_set_profile(options, backend, *slot),
        CliCommand::SetRgb {
            effect,
            brightness,
            zone,
        } => run_set_rgb(options, backend, *effect, *brightness, *zone),
        CliCommand::SetExtendedRgb {
            effect,
            brightness,
            zone,
        } => run_set_extended_rgb(options, backend, *effect, *brightness, *zone),
        CliCommand::Profiles => run_profiles(options, backend),
        CliCommand::ApplyProfile { id } => run_apply_profile(options, backend, id),
        CliCommand::CopyToOnboard { id, slot } => run_copy_to_onboard(options, backend, id, *slot),
        CliCommand::SetAngleSnapping { enabled } => {
            run_set_angle_snapping(options, backend, *enabled)
        }
        CliCommand::SetSmartShift { config } => run_set_smart_shift(options, backend, *config),
        CliCommand::ExportApo {
            preset,
            out,
            target,
        } => run_export_apo(options, preset, out, *target),
        CliCommand::BatteryEstimate => run_battery_estimate(options, backend),
        CliCommand::SetSidetone { level } => run_set_sidetone(options, backend, *level),
        CliCommand::SetKeys {
            preset,
            base,
            accent,
            brightness,
            overrides,
            theme,
            save_theme,
        } => run_set_keys(
            options,
            backend,
            *preset,
            *base,
            *accent,
            *brightness,
            overrides,
            theme.as_deref(),
            save_theme.as_deref(),
        ),
        CliCommand::ListThemes => run_list_themes(options, backend),
        CliCommand::SetButton {
            control_id,
            action,
            macro_steps,
            macro_sector,
        } => run_set_button(
            options,
            backend,
            *control_id,
            action,
            macro_steps.as_deref(),
            *macro_sector,
        ),
        CliCommand::SetGameMode {
            disabled_mask,
            disabled_usages,
            enable_all,
        } => run_set_gamemode(
            options,
            backend,
            *disabled_mask,
            disabled_usages,
            *enable_all,
        ),
        CliCommand::SetFnInversion { inverted, host } => {
            run_set_fn_inversion(options, backend, *inverted, *host)
        }
        CliCommand::GetFnInversion { host } => run_get_fn_inversion(options, backend, *host),
        CliCommand::GetEq => run_get_eq(options, backend),
        CliCommand::SetEq {
            preset,
            gains_db,
            persistence,
        } => run_set_eq(options, backend, *preset, gains_db.as_deref(), *persistence),
        CliCommand::SetAutoOff { timeout } => run_set_auto_off(options, backend, *timeout),
        CliCommand::Backups => run_backups(options, backend),
        CliCommand::RestoreBackup { slot } => run_restore_backup(options, backend, *slot),
        CliCommand::ExportProfile { path } => run_export_profile(options, backend, path),
        CliCommand::ImportProfile { path } => run_import_profile(options, backend, path),
        CliCommand::SyncRgb { effect, brightness } => {
            run_sync_rgb(options, backend, *effect, *brightness)
        }
        CliCommand::SetBatteryAlert { config } => run_set_battery_alert(options, backend, *config),
        CliCommand::DaemonOnce => run_daemon_once(options, backend),
        CliCommand::CheckUpdate => {
            if options.mock {
                let checker = MockUpdateChecker::up_to_date(&current_package_version());
                run_check_update_with(options, &checker)
            } else {
                run_check_update_with(options, &CurlUpdateChecker)
            }
        }
    }
}

/// Runs `check-update` using an injected [`UpdateChecker`] without touching USB HID or the network.
#[must_use]
pub fn run_check_update_with<C: UpdateChecker>(options: &CliOptions, checker: &C) -> CliOutput {
    let current = current_package_version();
    let mode = if options.mock { "mock" } else { "live" };
    match checker.check_latest(&current) {
        UpdateStatus::UpToDate { current } => {
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    ("command".into(), JsonValue::String("check-update".into())),
                    ("mode".into(), JsonValue::String(mode.into())),
                    ("status".into(), JsonValue::String("up_to_date".into())),
                    ("current".into(), JsonValue::String(current.to_string())),
                    ("latest".into(), JsonValue::String(current.to_string())),
                    ("update_available".into(), JsonValue::Bool(false)),
                    ("release_url".into(), JsonValue::Null),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!("LibreGHub v{current} is up to date ({mode}).\n"))
            }
        }
        UpdateStatus::UpdateAvailable {
            current,
            latest,
            release_url,
        } => {
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    ("command".into(), JsonValue::String("check-update".into())),
                    ("mode".into(), JsonValue::String(mode.into())),
                    (
                        "status".into(),
                        JsonValue::String("update_available".into()),
                    ),
                    ("current".into(), JsonValue::String(current.to_string())),
                    ("latest".into(), JsonValue::String(latest.to_string())),
                    ("update_available".into(), JsonValue::Bool(true)),
                    ("release_url".into(), JsonValue::String(release_url)),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Update available: v{current} -> v{latest} ({release_url})\n"
                ))
            }
        }
        UpdateStatus::CheckFailed { reason } => {
            let safe = redact_sensitive_text(&reason);
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(false)),
                    ("command".into(), JsonValue::String("check-update".into())),
                    ("mode".into(), JsonValue::String(mode.into())),
                    ("status".into(), JsonValue::String("check_failed".into())),
                    ("current".into(), JsonValue::String(current.to_string())),
                    ("error".into(), JsonValue::String(safe)),
                ]);
                CliOutput {
                    exit_code: EXIT_RUNTIME,
                    stdout: serialize_json(&root),
                    stderr: String::new(),
                }
            } else {
                CliOutput {
                    exit_code: EXIT_RUNTIME,
                    stdout: String::new(),
                    stderr: format!("Error: update check failed: {safe}\n"),
                }
            }
        }
    }
}

/// Resolves an explicit `--device` selector against discovered devices.
///
/// Precedence:
/// 1. Exact `id` match (case-insensitive).
/// 2. 1-based numeric index (`1..=devices.len()`).
/// 3. Exact `kind` match (`mouse`, `keyboard`, `headset`, case-insensitive).
/// 4. Case-insensitive `name` substring match.
pub fn resolve_device_selector(
    devices: &[CliDeviceSnapshot],
    selector: &str,
) -> Result<usize, String> {
    if devices.is_empty() {
        return Err("no Logitech HID++ 2.0 devices found".to_string());
    }
    let needle = selector.trim();
    if needle.is_empty() {
        return Err("device selector must not be empty".to_string());
    }
    let lower = needle.to_ascii_lowercase();

    let id_matches: Vec<usize> = devices
        .iter()
        .enumerate()
        .filter(|(_, d)| d.id.eq_ignore_ascii_case(needle))
        .map(|(i, _)| i)
        .collect();
    if id_matches.len() == 1 {
        return Ok(id_matches[0]);
    }

    if let Ok(one_based) = needle.parse::<usize>() {
        if one_based >= 1 && one_based <= devices.len() {
            return Ok(one_based - 1);
        }
        return Err(format!(
            "device index {one_based} out of range (1..={}); candidates: {}",
            devices.len(),
            format_candidates(devices, &(0..devices.len()).collect::<Vec<_>>())
        ));
    }

    if let Some(target_kind) = match lower.as_str() {
        "mouse" => Some(DeviceKind::Mouse),
        "keyboard" => Some(DeviceKind::Keyboard),
        "headset" => Some(DeviceKind::Headset),
        _ => None,
    } {
        let kind_matches: Vec<usize> = devices
            .iter()
            .enumerate()
            .filter(|(_, d)| d.kind == target_kind)
            .map(|(i, _)| i)
            .collect();
        return pick_single(
            devices,
            &kind_matches,
            &format!("no {target_kind} device found"),
            &format!("multiple {target_kind} devices match '{needle}'"),
        );
    }

    let name_matches: Vec<usize> = devices
        .iter()
        .enumerate()
        .filter(|(_, d)| d.name.to_ascii_lowercase().contains(&lower))
        .map(|(i, _)| i)
        .collect();
    pick_single(
        devices,
        &name_matches,
        &format!("no device matches '{needle}'"),
        &format!("ambiguous device selector '{needle}'"),
    )
}

fn resolve_target_device(
    devices: &[CliDeviceSnapshot],
    selector: Option<&str>,
    required_capability: DeviceCapability,
    command_name: &str,
) -> Result<usize, String> {
    if let Some(sel) = selector {
        let idx = resolve_device_selector(devices, sel)?;
        let dev = &devices[idx];
        if !dev.supports(required_capability) {
            return Err(format!(
                "device '{}' ({}) does not support `{command_name}`",
                dev.name, dev.id
            ));
        }
        return Ok(idx);
    }

    let compatible: Vec<usize> = devices
        .iter()
        .enumerate()
        .filter(|(_, d)| d.supports(required_capability))
        .map(|(i, _)| i)
        .collect();

    pick_single(
        devices,
        &compatible,
        &format!("no device supporting `{command_name}` was found"),
        &format!("multiple devices support `{command_name}`; pass --device <selector>"),
    )
}

fn pick_single(
    devices: &[CliDeviceSnapshot],
    matches: &[usize],
    empty_msg: &str,
    multi_msg: &str,
) -> Result<usize, String> {
    match matches.len() {
        1 => Ok(matches[0]),
        0 => {
            if devices.is_empty() {
                Err(format!("{empty_msg} (no devices connected)"))
            } else {
                Err(format!(
                    "{empty_msg}; available devices: {}",
                    format_candidates(devices, &(0..devices.len()).collect::<Vec<_>>())
                ))
            }
        }
        _ => Err(format!(
            "{multi_msg}; candidates: {}",
            format_candidates(devices, matches)
        )),
    }
}

fn format_candidates(devices: &[CliDeviceSnapshot], indices: &[usize]) -> String {
    indices
        .iter()
        .map(|&i| {
            let d = &devices[i];
            format!("[{}] {} ({}, {})", i + 1, d.id, d.name, d.kind)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn run_list<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    let all = backend.list_devices();
    let selected: Vec<(usize, &CliDeviceSnapshot)> = if let Some(sel) = options.device.as_deref() {
        match resolve_device_selector(all, sel) {
            Ok(idx) => vec![(idx, &all[idx])],
            Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
        }
    } else {
        all.iter().enumerate().collect()
    };

    if options.json {
        let items = selected
            .iter()
            .map(|(idx, dev)| device_to_json(*idx, dev))
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("list".into())),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            ("devices".into(), JsonValue::Array(items)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }

    if selected.is_empty() {
        return CliOutput::ok_stdout("No Logitech HID++ 2.0 devices found.\n".to_string());
    }

    let mut out = String::new();
    for (idx, dev) in selected {
        let bat = dev.battery.map_or_else(
            || "n/a".to_string(),
            |b| format!("{}% ({})", b.percentage, b.charging_state),
        );
        let dpi = dev.dpi.map_or_else(
            || "n/a".to_string(),
            |d| {
                if d.x == d.y {
                    format!("{}", d.x)
                } else {
                    format!("{}x{}", d.x, d.y)
                }
            },
        );
        let poll = dev
            .polling_rate
            .map_or_else(|| "n/a".to_string(), |r| r.to_string());
        let ro = if dev.read_only { "read-only" } else { "rw" };
        out.push_str(&format!(
            "[{}] {} ({}) kind={} usb={} conn={} battery={} dpi={} polling={} status={}\n",
            idx + 1,
            dev.name,
            dev.id,
            dev.kind,
            dev.usb_id,
            dev.connection_mode,
            bat,
            dpi,
            poll,
            ro
        ));
    }
    CliOutput::ok_stdout(out)
}

fn run_battery<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    let indices: Vec<usize> = if let Some(sel) = options.device.as_deref() {
        match resolve_device_selector(backend.list_devices(), sel) {
            Ok(idx) => vec![idx],
            Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
        }
    } else {
        (0..backend.list_devices().len()).collect()
    };

    if indices.is_empty() {
        return CliOutput::error(
            EXIT_RUNTIME,
            options.json,
            "no Logitech HID++ 2.0 devices found",
        );
    }

    let mut entries = Vec::new();
    for idx in indices {
        match backend.read_battery(idx) {
            Ok(Some(status)) => {
                let dev = &backend.list_devices()[idx];
                entries.push((idx, dev.id.clone(), dev.name.clone(), status));
            }
            Ok(None) => {
                if options.device.is_some() {
                    let dev = &backend.list_devices()[idx];
                    return CliOutput::error(
                        EXIT_RUNTIME,
                        options.json,
                        &format!(
                            "device '{}' ({}) does not report battery status",
                            dev.name, dev.id
                        ),
                    );
                }
            }
            Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
        }
    }

    if entries.is_empty() {
        return CliOutput::error(
            EXIT_RUNTIME,
            options.json,
            "no devices with battery telemetry found",
        );
    }

    if options.json {
        let items = entries
            .iter()
            .map(|(idx, id, name, bat)| {
                JsonValue::Object(vec![
                    ("index".into(), JsonValue::Int((*idx + 1) as i64)),
                    ("id".into(), JsonValue::String(id.clone())),
                    ("name".into(), JsonValue::String(name.clone())),
                    (
                        "battery_percent".into(),
                        JsonValue::Int(i64::from(bat.percentage)),
                    ),
                    (
                        "charging".into(),
                        JsonValue::String(bat.charging_state.to_string()),
                    ),
                ])
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("battery".into())),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            ("devices".into(), JsonValue::Array(items)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }

    let mut out = String::new();
    for (_idx, id, name, bat) in entries {
        out.push_str(&format!(
            "{name} ({id}): {}% ({})\n",
            bat.percentage, bat.charging_state
        ));
    }
    CliOutput::ok_stdout(out)
}

fn run_set_dpi<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    dpi_x: u16,
    dpi_y: u16,
    lod: Option<LodLevel>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::Dpi,
        "set-dpi",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let stage = match DpiStage::new(0, dpi_x, dpi_y) {
        Ok(s) => s,
        Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
    };
    if let Err(err) = backend.set_dpi(idx, stage, lod) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-dpi".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("dpi_x".into(), JsonValue::Int(i64::from(dpi_x))),
            ("dpi_y".into(), JsonValue::Int(i64::from(dpi_y))),
            (
                "lod".into(),
                lod.map_or(JsonValue::Null, |l| {
                    JsonValue::String(l.as_str().to_string())
                }),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    let dpi_label = if dpi_x == dpi_y {
        format!("{dpi_x}")
    } else {
        format!("{dpi_x}x{dpi_y}")
    };
    let lod_suffix = lod.map_or_else(String::new, |l| format!(" (lod={})", l.as_str()));
    CliOutput::ok_stdout(format!(
        "{} ({}): DPI set to {dpi_label}{lod_suffix}\n",
        dev.name, dev.id
    ))
}

fn run_set_polling<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    rate: domain::PollingRate,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::PollingRate,
        "set-polling",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    if let Err(err) = backend.set_polling_rate(idx, rate) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-polling".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("polling_hz".into(), JsonValue::Int(i64::from(rate.as_hz()))),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): polling rate set to {rate}\n",
        dev.name, dev.id
    ))
}

fn run_set_profile<B: CliBackend>(options: &CliOptions, backend: &mut B, slot: u8) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::OnboardProfiles,
        "set-profile",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    if let Err(err) = backend.set_profile_slot(idx, slot) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-profile".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("slot".into(), JsonValue::Int(i64::from(slot))),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): active profile switched to slot {slot}\n",
        dev.name, dev.id
    ))
}

fn run_set_rgb<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    effect: LightingEffect,
    brightness: Option<u8>,
    zone: Option<u8>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::RgbLighting,
        "set-rgb",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let applied = match backend.set_lighting(idx, effect, brightness, zone) {
        Ok(cfg) => cfg,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    if options.json {
        let (eff_name, color_val, period_val) = describe_effect(&applied);
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-rgb".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("effect".into(), JsonValue::String(eff_name.into())),
            (
                "color".into(),
                color_val.map_or(JsonValue::Null, JsonValue::String),
            ),
            (
                "period_ms".into(),
                period_val.map_or(JsonValue::Null, |p| JsonValue::Int(i64::from(p))),
            ),
            (
                "brightness".into(),
                JsonValue::Int(i64::from(applied.brightness)),
            ),
            ("zone".into(), JsonValue::Int(i64::from(applied.zone_id))),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    let (eff_name, color_val, period_val) = describe_effect(&applied);
    let color_part = color_val.map_or_else(String::new, |c| format!(" {c}"));
    let period_part = period_val.map_or_else(String::new, |p| format!(" period={p}ms"));
    CliOutput::ok_stdout(format!(
        "{} ({}): RGB set to {eff_name}{color_part}{period_part} (brightness={}%, zone={})\n",
        dev.name, dev.id, applied.brightness, applied.zone_id
    ))
}

fn run_set_sidetone<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    level: domain::SidetoneLevel,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::HeadsetSidetone,
        "set-sidetone",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    if let Err(err) = backend.set_sidetone(idx, level) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-sidetone".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            (
                "sidetone_percent".into(),
                JsonValue::Int(i64::from(level.as_percent())),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): sidetone set to {}%\n",
        dev.name,
        dev.id,
        level.as_percent()
    ))
}

#[allow(clippy::too_many_arguments)]
fn run_set_keys<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    preset: Option<PerKeyPreset>,
    base: Option<RgbColor>,
    accent: Option<RgbColor>,
    brightness: Option<u8>,
    overrides: &[KeyLedColor],
    theme_name: Option<&str>,
    save_theme_name: Option<&str>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::PerKeyRgb,
        "set-keys",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };

    let resolved_brightness = brightness.unwrap_or(
        if preset == Some(PerKeyPreset::Off) && overrides.is_empty() && theme_name.is_none() {
            0
        } else {
            DEFAULT_RGB_BRIGHTNESS
        },
    );

    let loaded_theme_entries = if let Some(name) = theme_name {
        let themes = match backend.list_themes() {
            Ok(list) => list,
            Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
        };
        let Some(found) = themes
            .into_iter()
            .find(|item| item.name().eq_ignore_ascii_case(name))
        else {
            return CliOutput::error(
                EXIT_RUNTIME,
                options.json,
                &format!("custom per-key theme '{name}' not found"),
            );
        };
        Some(found.entries().to_vec())
    } else {
        None
    };

    let frame = match (loaded_theme_entries, preset) {
        (Some(theme_entries), _) => {
            let mut entries = theme_entries;
            entries.extend_from_slice(overrides);
            match PerKeyLightingFrame::new(entries, resolved_brightness) {
                Ok(f) => f,
                Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
            }
        }
        (None, Some(active_preset)) => {
            let base_color = base.unwrap_or(DEFAULT_PER_KEY_BASE);
            let accent_color = accent.unwrap_or(DEFAULT_PER_KEY_ACCENT);
            let built = match PerKeyLightingFrame::from_preset(
                active_preset,
                accent_color,
                base_color,
                resolved_brightness,
            ) {
                Ok(f) => f,
                Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
            };
            if overrides.is_empty() {
                built
            } else {
                let mut entries = built.entries;
                entries.extend_from_slice(overrides);
                match PerKeyLightingFrame::new(entries, resolved_brightness) {
                    Ok(f) => f,
                    Err(err) => {
                        return CliOutput::error(EXIT_USAGE, options.json, &err.to_string())
                    }
                }
            }
        }
        (None, None) => {
            let mut entries = Vec::new();
            if let Some(base_color) = base {
                for &key_code in tkl_matrix_keys() {
                    entries.push(KeyLedColor {
                        key_code,
                        color: base_color,
                    });
                }
            }
            entries.extend_from_slice(overrides);
            match PerKeyLightingFrame::new(entries, resolved_brightness) {
                Ok(f) => f,
                Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
            }
        }
    };

    if let Err(err) = backend.set_per_key_lighting(idx, &frame) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }

    if let Some(save_name) = save_theme_name {
        let custom = match CustomPerKeyTheme::new(save_name.to_string(), frame.entries.clone()) {
            Ok(t) => t,
            Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
        };
        if let Err(err) = backend.save_theme(custom) {
            return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
        }
    }

    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-keys".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            (
                "preset".into(),
                preset.map_or(JsonValue::Null, |p| JsonValue::String(p.slug().to_string())),
            ),
            (
                "theme".into(),
                theme_name.map_or(JsonValue::Null, |t| JsonValue::String(t.to_string())),
            ),
            (
                "saved_theme".into(),
                save_theme_name.map_or(JsonValue::Null, |t| JsonValue::String(t.to_string())),
            ),
            ("key_count".into(), JsonValue::Int(frame.len() as i64)),
            (
                "brightness".into(),
                JsonValue::Int(i64::from(frame.brightness)),
            ),
            ("applied".into(), JsonValue::Bool(true)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }

    let preset_part = preset.map_or_else(String::new, |p| format!("preset={}, ", p.slug()));
    let theme_part = theme_name.map_or_else(String::new, |t| format!("theme={t}, "));
    let save_part = save_theme_name.map_or_else(String::new, |t| format!(", saved={t}"));
    CliOutput::ok_stdout(format!(
        "{} ({}): per-key RGB applied ({preset_part}{theme_part}keys={}, brightness={}%{save_part})\n",
        dev.name,
        dev.id,
        frame.len(),
        frame.brightness
    ))
}

fn run_list_themes<B: CliBackend>(options: &CliOptions, backend: &B) -> CliOutput {
    let themes = match backend.list_themes() {
        Ok(list) => list,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    if options.json {
        let items = themes
            .iter()
            .map(|t| {
                JsonValue::Object(vec![
                    ("name".into(), JsonValue::String(t.name().to_string())),
                    ("key_count".into(), JsonValue::Int(t.len() as i64)),
                ])
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("list-themes".into())),
            ("themes".into(), JsonValue::Array(items)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    if themes.is_empty() {
        return CliOutput::ok_stdout("No custom per-key RGB themes saved.\n".to_string());
    }
    let mut out = String::new();
    for theme in themes {
        out.push_str(&format!("{} ({} keys)\n", theme.name(), theme.len()));
    }
    CliOutput::ok_stdout(out)
}

fn run_set_button<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    control_id: u16,
    action: &ButtonAction,
    macro_steps: Option<&[MacroStep]>,
    macro_sector: Option<u16>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::ProgrammableControls,
        "set-button",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let macro_written = match backend.set_button(idx, control_id, action, macro_steps, macro_sector)
    {
        Ok(info) => info,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    let action_label = format!("{action:?}");
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-button".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("control_id".into(), JsonValue::Int(i64::from(control_id))),
            ("action".into(), JsonValue::String(action_label)),
            (
                "macro_sector".into(),
                macro_written
                    .as_ref()
                    .map_or(JsonValue::Null, |(_, s)| JsonValue::Int(i64::from(*s))),
            ),
            (
                "macro_backup_epoch_secs".into(),
                macro_written.as_ref().map_or(JsonValue::Null, |(b, _)| {
                    JsonValue::Int(b.captured_at_epoch_secs as i64)
                }),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    let macro_part = macro_written
        .as_ref()
        .map_or_else(String::new, |(_, s)| format!(" (macro sector {s})"));
    CliOutput::ok_stdout(format!(
        "{} ({}): control 0x{control_id:04X} set to {action_label}{macro_part}\n",
        dev.name, dev.id
    ))
}

fn run_set_gamemode<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    disabled_mask: u8,
    disabled_usages: &[u8],
    enable_all: bool,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::GameMode,
        "set-gamemode",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let config = if enable_all {
        GameModeConfig::off()
    } else {
        match GameModeConfig::new(disabled_mask, disabled_usages.to_vec()) {
            Ok(cfg) => cfg,
            Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
        }
    };
    if let Err(err) = backend.set_game_mode(idx, &config) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let usages_json = config
            .disabled_usages()
            .iter()
            .map(|&u| JsonValue::Int(i64::from(u)))
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-gamemode".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("enabled".into(), JsonValue::Bool(config.is_enabled())),
            (
                "disabled_mask".into(),
                JsonValue::Int(i64::from(config.disabled_mask())),
            ),
            ("disabled_usages".into(), JsonValue::Array(usages_json)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    if enable_all {
        CliOutput::ok_stdout(format!(
            "{} ({}): Game Mode disabled (all keys enabled)\n",
            dev.name, dev.id
        ))
    } else {
        CliOutput::ok_stdout(format!(
            "{} ({}): Game Mode updated (mask=0x{:02X}, usages={})\n",
            dev.name,
            dev.id,
            config.disabled_mask(),
            config.disabled_usages().len()
        ))
    }
}

fn run_set_fn_inversion<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    inverted: bool,
    host: Option<u8>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::FnInversion,
        "set-fn-inversion",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    if let Err(err) = backend.set_fn_inversion(idx, inverted, host) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            (
                "command".into(),
                JsonValue::String("set-fn-inversion".into()),
            ),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("inverted".into(), JsonValue::Bool(inverted)),
            (
                "host_index".into(),
                host.map_or(JsonValue::Null, |h| JsonValue::Int(i64::from(h))),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): Fn inversion set to {}\n",
        dev.name,
        dev.id,
        if inverted { "on" } else { "off" }
    ))
}

fn run_get_fn_inversion<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    host: Option<u8>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::FnInversion,
        "get-fn-inversion",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let state = match backend.get_fn_inversion(idx, host) {
        Ok(s) => s,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            (
                "command".into(),
                JsonValue::String("get-fn-inversion".into()),
            ),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("inverted".into(), JsonValue::Bool(state.inverted)),
            (
                "default_inverted".into(),
                state
                    .default_inverted
                    .map_or(JsonValue::Null, JsonValue::Bool),
            ),
            (
                "host_index".into(),
                state
                    .host_index
                    .map_or(JsonValue::Null, |h| JsonValue::Int(i64::from(h))),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): Fn inversion is {}\n",
        dev.name,
        dev.id,
        if state.inverted { "on" } else { "off" }
    ))
}

fn run_get_eq<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::HeadsetEqualizer,
        "get-eq",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let diag = match backend.read_equalizer_diagnostics(idx) {
        Ok(d) => d,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    let active_gains = diag.active_gains_db().unwrap_or(&[]);
    if options.json {
        let bands_json = diag
            .frequencies_hz
            .iter()
            .zip(active_gains.iter())
            .map(|(&frequency_hz, &gain_db)| {
                JsonValue::Object(vec![
                    (
                        "frequency_hz".into(),
                        JsonValue::Int(i64::from(frequency_hz)),
                    ),
                    ("gain_db".into(), JsonValue::Int(i64::from(gain_db))),
                ])
            })
            .collect();
        let freqs_json = diag
            .frequencies_hz
            .iter()
            .map(|&f| JsonValue::Int(i64::from(f)))
            .collect();
        let opt_gains = |g: &Option<Vec<i8>>| match g {
            Some(list) => {
                JsonValue::Array(list.iter().map(|&v| JsonValue::Int(i64::from(v))).collect())
            }
            None => JsonValue::Null,
        };
        let gains_json = active_gains
            .iter()
            .map(|&g| JsonValue::Int(i64::from(g)))
            .collect();
        let caps_json = JsonValue::Object(vec![
            (
                "raw".into(),
                JsonValue::String(format!("0x{:02X}", diag.header.capabilities.raw)),
            ),
            (
                "stored_as_gains".into(),
                JsonValue::Bool(diag.header.capabilities.stored_as_gains),
            ),
            (
                "stored_as_coefficients".into(),
                JsonValue::Bool(diag.header.capabilities.stored_as_coefficients),
            ),
        ]);
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("get-eq".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            (
                "band_count".into(),
                JsonValue::Int(i64::from(diag.header.band_count)),
            ),
            (
                "db_min".into(),
                JsonValue::Int(i64::from(diag.header.db_min)),
            ),
            (
                "db_max".into(),
                JsonValue::Int(i64::from(diag.header.db_max)),
            ),
            ("capabilities".into(), caps_json),
            ("frequencies_hz".into(), JsonValue::Array(freqs_json)),
            ("ram_gains_db".into(), opt_gains(&diag.ram_gains_db)),
            ("eeprom_gains_db".into(), opt_gains(&diag.eeprom_gains_db)),
            ("gains_db".into(), JsonValue::Array(gains_json)),
            ("bands".into(), JsonValue::Array(bands_json)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    let fmt_gains = |gains: Option<&[i8]>| -> String {
        match gains {
            Some(list) => diag
                .frequencies_hz
                .iter()
                .zip(list.iter())
                .map(|(f, g)| format!("{f}Hz={g:+}dB"))
                .collect::<Vec<_>>()
                .join(", "),
            None => "unsupported".to_string(),
        }
    };
    CliOutput::ok_stdout(format!(
        "{} ({}): EQ {} bands [{}..={} dB] caps=0x{:02X} (stored_as_gains={}, stored_as_coefficients={})\n  ram:    {}\n  eeprom: {}\n",
        dev.name,
        dev.id,
        diag.header.band_count,
        diag.header.db_min,
        diag.header.db_max,
        diag.header.capabilities.raw,
        diag.header.capabilities.stored_as_gains,
        diag.header.capabilities.stored_as_coefficients,
        fmt_gains(diag.ram_gains_db.as_deref()),
        fmt_gains(diag.eeprom_gains_db.as_deref()),
    ))
}

fn run_set_eq<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    preset: Option<HeadsetEqPreset>,
    gains_db: Option<&[i8]>,
    persistence: EqGainPersistence,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::HeadsetEqualizer,
        "set-eq",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    {
        let dev = &backend.list_devices()[idx];
        if dev.read_only {
            let reason = dev
                .read_only_reason
                .as_deref()
                .unwrap_or("device is locked in read-only mode");
            return CliOutput::error(EXIT_RUNTIME, options.json, reason);
        }
    }
    let current = match backend.read_equalizer(idx) {
        Ok(cfg) => cfg,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let target_gains = match (preset, gains_db) {
        (Some(p), None) => p.gains_for(&current.info),
        (None, Some(list)) => list.to_vec(),
        _ => {
            return CliOutput::error(
                EXIT_USAGE,
                options.json,
                "specify either --preset or explicit EQ gains",
            )
        }
    };
    let updated = match HeadsetEqConfig::new(current.info, target_gains) {
        Ok(cfg) => cfg,
        Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
    };
    let write_res = match persistence {
        EqGainPersistence::VolatileAndNonVolatile => backend.set_equalizer(idx, &updated),
        explicit => backend.set_equalizer_with_persistence(idx, &updated, explicit),
    };
    if let Err(err) = write_res {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let gains_json = updated
            .gains_db
            .iter()
            .map(|&g| JsonValue::Int(i64::from(g)))
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-eq".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            (
                "preset".into(),
                preset.map_or(JsonValue::Null, |p| JsonValue::String(p.as_str().into())),
            ),
            (
                "persistence".into(),
                JsonValue::String(persistence.as_str().into()),
            ),
            ("gains_db".into(), JsonValue::Array(gains_json)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    let gains_label = updated
        .gains_db
        .iter()
        .map(|g| format!("{g}"))
        .collect::<Vec<_>>()
        .join(",");
    let preset_suffix = preset.map_or_else(String::new, |p| format!("preset={}, ", p.as_str()));
    CliOutput::ok_stdout(format!(
        "{} ({}): EQ set ({preset_suffix}persistence={}, gains=[{gains_label}] dB)\n",
        dev.name,
        dev.id,
        persistence.as_str()
    ))
}

fn run_set_auto_off<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    timeout: AutoPowerOffTimeout,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::HeadsetAutoPowerOff,
        "set-auto-off",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    if let Err(err) = backend.set_auto_power_off(idx, timeout) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("set-auto-off".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            (
                "minutes".into(),
                JsonValue::Int(i64::from(timeout.as_minutes())),
            ),
            ("disabled".into(), JsonValue::Bool(timeout.is_disabled())),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): auto-power-off set to {timeout}\n",
        dev.name, dev.id
    ))
}

fn run_backups<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    let filter_id = if let Some(sel) = options.device.as_deref() {
        match resolve_device_selector(backend.list_devices(), sel) {
            Ok(idx) => Some(backend.list_devices()[idx].id.clone()),
            Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
        }
    } else {
        None
    };
    let backups = match backend.list_backups(filter_id.as_deref()) {
        Ok(list) => list,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    if options.json {
        let items = backups
            .iter()
            .map(|b| {
                JsonValue::Object(vec![
                    ("device_id".into(), JsonValue::String(b.device_id.clone())),
                    ("slot".into(), JsonValue::Int(i64::from(b.slot + 1))),
                    (
                        "captured_at_epoch_secs".into(),
                        JsonValue::Int(b.captured_at_epoch_secs as i64),
                    ),
                    (
                        "profile_name".into(),
                        JsonValue::String(b.profile.name.clone()),
                    ),
                ])
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("backups".into())),
            ("backups".into(), JsonValue::Array(items)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    if backups.is_empty() {
        return CliOutput::ok_stdout("No onboard profile backups found.\n".to_string());
    }
    let mut out = String::new();
    for b in backups {
        out.push_str(&format!(
            "{} slot={} ts={} name={}\n",
            b.device_id,
            b.slot + 1,
            b.captured_at_epoch_secs,
            b.profile.name
        ));
    }
    CliOutput::ok_stdout(out)
}

fn run_restore_backup<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    slot_one_based: Option<u8>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::OnboardProfiles,
        "restore-backup",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let (safety_backup, restored) = match backend.restore_backup(idx, slot_one_based) {
        Ok(pair) => pair,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("restore-backup".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("slot".into(), JsonValue::Int(i64::from(restored.slot + 1))),
            (
                "safety_backup_epoch_secs".into(),
                JsonValue::Int(safety_backup.captured_at_epoch_secs as i64),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): restored slot {} (pre-restore backup saved at ts={})\n",
        dev.name,
        dev.id,
        restored.slot + 1,
        safety_backup.captured_at_epoch_secs
    ))
}

fn run_export_profile<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    raw_path: &str,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::OnboardProfiles,
        "export-profile",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let (slot, profile) = match backend.read_active_profile(idx) {
        Ok(pair) => pair,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    let path = Path::new(raw_path);
    if let Err(err) = export_profile_to_file(path, &dev.id, &profile) {
        return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string());
    }
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("export-profile".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("slot".into(), JsonValue::Int(i64::from(slot + 1))),
            ("path".into(), JsonValue::String(raw_path.to_string())),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): exported slot {} to {raw_path}\n",
        dev.name,
        dev.id,
        slot + 1
    ))
}

fn run_import_profile<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    raw_path: &str,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::OnboardProfiles,
        "import-profile",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let (safety_backup, profile) = match backend.import_profile(idx, Path::new(raw_path)) {
        Ok(pair) => pair,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    let dev = &backend.list_devices()[idx];
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("import-profile".into())),
            ("device".into(), JsonValue::String(dev.id.clone())),
            ("slot".into(), JsonValue::Int(i64::from(profile.slot + 1))),
            ("path".into(), JsonValue::String(raw_path.to_string())),
            (
                "safety_backup_epoch_secs".into(),
                JsonValue::Int(safety_backup.captured_at_epoch_secs as i64),
            ),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "{} ({}): imported slot {} from {raw_path} (pre-import backup saved at ts={})\n",
        dev.name,
        dev.id,
        profile.slot + 1,
        safety_backup.captured_at_epoch_secs
    ))
}

fn run_sync_rgb<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    effect: LightingEffect,
    brightness: Option<u8>,
) -> CliOutput {
    let report = backend.sync_lighting_all(effect, brightness);
    let synced = report.synced_count();
    let skipped = report.skipped_count();
    let failed = report.failed_count();
    let ok = synced > 0 && failed == 0;
    let exit_code = if ok { EXIT_OK } else { EXIT_RUNTIME };
    let sample_cfg = LightingConfig {
        zone_id: 0,
        effect,
        brightness: brightness.unwrap_or(if matches!(effect, LightingEffect::Off) {
            0
        } else {
            DEFAULT_RGB_BRIGHTNESS
        }),
    };
    let (eff_name, color_val, period_val) = describe_effect(&sample_cfg);

    if options.json {
        let items = report
            .results
            .iter()
            .map(|r| {
                let mut fields = vec![
                    ("id".into(), JsonValue::String(r.device_id.clone())),
                    ("name".into(), JsonValue::String(r.device_name.clone())),
                ];
                match &r.outcome {
                    LightingSyncOutcome::Synced => {
                        fields.push(("outcome".into(), JsonValue::String("synced".into())));
                    }
                    LightingSyncOutcome::Skipped { reason } => {
                        fields.push(("outcome".into(), JsonValue::String("skipped".into())));
                        fields.push(("reason".into(), JsonValue::String(reason.clone())));
                    }
                    LightingSyncOutcome::Failed { error } => {
                        fields.push(("outcome".into(), JsonValue::String("failed".into())));
                        fields.push(("error".into(), JsonValue::String(error.clone())));
                    }
                }
                JsonValue::Object(fields)
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(ok)),
            ("command".into(), JsonValue::String("sync-rgb".into())),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            ("effect".into(), JsonValue::String(eff_name.into())),
            (
                "color".into(),
                color_val.map_or(JsonValue::Null, JsonValue::String),
            ),
            (
                "period_ms".into(),
                period_val.map_or(JsonValue::Null, |p| JsonValue::Int(i64::from(p))),
            ),
            (
                "brightness".into(),
                JsonValue::Int(i64::from(sample_cfg.brightness)),
            ),
            ("synced".into(), JsonValue::Int(synced as i64)),
            ("skipped".into(), JsonValue::Int(skipped as i64)),
            ("failed".into(), JsonValue::Int(failed as i64)),
            ("results".into(), JsonValue::Array(items)),
        ]);
        return CliOutput {
            exit_code,
            stdout: serialize_json(&root),
            stderr: String::new(),
        };
    }

    let mut out = format!(
        "Synced LIGHTSYNC RGB ({eff_name}) across {synced} device(s) ({skipped} skipped, {failed} failed)\n"
    );
    for r in &report.results {
        match &r.outcome {
            LightingSyncOutcome::Synced => {
                out.push_str(&format!("  [synced] {} ({})\n", r.device_name, r.device_id));
            }
            LightingSyncOutcome::Skipped { reason } => {
                out.push_str(&format!(
                    "  [skipped] {} ({}): {reason}\n",
                    r.device_name, r.device_id
                ));
            }
            LightingSyncOutcome::Failed { error } => {
                out.push_str(&format!(
                    "  [failed] {} ({}): {error}\n",
                    r.device_name, r.device_id
                ));
            }
        }
    }
    CliOutput {
        exit_code,
        stdout: out,
        stderr: String::new(),
    }
}

fn run_set_battery_alert<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    config: BatteryAlertConfig,
) -> CliOutput {
    let persisted = match backend.set_battery_alert(config) {
        Ok(p) => p,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            (
                "command".into(),
                JsonValue::String("set-battery-alert".into()),
            ),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            ("enabled".into(), JsonValue::Bool(config.enabled)),
            (
                "threshold_percent".into(),
                JsonValue::Int(i64::from(config.threshold_percent)),
            ),
            ("persisted".into(), JsonValue::Bool(persisted)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    if config.enabled {
        CliOutput::ok_stdout(format!(
            "Battery alert enabled at {}% (persisted={persisted})\n",
            config.threshold_percent
        ))
    } else {
        CliOutput::ok_stdout(format!("Battery alert disabled (persisted={persisted})\n"))
    }
}

fn run_daemon_once<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    let is_live = backend.mode() == "live";
    let foreground_app = if is_live {
        win32_shell::query_foreground_process_name()
    } else {
        backend.foreground_process_override().map(str::to_string)
    };
    let auto_switch_applied = backend.apply_auto_switch(foreground_app.as_deref());
    let alert_cfg = backend.battery_alert_config();
    let mut tracker = BatteryAlertTracker::new();
    let mut devices_checked = 0usize;
    let mut alerts_emitted = Vec::new();
    let count = backend.list_devices().len();
    for idx in 0..count {
        if let Ok(Some(status)) = backend.read_battery(idx) {
            devices_checked += 1;
            let dev = &backend.list_devices()[idx];
            if let Some(ev) = tracker.evaluate(&dev.id, &dev.name, status, &alert_cfg) {
                if is_live {
                    let body = format!("{} is at {}% battery.", ev.device_name, ev.percentage);
                    let _ =
                        win32_shell::send_desktop_notification("LibreGHub — Low Battery", &body);
                }
                alerts_emitted.push(ev);
            }
        }
    }
    if options.json {
        let alert_items = alerts_emitted
            .iter()
            .map(|ev| {
                JsonValue::Object(vec![
                    ("id".into(), JsonValue::String(ev.device_id.clone())),
                    ("name".into(), JsonValue::String(ev.device_name.clone())),
                    (
                        "battery_percent".into(),
                        JsonValue::Int(i64::from(ev.percentage)),
                    ),
                    (
                        "threshold_percent".into(),
                        JsonValue::Int(i64::from(ev.threshold_percent)),
                    ),
                ])
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("daemon".into())),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            (
                "foreground_app".into(),
                foreground_app.map_or(JsonValue::Null, JsonValue::String),
            ),
            (
                "auto_switch_applied".into(),
                JsonValue::Bool(auto_switch_applied),
            ),
            (
                "devices_checked".into(),
                JsonValue::Int(devices_checked as i64),
            ),
            (
                "alerts_emitted".into(),
                JsonValue::Int(alerts_emitted.len() as i64),
            ),
            ("alerts".into(), JsonValue::Array(alert_items)),
        ]);
        return CliOutput::ok_stdout(serialize_json(&root));
    }
    CliOutput::ok_stdout(format!(
        "Daemon tick complete: devices_checked={devices_checked} auto_switch={auto_switch_applied} alerts_emitted={}\n",
        alerts_emitted.len()
    ))
}

fn describe_effect(cfg: &LightingConfig) -> (&'static str, Option<String>, Option<u16>) {
    match cfg.effect {
        LightingEffect::Off => ("off", None, None),
        LightingEffect::Static { color } => ("static", Some(color.to_string()), None),
        LightingEffect::Breathing { color, period_ms } => {
            ("breathing", Some(color.to_string()), Some(period_ms))
        }
        LightingEffect::ColorCycle { period_ms } => ("cycle", None, Some(period_ms)),
    }
}

fn device_to_json(index: usize, dev: &CliDeviceSnapshot) -> JsonValue {
    let caps = dev
        .capabilities
        .iter()
        .map(|cap| JsonValue::String(capability_label(*cap).into()))
        .collect();
    JsonValue::Object(vec![
        ("index".into(), JsonValue::Int((index + 1) as i64)),
        ("id".into(), JsonValue::String(dev.id.clone())),
        ("name".into(), JsonValue::String(dev.name.clone())),
        ("kind".into(), JsonValue::String(dev.kind.to_string())),
        ("usb_id".into(), JsonValue::String(dev.usb_id.to_string())),
        (
            "connection".into(),
            JsonValue::String(dev.connection_mode.to_string()),
        ),
        (
            "battery_percent".into(),
            dev.battery
                .map_or(JsonValue::Null, |b| JsonValue::Int(i64::from(b.percentage))),
        ),
        (
            "charging".into(),
            dev.battery.map_or(JsonValue::Null, |b| {
                JsonValue::String(b.charging_state.to_string())
            }),
        ),
        (
            "dpi_x".into(),
            dev.dpi
                .map_or(JsonValue::Null, |d| JsonValue::Int(i64::from(d.x))),
        ),
        (
            "dpi_y".into(),
            dev.dpi
                .map_or(JsonValue::Null, |d| JsonValue::Int(i64::from(d.y))),
        ),
        (
            "polling_hz".into(),
            dev.polling_rate
                .map_or(JsonValue::Null, |r| JsonValue::Int(i64::from(r.as_hz()))),
        ),
        (
            "active_profile_slot".into(),
            dev.active_profile_slot
                .map_or(JsonValue::Null, |s| JsonValue::Int(i64::from(s))),
        ),
        (
            "profile_count".into(),
            dev.profile_count
                .map_or(JsonValue::Null, |c| JsonValue::Int(i64::from(c))),
        ),
        (
            "sidetone_percent".into(),
            dev.sidetone.map_or(JsonValue::Null, |s| {
                JsonValue::Int(i64::from(s.as_percent()))
            }),
        ),
        (
            "fn_inversion".into(),
            dev.fn_inversion.map_or(JsonValue::Null, JsonValue::Bool),
        ),
        ("read_only".into(), JsonValue::Bool(dev.read_only)),
        (
            "read_only_reason".into(),
            dev.read_only_reason
                .as_deref()
                .map_or(JsonValue::Null, |r| JsonValue::String(r.to_string())),
        ),
        ("capabilities".into(), JsonValue::Array(caps)),
    ])
}

fn capability_label(cap: DeviceCapability) -> &'static str {
    match cap {
        DeviceCapability::Dpi => "dpi",
        DeviceCapability::ExtendedDpi => "extended_dpi",
        DeviceCapability::PollingRate => "polling_rate",
        DeviceCapability::HighSpeedPolling => "high_speed_polling",
        DeviceCapability::OnboardProfiles => "onboard_profiles",
        DeviceCapability::ProgrammableControls => "programmable_controls",
        DeviceCapability::RgbLighting => "rgb_lighting",
        DeviceCapability::PerKeyRgb => "per_key_rgb",
        DeviceCapability::BatteryStatus => "battery_status",
        DeviceCapability::HeadsetSidetone => "headset_sidetone",
        DeviceCapability::HeadsetEqualizer => "headset_equalizer",
        DeviceCapability::HeadsetAutoPowerOff => "headset_auto_power_off",
        DeviceCapability::GameMode => "game_mode",
        DeviceCapability::FnInversion => "fn_inversion",
    }
}

fn run_profiles<B: CliBackend>(options: &CliOptions, backend: &B) -> CliOutput {
    let profiles = match backend.list_software_profiles() {
        Ok(list) => list,
        Err(err) => return CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    };
    if options.json {
        let items = profiles
            .iter()
            .map(|p| {
                JsonValue::Object(vec![
                    ("id".into(), JsonValue::String(p.id.clone())),
                    ("device_id".into(), JsonValue::String(p.device_id.clone())),
                    ("name".into(), JsonValue::String(p.name.clone())),
                    (
                        "is_persistent_default".into(),
                        JsonValue::Bool(p.is_persistent_default),
                    ),
                    (
                        "angle_snapping".into(),
                        p.angle_snapping.map_or(JsonValue::Null, JsonValue::Bool),
                    ),
                    (
                        "lighting_zones".into(),
                        JsonValue::Int(p.lighting_zones.len() as i64),
                    ),
                ])
            })
            .collect();
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            ("command".into(), JsonValue::String("profiles".into())),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            ("count".into(), JsonValue::Int(profiles.len() as i64)),
            ("profiles".into(), JsonValue::Array(items)),
        ]);
        CliOutput::ok_stdout(serialize_json(&root))
    } else {
        let mut out = format!("{} software profile(s):\n", profiles.len());
        for p in &profiles {
            out.push_str(&format!(
                "  {} ({}) -> {}{}\n",
                p.id,
                p.name,
                p.device_id,
                if p.is_persistent_default {
                    " [default]"
                } else {
                    ""
                }
            ));
        }
        CliOutput::ok_stdout(out)
    }
}

fn resolve_profile_device<B: CliBackend>(
    options: &CliOptions,
    backend: &B,
    id: &str,
) -> Result<usize, String> {
    if let Some(sel) = options.device.as_deref() {
        return resolve_device_selector(backend.list_devices(), sel);
    }
    let profiles = backend
        .list_software_profiles()
        .map_err(|e| e.to_string())?;
    let profile = profiles
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("software profile '{id}' not found"))?;
    resolve_device_selector(backend.list_devices(), &profile.device_id)
}

fn run_apply_profile<B: CliBackend>(options: &CliOptions, backend: &mut B, id: &str) -> CliOutput {
    let idx = match resolve_profile_device(options, backend, id) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    match backend.apply_software_profile(idx, id) {
        Ok(summary) => {
            let dev = &backend.list_devices()[idx];
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    ("command".into(), JsonValue::String("apply-profile".into())),
                    ("device_id".into(), JsonValue::String(dev.id.clone())),
                    ("profile_id".into(), JsonValue::String(id.into())),
                    ("dpi_applied".into(), JsonValue::Bool(summary.dpi_applied)),
                    (
                        "angle_snapping_applied".into(),
                        JsonValue::Bool(summary.angle_snapping_applied),
                    ),
                    (
                        "smart_shift_applied".into(),
                        JsonValue::Bool(summary.smart_shift_applied),
                    ),
                    (
                        "polling_rate_applied".into(),
                        JsonValue::Bool(summary.polling_rate_applied),
                    ),
                    (
                        "zones_applied".into(),
                        JsonValue::Int(summary.zones_applied as i64),
                    ),
                    (
                        "read_only_skipped".into(),
                        JsonValue::Bool(summary.read_only_skipped),
                    ),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Applied software profile '{id}' to {}.\n",
                    dev.name
                ))
            }
        }
        Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    }
}

fn run_copy_to_onboard<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    id: &str,
    slot: u8,
) -> CliOutput {
    let idx = match resolve_profile_device(options, backend, id) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    match backend.copy_software_profile_to_onboard(idx, id, slot) {
        Ok((backup, verified)) => {
            let dev = &backend.list_devices()[idx];
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    (
                        "command".into(),
                        JsonValue::String("copy-to-onboard".into()),
                    ),
                    ("device_id".into(), JsonValue::String(dev.id.clone())),
                    ("profile_id".into(), JsonValue::String(id.into())),
                    ("slot".into(), JsonValue::Int(i64::from(slot))),
                    ("verified_name".into(), JsonValue::String(verified.name)),
                    (
                        "backup_slot".into(),
                        JsonValue::Int(i64::from(backup.slot + 1)),
                    ),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Copied profile '{id}' to slot {slot} on {} (backed up and verified).\n",
                    dev.name
                ))
            }
        }
        Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    }
}

fn run_set_angle_snapping<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    enabled: bool,
) -> CliOutput {
    let idx = match resolve_device_selector(
        backend.list_devices(),
        options.device.as_deref().unwrap_or("mouse"),
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    match backend.set_angle_snapping(idx, enabled) {
        Ok(()) => {
            let dev = &backend.list_devices()[idx];
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    (
                        "command".into(),
                        JsonValue::String("set-angle-snapping".into()),
                    ),
                    ("device_id".into(), JsonValue::String(dev.id.clone())),
                    ("enabled".into(), JsonValue::Bool(enabled)),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Set angle snapping {} on {}.\n",
                    if enabled { "on" } else { "off" },
                    dev.name
                ))
            }
        }
        Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    }
}

fn run_set_smart_shift<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    config: SmartShiftConfig,
) -> CliOutput {
    let idx = match resolve_device_selector(
        backend.list_devices(),
        options.device.as_deref().unwrap_or("mouse"),
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    match backend.set_smart_shift(idx, config) {
        Ok(()) => {
            let dev = &backend.list_devices()[idx];
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    ("command".into(), JsonValue::String("set-smartshift".into())),
                    ("device_id".into(), JsonValue::String(dev.id.clone())),
                    (
                        "mode".into(),
                        JsonValue::String(config.mode.as_str().into()),
                    ),
                    (
                        "threshold".into(),
                        JsonValue::Int(i64::from(config.auto_disengage_threshold)),
                    ),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Set SmartShift {} (threshold {}) on {}.\n",
                    config.mode.as_str(),
                    config.auto_disengage_threshold,
                    dev.name
                ))
            }
        }
        Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    }
}

fn run_set_extended_rgb<B: CliBackend>(
    options: &CliOptions,
    backend: &mut B,
    effect: ExtendedLightingEffect,
    brightness: Option<u8>,
    zone: Option<u8>,
) -> CliOutput {
    let idx = match resolve_target_device(
        backend.list_devices(),
        options.device.as_deref(),
        DeviceCapability::RgbLighting,
        "set-rgb",
    ) {
        Ok(i) => i,
        Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
    };
    let dev = &backend.list_devices()[idx];
    if dev.read_only {
        let reason = dev
            .read_only_reason
            .as_deref()
            .unwrap_or("device is locked in read-only mode");
        return CliOutput::error(EXIT_RUNTIME, options.json, reason);
    }
    let dev_id = dev.id.clone();
    let dev_name = dev.name.clone();
    let zone_id = zone.unwrap_or(0);
    let level = brightness.unwrap_or(DEFAULT_RGB_BRIGHTNESS);
    let effect_label = match effect {
        ExtendedLightingEffect::Wave { .. } => "wave",
        ExtendedLightingEffect::Starlight { .. } => "starlight",
        ExtendedLightingEffect::Ripple { .. } => "ripple",
        ExtendedLightingEffect::ScreenSampler => "screen_sampler",
        ExtendedLightingEffect::AudioVisualizer => "audio_visualizer",
        _ => "extended",
    };
    if matches!(
        effect,
        ExtendedLightingEffect::ScreenSampler | ExtendedLightingEffect::AudioVisualizer
    ) {
        if options.json {
            let root = JsonValue::Object(vec![
                ("ok".into(), JsonValue::Bool(true)),
                ("command".into(), JsonValue::String("set-rgb".into())),
                ("device_id".into(), JsonValue::String(dev_id)),
                ("effect".into(), JsonValue::String(effect_label.into())),
                ("zone".into(), JsonValue::Int(i64::from(zone_id))),
                ("ram_stream_mode".into(), JsonValue::Bool(true)),
            ]);
            return CliOutput::ok_stdout(serialize_json(&root));
        }
        return CliOutput::ok_stdout(format!(
            "Selected RAM-only dynamic RGB mode '{effect_label}' for {dev_name} (zone {zone_id}).\n"
        ));
    }
    let cfg = match ZoneLightingConfig::new(zone_id, effect, level, None) {
        Ok(c) => c,
        Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
    };
    match backend.set_zone_lighting(idx, &cfg) {
        Ok(()) => {
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    ("command".into(), JsonValue::String("set-rgb".into())),
                    ("device_id".into(), JsonValue::String(dev_id)),
                    ("effect".into(), JsonValue::String(effect_label.into())),
                    ("zone".into(), JsonValue::Int(i64::from(zone_id))),
                    ("brightness".into(), JsonValue::Int(i64::from(level))),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Set extended RGB '{effect_label}' on {dev_name} (zone {zone_id}, {level}%).\n"
                ))
            }
        }
        Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    }
}

fn run_export_apo(
    options: &CliOptions,
    preset_name: &str,
    out: &str,
    target: AudioBridgeTarget,
) -> CliOutput {
    let preset = match AcousticDspPreset::from_name(preset_name) {
        Ok(p) => p,
        Err(err) => return CliOutput::error(EXIT_USAGE, options.json, &err.to_string()),
    };
    let path = Path::new(out);
    let res = match target {
        AudioBridgeTarget::EqualizerApo => AudioBridgeExporter::export_equalizer_apo(&preset, path),
        AudioBridgeTarget::PipeWire => {
            AudioBridgeExporter::export_pipewire_filter_chain(&preset, path)
        }
        AudioBridgeTarget::CoreAudioAu => {
            AudioBridgeExporter::export_coreaudio_au_json(&preset, path)
        }
    };
    let target_str = match target {
        AudioBridgeTarget::EqualizerApo => "apo",
        AudioBridgeTarget::PipeWire => "pipewire",
        AudioBridgeTarget::CoreAudioAu => "coreaudio",
    };
    match res {
        Ok(()) => {
            if options.json {
                let root = JsonValue::Object(vec![
                    ("ok".into(), JsonValue::Bool(true)),
                    ("command".into(), JsonValue::String("export-apo".into())),
                    ("preset".into(), JsonValue::String(preset.name)),
                    ("target".into(), JsonValue::String(target_str.into())),
                    ("out".into(), JsonValue::String(out.into())),
                ]);
                CliOutput::ok_stdout(serialize_json(&root))
            } else {
                CliOutput::ok_stdout(format!(
                    "Exported DSP preset '{}' ({target_str}) to {out}.\n",
                    preset.name
                ))
            }
        }
        Err(err) => CliOutput::error(EXIT_RUNTIME, options.json, &err.to_string()),
    }
}

fn run_battery_estimate<B: CliBackend>(options: &CliOptions, backend: &mut B) -> CliOutput {
    let indices: Vec<usize> = if let Some(sel) = options.device.as_deref() {
        match resolve_device_selector(backend.list_devices(), sel) {
            Ok(idx) => vec![idx],
            Err(msg) => return CliOutput::error(EXIT_RUNTIME, options.json, &msg),
        }
    } else {
        (0..backend.list_devices().len()).collect()
    };
    let mut items = Vec::new();
    let mut text = String::new();
    for idx in indices {
        let dev = &backend.list_devices()[idx];
        let Some(status) = dev.battery else {
            continue;
        };
        let rgb_active = dev.supports(DeviceCapability::RgbLighting);
        let Some(est) = estimate_battery_hours(dev.kind, &status, dev.polling_rate, rgb_active)
        else {
            continue;
        };
        text.push_str(&format!(
            "{} ({}): {}% — {}\n",
            dev.name,
            dev.id,
            status.percentage,
            est.label()
        ));
        items.push(JsonValue::Object(vec![
            ("id".into(), JsonValue::String(dev.id.clone())),
            ("name".into(), JsonValue::String(dev.name.clone())),
            (
                "percentage".into(),
                JsonValue::Int(i64::from(status.percentage)),
            ),
            (
                "estimated_hours".into(),
                est.estimated_hours
                    .map_or(JsonValue::Null, |h| JsonValue::Int(i64::from(h))),
            ),
            ("charging".into(), JsonValue::Bool(est.charging)),
            ("low_confidence".into(), JsonValue::Bool(est.low_confidence)),
            ("label".into(), JsonValue::String(est.label())),
        ]));
    }
    if options.json {
        let root = JsonValue::Object(vec![
            ("ok".into(), JsonValue::Bool(true)),
            (
                "command".into(),
                JsonValue::String("battery-estimate".into()),
            ),
            ("mode".into(), JsonValue::String(backend.mode().into())),
            ("devices".into(), JsonValue::Array(items)),
        ]);
        CliOutput::ok_stdout(serialize_json(&root))
    } else {
        CliOutput::ok_stdout(text)
    }
}
