//! Read-only anonymized hardware bug report collector, Markdown/JSON formatter, and atomic writer.

use std::env;
use std::path::{Component, Path};

use data::{serialize_json, write_file_atomic, JsonValue};
use domain::{
    redact_report_text, BugReport, BugReportCapabilities, BugReportDevice, BugReportFeature,
    BugReportOnboardDescription, DomainError, PollingRate, SidetoneLevel,
};
use hid_windows::{sanitize_device_label, NativeHidTransport};
use hidpp::{
    codec::{auto_power_off::MIN_AUTO_POWER_OFF_VERSION, disable_keys::GameModeCapabilities},
    DeviceSession, FeatureId, FeatureSafetyPolicy, HidTransport, MockTransport,
};

/// Reads sensitive environment values solely in memory so redaction strips them if ever encountered.
#[must_use]
pub fn host_redaction_secrets() -> Vec<String> {
    let mut secrets = Vec::new();
    for key in [
        "USER",
        "USERNAME",
        "LOGNAME",
        "HOME",
        "USERPROFILE",
        "HOSTNAME",
        "COMPUTERNAME",
    ] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                secrets.push(trimmed.to_string());
            }
        }
    }
    secrets
}

/// Collects an anonymized read-only [`BugReport`] from the 3 built-in mock devices.
#[must_use]
pub fn collect_mock_bug_report(extra_secrets: &[&str]) -> BugReport {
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
    for (transport, label) in fixtures {
        let mut session = DeviceSession::new(transport);
        devices.push(collect_bug_report_from_session(
            &mut session,
            label,
            extra_secrets,
        ));
    }

    BugReport {
        libreghub_version: env!("CARGO_PKG_VERSION").to_string(),
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
        mode: "mock".to_string(),
        read_only: true,
        interfaces_found: devices.len(),
        devices,
        notes: vec!["No write commands were sent.".to_string()],
    }
    .redacted(extra_secrets)
}

/// Collects an anonymized read-only [`BugReport`] from live USB HID++ 2.0 interfaces.
#[must_use]
pub fn collect_live_bug_report(extra_secrets: &[&str]) -> BugReport {
    let interfaces = match NativeHidTransport::enumerate_interfaces() {
        Ok(list) => list,
        Err(err) => {
            return BugReport {
                libreghub_version: env!("CARGO_PKG_VERSION").to_string(),
                os: env::consts::OS.to_string(),
                arch: env::consts::ARCH.to_string(),
                mode: "live".to_string(),
                read_only: true,
                interfaces_found: 0,
                devices: Vec::new(),
                notes: vec![redact_report_text(&err.to_string(), extra_secrets)],
            }
            .redacted(extra_secrets);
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
                            devices.push(collect_bug_report_from_session(
                                &mut session,
                                &iface.safe_label,
                                extra_secrets,
                            ));
                        }
                        Err(err) => {
                            notes.push(format!(
                                "Failed to open {} (idx 0x{dev_idx:02X}): {}",
                                iface.safe_label,
                                redact_report_text(&err.to_string(), extra_secrets)
                            ));
                        }
                    }
                }
            }
            Err(err) => {
                notes.push(format!(
                    "Probe failed on {}: {}",
                    iface.safe_label,
                    redact_report_text(&err.to_string(), extra_secrets)
                ));
            }
        }
    }

    notes.push("No write commands were sent.".to_string());
    BugReport {
        libreghub_version: env!("CARGO_PKG_VERSION").to_string(),
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
        mode: "live".to_string(),
        read_only: true,
        interfaces_found,
        devices,
        notes,
    }
    .redacted(extra_secrets)
}

/// Probes a single [`DeviceSession`] strictly read-only into an anonymized [`BugReportDevice`].
pub fn collect_bug_report_from_session<T: HidTransport>(
    session: &mut DeviceSession<T>,
    interface_label: &str,
    extra_secrets: &[&str],
) -> BugReportDevice {
    let device_index = session.transport().device_index();
    let usb_id = session.transport().device_info().usb_id.to_string();
    let fallback_name = redact_report_text(
        &sanitize_device_label(&session.transport().device_info().name),
        extra_secrets,
    );
    let fallback_kind = format!("{:?}", session.transport().device_info().kind);
    let safe_iface = redact_report_text(interface_label, extra_secrets);

    match session.discover() {
        Ok(table) => {
            let features = table
                .iter()
                .map(|entry| {
                    let safety = if FeatureSafetyPolicy::is_writable(entry.feature_id) {
                        "known-rw"
                    } else if FeatureSafetyPolicy::is_readable(entry.feature_id) {
                        "known-ro"
                    } else {
                        "unknown"
                    };
                    BugReportFeature {
                        index: entry.index,
                        id_hex: entry.feature_id.to_string(),
                        version: entry.version,
                        flags_hex: format!("0x{:02X}", entry.flags),
                        safety: safety.to_string(),
                    }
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
            let has_per_key = session
                .features()
                .index_of(FeatureId::PER_KEY_LIGHTING)
                .is_some();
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
            let name = redact_report_text(&sanitize_device_label(&identified.name), extra_secrets);
            let device_kind = format!("{:?}", identified.kind);
            let hw = if has_fw_info {
                session.read_hardware_identity().ok()
            } else {
                None
            };
            let model_id_hex = hw.as_ref().map(|h| h.model_id_hex.clone());
            let wpid = model_id_hex.as_deref().and_then(derive_wpid);
            let transport_flags_hex = hw.as_ref().map(|h| format!("0x{:04X}", h.transport_flags));

            let battery = session
                .read_battery_with_source()
                .ok()
                .map(|(fid, b)| format!("{}% {:?} via {fid}", b.percentage, b.charging_state));

            let dpi = if has_ext_dpi {
                let stage = session.read_dpi().ok().and_then(|cfg| cfg.current());
                let caps = session.read_dpi_capabilities().ok();
                match (stage, caps) {
                    (Some(s), Some(c)) => Some(format!(
                        "{}x{} via 0x2202 (independent_y={}, lod={})",
                        s.x, s.y, c.supports_independent_y, c.supports_lod
                    )),
                    (Some(s), None) => Some(format!("{}x{} via 0x2202", s.x, s.y)),
                    (None, Some(c)) => Some(format!(
                        "0x2202 (independent_y={}, lod={})",
                        c.supports_independent_y, c.supports_lod
                    )),
                    (None, None) => Some("0x2202".to_string()),
                }
            } else if has_std_dpi {
                session
                    .read_dpi()
                    .ok()
                    .and_then(|cfg| cfg.current())
                    .map(|s| format!("{}x{} via 0x2201", s.x, s.y))
                    .or_else(|| Some("0x2201".to_string()))
            } else {
                None
            };

            let polling = if has_rate {
                let active = session.read_polling_rate().ok().map(PollingRate::as_hz);
                let supported: Vec<String> = session
                    .read_supported_polling_rates()
                    .ok()
                    .map(|list| list.into_iter().map(|r| r.as_hz().to_string()).collect())
                    .unwrap_or_default();
                match (active, supported.is_empty()) {
                    (Some(hz), false) => Some(format!("{hz} Hz [{}]", supported.join(","))),
                    (Some(hz), true) => Some(format!("{hz} Hz")),
                    (None, false) => Some(format!("[{}] Hz", supported.join(","))),
                    (None, true) => None,
                }
            } else {
                None
            };

            let onboard_description = if has_onboard {
                session.read_onboard_description().ok().map(|desc| {
                    let mode = session.get_onboard_mode().ok().map(|m| format!("{m:?}"));
                    let active_profile_sector = session
                        .get_current_profile_sector()
                        .ok()
                        .map(|s| format!("0x{s:04X}"));
                    BugReportOnboardDescription {
                        memory_model_id: desc.memory_model_id,
                        profile_format_id: desc.profile_format_id,
                        writable_format: desc.is_writable_format(),
                        macro_format_id: desc.macro_format_id,
                        profile_count: desc.profile_count,
                        profile_count_oob: desc.profile_count_oob,
                        button_count: desc.button_count,
                        sector_count: desc.sector_count,
                        sector_size: desc.sector_size,
                        mechanical_layout: desc.mechanical_layout,
                        various_info: desc.various_info,
                        mode,
                        active_profile_sector,
                    }
                })
            } else {
                None
            };

            let rgb = if has_lighting {
                session
                    .discover_lighting_zones()
                    .ok()
                    .filter(|z| !z.is_empty())
                    .map(|zones| format!("{} zone(s)", zones.len()))
            } else {
                None
            };

            let sidetone = if has_sidetone {
                session
                    .read_sidetone()
                    .ok()
                    .map(|s: SidetoneLevel| format!("{}%", s.as_percent()))
            } else {
                None
            };

            let eq = if has_eq {
                session.read_equalizer_diagnostics().ok().map(|diag| {
                    let freqs = diag
                        .frequencies_hz
                        .iter()
                        .map(u16::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    let fmt_gains = |g: Option<&[i8]>| match g {
                        Some(list) => format!(
                            "[{}]",
                            list.iter()
                                .map(i8::to_string)
                                .collect::<Vec<_>>()
                                .join(",")
                        ),
                        None => "unsupported".to_string(),
                    };
                    format!(
                        "{} bands [{}..={} dB] caps=0x{:02X} (stored_as_gains={}, stored_as_coefficients={}) freqs=[{freqs}]Hz ram={} eeprom={}",
                        diag.header.band_count,
                        diag.header.db_min,
                        diag.header.db_max,
                        diag.header.capabilities.raw,
                        diag.header.capabilities.stored_as_gains,
                        diag.header.capabilities.stored_as_coefficients,
                        fmt_gains(diag.ram_gains_db.as_deref()),
                        fmt_gains(diag.eeprom_gains_db.as_deref()),
                    )
                })
            } else {
                None
            };

            let auto_off = if has_auto_off {
                session.read_auto_power_off().ok().map(|t| {
                    let mins = t.as_minutes();
                    if mins == 0 {
                        "Never (0 min)".to_string()
                    } else {
                        format!("{mins} min")
                    }
                })
            } else {
                None
            };

            let game_mode = if has_game_mode {
                session
                    .read_game_mode_capabilities()
                    .ok()
                    .map(|caps| match caps {
                        GameModeCapabilities::Mask(mask) => format!("0x4521 mask=0x{mask:02X}"),
                        GameModeCapabilities::ByUsage { max_disabled } => {
                            format!("0x4522 max_disabled={max_disabled}")
                        }
                    })
            } else {
                None
            };

            let fn_inversion = fn_inversion_fid.and_then(|fid| {
                session
                    .read_fn_inversion(None)
                    .ok()
                    .map(|state| format!("{fid} inverted={}", state.inverted))
            });

            let protocol_version = session
                .protocol_version()
                .map(|v| format!("{}.{}", v.major, v.minor));

            BugReportDevice {
                name,
                device_kind,
                usb_id,
                wpid,
                model_id_hex,
                transport_flags_hex,
                interface_label: safe_iface,
                device_index_hex: format!("0x{device_index:02X}"),
                protocol_version,
                read_only_mode: session.is_read_only(),
                read_only_reason: session
                    .read_only_reason()
                    .map(|r| redact_report_text(r, extra_secrets)),
                features,
                onboard_description,
                capabilities: BugReportCapabilities {
                    battery,
                    dpi,
                    polling,
                    rgb,
                    per_key: has_per_key,
                    eq,
                    auto_off,
                    game_mode,
                    fn_inversion,
                    sidetone,
                },
                error: None,
            }
        }
        Err(err) => BugReportDevice {
            name: fallback_name,
            device_kind: fallback_kind,
            usb_id,
            wpid: None,
            model_id_hex: None,
            transport_flags_hex: None,
            interface_label: safe_iface,
            device_index_hex: format!("0x{device_index:02X}"),
            protocol_version: None,
            read_only_mode: true,
            read_only_reason: session
                .read_only_reason()
                .map(|r| redact_report_text(r, extra_secrets)),
            features: Vec::new(),
            onboard_description: None,
            capabilities: BugReportCapabilities::default(),
            error: Some(redact_report_text(&err.to_string(), extra_secrets)),
        },
    }
}

/// Formats an anonymized [`BugReport`] as JSON.
#[must_use]
pub fn format_bug_report_json(report: &BugReport) -> String {
    let safe = report.clone().redacted(&[]);
    let devices_json = safe
        .devices
        .iter()
        .map(|dev| {
            let features_json = dev
                .features
                .iter()
                .map(|f| {
                    JsonValue::Object(vec![
                        ("index".into(), JsonValue::Int(i64::from(f.index))),
                        ("id".into(), JsonValue::String(f.id_hex.clone())),
                        ("version".into(), JsonValue::Int(i64::from(f.version))),
                        ("flags".into(), JsonValue::String(f.flags_hex.clone())),
                        ("safety".into(), JsonValue::String(f.safety.clone())),
                    ])
                })
                .collect();

            let onboard_json = dev
                .onboard_description
                .as_ref()
                .map_or(JsonValue::Null, |ob| {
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
                            "macro_format_id".into(),
                            JsonValue::Int(i64::from(ob.macro_format_id)),
                        ),
                        (
                            "profile_count".into(),
                            JsonValue::Int(i64::from(ob.profile_count)),
                        ),
                        (
                            "profile_count_oob".into(),
                            JsonValue::Int(i64::from(ob.profile_count_oob)),
                        ),
                        (
                            "button_count".into(),
                            JsonValue::Int(i64::from(ob.button_count)),
                        ),
                        (
                            "sector_count".into(),
                            JsonValue::Int(i64::from(ob.sector_count)),
                        ),
                        (
                            "sector_size".into(),
                            JsonValue::Int(i64::from(ob.sector_size)),
                        ),
                        (
                            "mechanical_layout".into(),
                            JsonValue::Int(i64::from(ob.mechanical_layout)),
                        ),
                        (
                            "various_info".into(),
                            JsonValue::Int(i64::from(ob.various_info)),
                        ),
                        ("mode".into(), opt_str(&ob.mode)),
                        (
                            "active_profile_sector".into(),
                            opt_str(&ob.active_profile_sector),
                        ),
                    ])
                });

            let caps = &dev.capabilities;
            let caps_json = JsonValue::Object(vec![
                ("battery".into(), opt_str(&caps.battery)),
                ("dpi".into(), opt_str(&caps.dpi)),
                ("polling".into(), opt_str(&caps.polling)),
                ("rgb".into(), opt_str(&caps.rgb)),
                ("per_key".into(), JsonValue::Bool(caps.per_key)),
                ("eq".into(), opt_str(&caps.eq)),
                ("auto_off".into(), opt_str(&caps.auto_off)),
                ("game_mode".into(), opt_str(&caps.game_mode)),
                ("fn_inversion".into(), opt_str(&caps.fn_inversion)),
                ("sidetone".into(), opt_str(&caps.sidetone)),
            ]);

            JsonValue::Object(vec![
                ("name".into(), JsonValue::String(dev.name.clone())),
                (
                    "device_kind".into(),
                    JsonValue::String(dev.device_kind.clone()),
                ),
                ("usb_id".into(), JsonValue::String(dev.usb_id.clone())),
                ("wpid".into(), opt_str(&dev.wpid)),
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
                    "device_index".into(),
                    JsonValue::String(dev.device_index_hex.clone()),
                ),
                ("protocol_version".into(), opt_str(&dev.protocol_version)),
                ("read_only_mode".into(), JsonValue::Bool(dev.read_only_mode)),
                ("read_only_reason".into(), opt_str(&dev.read_only_reason)),
                ("features".into(), JsonValue::Array(features_json)),
                ("onboard_description".into(), onboard_json),
                ("capabilities".into(), caps_json),
                ("error".into(), opt_str(&dev.error)),
            ])
        })
        .collect();

    let notes_json = safe
        .notes
        .iter()
        .map(|n| JsonValue::String(n.clone()))
        .collect();

    let root = JsonValue::Object(vec![
        (
            "libreghub_version".into(),
            JsonValue::String(safe.libreghub_version),
        ),
        ("os".into(), JsonValue::String(safe.os)),
        ("arch".into(), JsonValue::String(safe.arch)),
        ("mode".into(), JsonValue::String(safe.mode)),
        ("read_only".into(), JsonValue::Bool(safe.read_only)),
        (
            "interfaces_found".into(),
            JsonValue::Int(safe.interfaces_found as i64),
        ),
        ("devices".into(), JsonValue::Array(devices_json)),
        ("notes".into(), JsonValue::Array(notes_json)),
    ]);

    serialize_json(&root)
}

/// Formats an anonymized [`BugReport`] as copy-paste-ready GitHub issue Markdown with an embedded JSON block.
#[must_use]
pub fn format_bug_report_markdown(report: &BugReport) -> String {
    let safe = report.clone().redacted(&[]);
    let json_block = format_bug_report_json(&safe);

    let mut out = String::new();
    out.push_str("## LibreGHub Diagnostic Bug Report (Anonymized)\n\n");
    out.push_str(&format!("- **LibreGHub:** `{}`\n", safe.libreghub_version));
    out.push_str(&format!(
        "- **OS / Arch:** `{}` / `{}`\n",
        safe.os, safe.arch
    ));
    out.push_str(&format!(
        "- **Mode:** `{}` (`read_only={}`, `interfaces={}`, `devices={}`)\n",
        safe.mode,
        safe.read_only,
        safe.interfaces_found,
        safe.devices.len()
    ));
    out.push_str(
        "- **Privacy:** `unitId`, serial numbers, usernames, hostnames, env vars, and local paths are omitted.\n\n",
    );

    if safe.devices.is_empty() {
        out.push_str("_No HID++ 2.0 devices discovered._\n\n");
    } else {
        out.push_str("### Devices\n\n");
        out.push_str("| Device | Kind | USB ID | WPID | Protocol | Safety | Features |\n");
        out.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");
        for dev in &safe.devices {
            let wpid = dev.wpid.as_deref().unwrap_or("n/a");
            let proto = dev.protocol_version.as_deref().unwrap_or("unknown");
            let safety = if dev.read_only_mode {
                "read-only"
            } else {
                "verified"
            };
            out.push_str(&format!(
                "| {} | {} | `{}` | `{}` | `{}` | `{}` | {} |\n",
                escape_markdown_table_cell(&dev.name),
                escape_markdown_table_cell(&dev.device_kind),
                escape_markdown_table_cell(&dev.usb_id),
                escape_markdown_table_cell(wpid),
                escape_markdown_table_cell(proto),
                escape_markdown_table_cell(safety),
                dev.features.len()
            ));
        }
        out.push('\n');
    }

    if !safe.notes.is_empty() {
        out.push_str("### Notes\n\n");
        for note in &safe.notes {
            out.push_str(&format!("- {note}\n"));
        }
        out.push('\n');
    }

    let fence = markdown_code_fence(&json_block);
    out.push_str("### Diagnostic JSON\n\n");
    out.push_str(&format!("{fence}json\n"));
    out.push_str(&json_block);
    if !json_block.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!("{fence}\n"));
    out
}

/// Validates `--out <file>` against empty paths, `..` traversal, directory targets, and symlinks, then writes atomically.
pub fn write_bug_report_atomic(path: &Path, content: &str) -> Result<(), DomainError> {
    let raw = path.to_string_lossy();
    if raw.trim().is_empty() {
        return Err(DomainError::Validation(
            "bug report output path must not be empty".into(),
        ));
    }
    if raw.ends_with('/') || raw.ends_with('\\') {
        return Err(DomainError::Validation(
            "bug report output path must name a file, not a directory".into(),
        ));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(DomainError::Validation(
            "bug report output path must not contain '..' traversal".into(),
        ));
    }
    if path.file_name().is_none() {
        return Err(DomainError::Validation(
            "bug report output path must name a file".into(),
        ));
    }
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(DomainError::Validation(
                    "bug report output path must not be a symlink".into(),
                ));
            }
            if meta.file_type().is_dir() {
                return Err(DomainError::Validation(
                    "bug report output path must name a file, not a directory".into(),
                ));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(DomainError::Storage(format!(
                "inspect bug report output path failed: {err}"
            )));
        }
    }
    write_file_atomic(path, content.as_bytes(), DomainError::Storage)
}

fn markdown_code_fence(content: &str) -> String {
    let mut max_run = 0usize;
    let mut current_run = 0usize;
    for ch in content.chars() {
        if ch == '`' {
            current_run += 1;
            max_run = max_run.max(current_run);
        } else {
            current_run = 0;
        }
    }
    "`".repeat(max_run.max(2) + 1)
}

fn escape_markdown_table_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('`', "\\`")
}

fn derive_wpid(model_id_hex: &str) -> Option<String> {
    if model_id_hex.len() >= 4 && !model_id_hex[..4].eq_ignore_ascii_case("0000") {
        Some(format!("0x{}", model_id_hex[..4].to_ascii_uppercase()))
    } else {
        None
    }
}

fn opt_str(value: &Option<String>) -> JsonValue {
    value
        .as_ref()
        .map_or(JsonValue::Null, |s| JsonValue::String(s.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_escapes_table_cells_and_uses_dynamic_code_fence() {
        let report = BugReport {
            libreghub_version: env!("CARGO_PKG_VERSION").into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            mode: "mock".into(),
            read_only: true,
            interfaces_found: 1,
            devices: vec![BugReportDevice {
                name: "Mouse | ```injected```".into(),
                device_kind: "Mouse".into(),
                usb_id: "046D:C547".into(),
                wpid: None,
                model_id_hex: None,
                transport_flags_hex: None,
                interface_label: "mock".into(),
                device_index_hex: "0x01".into(),
                protocol_version: Some("4.5".into()),
                read_only_mode: true,
                read_only_reason: None,
                features: Vec::new(),
                onboard_description: None,
                capabilities: BugReportCapabilities::default(),
                error: Some("boom ```` | break".into()),
            }],
            notes: Vec::new(),
        };

        let md = format_bug_report_markdown(&report);
        assert!(md.contains(r"| Mouse \| \`\`\`injected\`\`\` | Mouse |"));
        assert!(md.contains("### Diagnostic JSON\n\n`````json\n"));
        assert!(md.ends_with("\n`````\n"));
    }

    #[test]
    fn write_bug_report_rejects_dot_and_existing_directory_without_trailing_slash() {
        assert!(matches!(
            write_bug_report_atomic(Path::new("."), "x"),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            write_bug_report_atomic(Path::new("/"), "x"),
            Err(DomainError::Validation(_))
        ));

        let dir = env::temp_dir().join(format!(
            "libreghub-bug-report-dir-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create dir");
        let res = write_bug_report_atomic(&dir, "x");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(matches!(res, Err(DomainError::Validation(_))));
    }

    #[cfg(unix)]
    #[test]
    fn write_bug_report_rejects_symlink_target() {
        let dir = env::temp_dir().join(format!(
            "libreghub-bug-report-symlink-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create dir");
        let real = dir.join("real.md");
        let link = dir.join("link.md");
        std::fs::write(&real, "original").expect("write real");
        std::os::unix::fs::symlink(&real, &link).expect("create symlink");

        let res = write_bug_report_atomic(&link, "overwrite");
        let real_content = std::fs::read_to_string(&real).expect("read real");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(matches!(res, Err(DomainError::Validation(_))));
        assert_eq!(real_content, "original");
    }
}
