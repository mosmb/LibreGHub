#![allow(unsafe_code)]
//! Zero-dependency native macOS desktop shell built on AppKit, CoreGraphics, and CoreFoundation.
//!
//! Confined strictly to `#[cfg(target_os = "macos")]`. On `aarch64-apple-darwin`, `objc_msgSend`
//! is never called variadically; every message send transmutes `objc_msgSend` to its exact
//! C function pointer signature matching the target ABI.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::{size_of, transmute};
use std::ptr::{null, null_mut};
use std::sync::Once;
use std::time::{Duration, Instant};

use crate::tray_badge::{format_tray_tooltip, normalize_process_basename, render_tray_icon_rgba};
use crate::types::{
    FrameBuffer, HostMetrics, RenderedFrame, ShellAction, ShellCallbacks, ShellConfig, ShellEvent,
    TextAlign, TextDrawCmd, WindowKind,
};

type Id = *mut c_void;
type Class = *mut c_void;
type Sel = *mut c_void;
type Bool = i8; // Objective-C BOOL is `signed char` on arm64/x86_64 macOS.
type Imp = *const c_void;
type CfIndex = isize;
type MachPort = u32;
type KernReturn = i32;

const YES: Bool = 1;
const NO: Bool = 0;

// Verified against macOS SDK headers (`AppKit/AppKit.h`, `CoreGraphics/CoreGraphics.h`,
// `CoreFoundation/CoreFoundation.h`, `mach/task_info.h`).
const NS_APPLICATION_ACTIVATION_POLICY_REGULAR: isize = 0;
const NS_WINDOW_STYLE_MASK_BORDERLESS: usize = 0;
const NS_WINDOW_STYLE_MASK_TITLED: usize = 1;
const NS_WINDOW_STYLE_MASK_CLOSABLE: usize = 2;
const NS_WINDOW_STYLE_MASK_MINIATURIZABLE: usize = 4;
const NS_WINDOW_STYLE_MASK_RESIZABLE: usize = 8;
const NS_BACKING_STORE_BUFFERED: usize = 2;
const NS_MODAL_RESPONSE_OK: isize = 1;
const NS_SQUARE_STATUS_ITEM_LENGTH: f64 = -2.0;
const NS_CONTROL_STATE_VALUE_ON: isize = 1;
const NS_CONTROL_STATE_VALUE_OFF: isize = 0;
const NS_TEXT_ALIGNMENT_LEFT: isize = 0;
#[cfg(target_arch = "aarch64")]
const NS_TEXT_ALIGNMENT_CENTER: isize = 1;
#[cfg(target_arch = "aarch64")]
const NS_TEXT_ALIGNMENT_RIGHT: isize = 2;
#[cfg(not(target_arch = "aarch64"))]
const NS_TEXT_ALIGNMENT_RIGHT: isize = 1;
#[cfg(not(target_arch = "aarch64"))]
const NS_TEXT_ALIGNMENT_CENTER: isize = 2;

#[cfg(target_arch = "aarch64")]
const BOOL_RET_NO_ARGS: &CStr = c"B@:";
#[cfg(target_arch = "aarch64")]
const BOOL_RET_ONE_OBJ: &CStr = c"B@:@";
#[cfg(not(target_arch = "aarch64"))]
const BOOL_RET_NO_ARGS: &CStr = c"c@:";
#[cfg(not(target_arch = "aarch64"))]
const BOOL_RET_ONE_OBJ: &CStr = c"c@:@";
const NS_FLOATING_WINDOW_LEVEL: isize = 3;
const NS_EVENT_MASK_ANY: u64 = u64::MAX;
const NS_EVENT_MASK_LEFT_MOUSE_UP: u64 = 4;
const NS_EVENT_MASK_RIGHT_MOUSE_UP: u64 = 16;
const NS_EVENT_TYPE_RIGHT_MOUSE_UP: u64 = 4;
const NS_FONT_WEIGHT_REGULAR: f64 = 0.0;
const NS_FONT_WEIGHT_MEDIUM: f64 = 0.23;
const NS_FONT_WEIGHT_SEMIBOLD: f64 = 0.30;
const NS_FONT_WEIGHT_BOLD: f64 = 0.40;
const NS_LINE_BREAK_BY_WORD_WRAPPING: usize = 0;
const NS_LINE_BREAK_BY_TRUNCATING_TAIL: usize = 4;
const NS_LINE_BREAK_BY_CLIPPING: usize = 2;
const NS_STRING_DRAWING_USES_LINE_FRAGMENT_ORIGIN: usize = 1;
const NS_STRING_DRAWING_TRUNCATES_LAST_VISIBLE_LINE: usize = 32;

const K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;
const K_CG_BITMAP_BYTE_ORDER_32_BIG: u32 = 16384;
const K_CG_RENDERING_INTENT_DEFAULT: i32 = 0;

const MACH_TASK_BASIC_INFO: u32 = 20;
const MACH_TASK_BASIC_INFO_COUNT: u32 = 12;
const KERN_SUCCESS: KernReturn = 0;

const MAC_KEY_RETURN: u16 = 36;
const MAC_KEY_BACKSPACE: u16 = 51;
const MAC_KEY_ESCAPE: u16 = 53;
const MAC_KEY_KEYPAD_ENTER: u16 = 76;
const MAC_KEY_LEFT: u16 = 123;
const MAC_KEY_RIGHT: u16 = 124;
const MAC_KEY_DOWN: u16 = 125;
const MAC_KEY_UP: u16 = 126;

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

const NS_EVENT_MODIFIER_FLAG_CONTROL: u64 = 1 << 18;
const NS_EVENT_MODIFIER_FLAG_COMMAND: u64 = 1 << 20;

const ANIMATION_INTERVAL: Duration = Duration::from_millis(50);
const FOREGROUND_POLL_INTERVAL: Duration = Duration::from_millis(250);
const USB_TOPOLOGY_POLL_INTERVAL: Duration = Duration::from_millis(250);
const USB_TOPOLOGY_DEBOUNCE: Duration = Duration::from_millis(400);
const BATTERY_REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const EVENT_POLL_SECONDS: f64 = 0.025;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT32_TYPE: CfIndex = 3;
const LOGITECH_USB_VENDOR_ID: i32 = 0x046D;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NSPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NSSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NSRect {
    origin: NSPoint,
    size: NSSize,
}

impl NSRect {
    const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            origin: NSPoint { x, y },
            size: NSSize {
                width: w,
                height: h,
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TimeValue {
    seconds: i32,
    microseconds: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MachTaskBasicInfo {
    virtual_size: u64,
    resident_size: u64,
    resident_size_max: u64,
    user_time: TimeValue,
    system_time: TimeValue,
    policy: i32,
    suspend_count: i32,
}

const _: () = {
    assert!(size_of::<NSRect>() == 32);
    assert!(size_of::<MachTaskBasicInfo>() == 48);
};

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Class;
    fn objc_allocateClassPair(superclass: Class, name: *const c_char, extra_bytes: usize) -> Class;
    fn objc_registerClassPair(cls: Class);
    fn class_addMethod(cls: Class, name: Sel, imp: Imp, types: *const c_char) -> Bool;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: CfIndex) -> *mut c_void;
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        c_str: *const c_char,
        encoding: u32,
    ) -> *mut c_void;
    fn CFNumberGetValue(number: *const c_void, the_type: CfIndex, value_ptr: *mut c_void) -> u8;
    fn CFGetTypeID(cf: *const c_void) -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFRelease(cf: *const c_void);
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingServices(
        main_port: MachPort,
        matching: *mut c_void,
        existing: *mut u32,
    ) -> KernReturn;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IOObjectRelease(object: u32) -> KernReturn;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: *const c_void,
        allocator: *const c_void,
        options: u32,
    ) -> *mut c_void;
    fn IORegistryEntryGetRegistryEntryID(entry: u32, entry_id: *mut u64) -> KernReturn;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGDataProviderCreateWithCFData(data: *const c_void) -> *mut c_void;
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
        provider: *mut c_void,
        decode: *const f64,
        should_interpolate: bool,
        intent: i32,
    ) -> *mut c_void;
    fn CGContextSaveGState(ctx: *mut c_void);
    fn CGContextRestoreGState(ctx: *mut c_void);
    fn CGContextTranslateCTM(ctx: *mut c_void, tx: f64, ty: f64);
    fn CGContextScaleCTM(ctx: *mut c_void, sx: f64, sy: f64);
    fn CGContextDrawImage(ctx: *mut c_void, rect: NSRect, image: *mut c_void);
}

#[link(name = "Foundation", kind = "framework")]
extern "C" {
    static NSDefaultRunLoopMode: Id;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {
    static NSAppearanceNameDarkAqua: Id;
    static NSFontAttributeName: Id;
    static NSForegroundColorAttributeName: Id;
    static NSParagraphStyleAttributeName: Id;
}

#[link(name = "System")]
extern "C" {
    static mach_task_self_: MachPort;
    fn task_info(
        target_task: MachPort,
        flavor: u32,
        task_info_out: *mut i32,
        task_info_out_cnt: *mut u32,
    ) -> KernReturn;
}

// ── RAII wrappers ───────────────────────────────────────────────────────────

struct AutoreleasePool(*mut c_void);

impl AutoreleasePool {
    fn new() -> Self {
        // SAFETY: paired strictly with `objc_autoreleasePoolPop` on drop in LIFO order.
        unsafe { Self(objc_autoreleasePoolPush()) }
    }
}

impl Drop for AutoreleasePool {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: pops the exact pool pushed by `AutoreleasePool::new`.
            unsafe { objc_autoreleasePoolPop(self.0) };
            self.0 = null_mut();
        }
    }
}

struct CfRef(*mut c_void);

impl Drop for CfRef {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: releases the CoreFoundation/CoreGraphics object owned by this guard.
            unsafe { CFRelease(self.0) };
            self.0 = null_mut();
        }
    }
}

struct IoObject(u32);

impl Drop for IoObject {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: releases the IOKit object handle owned by this guard.
            unsafe { IOObjectRelease(self.0) };
            self.0 = 0;
        }
    }
}

struct OwnedObjC(Id);

impl OwnedObjC {
    unsafe fn retain_raw(obj: Id) -> Self {
        if !obj.is_null() {
            let _: Id = msg_0_id(obj, sel("retain"));
        }
        Self(obj)
    }
}

impl Drop for OwnedObjC {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: balances the +1 retain count owned by this guard.
            unsafe { msg_0_void(self.0, sel("release")) };
            self.0 = null_mut();
        }
    }
}

// ── Strongly-typed Objective-C message send helpers (arm64 ABI safe) ────────

unsafe fn cls(name: &str) -> Class {
    let c = CString::new(name).expect("valid ObjC class name");
    objc_getClass(c.as_ptr())
}

unsafe fn sel(name: &str) -> Sel {
    let c = CString::new(name).expect("valid ObjC selector name");
    sel_registerName(c.as_ptr())
}

unsafe fn msg_0_id(obj: Id, s: Sel) -> Id {
    let f: unsafe extern "C" fn(Id, Sel) -> Id = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_void(obj: Id, s: Sel) {
    let f: unsafe extern "C" fn(Id, Sel) = transmute(objc_msgSend as *const c_void);
    f(obj, s);
}

unsafe fn msg_0_bool(obj: Id, s: Sel) -> Bool {
    let f: unsafe extern "C" fn(Id, Sel) -> Bool = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_f64(obj: Id, s: Sel) -> f64 {
    let f: unsafe extern "C" fn(Id, Sel) -> f64 = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_i64(obj: Id, s: Sel) -> isize {
    let f: unsafe extern "C" fn(Id, Sel) -> isize = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_u16(obj: Id, s: Sel) -> u16 {
    let f: unsafe extern "C" fn(Id, Sel) -> u16 = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_u64(obj: Id, s: Sel) -> u64 {
    let f: unsafe extern "C" fn(Id, Sel) -> u64 = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_cstr(obj: Id, s: Sel) -> *const c_char {
    let f: unsafe extern "C" fn(Id, Sel) -> *const c_char =
        transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_point(obj: Id, s: Sel) -> NSPoint {
    let f: unsafe extern "C" fn(Id, Sel) -> NSPoint = transmute(objc_msgSend as *const c_void);
    f(obj, s)
}

unsafe fn msg_0_rect(obj: Id, s: Sel) -> NSRect {
    #[cfg(target_arch = "aarch64")]
    {
        let f: unsafe extern "C" fn(Id, Sel) -> NSRect = transmute(objc_msgSend as *const c_void);
        f(obj, s)
    }
    #[cfg(target_arch = "x86_64")]
    {
        let mut out = NSRect::default();
        let f: unsafe extern "C" fn(*mut NSRect, Id, Sel) =
            transmute(objc_msgSend_stret as *const c_void);
        f(&mut out, obj, s);
        out
    }
}

unsafe fn msg_1_id(obj: Id, s: Sel, a1: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1)
}

unsafe fn msg_1_void_id(obj: Id, s: Sel, a1: Id) {
    let f: unsafe extern "C" fn(Id, Sel, Id) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1);
}

unsafe fn msg_1_void_bool(obj: Id, s: Sel, a1: Bool) {
    let f: unsafe extern "C" fn(Id, Sel, Bool) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1);
}

unsafe fn msg_1_void_i64(obj: Id, s: Sel, a1: isize) {
    let f: unsafe extern "C" fn(Id, Sel, isize) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1);
}

unsafe fn msg_1_bool_i64(obj: Id, s: Sel, a1: isize) -> Bool {
    let f: unsafe extern "C" fn(Id, Sel, isize) -> Bool = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1)
}

unsafe fn msg_1_void_usize(obj: Id, s: Sel, a1: usize) {
    let f: unsafe extern "C" fn(Id, Sel, usize) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1);
}

unsafe fn msg_1_i64_u64(obj: Id, s: Sel, a1: u64) -> isize {
    let f: unsafe extern "C" fn(Id, Sel, u64) -> isize = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1)
}

unsafe fn msg_1_void_sel(obj: Id, s: Sel, a1: Sel) {
    let f: unsafe extern "C" fn(Id, Sel, Sel) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1);
}

unsafe fn msg_1_void_size(obj: Id, s: Sel, a1: NSSize) {
    let f: unsafe extern "C" fn(Id, Sel, NSSize) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1);
}

unsafe fn msg_1_id_cstr(obj: Id, s: Sel, a1: *const c_char) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, a1)
}

unsafe fn msg_1_id_f64(obj: Id, s: Sel, a1: f64) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, f64) -> Id = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1)
}

unsafe fn msg_1_id_rect(obj: Id, s: Sel, a1: NSRect) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, NSRect) -> Id = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1)
}

unsafe fn msg_2_void_id_id(obj: Id, s: Sel, a1: Id, a2: Id) {
    let f: unsafe extern "C" fn(Id, Sel, Id, Id) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1, a2);
}

unsafe fn msg_2_void_rect_bool(obj: Id, s: Sel, a1: NSRect, a2: Bool) {
    let f: unsafe extern "C" fn(Id, Sel, NSRect, Bool) = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1, a2);
}

unsafe fn msg_2_point(obj: Id, s: Sel, pt: NSPoint, from: Id) -> NSPoint {
    let f: unsafe extern "C" fn(Id, Sel, NSPoint, Id) -> NSPoint =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, pt, from)
}

unsafe fn msg_2_id_ptr_size(obj: Id, s: Sel, ptr: *mut c_void, size: NSSize) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, *mut c_void, NSSize) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, ptr, size)
}

unsafe fn msg_2_id_f64_f64(obj: Id, s: Sel, a1: f64, a2: f64) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, f64, f64) -> Id = transmute(objc_msgSend as *const c_void);
    f(obj, s, a1, a2)
}

unsafe fn msg_3_id_menu_item(obj: Id, s: Sel, title: Id, action: Sel, key: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id, Sel, Id) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, title, action, key)
}

unsafe fn msg_3_void_draw_rect(obj: Id, s: Sel, rect: NSRect, options: usize, attrs: Id) {
    let f: unsafe extern "C" fn(Id, Sel, NSRect, usize, Id) =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, rect, options, attrs);
}

unsafe fn msg_4_id_rgba(obj: Id, s: Sel, r: f64, g: f64, b: f64, a: f64) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, f64, f64, f64, f64) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, r, g, b, a)
}

unsafe fn msg_4_id_window_init(
    obj: Id,
    s: Sel,
    rect: NSRect,
    style: usize,
    backing: usize,
    defer: Bool,
) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, NSRect, usize, usize, Bool) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, rect, style, backing, defer)
}

unsafe fn msg_4_id_next_event(
    obj: Id,
    s: Sel,
    mask: u64,
    until_date: Id,
    mode: Id,
    dequeue: Bool,
) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, u64, Id, Id, Bool) -> Id =
        transmute(objc_msgSend as *const c_void);
    f(obj, s, mask, until_date, mode, dequeue)
}

unsafe fn ns_string(text: &str) -> Id {
    let c = CString::new(text).unwrap_or_else(|_| CString::new("").expect("empty cstring"));
    msg_1_id_cstr(cls("NSString"), sel("stringWithUTF8String:"), c.as_ptr())
}

unsafe fn ns_string_to_rust(ns: Id) -> Option<String> {
    if ns.is_null() {
        return None;
    }
    let ptr = msg_0_cstr(ns, sel("UTF8String"));
    if ptr.is_null() {
        return None;
    }
    Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
}

// ── CoreGraphics RGBA -> premultiplied CGImage helper ───────────────────────

unsafe fn create_cg_image_from_rgba(fb: &FrameBuffer, premul_buf: &mut Vec<u8>) -> Option<CfRef> {
    let w = usize::try_from(fb.width).ok()?;
    let h = usize::try_from(fb.height).ok()?;
    let row_bytes = w.checked_mul(4)?;
    let expected = row_bytes.checked_mul(h)?;
    if w == 0 || h == 0 || fb.pixels.len() < expected {
        return None;
    }

    premul_buf.resize(expected, 0);
    for (src, dst) in fb.pixels[..expected]
        .chunks_exact(4)
        .zip(premul_buf[..expected].chunks_exact_mut(4))
    {
        let a = u16::from(src[3]);
        if a == 255 {
            dst.copy_from_slice(src);
        } else if a == 0 {
            dst.fill(0);
        } else {
            dst[0] = ((u16::from(src[0]) * a + 127) / 255) as u8;
            dst[1] = ((u16::from(src[1]) * a + 127) / 255) as u8;
            dst[2] = ((u16::from(src[2]) * a + 127) / 255) as u8;
            dst[3] = src[3];
        }
    }

    let cf_data = CfRef(CFDataCreate(
        null(),
        premul_buf.as_ptr(),
        expected as CfIndex,
    ));
    if cf_data.0.is_null() {
        return None;
    }
    let provider = CfRef(CGDataProviderCreateWithCFData(cf_data.0));
    if provider.0.is_null() {
        return None;
    }
    let color_space = CfRef(CGColorSpaceCreateDeviceRGB());
    if color_space.0.is_null() {
        return None;
    }
    let img = CGImageCreate(
        w,
        h,
        8,
        32,
        row_bytes,
        color_space.0,
        K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_32_BIG,
        provider.0,
        null(),
        true,
        K_CG_RENDERING_INTENT_DEFAULT,
    );
    if img.is_null() {
        None
    } else {
        Some(CfRef(img))
    }
}

unsafe fn draw_text_command(cmd: &TextDrawCmd, scale: f64) {
    if cmd.text.is_empty() || cmd.rect.w <= 1.0 || cmd.rect.h <= 1.0 || scale <= 0.0 {
        return;
    }
    let ns_text = ns_string(&cmd.text);
    if ns_text.is_null() {
        return;
    }
    let pt_size = (f64::from(cmd.size_px) / scale).max(7.0);
    let weight = match cmd.weight {
        0..=449 => NS_FONT_WEIGHT_REGULAR,
        450..=549 => NS_FONT_WEIGHT_MEDIUM,
        550..=649 => NS_FONT_WEIGHT_SEMIBOLD,
        _ => NS_FONT_WEIGHT_BOLD,
    };
    let font = if cmd.monospace {
        msg_2_id_f64_f64(
            cls("NSFont"),
            sel("monospacedSystemFontOfSize:weight:"),
            pt_size,
            weight,
        )
    } else {
        msg_2_id_f64_f64(
            cls("NSFont"),
            sel("systemFontOfSize:weight:"),
            pt_size,
            weight,
        )
    };
    let color = msg_4_id_rgba(
        cls("NSColor"),
        sel("colorWithSRGBRed:green:blue:alpha:"),
        f64::from(cmd.color.r) / 255.0,
        f64::from(cmd.color.g) / 255.0,
        f64::from(cmd.color.b) / 255.0,
        f64::from(cmd.color.a) / 255.0,
    );
    let para = OwnedObjC(msg_0_id(
        msg_0_id(cls("NSMutableParagraphStyle"), sel("alloc")),
        sel("init"),
    ));
    let dict = msg_0_id(cls("NSMutableDictionary"), sel("dictionary"));
    if font.is_null() || color.is_null() || para.0.is_null() || dict.is_null() {
        return;
    }
    let align = match cmd.align {
        TextAlign::Left => NS_TEXT_ALIGNMENT_LEFT,
        TextAlign::Center => NS_TEXT_ALIGNMENT_CENTER,
        TextAlign::Right => NS_TEXT_ALIGNMENT_RIGHT,
    };
    msg_1_void_i64(para.0, sel("setAlignment:"), align);
    let line_break = if cmd.wrap {
        NS_LINE_BREAK_BY_WORD_WRAPPING
    } else if cmd.no_ellipsis {
        NS_LINE_BREAK_BY_CLIPPING
    } else {
        NS_LINE_BREAK_BY_TRUNCATING_TAIL
    };
    msg_1_void_usize(para.0, sel("setLineBreakMode:"), line_break);

    msg_2_void_id_id(dict, sel("setObject:forKey:"), font, NSFontAttributeName);
    msg_2_void_id_id(
        dict,
        sel("setObject:forKey:"),
        color,
        NSForegroundColorAttributeName,
    );
    msg_2_void_id_id(
        dict,
        sel("setObject:forKey:"),
        para.0,
        NSParagraphStyleAttributeName,
    );

    let x = f64::from(cmd.rect.x) / scale;
    let w = f64::from(cmd.rect.w) / scale;
    let h = f64::from(cmd.rect.h) / scale;
    let y = if cmd.wrap {
        f64::from(cmd.rect.y) / scale
    } else {
        let line_h = pt_size * 1.25;
        f64::from(cmd.rect.y) / scale + ((h - line_h) * 0.5).max(0.0)
    };
    let draw_rect = NSRect::new(x, y, w, h);
    let options = if cmd.wrap || cmd.no_ellipsis {
        NS_STRING_DRAWING_USES_LINE_FRAGMENT_ORIGIN
    } else {
        NS_STRING_DRAWING_USES_LINE_FRAGMENT_ORIGIN | NS_STRING_DRAWING_TRUNCATES_LAST_VISIBLE_LINE
    };
    msg_3_void_draw_rect(
        ns_text,
        sel("drawWithRect:options:attributes:"),
        draw_rect,
        options,
        dict,
    );
}

// ── Public platform helpers ─────────────────────────────────────────────────

/// Queries current process resident memory in MiB via Mach `task_info(MACH_TASK_BASIC_INFO)`.
pub(crate) fn query_macos_memory_mb() -> Option<f32> {
    let mut info = MachTaskBasicInfo::default();
    let mut count = MACH_TASK_BASIC_INFO_COUNT;
    // SAFETY: `info` has verified size 48 bytes matching `MACH_TASK_BASIC_INFO_COUNT * 4`.
    let kr = unsafe {
        task_info(
            mach_task_self_,
            MACH_TASK_BASIC_INFO,
            &mut info as *mut MachTaskBasicInfo as *mut i32,
            &mut count,
        )
    };
    if kr == KERN_SUCCESS {
        Some(info.resident_size as f32 / (1024.0 * 1024.0))
    } else {
        None
    }
}

/// Queries macOS reduced-motion accessibility preference via `NSWorkspace`.
pub(crate) fn query_macos_reduced_motion() -> bool {
    let _pool = AutoreleasePool::new();
    // SAFETY: NSWorkspace.sharedWorkspace is thread-safe for reading display preferences.
    unsafe {
        let ws = msg_0_id(cls("NSWorkspace"), sel("sharedWorkspace"));
        if ws.is_null() {
            return false;
        }
        msg_0_bool(ws, sel("accessibilityDisplayShouldReduceMotion")) == YES
    }
}

/// Opens a native `NSOpenPanel` filtered for `.db` and `.json` files.
pub(crate) fn pick_macos_open_file(title: &str) -> Option<String> {
    let _pool = AutoreleasePool::new();
    // SAFETY: AppKit NSOpenPanel interaction runs on the main thread inside an autorelease pool.
    unsafe {
        let panel = msg_0_id(cls("NSOpenPanel"), sel("openPanel"));
        if panel.is_null() {
            return None;
        }
        msg_1_void_id(panel, sel("setTitle:"), ns_string(title));
        msg_1_void_bool(panel, sel("setCanChooseFiles:"), YES);
        msg_1_void_bool(panel, sel("setCanChooseDirectories:"), NO);
        msg_1_void_bool(panel, sel("setAllowsMultipleSelection:"), NO);
        let types = msg_0_id(cls("NSMutableArray"), sel("array"));
        msg_1_void_id(types, sel("addObject:"), ns_string("db"));
        msg_1_void_id(types, sel("addObject:"), ns_string("json"));
        msg_1_void_id(panel, sel("setAllowedFileTypes:"), types);
        let response = msg_0_i64(panel, sel("runModal"));
        if response != NS_MODAL_RESPONSE_OK {
            return None;
        }
        let url = msg_0_id(panel, sel("URL"));
        if url.is_null() {
            return None;
        }
        let path = msg_0_id(url, sel("path"));
        ns_string_to_rust(path)
    }
}

unsafe fn query_frontmost_app() -> Option<String> {
    let ws = msg_0_id(cls("NSWorkspace"), sel("sharedWorkspace"));
    if ws.is_null() {
        return None;
    }
    let app = msg_0_id(ws, sel("frontmostApplication"));
    if app.is_null() {
        return None;
    }
    let exec_url = msg_0_id(app, sel("executableURL"));
    if !exec_url.is_null() {
        let last = msg_0_id(exec_url, sel("lastPathComponent"));
        if let Some(name) = ns_string_to_rust(last).and_then(|s| normalize_process_basename(&s)) {
            return Some(name);
        }
    }
    let localized = msg_0_id(app, sel("localizedName"));
    ns_string_to_rust(localized).and_then(|s| normalize_process_basename(&s))
}

/// Queries the normalized lowercase basename of the frontmost macOS application.
pub(crate) fn query_macos_foreground_process() -> Option<String> {
    let _pool = AutoreleasePool::new();
    // SAFETY: reads frontmostApplication metadata from NSWorkspace inside an autorelease pool.
    unsafe { query_frontmost_app() }
}

/// Sends a native macOS desktop notification via `osascript` using explicit argv.
pub(crate) fn send_macos_notification(title: &str, body: &str) -> Result<(), String> {
    let script = "on run argv\n\
display notification (item 2 of argv) with title (item 1 of argv)\n\
end run";
    let status = std::process::Command::new("osascript")
        .args(["-e", script, "--", title, body])
        .status()
        .map_err(|err| format!("Failed to invoke osascript: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("osascript exited with status {status}."))
    }
}

unsafe fn read_iokit_i32_property(entry: u32, key: *const c_void) -> Option<i32> {
    let val = CfRef(IORegistryEntryCreateCFProperty(entry, key, null(), 0));
    if val.0.is_null() || CFGetTypeID(val.0) != CFNumberGetTypeID() {
        return None;
    }
    let mut out = 0i32;
    let ok = CFNumberGetValue(
        val.0,
        K_CF_NUMBER_SINT32_TYPE,
        (&mut out as *mut i32).cast::<c_void>(),
    );
    if ok != 0 {
        Some(out)
    } else {
        None
    }
}

/// Returns a sorted snapshot signature of attached Logitech (`0x046D`) IOKit HID devices.
pub(crate) fn query_macos_hid_topology_signature() -> Option<String> {
    // SAFETY: IOKit matching dictionary is consumed by IOServiceGetMatchingServices; every
    // iterator, entry, and CF property returned is released via IoObject/CfRef guards.
    unsafe {
        let matching = IOServiceMatching(c"IOHIDDevice".as_ptr());
        if matching.is_null() {
            return None;
        }
        let mut raw_iter = 0u32;
        if IOServiceGetMatchingServices(0, matching, &mut raw_iter) != KERN_SUCCESS {
            return None;
        }
        let iter = IoObject(raw_iter);
        let vid_key = CfRef(CFStringCreateWithCString(
            null(),
            c"VendorID".as_ptr(),
            K_CF_STRING_ENCODING_UTF8,
        ));
        let pid_key = CfRef(CFStringCreateWithCString(
            null(),
            c"ProductID".as_ptr(),
            K_CF_STRING_ENCODING_UTF8,
        ));
        if vid_key.0.is_null() || pid_key.0.is_null() {
            return None;
        }

        let mut devices = Vec::<(u64, i32, i32)>::new();
        loop {
            let raw_entry = IOIteratorNext(iter.0);
            if raw_entry == 0 {
                break;
            }
            let entry = IoObject(raw_entry);
            let Some(vid) = read_iokit_i32_property(entry.0, vid_key.0) else {
                continue;
            };
            if vid != LOGITECH_USB_VENDOR_ID {
                continue;
            }
            let pid = read_iokit_i32_property(entry.0, pid_key.0).unwrap_or(0);
            let mut entry_id = 0u64;
            let _ = IORegistryEntryGetRegistryEntryID(entry.0, &mut entry_id);
            devices.push((entry_id, vid, pid));
        }

        devices.sort_unstable();
        let signature = devices
            .into_iter()
            .map(|(id, vid, pid)| format!("{id:016x}:{vid:04x}:{pid:04x}"))
            .collect::<Vec<_>>()
            .join("\n");
        Some(signature)
    }
}

// ── Thread-local event bridge ───────────────────────────────────────────────

struct ShellState {
    callbacks: *mut dyn ShellCallbacks,
    main_window: Id,
    main_view: Id,
    popover_window: Id,
    popover_view: Id,
    status_item: Id,
    status_menu: Id,
    startup_menu_item: Id,
    config: ShellConfig,
    running: bool,
    in_callback: bool,
    queued_events: VecDeque<ShellEvent>,
    last_title: String,
    last_tooltip: String,
    premul_buf: Vec<u8>,
}

fn release_idle_buffers() {
    with_shell_state(|st| {
        st.premul_buf.clear();
        st.premul_buf.shrink_to_fit();
    });
}

thread_local! {
    static SHELL_STATE: RefCell<Option<*mut ShellState>> = const { RefCell::new(None) };
    static SHELL_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

struct ShellStateGuard;

impl Drop for ShellStateGuard {
    fn drop(&mut self) {
        SHELL_STATE.with(|s| *s.borrow_mut() = None);
        SHELL_ACTIVE.with(|a| a.set(false));
    }
}

fn with_shell_state<R>(f: impl FnOnce(&mut ShellState) -> R) -> Option<R> {
    let ptr = SHELL_STATE.with(|s| *s.borrow())?;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ShellState` lives on the stack of `run_macos_shell` for the entire lifetime of
    // `SHELL_STATE`, and `run_macos_shell` runs exclusively on the main thread.
    Some(f(unsafe { &mut *ptr }))
}

struct InCallbackGuard {
    callbacks: *mut (dyn ShellCallbacks + 'static),
}

impl InCallbackGuard {
    fn acquire() -> Option<Self> {
        let ptr = with_shell_state(|st| {
            if st.in_callback {
                None
            } else {
                st.in_callback = true;
                Some(st.callbacks)
            }
        })??;
        Some(Self { callbacks: ptr })
    }
}

impl Drop for InCallbackGuard {
    fn drop(&mut self) {
        with_shell_state(|st| {
            st.in_callback = false;
        });
    }
}

fn dispatch_event(event: ShellEvent) {
    let should_queue = with_shell_state(|st| {
        if st.in_callback {
            st.queued_events.push_back(event.clone());
            true
        } else {
            false
        }
    })
    .unwrap_or(true);
    if should_queue {
        return;
    }

    let mut next_event = Some(event);
    while let Some(ev) = next_event.take() {
        let action = {
            let Some(guard) = InCallbackGuard::acquire() else {
                with_shell_state(|st| st.queued_events.push_back(ev));
                return;
            };
            // SAFETY: `guard.callbacks` is valid for the duration of `run_macos_shell`,
            // no `&mut ShellState` borrow is active, and `InCallbackGuard` blocks re-entrancy.
            unsafe { (*guard.callbacks).handle_event(ev) }
        };

        apply_shell_action(action);

        next_event = with_shell_state(|st| st.queued_events.pop_front()).flatten();
    }
}

fn apply_shell_action(action: ShellAction) {
    match action {
        ShellAction::None => {}
        ShellAction::Redraw => unsafe {
            refresh_tray_badge();
            let Some((main_win, main_view, popover_win, popover_view)) = with_shell_state(|st| {
                (
                    st.main_window,
                    st.main_view,
                    st.popover_window,
                    st.popover_view,
                )
            }) else {
                return;
            };
            if !main_view.is_null()
                && !main_win.is_null()
                && msg_0_bool(main_win, sel("isVisible")) == YES
                && msg_0_bool(main_win, sel("isMiniaturized")) == NO
            {
                msg_1_void_bool(main_view, sel("setNeedsDisplay:"), YES);
            }
            if !popover_view.is_null()
                && !popover_win.is_null()
                && msg_0_bool(popover_win, sel("isVisible")) == YES
            {
                msg_1_void_bool(popover_view, sel("setNeedsDisplay:"), YES);
            }
        },
        ShellAction::ShowMain => unsafe {
            let Some((main_win, main_view)) = with_shell_state(|st| (st.main_window, st.main_view))
            else {
                return;
            };
            let app = msg_0_id(cls("NSApplication"), sel("sharedApplication"));
            msg_1_void_bool(app, sel("activateIgnoringOtherApps:"), YES);
            if !main_win.is_null() {
                msg_1_void_id(main_win, sel("makeKeyAndOrderFront:"), null_mut());
            }
            if !main_view.is_null() {
                msg_1_void_bool(main_view, sel("setNeedsDisplay:"), YES);
            }
            refresh_tray_badge();
        },
        ShellAction::HideMain => unsafe {
            let Some(main_win) = with_shell_state(|st| st.main_window) else {
                return;
            };
            if !main_win.is_null() {
                msg_1_void_id(main_win, sel("orderOut:"), null_mut());
            }
            release_idle_buffers();
        },
        ShellAction::TogglePopover => unsafe {
            let Some(popover_win) = with_shell_state(|st| st.popover_window) else {
                return;
            };
            if popover_win.is_null() {
                return;
            }
            let is_visible = msg_0_bool(popover_win, sel("isVisible")) == YES;
            if is_visible {
                msg_1_void_id(popover_win, sel("orderOut:"), null_mut());
            } else {
                show_popover_near_status_item();
            }
        },
        ShellAction::HidePopover => unsafe {
            let Some(popover_win) = with_shell_state(|st| st.popover_window) else {
                return;
            };
            if !popover_win.is_null() {
                msg_1_void_id(popover_win, sel("orderOut:"), null_mut());
            }
        },
        ShellAction::OpenFilePicker => {
            let title = with_shell_state(|st| st.config.app_title.clone())
                .unwrap_or_else(|| "LibreGHub".to_string());
            let picked = pick_macos_open_file(&title);
            let next = {
                let Some(guard) = InCallbackGuard::acquire() else {
                    return;
                };
                // SAFETY: non-reentrant access guarded by `InCallbackGuard`; no `ShellState` borrow held.
                unsafe { (*guard.callbacks).file_selected(picked) }
            };
            apply_shell_action(next);
        }
        ShellAction::Quit => {
            with_shell_state(|st| st.running = false);
        }
    }
}

unsafe fn show_popover_near_status_item() {
    let Some((popover_win, popover_view, status_item, pop_w)) = with_shell_state(|st| {
        (
            st.popover_window,
            st.popover_view,
            st.status_item,
            f64::from(st.config.popover_width),
        )
    }) else {
        return;
    };
    if popover_win.is_null() || status_item.is_null() {
        return;
    }
    let desired_h = {
        let Some(guard) = InCallbackGuard::acquire() else {
            return;
        };
        // SAFETY: guarded by `InCallbackGuard`; no `ShellState` borrow held.
        f64::from((*guard.callbacks).desired_popover_height().clamp(180, 680))
    };
    let button = msg_0_id(status_item, sel("button"));
    let (x, y) = if !button.is_null() {
        let btn_win = msg_0_id(button, sel("window"));
        if !btn_win.is_null() {
            let win_frame = msg_0_rect(btn_win, sel("frame"));
            let px = (win_frame.origin.x + win_frame.size.width * 0.5 - pop_w * 0.5).max(8.0);
            let py = (win_frame.origin.y - desired_h - 4.0).max(8.0);
            (px, py)
        } else {
            (100.0, 100.0)
        }
    } else {
        (100.0, 100.0)
    };
    msg_2_void_rect_bool(
        popover_win,
        sel("setFrame:display:"),
        NSRect::new(x, y, pop_w, desired_h),
        YES,
    );
    let app = msg_0_id(cls("NSApplication"), sel("sharedApplication"));
    msg_1_void_bool(app, sel("activateIgnoringOtherApps:"), YES);
    msg_1_void_id(popover_win, sel("makeKeyAndOrderFront:"), null_mut());
    if !popover_view.is_null() {
        msg_1_void_bool(popover_view, sel("setNeedsDisplay:"), YES);
    }
}

unsafe fn refresh_tray_badge() {
    let Some((status_item, startup_item, prev_tooltip)) = with_shell_state(|st| {
        (
            st.status_item,
            st.startup_menu_item,
            st.last_tooltip.clone(),
        )
    }) else {
        return;
    };
    if status_item.is_null() {
        return;
    }
    let Some((state, startup)) = InCallbackGuard::acquire().map(|guard| {
        // SAFETY: guarded by `InCallbackGuard`; no `ShellState` borrow held.
        let s = (*guard.callbacks).tray_badge_state();
        let en = (*guard.callbacks).startup_enabled();
        (s, en)
    }) else {
        return;
    };
    let tooltip = format_tray_tooltip(&state.tooltip);
    if !startup_item.is_null() {
        msg_1_void_i64(
            startup_item,
            sel("setState:"),
            if startup {
                NS_CONTROL_STATE_VALUE_ON
            } else {
                NS_CONTROL_STATE_VALUE_OFF
            },
        );
    }
    let button = msg_0_id(status_item, sel("button"));
    if button.is_null() {
        return;
    }
    let icon_fb = render_tray_icon_rgba(&state, 32);
    let mut icon_premul = Vec::new();
    if let Some(cg_img) = create_cg_image_from_rgba(&icon_fb, &mut icon_premul) {
        let ns_img = OwnedObjC(msg_2_id_ptr_size(
            msg_0_id(cls("NSImage"), sel("alloc")),
            sel("initWithCGImage:size:"),
            cg_img.0,
            NSSize {
                width: 18.0,
                height: 18.0,
            },
        ));
        if !ns_img.0.is_null() {
            msg_1_void_id(button, sel("setImage:"), ns_img.0);
        }
    }
    if tooltip != prev_tooltip {
        msg_1_void_id(button, sel("setToolTip:"), ns_string(&tooltip));
        with_shell_state(|st| {
            st.last_tooltip = tooltip;
        });
    }
}

// ── Objective-C custom class callbacks ──────────────────────────────────────

extern "C" fn popover_can_become_key(_self: Id, _cmd: Sel) -> Bool {
    YES
}

extern "C" fn view_is_flipped(_self: Id, _cmd: Sel) -> Bool {
    YES
}

extern "C" fn view_accepts_first_responder(_self: Id, _cmd: Sel) -> Bool {
    YES
}

extern "C" fn view_draw_rect(this: Id, _cmd: Sel, _dirty: NSRect) {
    let _pool = AutoreleasePool::new();
    // SAFETY: invoked by AppKit on the main thread during display cycle.
    unsafe {
        let bounds = msg_0_rect(this, sel("bounds"));
        let window = msg_0_id(this, sel("window"));
        let scale = if !window.is_null() {
            msg_0_f64(window, sel("backingScaleFactor")).max(1.0)
        } else {
            1.0
        };
        let phys_w = (bounds.size.width * scale).round().max(1.0) as u32;
        let phys_h = (bounds.size.height * scale).round().max(1.0) as u32;

        let metrics = HostMetrics {
            memory_mb: query_macos_memory_mb(),
            reduced_motion: query_macos_reduced_motion(),
            dpi_scale: scale as f32,
        };

        let Some((is_popover, main_win, prev_title)) = with_shell_state(|st| {
            (
                this == st.popover_view,
                st.main_window,
                st.last_title.clone(),
            )
        }) else {
            return;
        };

        let frame_opt: Option<RenderedFrame> = InCallbackGuard::acquire().map(|guard| {
            if is_popover {
                (*guard.callbacks).render_popover(phys_w, phys_h, metrics)
            } else {
                (*guard.callbacks).render_main(phys_w, phys_h, metrics)
            }
        });

        let Some(frame) = frame_opt else {
            return;
        };

        if !is_popover && frame.title != prev_title && !main_win.is_null() {
            msg_1_void_id(main_win, sel("setTitle:"), ns_string(&frame.title));
            with_shell_state(|st| {
                st.last_title = frame.title.clone();
            });
        }

        let gfx = msg_0_id(cls("NSGraphicsContext"), sel("currentContext"));
        if gfx.is_null() {
            return;
        }
        let ctx = msg_0_id(gfx, sel("CGContext"));
        if ctx.is_null() {
            return;
        }

        let mut local_premul = Vec::new();
        let cg_img_opt = with_shell_state(|st| {
            let buf = if is_popover {
                &mut local_premul
            } else {
                &mut st.premul_buf
            };
            create_cg_image_from_rgba(&frame.framebuffer, buf)
        })
        .flatten();
        if let Some(cg_img) = cg_img_opt {
            CGContextSaveGState(ctx);
            // Flip back to standard CG bottom-left image origin inside flipped NSView.
            CGContextTranslateCTM(ctx, 0.0, bounds.size.height);
            CGContextScaleCTM(ctx, 1.0, -1.0);
            CGContextDrawImage(
                ctx,
                NSRect::new(0.0, 0.0, bounds.size.width, bounds.size.height),
                cg_img.0,
            );
            CGContextRestoreGState(ctx);
        }

        for cmd in &frame.texts {
            draw_text_command(cmd, scale);
        }
    }
}

unsafe fn event_coords(view: Id, event: Id) -> (WindowKind, f32, f32) {
    let win_pt = msg_0_point(event, sel("locationInWindow"));
    let local_pt = msg_2_point(view, sel("convertPoint:fromView:"), win_pt, null_mut());
    let window = msg_0_id(view, sel("window"));
    let scale = if !window.is_null() {
        msg_0_f64(window, sel("backingScaleFactor")).max(1.0)
    } else {
        1.0
    };
    let kind = with_shell_state(|st| {
        if view == st.popover_view {
            WindowKind::TrayPopover
        } else {
            WindowKind::Main
        }
    })
    .unwrap_or(WindowKind::Main);
    (
        (kind),
        (local_pt.x * scale) as f32,
        (local_pt.y * scale) as f32,
    )
}

extern "C" fn view_mouse_down(this: Id, _cmd: Sel, event: Id) {
    let (window, x, y) = unsafe { event_coords(this, event) };
    dispatch_event(ShellEvent::PointerDown { window, x, y });
}

extern "C" fn view_mouse_dragged(this: Id, _cmd: Sel, event: Id) {
    let (window, x, y) = unsafe { event_coords(this, event) };
    dispatch_event(ShellEvent::PointerMove { window, x, y });
}

extern "C" fn view_mouse_moved(this: Id, _cmd: Sel, event: Id) {
    let (window, x, y) = unsafe { event_coords(this, event) };
    dispatch_event(ShellEvent::PointerMove { window, x, y });
}

extern "C" fn view_mouse_up(this: Id, _cmd: Sel, event: Id) {
    let (window, x, y) = unsafe { event_coords(this, event) };
    dispatch_event(ShellEvent::PointerUp { window, x, y });
}

extern "C" fn view_scroll_wheel(this: Id, _cmd: Sel, event: Id) {
    let (window, x, y, dy) = unsafe {
        let (kind, ex, ey) = event_coords(this, event);
        let raw_dy = msg_0_f64(event, sel("scrollingDeltaY"));
        let precise = msg_0_bool(event, sel("hasPreciseScrollingDeltas")) == YES;
        let scaled = if precise { raw_dy } else { raw_dy * 40.0 };
        (kind, ex, ey, scaled as f32)
    };
    dispatch_event(ShellEvent::Wheel {
        window,
        x,
        y,
        delta_y: dy,
    });
}

fn map_macos_key_to_vk(key_code: u16, chars_ignoring_modifiers: Option<&str>) -> Option<u32> {
    match key_code {
        MAC_KEY_ESCAPE => return Some(VK_ESCAPE),
        MAC_KEY_RETURN | MAC_KEY_KEYPAD_ENTER => return Some(VK_RETURN),
        MAC_KEY_BACKSPACE => return Some(VK_BACK),
        MAC_KEY_LEFT => return Some(VK_LEFT),
        MAC_KEY_UP => return Some(VK_UP),
        MAC_KEY_RIGHT => return Some(VK_RIGHT),
        MAC_KEY_DOWN => return Some(VK_DOWN),
        _ => {}
    }
    let ch = chars_ignoring_modifiers?.chars().next()?;
    match ch.to_ascii_lowercase() {
        'b' => Some(VK_B),
        'k' => Some(VK_K),
        ',' => Some(VK_OEM_COMMA),
        '/' => Some(VK_OEM_2),
        _ => None,
    }
}

extern "C" fn view_key_down(_this: Id, _cmd: Sel, event: Id) {
    let (code, flags, chars_no_mods) = unsafe {
        (
            msg_0_u16(event, sel("keyCode")),
            msg_0_u64(event, sel("modifierFlags")),
            ns_string_to_rust(msg_0_id(event, sel("charactersIgnoringModifiers"))),
        )
    };
    let ctrl = (flags & (NS_EVENT_MODIFIER_FLAG_CONTROL | NS_EVENT_MODIFIER_FLAG_COMMAND)) != 0;
    if let Some(vk) = map_macos_key_to_vk(code, chars_no_mods.as_deref()) {
        dispatch_event(ShellEvent::KeyDown { vk, ctrl });
    }
    if !ctrl {
        let ch = unsafe {
            let chars_ns = msg_0_id(event, sel("characters"));
            if chars_ns.is_null() {
                None
            } else {
                let utf8 = msg_0_cstr(chars_ns, sel("UTF8String"));
                if utf8.is_null() {
                    None
                } else {
                    CStr::from_ptr(utf8).to_str().ok().and_then(|s| {
                        let c = s.chars().next()?;
                        let codepoint = c as u32;
                        (c >= ' ' && !c.is_control() && !(0xF700..=0xF8FF).contains(&codepoint))
                            .then_some(c)
                    })
                }
            }
        };
        if let Some(ch) = ch {
            dispatch_event(ShellEvent::TextInput { ch });
        }
    }
}

extern "C" fn window_should_close(_this: Id, _cmd: Sel, _sender: Id) -> Bool {
    dispatch_event(ShellEvent::WindowClose);
    NO
}

extern "C" fn window_did_resize(_this: Id, _cmd: Sel, notification: Id) {
    unsafe {
        let win = msg_0_id(notification, sel("object"));
        let is_main = with_shell_state(|st| win == st.main_window).unwrap_or(false);
        if !is_main {
            return;
        }
        let view = msg_0_id(win, sel("contentView"));
        if view.is_null() {
            return;
        }
        let bounds = msg_0_rect(view, sel("bounds"));
        let scale = msg_0_f64(win, sel("backingScaleFactor")).max(1.0);
        let width = (bounds.size.width * scale).round().max(1.0) as u32;
        let height = (bounds.size.height * scale).round().max(1.0) as u32;
        dispatch_event(ShellEvent::Resize { width, height });
    }
}

extern "C" fn window_did_resign_key(_this: Id, _cmd: Sel, notification: Id) {
    unsafe {
        let win = msg_0_id(notification, sel("object"));
        let is_popover = with_shell_state(|st| win == st.popover_window).unwrap_or(false);
        if is_popover {
            dispatch_event(ShellEvent::FocusLostPopover);
        }
    }
}

extern "C" fn action_status_click(_this: Id, _cmd: Sel, _sender: Id) {
    unsafe {
        let app = msg_0_id(cls("NSApplication"), sel("sharedApplication"));
        let ev = msg_0_id(app, sel("currentEvent"));
        let is_right = if !ev.is_null() {
            msg_0_u64(ev, sel("type")) == NS_EVENT_TYPE_RIGHT_MOUSE_UP
        } else {
            false
        };
        if is_right {
            refresh_tray_badge();
            let Some((status_item, status_menu)) =
                with_shell_state(|st| (st.status_item, st.status_menu))
            else {
                return;
            };
            if !status_item.is_null() && !status_menu.is_null() {
                msg_1_void_id(status_item, sel("popUpStatusItemMenu:"), status_menu);
            }
        } else {
            dispatch_event(ShellEvent::TrayLeftClick);
        }
    }
}

extern "C" fn action_menu_open(_this: Id, _cmd: Sel, _sender: Id) {
    dispatch_event(ShellEvent::TrayMenuOpen);
}

extern "C" fn action_menu_import(_this: Id, _cmd: Sel, _sender: Id) {
    dispatch_event(ShellEvent::TrayMenuImport);
}

extern "C" fn action_menu_toggle_startup(_this: Id, _cmd: Sel, _sender: Id) {
    dispatch_event(ShellEvent::TrayMenuToggleStartup);
}

extern "C" fn action_menu_quit(_this: Id, _cmd: Sel, _sender: Id) {
    dispatch_event(ShellEvent::TrayMenuQuit);
}

extern "C" fn window_did_miniaturize(_this: Id, _cmd: Sel, _notification: Id) {
    release_idle_buffers();
}

static REGISTER_CLASSES: Once = Once::new();

unsafe fn ensure_objc_classes_registered() {
    REGISTER_CLASSES.call_once(|| {
        let view_name = c"LibreGHubView";
        if objc_getClass(view_name.as_ptr()).is_null() {
            let super_cls = cls("NSView");
            let vcls = objc_allocateClassPair(super_cls, view_name.as_ptr(), 0);
            class_addMethod(
                vcls,
                sel("isFlipped"),
                view_is_flipped as Imp,
                BOOL_RET_NO_ARGS.as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("acceptsFirstResponder"),
                view_accepts_first_responder as Imp,
                BOOL_RET_NO_ARGS.as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("drawRect:"),
                view_draw_rect as Imp,
                c"v@:{CGRect={CGPoint=dd}{CGSize=dd}}".as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("mouseDown:"),
                view_mouse_down as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("mouseDragged:"),
                view_mouse_dragged as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("mouseMoved:"),
                view_mouse_moved as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("mouseUp:"),
                view_mouse_up as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("scrollWheel:"),
                view_scroll_wheel as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                vcls,
                sel("keyDown:"),
                view_key_down as Imp,
                c"v@:@".as_ptr(),
            );
            objc_registerClassPair(vcls);
        }

        let pop_name = c"LibreGHubPopoverWindow";
        if objc_getClass(pop_name.as_ptr()).is_null() {
            let super_cls = cls("NSWindow");
            let pcls = objc_allocateClassPair(super_cls, pop_name.as_ptr(), 0);
            class_addMethod(
                pcls,
                sel("canBecomeKeyWindow"),
                popover_can_become_key as Imp,
                BOOL_RET_NO_ARGS.as_ptr(),
            );
            objc_registerClassPair(pcls);
        }

        let del_name = c"LibreGHubWindowDelegate";
        if objc_getClass(del_name.as_ptr()).is_null() {
            let super_cls = cls("NSObject");
            let dcls = objc_allocateClassPair(super_cls, del_name.as_ptr(), 0);
            class_addMethod(
                dcls,
                sel("windowShouldClose:"),
                window_should_close as Imp,
                BOOL_RET_ONE_OBJ.as_ptr(),
            );
            class_addMethod(
                dcls,
                sel("windowDidResize:"),
                window_did_resize as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                dcls,
                sel("windowDidResignKey:"),
                window_did_resign_key as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                dcls,
                sel("windowDidMiniaturize:"),
                window_did_miniaturize as Imp,
                c"v@:@".as_ptr(),
            );
            objc_registerClassPair(dcls);
        }

        let tgt_name = c"LibreGHubActionTarget";
        if objc_getClass(tgt_name.as_ptr()).is_null() {
            let super_cls = cls("NSObject");
            let tcls = objc_allocateClassPair(super_cls, tgt_name.as_ptr(), 0);
            class_addMethod(
                tcls,
                sel("onStatusClick:"),
                action_status_click as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                tcls,
                sel("onOpen:"),
                action_menu_open as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                tcls,
                sel("onImport:"),
                action_menu_import as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                tcls,
                sel("onToggleStartup:"),
                action_menu_toggle_startup as Imp,
                c"v@:@".as_ptr(),
            );
            class_addMethod(
                tcls,
                sel("onQuit:"),
                action_menu_quit as Imp,
                c"v@:@".as_ptr(),
            );
            objc_registerClassPair(tcls);
        }
    });
}

// ── Main event loop entry point ─────────────────────────────────────────────

/// Runs the native macOS AppKit window and menu bar tray event loop until `ShellAction::Quit`.
pub(crate) fn run_macos_shell(
    config: ShellConfig,
    callbacks: &mut dyn ShellCallbacks,
) -> Result<(), String> {
    if SHELL_ACTIVE.with(Cell::get) {
        return Err("macOS shell event loop is already running on this thread.".to_string());
    }
    let _pool = AutoreleasePool::new();
    // SAFETY: AppKit shell setup and event pump run exclusively on the calling main thread.
    unsafe {
        ensure_objc_classes_registered();

        let app = msg_0_id(cls("NSApplication"), sel("sharedApplication"));
        let _ = msg_1_bool_i64(
            app,
            sel("setActivationPolicy:"),
            NS_APPLICATION_ACTIVATION_POLICY_REGULAR,
        );
        msg_0_void(app, sel("finishLaunching"));

        let dark_appearance = msg_1_id(
            cls("NSAppearance"),
            sel("appearanceNamed:"),
            NSAppearanceNameDarkAqua,
        );
        if !dark_appearance.is_null() {
            msg_1_void_id(app, sel("setAppearance:"), dark_appearance);
        }

        let main_rect = NSRect::new(
            0.0,
            0.0,
            f64::from(config.default_width.max(config.min_width)),
            f64::from(config.default_height.max(config.min_height)),
        );
        let style = NS_WINDOW_STYLE_MASK_TITLED
            | NS_WINDOW_STYLE_MASK_CLOSABLE
            | NS_WINDOW_STYLE_MASK_MINIATURIZABLE
            | NS_WINDOW_STYLE_MASK_RESIZABLE;
        let main_window = OwnedObjC(msg_4_id_window_init(
            msg_0_id(cls("NSWindow"), sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            main_rect,
            style,
            NS_BACKING_STORE_BUFFERED,
            NO,
        ));
        msg_1_void_id(
            main_window.0,
            sel("setTitle:"),
            ns_string(&config.app_title),
        );
        msg_1_void_size(
            main_window.0,
            sel("setContentMinSize:"),
            NSSize {
                width: f64::from(config.min_width),
                height: f64::from(config.min_height),
            },
        );
        msg_1_void_bool(main_window.0, sel("setAcceptsMouseMovedEvents:"), YES);
        msg_1_void_bool(main_window.0, sel("setReleasedWhenClosed:"), NO);
        if !dark_appearance.is_null() {
            msg_1_void_id(main_window.0, sel("setAppearance:"), dark_appearance);
        }
        msg_0_void(main_window.0, sel("center"));

        let main_view = OwnedObjC(msg_1_id_rect(
            msg_0_id(cls("LibreGHubView"), sel("alloc")),
            sel("initWithFrame:"),
            main_rect,
        ));
        msg_1_void_id(main_window.0, sel("setContentView:"), main_view.0);

        let popover_rect = NSRect::new(
            0.0,
            0.0,
            f64::from(config.popover_width),
            f64::from(config.popover_height),
        );
        let popover_window = OwnedObjC(msg_4_id_window_init(
            msg_0_id(cls("LibreGHubPopoverWindow"), sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            popover_rect,
            NS_WINDOW_STYLE_MASK_BORDERLESS,
            NS_BACKING_STORE_BUFFERED,
            NO,
        ));
        msg_1_void_i64(popover_window.0, sel("setLevel:"), NS_FLOATING_WINDOW_LEVEL);
        msg_1_void_bool(popover_window.0, sel("setReleasedWhenClosed:"), NO);
        if !dark_appearance.is_null() {
            msg_1_void_id(popover_window.0, sel("setAppearance:"), dark_appearance);
        }
        let popover_view = OwnedObjC(msg_1_id_rect(
            msg_0_id(cls("LibreGHubView"), sel("alloc")),
            sel("initWithFrame:"),
            popover_rect,
        ));
        msg_1_void_id(popover_window.0, sel("setContentView:"), popover_view.0);

        let delegate = OwnedObjC(msg_0_id(
            msg_0_id(cls("LibreGHubWindowDelegate"), sel("alloc")),
            sel("init"),
        ));
        msg_1_void_id(main_window.0, sel("setDelegate:"), delegate.0);
        msg_1_void_id(popover_window.0, sel("setDelegate:"), delegate.0);

        let target = OwnedObjC(msg_0_id(
            msg_0_id(cls("LibreGHubActionTarget"), sel("alloc")),
            sel("init"),
        ));

        let status_bar = msg_0_id(cls("NSStatusBar"), sel("systemStatusBar"));
        let status_item = OwnedObjC::retain_raw(msg_1_id_f64(
            status_bar,
            sel("statusItemWithLength:"),
            NS_SQUARE_STATUS_ITEM_LENGTH,
        ));

        let status_menu = OwnedObjC(msg_1_id(
            msg_0_id(cls("NSMenu"), sel("alloc")),
            sel("initWithTitle:"),
            ns_string(&config.app_title),
        ));
        let item_open = OwnedObjC(msg_3_id_menu_item(
            msg_0_id(cls("NSMenuItem"), sel("alloc")),
            sel("initWithTitle:action:keyEquivalent:"),
            ns_string("Open LibreGHub"),
            sel("onOpen:"),
            ns_string(""),
        ));
        msg_1_void_id(item_open.0, sel("setTarget:"), target.0);
        msg_1_void_id(status_menu.0, sel("addItem:"), item_open.0);

        let item_import = OwnedObjC(msg_3_id_menu_item(
            msg_0_id(cls("NSMenuItem"), sel("alloc")),
            sel("initWithTitle:action:keyEquivalent:"),
            ns_string("Import G HUB..."),
            sel("onImport:"),
            ns_string(""),
        ));
        msg_1_void_id(item_import.0, sel("setTarget:"), target.0);
        msg_1_void_id(status_menu.0, sel("addItem:"), item_import.0);

        msg_1_void_id(
            status_menu.0,
            sel("addItem:"),
            msg_0_id(cls("NSMenuItem"), sel("separatorItem")),
        );

        let item_startup = OwnedObjC(msg_3_id_menu_item(
            msg_0_id(cls("NSMenuItem"), sel("alloc")),
            sel("initWithTitle:action:keyEquivalent:"),
            ns_string("Start at Login"),
            sel("onToggleStartup:"),
            ns_string(""),
        ));
        msg_1_void_id(item_startup.0, sel("setTarget:"), target.0);
        msg_1_void_id(status_menu.0, sel("addItem:"), item_startup.0);

        msg_1_void_id(
            status_menu.0,
            sel("addItem:"),
            msg_0_id(cls("NSMenuItem"), sel("separatorItem")),
        );

        let item_quit = OwnedObjC(msg_3_id_menu_item(
            msg_0_id(cls("NSMenuItem"), sel("alloc")),
            sel("initWithTitle:action:keyEquivalent:"),
            ns_string("Quit"),
            sel("onQuit:"),
            ns_string("q"),
        ));
        msg_1_void_id(item_quit.0, sel("setTarget:"), target.0);
        msg_1_void_id(status_menu.0, sel("addItem:"), item_quit.0);

        let button = msg_0_id(status_item.0, sel("button"));
        if !button.is_null() {
            msg_1_void_id(button, sel("setTarget:"), target.0);
            msg_1_void_sel(button, sel("setAction:"), sel("onStatusClick:"));
            let _ = msg_1_i64_u64(
                button,
                sel("sendActionOn:"),
                NS_EVENT_MASK_LEFT_MOUSE_UP | NS_EVENT_MASK_RIGHT_MOUSE_UP,
            );
        }

        // SAFETY: lifetime is erased strictly for the scope of `run_macos_shell`; `_guard` clears
        // `SHELL_STATE` before `callbacks` can be dropped or accessed again.
        let callbacks_ptr: *mut (dyn ShellCallbacks + 'static) =
            transmute(callbacks as *mut (dyn ShellCallbacks + '_));

        let start_minimized = config.start_minimized;
        let mut state = ShellState {
            callbacks: callbacks_ptr,
            main_window: main_window.0,
            main_view: main_view.0,
            popover_window: popover_window.0,
            popover_view: popover_view.0,
            status_item: status_item.0,
            status_menu: status_menu.0,
            startup_menu_item: item_startup.0,
            last_title: config.app_title.clone(),
            last_tooltip: String::new(),
            premul_buf: Vec::new(),
            config,
            running: true,
            in_callback: false,
            queued_events: VecDeque::new(),
        };

        // Erase lifetime strictly within the scope of `_guard` which clears `SHELL_STATE` on exit.
        let state_ptr: *mut ShellState = &mut state;
        SHELL_ACTIVE.with(|a| a.set(true));
        SHELL_STATE.with(|s| *s.borrow_mut() = Some(state_ptr));
        let _guard = ShellStateGuard;

        refresh_tray_badge();
        if !start_minimized {
            msg_1_void_bool(app, sel("activateIgnoringOtherApps:"), YES);
            msg_1_void_id(main_window.0, sel("makeKeyAndOrderFront:"), null_mut());
            msg_1_void_bool(main_view.0, sel("setNeedsDisplay:"), YES);
        }

        let mut last_anim = Instant::now();
        let mut last_fg_poll = Instant::now();
        let mut last_usb_poll = Instant::now();
        let mut last_battery = Instant::now();
        let mut last_reduced_motion_check = Instant::now();
        let mut cached_reduced_motion = query_macos_reduced_motion();
        let mut last_fg_app: Option<String> = None;
        let mut last_usb_sig: Option<String> = query_macos_hid_topology_signature();
        let mut pending_usb_change: Option<(Option<String>, Instant)> = None;

        while with_shell_state(|st| st.running).unwrap_or(false) {
            let _iter_pool = AutoreleasePool::new();
            let ui_visible = with_shell_state(|st| {
                let main_vis = !st.main_window.is_null()
                    && msg_0_bool(st.main_window, sel("isVisible")) == YES
                    && msg_0_bool(st.main_window, sel("isMiniaturized")) == NO;
                let pop_vis = !st.popover_window.is_null()
                    && msg_0_bool(st.popover_window, sel("isVisible")) == YES;
                main_vis || pop_vis
            })
            .unwrap_or(false);
            let wait_secs = if ui_visible && !cached_reduced_motion {
                EVENT_POLL_SECONDS
            } else {
                FOREGROUND_POLL_INTERVAL.as_secs_f64()
            };
            let until = msg_1_id_f64(
                cls("NSDate"),
                sel("dateWithTimeIntervalSinceNow:"),
                wait_secs,
            );
            let event = msg_4_id_next_event(
                app,
                sel("nextEventMatchingMask:untilDate:inMode:dequeue:"),
                NS_EVENT_MASK_ANY,
                until,
                NSDefaultRunLoopMode,
                YES,
            );
            if !event.is_null() {
                msg_1_void_id(app, sel("sendEvent:"), event);
                msg_0_void(app, sel("updateWindows"));
            }

            let now = Instant::now();
            if now.duration_since(last_reduced_motion_check) >= Duration::from_secs(1) {
                last_reduced_motion_check = now;
                cached_reduced_motion = query_macos_reduced_motion();
            }
            if with_shell_state(|st| st.running).unwrap_or(false)
                && ui_visible
                && !cached_reduced_motion
                && now.duration_since(last_anim) >= ANIMATION_INTERVAL
            {
                last_anim = now;
                dispatch_event(ShellEvent::TimerTick);
            }
            if with_shell_state(|st| st.running).unwrap_or(false)
                && now.duration_since(last_fg_poll) >= FOREGROUND_POLL_INTERVAL
            {
                last_fg_poll = now;
                let fg = query_frontmost_app();
                if fg != last_fg_app {
                    last_fg_app = fg.clone();
                    dispatch_event(ShellEvent::ForegroundAppChanged { process_name: fg });
                }
            }
            if with_shell_state(|st| st.running).unwrap_or(false)
                && now.duration_since(last_usb_poll) >= USB_TOPOLOGY_POLL_INTERVAL
            {
                last_usb_poll = now;
                let current_sig = query_macos_hid_topology_signature();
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
            if with_shell_state(|st| st.running).unwrap_or(false) {
                if let Some((ref sig, changed_at)) = pending_usb_change {
                    if now.duration_since(changed_at) >= USB_TOPOLOGY_DEBOUNCE {
                        last_usb_sig = sig.clone();
                        pending_usb_change = None;
                        dispatch_event(ShellEvent::UsbTopologyChanged);
                    }
                }
            }
            if with_shell_state(|st| st.running).unwrap_or(false)
                && now.duration_since(last_battery) >= BATTERY_REFRESH_INTERVAL
            {
                last_battery = now;
                dispatch_event(ShellEvent::BatteryRefreshTick);
            }
        }

        msg_1_void_id(main_window.0, sel("setDelegate:"), null_mut());
        msg_1_void_id(popover_window.0, sel("setDelegate:"), null_mut());
        if !button.is_null() {
            msg_1_void_id(button, sel("setTarget:"), null_mut());
            msg_1_void_sel(button, sel("setAction:"), null_mut());
        }
        for item in [item_open.0, item_import.0, item_startup.0, item_quit.0] {
            msg_1_void_id(item, sel("setTarget:"), null_mut());
            msg_1_void_sel(item, sel("setAction:"), null_mut());
        }
        drop(_guard);

        msg_1_void_id(status_bar, sel("removeStatusItem:"), status_item.0);
        msg_1_void_id(popover_window.0, sel("orderOut:"), null_mut());
        msg_1_void_id(main_window.0, sel("orderOut:"), null_mut());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        map_macos_key_to_vk, MAC_KEY_BACKSPACE, MAC_KEY_DOWN, MAC_KEY_ESCAPE, MAC_KEY_KEYPAD_ENTER,
        MAC_KEY_LEFT, MAC_KEY_RETURN, MAC_KEY_RIGHT, MAC_KEY_UP, VK_B, VK_BACK, VK_DOWN, VK_ESCAPE,
        VK_K, VK_LEFT, VK_OEM_2, VK_OEM_COMMA, VK_RETURN, VK_RIGHT, VK_UP,
    };

    #[test]
    fn macos_key_mapping_avoids_raw_keycode_vk_collisions() {
        assert_eq!(map_macos_key_to_vk(8, Some("c")), None);
        assert_eq!(map_macos_key_to_vk(13, Some("w")), None);
        assert_eq!(map_macos_key_to_vk(27, Some("-")), None);
        assert_eq!(map_macos_key_to_vk(37, Some("l")), None);
        assert_eq!(map_macos_key_to_vk(0, None), None);
    }

    #[test]
    fn macos_key_mapping_maps_special_keys_and_keypad_enter() {
        assert_eq!(map_macos_key_to_vk(MAC_KEY_ESCAPE, None), Some(VK_ESCAPE));
        assert_eq!(map_macos_key_to_vk(MAC_KEY_RETURN, None), Some(VK_RETURN));
        assert_eq!(
            map_macos_key_to_vk(MAC_KEY_KEYPAD_ENTER, None),
            Some(VK_RETURN)
        );
        assert_eq!(map_macos_key_to_vk(MAC_KEY_BACKSPACE, None), Some(VK_BACK));
        assert_eq!(map_macos_key_to_vk(MAC_KEY_LEFT, None), Some(VK_LEFT));
        assert_eq!(map_macos_key_to_vk(MAC_KEY_UP, None), Some(VK_UP));
        assert_eq!(map_macos_key_to_vk(MAC_KEY_RIGHT, None), Some(VK_RIGHT));
        assert_eq!(map_macos_key_to_vk(MAC_KEY_DOWN, None), Some(VK_DOWN));
    }

    #[test]
    fn macos_key_mapping_uses_characters_ignoring_modifiers_for_azerty_shortcuts() {
        assert_eq!(map_macos_key_to_vk(46, Some(",")), Some(VK_OEM_COMMA));
        assert_eq!(map_macos_key_to_vk(47, Some("/")), Some(VK_OEM_2));
        assert_eq!(map_macos_key_to_vk(11, Some("B")), Some(VK_B));
        assert_eq!(map_macos_key_to_vk(40, Some("k")), Some(VK_K));
        assert_eq!(map_macos_key_to_vk(43, Some(";")), None);
        assert_eq!(map_macos_key_to_vk(44, Some("=")), None);
    }
}
