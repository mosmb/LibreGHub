//! Cross-platform unit tests for `text_raster`, `login_startup`, `linux_x11`, and live metrics.

use std::path::Path;

use win32_shell::linux_x11::{
    compute_hidraw_topology_signature, decode_event, decode_sway_ipc_reply, encode_change_property,
    encode_create_gc, encode_create_window, encode_destroy_window, encode_free_gc,
    encode_get_property, encode_intern_atom, encode_map_window, encode_put_image_chunks,
    encode_setup_request, encode_sway_ipc_get_tree, encode_unmap_window,
    encode_wm_normal_hints_min_size, pack_bgra_cropped, parse_display,
    parse_hyprland_active_window_json, parse_proc_statm_rss_mb, parse_proc_status_vmrss_mb,
    parse_setup_reply_body, parse_sway_tree_focused_app, parse_xauthority, pop_matching_reply,
    read_sway_ipc_reply, select_mit_magic_cookie, try_take_packet, x11_keycode_to_vk,
    DisplayTarget, X11Event, X11Packet, XidAllocator, ATOM_ATOM, ATOM_CARDINAL,
    ATOM_WM_NORMAL_HINTS, ATOM_WM_SIZE_HINTS, MAX_SWAY_TREE_BYTES, XAUTH_FAMILY_LOCAL,
    XAUTH_FAMILY_WILD, XAUTH_MIT_MAGIC_COOKIE,
};
use win32_shell::login_startup::{
    escape_desktop_exec_arg, is_valid_desktop_entry, is_valid_launch_agent_plist,
    launch_agent_plist_path, render_desktop_entry, render_launch_agent_plist,
    render_linux_systemd_daemon_unit, render_macos_daemon_launch_agent_plist,
    xdg_autostart_desktop_path, xml_escape, LAUNCH_AGENT_DAEMON_LABEL,
};
use win32_shell::text_raster::{measure_text_width, rasterize_text_cmd, rasterize_text_commands};
use win32_shell::{
    query_start_at_login, query_start_with_windows, send_desktop_notification, FrameBuffer,
    ShellColor, ShellRect, TextAlign, TextDrawCmd,
};

fn count_non_bg(fb: &FrameBuffer, bg: ShellColor) -> usize {
    fb.pixels
        .chunks_exact(4)
        .filter(|px| px[0] != bg.r || px[1] != bg.g || px[2] != bg.b || px[3] != bg.a)
        .count()
}

fn leftmost_lit_x(fb: &FrameBuffer, bg: ShellColor) -> Option<u32> {
    for x in 0..fb.width {
        for y in 0..fb.height {
            let i = ((y * fb.width + x) * 4) as usize;
            if fb.pixels[i] != bg.r
                || fb.pixels[i + 1] != bg.g
                || fb.pixels[i + 2] != bg.b
                || fb.pixels[i + 3] != bg.a
            {
                return Some(x);
            }
        }
    }
    None
}

#[test]
fn text_raster_draws_clips_and_aligns() {
    let bg = ShellColor::rgb(15, 23, 42);
    let fg = ShellColor::rgb(248, 250, 252);
    let clip = ShellRect::new(20.0, 10.0, 120.0, 30.0);

    let make_cmd = |align: TextAlign, text: &str| TextDrawCmd {
        rect: clip,
        text: text.to_string(),
        size_px: 14.0,
        weight: 600,
        monospace: false,
        color: fg,
        align,
        wrap: false,
        no_ellipsis: false,
    };

    let mut fb_left = FrameBuffer::new(180, 60, bg);
    rasterize_text_cmd(&mut fb_left, &make_cmd(TextAlign::Left, "DPI"));
    assert!(count_non_bg(&fb_left, bg) > 20);

    // Ensure no pixels were written outside the clipping rectangle.
    for y in 0..fb_left.height {
        for x in 0..fb_left.width {
            let i = ((y * fb_left.width + x) * 4) as usize;
            let lit = fb_left.pixels[i] != bg.r
                || fb_left.pixels[i + 1] != bg.g
                || fb_left.pixels[i + 2] != bg.b;
            if lit {
                assert!(
                    clip.contains(x as f32 + 0.5, y as f32 + 0.5),
                    "pixel ({x}, {y}) escaped clip rect"
                );
            }
        }
    }

    let mut fb_center = FrameBuffer::new(180, 60, bg);
    rasterize_text_cmd(&mut fb_center, &make_cmd(TextAlign::Center, "DPI"));
    let mut fb_right = FrameBuffer::new(180, 60, bg);
    rasterize_text_cmd(&mut fb_right, &make_cmd(TextAlign::Right, "DPI"));

    let lx = leftmost_lit_x(&fb_left, bg).unwrap();
    let cx = leftmost_lit_x(&fb_center, bg).unwrap();
    let rx = leftmost_lit_x(&fb_right, bg).unwrap();
    assert!(
        lx < cx && cx < rx,
        "expected left < center < right: {lx}, {cx}, {rx}"
    );

    // Ensure wrapping, ellipsis, monospace, and Unicode symbols render cleanly.
    let mut fb_multi = FrameBuffer::new(220, 80, bg);
    rasterize_text_commands(
        &mut fb_multi,
        &[
            TextDrawCmd {
                rect: ShellRect::new(8.0, 6.0, 120.0, 44.0),
                text: "G PRO X · 87% ● — → ✓".to_string(),
                size_px: 13.0,
                weight: 400,
                monospace: false,
                color: fg,
                align: TextAlign::Left,
                wrap: true,
                no_ellipsis: false,
            },
            TextDrawCmd {
                rect: ShellRect::new(8.0, 52.0, 90.0, 20.0),
                text: "1600 DPI 1000 Hz 25°C ±1µs Δ".to_string(),
                size_px: 12.0,
                weight: 700,
                monospace: true,
                color: ShellColor::rgb(56, 189, 248),
                align: TextAlign::Left,
                wrap: false,
                no_ellipsis: false,
            },
        ],
    );
    assert!(count_non_bg(&fb_multi, bg) > 100);
    assert!(measure_text_width("iiii", 14.0, true) > measure_text_width("iiii", 14.0, false));
}

#[test]
fn login_startup_plist_round_trip_and_validation() {
    let path = launch_agent_plist_path(Path::new("/Users/alex"));
    assert_eq!(
        path,
        Path::new("/Users/alex/Library/LaunchAgents/io.libreghub.app.plist")
    );
    assert_eq!(xml_escape("a&b<c>\"d'e"), "a&amp;b&lt;c&gt;&quot;d&apos;e");

    let plist = render_launch_agent_plist("/Applications/Libre G&Hub.app/Contents/MacOS/libreghub")
        .unwrap();
    assert!(plist.contains("Libre G&amp;Hub.app"));
    assert!(plist.contains("<string>--minimized</string>"));
    assert!(is_valid_launch_agent_plist(&plist));

    assert!(!is_valid_launch_agent_plist(
        &plist.replace("<true/>", "<false/>")
    ));
    assert!(!is_valid_launch_agent_plist(&plist.replace(
        "<key>RunAtLoad</key>",
        "<key>Disabled</key><true/><key>RunAtLoad</key>"
    )));
    assert!(!is_valid_launch_agent_plist("<plist></plist>"));

    assert!(render_launch_agent_plist("").is_err());
    assert!(render_launch_agent_plist("relative/libreghub").is_err());
    assert!(render_launch_agent_plist("/usr/bin/").is_err());
    assert!(render_launch_agent_plist("/usr/bin/bad\nname").is_err());
}

#[test]
fn login_startup_xdg_desktop_round_trip_and_validation() {
    assert_eq!(
        xdg_autostart_desktop_path(Some("/custom/cfg"), Some("/home/alex")),
        Some(Path::new("/custom/cfg/autostart/libreghub.desktop").to_path_buf())
    );
    assert_eq!(
        xdg_autostart_desktop_path(Some("relative/cfg"), Some("/home/alex")),
        Some(Path::new("/home/alex/.config/autostart/libreghub.desktop").to_path_buf())
    );
    assert_eq!(
        xdg_autostart_desktop_path(Some(""), Some("/home/alex")),
        Some(Path::new("/home/alex/.config/autostart/libreghub.desktop").to_path_buf())
    );
    assert_eq!(xdg_autostart_desktop_path(None, None), None);

    assert_eq!(
        escape_desktop_exec_arg("/opt/my app/bin$1%f").unwrap(),
        "\"/opt/my app/bin\\\\$1%%f\""
    );
    assert_eq!(
        escape_desktop_exec_arg("/opt/a b\"c`d\\e").unwrap(),
        "\"/opt/a b\\\\\"c\\\\`d\\\\\\\\e\""
    );
    assert!(escape_desktop_exec_arg("bad\x00path").is_err());

    let entry = render_desktop_entry("/usr/local/bin/libreghub").unwrap();
    assert!(entry.contains("Exec=/usr/local/bin/libreghub --minimized"));
    assert!(is_valid_desktop_entry(&entry));
    assert!(!is_valid_desktop_entry(&format!("{entry}Hidden=true\n")));
    assert!(!is_valid_desktop_entry(&entry.replace(
        "X-GNOME-Autostart-enabled=true",
        "X-GNOME-Autostart-enabled=false"
    )));
    assert!(!is_valid_desktop_entry(
        "[Other]\nType=Application\nExec=/bin/true\n"
    ));

    assert!(render_desktop_entry("").is_err());
    assert!(render_desktop_entry("libreghub").is_err());
    assert!(render_desktop_entry("/opt/").is_err());
}

#[test]
fn linux_x11_display_parser_covers_unix_and_tcp_forms() {
    assert_eq!(
        parse_display(":0").unwrap(),
        DisplayTarget::Unix {
            display: 0,
            screen: 0,
            socket_path: "/tmp/.X11-unix/X0".to_string(),
        }
    );
    assert_eq!(
        parse_display("unix:2.1").unwrap(),
        DisplayTarget::Unix {
            display: 2,
            screen: 1,
            socket_path: "/tmp/.X11-unix/X2".to_string(),
        }
    );
    assert_eq!(
        parse_display("unix/:3").unwrap(),
        DisplayTarget::Unix {
            display: 3,
            screen: 0,
            socket_path: "/tmp/.X11-unix/X3".to_string(),
        }
    );
    assert_eq!(
        parse_display("/private/tmp/com.apple.launchd.abc/org.xquartz:0").unwrap(),
        DisplayTarget::Unix {
            display: 0,
            screen: 0,
            socket_path: "/private/tmp/com.apple.launchd.abc/org.xquartz:0".to_string(),
        }
    );
    assert_eq!(
        parse_display("localhost:10.0").unwrap(),
        DisplayTarget::Tcp {
            host: "localhost".to_string(),
            display: 10,
            screen: 0,
            port: 6010,
        }
    );
    assert_eq!(
        parse_display("[::1]:1.2").unwrap(),
        DisplayTarget::Tcp {
            host: "::1".to_string(),
            display: 1,
            screen: 2,
            port: 6001,
        }
    );
    assert!(parse_display("").is_err());
    assert!(parse_display("no-colon").is_err());
    assert!(parse_display(":abc").is_err());
    assert!(parse_display(":0.").is_err());
}

fn push_xauth_record(
    out: &mut Vec<u8>,
    family: u16,
    addr: &[u8],
    disp: &str,
    name: &str,
    data: &[u8],
) {
    out.extend_from_slice(&family.to_be_bytes());
    out.extend_from_slice(&(addr.len() as u16).to_be_bytes());
    out.extend_from_slice(addr);
    out.extend_from_slice(&(disp.len() as u16).to_be_bytes());
    out.extend_from_slice(disp.as_bytes());
    out.extend_from_slice(&(name.len() as u16).to_be_bytes());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&(data.len() as u16).to_be_bytes());
    out.extend_from_slice(data);
}

#[test]
fn linux_x11_xauthority_parser_and_cookie_selection() {
    let mut raw = Vec::new();
    push_xauth_record(
        &mut raw,
        XAUTH_FAMILY_LOCAL,
        b"other-host",
        "0",
        XAUTH_MIT_MAGIC_COOKIE,
        &[1; 16],
    );
    push_xauth_record(
        &mut raw,
        XAUTH_FAMILY_WILD,
        b"",
        "0",
        XAUTH_MIT_MAGIC_COOKIE,
        &[2; 16],
    );
    push_xauth_record(
        &mut raw,
        XAUTH_FAMILY_LOCAL,
        b"devbox",
        "0",
        XAUTH_MIT_MAGIC_COOKIE,
        &[3; 16],
    );
    push_xauth_record(
        &mut raw,
        XAUTH_FAMILY_LOCAL,
        b"devbox",
        "1",
        "XDM-AUTHORIZATION-1",
        &[4; 16],
    );

    let entries = parse_xauthority(&raw);
    assert_eq!(entries.len(), 4);

    let (name, data) = select_mit_magic_cookie(&entries, 0, Some("devbox")).unwrap();
    assert_eq!(name, XAUTH_MIT_MAGIC_COOKIE);
    assert_eq!(data, vec![3; 16]);

    let (_, wild_data) = select_mit_magic_cookie(&entries, 0, Some("unknown")).unwrap();
    assert_eq!(wild_data, vec![2; 16]);
    assert!(select_mit_magic_cookie(&entries, 9, Some("devbox")).is_none());

    // Truncated trailing bytes are safely ignored.
    let mut trunc = raw;
    trunc.extend_from_slice(&[0x01, 0x00, 0x00, 0x05, b'a']);
    assert_eq!(parse_xauthority(&trunc).len(), 4);
}

#[test]
fn linux_x11_proc_memory_parsers() {
    let statm = "12345 2560 1000 500 0 1200 0\n";
    let rss_4k = parse_proc_statm_rss_mb(statm, 4096).unwrap();
    assert!((rss_4k - 10.0).abs() < 0.001);
    let rss_16k = parse_proc_statm_rss_mb(statm, 16384).unwrap();
    assert!((rss_16k - 40.0).abs() < 0.001);
    assert_eq!(parse_proc_statm_rss_mb(statm, 0), None);
    assert_eq!(parse_proc_statm_rss_mb("onlyone", 4096), None);

    let status = "Name:\tlibreghub\nVmSize:\t102400 kB\nVmRSS:\t24576 kB\n";
    let vmrss = parse_proc_status_vmrss_mb(status).unwrap();
    assert!((vmrss - 24.0).abs() < 0.001);
    assert_eq!(parse_proc_status_vmrss_mb("Name:\ttest\n"), None);
}

#[test]
fn linux_x11_wire_codec_round_trip_and_put_image_chunking() {
    let setup_req = encode_setup_request("MIT-MAGIC-COOKIE-1", &[0xAA; 16]);
    assert_eq!(setup_req[0], b'l');
    assert_eq!(setup_req.len() % 4, 0);
    assert_eq!(u16::from_le_bytes([setup_req[2], setup_req[3]]), 11);
    assert_eq!(u16::from_le_bytes([setup_req[6], setup_req[7]]), 18);
    assert_eq!(u16::from_le_bytes([setup_req[8], setup_req[9]]), 16);

    // Construct a minimal valid setup reply body with 5-byte vendor ("X.Org") + 1 format + 1 screen.
    let mut body = vec![0u8; 32 + 8 + 8 + 40];
    body[0..4].copy_from_slice(&12_010_000u32.to_le_bytes());
    body[4..8].copy_from_slice(&0x0040_0000u32.to_le_bytes());
    body[8..12].copy_from_slice(&0x001F_FFFFu32.to_le_bytes());
    body[16..18].copy_from_slice(&5u16.to_le_bytes()); // vendor len = 5 -> padded to 8
    body[18..20].copy_from_slice(&4096u16.to_le_bytes()); // maximum_request_length (u32 units)
    body[20] = 1; // num_screens
    body[21] = 1; // num_formats
    body[22] = 0; // LSBFirst image byte order
    body[26] = 8; // min_keycode (distinct from maximum_request_length)
    body[27] = 255; // max_keycode
    let screen_off = 32 + 8 + 8;
    body[screen_off..screen_off + 4].copy_from_slice(&0x0000_0500u32.to_le_bytes());
    body[screen_off + 20..screen_off + 22].copy_from_slice(&1920u16.to_le_bytes());
    body[screen_off + 22..screen_off + 24].copy_from_slice(&1080u16.to_le_bytes());
    body[screen_off + 32..screen_off + 36].copy_from_slice(&0x21u32.to_le_bytes());
    body[screen_off + 38] = 24;
    body[screen_off + 39] = 0;

    let setup = parse_setup_reply_body(&body, 0).unwrap();
    assert_eq!(setup.maximum_request_length, 4096);
    assert_eq!(setup.max_request_bytes(), 16_384);
    assert_eq!(setup.root_window, 0x0500);
    assert_eq!(setup.root_depth, 24);
    assert_eq!((setup.screen_width, setup.screen_height), (1920, 1080));
    assert!(parse_setup_reply_body(&body[..12], 0).is_err());

    let mut xids = XidAllocator::new(setup.resource_id_base, setup.resource_id_mask);
    let w = xids.alloc();
    let gc = xids.alloc();
    assert_ne!(w, gc);
    assert_eq!(w & !setup.resource_id_mask, setup.resource_id_base);

    assert_eq!(
        encode_create_window(w, setup.root_window, 0, 0, 1040, 680, 24, 0x21, 0)[0],
        1
    );
    assert_eq!(encode_create_gc(gc, w, 1, 0)[0], 55);
    assert_eq!(encode_map_window(w)[0], 8);
    assert_eq!(encode_unmap_window(w)[0], 10);
    assert_eq!(encode_destroy_window(w)[0], 4);
    assert_eq!(encode_free_gc(gc)[0], 60);
    assert_eq!(encode_intern_atom(false, "WM_DELETE_WINDOW")[0], 16);
    assert_eq!(
        encode_change_property(w, ATOM_ATOM, ATOM_ATOM, 32, &[1, 2, 3, 4])[0],
        18
    );
    let hints = encode_wm_normal_hints_min_size(w, 840, 560);
    assert_eq!(
        u32::from_le_bytes([hints[4], hints[5], hints[6], hints[7]]),
        w
    );
    assert_eq!(
        u32::from_le_bytes([hints[8], hints[9], hints[10], hints[11]]),
        ATOM_WM_NORMAL_HINTS
    );
    assert_eq!(
        u32::from_le_bytes([hints[12], hints[13], hints[14], hints[15]]),
        ATOM_WM_SIZE_HINTS
    );
    let gp = encode_get_property(w, ATOM_ATOM, ATOM_CARDINAL, 0, 1);
    assert_eq!(gp[0], 20);
    assert_eq!(gp.len(), 24);

    // PutImage chunking: 100x20 image (8000 bytes) with 1624-byte budget -> 4 rows/chunk -> 5 chunks.
    let bgra: Vec<u8> = (0..(100 * 20 * 4)).map(|i| (i % 251) as u8).collect();
    let chunks = encode_put_image_chunks(w, gc, 100, 20, 24, &bgra, 1624);
    assert_eq!(chunks.len(), 5);
    let mut covered_rows = 0u16;
    for chunk in &chunks {
        assert!(chunk.len() <= 1624);
        assert_eq!(chunk[0], 72);
        let rows = u16::from_le_bytes([chunk[14], chunk[15]]);
        let dst_y = i16::from_le_bytes([chunk[18], chunk[19]]);
        assert_eq!(dst_y as u16, covered_rows);
        covered_rows += rows;
    }
    assert_eq!(covered_rows, 20);

    // Event decoding with SendEvent bit (0x80) set on ClientMessage.
    let mut cm = [0u8; 32];
    cm[0] = 33 | 0x80;
    cm[1] = 32;
    cm[8..12].copy_from_slice(&42u32.to_le_bytes());
    cm[12..16].copy_from_slice(&99u32.to_le_bytes());
    assert_eq!(
        decode_event(&cm),
        X11Event::ClientMessage {
            format: 32,
            msg_type: 42,
            data0: 99,
        }
    );

    let mut kp = [0u8; 32];
    kp[0] = 2;
    kp[1] = 9;
    kp[28..30].copy_from_slice(&0x0004u16.to_le_bytes());
    assert_eq!(
        decode_event(&kp),
        X11Event::KeyPress {
            keycode: 9,
            state: 0x0004,
        }
    );
    assert_eq!(x11_keycode_to_vk(9), Some(0x1B));
    assert_eq!(x11_keycode_to_vk(22), Some(0x08));
    assert_eq!(x11_keycode_to_vk(36), Some(0x0D));
    assert_eq!(x11_keycode_to_vk(104), Some(0x0D));
    assert_eq!(x11_keycode_to_vk(45), Some(0x4B));
    assert_eq!(x11_keycode_to_vk(56), Some(0x42));
    assert_eq!(x11_keycode_to_vk(59), Some(0xBC));
    assert_eq!(x11_keycode_to_vk(61), Some(0xBF));
    assert_eq!(x11_keycode_to_vk(111), Some(0x26));
    assert_eq!(x11_keycode_to_vk(113), Some(0x25));
    assert_eq!(x11_keycode_to_vk(114), Some(0x27));
    assert_eq!(x11_keycode_to_vk(116), Some(0x28));
    assert_eq!(x11_keycode_to_vk(13), None);
    assert_eq!(x11_keycode_to_vk(27), None);
    assert_eq!(x11_keycode_to_vk(37), None);
    assert_eq!(x11_keycode_to_vk(38), None);
    assert_eq!(x11_keycode_to_vk(39), None);
    assert_eq!(x11_keycode_to_vk(40), None);
    assert_eq!(x11_keycode_to_vk(66), None);
    assert_eq!(x11_keycode_to_vk(75), None);
    assert_eq!(win32_shell::linux_x11::x11_key_to_text(61, 0), Some('/'));
    assert_eq!(win32_shell::linux_x11::x11_key_to_text(45, 0), Some('k'));
    assert_eq!(
        win32_shell::linux_x11::x11_key_to_text(45, 0x0001),
        Some('K')
    );
    assert_eq!(win32_shell::linux_x11::x11_key_to_text(45, 0x0004), None);
    assert_eq!(win32_shell::linux_x11::x11_key_to_text(45, 0x0008), None);
    assert_eq!(win32_shell::linux_x11::x11_key_to_text(45, 0x0040), None);

    let mut bp = [0u8; 32];
    bp[0] = 4;
    bp[1] = 1;
    bp[24..26].copy_from_slice(&123i16.to_le_bytes());
    bp[26..28].copy_from_slice(&456i16.to_le_bytes());
    assert_eq!(
        decode_event(&bp),
        X11Event::ButtonPress {
            button: 1,
            x: 123,
            y: 456,
        }
    );

    let mut cfg = [0u8; 32];
    cfg[0] = 22;
    cfg[20..22].copy_from_slice(&1280u16.to_le_bytes());
    cfg[22..24].copy_from_slice(&720u16.to_le_bytes());
    assert_eq!(
        decode_event(&cfg),
        X11Event::ConfigureNotify {
            width: 1280,
            height: 720,
        }
    );
}

#[test]
fn linux_x11_framing_sequence_filtering_and_crop_stride() {
    // Partial reply split across multiple reads stays buffered without corrupting stream.
    let mut reply = [0u8; 36];
    reply[0] = 1; // Reply
    reply[1] = 32;
    reply[2..4].copy_from_slice(&7u16.to_le_bytes()); // seq = 7
    reply[4..8].copy_from_slice(&1u32.to_le_bytes()); // 1 extra u32 word (4 bytes)
    reply[32..36].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());

    let mut rx = Vec::new();
    rx.extend_from_slice(&reply[..10]);
    assert_eq!(try_take_packet(&mut rx), None);
    assert_eq!(rx.len(), 10);
    rx.extend_from_slice(&reply[10..33]);
    assert_eq!(try_take_packet(&mut rx), None);
    assert_eq!(rx.len(), 33);
    rx.extend_from_slice(&reply[33..]);

    // Prepend a stale error (seq=5) and an async KeyPress event before the matching reply (seq=7).
    let mut stream = Vec::new();
    let mut stale_err = [0u8; 32];
    stale_err[0] = 0;
    stale_err[2..4].copy_from_slice(&5u16.to_le_bytes());
    stream.extend_from_slice(&stale_err);
    let mut kp = [0u8; 32];
    kp[0] = 2;
    kp[1] = 9;
    stream.extend_from_slice(&kp);
    let mut ge = [0u8; 36];
    ge[0] = 35 | 0x80; // GeGenericEvent with SendEvent bit set
    ge[4..8].copy_from_slice(&1u32.to_le_bytes());
    stream.extend_from_slice(&ge);
    stream.extend_from_slice(&rx);

    let mut pending = std::collections::VecDeque::new();
    let matched = pop_matching_reply(&mut stream, &mut pending, 7).expect("reply should match");
    let (hdr, extra) = matched.expect("stale error seq=5 must be ignored");
    assert_eq!(u16::from_le_bytes([hdr[2], hdr[3]]), 7);
    assert_eq!(extra, 0xDEAD_BEEFu32.to_le_bytes());
    assert_eq!(
        pending.pop_front(),
        Some(X11Event::KeyPress {
            keycode: 9,
            state: 0,
        })
    );
    assert!(stream.is_empty());

    // Partial GeGenericEvent stays buffered until its trailing payload arrives.
    stream.extend_from_slice(&ge[..34]);
    assert_eq!(try_take_packet(&mut stream), None);
    stream.extend_from_slice(&ge[34..]);
    assert!(matches!(
        try_take_packet(&mut stream),
        Some(X11Packet::GenericEvent(_, ext)) if ext.len() == 4
    ));

    // PutImage clamps max_req_bytes > u16::MAX * 4 instead of returning empty.
    let big_w = 512u16;
    let big_h = 200u16; // 409,600 bytes > 262,140 byte core request cap
    let big_bgra = vec![0x11u8; usize::from(big_w) * usize::from(big_h) * 4];
    let chunks = encode_put_image_chunks(1, 2, big_w, big_h, 24, &big_bgra, usize::MAX);
    assert!(chunks.len() >= 2);
    let mut covered = 0u16;
    for chunk in &chunks {
        assert!(chunk.len() <= usize::from(u16::MAX) * 4);
        let rows = u16::from_le_bytes([chunk[14], chunk[15]]);
        let dst_y = i16::from_le_bytes([chunk[18], chunk[19]]);
        assert_eq!(dst_y as u16, covered);
        covered += rows;
    }
    assert_eq!(covered, big_h);

    // Cropped BGRA packing preserves row alignment without scanline shear.
    let mut fb = FrameBuffer::new(4, 2, ShellColor::rgb(0, 0, 0));
    // Row 0: pixel (0,0)=red, pixel (1,0)=green, pixel (2..3,0)=blue (cropped away)
    fb.pixels[0..4].copy_from_slice(&[255, 0, 0, 255]);
    fb.pixels[4..8].copy_from_slice(&[0, 255, 0, 255]);
    fb.pixels[8..12].copy_from_slice(&[0, 0, 255, 255]);
    // Row 1: pixel (0,1)=yellow, pixel (1,1)=cyan
    let r1 = 4 * 4;
    fb.pixels[r1..r1 + 4].copy_from_slice(&[255, 255, 0, 255]);
    fb.pixels[r1 + 4..r1 + 8].copy_from_slice(&[0, 255, 255, 255]);

    let mut cropped = Vec::new();
    pack_bgra_cropped(&fb, &mut cropped, 2, 2);
    assert_eq!(cropped.len(), 2 * 2 * 4);
    assert_eq!(&cropped[0..4], &[0, 0, 255, 255]); // red in BGRA
    assert_eq!(&cropped[4..8], &[0, 255, 0, 255]); // green in BGRA
    assert_eq!(&cropped[8..12], &[0, 255, 255, 255]); // yellow in BGRA
    assert_eq!(&cropped[12..16], &[255, 255, 0, 255]); // cyan in BGRA
}

#[test]
fn live_platform_memory_and_startup_alias() {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let mb =
            win32_shell::query_process_memory_mb().expect("memory readout should be available");
        assert!(
            mb.is_finite() && mb > 0.0,
            "unexpected memory readout: {mb}"
        );
    }
    assert_eq!(query_start_at_login(), query_start_with_windows());
}

#[test]
fn linux_hidraw_topology_signature_filters_logitech_and_detects_changes() {
    let mouse = (
        "hidraw2".to_string(),
        "DRIVER=hid-generic\nHID_ID=0003:0000046d:0000c547\nHID_UNIQ=abc123\n".to_string(),
    );
    let keyboard = (
        "hidraw0".to_string(),
        "HID_ID=0003:0000046D:0000C548\n".to_string(),
    );
    let other = (
        "hidraw1".to_string(),
        "HID_ID=0003:00001234:00005678\n".to_string(),
    );

    let sig_a =
        compute_hidraw_topology_signature(&[mouse.clone(), other.clone(), keyboard.clone()]);
    let sig_b = compute_hidraw_topology_signature(&[keyboard.clone(), mouse, other.clone()]);
    assert_eq!(sig_a, sig_b);
    assert_eq!(
        sig_a,
        "hidraw0:0003:0000046D:0000C548\nhidraw2:0003:0000046D:0000C547:abc123"
    );

    let sig_unplugged = compute_hidraw_topology_signature(&[keyboard, other]);
    assert_ne!(sig_a, sig_unplugged);
    assert!(compute_hidraw_topology_signature(&[]).is_empty());
}

#[test]
fn wayland_hyprland_and_sway_ipc_parsers() {
    assert_eq!(
        parse_hyprland_active_window_json(
            r#"{"address":"0x123","title":"Match \"1\"","class":"CS2","initialClass":"steam"}"#
        ),
        Some("cs2".to_string())
    );
    assert_eq!(
        parse_hyprland_active_window_json(r#"{"class":"","initialClass":"Steam"}"#),
        Some("steam".to_string())
    );
    assert_eq!(parse_hyprland_active_window_json("{}"), None);
    assert_eq!(parse_hyprland_active_window_json("{broken"), None);

    let req = encode_sway_ipc_get_tree();
    assert_eq!(&req[..6], b"i3-ipc");
    assert_eq!(u32::from_le_bytes([req[6], req[7], req[8], req[9]]), 0);
    assert_eq!(u32::from_le_bytes([req[10], req[11], req[12], req[13]]), 4);

    let sway_json = r#"{
        "type": "root",
        "nodes": [{
            "type": "workspace",
            "focused": false,
            "floating_nodes": [{
                "type": "floating_con",
                "focused": true,
                "app_id": "Code"
            }]
        }]
    }"#;
    let mut frame = Vec::from(&b"i3-ipc"[..]);
    frame.extend_from_slice(&(sway_json.len() as u32).to_le_bytes());
    frame.extend_from_slice(&4u32.to_le_bytes());
    frame.extend_from_slice(sway_json.as_bytes());
    let payload = decode_sway_ipc_reply(&frame).expect("valid sway frame");
    assert_eq!(
        parse_sway_tree_focused_app(std::str::from_utf8(payload).unwrap()),
        Some("code".to_string())
    );

    let xwayland_json = r#"{
        "nodes": [{
            "focused": true,
            "app_id": null,
            "window_properties": { "class": "Lutris" }
        }]
    }"#;
    assert_eq!(
        parse_sway_tree_focused_app(xwayland_json),
        Some("lutris".to_string())
    );

    let mut wrong_type = frame.clone();
    wrong_type[10] = 1;
    assert_eq!(decode_sway_ipc_reply(&wrong_type), None);
    assert_eq!(decode_sway_ipc_reply(&frame[..10]), None);
    assert_eq!(decode_sway_ipc_reply(b"not-ipc-frame-00"), None);

    let mut cursor = std::io::Cursor::new(&frame);
    let read_payload = read_sway_ipc_reply(&mut cursor, MAX_SWAY_TREE_BYTES).expect("framed read");
    assert_eq!(read_payload, sway_json.as_bytes());
    assert_eq!(
        read_sway_ipc_reply(&mut std::io::Cursor::new(&frame), sway_json.len() - 1),
        None
    );
    assert_eq!(
        read_sway_ipc_reply(&mut std::io::Cursor::new(&wrong_type), MAX_SWAY_TREE_BYTES),
        None
    );
    assert_eq!(
        read_sway_ipc_reply(
            &mut std::io::Cursor::new(&frame[..frame.len() - 1]),
            MAX_SWAY_TREE_BYTES
        ),
        None
    );
}

#[cfg(unix)]
#[test]
fn sway_ipc_framed_reader_returns_without_eof() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let (mut client, mut server) = UnixStream::pair().expect("unix stream pair");
    client
        .set_read_timeout(Some(Duration::from_millis(500)))
        .expect("set read timeout");

    let body = br#"{"nodes":[{"focused":true,"app_id":"Firefox"}]}"#;
    let mut frame = Vec::from(&b"i3-ipc"[..]);
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&4u32.to_le_bytes());
    frame.extend_from_slice(body);
    server.write_all(&frame).expect("write framed reply");

    let payload = read_sway_ipc_reply(&mut client, MAX_SWAY_TREE_BYTES)
        .expect("must return immediately without waiting for EOF");
    assert_eq!(
        parse_sway_tree_focused_app(std::str::from_utf8(&payload).unwrap()),
        Some("firefox".to_string())
    );
    drop(server);
}

#[test]
fn daemon_startup_generators_render_systemd_and_launch_agent() {
    let unit = render_linux_systemd_daemon_unit("/opt/Libre GHub/libreghub%1").unwrap();
    assert!(unit.contains("[Unit]"));
    assert!(unit.contains("[Service]"));
    assert!(unit.contains("ExecStart=\"/opt/Libre GHub/libreghub%%1\" --daemon"));
    assert!(unit.contains("Restart=on-failure"));
    assert!(unit.contains("WantedBy=default.target"));
    let dollar_unit = render_linux_systemd_daemon_unit("/opt/$HOME/libreghub").unwrap();
    assert!(dollar_unit.contains("ExecStart=\"/opt/$$HOME/libreghub\" --daemon"));
    assert!(render_linux_systemd_daemon_unit("relative/libreghub").is_err());
    assert!(render_linux_systemd_daemon_unit("/opt/bad\nbin").is_err());

    let plist = render_macos_daemon_launch_agent_plist(
        "/Applications/Libre G&Hub.app/Contents/MacOS/libreghub",
    )
    .unwrap();
    assert!(plist.contains(&format!("<string>{LAUNCH_AGENT_DAEMON_LABEL}</string>")));
    assert!(plist.contains("Libre G&amp;Hub.app"));
    assert!(plist.contains("<string>--daemon</string>"));
    assert!(plist.contains("<key>KeepAlive</key>"));
    assert!(plist.contains("<string>Background</string>"));
    assert!(render_macos_daemon_launch_agent_plist("").is_err());
}

#[test]
fn desktop_notification_rejects_empty_body() {
    assert!(send_desktop_notification("LibreGHub", "   \n\t  ").is_err());
}

#[test]
fn framebuffer_reuse_and_release_manage_capacity() {
    let mut fb = FrameBuffer::empty();
    assert_eq!((fb.width, fb.height, fb.pixels.len()), (0, 0, 0));

    let bg = ShellColor::rgba(11, 22, 33, 255);
    fb.clear_and_resize(32, 16, bg);
    assert_eq!((fb.width, fb.height), (32, 16));
    assert_eq!(fb.pixels.len(), 32 * 16 * 4);
    assert!(fb.pixels.chunks_exact(4).all(|px| px == [11, 22, 33, 255]));

    let cap = fb.pixels.capacity();
    let solid_white = ShellColor::rgba(255, 255, 255, 255);
    fb.clear(solid_white);
    assert_eq!(fb.pixels.capacity(), cap);
    assert!(fb.pixels.iter().all(|&b| b == 255));

    fb.clear_and_resize(8, 8, ShellColor::rgba(1, 2, 3, 4));
    assert_eq!(fb.pixels.len(), 8 * 8 * 4);
    assert_eq!(fb.pixels.capacity(), cap);
    assert!(fb.pixels.chunks_exact(4).all(|px| px == [1, 2, 3, 4]));

    fb.release();
    assert_eq!(
        (fb.width, fb.height, fb.pixels.len(), fb.pixels.capacity()),
        (0, 0, 0, 0)
    );
}
