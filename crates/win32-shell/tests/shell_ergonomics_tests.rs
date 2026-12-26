//! Pure-Rust unit tests for Win32 shell ergonomics helpers and tray badge rendering.

use win32_shell::tray_badge::{
    format_startup_command, format_tray_tooltip, normalize_process_basename, render_tray_icon_rgba,
};
use win32_shell::{ShellColor, TrayBadgeState};

#[test]
fn normalize_process_basename_handles_paths_and_rejects_invalid() {
    assert_eq!(
        normalize_process_basename(r"C:\Program Files\Game\Valorant.EXE"),
        Some("valorant.exe".to_string())
    );
    assert_eq!(
        normalize_process_basename(r"\Device\HarddiskVolume3\Windows\explorer.exe"),
        Some("explorer.exe".to_string())
    );
    assert_eq!(
        normalize_process_basename("/usr/bin/Steam"),
        Some("steam".to_string())
    );
    assert_eq!(
        normalize_process_basename("  Discord.exe\0 "),
        Some("discord.exe".to_string())
    );
    assert_eq!(normalize_process_basename(""), None);
    assert_eq!(normalize_process_basename(r"C:\folder\"), None);
    assert_eq!(normalize_process_basename("bad\nname.exe"), None);
    assert_eq!(normalize_process_basename("bad\x07name.exe"), None);
}

#[test]
fn format_startup_command_quotes_spaces_and_rejects_unsafe_paths() {
    assert_eq!(
        format_startup_command(r"  C:\Program Files\LibreGHub\libreghub.exe  ").unwrap(),
        r#""C:\Program Files\LibreGHub\libreghub.exe" --minimized"#
    );
    assert!(format_startup_command("").is_err());
    assert!(format_startup_command("   ").is_err());
    assert!(format_startup_command("C:\\app\0.exe").is_err());
    assert!(format_startup_command("C:\\app\r.exe").is_err());
    assert!(format_startup_command("C:\\app\n.exe").is_err());
    assert!(format_startup_command("C:\\app\t.exe").is_err());
    assert!(format_startup_command("C:\\app\\").is_err());
    assert!(format_startup_command("C:\\\"quoted\".exe").is_err());
}

#[test]
fn format_tray_tooltip_sanitizes_and_truncates_utf16_safely() {
    assert_eq!(
        format_tray_tooltip("LibreGHub — G PRO X 87%"),
        "LibreGHub — G PRO X 87%"
    );
    assert_eq!(
        format_tray_tooltip("Battery\r\n87%\0 charging"),
        "Battery87% charging"
    );
    assert_eq!(format_tray_tooltip(""), "LibreGHub");
    assert_eq!(format_tray_tooltip("\0\r\n   "), "LibreGHub");

    let long_ascii = "a".repeat(200);
    let trunc_ascii = format_tray_tooltip(&long_ascii);
    assert_eq!(trunc_ascii.encode_utf16().count(), 127);

    let emoji_prefix = "🔋".repeat(64);
    let trunc_emoji = format_tray_tooltip(&emoji_prefix);
    assert!(trunc_emoji.encode_utf16().count() <= 127);
    assert_eq!(trunc_emoji.encode_utf16().count(), 126);

    let mixed = format!("a{}", "🔋".repeat(64));
    let trunc_mixed = format_tray_tooltip(&mixed);
    assert_eq!(trunc_mixed.encode_utf16().count(), 127);
}

#[test]
fn render_tray_icon_rgba_produces_distinct_badges_and_clamps_bounds() {
    let base = TrayBadgeState {
        battery_percent: Some(87),
        is_charging: false,
        is_read_only: false,
        accent_color: ShellColor::rgb(56, 189, 248),
        tooltip: "87%".to_string(),
    };
    let fb_87 = render_tray_icon_rgba(&base, 32);
    assert_eq!((fb_87.width, fb_87.height), (32, 32));
    assert_eq!(fb_87.pixels.len(), 32 * 32 * 4);
    assert_eq!(fb_87.pixels[3], 0);

    let fb_15 = render_tray_icon_rgba(
        &TrayBadgeState {
            battery_percent: Some(15),
            ..base.clone()
        },
        32,
    );
    let fb_100 = render_tray_icon_rgba(
        &TrayBadgeState {
            battery_percent: Some(100),
            ..base.clone()
        },
        32,
    );
    let fb_255 = render_tray_icon_rgba(
        &TrayBadgeState {
            battery_percent: Some(255),
            ..base.clone()
        },
        32,
    );
    let fb_charging = render_tray_icon_rgba(
        &TrayBadgeState {
            is_charging: true,
            ..base.clone()
        },
        32,
    );
    let fb_read_only = render_tray_icon_rgba(
        &TrayBadgeState {
            is_read_only: true,
            ..base.clone()
        },
        32,
    );
    let fb_none = render_tray_icon_rgba(
        &TrayBadgeState {
            battery_percent: None,
            ..base
        },
        32,
    );

    assert_ne!(fb_87.pixels, fb_15.pixels);
    assert_ne!(fb_87.pixels, fb_100.pixels);
    assert_eq!(fb_100.pixels, fb_255.pixels);
    assert_ne!(fb_87.pixels, fb_charging.pixels);
    assert_ne!(fb_87.pixels, fb_read_only.pixels);
    assert_ne!(fb_charging.pixels, fb_read_only.pixels);
    assert_ne!(fb_87.pixels, fb_none.pixels);

    let fb_tiny = render_tray_icon_rgba(&TrayBadgeState::default(), 0);
    assert_eq!((fb_tiny.width, fb_tiny.height), (16, 16));
    let fb_16 = render_tray_icon_rgba(&TrayBadgeState::default(), 16);
    assert_eq!((fb_16.width, fb_16.height), (16, 16));
    let fb_huge = render_tray_icon_rgba(&TrayBadgeState::default(), 256);
    assert_eq!((fb_huge.width, fb_huge.height), (64, 64));

    let has_amber = fb_read_only
        .pixels
        .chunks_exact(4)
        .any(|p| p == [245, 158, 11, 255]);
    assert!(has_amber);
}
