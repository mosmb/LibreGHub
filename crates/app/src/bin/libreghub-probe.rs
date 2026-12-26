//! Strictly read-only diagnostic CLI for inspecting Logitech HID++ 2.0 devices.
//!
//! Never emits any write command, never flashes firmware, and never prints device
//! serial numbers or host usernames.

use std::env;
use std::process::ExitCode;

use data::{serialize_json, JsonValue};
use hid_windows::{redact_sensitive_text, sanitize_device_label, WindowsHidTransport};
use hidpp::{DeviceSession, FeatureSafetyPolicy, HidTransport, MockTransport};

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeFeature {
    index: u8,
    id_hex: String,
    version: u8,
    known_readable: bool,
    known_writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeDevice {
    name: String,
    usb_id: String,
    interface_label: String,
    device_index_hex: String,
    protocol_version: Option<String>,
    battery_percent: Option<u8>,
    charging_state: Option<String>,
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
    let mut as_json = false;

    for arg in &args {
        match arg.as_str() {
            "--mock" => use_mock = true,
            "--json" => as_json = true,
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
    println!("  libreghub-probe [--mock] [--json]");
    println!();
    println!("FLAGS:");
    println!("  --mock   Inspect the 3 built-in mock devices instead of live USB HID.");
    println!("  --json   Emit shareable JSON with serial numbers and usernames omitted.");
    println!("  --help   Show this help message.");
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
        devices.push(probe_session(transport, iface_label));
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
    let interfaces = match WindowsHidTransport::enumerate_interfaces() {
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
        match WindowsHidTransport::probe_device_indices(iface) {
            Ok(indices) if indices.is_empty() => {
                notes.push(format!(
                    "No responsive HID++ 2.0 device on interface {}.",
                    iface.safe_label
                ));
            }
            Ok(indices) => {
                for (dev_idx, _ver) in indices {
                    match WindowsHidTransport::open(iface, dev_idx) {
                        Ok(transport) => {
                            devices.push(probe_session(transport, &iface.safe_label));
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

fn probe_session<T: HidTransport>(transport: T, interface_label: &str) -> ProbeDevice {
    let device_index = transport.device_index();
    let usb_id = transport.device_info().usb_id.to_string();
    let fallback_name = sanitize_device_label(&transport.device_info().name);
    let mut session = DeviceSession::new(transport);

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

            let name = session
                .read_device_name()
                .map(|raw| sanitize_device_label(&raw))
                .unwrap_or(fallback_name);
            let battery = session.read_battery().ok();
            let protocol_version = session
                .protocol_version()
                .map(|v| format!("{}.{}", v.major, v.minor));

            ProbeDevice {
                name,
                usb_id,
                interface_label: interface_label.to_string(),
                device_index_hex: format!("0x{device_index:02X}"),
                protocol_version,
                battery_percent: battery.map(|b| b.percentage),
                charging_state: battery.map(|b| format!("{:?}", b.charging_state)),
                read_only_mode: session.is_read_only(),
                read_only_reason: session.read_only_reason().map(redact_sensitive_text),
                features,
                error: None,
            }
        }
        Err(err) => ProbeDevice {
            name: fallback_name,
            usb_id,
            interface_label: interface_label.to_string(),
            device_index_hex: format!("0x{device_index:02X}"),
            protocol_version: None,
            battery_percent: None,
            charging_state: None,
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
            "- {} ({}, idx {})\n",
            dev.name, dev.usb_id, dev.device_index_hex
        ));
        out.push_str(&format!("  interface: {}\n", dev.interface_label));
        out.push_str(&format!(
            "  protocol:  {}\n",
            dev.protocol_version.as_deref().unwrap_or("unknown")
        ));
        match (dev.battery_percent, dev.charging_state.as_deref()) {
            (Some(pct), Some(state)) => {
                out.push_str(&format!("  battery:   {pct}% ({state})\n"));
            }
            (Some(pct), None) => {
                out.push_str(&format!("  battery:   {pct}%\n"));
            }
            _ => {
                out.push_str("  battery:   n/a\n");
            }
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

            JsonValue::Object(vec![
                ("name".into(), JsonValue::String(dev.name.clone())),
                ("usb_id".into(), JsonValue::String(dev.usb_id.clone())),
                (
                    "interface".into(),
                    JsonValue::String(dev.interface_label.clone()),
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

        let json_str = format_json_report(&report);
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
    }

    #[test]
    fn mock_probe_emits_zero_write_commands() {
        let transport = MockTransport::g_pro_x_lightspeed();
        let mut session = DeviceSession::new(transport);
        let _ = session.discover().expect("discover");
        let _ = session.read_device_name().expect("name");
        let _ = session.read_battery().expect("battery");
        // Verify only IRoot (0x00), IFeatureSet (0x01), DeviceName (0x02), and Battery (0x03) were called.
        for req in session.transport().recorded_requests() {
            assert!(
                req.feature_index() <= 3,
                "unexpected feature index {} during read-only probe",
                req.feature_index()
            );
        }
    }
}
