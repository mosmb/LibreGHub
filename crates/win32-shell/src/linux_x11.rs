//! Pure-Rust, 100% safe X11/XWayland desktop shell and wire protocol client for Linux.
//!
//! Contains zero `unsafe` code. Pure protocol codecs, `$DISPLAY`/`.Xauthority` parsers,
//! and `/proc` memory parsers compile and run unit tests on all operating systems.

/// Parsed target extracted from a `$DISPLAY` environment variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayTarget {
    /// Local Unix domain socket connection (`/tmp/.X11-unix/X<display>`).
    Unix {
        /// Display number (`N`).
        display: u32,
        /// Screen index (`S`).
        screen: u32,
        /// Filesystem socket path.
        socket_path: String,
    },
    /// TCP connection (`host:display.screen` -> port `6000 + display`).
    Tcp {
        /// Hostname or IP address (IPv6 brackets stripped).
        host: String,
        /// Display number (`N`).
        display: u32,
        /// Screen index (`S`).
        screen: u32,
        /// TCP port (`6000 + display`).
        port: u16,
    },
}

/// Single parsed entry from an `.Xauthority` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XAuthEntry {
    /// Address family (`256` = Local, `65535` = Wild, `0` = Internet, `6` = Internet6).
    pub family: u16,
    /// Raw address bytes (hostname string for `FamilyLocal`).
    pub address: Vec<u8>,
    /// Display number string (empty means wildcard).
    pub display_number: String,
    /// Auth protocol name (e.g. `"MIT-MAGIC-COOKIE-1"`).
    pub name: String,
    /// Raw auth cookie bytes.
    pub data: Vec<u8>,
}

/// Parsed X11 connection setup summary for the selected screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11SetupInfo {
    /// Server release number.
    pub release_number: u32,
    /// Base XID allocated to this client.
    pub resource_id_base: u32,
    /// Bitmask of mutable client XID bits.
    pub resource_id_mask: u32,
    /// Maximum request length in 4-byte units.
    pub maximum_request_length: u16,
    /// Byte order for image pixels (`0` = LSBFirst, `1` = MSBFirst).
    pub image_byte_order: u8,
    /// Root window XID for the selected screen.
    pub root_window: u32,
    /// Root visual ID.
    pub root_visual: u32,
    /// Root window depth (typically `24` or `32`).
    pub root_depth: u8,
    /// Screen width in pixels.
    pub screen_width: u16,
    /// Screen height in pixels.
    pub screen_height: u16,
    /// Black pixel value.
    pub black_pixel: u32,
    /// White pixel value.
    pub white_pixel: u32,
}

impl X11SetupInfo {
    /// Maximum request payload size in bytes (at least 16 KiB per X11 core spec).
    #[must_use]
    pub fn max_request_bytes(&self) -> usize {
        (usize::from(self.maximum_request_length) * 4).max(16_384)
    }
}

/// Allocates valid client XIDs within `(resource_id_base, resource_id_mask)`.
#[derive(Debug, Clone)]
pub struct XidAllocator {
    base: u32,
    mask: u32,
    shift: u32,
    next: u32,
}

impl XidAllocator {
    /// Creates an allocator from X11 setup parameters.
    #[must_use]
    pub fn new(base: u32, mask: u32) -> Self {
        let shift = if mask == 0 { 0 } else { mask.trailing_zeros() };
        Self {
            base,
            mask,
            shift,
            next: 1,
        }
    }

    /// Returns the next unique XID.
    #[must_use]
    pub fn alloc(&mut self) -> u32 {
        let max_id = if self.mask == 0 {
            0
        } else {
            self.mask >> self.shift
        };
        let raw = (self.next & max_id) << self.shift;
        self.next = self.next.wrapping_add(1).max(1);
        self.base | (raw & self.mask)
    }
}

/// Decoded subset of X11 core events handled by the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11Event {
    /// Key pressed (`keycode` detail byte and modifier mask).
    KeyPress {
        /// Hardware/X11 keycode (Escape is commonly `9` on Xorg/evdev).
        keycode: u8,
        /// X11 modifier state bitmask (`0x01` = Shift, `0x04` = Control).
        state: u16,
    },
    /// Pointer button pressed (`1` = left, `4` = wheel up, `5` = wheel down).
    ButtonPress {
        /// Button number.
        button: u8,
        /// Window-relative X coordinate.
        x: i16,
        /// Window-relative Y coordinate.
        y: i16,
    },
    /// Pointer button released.
    ButtonRelease {
        /// Button number.
        button: u8,
        /// Window-relative X coordinate.
        x: i16,
        /// Window-relative Y coordinate.
        y: i16,
    },
    /// Pointer moved inside the window.
    MotionNotify {
        /// Window-relative X coordinate.
        x: i16,
        /// Window-relative Y coordinate.
        y: i16,
    },
    /// Exposed area requiring redraw.
    Expose {
        /// Remaining expose events in this batch.
        count: u16,
    },
    /// Window size or position changed.
    ConfigureNotify {
        /// Window width in pixels.
        width: u16,
        /// Window height in pixels.
        height: u16,
    },
    /// Client message (used for `WM_PROTOCOLS` / `WM_DELETE_WINDOW`).
    ClientMessage {
        /// Message type atom.
        msg_type: u32,
        /// Format (`8`, `16`, or `32`).
        format: u8,
        /// First 32-bit payload word (valid when `format == 32`).
        data0: u32,
    },
    /// Any other ignored X11 event opcode.
    Other {
        /// Masked event code (`byte[0] & 0x7F`).
        code: u8,
    },
}

/// Family constant for local hostname entries in `.Xauthority`.
pub const XAUTH_FAMILY_LOCAL: u16 = 256;
/// Family constant for wildcard entries in `.Xauthority`.
pub const XAUTH_FAMILY_WILD: u16 = 65535;
/// Auth protocol name used by Xorg and XWayland.
pub const XAUTH_MIT_MAGIC_COOKIE: &str = "MIT-MAGIC-COOKIE-1";

// X11 core protocol constants (X.Org Core Protocol specification).
const X11_BYTE_ORDER_LSB: u8 = b'l';
const X11_PROTO_MAJOR: u16 = 11;
const X11_PROTO_MINOR: u16 = 0;

const OP_CREATE_WINDOW: u8 = 1;
const OP_DESTROY_WINDOW: u8 = 4;
const OP_MAP_WINDOW: u8 = 8;
const OP_UNMAP_WINDOW: u8 = 10;
const OP_INTERN_ATOM: u8 = 16;
const OP_CHANGE_PROPERTY: u8 = 18;
const OP_GET_PROPERTY: u8 = 20;
const OP_CREATE_GC: u8 = 55;
const OP_FREE_GC: u8 = 60;
const OP_PUT_IMAGE: u8 = 72;

const WINDOW_CLASS_INPUT_OUTPUT: u16 = 1;
const CW_BACK_PIXEL: u32 = 0x0000_0002;
const CW_EVENT_MASK: u32 = 0x0000_0800;

const GC_FOREGROUND: u32 = 0x0000_0004;
const GC_BACKGROUND: u32 = 0x0000_0008;
const GC_GRAPHICS_EXPOSURES: u32 = 0x0001_0000;

const EVENT_KEY_PRESS: u32 = 1 << 0;
const EVENT_BUTTON_PRESS: u32 = 1 << 2;
const EVENT_BUTTON_RELEASE: u32 = 1 << 3;
const EVENT_POINTER_MOTION: u32 = 1 << 6;
const EVENT_EXPOSURE: u32 = 1 << 15;
const EVENT_STRUCTURE_NOTIFY: u32 = 1 << 17;

/// Predefined X11 atom `ATOM`.
pub const ATOM_ATOM: u32 = 4;
/// Predefined X11 atom `CARDINAL`.
pub const ATOM_CARDINAL: u32 = 6;
/// Predefined X11 atom `STRING`.
pub const ATOM_STRING: u32 = 31;
/// Predefined X11 atom `WINDOW`.
pub const ATOM_WINDOW: u32 = 33;
/// Predefined X11 atom `WM_NORMAL_HINTS`.
pub const ATOM_WM_NORMAL_HINTS: u32 = 40;
/// Predefined X11 atom `WM_SIZE_HINTS`.
pub const ATOM_WM_SIZE_HINTS: u32 = 41;
/// Predefined X11 atom `WM_NAME`.
pub const ATOM_WM_NAME: u32 = 39;

const PROP_MODE_REPLACE: u8 = 0;
const IMAGE_FORMAT_ZPIXMAP: u8 = 2;
const WM_SIZE_HINTS_PMIN_SIZE: u32 = 1 << 4;

/// Parses a `$DISPLAY` value (`:0`, `:0.0`, `unix:1`, `localhost:10.0`, `[::1]:0`).
pub fn parse_display(raw: &str) -> Result<DisplayTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("DISPLAY is empty.".to_string());
    }

    if trimmed.starts_with('/') {
        let display = trimmed
            .rsplit('X')
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        return Ok(DisplayTarget::Unix {
            display,
            screen: 0,
            socket_path: trimmed.to_string(),
        });
    }

    let (host, rest) = if let Some(after_bracket) = trimmed.strip_prefix('[') {
        let (ipv6, tail) = after_bracket
            .split_once("]:")
            .ok_or_else(|| format!("Invalid IPv6 DISPLAY value: {trimmed}"))?;
        (ipv6, tail)
    } else {
        trimmed
            .rsplit_once(':')
            .ok_or_else(|| format!("DISPLAY is missing ':': {trimmed}"))?
    };

    let (disp_str, screen_str) = match rest.split_once('.') {
        Some((d, s)) => (d, Some(s)),
        None => (rest, None),
    };

    if disp_str.is_empty() {
        return Err(format!("DISPLAY is missing display number: {trimmed}"));
    }
    let display = disp_str
        .parse::<u32>()
        .map_err(|_| format!("Invalid display number in DISPLAY: {trimmed}"))?;
    let screen = match screen_str {
        Some(s) if !s.is_empty() => s
            .parse::<u32>()
            .map_err(|_| format!("Invalid screen number in DISPLAY: {trimmed}"))?,
        Some(_) => return Err(format!("Empty screen number in DISPLAY: {trimmed}")),
        None => 0,
    };

    if host.is_empty() || host == "unix" || host == "unix/" {
        Ok(DisplayTarget::Unix {
            display,
            screen,
            socket_path: format!("/tmp/.X11-unix/X{display}"),
        })
    } else {
        let port_u32 = 6000u32
            .checked_add(display)
            .ok_or_else(|| format!("DISPLAY port overflow: {trimmed}"))?;
        let port = u16::try_from(port_u32)
            .map_err(|_| format!("DISPLAY port out of range: {port_u32}"))?;
        Ok(DisplayTarget::Tcp {
            host: host.to_string(),
            display,
            screen,
            port,
        })
    }
}

/// Parses binary `.Xauthority` records (big-endian length-prefixed libXau format).
#[must_use]
pub fn parse_xauthority(bytes: &[u8]) -> Vec<XAuthEntry> {
    let mut entries = Vec::new();
    let mut pos = 0usize;

    while let Some(family) = read_u16_be(bytes, &mut pos) {
        let Some(address) = read_counted_bytes_be(bytes, &mut pos) else {
            break;
        };
        let Some(num_bytes) = read_counted_bytes_be(bytes, &mut pos) else {
            break;
        };
        let Some(name_bytes) = read_counted_bytes_be(bytes, &mut pos) else {
            break;
        };
        let Some(data) = read_counted_bytes_be(bytes, &mut pos) else {
            break;
        };
        entries.push(XAuthEntry {
            family,
            address,
            display_number: String::from_utf8_lossy(&num_bytes).into_owned(),
            name: String::from_utf8_lossy(&name_bytes).into_owned(),
            data,
        });
    }

    entries
}

/// Selects the best `MIT-MAGIC-COOKIE-1` entry for `display` and optional local hostname.
#[must_use]
pub fn select_mit_magic_cookie(
    entries: &[XAuthEntry],
    display: u32,
    hostname: Option<&str>,
) -> Option<(String, Vec<u8>)> {
    let disp_str = display.to_string();
    let mut best_rank: Option<u8> = None;
    let mut best: Option<&XAuthEntry> = None;

    for entry in entries {
        if entry.name != XAUTH_MIT_MAGIC_COOKIE {
            continue;
        }
        let disp_matches = entry.display_number.is_empty() || entry.display_number == disp_str;
        if !disp_matches {
            continue;
        }
        let rank = if entry.family == XAUTH_FAMILY_LOCAL {
            if let Some(host) = hostname {
                if entry.address == host.as_bytes() && entry.display_number == disp_str {
                    0
                } else if entry.display_number == disp_str {
                    2
                } else {
                    3
                }
            } else if entry.display_number == disp_str {
                2
            } else {
                3
            }
        } else if entry.family == XAUTH_FAMILY_WILD {
            1
        } else {
            continue;
        };

        let is_better = match best_rank {
            None => true,
            Some(cur) => rank < cur,
        };
        if is_better {
            best_rank = Some(rank);
            best = Some(entry);
        }
    }

    best.map(|e| (e.name.clone(), e.data.clone()))
}

/// Parses RSS memory in MiB from Linux `/proc/self/statm` given `page_size_bytes`.
#[must_use]
pub fn parse_proc_statm_rss_mb(contents: &str, page_size_bytes: u64) -> Option<f32> {
    if page_size_bytes == 0 {
        return None;
    }
    let rss_pages = contents.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    let bytes = rss_pages.saturating_mul(page_size_bytes);
    Some(bytes as f32 / (1024.0 * 1024.0))
}

/// Parses `VmRSS:` in MiB from Linux `/proc/self/status` (independent of kernel page size).
#[must_use]
pub fn parse_proc_status_vmrss_mb(contents: &str) -> Option<f32> {
    for line in contents.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kib = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(kib as f32 / 1024.0);
        }
    }
    None
}

/// Encodes an X11 little-endian connection setup request packet.
#[must_use]
pub fn encode_setup_request(auth_name: &str, auth_data: &[u8]) -> Vec<u8> {
    let name_bytes = auth_name.as_bytes();
    let name_len = name_bytes.len().min(u16::MAX as usize);
    let data_len = auth_data.len().min(u16::MAX as usize);
    let mut buf = Vec::with_capacity(12 + pad4(name_len) + pad4(data_len));
    buf.push(X11_BYTE_ORDER_LSB);
    buf.push(0);
    buf.extend_from_slice(&X11_PROTO_MAJOR.to_le_bytes());
    buf.extend_from_slice(&X11_PROTO_MINOR.to_le_bytes());
    buf.extend_from_slice(&(name_len as u16).to_le_bytes());
    buf.extend_from_slice(&(data_len as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&name_bytes[..name_len]);
    push_pad4(&mut buf, name_len);
    buf.extend_from_slice(&auth_data[..data_len]);
    push_pad4(&mut buf, data_len);
    buf
}

/// Parses the X11 setup reply body (after the 8-byte header has been validated as status `1`).
pub fn parse_setup_reply_body(body: &[u8], screen_index: u32) -> Result<X11SetupInfo, String> {
    if body.len() < 32 {
        return Err("X11 setup reply body is truncated.".to_string());
    }
    let release_number = u32_le(body, 0)?;
    let resource_id_base = u32_le(body, 4)?;
    let resource_id_mask = u32_le(body, 8)?;
    let vendor_len = usize::from(u16_le(body, 16)?);
    let num_screens = usize::from(body[20]);
    let num_formats = usize::from(body[21]);
    let image_byte_order = body[22];
    let maximum_request_length = u16_le(body, 18)?;

    let mut pos = 32usize
        .checked_add(pad4(vendor_len))
        .and_then(|p| p.checked_add(num_formats.saturating_mul(8)))
        .ok_or_else(|| "X11 setup reply offset overflow.".to_string())?;

    if num_screens == 0 {
        return Err("X11 server reported zero screens.".to_string());
    }
    let target_screen = usize::try_from(screen_index)
        .unwrap_or(0)
        .min(num_screens - 1);

    let mut chosen: Option<X11SetupInfo> = None;
    for idx in 0..num_screens {
        if pos + 40 > body.len() {
            return Err("X11 screen descriptor is truncated.".to_string());
        }
        let root_window = u32_le(body, pos)?;
        let white_pixel = u32_le(body, pos + 8)?;
        let black_pixel = u32_le(body, pos + 12)?;
        let screen_width = u16_le(body, pos + 20)?;
        let screen_height = u16_le(body, pos + 22)?;
        let root_visual = u32_le(body, pos + 32)?;
        let root_depth = body[pos + 38];
        let allowed_depths_len = usize::from(body[pos + 39]);

        if idx == target_screen {
            chosen = Some(X11SetupInfo {
                release_number,
                resource_id_base,
                resource_id_mask,
                maximum_request_length,
                image_byte_order,
                root_window,
                root_visual,
                root_depth,
                screen_width,
                screen_height,
                black_pixel,
                white_pixel,
            });
        }

        pos += 40;
        for _ in 0..allowed_depths_len {
            if pos + 8 > body.len() {
                return Err("X11 depth descriptor is truncated.".to_string());
            }
            let visuals_len = usize::from(u16_le(body, pos + 2)?);
            pos = pos
                .checked_add(8)
                .and_then(|p| p.checked_add(visuals_len.saturating_mul(24)))
                .ok_or_else(|| "X11 visuals offset overflow.".to_string())?;
        }
    }

    chosen.ok_or_else(|| "X11 screen descriptor not found.".to_string())
}

/// Encodes a `CreateWindow` request for an `InputOutput` top-level window.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn encode_create_window(
    wid: u32,
    parent: u32,
    x: i16,
    y: i16,
    width: u16,
    height: u16,
    depth: u8,
    visual: u32,
    bg_pixel: u32,
) -> Vec<u8> {
    let event_mask = EVENT_KEY_PRESS
        | EVENT_BUTTON_PRESS
        | EVENT_BUTTON_RELEASE
        | EVENT_POINTER_MOTION
        | EVENT_EXPOSURE
        | EVENT_STRUCTURE_NOTIFY;
    let value_mask = CW_BACK_PIXEL | CW_EVENT_MASK;
    let len_u32 = 10u16; // 8 header words + 2 value words.

    let mut buf = Vec::with_capacity(usize::from(len_u32) * 4);
    buf.push(OP_CREATE_WINDOW);
    buf.push(depth);
    buf.extend_from_slice(&len_u32.to_le_bytes());
    buf.extend_from_slice(&wid.to_le_bytes());
    buf.extend_from_slice(&parent.to_le_bytes());
    buf.extend_from_slice(&x.to_le_bytes());
    buf.extend_from_slice(&y.to_le_bytes());
    buf.extend_from_slice(&width.max(1).to_le_bytes());
    buf.extend_from_slice(&height.max(1).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // border_width
    buf.extend_from_slice(&WINDOW_CLASS_INPUT_OUTPUT.to_le_bytes());
    buf.extend_from_slice(&visual.to_le_bytes());
    buf.extend_from_slice(&value_mask.to_le_bytes());
    buf.extend_from_slice(&bg_pixel.to_le_bytes());
    buf.extend_from_slice(&event_mask.to_le_bytes());
    buf
}

/// Encodes a `MapWindow` request.
#[must_use]
pub fn encode_map_window(wid: u32) -> [u8; 8] {
    encode_window_only_req(OP_MAP_WINDOW, wid)
}

/// Encodes an `UnmapWindow` request.
#[must_use]
pub fn encode_unmap_window(wid: u32) -> [u8; 8] {
    encode_window_only_req(OP_UNMAP_WINDOW, wid)
}

/// Encodes a `DestroyWindow` request.
#[must_use]
pub fn encode_destroy_window(wid: u32) -> [u8; 8] {
    encode_window_only_req(OP_DESTROY_WINDOW, wid)
}

/// Encodes a `FreeGC` request.
#[must_use]
pub fn encode_free_gc(gc: u32) -> [u8; 8] {
    encode_window_only_req(OP_FREE_GC, gc)
}

fn encode_window_only_req(opcode: u8, xid: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    out[0] = opcode;
    out[2..4].copy_from_slice(&2u16.to_le_bytes());
    out[4..8].copy_from_slice(&xid.to_le_bytes());
    out
}

/// Encodes a `CreateGC` request with `graphics-exposures = false`.
#[must_use]
pub fn encode_create_gc(gc: u32, drawable: u32, foreground: u32, background: u32) -> Vec<u8> {
    let value_mask = GC_FOREGROUND | GC_BACKGROUND | GC_GRAPHICS_EXPOSURES;
    let len_u32 = 7u16;
    let mut buf = Vec::with_capacity(usize::from(len_u32) * 4);
    buf.push(OP_CREATE_GC);
    buf.push(0);
    buf.extend_from_slice(&len_u32.to_le_bytes());
    buf.extend_from_slice(&gc.to_le_bytes());
    buf.extend_from_slice(&drawable.to_le_bytes());
    buf.extend_from_slice(&value_mask.to_le_bytes());
    buf.extend_from_slice(&foreground.to_le_bytes());
    buf.extend_from_slice(&background.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf
}

/// Encodes an `InternAtom` request.
#[must_use]
pub fn encode_intern_atom(only_if_exists: bool, name: &str) -> Vec<u8> {
    let bytes = name.as_bytes();
    let padded = pad4(bytes.len());
    let len_u32 = (2 + padded / 4) as u16;
    let mut buf = Vec::with_capacity(usize::from(len_u32) * 4);
    buf.push(OP_INTERN_ATOM);
    buf.push(u8::from(only_if_exists));
    buf.extend_from_slice(&len_u32.to_le_bytes());
    buf.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(bytes);
    push_pad4(&mut buf, bytes.len());
    buf
}

/// Encodes a `ChangeProperty` request (`PropModeReplace`).
#[must_use]
pub fn encode_change_property(
    wid: u32,
    property: u32,
    prop_type: u32,
    format: u8,
    data: &[u8],
) -> Vec<u8> {
    let units = match format {
        16 => data.len() / 2,
        32 => data.len() / 4,
        _ => data.len(),
    };
    let padded = pad4(data.len());
    let len_u32 = (6 + padded / 4) as u16;
    let mut buf = Vec::with_capacity(usize::from(len_u32) * 4);
    buf.push(OP_CHANGE_PROPERTY);
    buf.push(PROP_MODE_REPLACE);
    buf.extend_from_slice(&len_u32.to_le_bytes());
    buf.extend_from_slice(&wid.to_le_bytes());
    buf.extend_from_slice(&property.to_le_bytes());
    buf.extend_from_slice(&prop_type.to_le_bytes());
    buf.push(format);
    buf.extend_from_slice(&[0u8; 3]);
    buf.extend_from_slice(&(units as u32).to_le_bytes());
    buf.extend_from_slice(data);
    push_pad4(&mut buf, data.len());
    buf
}

/// Encodes `WM_NORMAL_HINTS` setting only `PMinSize` (`min_width`, `min_height`).
#[must_use]
pub fn encode_wm_normal_hints_min_size(wid: u32, min_width: u32, min_height: u32) -> Vec<u8> {
    let mut hints = [0u32; 18];
    hints[0] = WM_SIZE_HINTS_PMIN_SIZE;
    hints[5] = min_width;
    hints[6] = min_height;
    let mut raw = Vec::with_capacity(hints.len() * 4);
    for word in hints {
        raw.extend_from_slice(&word.to_le_bytes());
    }
    encode_change_property(wid, ATOM_WM_NORMAL_HINTS, ATOM_WM_SIZE_HINTS, 32, &raw)
}

/// Encodes a `GetProperty` request.
#[must_use]
pub fn encode_get_property(
    wid: u32,
    property: u32,
    prop_type: u32,
    long_offset: u32,
    long_length: u32,
) -> [u8; 24] {
    let mut buf = [0u8; 24];
    buf[0] = OP_GET_PROPERTY;
    buf[1] = 0; // delete = false
    buf[2..4].copy_from_slice(&6u16.to_le_bytes());
    buf[4..8].copy_from_slice(&wid.to_le_bytes());
    buf[8..12].copy_from_slice(&property.to_le_bytes());
    buf[12..16].copy_from_slice(&prop_type.to_le_bytes());
    buf[16..20].copy_from_slice(&long_offset.to_le_bytes());
    buf[20..24].copy_from_slice(&long_length.to_le_bytes());
    buf
}

/// Encodes a 32-bpp `ZPixmap` `PutImage` blit split into chunks fitting within `max_req_bytes`.
#[must_use]
pub fn encode_put_image_chunks(
    drawable: u32,
    gc: u32,
    width: u16,
    height: u16,
    depth: u8,
    bgra: &[u8],
    max_req_bytes: usize,
) -> Vec<Vec<u8>> {
    let w = usize::from(width);
    let h = usize::from(height);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let row_bytes = w.saturating_mul(4);
    let needed = row_bytes.saturating_mul(h);
    if bgra.len() < needed || row_bytes == 0 {
        return Vec::new();
    }

    const HEADER_BYTES: usize = 24;
    let effective_max = max_req_bytes.min(usize::from(u16::MAX) * 4);
    let payload_budget = effective_max.saturating_sub(HEADER_BYTES);
    let max_rows_per_chunk = (payload_budget / row_bytes).max(1);

    let mut chunks = Vec::new();
    let mut y = 0usize;
    while y < h {
        let rows = (h - y).min(max_rows_per_chunk);
        let data_len = rows * row_bytes;
        let padded = pad4(data_len);
        let len_u32 = 6 + padded / 4;
        if len_u32 > usize::from(u16::MAX) {
            break;
        }
        let mut buf = Vec::with_capacity(HEADER_BYTES + padded);
        buf.push(OP_PUT_IMAGE);
        buf.push(IMAGE_FORMAT_ZPIXMAP);
        buf.extend_from_slice(&(len_u32 as u16).to_le_bytes());
        buf.extend_from_slice(&drawable.to_le_bytes());
        buf.extend_from_slice(&gc.to_le_bytes());
        buf.extend_from_slice(&width.to_le_bytes());
        buf.extend_from_slice(&(rows as u16).to_le_bytes());
        buf.extend_from_slice(&0i16.to_le_bytes());
        buf.extend_from_slice(&(y as i16).to_le_bytes());
        buf.push(0); // left_pad
        buf.push(depth);
        buf.extend_from_slice(&0u16.to_le_bytes());
        let start = y * row_bytes;
        buf.extend_from_slice(&bgra[start..start + data_len]);
        push_pad4(&mut buf, data_len);
        chunks.push(buf);
        y += rows;
    }
    chunks
}

/// Decodes a fixed 32-byte X11 event packet into [`X11Event`].
#[must_use]
pub fn decode_event(packet: &[u8; 32]) -> X11Event {
    let code = packet[0] & 0x7F;
    match code {
        2 => X11Event::KeyPress {
            keycode: packet[1],
            state: u16::from_le_bytes([packet[28], packet[29]]),
        },
        4 => X11Event::ButtonPress {
            button: packet[1],
            x: i16::from_le_bytes([packet[24], packet[25]]),
            y: i16::from_le_bytes([packet[26], packet[27]]),
        },
        5 => X11Event::ButtonRelease {
            button: packet[1],
            x: i16::from_le_bytes([packet[24], packet[25]]),
            y: i16::from_le_bytes([packet[26], packet[27]]),
        },
        6 => X11Event::MotionNotify {
            x: i16::from_le_bytes([packet[24], packet[25]]),
            y: i16::from_le_bytes([packet[26], packet[27]]),
        },
        12 => X11Event::Expose {
            count: u16::from_le_bytes([packet[16], packet[17]]),
        },
        22 => X11Event::ConfigureNotify {
            width: u16::from_le_bytes([packet[20], packet[21]]),
            height: u16::from_le_bytes([packet[22], packet[23]]),
        },
        33 => X11Event::ClientMessage {
            format: packet[1],
            msg_type: u32::from_le_bytes([packet[8], packet[9], packet[10], packet[11]]),
            data0: u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]),
        },
        other => X11Event::Other { code: other },
    }
}

const X11_KEY_ESCAPE: u8 = 9;
const X11_KEY_BACKSPACE: u8 = 22;
const X11_KEY_RETURN: u8 = 36;
const X11_KEY_K: u8 = 45;
const X11_KEY_B: u8 = 56;
const X11_KEY_COMMA: u8 = 59;
const X11_KEY_SLASH: u8 = 61;
const X11_KEY_KP_ENTER: u8 = 104;
const X11_KEY_UP: u8 = 111;
const X11_KEY_LEFT: u8 = 113;
const X11_KEY_RIGHT: u8 = 114;
const X11_KEY_DOWN: u8 = 116;

const VK_BACK: u32 = 0x08;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_B: u32 = 0x42;
const VK_K: u32 = 0x4B;
const VK_OEM_COMMA: u32 = 0xBC;
const VK_OEM_2: u32 = 0xBF;

const X11_STATE_SHIFT_MASK: u16 = 0x0001;
const X11_STATE_CONTROL_MASK: u16 = 0x0004;
const X11_STATE_ALT_MASK: u16 = 0x0008;
const X11_STATE_SUPER_MASK: u16 = 0x0040;

/// Maps common X11 evdev keycodes to Win32 virtual-key codes used by `ShellEvent::KeyDown`.
#[must_use]
pub fn x11_keycode_to_vk(keycode: u8) -> Option<u32> {
    match keycode {
        X11_KEY_ESCAPE => Some(VK_ESCAPE),
        X11_KEY_BACKSPACE => Some(VK_BACK),
        X11_KEY_RETURN | X11_KEY_KP_ENTER => Some(VK_RETURN),
        X11_KEY_K => Some(VK_K),
        X11_KEY_B => Some(VK_B),
        X11_KEY_COMMA => Some(VK_OEM_COMMA),
        X11_KEY_SLASH => Some(VK_OEM_2),
        X11_KEY_UP => Some(VK_UP),
        X11_KEY_LEFT => Some(VK_LEFT),
        X11_KEY_RIGHT => Some(VK_RIGHT),
        X11_KEY_DOWN => Some(VK_DOWN),
        _ => None,
    }
}

/// Maps printable US-layout X11 evdev keycodes to characters when no shortcut modifier is held.
#[must_use]
pub fn x11_key_to_text(keycode: u8, state: u16) -> Option<char> {
    if (state & (X11_STATE_CONTROL_MASK | X11_STATE_ALT_MASK | X11_STATE_SUPER_MASK)) != 0 {
        return None;
    }
    let shift = (state & X11_STATE_SHIFT_MASK) != 0;
    let pick = |lo: char, hi: char| if shift { hi } else { lo };
    let ch = match keycode {
        10 => pick('1', '!'),
        11 => pick('2', '@'),
        12 => pick('3', '#'),
        13 => pick('4', '$'),
        14 => pick('5', '%'),
        15 => pick('6', '^'),
        16 => pick('7', '&'),
        17 => pick('8', '*'),
        18 => pick('9', '('),
        19 => pick('0', ')'),
        20 => pick('-', '_'),
        21 => pick('=', '+'),
        24 => pick('q', 'Q'),
        25 => pick('w', 'W'),
        26 => pick('e', 'E'),
        27 => pick('r', 'R'),
        28 => pick('t', 'T'),
        29 => pick('y', 'Y'),
        30 => pick('u', 'U'),
        31 => pick('i', 'I'),
        32 => pick('o', 'O'),
        33 => pick('p', 'P'),
        34 => pick('[', '{'),
        35 => pick(']', '}'),
        38 => pick('a', 'A'),
        39 => pick('s', 'S'),
        40 => pick('d', 'D'),
        41 => pick('f', 'F'),
        42 => pick('g', 'G'),
        43 => pick('h', 'H'),
        44 => pick('j', 'J'),
        45 => pick('k', 'K'),
        46 => pick('l', 'L'),
        47 => pick(';', ':'),
        48 => pick('\'', '"'),
        49 => pick('`', '~'),
        51 => pick('\\', '|'),
        52 => pick('z', 'Z'),
        53 => pick('x', 'X'),
        54 => pick('c', 'C'),
        55 => pick('v', 'V'),
        56 => pick('b', 'B'),
        57 => pick('n', 'N'),
        58 => pick('m', 'M'),
        59 => pick(',', '<'),
        60 => pick('.', '>'),
        61 => pick('/', '?'),
        65 => ' ',
        _ => return None,
    };
    Some(ch)
}

/// Decoded X11 server-to-client framed message extracted from a persistent receive buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11Packet {
    /// Protocol error packet (32 bytes, opcode `0`).
    Error([u8; 32]),
    /// Protocol reply header + trailing `length * 4` bytes (opcode `1`).
    Reply([u8; 32], Vec<u8>),
    /// X Generic Event extension packet + trailing `length * 4` bytes (event `35`).
    GenericEvent([u8; 32], Vec<u8>),
    /// Core 32-byte event.
    Event(X11Event),
}

/// Extracts the 16-bit request sequence number from an X11 reply/error header.
#[must_use]
pub fn packet_sequence(hdr: &[u8; 32]) -> u16 {
    u16::from_le_bytes([hdr[2], hdr[3]])
}

/// Attempts to pop one complete X11 packet from `rx_buf` without discarding partial reads.
#[must_use]
pub fn try_take_packet(rx_buf: &mut Vec<u8>) -> Option<X11Packet> {
    if rx_buf.len() < 32 {
        return None;
    }
    let code = rx_buf[0];
    let is_reply = code == 1;
    let is_ge_event = (code & 0x7F) == 35;

    if is_reply || is_ge_event {
        let extra_u32 = u32::from_le_bytes([rx_buf[4], rx_buf[5], rx_buf[6], rx_buf[7]]);
        let extra_bytes = (extra_u32 as usize).checked_mul(4)?;
        let total = 32usize.checked_add(extra_bytes)?;
        if rx_buf.len() < total {
            return None;
        }
        let mut hdr = [0u8; 32];
        hdr.copy_from_slice(&rx_buf[..32]);
        let extra = rx_buf[32..total].to_vec();
        rx_buf.drain(..total);
        return if is_reply {
            Some(X11Packet::Reply(hdr, extra))
        } else {
            Some(X11Packet::GenericEvent(hdr, extra))
        };
    }

    let mut hdr = [0u8; 32];
    hdr.copy_from_slice(&rx_buf[..32]);
    rx_buf.drain(..32);
    if code == 0 {
        Some(X11Packet::Error(hdr))
    } else {
        Some(X11Packet::Event(decode_event(&hdr)))
    }
}

/// Framed X11 reply header (`32` bytes) and trailing `length * 4` payload bytes.
pub type X11Reply = ([u8; 32], Vec<u8>);

/// Filters `rx_buf` packets waiting for a reply matching `expected_seq`, queuing async events.
///
/// Returns `Some(Ok((hdr, extra)))` on matching reply, `Some(Err(hdr))` on matching error,
/// or `None` when no matching reply/error is currently buffered.
pub fn pop_matching_reply(
    rx_buf: &mut Vec<u8>,
    pending_events: &mut std::collections::VecDeque<X11Event>,
    expected_seq: u16,
) -> Option<Result<X11Reply, [u8; 32]>> {
    while let Some(pkt) = try_take_packet(rx_buf) {
        match pkt {
            X11Packet::Reply(hdr, extra) => {
                if packet_sequence(&hdr) == expected_seq {
                    return Some(Ok((hdr, extra)));
                }
            }
            X11Packet::Error(hdr) => {
                if packet_sequence(&hdr) == expected_seq {
                    return Some(Err(hdr));
                }
            }
            X11Packet::GenericEvent(_, _) => {}
            X11Packet::Event(ev) => pending_events.push_back(ev),
        }
    }
    None
}

/// Converts a top-left `draw_w x draw_h` crop of `fb` into tightly packed BGRA8 rows.
pub fn pack_bgra_cropped(
    fb: &crate::types::FrameBuffer,
    dst: &mut Vec<u8>,
    draw_w: u16,
    draw_h: u16,
) {
    let dw = usize::from(draw_w).min(usize::try_from(fb.width).unwrap_or(0));
    let dh = usize::from(draw_h).min(usize::try_from(fb.height).unwrap_or(0));
    let dst_row_bytes = dw.saturating_mul(4);
    let src_row_bytes = usize::try_from(fb.width).unwrap_or(0).saturating_mul(4);
    dst.resize(dst_row_bytes.saturating_mul(dh), 255);
    if dw == 0 || dh == 0 {
        return;
    }
    if dst_row_bytes == src_row_bytes {
        fb.copy_to_bgra(dst);
        return;
    }
    for y in 0..dh {
        let src_start = y * src_row_bytes;
        let dst_start = y * dst_row_bytes;
        if src_start + dst_row_bytes > fb.pixels.len() {
            break;
        }
        let src_row = &fb.pixels[src_start..src_start + dst_row_bytes];
        let dst_row = &mut dst[dst_start..dst_start + dst_row_bytes];
        let mut i = 0usize;
        while i + 3 < dst_row_bytes {
            dst_row[i] = src_row[i + 2];
            dst_row[i + 1] = src_row[i + 1];
            dst_row[i + 2] = src_row[i];
            dst_row[i + 3] = 255;
            i += 4;
        }
    }
}

fn pad4(len: usize) -> usize {
    (len + 3) & !3
}

fn push_pad4(buf: &mut Vec<u8>, len: usize) {
    let rem = pad4(len) - len;
    buf.resize(buf.len() + rem, 0);
}

fn read_u16_be(bytes: &[u8], pos: &mut usize) -> Option<u16> {
    let end = pos.checked_add(2)?;
    let slice = bytes.get(*pos..end)?;
    *pos = end;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_counted_bytes_be(bytes: &[u8], pos: &mut usize) -> Option<Vec<u8>> {
    let len = usize::from(read_u16_be(bytes, pos)?);
    let end = pos.checked_add(len)?;
    let slice = bytes.get(*pos..end)?;
    *pos = end;
    Some(slice.to_vec())
}

fn u16_le(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| "Unexpected EOF reading u16.".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn u32_le(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| "Unexpected EOF reading u32.".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// USB vendor ID for Logitech peripherals (`0x046D`).
pub const LOGITECH_USB_VID: u32 = 0x046D;

const SWAY_IPC_MAGIC: &[u8; 6] = b"i3-ipc";
const SWAY_IPC_TYPE_GET_TREE: u32 = 4;
const SWAY_IPC_HEADER_LEN: usize = 14;
/// Maximum Sway/i3 IPC `GET_TREE` reply payload size accepted (1 MiB).
pub const MAX_SWAY_TREE_BYTES: usize = 1_048_576;
const MINI_JSON_MAX_DEPTH: usize = 64;

/// Builds a deterministic signature for attached Logitech (`0x046D`) `/sys/class/hidraw` devices.
#[must_use]
pub fn compute_hidraw_topology_signature(entries: &[(String, String)]) -> String {
    let mut matched = Vec::<(String, String, String)>::new();
    for (dev_name, uevent) in entries {
        let mut hid_id: Option<String> = None;
        let mut hid_uniq = String::new();
        let mut is_logitech = false;
        for line in uevent.lines() {
            if let Some(val) = line.strip_prefix("HID_ID=") {
                if hid_id_matches_vendor(val, LOGITECH_USB_VID) {
                    is_logitech = true;
                    hid_id = Some(val.trim().to_ascii_uppercase());
                }
            } else if let Some(val) = line.strip_prefix("HID_UNIQ=") {
                hid_uniq = val.trim().to_string();
            }
        }
        if is_logitech {
            if let Some(id) = hid_id {
                matched.push((dev_name.clone(), id, hid_uniq));
            }
        }
    }
    matched.sort();
    matched
        .into_iter()
        .map(|(dev, id, uniq)| {
            if uniq.is_empty() {
                format!("{dev}:{id}")
            } else {
                format!("{dev}:{id}:{uniq}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn hid_id_matches_vendor(raw: &str, expected_vid: u32) -> bool {
    let mut parts = raw.trim().split(':');
    let _bus = parts.next();
    let Some(vid_hex) = parts.next() else {
        return false;
    };
    u32::from_str_radix(vid_hex.trim(), 16).is_ok_and(|vid| vid == expected_vid)
}

/// Encodes a Sway/i3 IPC `GET_TREE` request frame (14 bytes).
#[must_use]
pub fn encode_sway_ipc_get_tree() -> [u8; 14] {
    let mut buf = [0u8; 14];
    buf[..6].copy_from_slice(SWAY_IPC_MAGIC);
    buf[6..10].copy_from_slice(&0u32.to_le_bytes());
    buf[10..14].copy_from_slice(&SWAY_IPC_TYPE_GET_TREE.to_le_bytes());
    buf
}

fn parse_sway_ipc_header(header: &[u8; SWAY_IPC_HEADER_LEN]) -> Option<usize> {
    if &header[..6] != SWAY_IPC_MAGIC {
        return None;
    }
    let len = usize::try_from(u32::from_le_bytes([
        header[6], header[7], header[8], header[9],
    ]))
    .ok()?;
    let msg_type = u32::from_le_bytes([header[10], header[11], header[12], header[13]]);
    if msg_type != SWAY_IPC_TYPE_GET_TREE {
        return None;
    }
    Some(len)
}

/// Validates a Sway/i3 IPC reply frame and returns its JSON payload slice.
#[must_use]
pub fn decode_sway_ipc_reply(bytes: &[u8]) -> Option<&[u8]> {
    let header: &[u8; SWAY_IPC_HEADER_LEN] = bytes.get(..SWAY_IPC_HEADER_LEN)?.try_into().ok()?;
    let len = parse_sway_ipc_header(header)?;
    let end = SWAY_IPC_HEADER_LEN.checked_add(len)?;
    if bytes.len() < end {
        return None;
    }
    Some(&bytes[SWAY_IPC_HEADER_LEN..end])
}

/// Reads exactly one framed Sway/i3 IPC `GET_TREE` reply without waiting for socket EOF.
pub fn read_sway_ipc_reply(
    reader: &mut impl std::io::Read,
    max_payload_bytes: usize,
) -> Option<Vec<u8>> {
    let mut header = [0u8; SWAY_IPC_HEADER_LEN];
    reader.read_exact(&mut header).ok()?;
    let payload_len = parse_sway_ipc_header(&header)?;
    if payload_len > max_payload_bytes {
        return None;
    }
    let mut payload = vec![0u8; payload_len];
    reader.read_exact(&mut payload).ok()?;
    Some(payload)
}

/// Extracts the normalized foreground application name from Hyprland `j/activewindow` JSON.
#[must_use]
pub fn parse_hyprland_active_window_json(raw: &str) -> Option<String> {
    let val = parse_mini_json(raw)?;
    let class = val
        .get_str("class")
        .filter(|s| !s.trim().is_empty())
        .or_else(|| val.get_str("initialClass").filter(|s| !s.trim().is_empty()))?;
    crate::tray_badge::normalize_process_basename(class)
}

/// Extracts the normalized focused application name from Sway `GET_TREE` JSON.
#[must_use]
pub fn parse_sway_tree_focused_app(raw: &str) -> Option<String> {
    let root = parse_mini_json(raw)?;
    find_sway_focused_app(&root)
}

fn find_sway_focused_app(node: &MiniJson) -> Option<String> {
    let is_focused = node.get_bool("focused") == Some(true);
    if is_focused {
        if let Some(app_id) = node.get_str("app_id").filter(|s| !s.trim().is_empty()) {
            return crate::tray_badge::normalize_process_basename(app_id);
        }
        if let Some(props) = node.get("window_properties") {
            if let Some(class) = props.get_str("class").filter(|s| !s.trim().is_empty()) {
                return crate::tray_badge::normalize_process_basename(class);
            }
        }
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(MiniJson::Array(children)) = node.get(key) {
            for child in children {
                if let Some(found) = find_sway_focused_app(child) {
                    return Some(found);
                }
            }
        }
    }
    None
}

enum MiniJson {
    Null,
    Bool(bool),
    Number,
    Str(String),
    Array(Vec<MiniJson>),
    Object(Vec<(String, MiniJson)>),
}

impl MiniJson {
    fn get(&self, key: &str) -> Option<&MiniJson> {
        match self {
            Self::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Self::Str(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key) {
            Some(Self::Bool(b)) => Some(*b),
            _ => None,
        }
    }
}

struct MiniJsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

fn parse_mini_json(raw: &str) -> Option<MiniJson> {
    let mut parser = MiniJsonParser {
        bytes: raw.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos == parser.bytes.len() {
        Some(val)
    } else {
        None
    }
}

impl MiniJsonParser<'_> {
    fn skip_ws(&mut self) {
        while self
            .bytes
            .get(self.pos)
            .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<MiniJson> {
        if depth > MINI_JSON_MAX_DEPTH {
            return None;
        }
        self.skip_ws();
        match *self.bytes.get(self.pos)? {
            b'"' => self.parse_string().map(MiniJson::Str),
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b't' => self.consume_lit(b"true").map(|()| MiniJson::Bool(true)),
            b'f' => self.consume_lit(b"false").map(|()| MiniJson::Bool(false)),
            b'n' => self.consume_lit(b"null").map(|()| MiniJson::Null),
            b'-' | b'0'..=b'9' => self.skip_number().map(|()| MiniJson::Number),
            _ => None,
        }
    }

    fn consume_lit(&mut self, lit: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn skip_number(&mut self) -> Option<()> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return None;
        }
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return None;
            }
        }
        if self
            .bytes
            .get(self.pos)
            .is_some_and(|b| matches!(b, b'e' | b'E'))
        {
            self.pos += 1;
            if self
                .bytes
                .get(self.pos)
                .is_some_and(|b| matches!(b, b'+' | b'-'))
            {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return None;
            }
        }
        (self.pos > start).then_some(())
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            match b {
                b'"' => {
                    self.pos += 1;
                    return Some(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\x08'),
                        b'f' => out.push('\x0C'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self.bytes.get(self.pos..self.pos + 4)?;
                            let hex_str = std::str::from_utf8(hex).ok()?;
                            let code = u32::from_str_radix(hex_str, 16).ok()?;
                            self.pos += 4;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u") {
                                    let low_hex = self.bytes.get(self.pos + 2..self.pos + 6)?;
                                    let low_str = std::str::from_utf8(low_hex).ok()?;
                                    let low = u32::from_str_radix(low_str, 16).ok()?;
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        let combined =
                                            0x10000 + (((code - 0xD800) << 10) | (low - 0xDC00));
                                        out.push(char::from_u32(combined)?);
                                        self.pos += 6;
                                    } else {
                                        return None;
                                    }
                                } else {
                                    return None;
                                }
                            } else {
                                out.push(char::from_u32(code)?);
                            }
                        }
                        _ => return None,
                    }
                }
                0x00..=0x1F => return None,
                0x20..=0x7F => {
                    out.push(char::from(b));
                    self.pos += 1;
                }
                _ => {
                    let rest = std::str::from_utf8(self.bytes.get(self.pos..)?).ok()?;
                    let ch = rest.chars().next()?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        None
    }

    fn parse_array(&mut self, depth: usize) -> Option<MiniJson> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(MiniJson::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(MiniJson::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<MiniJson> {
        self.pos += 1;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(MiniJson::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(MiniJson::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod runtime {
    use std::collections::VecDeque;
    use std::io::{ErrorKind, Read, Write};
    use std::net::TcpStream;
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixStream};
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::{
        compute_hidraw_topology_signature, encode_change_property, encode_create_gc,
        encode_create_window, encode_destroy_window, encode_free_gc, encode_get_property,
        encode_intern_atom, encode_map_window, encode_put_image_chunks, encode_setup_request,
        encode_sway_ipc_get_tree, encode_unmap_window, encode_wm_normal_hints_min_size,
        pack_bgra_cropped, parse_display, parse_hyprland_active_window_json,
        parse_proc_statm_rss_mb, parse_proc_status_vmrss_mb, parse_setup_reply_body,
        parse_sway_tree_focused_app, parse_xauthority, pop_matching_reply, read_sway_ipc_reply,
        select_mit_magic_cookie, try_take_packet, x11_key_to_text, x11_keycode_to_vk,
        DisplayTarget, X11Event, X11Packet, X11Reply, X11SetupInfo, XidAllocator, ATOM_ATOM,
        ATOM_CARDINAL, ATOM_STRING, ATOM_WINDOW, ATOM_WM_NAME, MAX_SWAY_TREE_BYTES,
        X11_STATE_CONTROL_MASK,
    };
    use crate::text_raster::rasterize_text_commands;
    use crate::tray_badge::normalize_process_basename;
    use crate::types::{
        HostMetrics, ShellAction, ShellCallbacks, ShellConfig, ShellEvent, WindowKind,
    };

    const FRAME_POLL_TIMEOUT: Duration = Duration::from_millis(25);
    const ANIMATION_INTERVAL: Duration = Duration::from_millis(50);
    const FOREGROUND_POLL_INTERVAL: Duration = Duration::from_millis(250);
    const USB_TOPOLOGY_POLL_INTERVAL: Duration = Duration::from_millis(250);
    const USB_TOPOLOGY_DEBOUNCE: Duration = Duration::from_millis(400);
    const BATTERY_REFRESH_INTERVAL: Duration = Duration::from_secs(60);
    const WAYLAND_IPC_TIMEOUT: Duration = Duration::from_millis(200);
    const MAX_HYPRLAND_REPLY_BYTES: u64 = 65_536;

    enum X11Stream {
        Unix(UnixStream),
        Tcp(TcpStream),
    }

    impl Read for X11Stream {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            match self {
                Self::Unix(s) => s.read(buf),
                Self::Tcp(s) => s.read(buf),
            }
        }
    }

    impl Write for X11Stream {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            match self {
                Self::Unix(s) => s.write(buf),
                Self::Tcp(s) => s.write(buf),
            }
        }

        fn flush(&mut self) -> std::io::Result<()> {
            match self {
                Self::Unix(s) => s.flush(),
                Self::Tcp(s) => s.flush(),
            }
        }
    }

    impl X11Stream {
        fn set_read_timeout(&self, timeout: Option<Duration>) -> std::io::Result<()> {
            match self {
                Self::Unix(s) => s.set_read_timeout(timeout),
                Self::Tcp(s) => s.set_read_timeout(timeout),
            }
        }
    }

    struct X11Connection {
        stream: X11Stream,
        setup: X11SetupInfo,
        xids: XidAllocator,
        pending_events: VecDeque<X11Event>,
        rx_buf: Vec<u8>,
        seq: u16,
    }

    impl X11Connection {
        fn connect_env() -> Result<Self, String> {
            let raw_display = std::env::var("DISPLAY")
                .map_err(|_| "DISPLAY environment variable is not set.".to_string())?;
            let target = parse_display(&raw_display)?;
            let (display, screen, stream) = match target {
                DisplayTarget::Unix {
                    display,
                    screen,
                    socket_path,
                } => {
                    let unix = match UnixStream::connect(&socket_path) {
                        Ok(s) => s,
                        Err(fs_err) => {
                            let abstract_addr =
                                SocketAddr::from_abstract_name(socket_path.as_bytes()).map_err(
                                    |e| format!("Failed to build abstract X11 socket addr: {e}"),
                                )?;
                            UnixStream::connect_addr(&abstract_addr).map_err(|abs_err| {
                                format!(
                                    "Failed to connect to X11 socket {socket_path}: {fs_err} (abstract fallback: {abs_err})"
                                )
                            })?
                        }
                    };
                    (display, screen, X11Stream::Unix(unix))
                }
                DisplayTarget::Tcp {
                    host,
                    display,
                    screen,
                    port,
                } => {
                    let tcp = TcpStream::connect((host.as_str(), port))
                        .map_err(|e| format!("Failed to connect to X11 TCP {host}:{port}: {e}"))?;
                    (display, screen, X11Stream::Tcp(tcp))
                }
            };

            let (auth_name, auth_data) = load_xauth_cookie(display).unwrap_or_default();
            let mut conn = Self {
                stream,
                setup: X11SetupInfo {
                    release_number: 0,
                    resource_id_base: 0,
                    resource_id_mask: 0,
                    maximum_request_length: 0,
                    image_byte_order: 0,
                    root_window: 0,
                    root_visual: 0,
                    root_depth: 24,
                    screen_width: 0,
                    screen_height: 0,
                    black_pixel: 0,
                    white_pixel: 0,
                },
                xids: XidAllocator::new(0, 0),
                pending_events: VecDeque::new(),
                rx_buf: Vec::with_capacity(4096),
                seq: 0,
            };

            let req = encode_setup_request(&auth_name, &auth_data);
            conn.write_all(&req)?;
            conn.stream
                .flush()
                .map_err(|e| format!("X11 setup flush failed: {e}"))?;

            let mut header = [0u8; 8];
            conn.read_exact(&mut header)?;
            let status = header[0];
            let extra_u32 = usize::from(u16::from_le_bytes([header[6], header[7]]));
            let mut body = vec![0u8; extra_u32 * 4];
            if !body.is_empty() {
                conn.read_exact(&mut body)?;
            }
            if status != 1 {
                let reason_len = usize::from(header[1]).min(body.len());
                let reason = String::from_utf8_lossy(&body[..reason_len]);
                return Err(format!(
                    "X11 connection rejected (status {status}): {reason}"
                ));
            }

            let setup = parse_setup_reply_body(&body, screen)?;
            conn.xids = XidAllocator::new(setup.resource_id_base, setup.resource_id_mask);
            conn.setup = setup;
            Ok(conn)
        }

        fn write_all(&mut self, bytes: &[u8]) -> Result<(), String> {
            self.stream
                .write_all(bytes)
                .map_err(|e| format!("X11 write failed: {e}"))
        }

        fn send_request(&mut self, bytes: &[u8]) -> Result<u16, String> {
            self.write_all(bytes)?;
            self.seq = self.seq.wrapping_add(1);
            Ok(self.seq)
        }

        fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), String> {
            let mut offset = 0usize;
            while offset < buf.len() {
                match self.stream.read(&mut buf[offset..]) {
                    Ok(0) => return Err("X11 server closed connection.".to_string()),
                    Ok(n) => offset += n,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(format!("X11 read failed: {e}")),
                }
            }
            Ok(())
        }

        fn fill_rx_once(&mut self) -> Result<bool, String> {
            let mut tmp = [0u8; 4096];
            loop {
                match self.stream.read(&mut tmp) {
                    Ok(0) => return Err("X11 server closed connection.".to_string()),
                    Ok(n) => {
                        self.rx_buf.extend_from_slice(&tmp[..n]);
                        return Ok(true);
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                        return Ok(false);
                    }
                    Err(e) => return Err(format!("X11 read error: {e}")),
                }
            }
        }

        fn wait_for_reply(&mut self, expected_seq: u16) -> Result<Option<X11Reply>, String> {
            let _ = self.stream.set_read_timeout(Some(Duration::from_secs(2)));
            let result = loop {
                if let Some(matched) =
                    pop_matching_reply(&mut self.rx_buf, &mut self.pending_events, expected_seq)
                {
                    break match matched {
                        Ok(reply) => Ok(Some(reply)),
                        Err(_) => Ok(None),
                    };
                }
                if !self.fill_rx_once()? {
                    break Ok(None);
                }
            };
            let _ = self.stream.set_read_timeout(Some(FRAME_POLL_TIMEOUT));
            result
        }

        fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> Result<u32, String> {
            let req = encode_intern_atom(only_if_exists, name);
            let seq = self.send_request(&req)?;
            self.stream
                .flush()
                .map_err(|e| format!("X11 flush failed: {e}"))?;
            let Some((pkt, _)) = self.wait_for_reply(seq)? else {
                return Ok(0);
            };
            Ok(u32::from_le_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]))
        }

        fn get_property_u32(
            &mut self,
            wid: u32,
            prop: u32,
            prop_type: u32,
        ) -> Result<Option<u32>, String> {
            let req = encode_get_property(wid, prop, prop_type, 0, 1);
            let seq = self.send_request(&req)?;
            self.stream
                .flush()
                .map_err(|e| format!("X11 flush failed: {e}"))?;
            let Some((pkt, extra)) = self.wait_for_reply(seq)? else {
                return Ok(None);
            };
            if pkt[1] != 32 || extra.len() < 4 {
                return Ok(None);
            }
            Ok(Some(u32::from_le_bytes([
                extra[0], extra[1], extra[2], extra[3],
            ])))
        }

        fn poll_event(&mut self) -> Result<Option<X11Event>, String> {
            if let Some(ev) = self.pending_events.pop_front() {
                return Ok(Some(ev));
            }
            loop {
                match try_take_packet(&mut self.rx_buf) {
                    Some(X11Packet::Event(ev)) => return Ok(Some(ev)),
                    Some(
                        X11Packet::Error(_)
                        | X11Packet::Reply(_, _)
                        | X11Packet::GenericEvent(_, _),
                    ) => continue,
                    None => {
                        if !self.fill_rx_once()? {
                            return Ok(None);
                        }
                    }
                }
            }
        }
    }

    fn load_xauth_cookie(display: u32) -> Option<(String, Vec<u8>)> {
        let path = std::env::var_os("XAUTHORITY")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".Xauthority")))?;
        let bytes = std::fs::read(path).ok()?;
        let entries = parse_xauthority(&bytes);
        let hostname = std::fs::read_to_string("/etc/hostname")
            .ok()
            .map(|s| s.trim().to_string());
        select_mit_magic_cookie(&entries, display, hostname.as_deref())
    }

    fn query_foreground_app(
        conn: &mut X11Connection,
        atom_active_window: u32,
        atom_wm_pid: u32,
    ) -> Result<Option<String>, String> {
        if atom_active_window == 0 || atom_wm_pid == 0 {
            return Ok(None);
        }
        let Some(active_wid) =
            conn.get_property_u32(conn.setup.root_window, atom_active_window, ATOM_WINDOW)?
        else {
            return Ok(None);
        };
        if active_wid == 0 {
            return Ok(None);
        }
        let Some(pid) = conn.get_property_u32(active_wid, atom_wm_pid, ATOM_CARDINAL)? else {
            return Ok(None);
        };
        if pid == 0 {
            return Ok(None);
        }
        let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) else {
            return Ok(None);
        };
        Ok(normalize_process_basename(&comm))
    }

    pub(crate) fn query_linux_memory_mb() -> Option<f32> {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            if let Some(mb) = parse_proc_status_vmrss_mb(&status) {
                return Some(mb);
            }
        }
        let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
        parse_proc_statm_rss_mb(&statm, 4096)
    }

    pub(crate) fn query_linux_reduced_motion() -> bool {
        std::env::var("GTK_ENABLE_ANIMATIONS").is_ok_and(|v| v.trim() == "0")
    }

    pub(crate) fn query_linux_hid_topology_signature() -> Option<String> {
        let dir = std::fs::read_dir("/sys/class/hidraw").ok()?;
        let mut entries = Vec::new();
        for item in dir.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            let uevent_path = item.path().join("device").join("uevent");
            if let Ok(uevent) = std::fs::read_to_string(uevent_path) {
                entries.push((name, uevent));
            }
        }
        Some(compute_hidraw_topology_signature(&entries))
    }

    fn query_hyprland_foreground_process() -> Option<String> {
        let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
        if sig.is_empty() || sig.contains('/') || sig.contains("..") {
            return None;
        }
        let mut candidates = Vec::new();
        if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
            if !xdg.is_empty() {
                candidates.push(
                    PathBuf::from(xdg)
                        .join("hypr")
                        .join(&sig)
                        .join(".socket.sock"),
                );
            }
        }
        candidates.push(PathBuf::from("/tmp/hypr").join(&sig).join(".socket.sock"));
        for path in candidates {
            let Ok(mut stream) = UnixStream::connect(&path) else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(WAYLAND_IPC_TIMEOUT));
            let _ = stream.set_write_timeout(Some(WAYLAND_IPC_TIMEOUT));
            if stream.write_all(b"j/activewindow").is_err() {
                continue;
            }
            let mut buf = Vec::new();
            if stream
                .take(MAX_HYPRLAND_REPLY_BYTES)
                .read_to_end(&mut buf)
                .is_err()
            {
                continue;
            }
            if let Ok(raw) = std::str::from_utf8(&buf) {
                if let Some(app) = parse_hyprland_active_window_json(raw) {
                    return Some(app);
                }
            }
        }
        None
    }

    fn query_sway_foreground_process() -> Option<String> {
        let sock = std::env::var("SWAYSOCK").ok()?;
        if sock.is_empty() {
            return None;
        }
        let mut stream = UnixStream::connect(&sock).ok()?;
        let _ = stream.set_read_timeout(Some(WAYLAND_IPC_TIMEOUT));
        let _ = stream.set_write_timeout(Some(WAYLAND_IPC_TIMEOUT));
        let req = encode_sway_ipc_get_tree();
        stream.write_all(&req).ok()?;
        let payload = read_sway_ipc_reply(&mut stream, MAX_SWAY_TREE_BYTES)?;
        let json = std::str::from_utf8(&payload).ok()?;
        parse_sway_tree_focused_app(json)
    }

    pub(crate) fn query_linux_wayland_foreground_process() -> Option<String> {
        query_hyprland_foreground_process().or_else(query_sway_foreground_process)
    }

    pub(crate) fn query_linux_foreground_process() -> Option<String> {
        if let Some(app) = query_linux_wayland_foreground_process() {
            return Some(app);
        }
        let mut conn = X11Connection::connect_env().ok()?;
        let active = conn.intern_atom("_NET_ACTIVE_WINDOW", true).ok()?;
        let pid = conn.intern_atom("_NET_WM_PID", true).ok()?;
        query_foreground_app(&mut conn, active, pid).ok().flatten()
    }

    pub(crate) fn send_linux_notification(title: &str, body: &str) -> Result<(), String> {
        let status = Command::new("notify-send")
            .args(["--app-name=LibreGHub", "--", title, body])
            .status()
            .map_err(|err| format!("Failed to invoke notify-send: {err}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("notify-send exited with status {status}."))
        }
    }

    pub(crate) fn pick_linux_open_file(title: &str) -> Option<String> {
        if let Ok(output) = Command::new("zenity")
            .args([
                "--file-selection",
                &format!("--title={title}"),
                "--file-filter=G HUB / JSON | *.db *.json",
            ])
            .output()
        {
            if output.status.success() {
                let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !path.is_empty() {
                    return Some(path);
                }
            } else {
                return None;
            }
        }

        let output = Command::new("kdialog")
            .args(["--getopenfilename", ".", "*.db *.json", "--title", title])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path.is_empty() {
            None
        } else {
            Some(path)
        }
    }

    pub(crate) fn run_linux_x11_shell(
        config: ShellConfig,
        callbacks: &mut dyn ShellCallbacks,
    ) -> Result<(), String> {
        let mut conn = X11Connection::connect_env()?;
        let atom_wm_protocols = conn.intern_atom("WM_PROTOCOLS", false)?;
        let atom_wm_delete_window = conn.intern_atom("WM_DELETE_WINDOW", false)?;
        let atom_net_wm_name = conn.intern_atom("_NET_WM_NAME", false)?;
        let atom_utf8_string = conn.intern_atom("UTF8_STRING", false)?;
        let atom_net_active_window = conn.intern_atom("_NET_ACTIVE_WINDOW", true)?;
        let atom_net_wm_pid = conn.intern_atom("_NET_WM_PID", true)?;

        let mut width = config.default_width.max(config.min_width).max(1) as u16;
        let mut height = config.default_height.max(config.min_height).max(1) as u16;

        let wid = conn.xids.alloc();
        let gc = conn.xids.alloc();
        conn.send_request(&encode_create_window(
            wid,
            conn.setup.root_window,
            0,
            0,
            width,
            height,
            conn.setup.root_depth,
            conn.setup.root_visual,
            0x000F_172A,
        ))?;
        conn.send_request(&encode_create_gc(
            gc,
            wid,
            conn.setup.white_pixel,
            conn.setup.black_pixel,
        ))?;
        conn.send_request(&encode_wm_normal_hints_min_size(
            wid,
            config.min_width,
            config.min_height,
        ))?;
        conn.send_request(&encode_change_property(
            wid,
            ATOM_WM_NAME,
            ATOM_STRING,
            8,
            config.app_title.as_bytes(),
        ))?;
        if atom_net_wm_name != 0 && atom_utf8_string != 0 {
            conn.send_request(&encode_change_property(
                wid,
                atom_net_wm_name,
                atom_utf8_string,
                8,
                config.app_title.as_bytes(),
            ))?;
        }
        if atom_wm_protocols != 0 && atom_wm_delete_window != 0 {
            conn.send_request(&encode_change_property(
                wid,
                atom_wm_protocols,
                ATOM_ATOM,
                32,
                &atom_wm_delete_window.to_le_bytes(),
            ))?;
        }

        let mut window_mapped = !config.start_minimized;
        if window_mapped {
            conn.send_request(&encode_map_window(wid))?;
        }
        conn.stream.flush().ok();
        conn.stream
            .set_read_timeout(Some(if window_mapped {
                FRAME_POLL_TIMEOUT
            } else {
                FOREGROUND_POLL_INTERVAL
            }))
            .ok();

        let mut bgra_buf = Vec::<u8>::new();
        let mut needs_redraw = window_mapped;
        let mut last_title = config.app_title.clone();
        let mut last_anim = Instant::now();
        let mut last_fg_poll = Instant::now();
        let mut last_usb_poll = Instant::now();
        let mut last_battery = Instant::now();
        let mut last_reduced_motion_check = Instant::now();
        let mut cached_reduced_motion = query_linux_reduced_motion();
        let mut last_fg_app: Option<String> = None;
        let mut last_usb_sig: Option<String> = query_linux_hid_topology_signature();
        let mut pending_usb_change: Option<(Option<String>, Instant)> = None;

        'main: loop {
            if needs_redraw && window_mapped {
                let metrics = HostMetrics {
                    memory_mb: query_linux_memory_mb(),
                    reduced_motion: query_linux_reduced_motion(),
                    dpi_scale: 1.0,
                };
                let mut frame = callbacks.render_main(u32::from(width), u32::from(height), metrics);
                if frame.title != last_title {
                    conn.send_request(&encode_change_property(
                        wid,
                        ATOM_WM_NAME,
                        ATOM_STRING,
                        8,
                        frame.title.as_bytes(),
                    ))?;
                    if atom_net_wm_name != 0 && atom_utf8_string != 0 {
                        conn.send_request(&encode_change_property(
                            wid,
                            atom_net_wm_name,
                            atom_utf8_string,
                            8,
                            frame.title.as_bytes(),
                        ))?;
                    }
                    last_title = frame.title;
                }
                rasterize_text_commands(&mut frame.framebuffer, &frame.texts);
                let draw_w = frame.framebuffer.width.min(u32::from(width)) as u16;
                let draw_h = frame.framebuffer.height.min(u32::from(height)) as u16;
                pack_bgra_cropped(&frame.framebuffer, &mut bgra_buf, draw_w, draw_h);
                let max_req = conn.setup.max_request_bytes();
                for chunk in encode_put_image_chunks(
                    wid,
                    gc,
                    draw_w,
                    draw_h,
                    conn.setup.root_depth,
                    &bgra_buf,
                    max_req,
                ) {
                    conn.send_request(&chunk)?;
                }
                conn.stream.flush().ok();
                needs_redraw = false;
            }

            while let Some(ev) = conn.poll_event()? {
                let shell_event = match ev {
                    X11Event::Expose { count: 0 } => {
                        needs_redraw = true;
                        None
                    }
                    X11Event::ConfigureNotify {
                        width: nw,
                        height: nh,
                    } if nw > 0 && nh > 0 && (nw != width || nh != height) => {
                        width = nw;
                        height = nh;
                        needs_redraw = true;
                        Some(ShellEvent::Resize {
                            width: u32::from(nw),
                            height: u32::from(nh),
                        })
                    }
                    X11Event::ButtonPress { button: 1, x, y } => Some(ShellEvent::PointerDown {
                        window: WindowKind::Main,
                        x: f32::from(x.max(0)),
                        y: f32::from(y.max(0)),
                    }),
                    X11Event::ButtonRelease { button: 1, x, y } => Some(ShellEvent::PointerUp {
                        window: WindowKind::Main,
                        x: f32::from(x.max(0)),
                        y: f32::from(y.max(0)),
                    }),
                    X11Event::ButtonPress { button: 4, x, y } => Some(ShellEvent::Wheel {
                        window: WindowKind::Main,
                        x: f32::from(x.max(0)),
                        y: f32::from(y.max(0)),
                        delta_y: 120.0,
                    }),
                    X11Event::ButtonPress { button: 5, x, y } => Some(ShellEvent::Wheel {
                        window: WindowKind::Main,
                        x: f32::from(x.max(0)),
                        y: f32::from(y.max(0)),
                        delta_y: -120.0,
                    }),
                    X11Event::MotionNotify { x, y } => Some(ShellEvent::PointerMove {
                        window: WindowKind::Main,
                        x: f32::from(x.max(0)),
                        y: f32::from(y.max(0)),
                    }),
                    X11Event::KeyPress { keycode, state } => {
                        let ctrl = (state & X11_STATE_CONTROL_MASK) != 0;
                        if let Some(vk) = x11_keycode_to_vk(keycode) {
                            let key_action =
                                callbacks.handle_event(ShellEvent::KeyDown { vk, ctrl });
                            if apply_action(
                                key_action,
                                &mut conn,
                                wid,
                                &mut window_mapped,
                                &mut needs_redraw,
                                &config.app_title,
                                callbacks,
                            )? {
                                break 'main;
                            }
                        }
                        if let Some(ch) = x11_key_to_text(keycode, state) {
                            let text_action = callbacks.handle_event(ShellEvent::TextInput { ch });
                            if apply_action(
                                text_action,
                                &mut conn,
                                wid,
                                &mut window_mapped,
                                &mut needs_redraw,
                                &config.app_title,
                                callbacks,
                            )? {
                                break 'main;
                            }
                        }
                        None
                    }
                    X11Event::ClientMessage {
                        msg_type,
                        format: 32,
                        data0,
                    } if msg_type == atom_wm_protocols && data0 == atom_wm_delete_window => {
                        Some(ShellEvent::WindowClose)
                    }
                    _ => None,
                };

                if let Some(ev) = shell_event {
                    let action = callbacks.handle_event(ev);
                    if apply_action(
                        action,
                        &mut conn,
                        wid,
                        &mut window_mapped,
                        &mut needs_redraw,
                        &config.app_title,
                        callbacks,
                    )? {
                        break 'main;
                    }
                }
            }

            let now = Instant::now();
            if now.duration_since(last_reduced_motion_check) >= Duration::from_secs(1) {
                last_reduced_motion_check = now;
                cached_reduced_motion = query_linux_reduced_motion();
            }
            if window_mapped
                && !cached_reduced_motion
                && now.duration_since(last_anim) >= ANIMATION_INTERVAL
            {
                last_anim = now;
                let action = callbacks.handle_event(ShellEvent::TimerTick);
                if apply_action(
                    action,
                    &mut conn,
                    wid,
                    &mut window_mapped,
                    &mut needs_redraw,
                    &config.app_title,
                    callbacks,
                )? {
                    break 'main;
                }
            }
            if !window_mapped && !bgra_buf.is_empty() {
                bgra_buf.clear();
                bgra_buf.shrink_to_fit();
                let _ = conn.stream.set_read_timeout(Some(FOREGROUND_POLL_INTERVAL));
            }

            if now.duration_since(last_fg_poll) >= FOREGROUND_POLL_INTERVAL {
                last_fg_poll = now;
                let fg = query_foreground_app(&mut conn, atom_net_active_window, atom_net_wm_pid)?
                    .or_else(query_linux_wayland_foreground_process);
                if fg != last_fg_app {
                    last_fg_app = fg.clone();
                    let action = callbacks
                        .handle_event(ShellEvent::ForegroundAppChanged { process_name: fg });
                    if apply_action(
                        action,
                        &mut conn,
                        wid,
                        &mut window_mapped,
                        &mut needs_redraw,
                        &config.app_title,
                        callbacks,
                    )? {
                        break 'main;
                    }
                }
            }

            if now.duration_since(last_usb_poll) >= USB_TOPOLOGY_POLL_INTERVAL {
                last_usb_poll = now;
                let current_sig = query_linux_hid_topology_signature();
                if current_sig != last_usb_sig {
                    let pending_matches = pending_usb_change
                        .as_ref()
                        .is_some_and(|(sig, _)| *sig == current_sig);
                    if !pending_matches {
                        pending_usb_change = Some((current_sig, now));
                    }
                } else {
                    pending_usb_change = None;
                }
            }
            if let Some((ref sig, changed_at)) = pending_usb_change {
                if now.duration_since(changed_at) >= USB_TOPOLOGY_DEBOUNCE {
                    last_usb_sig = sig.clone();
                    pending_usb_change = None;
                    let action = callbacks.handle_event(ShellEvent::UsbTopologyChanged);
                    if apply_action(
                        action,
                        &mut conn,
                        wid,
                        &mut window_mapped,
                        &mut needs_redraw,
                        &config.app_title,
                        callbacks,
                    )? {
                        break 'main;
                    }
                }
            }

            if now.duration_since(last_battery) >= BATTERY_REFRESH_INTERVAL {
                last_battery = now;
                let action = callbacks.handle_event(ShellEvent::BatteryRefreshTick);
                if apply_action(
                    action,
                    &mut conn,
                    wid,
                    &mut window_mapped,
                    &mut needs_redraw,
                    &config.app_title,
                    callbacks,
                )? {
                    break 'main;
                }
            }
        }

        let _ = conn.send_request(&encode_free_gc(gc));
        let _ = conn.send_request(&encode_destroy_window(wid));
        let _ = conn.stream.flush();
        Ok(())
    }

    fn apply_action(
        action: ShellAction,
        conn: &mut X11Connection,
        wid: u32,
        window_mapped: &mut bool,
        needs_redraw: &mut bool,
        title: &str,
        callbacks: &mut dyn ShellCallbacks,
    ) -> Result<bool, String> {
        match action {
            ShellAction::None | ShellAction::HidePopover | ShellAction::TogglePopover => Ok(false),
            ShellAction::Redraw => {
                *needs_redraw = true;
                Ok(false)
            }
            ShellAction::ShowMain => {
                if !*window_mapped {
                    conn.send_request(&encode_map_window(wid))?;
                    conn.stream.flush().ok();
                    let _ = conn.stream.set_read_timeout(Some(FRAME_POLL_TIMEOUT));
                    *window_mapped = true;
                }
                *needs_redraw = true;
                Ok(false)
            }
            ShellAction::HideMain => {
                if *window_mapped {
                    conn.send_request(&encode_unmap_window(wid))?;
                    conn.stream.flush().ok();
                    let _ = conn.stream.set_read_timeout(Some(FOREGROUND_POLL_INTERVAL));
                    *window_mapped = false;
                }
                Ok(false)
            }
            ShellAction::OpenFilePicker => {
                let picked = pick_linux_open_file(title);
                let next = callbacks.file_selected(picked);
                apply_action(
                    next,
                    conn,
                    wid,
                    window_mapped,
                    needs_redraw,
                    title,
                    callbacks,
                )
            }
            ShellAction::Quit => Ok(true),
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) use runtime::{
    pick_linux_open_file, query_linux_foreground_process, query_linux_hid_topology_signature,
    query_linux_memory_mb, query_linux_reduced_motion, run_linux_x11_shell,
    send_linux_notification,
};
