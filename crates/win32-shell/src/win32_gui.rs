#![allow(unsafe_code)]
//! Zero-dependency native Win32 desktop shell for LibreGHub.
//!
//! This is the only file in `crates/win32-shell` permitted to contain `unsafe`.
//! Every Win32/GDI handle is owned by a dedicated RAII guard so resources cannot leak.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::marker::PhantomData;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};

use crate::tray_badge::{
    format_startup_command, format_tray_tooltip, normalize_process_basename, render_tray_icon_rgba,
};
use crate::types::{
    FrameBuffer, HostMetrics, RenderedFrame, ShellAction, ShellCallbacks, ShellColor, ShellConfig,
    ShellEvent, TextAlign, TextDrawCmd, TrayBadgeState, WindowKind,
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
type Hkey = isize;
type Hwineventhook = isize;
type Hdevnotify = isize;
type Dword = u32;
type WinEventProc = unsafe extern "system" fn(Hwineventhook, Dword, Hwnd, i32, i32, Dword, Dword);

thread_local! {
    static FOREGROUND_NOTIFY_HWND: Cell<Hwnd> = const { Cell::new(0) };
}

static ACTIVE_TRAY_HWND: AtomicIsize = AtomicIsize::new(0);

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
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_SHOWWINDOW: u32 = 0x0040;
const HWND_TOPMOST: Hwnd = -1;

const GWLP_USERDATA: i32 = -21;
const CW_USEDEFAULT: i32 = -2147483648;
const IDC_ARROW: usize = 32512;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const SIZE_MINIMIZED: Wparam = 1;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_DEVICECHANGE: u32 = 0x0219;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_APP: u32 = 0x8000;
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_APP_FOREGROUND_CHANGED: u32 = WM_APP + 2;

const WA_INACTIVE: usize = 0;

const TRAY_ICON_ID: u32 = 1;
const NIM_ADD: Dword = 0x0000_0000;
const NIM_MODIFY: Dword = 0x0000_0001;
const NIM_DELETE: Dword = 0x0000_0002;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;
const NIF_INFO: u32 = 0x0000_0010;
const NIIF_WARNING: Dword = 0x0000_0002;

const MF_STRING: u32 = 0x0000_0000;
const MF_CHECKED: u32 = 0x0000_0008;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;

const MENU_ID_OPEN: usize = 1001;
const MENU_ID_IMPORT: usize = 1002;
const MENU_ID_QUIT: usize = 1003;
const MENU_ID_TOGGLE_STARTUP: usize = 1004;
const TIMER_ANIMATION_ID: usize = 1;
const TIMER_ANIMATION_MS: u32 = 50;
const TIMER_USB_DEBOUNCE_ID: usize = 2;
const TIMER_USB_DEBOUNCE_MS: u32 = 400;
const TIMER_BATTERY_REFRESH_ID: usize = 3;
const TIMER_BATTERY_REFRESH_MS: u32 = 60_000;

const EVENT_SYSTEM_FOREGROUND: Dword = 0x0003;
const WINEVENT_OUTOFCONTEXT: Dword = 0x0000;
const WINEVENT_SKIPOWNPROCESS: Dword = 0x0002;
const PROCESS_QUERY_LIMITED_INFORMATION: Dword = 0x1000;

const DBT_DEVTYP_DEVICEINTERFACE: Dword = 5;
const DBT_DEVICEARRIVAL: Wparam = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: Wparam = 0x8004;
const DBT_DEVNODES_CHANGED: Wparam = 0x0007;
const DEVICE_NOTIFY_WINDOW_HANDLE: Dword = 0;

const GUID_DEVINTERFACE_HID: Guid = Guid {
    data1: 0x4D1E_55B2,
    data2: 0xF16F,
    data3: 0x11CF,
    data4: [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
};

const HKEY_CURRENT_USER: Hkey = 0x8000_0001u32 as i32 as isize;
const REG_OPTION_NON_VOLATILE: Dword = 0;
const KEY_QUERY_VALUE: Dword = 0x0001;
const KEY_SET_VALUE: Dword = 0x0002;
const REG_SZ: Dword = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_INSUFFICIENT_BUFFER: Dword = 122;
const ERROR_NO_MORE_ITEMS: Dword = 259;
const INVALID_HANDLE_VALUE: Handle = -1;
const DIGCF_PRESENT: Dword = 0x0000_0002;
const DIGCF_DEVICEINTERFACE: Dword = 0x0000_0010;
const STARTUP_RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_VALUE_NAME: &str = "LibreGHub";

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;

const ANTIALIASED_QUALITY: u8 = 4;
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
struct SpDeviceInterfaceData {
    cb_size: Dword,
    interface_class_guid: Guid,
    flags: Dword,
    reserved: usize,
}

#[repr(C)]
struct DevBroadcastDeviceInterfaceW {
    dbcc_size: Dword,
    dbcc_devicetype: Dword,
    dbcc_reserved: Dword,
    dbcc_classguid: Guid,
    dbcc_name: [u16; 1],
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
    assert!(size_of::<DevBroadcastDeviceInterfaceW>() == 32);
    assert!(size_of::<SpDeviceInterfaceData>() == 32);
    assert!(HKEY_CURRENT_USER == -2_147_483_647isize);
};

#[link(name = "user32")]
extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> Bool;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> Atom;
    fn UnregisterClassW(lp_class_name: *const u16, h_instance: Hinstance) -> Bool;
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
    fn ScreenToClient(hwnd: Hwnd, lp_point: *mut Point) -> Bool;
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
    fn GetKeyState(n_virt_key: i32) -> i16;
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
    fn IsIconic(hwnd: Hwnd) -> Bool;
    fn PostMessageW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Bool;
    fn SetWinEventHook(
        event_min: Dword,
        event_max: Dword,
        hmod_win_event_proc: Hinstance,
        pfn_win_event_proc: WinEventProc,
        id_process: Dword,
        id_thread: Dword,
        dw_flags: Dword,
    ) -> Hwineventhook;
    fn UnhookWinEvent(h_win_event_hook: Hwineventhook) -> Bool;
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut Dword) -> Dword;
    fn RegisterDeviceNotificationW(
        h_recipient: Hwnd,
        notification_filter: *const c_void,
        flags: Dword,
    ) -> Hdevnotify;
    fn UnregisterDeviceNotification(handle: Hdevnotify) -> Bool;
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
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    fn GetModuleFileNameW(h_module: Hinstance, lp_filename: *mut u16, n_size: Dword) -> Dword;
    fn GetCurrentProcess() -> Handle;
    fn GetCurrentProcessId() -> Dword;
    fn OpenProcess(
        dw_desired_access: Dword,
        b_inherit_handle: Bool,
        dw_process_id: Dword,
    ) -> Handle;
    fn QueryFullProcessImageNameW(
        h_process: Handle,
        dw_flags: Dword,
        lp_exe_name: *mut u16,
        lpdw_size: *mut Dword,
    ) -> Bool;
    fn CloseHandle(h_object: Handle) -> Bool;
    fn GetLastError() -> Dword;
    fn K32GetProcessMemoryInfo(
        process: Handle,
        ppsmem_counters: *mut ProcessMemoryCounters,
        cb: Dword,
    ) -> Bool;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        h_key: Hkey,
        lp_sub_key: *const u16,
        reserved: Dword,
        lp_class: *const u16,
        dw_options: Dword,
        sam_desired: Dword,
        lp_security_attributes: *const c_void,
        phk_result: *mut Hkey,
        lpdw_disposition: *mut Dword,
    ) -> i32;
    fn RegOpenKeyExW(
        h_key: Hkey,
        lp_sub_key: *const u16,
        ul_options: Dword,
        sam_desired: Dword,
        phk_result: *mut Hkey,
    ) -> i32;
    fn RegQueryValueExW(
        h_key: Hkey,
        lp_value_name: *const u16,
        lp_reserved: *mut Dword,
        lp_type: *mut Dword,
        lp_data: *mut u8,
        lpcb_data: *mut Dword,
    ) -> i32;
    fn RegSetValueExW(
        h_key: Hkey,
        lp_value_name: *const u16,
        reserved: Dword,
        dw_type: Dword,
        lp_data: *const u8,
        cb_data: Dword,
    ) -> i32;
    fn RegDeleteValueW(h_key: Hkey, lp_value_name: *const u16) -> i32;
    fn RegCloseKey(h_key: Hkey) -> i32;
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

#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(
        class_guid: *const Guid,
        enumerator: *const u16,
        hwnd_parent: Hwnd,
        flags: Dword,
    ) -> Handle;
    fn SetupDiEnumDeviceInterfaces(
        device_info_set: Handle,
        device_info_data: *const c_void,
        interface_class_guid: *const Guid,
        member_index: Dword,
        device_interface_data: *mut SpDeviceInterfaceData,
    ) -> Bool;
    fn SetupDiGetDeviceInterfaceDetailW(
        device_info_set: Handle,
        device_interface_data: *const SpDeviceInterfaceData,
        device_interface_detail_data: *mut u8,
        device_interface_detail_data_size: Dword,
        required_size: *mut Dword,
        device_info_data: *mut c_void,
    ) -> Bool;
    fn SetupDiDestroyDeviceInfoList(device_info_set: Handle) -> Bool;
}

struct HdcReleaseGuard {
    hwnd: Hwnd,
    hdc: Hdc,
}

impl Drop for HdcReleaseGuard {
    fn drop(&mut self) {
        if self.hdc != 0 {
            // SAFETY: releases the DC obtained via GetDC for `self.hwnd`.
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
            // SAFETY: deletes the memory DC created by CreateCompatibleDC.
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
            // SAFETY: caller ensures the GDI object is no longer selected into any DC.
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
            // SAFETY: destroys the icon created by CreateIconIndirect.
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
            // SAFETY: destroys the popup menu created by CreatePopupMenu.
            unsafe {
                DestroyMenu(self.0);
            }
            self.0 = 0;
        }
    }
}

struct OwnedWinEventHook(Hwineventhook);

impl Drop for OwnedWinEventHook {
    fn drop(&mut self) {
        FOREGROUND_NOTIFY_HWND.with(|cell| cell.set(0));
        if self.0 != 0 {
            // SAFETY: unhooks the out-of-context WinEvent hook installed on this thread.
            unsafe {
                UnhookWinEvent(self.0);
            }
            self.0 = 0;
        }
    }
}

struct OwnedDeviceNotification(Hdevnotify);

impl Drop for OwnedDeviceNotification {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: unregisters the device notification handle before its HWND is destroyed.
            unsafe {
                UnregisterDeviceNotification(self.0);
            }
            self.0 = 0;
        }
    }
}

struct OwnedKernelHandle(Handle);

impl Drop for OwnedKernelHandle {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: closes the kernel handle returned by OpenProcess.
            unsafe {
                CloseHandle(self.0);
            }
            self.0 = 0;
        }
    }
}

struct OwnedRegKey(Hkey);

impl Drop for OwnedRegKey {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: closes the registry key opened by RegOpenKeyExW.
            unsafe {
                RegCloseKey(self.0);
            }
            self.0 = 0;
        }
    }
}

struct OwnedDevInfo(Handle);

impl Drop for OwnedDevInfo {
    fn drop(&mut self) {
        if self.0 != 0 && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: destroys the SetupAPI HDEVINFO handle owned by this guard.
            unsafe {
                let _ = SetupDiDestroyDeviceInfoList(self.0);
            }
            self.0 = 0;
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
        let (face_name, gdi_weight) = if monospace {
            ("Consolas", if weight >= 650 { 700 } else { 400 })
        } else if (550..=649).contains(&weight) {
            ("Segoe UI Semibold", 400)
        } else if weight >= 650 {
            ("Segoe UI", 700)
        } else {
            ("Segoe UI", 400)
        };
        let wide = to_wide_null(face_name);
        // SAFETY: `wide` is a null-terminated UTF-16 face name living for the duration of the call.
        let hfont = unsafe {
            CreateFontW(
                -height_px.max(8),
                0,
                0,
                0,
                gdi_weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as Dword,
                OUT_DEFAULT_PRECIS as Dword,
                CLIP_DEFAULT_PRECIS as Dword,
                ANTIALIASED_QUALITY as Dword,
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

struct SelectObjGuard {
    hdc: Hdc,
    prev: Hgdiobj,
}

impl SelectObjGuard {
    fn select(hdc: Hdc, obj: Hgdiobj) -> Self {
        let prev = if hdc != 0 && obj != 0 {
            // SAFETY: caller ensures `hdc` and `obj` are live GDI handles for the guard's scope.
            unsafe { SelectObject(hdc, obj) }
        } else {
            0
        };
        Self { hdc, prev }
    }
}

impl Drop for SelectObjGuard {
    fn drop(&mut self) {
        if self.hdc != 0 && self.prev != 0 {
            // SAFETY: restores the object displaced by `SelectObjGuard::select` while `hdc` is live.
            unsafe {
                SelectObject(self.hdc, self.prev);
            }
            self.prev = 0;
        }
    }
}

struct ShellRuntime<'a> {
    tray_hwnd: Hwnd,
    tray_active: bool,
    popover_hwnd: Hwnd,
    main_hwnd: Hwnd,
    state: *mut ShellState<'a>,
    h_instance: Hinstance,
    main_class: Vec<u16>,
    pop_class: Vec<u16>,
    main_class_registered: bool,
    pop_class_registered: bool,
    _app_icon: Option<IconGuard>,
    win_event_hook: Option<OwnedWinEventHook>,
    device_notify: Option<OwnedDeviceNotification>,
    _marker: PhantomData<Box<ShellState<'a>>>,
}

impl<'a> ShellRuntime<'a> {
    fn state(&self) -> Option<&ShellState<'a>> {
        if self.state.is_null() {
            None
        } else {
            // SAFETY: `self.state` is a live boxed `ShellState` exclusively owned by `self`.
            Some(unsafe { &*self.state })
        }
    }
}

impl Drop for ShellRuntime<'_> {
    fn drop(&mut self) {
        self.win_event_hook = None;
        self.device_notify = None;
        if self.tray_active && self.tray_hwnd != 0 {
            // SAFETY: NotifyIconDataW is plain-old-data and zero is a valid initial state.
            let mut nid: NotifyIconDataW = unsafe { zeroed() };
            nid.cb_size = size_of::<NotifyIconDataW>() as Dword;
            nid.h_wnd = self.tray_hwnd;
            nid.u_id = TRAY_ICON_ID;
            // SAFETY: removes the tray icon before destroying its owning HWND.
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            let _ = ACTIVE_TRAY_HWND.compare_exchange(
                self.tray_hwnd,
                0,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            self.tray_active = false;
        }
        if self.main_hwnd != 0 {
            // SAFETY: stops all timers before tearing down the main window.
            unsafe {
                KillTimer(self.main_hwnd, TIMER_ANIMATION_ID);
                KillTimer(self.main_hwnd, TIMER_USB_DEBOUNCE_ID);
                KillTimer(self.main_hwnd, TIMER_BATTERY_REFRESH_ID);
            }
        }
        for hwnd in [self.popover_hwnd, self.main_hwnd] {
            if hwnd != 0 {
                // SAFETY: clear GWLP_USERDATA before DestroyWindow so teardown messages see null.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    DestroyWindow(hwnd);
                }
            }
        }
        self.popover_hwnd = 0;
        self.main_hwnd = 0;
        if !self.state.is_null() {
            // SAFETY: both HWNDs have been destroyed with GWLP_USERDATA zeroed, so no alias remains.
            unsafe {
                drop(Box::from_raw(self.state));
            }
            self.state = null_mut();
        }
        if self.pop_class_registered {
            // SAFETY: popover window is destroyed; unregistering its class cannot fail due to live HWND.
            unsafe {
                UnregisterClassW(self.pop_class.as_ptr(), self.h_instance);
            }
            self.pop_class_registered = false;
        }
        if self.main_class_registered {
            // SAFETY: main window is destroyed; unregistering its class is now safe.
            unsafe {
                UnregisterClassW(self.main_class.as_ptr(), self.h_instance);
            }
            self.main_class_registered = false;
        }
    }
}

struct CachedDibSurface {
    mem_dc: MemDcGuard,
    dib: GdiObjGuard,
    bits_ptr: *mut c_void,
    width: i32,
    height: i32,
}

impl CachedDibSurface {
    fn create(paint_dc: Hdc, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        // SAFETY: `paint_dc` is a valid device context from BeginPaint.
        let mem_dc = unsafe { CreateCompatibleDC(paint_dc) };
        if mem_dc == 0 {
            return None;
        }
        let bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: size_of::<BitmapInfoHeader>() as Dword,
                bi_width: width,
                // Negative biHeight creates a top-down DIB matching our framebuffer row order.
                bi_height: -height,
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                ..BitmapInfoHeader::default()
            },
            bmi_colors: [0],
        };
        let mut bits_ptr: *mut c_void = null_mut();
        // SAFETY: `bmi` describes a 32-bit top-down RGB DIB matching `bits_ptr`.
        let dib = unsafe { CreateDIBSection(paint_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0, 0) };
        if dib == 0 || bits_ptr.is_null() {
            // SAFETY: deletes the mem DC created above since DIB creation failed.
            unsafe {
                DeleteDC(mem_dc);
            }
            return None;
        }
        Some(Self {
            mem_dc: MemDcGuard(mem_dc),
            dib: GdiObjGuard(dib),
            bits_ptr,
            width,
            height,
        })
    }
}

struct ShellState<'a> {
    callbacks: RefCell<&'a mut dyn ShellCallbacks>,
    font_cache: RefCell<FontCache>,
    main_dib_cache: RefCell<Option<CachedDibSurface>>,
    pending_file_picker: Cell<bool>,
    config: ShellConfig,
    main_hwnd: Cell<Hwnd>,
    popover_hwnd: Cell<Hwnd>,
    tray_active: Cell<bool>,
    current_tray_icon: RefCell<Option<IconGuard>>,
    last_tray_badge: RefCell<Option<TrayBadgeState>>,
    last_foreground_process: RefCell<Option<String>>,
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
                pixels[idx] = 0x1A;
                pixels[idx + 1] = 0x13;
                pixels[idx + 2] = 0x07;
                pixels[idx + 3] = 255;
            } else {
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

fn create_hicon_from_rgba(fb: &FrameBuffer) -> Option<IconGuard> {
    let w = i32::try_from(fb.width).ok()?;
    let h = i32::try_from(fb.height).ok()?;
    let expected = (fb.width as usize)
        .checked_mul(fb.height as usize)?
        .checked_mul(4)?;
    if w <= 0 || h <= 0 || fb.pixels.len() < expected {
        return None;
    }

    // SAFETY: GetDC(0) returns the screen DC released by HdcReleaseGuard.
    let screen_dc = unsafe { GetDC(0) };
    let _screen_guard = HdcReleaseGuard {
        hwnd: 0,
        hdc: screen_dc,
    };

    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: size_of::<BitmapInfoHeader>() as Dword,
            bi_width: w,
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            ..BitmapInfoHeader::default()
        },
        bmi_colors: [0],
    };

    let mut bits_ptr: *mut c_void = null_mut();
    // SAFETY: `bmi` describes a 32-bit top-down BGRA DIB section.
    let color_bmp =
        unsafe { CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0, 0) };
    if color_bmp == 0 || bits_ptr.is_null() {
        return None;
    }
    let _color_guard = GdiObjGuard(color_bmp);

    // SAFETY: CreateDIBSection allocated `expected` writable bytes valid until `color_bmp` drops.
    let dst = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), expected) };
    let mut i = 0usize;
    while i + 3 < expected {
        dst[i] = fb.pixels[i + 2];
        dst[i + 1] = fb.pixels[i + 1];
        dst[i + 2] = fb.pixels[i];
        dst[i + 3] = fb.pixels[i + 3];
        i += 4;
    }

    let mask_stride = (fb.width as usize).div_ceil(16) * 2;
    let mask_bytes = vec![0u8; mask_stride * (fb.height as usize)];
    // SAFETY: `mask_bytes` holds `h` word-aligned 1-bpp rows initialized to zero for alpha blending.
    let mask_bmp = unsafe { CreateBitmap(w, h, 1, 1, mask_bytes.as_ptr().cast::<c_void>()) };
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
    // SAFETY: both bitmaps stay live until CreateIconIndirect returns; the returned HICON copies them.
    let hicon = unsafe { CreateIconIndirect(&info) };
    if hicon == 0 {
        None
    } else {
        Some(IconGuard(hicon))
    }
}

fn sync_tray_badge(state: &ShellState<'_>) {
    if !state.tray_active.get() {
        return;
    }
    let main_hwnd = state.main_hwnd.get();
    if main_hwnd == 0 {
        return;
    }
    let Some(badge) = state
        .callbacks
        .try_borrow()
        .ok()
        .map(|cb| cb.tray_badge_state())
    else {
        return;
    };
    let unchanged = state
        .last_tray_badge
        .try_borrow()
        .ok()
        .is_some_and(|prev| prev.as_ref() == Some(&badge));
    if unchanged {
        return;
    }

    let fb = render_tray_icon_rgba(&badge, 32);
    let new_icon = create_hicon_from_rgba(&fb);
    let tooltip = format_tray_tooltip(&badge.tooltip);

    // SAFETY: NotifyIconDataW is plain-old-data and zero is a valid initial state.
    let mut nid: NotifyIconDataW = unsafe { zeroed() };
    nid.cb_size = size_of::<NotifyIconDataW>() as Dword;
    nid.h_wnd = main_hwnd;
    nid.u_id = TRAY_ICON_ID;
    nid.u_flags = NIF_TIP;
    if let Some(ref icon) = new_icon {
        nid.u_flags |= NIF_ICON;
        nid.h_icon = icon.0;
    }
    write_utf16_fixed(&mut nid.sz_tip, &tooltip);

    // SAFETY: `main_hwnd` owns the registered tray icon and `new_icon` remains live during the call.
    let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    if ok != 0 {
        if let Some(icon) = new_icon {
            if let Ok(mut slot) = state.current_tray_icon.try_borrow_mut() {
                *slot = Some(icon);
            }
            if let Ok(mut prev) = state.last_tray_badge.try_borrow_mut() {
                *prev = Some(badge);
            }
        }
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: Hwineventhook,
    _event: Dword,
    hwnd: Hwnd,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: Dword,
    _dwms_event_time: Dword,
) {
    let target = FOREGROUND_NOTIFY_HWND.with(Cell::get);
    if target != 0 {
        // SAFETY: only reads a thread-local HWND and posts asynchronously without borrowing ShellState.
        unsafe {
            PostMessageW(target, WM_APP_FOREGROUND_CHANGED, hwnd as Wparam, 0);
        }
    }
}

fn resolve_foreground_process(hwnd: Hwnd) -> Option<String> {
    if hwnd == 0 {
        return None;
    }
    let mut pid: Dword = 0;
    // SAFETY: `hwnd` is checked non-zero and `pid` is valid writable memory.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid == 0 {
        return None;
    }
    // SAFETY: returns the calling process ID with no preconditions.
    if pid == unsafe { GetCurrentProcessId() } {
        return None;
    }
    // SAFETY: opens process with limited query rights; handle is released by OwnedKernelHandle.
    let raw_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw_handle == 0 {
        return None;
    }
    let _handle = OwnedKernelHandle(raw_handle);

    let mut cap = 1024usize;
    while cap <= 32_768 {
        let mut buf = vec![0u16; cap];
        let mut len = cap as Dword;
        // SAFETY: `buf` holds `len` writable UTF-16 elements for the duration of the call.
        let ok = unsafe { QueryFullProcessImageNameW(raw_handle, 0, buf.as_mut_ptr(), &mut len) };
        if ok != 0 {
            let path = String::from_utf16(&buf[..(len as usize).min(buf.len())]).ok()?;
            return normalize_process_basename(&path);
        }
        // SAFETY: reads the thread-local error code from the failed Win32 call above.
        if unsafe { GetLastError() } == ERROR_INSUFFICIENT_BUFFER && cap < 32_768 {
            cap = (cap * 2).min(32_768);
        } else {
            return None;
        }
    }
    None
}

fn handle_foreground_changed(state: &ShellState<'_>, fg_hwnd: Hwnd) {
    // SAFETY: queries current foreground window when the posted message carried w_param == 0.
    let hwnd = if fg_hwnd != 0 {
        fg_hwnd
    } else {
        unsafe { GetForegroundWindow() }
    };
    let process_name = resolve_foreground_process(hwnd);
    let changed = {
        let Ok(mut last) = state.last_foreground_process.try_borrow_mut() else {
            return;
        };
        if *last == process_name {
            false
        } else {
            *last = process_name.clone();
            true
        }
    };
    if changed {
        let action = dispatch_event(state, ShellEvent::ForegroundAppChanged { process_name });
        execute_action(state, action);
        sync_tray_badge(state);
    }
}

fn current_exe_path() -> Result<String, String> {
    let mut cap = 512usize;
    while cap <= 32_768 {
        let mut buf = vec![0u16; cap];
        // SAFETY: null module handle requests the current executable path into `buf`.
        let len = unsafe { GetModuleFileNameW(0, buf.as_mut_ptr(), cap as Dword) } as usize;
        if len == 0 {
            return Err("GetModuleFileNameW failed.".to_string());
        }
        if len < cap {
            return String::from_utf16(&buf[..len])
                .map_err(|_| "Executable path is not valid UTF-16.".to_string());
        }
        if cap == 32_768 {
            break;
        }
        cap = (cap * 2).min(32_768);
    }
    Err("Executable path exceeded maximum buffer length.".to_string())
}

/// Queries whether the `LibreGHub` value exists and is non-empty in the user `Run` key.
pub(crate) fn query_start_with_windows() -> bool {
    let subkey = to_wide_null(STARTUP_RUN_SUBKEY);
    let value_name = to_wide_null(STARTUP_VALUE_NAME);
    let mut raw_key: Hkey = 0;
    // SAFETY: `subkey` is null-terminated and `raw_key` receives a handle wrapped in OwnedRegKey.
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut raw_key,
        )
    };
    if open_status != ERROR_SUCCESS || raw_key == 0 {
        return false;
    }
    let _key = OwnedRegKey(raw_key);

    let mut val_type: Dword = 0;
    let mut byte_len: Dword = 0;
    // SAFETY: null data pointer requests the value type and required byte length only.
    let size_status = unsafe {
        RegQueryValueExW(
            raw_key,
            value_name.as_ptr(),
            null_mut(),
            &mut val_type,
            null_mut(),
            &mut byte_len,
        )
    };
    if size_status != ERROR_SUCCESS || val_type != REG_SZ || byte_len < 2 {
        return false;
    }

    let mut bytes = vec![0u8; byte_len as usize];
    // SAFETY: `bytes` holds `byte_len` writable bytes for the registry value read.
    let read_status = unsafe {
        RegQueryValueExW(
            raw_key,
            value_name.as_ptr(),
            null_mut(),
            &mut val_type,
            bytes.as_mut_ptr(),
            &mut byte_len,
        )
    };
    if read_status != ERROR_SUCCESS || val_type != REG_SZ {
        return false;
    }
    let used = (byte_len as usize).min(bytes.len());
    let units: Vec<u16> = bytes[..used]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let nul_pos = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    String::from_utf16(&units[..nul_pos]).is_ok_and(|s| !s.trim().is_empty())
}

/// Writes or removes the `LibreGHub` minimized startup entry in `HKCU\...\Run`.
pub(crate) fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    let subkey = to_wide_null(STARTUP_RUN_SUBKEY);
    let value_name = to_wide_null(STARTUP_VALUE_NAME);
    let mut raw_key: Hkey = 0;
    let key_status = if enabled {
        // SAFETY: `subkey` is null-terminated and `raw_key` is owned by OwnedRegKey.
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                null(),
                &mut raw_key,
                null_mut(),
            )
        }
    } else {
        // SAFETY: `subkey` is null-terminated and `raw_key` is owned by OwnedRegKey.
        unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut raw_key,
            )
        }
    };
    if key_status != ERROR_SUCCESS || raw_key == 0 {
        if !enabled && key_status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        let op = if enabled {
            "RegCreateKeyExW"
        } else {
            "RegOpenKeyExW"
        };
        return Err(format!("{op} failed with code {key_status}."));
    }
    let _key = OwnedRegKey(raw_key);

    if enabled {
        let exe_path = current_exe_path()?;
        let cmd = format_startup_command(&exe_path)?;
        let wide = to_wide_null(&cmd);
        let mut bytes = Vec::with_capacity(wide.len() * 2);
        for unit in wide {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        // SAFETY: `value_name` is null-terminated and `bytes` holds NUL-terminated UTF-16LE REG_SZ data.
        let status = unsafe {
            RegSetValueExW(
                raw_key,
                value_name.as_ptr(),
                0,
                REG_SZ,
                bytes.as_ptr(),
                bytes.len() as Dword,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed with code {status}."));
        }
        Ok(())
    } else {
        // SAFETY: `value_name` is null-terminated for RegDeleteValueW.
        let status = unsafe { RegDeleteValueW(raw_key, value_name.as_ptr()) };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed with code {status}."))
        }
    }
}

fn paint_frame(hwnd: Hwnd, state: &ShellState<'_>, kind: WindowKind) {
    // SAFETY: PaintStruct is plain-old-data and zero is a valid initial state.
    let mut ps: PaintStruct = unsafe { zeroed() };
    // SAFETY: called only during WM_PAINT before any RefCell borrow.
    let paint_dc = unsafe { BeginPaint(hwnd, &mut ps) };
    if paint_dc == 0 {
        return;
    }

    let mut rect = Rect::default();
    // SAFETY: `hwnd` is live and `rect` is valid writable memory.
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    let width = (rect.right - rect.left).max(1) as u32;
    let height = (rect.bottom - rect.top).max(1) as u32;
    let metrics = current_metrics(hwnd);

    let frame: Option<RenderedFrame> = {
        state
            .callbacks
            .try_borrow_mut()
            .ok()
            .map(|mut cb| match kind {
                WindowKind::Main => cb.render_main(width, height, metrics),
                WindowKind::TrayPopover => cb.render_popover(width, height, metrics),
            })
    };

    if let Some(frame) = frame {
        let cache = (kind == WindowKind::Main).then_some(&state.main_dib_cache);
        blit_frame_with_cleartype(paint_dc, &frame, &state.font_cache, cache);
    }
    // SAFETY: pairs strictly with BeginPaint above with no RefMut borrows held.
    unsafe {
        EndPaint(hwnd, &ps);
    }
}

fn blit_frame_with_cleartype(
    paint_dc: Hdc,
    frame: &RenderedFrame,
    font_cache: &RefCell<FontCache>,
    dib_cache: Option<&RefCell<Option<CachedDibSurface>>>,
) {
    let w = frame.framebuffer.width as i32;
    let h = frame.framebuffer.height as i32;
    if w <= 0 || h <= 0 {
        return;
    }

    if let Some(cache_cell) = dib_cache {
        if let Ok(mut slot) = cache_cell.try_borrow_mut() {
            let needs_recreate = slot
                .as_ref()
                .map_or(true, |surf| surf.width != w || surf.height != h);
            if needs_recreate {
                *slot = CachedDibSurface::create(paint_dc, w, h);
            }
            if let Some(surf) = slot.as_ref() {
                let _bmp_select = SelectObjGuard::select(surf.mem_dc.0, surf.dib.0);
                let byte_len = (w as usize) * (h as usize) * 4;
                // SAFETY: CreateDIBSection allocated `w * h * 4` bytes writable until `dib` is deleted.
                let dst =
                    unsafe { std::slice::from_raw_parts_mut(surf.bits_ptr.cast::<u8>(), byte_len) };
                frame.framebuffer.copy_to_bgra(dst);
                // SAFETY: `surf.mem_dc.0` is a live memory DC owned by `CachedDibSurface`.
                unsafe {
                    SetBkMode(surf.mem_dc.0, TRANSPARENT);
                }
                for cmd in &frame.texts {
                    draw_text_cmd(surf.mem_dc.0, cmd, font_cache);
                }
                // SAFETY: `paint_dc` and `surf.mem_dc.0` are valid and hold identically sized surfaces.
                unsafe {
                    BitBlt(paint_dc, 0, 0, w, h, surf.mem_dc.0, 0, 0, SRCCOPY);
                }
                return;
            }
        }
    }

    let Some(surf) = CachedDibSurface::create(paint_dc, w, h) else {
        return;
    };
    let _bmp_select = SelectObjGuard::select(surf.mem_dc.0, surf.dib.0);
    let byte_len = (w as usize) * (h as usize) * 4;
    // SAFETY: CreateDIBSection allocated `w * h * 4` bytes writable until `dib` is deleted.
    let dst = unsafe { std::slice::from_raw_parts_mut(surf.bits_ptr.cast::<u8>(), byte_len) };
    frame.framebuffer.copy_to_bgra(dst);

    // SAFETY: `surf.mem_dc.0` is a live memory DC owned by `surf`.
    unsafe {
        SetBkMode(surf.mem_dc.0, TRANSPARENT);
    }

    for cmd in &frame.texts {
        draw_text_cmd(surf.mem_dc.0, cmd, font_cache);
    }

    // SAFETY: `paint_dc` and `surf.mem_dc.0` are valid and hold identically sized surfaces.
    unsafe {
        BitBlt(paint_dc, 0, 0, w, h, surf.mem_dc.0, 0, 0, SRCCOPY);
    }
}

fn draw_text_cmd(hdc: Hdc, cmd: &TextDrawCmd, font_cache: &RefCell<FontCache>) {
    if cmd.text.is_empty() {
        return;
    }
    let height_px = cmd.size_px.round().max(8.0) as i32;
    let hfont = font_cache
        .try_borrow_mut()
        .ok()
        .map(|mut cache| cache.get_or_create(height_px, cmd.weight, cmd.monospace))
        .unwrap_or(0);
    let _font_select = SelectObjGuard::select(hdc, hfont);
    // SAFETY: `hdc` is a live memory DC for this paint pass.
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
    } else if cmd.no_ellipsis {
        align_flag | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX
    } else {
        align_flag | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
    };
    let wide = to_wide_null(&cmd.text);
    // SAFETY: `wide` is null-terminated and `rc` is valid writable memory.
    unsafe {
        DrawTextW(hdc, wide.as_ptr(), -1, &mut rc, flags);
    }
}

fn position_and_show_popover(state: &ShellState<'_>) {
    let hwnd = state.popover_hwnd.get();
    if hwnd == 0 {
        return;
    }
    let desired_height = {
        let Ok(cb) = state.callbacks.try_borrow() else {
            return;
        };
        cb.desired_popover_height()
    };
    let scale = window_dpi_scale(state.main_hwnd.get()).max(1.0);
    let width = (state.config.popover_width as f32 * scale).round() as i32;
    let height = (desired_height as f32 * scale).round() as i32;
    let margin = (10.0 * scale).round() as i32;

    let mut work_area = Rect::default();
    // SAFETY: `work_area` is valid writable memory for SPI_GETWORKAREA.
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
    // SAFETY: no RefCell borrows are held across message-dispatching Win32 calls.
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, SWP_SHOWWINDOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

fn show_tray_context_menu(hwnd: Hwnd, startup_checked: bool) {
    let menu = unsafe { CreatePopupMenu() };
    if menu == 0 {
        return;
    }
    let _menu_guard = MenuGuard(menu);
    let open_lbl = to_wide_null("Open LibreGHub");
    let import_lbl = to_wide_null("Import G HUB...");
    let startup_lbl = to_wide_null("Start with Windows");
    let quit_lbl = to_wide_null("Quit");
    let startup_flags = MF_STRING | if startup_checked { MF_CHECKED } else { 0 };
    unsafe {
        AppendMenuW(menu, MF_STRING, MENU_ID_OPEN, open_lbl.as_ptr());
        AppendMenuW(menu, MF_STRING, MENU_ID_IMPORT, import_lbl.as_ptr());
        AppendMenuW(
            menu,
            startup_flags,
            MENU_ID_TOGGLE_STARTUP,
            startup_lbl.as_ptr(),
        );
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

fn dispatch_event(state: &ShellState<'_>, event: ShellEvent) -> ShellAction {
    let Ok(mut cb) = state.callbacks.try_borrow_mut() else {
        return ShellAction::None;
    };
    cb.handle_event(event)
}

fn execute_action(state: &ShellState<'_>, action: ShellAction) {
    let main_hwnd = state.main_hwnd.get();
    let popover_hwnd = state.popover_hwnd.get();
    match action {
        ShellAction::None => {}
        // SAFETY: no RefCell borrows are held across Win32 calls below.
        ShellAction::Redraw => {
            unsafe {
                if main_hwnd != 0 && IsWindowVisible(main_hwnd) != 0 && IsIconic(main_hwnd) == 0 {
                    InvalidateRect(main_hwnd, null(), 0);
                }
                if popover_hwnd != 0 && IsWindowVisible(popover_hwnd) != 0 {
                    InvalidateRect(popover_hwnd, null(), 0);
                }
            }
            sync_tray_badge(state);
        }
        ShellAction::ShowMain => {
            unsafe {
                if popover_hwnd != 0 {
                    ShowWindow(popover_hwnd, SW_HIDE);
                }
                if main_hwnd != 0 {
                    ShowWindow(main_hwnd, SW_RESTORE);
                    ShowWindow(main_hwnd, SW_SHOW);
                    SetForegroundWindow(main_hwnd);
                    InvalidateRect(main_hwnd, null(), 0);
                }
            }
            sync_tray_badge(state);
        }
        ShellAction::HideMain => {
            if let Ok(mut slot) = state.main_dib_cache.try_borrow_mut() {
                *slot = None;
            }
            unsafe {
                if main_hwnd != 0 {
                    ShowWindow(main_hwnd, SW_HIDE);
                }
            }
            sync_tray_badge(state);
        }
        ShellAction::TogglePopover => {
            unsafe {
                if popover_hwnd != 0 {
                    if IsWindowVisible(popover_hwnd) != 0 {
                        ShowWindow(popover_hwnd, SW_HIDE);
                    } else {
                        position_and_show_popover(state);
                    }
                }
            }
            sync_tray_badge(state);
        }
        ShellAction::HidePopover => unsafe {
            if popover_hwnd != 0 {
                ShowWindow(popover_hwnd, SW_HIDE);
            }
        },
        ShellAction::OpenFilePicker => {
            state.pending_file_picker.set(true);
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
    // SAFETY: GWLP_USERDATA is either 0 or points to a live boxed ShellState owned by ShellRuntime.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ShellState<'_>;
    if msg == WM_TRAY_CALLBACK && ((l_param as u32) & 0xFFFF) == WM_RBUTTONUP {
        let startup_checked = if ptr.is_null() {
            false
        } else {
            // SAFETY: shared reference only; RefCell borrow finishes before TrackPopupMenu.
            unsafe { &*ptr }
                .callbacks
                .try_borrow()
                .ok()
                .is_some_and(|cb| cb.startup_enabled())
        };
        show_tray_context_menu(hwnd, startup_checked);
        return 0;
    }
    if ptr.is_null() {
        // SAFETY: fallback to default Win32 window procedure when no ShellState is attached.
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    // SAFETY: shared reference only; all mutable state uses RefCell::try_borrow_mut / Cell.
    let state = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_frame(hwnd, state, WindowKind::Main);
            0
        }
        WM_GETMINMAXINFO => {
            // SAFETY: Win32 guarantees `l_param` points to a valid MinMaxInfo for WM_GETMINMAXINFO.
            let mmi = unsafe { &mut *(l_param as *mut MinMaxInfo) };
            let scale = window_dpi_scale(hwnd).max(1.0);
            let mut rc = Rect {
                left: 0,
                top: 0,
                right: (state.config.min_width as f32 * scale).round() as i32,
                bottom: (state.config.min_height as f32 * scale).round() as i32,
            };
            // SAFETY: `rc` is valid writable memory.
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
            if w_param == SIZE_MINIMIZED {
                if let Ok(mut slot) = state.main_dib_cache.try_borrow_mut() {
                    *slot = None;
                }
                return 0;
            }
            let width = ((l_param as usize) & 0xFFFF) as u32;
            let height = (((l_param as usize) >> 16) & 0xFFFF) as u32;
            let action = dispatch_event(state, ShellEvent::Resize { width, height });
            execute_action(state, action);
            0
        }
        WM_DPICHANGED => {
            // SAFETY: Win32 guarantees `l_param` points to the suggested Rect for WM_DPICHANGED.
            let suggested = unsafe { &*(l_param as *const Rect) };
            // SAFETY: no RefCell borrows are held across SetWindowPos/InvalidateRect.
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
            // SAFETY: SetCapture is called with no RefCell borrows held.
            unsafe {
                SetCapture(hwnd);
            }
            let action = dispatch_event(
                state,
                ShellEvent::PointerDown {
                    window: WindowKind::Main,
                    x: low_word_i16(l_param),
                    y: high_word_i16(l_param),
                },
            );
            execute_action(state, action);
            0
        }
        WM_MOUSEMOVE => {
            let action = dispatch_event(
                state,
                ShellEvent::PointerMove {
                    window: WindowKind::Main,
                    x: low_word_i16(l_param),
                    y: high_word_i16(l_param),
                },
            );
            execute_action(state, action);
            0
        }
        WM_LBUTTONUP => {
            // SAFETY: ReleaseCapture is called with no RefCell borrows held.
            unsafe {
                ReleaseCapture();
            }
            let action = dispatch_event(
                state,
                ShellEvent::PointerUp {
                    window: WindowKind::Main,
                    x: low_word_i16(l_param),
                    y: high_word_i16(l_param),
                },
            );
            execute_action(state, action);
            0
        }
        WM_MOUSEWHEEL => {
            let wheel_raw = ((w_param >> 16) & 0xFFFF) as i16 as f32;
            let mut pt = Point {
                x: low_word_i16(l_param) as i32,
                y: high_word_i16(l_param) as i32,
            };
            // SAFETY: `hwnd` is a valid live window and `pt` is writable stack memory.
            unsafe {
                ScreenToClient(hwnd, &mut pt);
            }
            let action = dispatch_event(
                state,
                ShellEvent::Wheel {
                    window: WindowKind::Main,
                    x: pt.x as f32,
                    y: pt.y as f32,
                    delta_y: wheel_raw / 120.0 * 48.0,
                },
            );
            execute_action(state, action);
            0
        }
        WM_KEYDOWN => {
            let ctrl = query_pure_ctrl();
            let action = dispatch_event(
                state,
                ShellEvent::KeyDown {
                    vk: w_param as u32,
                    ctrl,
                },
            );
            execute_action(state, action);
            0
        }
        WM_CHAR => {
            if !query_pure_ctrl() {
                if let Some(ch) = char::from_u32(w_param as u32) {
                    if ch >= ' ' && !ch.is_control() {
                        let action = dispatch_event(state, ShellEvent::TextInput { ch });
                        execute_action(state, action);
                    }
                }
            }
            0
        }
        WM_TIMER => {
            if w_param == TIMER_ANIMATION_ID && !is_reduced_motion_enabled() {
                // SAFETY: read-only window visibility checks with no RefCell borrows held.
                let any_visible = unsafe {
                    let main_hwnd = state.main_hwnd.get();
                    let popover_hwnd = state.popover_hwnd.get();
                    (main_hwnd != 0 && IsWindowVisible(main_hwnd) != 0 && IsIconic(main_hwnd) == 0)
                        || (popover_hwnd != 0 && IsWindowVisible(popover_hwnd) != 0)
                };
                if any_visible {
                    let action = dispatch_event(state, ShellEvent::TimerTick);
                    execute_action(state, action);
                }
            } else if w_param == TIMER_USB_DEBOUNCE_ID {
                // SAFETY: clears the one-shot debounce timer before dispatching topology change.
                unsafe {
                    KillTimer(hwnd, TIMER_USB_DEBOUNCE_ID);
                }
                let action = dispatch_event(state, ShellEvent::UsbTopologyChanged);
                execute_action(state, action);
                sync_tray_badge(state);
            } else if w_param == TIMER_BATTERY_REFRESH_ID {
                let action = dispatch_event(state, ShellEvent::BatteryRefreshTick);
                execute_action(state, action);
                sync_tray_badge(state);
            }
            0
        }
        WM_DEVICECHANGE => {
            if matches!(
                w_param,
                DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE | DBT_DEVNODES_CHANGED
            ) {
                // SAFETY: resets the 400 ms debounce timer for rapid USB plug/unplug bursts.
                unsafe {
                    SetTimer(hwnd, TIMER_USB_DEBOUNCE_ID, TIMER_USB_DEBOUNCE_MS, null());
                }
            }
            1
        }
        WM_APP_FOREGROUND_CHANGED => {
            handle_foreground_changed(state, w_param as Hwnd);
            0
        }
        WM_TRAY_CALLBACK => {
            let event_msg = (l_param as u32) & 0xFFFF;
            if event_msg == WM_LBUTTONUP {
                let action = dispatch_event(state, ShellEvent::TrayLeftClick);
                execute_action(state, action);
            }
            0
        }
        WM_COMMAND => {
            let id = w_param & 0xFFFF;
            let ev = match id {
                MENU_ID_OPEN => Some(ShellEvent::TrayMenuOpen),
                MENU_ID_IMPORT => Some(ShellEvent::TrayMenuImport),
                MENU_ID_TOGGLE_STARTUP => Some(ShellEvent::TrayMenuToggleStartup),
                MENU_ID_QUIT => Some(ShellEvent::TrayMenuQuit),
                _ => None,
            };
            if let Some(event) = ev {
                let action = dispatch_event(state, event);
                execute_action(state, action);
            }
            0
        }
        WM_CLOSE => {
            let action = dispatch_event(state, ShellEvent::WindowClose);
            execute_action(state, action);
            0
        }
        WM_DESTROY => {
            // SAFETY: stop all timers and signal the message loop to exit.
            unsafe {
                KillTimer(hwnd, TIMER_ANIMATION_ID);
                KillTimer(hwnd, TIMER_USB_DEBOUNCE_ID);
                KillTimer(hwnd, TIMER_BATTERY_REFRESH_ID);
                PostQuitMessage(0);
            }
            0
        }
        // SAFETY: no RefCell borrows are held across DefWindowProcW.
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

unsafe extern "system" fn popover_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    // SAFETY: GWLP_USERDATA is either 0 or points to a live boxed ShellState owned by ShellRuntime.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ShellState<'_>;
    if ptr.is_null() {
        // SAFETY: fallback to default Win32 window procedure when no ShellState is attached.
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    // SAFETY: shared reference only; all mutable state uses RefCell::try_borrow_mut / Cell.
    let state = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_frame(hwnd, state, WindowKind::TrayPopover);
            0
        }
        WM_LBUTTONDOWN => {
            let action = dispatch_event(
                state,
                ShellEvent::PointerDown {
                    window: WindowKind::TrayPopover,
                    x: low_word_i16(l_param),
                    y: high_word_i16(l_param),
                },
            );
            execute_action(state, action);
            0
        }
        WM_LBUTTONUP => {
            let action = dispatch_event(
                state,
                ShellEvent::PointerUp {
                    window: WindowKind::TrayPopover,
                    x: low_word_i16(l_param),
                    y: high_word_i16(l_param),
                },
            );
            execute_action(state, action);
            0
        }
        WM_ACTIVATE => {
            if (w_param & 0xFFFF) == WA_INACTIVE {
                let action = dispatch_event(state, ShellEvent::FocusLostPopover);
                execute_action(state, action);
            }
            0
        }
        WM_KEYDOWN => {
            let ctrl = query_pure_ctrl();
            let action = dispatch_event(
                state,
                ShellEvent::KeyDown {
                    vk: w_param as u32,
                    ctrl,
                },
            );
            execute_action(state, action);
            0
        }
        // SAFETY: no RefCell borrows are held across DefWindowProcW.
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

/// Runs the native Win32 desktop window, System Tray icon, and taskbar popover event loop.
pub(crate) fn run_win32_shell(
    config: ShellConfig,
    callbacks: &mut dyn ShellCallbacks,
) -> Result<(), String> {
    // SAFETY: enables per-monitor DPI v2 before creating any top-level window.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // SAFETY: null requests the current executable module handle.
    let h_instance = unsafe { GetModuleHandleW(null()) };
    // SAFETY: IDC_ARROW is a standard system cursor resource ID.
    let cursor = unsafe { LoadCursorW(0, IDC_ARROW as *const u16) };
    let app_icon = create_app_icon();
    let app_icon_handle = app_icon.as_ref().map_or(0, |g| g.0);
    let main_class = to_wide_null(MAIN_CLASS_NAME);
    let pop_class = to_wide_null(POPOVER_CLASS_NAME);
    let app_title = config.app_title.clone();
    let default_width = config.default_width;
    let default_height = config.default_height;
    let popover_width = config.popover_width;
    let popover_height = config.popover_height;
    let start_minimized = config.start_minimized;

    let state = Box::new(ShellState {
        callbacks: RefCell::new(callbacks),
        font_cache: RefCell::new(FontCache::new()),
        main_dib_cache: RefCell::new(None),
        pending_file_picker: Cell::new(false),
        config,
        main_hwnd: Cell::new(0),
        popover_hwnd: Cell::new(0),
        tray_active: Cell::new(false),
        current_tray_icon: RefCell::new(None),
        last_tray_badge: RefCell::new(None),
        last_foreground_process: RefCell::new(None),
    });

    let mut runtime = ShellRuntime {
        tray_hwnd: 0,
        tray_active: false,
        popover_hwnd: 0,
        main_hwnd: 0,
        state: Box::into_raw(state),
        h_instance,
        main_class,
        pop_class,
        main_class_registered: false,
        pop_class_registered: false,
        _app_icon: app_icon,
        win_event_hook: None,
        device_notify: None,
        _marker: PhantomData,
    };

    let main_wc = WndClassExW {
        cb_size: size_of::<WndClassExW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfn_wnd_proc: Some(main_wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: app_icon_handle,
        h_cursor: cursor,
        // WM_ERASEBKGND returns 1 so no background brush is needed.
        hbr_background: 0,
        lpsz_menu_name: null(),
        lpsz_class_name: runtime.main_class.as_ptr(),
        h_icon_sm: app_icon_handle,
    };
    // SAFETY: `runtime.main_class` stays pinned inside `runtime` until after UnregisterClassW.
    if unsafe { RegisterClassExW(&main_wc) } == 0 {
        return Err("RegisterClassExW (main window) failed".to_string());
    }
    runtime.main_class_registered = true;

    let pop_wc = WndClassExW {
        cb_size: size_of::<WndClassExW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfn_wnd_proc: Some(popover_wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: 0,
        h_cursor: cursor,
        hbr_background: 0,
        lpsz_menu_name: null(),
        lpsz_class_name: runtime.pop_class.as_ptr(),
        h_icon_sm: 0,
    };
    // SAFETY: `runtime.pop_class` stays pinned inside `runtime` until after UnregisterClassW.
    if unsafe { RegisterClassExW(&pop_wc) } == 0 {
        return Err("RegisterClassExW (tray popover) failed".to_string());
    }
    runtime.pop_class_registered = true;

    let title_wide = to_wide_null(&app_title);
    // SAFETY: class name and window title are null-terminated UTF-16 buffers.
    let main_hwnd = unsafe {
        CreateWindowExW(
            0,
            runtime.main_class.as_ptr(),
            title_wide.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            default_width as i32,
            default_height as i32,
            0,
            0,
            h_instance,
            null_mut(),
        )
    };
    if main_hwnd == 0 {
        return Err("CreateWindowExW (main window) failed".to_string());
    }
    runtime.main_hwnd = main_hwnd;
    if let Some(st) = runtime.state() {
        st.main_hwnd.set(main_hwnd);
    }
    apply_dark_titlebar(main_hwnd);

    let dpi_scale = window_dpi_scale(main_hwnd).max(1.0);
    let mut client_rect = Rect {
        left: 0,
        top: 0,
        right: (default_width as f32 * dpi_scale).round() as i32,
        bottom: (default_height as f32 * dpi_scale).round() as i32,
    };
    // SAFETY: `main_hwnd` is live and `client_rect` is valid writable memory.
    unsafe {
        AdjustWindowRectExForDpi(
            &mut client_rect,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            0,
            0,
            (dpi_scale * DEFAULT_DPI as f32).round() as u32,
        );
        SetWindowPos(
            main_hwnd,
            0,
            0,
            0,
            client_rect.right - client_rect.left,
            client_rect.bottom - client_rect.top,
            SWP_NOZORDER | SWP_NOMOVE,
        );
    }

    // SAFETY: class name, window title, and parent HWND are valid.
    let pop_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            runtime.pop_class.as_ptr(),
            title_wide.as_ptr(),
            WS_POPUP,
            0,
            0,
            popover_width as i32,
            popover_height as i32,
            main_hwnd,
            0,
            h_instance,
            null_mut(),
        )
    };
    if pop_hwnd == 0 {
        return Err("CreateWindowExW (tray popover) failed".to_string());
    }
    runtime.popover_hwnd = pop_hwnd;
    if let Some(st) = runtime.state() {
        st.popover_hwnd.set(pop_hwnd);
    }
    apply_dark_titlebar(pop_hwnd);

    // SAFETY: `runtime.state` outlives both HWNDs because `ShellRuntime::drop` destroys them first.
    unsafe {
        SetWindowLongPtrW(main_hwnd, GWLP_USERDATA, runtime.state as isize);
        SetWindowLongPtrW(pop_hwnd, GWLP_USERDATA, runtime.state as isize);
    }

    // SAFETY: NotifyIconDataW is plain-old-data and zero is a valid initial state.
    let mut nid: NotifyIconDataW = unsafe { zeroed() };
    nid.cb_size = size_of::<NotifyIconDataW>() as Dword;
    nid.h_wnd = main_hwnd;
    nid.u_id = TRAY_ICON_ID;
    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.u_callback_message = WM_TRAY_CALLBACK;
    nid.h_icon = app_icon_handle;
    write_utf16_fixed(&mut nid.sz_tip, &format_tray_tooltip(&app_title));
    // SAFETY: registers the tray icon owned by `main_hwnd`; removed in `ShellRuntime::drop`.
    let tray_ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    runtime.tray_hwnd = main_hwnd;
    runtime.tray_active = tray_ok != 0;
    if runtime.tray_active {
        let _ = ACTIVE_TRAY_HWND.swap(main_hwnd, Ordering::AcqRel);
    }
    if let Some(st) = runtime.state() {
        st.tray_active.set(runtime.tray_active);
        sync_tray_badge(st);
    }

    FOREGROUND_NOTIFY_HWND.with(|cell| cell.set(main_hwnd));
    // SAFETY: installs an out-of-context foreground hook skipping our own process.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            0,
            win_event_proc,
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook != 0 {
        runtime.win_event_hook = Some(OwnedWinEventHook(hook));
    } else {
        FOREGROUND_NOTIFY_HWND.with(|cell| cell.set(0));
    }

    let filter = DevBroadcastDeviceInterfaceW {
        dbcc_size: size_of::<DevBroadcastDeviceInterfaceW>() as Dword,
        dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE,
        dbcc_reserved: 0,
        dbcc_classguid: GUID_DEVINTERFACE_HID,
        dbcc_name: [0],
    };
    // SAFETY: `filter` matches DEV_BROADCAST_DEVICEINTERFACE_W for HID device arrivals/removals.
    let dev_notify = unsafe {
        RegisterDeviceNotificationW(
            main_hwnd,
            (&filter as *const DevBroadcastDeviceInterfaceW).cast::<c_void>(),
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
    };
    if dev_notify != 0 {
        runtime.device_notify = Some(OwnedDeviceNotification(dev_notify));
    }

    // SAFETY: `main_hwnd` is live with `GWLP_USERDATA` initialized.
    unsafe {
        SetTimer(main_hwnd, TIMER_ANIMATION_ID, TIMER_ANIMATION_MS, null());
        SetTimer(
            main_hwnd,
            TIMER_BATTERY_REFRESH_ID,
            TIMER_BATTERY_REFRESH_MS,
            null(),
        );
        if !start_minimized {
            ShowWindow(main_hwnd, SW_SHOW);
            UpdateWindow(main_hwnd);
        }
        PostMessageW(main_hwnd, WM_APP_FOREGROUND_CHANGED, 0, 0);
    }

    // SAFETY: Msg is plain-old-data and zero is a valid initial state.
    let mut msg: Msg = unsafe { zeroed() };
    loop {
        // SAFETY: pumps messages for this thread until WM_QUIT or error.
        let ret = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if ret <= 0 {
            break;
        }
        // SAFETY: `msg` was populated by GetMessageW.
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(state) = runtime.state() {
            if state.pending_file_picker.replace(false) {
                let chosen =
                    open_settings_db_dialog(main_hwnd, "Choose Logitech G HUB settings.db");
                let next = state
                    .callbacks
                    .try_borrow_mut()
                    .map(|mut cb| cb.file_selected(chosen))
                    .unwrap_or(ShellAction::Redraw);
                execute_action(state, next);
                // SAFETY: ensures the main window repaints cleanly after the modal file dialog closes.
                unsafe {
                    if main_hwnd != 0 && IsWindowVisible(main_hwnd) != 0 && IsIconic(main_hwnd) == 0
                    {
                        InvalidateRect(main_hwnd, null(), 0);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Opens a native Windows file dialog (`GetOpenFileNameW`) for G HUB `settings.db` or JSON.
pub(crate) fn open_settings_db_dialog(owner_hwnd: Hwnd, title: &str) -> Option<String> {
    let mut file_buf = vec![0u16; 1024];
    // Double-null-terminated UTF-16 filter pairs.
    let filter_str = "G HUB database & JSON (*.db;*.json)\0*.db;*.json\0All files (*.*)\0*.*\0\0";
    let filter_wide: Vec<u16> = filter_str.encode_utf16().collect();
    let title_wide = to_wide_null(title);

    // SAFETY: OpenFileNameW is plain-old-data and zero is a valid initial state.
    let mut ofn: OpenFileNameW = unsafe { zeroed() };
    ofn.l_struct_size = size_of::<OpenFileNameW>() as Dword;
    ofn.hwnd_owner = owner_hwnd;
    ofn.lpstr_filter = filter_wide.as_ptr();
    ofn.lpstr_file = file_buf.as_mut_ptr();
    ofn.n_max_file = file_buf.len() as Dword;
    ofn.lpstr_title = title_wide.as_ptr();
    ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;

    // SAFETY: all pointers in `ofn` refer to live stack/heap buffers for the duration of the call.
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

/// Queries the normalized lowercase basename of the current Windows foreground process.
pub(crate) fn query_win32_foreground_process() -> Option<String> {
    // SAFETY: GetForegroundWindow has no preconditions and returns 0 when none is active.
    let hwnd = unsafe { GetForegroundWindow() };
    resolve_foreground_process(hwnd)
}

/// Returns a sorted snapshot signature of present Logitech (`vid_046d`) HID device paths.
pub(crate) fn query_win32_hid_topology_signature() -> Option<String> {
    // SAFETY: `GUID_DEVINTERFACE_HID` is valid; handle is wrapped immediately in `OwnedDevInfo`.
    let raw_dev_info = unsafe {
        SetupDiGetClassDevsW(
            &GUID_DEVINTERFACE_HID,
            null(),
            0,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if raw_dev_info == 0 || raw_dev_info == INVALID_HANDLE_VALUE {
        return None;
    }
    let dev_info = OwnedDevInfo(raw_dev_info);

    let mut paths = Vec::new();
    let mut member_index: Dword = 0;
    loop {
        let mut iface_data = SpDeviceInterfaceData {
            cb_size: size_of::<SpDeviceInterfaceData>() as Dword,
            interface_class_guid: Guid::default(),
            flags: 0,
            reserved: 0,
        };
        // SAFETY: `dev_info` and `iface_data` are valid for the duration of the call.
        let ok = unsafe {
            SetupDiEnumDeviceInterfaces(
                dev_info.0,
                null(),
                &GUID_DEVINTERFACE_HID,
                member_index,
                &mut iface_data,
            )
        };
        if ok == 0 {
            // SAFETY: reads the error code from `SetupDiEnumDeviceInterfaces`.
            if unsafe { GetLastError() } == ERROR_NO_MORE_ITEMS {
                break;
            }
            return None;
        }
        if let Some(path) = get_hid_interface_path(dev_info.0, &iface_data) {
            let lower = path.to_ascii_lowercase();
            if lower.contains("vid_046d") {
                paths.push(lower);
            }
        }
        let Some(next_index) = member_index.checked_add(1) else {
            break;
        };
        member_index = next_index;
    }

    paths.sort();
    Some(paths.join("\n"))
}

fn get_hid_interface_path(dev_info: Handle, iface_data: &SpDeviceInterfaceData) -> Option<String> {
    let cb_size: Dword = if size_of::<usize>() == 8 { 8 } else { 6 };
    let mut required_size: Dword = 0;
    // SAFETY: queries required buffer size with null output pointer.
    let ok = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            dev_info,
            iface_data,
            null_mut(),
            0,
            &mut required_size,
            null_mut(),
        )
    };
    if ok == 0 {
        // SAFETY: reads the error code from the failed size probe.
        if unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
    }
    if required_size < cb_size {
        return None;
    }

    let u64_len = (required_size as usize).div_ceil(size_of::<u64>());
    let mut aligned_buf = vec![0u64; u64_len];
    let buf_ptr = aligned_buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `aligned_buf` is 8-byte aligned and holds at least `required_size >= cb_size` bytes.
    unsafe {
        buf_ptr.cast::<u32>().write(cb_size);
    }

    // SAFETY: buffer length matches `required_size` with `cbSize` initialized.
    let ok = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            dev_info,
            iface_data,
            buf_ptr,
            required_size,
            &mut required_size,
            null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }

    let buf_cap = aligned_buf.len() * size_of::<u64>();
    let copy_len = (required_size as usize).min(buf_cap).saturating_sub(4);
    // SAFETY: `DevicePath` UTF-16 string begins at byte offset 4 and is bounded by `buf_cap`.
    let path_bytes = unsafe { std::slice::from_raw_parts(buf_ptr.add(4), copy_len) };
    let mut utf16 = Vec::with_capacity(path_bytes.len() / 2);
    for chunk in path_bytes.chunks_exact(2) {
        let code_unit = u16::from_le_bytes([chunk[0], chunk[1]]);
        if code_unit == 0 {
            break;
        }
        utf16.push(code_unit);
    }
    Some(String::from_utf16_lossy(&utf16))
}

/// Displays a native low-battery warning balloon on the active Windows System Tray icon.
pub(crate) fn send_win32_notification(title: &str, body: &str) -> Result<(), String> {
    let hwnd = ACTIVE_TRAY_HWND.load(Ordering::Acquire);
    if hwnd == 0 {
        return Err("No active Windows tray icon to display notification balloon.".to_string());
    }
    // SAFETY: NotifyIconDataW is plain-old-data and zero is a valid initial state.
    let mut nid: NotifyIconDataW = unsafe { zeroed() };
    nid.cb_size = size_of::<NotifyIconDataW>() as Dword;
    nid.h_wnd = hwnd;
    nid.u_id = TRAY_ICON_ID;
    nid.u_flags = NIF_INFO;
    nid.dw_info_flags = NIIF_WARNING;
    write_utf16_fixed(&mut nid.sz_info_title, title);
    write_utf16_fixed(&mut nid.sz_info, body);

    // SAFETY: `hwnd` owns the registered tray icon and `nid` stays live for the call.
    let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    if ok == 0 {
        Err("Shell_NotifyIconW(NIM_MODIFY, NIF_INFO) failed.".to_string())
    } else {
        Ok(())
    }
}

fn is_pure_ctrl(ctrl_down: bool, menu_down: bool) -> bool {
    ctrl_down && !menu_down
}

fn query_pure_ctrl() -> bool {
    // SAFETY: queries current Control and Menu/Alt key states on the UI message thread.
    let (ctrl_down, menu_down) = unsafe { (GetKeyState(VK_CONTROL) < 0, GetKeyState(VK_MENU) < 0) };
    is_pure_ctrl(ctrl_down, menu_down)
}

#[cfg(test)]
mod tests {
    use super::is_pure_ctrl;

    #[test]
    fn pure_ctrl_excludes_alt_gr_chord() {
        assert!(!is_pure_ctrl(false, false));
        assert!(is_pure_ctrl(true, false));
        assert!(!is_pure_ctrl(false, true));
        assert!(!is_pure_ctrl(true, true));
    }
}
