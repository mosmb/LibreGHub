//! Safe cross-platform types shared between the Win32 shell and the Workbench renderer.

/// Straight-alpha RGBA color byte tuple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShellColor {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
    /// Alpha channel (`0..=255`).
    pub a: u8,
}

impl ShellColor {
    /// Creates an opaque RGB color (`a = 255`).
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates an RGBA color.
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Returns the color with a replaced alpha channel.
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a,
        }
    }
}

/// Logical/device pixel rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShellRect {
    /// Left coordinate.
    pub x: f32,
    /// Top coordinate.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl ShellRect {
    /// Constructs a new rectangle.
    #[must_use]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Returns `true` when `(px, py)` lies within the rectangle bounds.
    #[must_use]
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    /// Returns a rectangle inset equally on all sides.
    #[must_use]
    pub fn inset(self, amount: f32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w: (self.w - amount * 2.0).max(0.0),
            h: (self.h - amount * 2.0).max(0.0),
        }
    }

    /// Right edge (`x + w`).
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    /// Bottom edge (`y + h`).
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
}

/// Horizontal text alignment within a [`TextDrawCmd`] bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    /// Left-aligned text.
    #[default]
    Left,
    /// Horizontally centered text.
    Center,
    /// Right-aligned text.
    Right,
}

/// Native text draw command overlaid via ClearType GDI on Windows or raster font in previews.
#[derive(Debug, Clone, PartialEq)]
pub struct TextDrawCmd {
    /// Bounding rectangle in physical framebuffer pixels.
    pub rect: ShellRect,
    /// UTF-8 string to draw.
    pub text: String,
    /// Font pixel height in physical framebuffer pixels.
    pub size_px: f32,
    /// Font weight (`400`, `500`, `600`, `700`).
    pub weight: u16,
    /// Whether to select monospace (`Consolas`) instead of UI sans (`Segoe UI`).
    pub monospace: bool,
    /// Text foreground color.
    pub color: ShellColor,
    /// Horizontal alignment inside `rect`.
    pub align: TextAlign,
    /// Whether to word-wrap inside `rect` instead of vertically centering a single line.
    pub wrap: bool,
    /// Whether to disable `DT_END_ELLIPSIS` so numeric readouts are never truncated with `...`.
    pub no_ellipsis: bool,
}

/// Top-down 32-bit straight-alpha RGBA framebuffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBuffer {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Tightly packed RGBA8 pixel buffer (`width * height * 4` bytes).
    pub pixels: Vec<u8>,
}

impl FrameBuffer {
    /// Allocates a new framebuffer filled with `clear`.
    #[must_use]
    pub fn new(width: u32, height: u32, clear: ShellColor) -> Self {
        let len = Self::byte_len(width, height);
        let mut pixels = vec![0u8; len];
        fill_rgba_bytes(&mut pixels, clear);
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Creates an empty zero-capacity framebuffer for lazy allocation or reuse.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        }
    }

    /// Clears the entire framebuffer to `clear` without reallocating.
    pub fn clear(&mut self, clear: ShellColor) {
        let needed = Self::byte_len(self.width, self.height);
        if self.pixels.len() != needed {
            self.pixels.resize(needed, 0);
        }
        fill_rgba_bytes(&mut self.pixels, clear);
    }

    /// Resizes the framebuffer to `width x height` and clears it to `clear`, reusing capacity.
    pub fn clear_and_resize(&mut self, width: u32, height: u32, clear: ShellColor) {
        self.width = width;
        self.height = height;
        let needed = Self::byte_len(width, height);
        self.pixels.resize(needed, 0);
        fill_rgba_bytes(&mut self.pixels, clear);
    }

    /// Releases the backing pixel allocation (e.g. when hidden/minimized to the system tray).
    pub fn release(&mut self) {
        self.width = 0;
        self.height = 0;
        self.pixels.clear();
        self.pixels.shrink_to_fit();
    }

    /// Converts RGBA8 pixels in-place into a caller-provided BGRA8 slice for Win32 DIB blitting.
    pub fn copy_to_bgra(&self, dst: &mut [u8]) {
        for (src_px, dst_px) in self.pixels.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = 255;
        }
    }

    #[inline]
    fn byte_len(width: u32, height: u32) -> usize {
        usize::try_from(width)
            .unwrap_or(0)
            .saturating_mul(usize::try_from(height).unwrap_or(0))
            .saturating_mul(4)
    }
}

fn fill_rgba_bytes(pixels: &mut [u8], clear: ShellColor) {
    if pixels.is_empty() {
        return;
    }
    let pattern = [clear.r, clear.g, clear.b, clear.a];
    if pattern[0] == pattern[1] && pattern[1] == pattern[2] && pattern[2] == pattern[3] {
        pixels.fill(pattern[0]);
        return;
    }
    const TILE_BYTES: usize = 256;
    let mut tile = [0u8; TILE_BYTES];
    for chunk in tile.chunks_exact_mut(4) {
        chunk.copy_from_slice(&pattern);
    }
    let mut iter = pixels.chunks_exact_mut(TILE_BYTES);
    for dst in &mut iter {
        dst.copy_from_slice(&tile);
    }
    let rem = iter.into_remainder();
    let rem_len = rem.len();
    if rem_len > 0 {
        rem.copy_from_slice(&tile[..rem_len]);
    }
}

/// Complete rendered frame combining raster graphics and text overlay commands.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedFrame {
    /// Rasterized RGBA8 background, schematics, borders, controls, and icons.
    pub framebuffer: FrameBuffer,
    /// Text draw commands positioned in framebuffer pixel coordinates.
    pub texts: Vec<TextDrawCmd>,
    /// Window title text.
    pub title: String,
}

/// Target window owned by the native shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    /// Primary Workbench desktop window.
    Main,
    /// Compact taskbar-anchored System Tray popover.
    TrayPopover,
}

/// Dynamic System Tray badge state supplied by the application controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayBadgeState {
    /// Active wireless battery percentage (`0..=100`), or `None` when no battery reading exists.
    pub battery_percent: Option<u8>,
    /// Whether the active device is currently charging.
    pub is_charging: bool,
    /// Whether the shell should show the amber read-only safety indicator.
    pub is_read_only: bool,
    /// Accent color used for the battery progress bar or fallback emblem.
    pub accent_color: ShellColor,
    /// Tooltip text displayed on hover over the tray icon.
    pub tooltip: String,
}

impl Default for TrayBadgeState {
    fn default() -> Self {
        Self {
            battery_percent: None,
            is_charging: false,
            is_read_only: false,
            accent_color: ShellColor::rgb(56, 189, 248),
            tooltip: "LibreGHub".to_string(),
        }
    }
}

/// Input and lifecycle events forwarded from the OS shell into the controller.
#[derive(Debug, Clone, PartialEq)]
pub enum ShellEvent {
    /// Primary pointer button pressed inside `window` (physical pixels).
    PointerDown {
        /// Window receiving the event.
        window: WindowKind,
        /// Physical X coordinate.
        x: f32,
        /// Physical Y coordinate.
        y: f32,
    },
    /// Pointer moved inside `window` (physical pixels).
    PointerMove {
        /// Window receiving the event.
        window: WindowKind,
        /// Physical X coordinate.
        x: f32,
        /// Physical Y coordinate.
        y: f32,
    },
    /// Primary pointer button released inside `window` (physical pixels).
    PointerUp {
        /// Window receiving the event.
        window: WindowKind,
        /// Physical X coordinate.
        x: f32,
        /// Physical Y coordinate.
        y: f32,
    },
    /// Mouse wheel scrolled vertically.
    Wheel {
        /// Window receiving the event.
        window: WindowKind,
        /// Physical X coordinate of the cursor in client space.
        x: f32,
        /// Physical Y coordinate of the cursor in client space.
        y: f32,
        /// Positive scrolls up, negative scrolls down (logical pixels).
        delta_y: f32,
    },
    /// Keyboard virtual key pressed (`VK_ESCAPE = 0x1B`, etc.).
    KeyDown {
        /// Win32 virtual-key code.
        vk: u32,
        /// Whether Control (or Command on macOS) was held.
        ctrl: bool,
    },
    /// Printable character entered via keyboard text input.
    TextInput {
        /// Decoded Unicode scalar value.
        ch: char,
    },
    /// Main window client area resized (physical pixels).
    Resize {
        /// New client width.
        width: u32,
        /// New client height.
        height: u32,
    },
    /// Left-click on the notification area icon.
    TrayLeftClick,
    /// Context menu item: `Open LibreGHub`.
    TrayMenuOpen,
    /// Context menu item: `Import G HUB...`.
    TrayMenuImport,
    /// Context menu item: `Quit`.
    TrayMenuQuit,
    /// User clicked the main window close button.
    WindowClose,
    /// Periodic animation timer tick (suppressed when reduced motion is active).
    TimerTick,
    /// Tray popover lost keyboard focus.
    FocusLostPopover,
    /// Foreground application process basename changed (`None` if inaccessible or unavailable).
    ForegroundAppChanged {
        /// Normalized lowercase executable basename (e.g. `game.exe`).
        process_name: Option<String>,
    },
    /// Debounced USB HID device topology change notification arrived.
    UsbTopologyChanged,
    /// Periodic 60-second battery refresh timer fired.
    BatteryRefreshTick,
    /// Context menu item: `Start with Windows`.
    TrayMenuToggleStartup,
}

/// Action requested by the controller in response to a [`ShellEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellAction {
    /// No shell action needed.
    None,
    /// Repaint visible window(s).
    Redraw,
    /// Show and focus the main window and repaint.
    ShowMain,
    /// Hide the main window to the System Tray.
    HideMain,
    /// Toggle visibility of the taskbar-anchored System Tray popover.
    TogglePopover,
    /// Hide the System Tray popover if open.
    HidePopover,
    /// Open native OS file dialog and pass the chosen path back to [`ShellCallbacks::file_selected`].
    OpenFilePicker,
    /// Cleanly exit the event loop and remove the tray icon.
    Quit,
}

/// Live OS metrics queried by the shell for rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostMetrics {
    /// Current process working-set memory in MiB, when available.
    pub memory_mb: Option<f32>,
    /// True when client area animations are disabled in OS accessibility settings.
    pub reduced_motion: bool,
    /// Monitor DPI scale factor (`1.0` = 96 DPI, `2.0` = 192 DPI).
    pub dpi_scale: f32,
}

impl Default for HostMetrics {
    fn default() -> Self {
        Self {
            memory_mb: None,
            reduced_motion: false,
            dpi_scale: 1.0,
        }
    }
}

/// Window creation parameters (logical 96-DPI pixels).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellConfig {
    /// Main window title and tray tooltip.
    pub app_title: String,
    /// Default main window client width (`1040`).
    pub default_width: u32,
    /// Default main window client height (`680`).
    pub default_height: u32,
    /// Minimum main window client width (`840`).
    pub min_width: u32,
    /// Minimum main window client height (`560`).
    pub min_height: u32,
    /// Fixed tray popover logical width (`352`).
    pub popover_width: u32,
    /// Fixed tray popover logical height (`340`).
    pub popover_height: u32,
    /// Start hidden in the System Tray without showing the main window.
    pub start_minimized: bool,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            app_title: "LibreGHub".to_string(),
            default_width: 1040,
            default_height: 680,
            min_width: 840,
            min_height: 560,
            popover_width: 352,
            popover_height: 360,
            start_minimized: false,
        }
    }
}

/// Application callback interface driven by the native OS event loop.
pub trait ShellCallbacks {
    /// Renders the main Workbench window into a framebuffer + text command list.
    fn render_main(&mut self, width: u32, height: u32, metrics: HostMetrics) -> RenderedFrame;

    /// Renders the compact System Tray popover into a framebuffer + text command list.
    fn render_popover(&mut self, width: u32, height: u32, metrics: HostMetrics) -> RenderedFrame;

    /// Handles a forwarded OS input or lifecycle event.
    fn handle_event(&mut self, event: ShellEvent) -> ShellAction;

    /// Called after the native file picker returns a selected path (`None` if cancelled).
    fn file_selected(&mut self, path: Option<String>) -> ShellAction;

    /// Returns desired popover height in logical pixels based on current connected device count.
    fn desired_popover_height(&self) -> u32 {
        360
    }

    /// Returns the desired System Tray icon badge state and hover tooltip.
    fn tray_badge_state(&self) -> TrayBadgeState {
        TrayBadgeState::default()
    }

    /// Returns whether launch-at-login (`Start with Windows`) is currently enabled.
    fn startup_enabled(&self) -> bool {
        false
    }
}
