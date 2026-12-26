//! Pure-Rust sanitization helpers so probe outputs never leak serial numbers or usernames.

use domain::UsbId;

const MAX_DEVICE_LABEL_LEN: usize = 64;

/// Formats a safe, reproducible interface label without Windows device paths or serial IDs.
#[must_use]
pub fn sanitize_interface_label(
    usb_id: UsbId,
    usage_page: u16,
    usage: u16,
    input_len: usize,
    output_len: usize,
) -> String {
    format!("{usb_id} up=0x{usage_page:04X} u=0x{usage:04X} in={input_len} out={output_len}")
}

/// Strips control characters, trims whitespace, caps length, and redacts sensitive substrings.
#[must_use]
pub fn sanitize_device_label(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    let redacted = redact_sensitive_text(&cleaned);
    redacted.chars().take(MAX_DEVICE_LABEL_LEN).collect()
}

/// Redacts host home directory usernames and explicit serial-number tokens from diagnostic text.
#[must_use]
pub fn redact_sensitive_text(input: &str) -> String {
    let mut out = redact_path_segment(input, "C:\\Users\\", '\\');
    out = redact_path_segment(&out, "c:\\users\\", '\\');
    out = redact_path_segment(&out, "/Users/", '/');
    out = redact_path_segment(&out, "/home/", '/');
    out = redact_serial_token(&out, "SN:");
    out = redact_serial_token(&out, "sn:");
    out = redact_serial_token(&out, "SERIAL:");
    out = redact_serial_token(&out, "serial:");
    out = redact_serial_token(&out, "SERIAL=");
    out = redact_serial_token(&out, "serial=");
    out
}

fn redact_path_segment(input: &str, prefix: &str, sep: char) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find(prefix) {
        result.push_str(&rest[..pos]);
        result.push_str(prefix);
        let after_prefix = &rest[pos + prefix.len()..];
        let seg_end = after_prefix
            .find(|ch: char| ch == sep || ch.is_whitespace() || ch == '"' || ch == '\'')
            .unwrap_or(after_prefix.len());
        if seg_end > 0 {
            result.push_str("<redacted>");
        }
        rest = &after_prefix[seg_end..];
    }
    result.push_str(rest);
    result
}

fn redact_serial_token(input: &str, marker: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find(marker) {
        result.push_str(&rest[..pos]);
        result.push_str(marker);
        let after = &rest[pos + marker.len()..];
        let leading_ws_len = after.len() - after.trim_start().len();
        result.push_str(&after[..leading_ws_len]);
        let token_start = &after[leading_ws_len..];
        let token_end = token_start
            .find(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | ')' | ']' | '}'))
            .unwrap_or(token_start.len());
        if token_end > 0 {
            result.push_str("<redacted>");
        }
        rest = &token_start[token_end..];
    }
    result.push_str(rest);
    result
}
