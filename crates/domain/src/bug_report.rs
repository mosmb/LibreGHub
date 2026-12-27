//! Anonymized read-only hardware bug report models and strict PII redaction.

/// Placeholder substituted whenever sensitive paths, usernames, hostnames, serials, or `unitId` values are redacted.
pub const REDACTED_TOKEN: &str = "<redacted>";

/// Discovered HID++ `0x0001` feature entry inside an anonymized [`BugReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReportFeature {
    /// Dynamic feature table index.
    pub index: u8,
    /// 16-bit feature identifier formatted as `0xXXXX`.
    pub id_hex: String,
    /// Feature version reported by the device.
    pub version: u8,
    /// Raw feature flags byte formatted as `0xXX`.
    pub flags_hex: String,
    /// Allow-list safety classification (`known-rw`, `known-ro`, or `unknown`).
    pub safety: String,
}

/// Non-PII `0x8100` onboard profile description summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReportOnboardDescription {
    /// Memory model identifier.
    pub memory_model_id: u8,
    /// Profile layout format identifier.
    pub profile_format_id: u8,
    /// Whether this format is verified writable by LibreGHub.
    pub writable_format: bool,
    /// Macro layout format identifier.
    pub macro_format_id: u8,
    /// Total onboard profile slots.
    pub profile_count: u8,
    /// Out-of-box default profile count.
    pub profile_count_oob: u8,
    /// Number of programmable buttons in the profile format.
    pub button_count: u8,
    /// Total onboard flash sectors.
    pub sector_count: u8,
    /// Byte size per flash sector.
    pub sector_size: u16,
    /// Mechanical layout byte.
    pub mechanical_layout: u8,
    /// Firmware capability flags byte.
    pub various_info: u8,
    /// Active onboard mode (`Onboard` or `Host`), if readable.
    pub mode: Option<String>,
    /// Active profile sector formatted as `0xXXXX`, if readable.
    pub active_profile_sector: Option<String>,
}

/// Read-only capability summary included for each device in a [`BugReport`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BugReportCapabilities {
    /// Battery readout summary (e.g. `84% Discharging via 0x1001`).
    pub battery: Option<String>,
    /// DPI readout summary (e.g. `800x800 via 0x2202 (independent_y=true, lod=true)`).
    pub dpi: Option<String>,
    /// Polling rate summary (e.g. `1000 Hz [125,250,500,1000,2000,4000,8000]`).
    pub polling: Option<String>,
    /// Zone RGB capability summary.
    pub rgb: Option<String>,
    /// Per-key RGB (`0x8081`) support flag.
    pub per_key: bool,
    /// Hardware headset EQ (`0x8310`) summary.
    pub eq: Option<String>,
    /// Headset auto-power-off (`0x1F20` v2+) summary.
    pub auto_off: Option<String>,
    /// Keyboard Game Mode (`0x4521`/`0x4522`) summary.
    pub game_mode: Option<String>,
    /// Keyboard Fn-key inversion (`0x40A0`/`0x40A2`/`0x40A3`) summary.
    pub fn_inversion: Option<String>,
    /// Headset sidetone (`0x8300`) percentage summary.
    pub sidetone: Option<String>,
}

/// Single anonymized device record inside a [`BugReport`].
///
/// By construction this struct has no `unit_id`, serial number, OS username, hostname,
/// environment variable, or local filesystem path fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReportDevice {
    /// Sanitized display name.
    pub name: String,
    /// Peripheral kind label (`Mouse`, `Keyboard`, `Headset`, `Other`).
    pub device_kind: String,
    /// USB `VID:PID` identifier.
    pub usb_id: String,
    /// Wireless product ID (`0xXXXX`) derived from the non-PII model ID when available.
    pub wpid: Option<String>,
    /// Non-PII 6-byte hardware model ID hex (`p[7..13]` of `0x0003`), when available.
    pub model_id_hex: Option<String>,
    /// Raw transport capability flags formatted as `0xXXXX`.
    pub transport_flags_hex: Option<String>,
    /// Reproducible non-PII interface descriptor label (never an OS device path).
    pub interface_label: String,
    /// HID++ device index formatted as `0xXX`.
    pub device_index_hex: String,
    /// HID++ protocol version (e.g. `4.5`).
    pub protocol_version: Option<String>,
    /// Whether this device failed closed to read-only mode.
    pub read_only_mode: bool,
    /// Redacted read-only reason, if locked.
    pub read_only_reason: Option<String>,
    /// Complete `0x0001` feature table discovered on the device.
    pub features: Vec<BugReportFeature>,
    /// Non-PII `0x8100` onboard memory descriptor, if present.
    pub onboard_description: Option<BugReportOnboardDescription>,
    /// Read-only capability summary.
    pub capabilities: BugReportCapabilities,
    /// Redacted discovery error, if probing failed.
    pub error: Option<String>,
}

/// Anonymized, copy-paste-ready diagnostic bug report.
///
/// Never carries `unitId`, device serial numbers, usernames, hostnames, env vars, or local paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReport {
    /// LibreGHub package version (`env!("CARGO_PKG_VERSION")`).
    pub libreghub_version: String,
    /// Operating system identifier (`std::env::consts::OS`).
    pub os: String,
    /// CPU architecture identifier (`std::env::consts::ARCH`).
    pub arch: String,
    /// Collection mode (`live`, `mock`, or `virtual`).
    pub mode: String,
    /// Always `true`; diagnostic collection emits zero write commands.
    pub read_only: bool,
    /// Number of HID++ vendor interfaces inspected.
    pub interfaces_found: usize,
    /// Anonymized device reports.
    pub devices: Vec<BugReportDevice>,
    /// Redacted diagnostic notes.
    pub notes: Vec<String>,
}

impl BugReport {
    /// Returns a copy of this report with every text field passed through [`redact_report_text`].
    #[must_use]
    pub fn redacted(mut self, extra_secrets: &[&str]) -> Self {
        self.libreghub_version = sanitize_field(&self.libreghub_version, extra_secrets);
        self.os = sanitize_field(&self.os, extra_secrets);
        self.arch = sanitize_field(&self.arch, extra_secrets);
        self.mode = sanitize_field(&self.mode, extra_secrets);
        self.read_only = true;
        for dev in &mut self.devices {
            dev.name = sanitize_field(&dev.name, extra_secrets);
            dev.device_kind = sanitize_field(&dev.device_kind, extra_secrets);
            dev.usb_id = sanitize_field(&dev.usb_id, extra_secrets);
            dev.wpid = dev
                .wpid
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.model_id_hex = dev
                .model_id_hex
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.transport_flags_hex = dev
                .transport_flags_hex
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.interface_label = sanitize_field(&dev.interface_label, extra_secrets);
            dev.device_index_hex = sanitize_field(&dev.device_index_hex, extra_secrets);
            dev.protocol_version = dev
                .protocol_version
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.read_only_reason = dev
                .read_only_reason
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.error = dev
                .error
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            for feat in &mut dev.features {
                feat.id_hex = sanitize_field(&feat.id_hex, extra_secrets);
                feat.flags_hex = sanitize_field(&feat.flags_hex, extra_secrets);
                feat.safety = sanitize_field(&feat.safety, extra_secrets);
            }
            if let Some(ob) = &mut dev.onboard_description {
                ob.mode = ob.mode.as_deref().map(|v| sanitize_field(v, extra_secrets));
                ob.active_profile_sector = ob
                    .active_profile_sector
                    .as_deref()
                    .map(|v| sanitize_field(v, extra_secrets));
            }
            dev.capabilities.battery = dev
                .capabilities
                .battery
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.dpi = dev
                .capabilities
                .dpi
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.polling = dev
                .capabilities
                .polling
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.rgb = dev
                .capabilities
                .rgb
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.eq = dev
                .capabilities
                .eq
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.auto_off = dev
                .capabilities
                .auto_off
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.game_mode = dev
                .capabilities
                .game_mode
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.fn_inversion = dev
                .capabilities
                .fn_inversion
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
            dev.capabilities.sidetone = dev
                .capabilities
                .sidetone
                .as_deref()
                .map(|v| sanitize_field(v, extra_secrets));
        }
        self.notes = self
            .notes
            .iter()
            .map(|n| sanitize_field(n, extra_secrets))
            .collect();
        self
    }
}

/// Strips control characters and redacts paths, usernames, hostnames, serials, `unitId`, and caller-supplied secrets.
#[must_use]
pub fn redact_report_text(input: &str, extra_secrets: &[&str]) -> String {
    let mut out: String = input
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();

    for secret in expand_and_sort_secrets(extra_secrets) {
        if secret.len() >= 4 {
            out = replace_ascii_ci(&out, &secret, REDACTED_TOKEN);
        } else if secret.len() == 3 {
            out = replace_word_ci(&out, &secret, REDACTED_TOKEN);
        }
    }

    out = redact_windows_user_path(&out);
    out = redact_path_segment_ci(&out, "/Users/", '/');
    out = redact_path_segment_ci(&out, "/home/", '/');
    out = redact_device_path_ci(&out, "\\\\?\\hid#");
    out = redact_device_path_ci(&out, "/dev/hidraw");
    out = redact_device_path_ci(&out, "IOService:/");
    out = redact_unc_path(&out);

    for key in [
        "unit_id",
        "unitid",
        "unit-id",
        "serial_number",
        "serial",
        "sn",
        "hostname",
        "username",
        "user",
    ] {
        out = redact_key_value_token_ci(&out, key);
    }

    out.trim().to_string()
}

fn expand_and_sort_secrets(extra_secrets: &[&str]) -> Vec<String> {
    let mut secrets = Vec::new();
    for raw in extra_secrets {
        let trimmed = raw.trim();
        if trimmed.len() < 3 {
            continue;
        }
        secrets.push(trimmed.to_string());
        if trimmed.contains('\\') {
            secrets.push(trimmed.replace('\\', "/"));
        }
        if trimmed.contains('/') {
            secrets.push(trimmed.replace('/', "\\"));
        }
    }
    secrets.sort_by(|a, b| {
        b.len()
            .cmp(&a.len())
            .then_with(|| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()))
    });
    secrets.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    secrets
}

fn sanitize_field(raw: &str, extra_secrets: &[&str]) -> String {
    redact_report_text(raw, extra_secrets)
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    let hay = haystack.as_bytes();
    let ndl = needle.as_bytes();
    if ndl.is_empty() || hay.len() < ndl.len() {
        return None;
    }
    (0..=(hay.len() - ndl.len())).find(|&i| hay[i..i + ndl.len()].eq_ignore_ascii_case(ndl))
}

fn replace_ascii_ci(input: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_ci(rest, needle) {
        out.push_str(&rest[..pos]);
        out.push_str(replacement);
        rest = &rest[pos + needle.len()..];
    }
    out.push_str(rest);
    out
}

fn replace_word_ci(input: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_ci(rest, needle) {
        let before_ok = rest[..pos]
            .chars()
            .next_back()
            .map_or(true, |ch| !ch.is_ascii_alphanumeric() && ch != '_');
        let after_slice = &rest[pos + needle.len()..];
        let after_ok = after_slice
            .chars()
            .next()
            .map_or(true, |ch| !ch.is_ascii_alphanumeric() && ch != '_');
        if before_ok && after_ok {
            out.push_str(&rest[..pos]);
            out.push_str(replacement);
        } else {
            out.push_str(&rest[..pos + needle.len()]);
        }
        rest = after_slice;
    }
    out.push_str(rest);
    out
}

fn redact_windows_user_path(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some((pos, prefix_len)) = find_windows_users_prefix(rest) {
        result.push_str(&rest[..pos + prefix_len]);
        let after_prefix = &rest[pos + prefix_len..];
        let seg_end = after_prefix
            .find(|ch: char| {
                ch == '\\' || ch == '/' || ch.is_whitespace() || ch == '"' || ch == '\''
            })
            .unwrap_or(after_prefix.len());
        if seg_end > 0 {
            result.push_str(REDACTED_TOKEN);
        }
        rest = &after_prefix[seg_end..];
    }
    result.push_str(rest);
    result
}

fn find_windows_users_prefix(haystack: &str) -> Option<(usize, usize)> {
    const BACKSLASH: &[u8] = b":\\users\\";
    const SLASH: &[u8] = b":/users/";
    let bytes = haystack.as_bytes();
    let needle_len = 1 + BACKSLASH.len();
    if bytes.len() < needle_len {
        return None;
    }
    for i in 0..=(bytes.len() - needle_len) {
        if i > 0 && bytes[i - 1].is_ascii_alphanumeric() {
            continue;
        }
        if bytes[i].is_ascii_alphabetic()
            && (bytes[i + 1..i + needle_len].eq_ignore_ascii_case(BACKSLASH)
                || bytes[i + 1..i + needle_len].eq_ignore_ascii_case(SLASH))
        {
            return Some((i, needle_len));
        }
    }
    None
}

fn redact_path_segment_ci(input: &str, prefix: &str, sep: char) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_ci(rest, prefix) {
        result.push_str(&rest[..pos + prefix.len()]);
        let after_prefix = &rest[pos + prefix.len()..];
        let seg_end = after_prefix
            .find(|ch: char| ch == sep || ch.is_whitespace() || ch == '"' || ch == '\'')
            .unwrap_or(after_prefix.len());
        if seg_end > 0 {
            result.push_str(REDACTED_TOKEN);
        }
        rest = &after_prefix[seg_end..];
    }
    result.push_str(rest);
    result
}

fn redact_device_path_ci(input: &str, prefix: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_ci(rest, prefix) {
        result.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let end = after
            .find(|ch: char| ch.is_whitespace() || matches!(ch, '"' | '\'' | ',' | ';' | ')' | ']'))
            .unwrap_or(after.len());
        result.push_str(REDACTED_TOKEN);
        rest = &after[end..];
    }
    result.push_str(rest);
    result
}

fn redact_unc_path(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find("\\\\") {
        let after = &rest[pos + 2..];
        if after.starts_with('?') || after.starts_with('.') {
            result.push_str(&rest[..pos + 2]);
            rest = after;
            continue;
        }
        let end = after
            .find(|ch: char| ch.is_whitespace() || matches!(ch, '"' | '\'' | ',' | ';' | ')' | ']'))
            .unwrap_or(after.len());
        if end > 0 && after[..end].contains('\\') {
            result.push_str(&rest[..pos]);
            result.push_str(REDACTED_TOKEN);
            rest = &after[end..];
        } else {
            result.push_str(&rest[..pos + 2]);
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

fn redact_key_value_token_ci(input: &str, key: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_ci(rest, key) {
        let open_quote = rest[..pos].ends_with('"');
        let check_pos = if open_quote { pos - 1 } else { pos };
        let before_ok = rest[..check_pos]
            .chars()
            .next_back()
            .map_or(true, |ch| !ch.is_ascii_alphanumeric());
        let after_key = &rest[pos + key.len()..];
        if !before_ok {
            result.push_str(&rest[..pos + key.len()]);
            rest = after_key;
            continue;
        }
        let (close_quote, after_close) = if open_quote {
            match after_key.strip_prefix('"') {
                Some(tail) => ("\"", tail),
                None => ("", after_key),
            }
        } else {
            ("", after_key)
        };
        let after_ws = after_close.trim_start_matches([' ', '\t']);
        let ws_before_sep = &after_close[..after_close.len() - after_ws.len()];
        let Some(sep) = after_ws
            .as_bytes()
            .first()
            .copied()
            .filter(|b| matches!(b, b':' | b'='))
        else {
            result.push_str(&rest[..pos + key.len()]);
            rest = after_key;
            continue;
        };

        result.push_str(&rest[..pos + key.len()]);
        result.push_str(close_quote);
        result.push_str(ws_before_sep);
        result.push(sep as char);

        let after_sep = &after_ws[1..];
        let leading_ws = after_sep.len() - after_sep.trim_start().len();
        result.push_str(&after_sep[..leading_ws]);
        let token_start = &after_sep[leading_ws..];
        if let Some(quoted) = token_start.strip_prefix('"') {
            let mut close = quoted.len();
            let mut escaped = false;
            for (idx, ch) in quoted.char_indices() {
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    close = idx;
                    break;
                }
            }
            result.push('"');
            result.push_str(REDACTED_TOKEN);
            if close < quoted.len() {
                result.push('"');
                rest = &quoted[close + 1..];
            } else {
                rest = "";
            }
            continue;
        }
        let token_end = token_start
            .find(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | ')' | ']' | '}'))
            .unwrap_or(token_start.len());
        if token_end > 0 {
            result.push_str(REDACTED_TOKEN);
        }
        rest = &token_start[token_end..];
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_paths_usernames_serials_unit_ids_and_secrets() {
        let raw = r"err C:\Users\alice\AppData\Local\LGHUB /home/bob/.config /Users/carol/Library \\fileserver\share\dir unitId=DEADBEEF unit_id: 0xCAFEBABE SN:XYZ987654 serial=ABC-123 hostname=my-rig \\?\hid#vid_046d&pid_c547#6&1234 /dev/hidraw3";
        let secrets = ["alice", "my-rig", "DEADBEEF", "XYZ987654"];
        let out = redact_report_text(raw, &secrets);
        for forbidden in [
            "alice",
            "bob",
            "carol",
            "fileserver",
            "DEADBEEF",
            "CAFEBABE",
            "XYZ987654",
            "ABC-123",
            "my-rig",
            "vid_046d",
            "hidraw3",
        ] {
            assert!(
                !out.to_ascii_lowercase()
                    .contains(&forbidden.to_ascii_lowercase()),
                "leaked '{forbidden}' in: {out}"
            );
        }
    }

    #[test]
    fn report_redacted_sanitizes_every_text_field() {
        let report = BugReport {
            libreghub_version: env!("CARGO_PKG_VERSION").into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            mode: "mock".into(),
            read_only: true,
            interfaces_found: 1,
            devices: vec![BugReportDevice {
                name: "Mouse SN:99887766 /home/secretuser/dev".into(),
                device_kind: "Mouse".into(),
                usb_id: "046D:C547".into(),
                wpid: Some("0x4093".into()),
                model_id_hex: Some("409300000000".into()),
                transport_flags_hex: Some("0x0004".into()),
                interface_label: "046d:c547 /dev/hidraw7".into(),
                device_index_hex: "0x01".into(),
                protocol_version: Some("4.5".into()),
                read_only_mode: true,
                read_only_reason: Some("unit_id=1122AABB from C:\\Users\\secretuser\\x".into()),
                features: vec![BugReportFeature {
                    index: 1,
                    id_hex: "0x0001".into(),
                    version: 2,
                    flags_hex: "0x00".into(),
                    safety: "known-ro".into(),
                }],
                onboard_description: None,
                capabilities: BugReportCapabilities {
                    battery: Some("80%".into()),
                    dpi: Some("800x800".into()),
                    polling: Some("1000 Hz".into()),
                    rgb: None,
                    per_key: false,
                    eq: None,
                    auto_off: None,
                    game_mode: None,
                    fn_inversion: None,
                    sidetone: None,
                },
                error: Some("unitId:1122AABB".into()),
            }],
            notes: vec!["path=/Users/secretuser/file hostname=workstation-9".into()],
        }
        .redacted(&["secretuser", "1122AABB", "workstation-9"]);

        let dev = &report.devices[0];
        let combined = format!(
            "{} | {} | {:?} | {:?} | {:?}",
            dev.name, dev.interface_label, dev.read_only_reason, dev.error, report.notes
        );
        for forbidden in [
            "99887766",
            "secretuser",
            "1122AABB",
            "hidraw7",
            "workstation-9",
        ] {
            assert!(
                !combined.contains(forbidden),
                "leaked '{forbidden}' in {combined}"
            );
        }
    }

    #[test]
    fn redacts_multi_word_windows_user_and_custom_home_without_leaking_tokens() {
        let raw_win = r"failed reading C:\Users\Alice Smith\AppData\Local\LGHUB and C:/Users/Alice Smith/settings.json";
        let out_win = redact_report_text(raw_win, &["Alice Smith", r"C:\Users\Alice Smith"]);
        assert!(
            !out_win.to_ascii_lowercase().contains("alice"),
            "leaked 'alice' in: {out_win}"
        );
        assert!(
            !out_win.to_ascii_lowercase().contains("smith"),
            "leaked 'smith' in: {out_win}"
        );

        let raw_home = r"err /var/lib/alice/.config and \var\lib\alice\cache";
        let out_home = redact_report_text(raw_home, &["alice", "/var/lib/alice"]);
        assert!(
            !out_home.to_ascii_lowercase().contains("alice"),
            "leaked 'alice' in: {out_home}"
        );
        assert!(
            !out_home.to_ascii_lowercase().contains("var/lib"),
            "leaked '/var/lib' in: {out_home}"
        );
        assert!(
            !out_home.to_ascii_lowercase().contains(r"var\lib"),
            "leaked '\\var\\lib' in: {out_home}"
        );
    }

    #[test]
    fn redacts_json_quoted_keys_and_user_markers() {
        let raw = r#"{"unitId": "DEADBEEF", "serial": "XYZ-789", "user": "alice", "escaped": "ok"} user=bob user: carol err="unitId: CAFEBABE""#;
        let out = redact_report_text(raw, &[]);
        for forbidden in ["DEADBEEF", "XYZ-789", "alice", "bob", "carol", "CAFEBABE"] {
            assert!(
                !out.to_ascii_lowercase()
                    .contains(&forbidden.to_ascii_lowercase()),
                "leaked '{forbidden}' in: {out}"
            );
        }
        assert!(
            out.contains(r#""escaped": "ok""#),
            "unexpectedly redacted unrelated key in: {out}"
        );
    }
}
