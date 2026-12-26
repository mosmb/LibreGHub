#![allow(unsafe_code)]
//! Zero-dependency native Win32 desktop shell for LibreGHub.
//!
//! This is the only file in `crates/win32-shell` permitted to contain `unsafe`.
//! Every Win32/GDI handle is owned by a dedicated RAII guard so resources cannot leak.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use crate::types::{
    HostMetrics, RenderedFrame, ShellAction, ShellCallbacks, ShellColor, ShellConfig, ShellEvent,
    TextAlign, TextDrawCmd, WindowKind,
};

type Bool = i32;
type Hresult = i32;
type Atom = u16;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;
type Hwnd = isize;
type Hdc = isize;
type Hinstance = isize;
type Hicon = isize;
type Hcursor = isize;
type Hbrush = isize;
type Hbitmap = isize;
type Hfont = isize;
type Hmenu = isize;
type Hgdiobj = isize;
type Handle = isize;
type Dword = u32;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
const DWMWA_USE_IMMUTABLE_DARK_MODE: Dword = 20;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_TOPMOST: u32 = 0x0000_0008;

const SW_SHOW: i32 = 5;
const SW_HIDE: i32 = 0;
const SW_RESTORE: i32 = 9;
use std::sync::atomic::{AtomicBool, Ordering};

const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_SHOWWINDOW: u32 = 0x0040;
const HWND_TOPMOST: Hwnd = -1;

static IN_MODAL_LOOP: AtomicBool = AtomicBool::new(false);
static PENDING_FILE_PICKER: AtomicBool = AtomicBool::new(false);

const GWLP_USERDATA: i32 = -21;
const CW_USEDEFAULT: i32 = -2147483648;
const IDC_ARROW: usize = 32512;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_KEYDOWN: u32 = 0x0100;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_APP: u32 = 0x8000;
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;

const WA_INACTIVE: usize = 0;

const TRAY_ICON_ID: u32 = 1;
const NIM_ADD: Dword = 0x0000_0000;
const NIM_DELETE: Dword = 0x0000_0002;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;

const MF_STRING: u32 = 0x0000_0000;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;

const MENU_ID_OPEN: usize = 1001;
const MENU_ID_IMPORT: usize = 1002;
const MENU_ID_QUIT: usize = 1003;
const TIMER_ANIMATION_ID: usize = 1;
const TIMER_ANIMATION_MS: u32 = 50;

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;

const CLEARTYPE_QUALITY: u8 = 5;
const DEFAULT_CHARSET: u8 = 1;
const OUT_DEFAULT_PRECIS: u8 = 0;
const CLIP_DEFAULT_PRECIS: u8 = 0;
const DEFAULT_PITCH: u8 = 0;

const DT_LEFT: u32 = 0x0000_0000;
const DT_CENTER: u32 = 0x0000_0001;
const DT_RIGHT: u32 = 0x0000_0002;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_WORDBREAK: u32 = 0x0000_0010;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_NOPREFIX: u32 = 0x0000_0800;
const DT_END_ELLIPSIS: u32 = 0x0000_8000;

const SPI_GETWORKAREA: u32 = 0x0030;
const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;

const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_HIDEREADONLY: u32 = 0x0000_0004;

const MAIN_CLASS_NAME: &str = "LibreGHubMainWindow";
const POPOVER_CLASS_NAME: &str = "LibreGHubTrayPopover";

const DEFAULT_DPI: u32 = 96;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MinMaxInfo {
    pt_reserved: Point,
    pt_max_size: Point,
    pt_max_position: Point,
    pt_min_track_size: Point,
    pt_max_track_size: Point,
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: Hicon,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: Hicon,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: Wparam,
    l_param: Lparam,
    time: Dword,
    pt: Point,
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    f_erase: Bool,
    rc_paint: Rect,
    f_restore: Bool,
    f_inc_update: Bool,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BitmapInfoHeader {
    bi_size: Dword,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: Dword,
    bi_size_image: Dword,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: Dword,
    bi_clr_important: Dword,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct IconInfo {
    f_icon: Bool,
    x_hotspot: Dword,
    y_hotspot: Dword,
    hbm_mask: Hbitmap,
    hbm_color: Hbitmap,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: Dword,
    h_wnd: Hwnd,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: Hicon,
    sz_tip: [u16; 128],
    dw_state: Dword,
    dw_state_mask: Dword,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: Dword,
    guid_item: Guid,
    h_balloon_icon: Hicon,
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: Dword,
    hwnd_owner: Hwnd,
    h_instance: Hinstance,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: Dword,
    n_filter_index: Dword,
    lpstr_file: *mut u16,
    n_max_file: Dword,
    lpstr_file_title: *mut u16,
    n_max_file_title: Dword,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: Dword,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: Lparam,
    lpfn_hook: *const c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: Dword,
    flags_ex: Dword,
}

#[repr(C)]
struct ProcessMemoryCounters {
    cb: Dword,
    page_fault_count: Dword,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

// Verified against x86_64-w64-mingw32-gcc Windows SDK headers.
const _: () = {
    assert!(size_of::<WndClassExW>() == 80);
    assert!(size_of::<Msg>() == 48);
    assert!(size_of::<PaintStruct>() == 72);
    assert!(size_of::<BitmapInfoHeader>() == 40);
    assert!(size_of::<IconInfo>() == 32);
    assert!(size_of::<NotifyIconDataW>() == 976);
    assert!(size_of::<OpenFileNameW>() == 152);
    assert!(size_of::<ProcessMemoryCounters>() == 72);
    assert!(size_of::<MinMaxInfo>() == 40);
};

#[link(name = "user32")]
extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> Bool;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> Atom;
    fn CreateWindowExW(
        dw_ex_style: Dword,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: Dword,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: Hinstance,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn DestroyWindow(hwnd: Hwnd) -> Bool;
    fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> Bool;
    fn UpdateWindow(hwnd: Hwnd) -> Bool;
    fn SetForegroundWindow(hwnd: Hwnd) -> Bool;
    fn SetWindowPos(
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> Bool;
    fn GetClientRect(hwnd: Hwnd, lp_rect: *mut Rect) -> Bool;
    fn AdjustWindowRectExForDpi(
        lp_rect: *mut Rect,
        dw_style: Dword,
        b_menu: Bool,
        dw_ex_style: Dword,
        dpi: u32,
    ) -> Bool;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: Bool) -> Bool;
    fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> Bool;
    fn GetDC(hwnd: Hwnd) -> Hdc;
    fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, w_msg_min: u32, w_msg_max: u32) -> Bool;
    fn TranslateMessage(lp_msg: *const Msg) -> Bool;
    fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
    fn PostQuitMessage(n_exit_code: i32);
    fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn GetCursorPos(lp_point: *mut Point) -> Bool;
    fn CreatePopupMenu() -> Hmenu;
    fn DestroyMenu(h_menu: Hmenu) -> Bool;
    fn AppendMenuW(
        h_menu: Hmenu,
        u_flags: u32,
        u_id_new_item: usize,
        lp_new_item: *const u16,
    ) -> Bool;
    fn TrackPopupMenu(
        h_menu: Hmenu,
        u_flags: u32,
        x: i32,
        y: i32,
        n_reserved: i32,
        hwnd: Hwnd,
        prc_rect: *const Rect,
    ) -> Bool;
    fn CreateIconIndirect(piconinfo: *const IconInfo) -> Hicon;
    fn DestroyIcon(h_icon: Hicon) -> Bool;
    fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut c_void,
        f_win_ini: u32,
    ) -> Bool;
    fn DrawTextW(
        hdc: Hdc,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
    fn SetTimer(
        hwnd: Hwnd,
        n_id_event: usize,
        u_elapse: u32,
        lp_timer_func: *const c_void,
    ) -> usize;
    fn KillTimer(hwnd: Hwnd, u_id_event: usize) -> Bool;
    fn SetCapture(hwnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> Bool;
    fn IsWindowVisible(hwnd: Hwnd) -> Bool;
    fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Hbrush) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> Bool;
    fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
    fn DeleteObject(ho: Hgdiobj) -> Bool;
    fn CreateDIBSection(
        hdc: Hdc,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: Handle,
        offset: Dword,
    ) -> Hbitmap;
    fn CreateBitmap(
        n_width: i32,
        n_height: i32,
        n_planes: u32,
        n_bit_count: u32,
        lp_bits: *const c_void,
    ) -> Hbitmap;
    fn BitBlt(
        hdc: Hdc,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: Hdc,
        x1: i32,
        y1: i32,
        rop: Dword,
    ) -> Bool;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: Dword) -> Dword;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: Dword,
        b_underline: Dword,
        b_strike_out: Dword,
        i_char_set: Dword,
        i_out_precision: Dword,
        i_clip_precision: Dword,
        i_quality: Dword,
        i_pitch_and_family: Dword,
        psz_face_name: *const u16,
    ) -> Hfont;
    fn CreateSolidBrush(color: Dword) -> Hbrush;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    fn GetCurrentProcess() -> Handle;
    fn K32GetProcessMemoryInfo(
        process: Handle,
        ppsmem_counters: *mut ProcessMemoryCounters,
        cb: Dword,
    ) -> Bool;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: Dword, lp_data: *const NotifyIconDataW) -> Bool;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> Bool;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: Hwnd,
        dw_attribute: Dword,
        pv_attribute: *const c_void,
        cb_attribute: Dword,
    ) -> Hresult;
}

struct HwndGuard(Hwnd);

impl HwndGuard {
    fn get(&self) -> Hwnd {
        self.0
    }
}

impl Drop for HwndGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                SetWindowLongPtrW(self.0, GWLP_USERDATA, 0);
                DestroyWindow(self.0);
            }
            self.0 = 0;
        }
    }
}

struct HdcReleaseGuard {
    hwnd: Hwnd,
    hdc: Hdc,
}

impl Drop for HdcReleaseGuard {
    fn drop(&mut self) {
        if self.hdc != 0 {
            unsafe {
                ReleaseDC(self.hwnd, self.hdc);
            }
            self.hdc = 0;
        }
    }
}

struct MemDcGuard(Hdc);

impl Drop for MemDcGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                DeleteDC(self.0);
            }
            self.0 = 0;
        }
    }
}

struct GdiObjGuard(Hgdiobj);

impl Drop for GdiObjGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                DeleteObject(self.0);
            }
            self.0 = 0;
        }
    }
}

struct IconGuard(Hicon);

impl Drop for IconGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                DestroyIcon(self.0);
            }
            self.0 = 0;
        }
    }
}

struct MenuGuard(Hmenu);

impl Drop for MenuGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                DestroyMenu(self.0);
            }
            self.0 = 0;
        }
    }
}

struct TrayIconGuard {
    hwnd: Hwnd,
    active: bool,
}

impl TrayIconGuard {
    fn install(hwnd: Hwnd, icon: Hicon, tooltip: &str) -> Self {
        let mut nid: NotifyIconDataW = unsafe { zeroed() };
        nid.cb_size = size_of::<NotifyIconDataW>() as Dword;
        nid.h_wnd = hwnd;
        nid.u_id = TRAY_ICON_ID;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_TRAY_CALLBACK;
        nid.h_icon = icon;
        write_utf16_fixed(&mut nid.sz_tip, tooltip);
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
        Self {
            hwnd,
            active: ok != 0,
        }
    }
}

impl Drop for TrayIconGuard {
    fn drop(&mut self) {
        if self.active && self.hwnd != 0 {
            let mut nid: NotifyIconDataW = unsafe { zeroed() };
            nid.cb_size = size_of::<NotifyIconDataW>() as Dword;
            nid.h_wnd = self.hwnd;
            nid.u_id = TRAY_ICON_ID;
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.active = false;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FontKey {
    height_px: i32,
    weight: u16,
    monospace: bool,
}

struct FontCache {
    entries: Vec<(FontKey, GdiObjGuard)>,
}

impl FontCache {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn get_or_create(&mut self, height_px: i32, weight: u16, monospace: bool) -> Hfont {
        let key = FontKey {
            height_px,
            weight,
            monospace,
        };
        if let Some((_, guard)) = self.entries.iter().find(|(k, _)| *k == key) {
            return guard.0;
        }
        let face_name = if monospace { "Consolas" } else { "Segoe UI" };
        let wide = to_wide_null(face_name);
        let hfont = unsafe {
            CreateFontW(
                -height_px.max(8),
                0,
                0,
                0,
                i32::from(weight),
                0,
                0,
                0,
                DEFAULT_CHARSET as Dword,
                OUT_DEFAULT_PRECIS as Dword,
                CLIP_DEFAULT_PRECIS as Dword,
                CLEARTYPE_QUALITY as Dword,
                DEFAULT_PITCH as Dword,
                wide.as_ptr(),
            )
        };
        if hfont != 0 {
            self.entries.push((key, GdiObjGuard(hfont)));
        }
        hfont
    }
}

struct ShellState<'a> {
    callbacks: &'a mut dyn ShellCallbacks,
    config: ShellConfig,
    main_hwnd: Hwnd,
    popover_hwnd: Hwnd,
    font_cache: FontCache,
    bg_brush: GdiObjGuard,
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn write_utf16_fixed(dst: &mut [u16], s: &str) {
    let max_chars = dst.len().saturating_sub(1);
    let mut idx = 0usize;
    for unit in s.encode_utf16() {
        if idx >= max_chars {
            break;
        }
        dst[idx] = unit;
        idx += 1;
    }
    if idx < dst.len() {
        dst[idx] = 0;
    }
}

fn colorref(c: ShellColor) -> Dword {
    u32::from(c.r) | (u32::from(c.g) << 8) | (u32::from(c.b) << 16)
}

fn window_dpi_scale(hwnd: Hwnd) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / DEFAULT_DPI as f32
    }
}

fn current_metrics(hwnd: Hwnd) -> HostMetrics {
    HostMetrics {
        memory_mb: query_working_set_mb(),
        reduced_motion: is_reduced_motion_enabled(),
        dpi_scale: window_dpi_scale(hwnd),
    }
}

fn apply_dark_titlebar(hwnd: Hwnd) {
    let dark: Bool = 1;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMUTABLE_DARK_MODE,
            (&dark as *const Bool).cast::<c_void>(),
            size_of::<Bool>() as Dword,
        );
    }
}

/// Builds an in-memory 32×32 ARGB cyan `L` tray/window icon wrapped in [`IconGuard`].
fn create_app_icon() -> Option<IconGuard> {
    const SIZE: i32 = 32;
    let screen_dc = unsafe { GetDC(0) };
    let _screen_guard = HdcReleaseGuard {
        hwnd: 0,
        hdc: screen_dc,
    };

    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: size_of::<BitmapInfoHeader>() as Dword,
            bi_width: SIZE,
            bi_height: -SIZE,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            ..BitmapInfoHeader::default()
        },
        bmi_colors: [0],
    };

    let mut bits_ptr: *mut c_void = null_mut();
    let color_bmp =
        unsafe { CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0, 0) };
    if color_bmp == 0 || bits_ptr.is_null() {
        return None;
    }
    let _color_guard = GdiObjGuard(color_bmp);

    let pixel_count = (SIZE * SIZE) as usize;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), pixel_count * 4) };
    for y in 0..SIZE {
        for x in 0..SIZE {
            let idx = ((y * SIZE + x) * 4) as usize;
            let dx = (x as f32 - 15.5).abs() - 10.0;
            let dy = (y as f32 - 15.5).abs() - 10.0;
            let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0);
            if dist > 4.5 {
                pixels[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let in_l = (9..=13).contains(&x) && (7..=24).contains(&y)
                || (9..=23).contains(&x) && (20..=24).contains(&y);
            if in_l {
                // Dark ink (#07131A) in BGRA
                pixels[idx] = 0x1A;
                pixels[idx + 1] = 0x13;
                pixels[idx + 2] = 0x07;
                pixels[idx + 3] = 255;
            } else {
                // Cyan gradient (#38BDF8 -> #0EA5E9) in BGRA
                let t = y as f32 / (SIZE - 1) as f32;
                let r = (56.0 * (1.0 - t) + 14.0 * t) as u8;
                let g = (189.0 * (1.0 - t) + 165.0 * t) as u8;
                let b = (248.0 * (1.0 - t) + 233.0 * t) as u8;
                pixels[idx] = b;
                pixels[idx + 1] = g;
                pixels[idx + 2] = r;
                pixels[idx + 3] = 255;
            }
        }
    }

    let mask_bytes = [0u8; 32 * 4];
    let mask_bmp = unsafe { CreateBitmap(SIZE, SIZE, 1, 1, mask_bytes.as_ptr().cast::<c_void>()) };
    if mask_bmp == 0 {
        return None;
    }
    let _mask_guard = GdiObjGuard(mask_bmp);

    let info = IconInfo {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask: mask_bmp,
        hbm_color: color_bmp,
    };
    let hicon = unsafe { CreateIconIndirect(&info) };
    if hicon == 0 {
        None
    } else {
        Some(IconGuard(hicon))
    }
}

fn paint_frame(hwnd: Hwnd, state: &mut ShellState<'_>, kind: WindowKind) {
    let mut ps: PaintStruct = unsafe { zeroed() };
    let paint_dc = unsafe { BeginPaint(hwnd, &mut ps) };
    if paint_dc == 0 {
        return;
    }

    let mut rect = Rect::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    let width = (rect.right - rect.left).max(1) as u32;
    let height = (rect.bottom - rect.top).max(1) as u32;
    let metrics = current_metrics(hwnd);

    let frame: RenderedFrame = match kind {
        WindowKind::Main => state.callbacks.render_main(width, height, metrics),
        WindowKind::TrayPopover => state.callbacks.render_popover(width, height, metrics),
    };

    blit_frame_with_cleartype(paint_dc, &frame, &mut state.font_cache, state.bg_brush.0);
    unsafe {
        EndPaint(hwnd, &ps);
    }
}

fn blit_frame_with_cleartype(
    paint_dc: Hdc,
    frame: &RenderedFrame,
    font_cache: &mut FontCache,
    fallback_brush: Hbrush,
) {
    let w = frame.framebuffer.width as i32;
    let h = frame.framebuffer.height as i32;
    if w <= 0 || h <= 0 {
        return;
    }

    let mem_dc = unsafe { CreateCompatibleDC(paint_dc) };
    if mem_dc == 0 {
        let rc = Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        unsafe {
            FillRect(paint_dc, &rc, fallback_brush);
        }
        return;
    }
    let _mem_guard = MemDcGuard(mem_dc);

    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: size_of::<BitmapInfoHeader>() as Dword,
            bi_width: w,
            // Negative biHeight creates a top-down DIB matching our framebuffer row order.
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            ..BitmapInfoHeader::default()
        },
        bmi_colors: [0],
    };

    let mut bits_ptr: *mut c_void = null_mut();
    let dib = unsafe { CreateDIBSection(paint_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0, 0) };
    if dib == 0 || bits_ptr.is_null() {
        return;
    }
    let _dib_guard = GdiObjGuard(dib);
    let old_bmp = unsafe { SelectObject(mem_dc, dib) };

    let byte_len = (w as usize) * (h as usize) * 4;
    let dst = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), byte_len) };
    frame.framebuffer.copy_to_bgra(dst);

    unsafe {
        SetBkMode(mem_dc, TRANSPARENT);
    }

    for cmd in &frame.texts {
        draw_text_cmd(mem_dc, cmd, font_cache);
    }

    unsafe {
        BitBlt(paint_dc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
    }
}

fn draw_text_cmd(hdc: Hdc, cmd: &TextDrawCmd, font_cache: &mut FontCache) {
    if cmd.text.is_empty() {
        return;
    }
    let height_px = cmd.size_px.round().max(8.0) as i32;
    let hfont = font_cache.get_or_create(height_px, cmd.weight, cmd.monospace);
    let old_font = if hfont != 0 {
        unsafe { SelectObject(hdc, hfont) }
    } else {
        0
    };
    unsafe {
        SetTextColor(hdc, colorref(cmd.color));
    }
    let mut rc = Rect {
        left: cmd.rect.x.round() as i32,
        top: cmd.rect.y.round() as i32,
        right: cmd.rect.right().round() as i32,
        bottom: cmd.rect.bottom().round() as i32,
    };
    let align_flag = match cmd.align {
        TextAlign::Left => DT_LEFT,
        TextAlign::Center => DT_CENTER,
        TextAlign::Right => DT_RIGHT,
    };
    let flags = if cmd.wrap {
        align_flag | DT_WORDBREAK | DT_NOPREFIX
    } else {
        align_flag | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
    };
    let wide = to_wide_null(&cmd.text);
    unsafe {
        DrawTextW(hdc, wide.as_ptr(), -1, &mut rc, flags);
        if old_font != 0 {
            SelectObject(hdc, old_font);
        }
    }
}

fn position_and_show_popover(state: &ShellState<'_>) {
    let hwnd = state.popover_hwnd;
    if hwnd == 0 {
        return;
    }
    let scale = window_dpi_scale(state.main_hwnd).max(1.0);
    let width = (state.config.popover_width as f32 * scale).round() as i32;
    let height = (state.callbacks.desired_popover_height() as f32 * scale).round() as i32;
    let margin = (10.0 * scale).round() as i32;

    let mut work_area = Rect::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            (&mut work_area as *mut Rect).cast::<c_void>(),
            0,
        )
    };
    let (x, y) = if ok != 0 {
        (
            work_area.right - width - margin,
            work_area.bottom - height - margin,
        )
    } else {
        (100, 100)
    };
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, SWP_SHOWWINDOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

fn show_tray_context_menu(hwnd: Hwnd) {
    let menu = unsafe { CreatePopupMenu() };
    if menu == 0 {
        return;
    }
    let _menu_guard = MenuGuard(menu);
    let open_lbl = to_wide_null("Open LibreGHub");
    let import_lbl = to_wide_null("Import G HUB...");
    let quit_lbl = to_wide_null("Quit");
    unsafe {
        AppendMenuW(menu, MF_STRING, MENU_ID_OPEN, open_lbl.as_ptr());
        AppendMenuW(menu, MF_STRING, MENU_ID_IMPORT, import_lbl.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, MENU_ID_QUIT, quit_lbl.as_ptr());
    }
    let mut pt = Point::default();
    unsafe {
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
    }
}

fn execute_action(state: &mut ShellState<'_>, action: ShellAction) {
    match action {
        ShellAction::None => {}
        ShellAction::Redraw => unsafe {
            if state.main_hwnd != 0 {
                InvalidateRect(state.main_hwnd, null(), 0);
            }
            if state.popover_hwnd != 0 && IsWindowVisible(state.popover_hwnd) != 0 {
                InvalidateRect(state.popover_hwnd, null(), 0);
            }
        },
        ShellAction::ShowMain => unsafe {
            if state.popover_hwnd != 0 {
                ShowWindow(state.popover_hwnd, SW_HIDE);
            }
            if state.main_hwnd != 0 {
                ShowWindow(state.main_hwnd, SW_RESTORE);
                ShowWindow(state.main_hwnd, SW_SHOW);
                SetForegroundWindow(state.main_hwnd);
                InvalidateRect(state.main_hwnd, null(), 0);
            }
        },
        ShellAction::HideMain => unsafe {
            if state.main_hwnd != 0 {
                ShowWindow(state.main_hwnd, SW_HIDE);
            }
        },
        ShellAction::TogglePopover => unsafe {
            if state.popover_hwnd != 0 {
                if IsWindowVisible(state.popover_hwnd) != 0 {
                    ShowWindow(state.popover_hwnd, SW_HIDE);
                } else {
                    position_and_show_popover(state);
                }
            }
        },
        ShellAction::HidePopover => unsafe {
            if state.popover_hwnd != 0 {
                ShowWindow(state.popover_hwnd, SW_HIDE);
            }
        },
        ShellAction::OpenFilePicker => {
            // Defer modal GetOpenFileNameW until after DispatchMessageW unwinds
            // so no `&mut ShellState` reference is live across nested OS message loops.
            PENDING_FILE_PICKER.store(true, Ordering::Release);
        }
        ShellAction::Quit => unsafe {
            PostQuitMessage(0);
        },
    }
}

fn low_word_i16(lp: Lparam) -> f32 {
    ((lp as usize) & 0xFFFF) as i16 as f32
}

fn high_word_i16(lp: Lparam) -> f32 {
    (((lp as usize) >> 16) & 0xFFFF) as i16 as f32
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    if IN_MODAL_LOOP.load(Ordering::Acquire) {
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    if msg == WM_TRAY_CALLBACK && ((l_param as u32) & 0xFFFF) == WM_RBUTTONUP {
        // TrackPopupMenu runs a nested message loop; call before borrowing ShellState.
        IN_MODAL_LOOP.store(true, Ordering::Release);
        show_tray_context_menu(hwnd);
        IN_MODAL_LOOP.store(false, Ordering::Release);
        return 0;
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut ShellState<'_>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    let state = unsafe { &mut *ptr };

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_frame(hwnd, state, WindowKind::Main);
            0
        }
        WM_GETMINMAXINFO => {
            let mmi = unsafe { &mut *(l_param as *mut MinMaxInfo) };
            let scale = window_dpi_scale(hwnd).max(1.0);
            let mut rc = Rect {
                left: 0,
                top: 0,
                right: (state.config.min_width as f32 * scale).round() as i32,
                bottom: (state.config.min_height as f32 * scale).round() as i32,
            };
            unsafe {
                AdjustWindowRectExForDpi(
                    &mut rc,
                    WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                    0,
                    0,
                    (scale * DEFAULT_DPI as f32).round() as u32,
                );
            }
            mmi.pt_min_track_size.x = rc.right - rc.left;
            mmi.pt_min_track_size.y = rc.bottom - rc.top;
            0
        }
        WM_SIZE => {
            let width = ((l_param as usize) & 0xFFFF) as u32;
            let height = (((l_param as usize) >> 16) & 0xFFFF) as u32;
            let action = state
                .callbacks
                .handle_event(ShellEvent::Resize { width, height });
            execute_action(state, action);
            0
        }
        WM_DPICHANGED => {
            let suggested = unsafe { &*(l_param as *const Rect) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    0,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER,
                );
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            unsafe {
                SetCapture(hwnd);
            }
            let action = state.callbacks.handle_event(ShellEvent::PointerDown {
                window: WindowKind::Main,
                x: low_word_i16(l_param),
                y: high_word_i16(l_param),
            });
            execute_action(state, action);
            0
        }
        WM_MOUSEMOVE => {
            let action = state.callbacks.handle_event(ShellEvent::PointerMove {
                window: WindowKind::Main,
                x: low_word_i16(l_param),
                y: high_word_i16(l_param),
            });
            execute_action(state, action);
            0
        }
        WM_LBUTTONUP => {
            unsafe {
                ReleaseCapture();
            }
            let action = state.callbacks.handle_event(ShellEvent::PointerUp {
                window: WindowKind::Main,
                x: low_word_i16(l_param),
                y: high_word_i16(l_param),
            });
            execute_action(state, action);
            0
        }
        WM_MOUSEWHEEL => {
            let wheel_raw = ((w_param >> 16) & 0xFFFF) as i16 as f32;
            let action = state.callbacks.handle_event(ShellEvent::Wheel {
                window: WindowKind::Main,
                delta_y: wheel_raw / 120.0 * 48.0,
            });
            execute_action(state, action);
            0
        }
        WM_KEYDOWN => {
            let action = state
                .callbacks
                .handle_event(ShellEvent::KeyDown { vk: w_param as u32 });
            execute_action(state, action);
            0
        }
        WM_TIMER => {
            if w_param == TIMER_ANIMATION_ID && !is_reduced_motion_enabled() {
                let action = state.callbacks.handle_event(ShellEvent::TimerTick);
                execute_action(state, action);
            }
            0
        }
        WM_TRAY_CALLBACK => {
            let event_msg = (l_param as u32) & 0xFFFF;
            if event_msg == WM_LBUTTONUP {
                let action = state.callbacks.handle_event(ShellEvent::TrayLeftClick);
                execute_action(state, action);
            }
            0
        }
        WM_COMMAND => {
            let id = w_param & 0xFFFF;
            let ev = match id {
                MENU_ID_OPEN => Some(ShellEvent::TrayMenuOpen),
                MENU_ID_IMPORT => Some(ShellEvent::TrayMenuImport),
                MENU_ID_QUIT => Some(ShellEvent::TrayMenuQuit),
                _ => None,
            };
            if let Some(event) = ev {
                let action = state.callbacks.handle_event(event);
                execute_action(state, action);
            }
            0
        }
        WM_CLOSE => {
            let action = state.callbacks.handle_event(ShellEvent::WindowClose);
            execute_action(state, action);
            0
        }
        WM_DESTROY => {
            unsafe {
                KillTimer(hwnd, TIMER_ANIMATION_ID);
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

unsafe extern "system" fn popover_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    if IN_MODAL_LOOP.load(Ordering::Acquire) {
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut ShellState<'_>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    let state = unsafe { &mut *ptr };

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_frame(hwnd, state, WindowKind::TrayPopover);
            0
        }
        WM_LBUTTONDOWN => {
            let action = state.callbacks.handle_event(ShellEvent::PointerDown {
                window: WindowKind::TrayPopover,
                x: low_word_i16(l_param),
                y: high_word_i16(l_param),
            });
            execute_action(state, action);
            0
        }
        WM_LBUTTONUP => {
            let action = state.callbacks.handle_event(ShellEvent::PointerUp {
                window: WindowKind::TrayPopover,
                x: low_word_i16(l_param),
                y: high_word_i16(l_param),
            });
            execute_action(state, action);
            0
        }
        WM_ACTIVATE => {
            if (w_param & 0xFFFF) == WA_INACTIVE {
                let action = state.callbacks.handle_event(ShellEvent::FocusLostPopover);
                execute_action(state, action);
            }
            0
        }
        WM_KEYDOWN => {
            let action = state
                .callbacks
                .handle_event(ShellEvent::KeyDown { vk: w_param as u32 });
            execute_action(state, action);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

/// Runs the native Win32 desktop window, System Tray icon, and taskbar popover event loop.
pub(crate) fn run_win32_shell(
    config: ShellConfig,
    callbacks: &mut dyn ShellCallbacks,
) -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let h_instance = unsafe { GetModuleHandleW(null()) };
    let cursor = unsafe { LoadCursorW(0, IDC_ARROW as *const u16) };
    let app_icon = create_app_icon();
    let bg_brush = unsafe { CreateSolidBrush(colorref(ShellColor::rgb(18, 21, 28))) };
    if bg_brush == 0 {
        return Err("CreateSolidBrush failed".to_string());
    }
    let bg_brush_guard = GdiObjGuard(bg_brush);

    let main_class = to_wide_null(MAIN_CLASS_NAME);
    let main_wc = WndClassExW {
        cb_size: size_of::<WndClassExW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfn_wnd_proc: Some(main_wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: app_icon.as_ref().map_or(0, |g| g.0),
        h_cursor: cursor,
        hbr_background: bg_brush_guard.0,
        lpsz_menu_name: null(),
        lpsz_class_name: main_class.as_ptr(),
        h_icon_sm: app_icon.as_ref().map_or(0, |g| g.0),
    };
    if unsafe { RegisterClassExW(&main_wc) } == 0 {
        return Err("RegisterClassExW (main window) failed".to_string());
    }

    let pop_class = to_wide_null(POPOVER_CLASS_NAME);
    let pop_wc = WndClassExW {
        cb_size: size_of::<WndClassExW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfn_wnd_proc: Some(popover_wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: 0,
        h_cursor: cursor,
        hbr_background: bg_brush_guard.0,
        lpsz_menu_name: null(),
        lpsz_class_name: pop_class.as_ptr(),
        h_icon_sm: 0,
    };
    if unsafe { RegisterClassExW(&pop_wc) } == 0 {
        return Err("RegisterClassExW (tray popover) failed".to_string());
    }

    let title_wide = to_wide_null(&config.app_title);
    let main_hwnd = unsafe {
        CreateWindowExW(
            0,
            main_class.as_ptr(),
            title_wide.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            config.default_width as i32,
            config.default_height as i32,
            0,
            0,
            h_instance,
            null_mut(),
        )
    };
    if main_hwnd == 0 {
        return Err("CreateWindowExW (main window) failed".to_string());
    }
    let main_guard = HwndGuard(main_hwnd);
    apply_dark_titlebar(main_guard.get());

    // Adjust outer frame so client area matches requested DIP size cleanly.
    let dpi_scale = window_dpi_scale(main_guard.get()).max(1.0);
    let mut client_rect = Rect {
        left: 0,
        top: 0,
        right: (config.default_width as f32 * dpi_scale).round() as i32,
        bottom: (config.default_height as f32 * dpi_scale).round() as i32,
    };
    unsafe {
        AdjustWindowRectExForDpi(
            &mut client_rect,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            0,
            0,
            (dpi_scale * DEFAULT_DPI as f32).round() as u32,
        );
        SetWindowPos(
            main_guard.get(),
            0,
            0,
            0,
            client_rect.right - client_rect.left,
            client_rect.bottom - client_rect.top,
            SWP_NOZORDER | SWP_NOMOVE,
        );
    }

    let pop_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            pop_class.as_ptr(),
            title_wide.as_ptr(),
            WS_POPUP,
            0,
            0,
            config.popover_width as i32,
            config.popover_height as i32,
            main_guard.get(),
            0,
            h_instance,
            null_mut(),
        )
    };
    if pop_hwnd == 0 {
        return Err("CreateWindowExW (tray popover) failed".to_string());
    }
    let pop_guard = HwndGuard(pop_hwnd);
    apply_dark_titlebar(pop_guard.get());

    let mut state = ShellState {
        callbacks,
        config,
        main_hwnd: main_guard.get(),
        popover_hwnd: pop_guard.get(),
        font_cache: FontCache::new(),
        bg_brush: bg_brush_guard,
    };

    unsafe {
        SetWindowLongPtrW(
            main_guard.get(),
            GWLP_USERDATA,
            (&mut state as *mut ShellState<'_>) as isize,
        );
        SetWindowLongPtrW(
            pop_guard.get(),
            GWLP_USERDATA,
            (&mut state as *mut ShellState<'_>) as isize,
        );
    }

    let _tray_guard = TrayIconGuard::install(
        main_guard.get(),
        app_icon.as_ref().map_or(0, |g| g.0),
        &state.config.app_title,
    );

    unsafe {
        SetTimer(
            main_guard.get(),
            TIMER_ANIMATION_ID,
            TIMER_ANIMATION_MS,
            null(),
        );
        ShowWindow(main_guard.get(), SW_SHOW);
        UpdateWindow(main_guard.get());
    }

    let mut msg: Msg = unsafe { zeroed() };
    loop {
        let ret = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if ret <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if PENDING_FILE_PICKER.swap(false, Ordering::AcqRel) {
            IN_MODAL_LOOP.store(true, Ordering::Release);
            let chosen = open_settings_db_dialog("Choose Logitech G HUB settings.db");
            IN_MODAL_LOOP.store(false, Ordering::Release);
            let next = state.callbacks.file_selected(chosen);
            execute_action(&mut state, next);
        }
    }

    // Remove tray icon before destroying its owning HWND, and destroy windows before `state` drops.
    drop(_tray_guard);
    drop(pop_guard);
    drop(main_guard);
    drop(state);
    Ok(())
}

/// Opens a native Windows file dialog (`GetOpenFileNameW`) for G HUB `settings.db` or JSON.
pub(crate) fn open_settings_db_dialog(title: &str) -> Option<String> {
    let mut file_buf = vec![0u16; 1024];
    // Double-null-terminated UTF-16 filter pairs.
    let filter_str = "G HUB database & JSON (*.db;*.json)\0*.db;*.json\0All files (*.*)\0*.*\0\0";
    let filter_wide: Vec<u16> = filter_str.encode_utf16().collect();
    let title_wide = to_wide_null(title);

    let mut ofn: OpenFileNameW = unsafe { zeroed() };
    ofn.l_struct_size = size_of::<OpenFileNameW>() as Dword;
    ofn.lpstr_filter = filter_wide.as_ptr();
    ofn.lpstr_file = file_buf.as_mut_ptr();
    ofn.n_max_file = file_buf.len() as Dword;
    ofn.lpstr_title = title_wide.as_ptr();
    ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let nul_pos = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    String::from_utf16(&file_buf[..nul_pos]).ok()
}

/// Queries the current process working set in MiB via `K32GetProcessMemoryInfo`.
pub(crate) fn query_working_set_mb() -> Option<f32> {
    let mut counters: ProcessMemoryCounters = unsafe { zeroed() };
    counters.cb = size_of::<ProcessMemoryCounters>() as Dword;
    let process = unsafe { GetCurrentProcess() };
    let ok = unsafe { K32GetProcessMemoryInfo(process, &mut counters, counters.cb) };
    if ok == 0 {
        return None;
    }
    Some(counters.working_set_size as f32 / (1024.0 * 1024.0))
}

/// Queries `SPI_GETCLIENTAREAANIMATION` to honor Windows reduced-motion accessibility settings.
pub(crate) fn is_reduced_motion_enabled() -> bool {
    let mut enabled: Bool = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut Bool).cast::<c_void>(),
            0,
        )
    };
    ok != 0 && enabled == 0
}
