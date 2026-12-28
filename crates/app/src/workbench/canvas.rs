//! Pure-Rust anti-aliased 2D software canvas and text-command collector.

use core_designsystem::ColorToken;
use win32_shell::{FrameBuffer, ShellColor, ShellRect, TextAlign, TextDrawCmd};

/// Converts a design-system [`ColorToken`] into a [`ShellColor`].
#[must_use]
pub const fn to_shell_color(token: ColorToken) -> ShellColor {
    ShellColor::rgba(token.r, token.g, token.b, token.a)
}

/// Converts a domain RGB color into an opaque [`ShellColor`].
#[must_use]
pub const fn rgb_to_shell(r: u8, g: u8, b: u8) -> ShellColor {
    ShellColor::rgb(r, g, b)
}

/// Anti-aliased RGBA8 canvas paired with native ClearType text draw commands.
pub struct Canvas {
    /// Backing top-down RGBA8 pixel buffer.
    pub fb: FrameBuffer,
    /// Native text overlay commands (drawn via GDI on Windows or vector font in PNG previews).
    pub texts: Vec<TextDrawCmd>,
    clip_stack: Vec<ShellRect>,
}

impl Canvas {
    /// Creates a new canvas cleared to `bg`.
    #[must_use]
    pub fn new(width: u32, height: u32, bg: ShellColor) -> Self {
        let opaque = ShellColor::rgba(bg.r, bg.g, bg.b, 255);
        Self {
            fb: FrameBuffer::new(width, height, opaque),
            texts: Vec::with_capacity(96),
            clip_stack: vec![ShellRect::new(0.0, 0.0, width as f32, height as f32)],
        }
    }

    /// Wraps an existing [`FrameBuffer`] for drawing overlay commands.
    #[must_use]
    pub fn from_framebuffer(fb: FrameBuffer) -> Self {
        let w = fb.width as f32;
        let h = fb.height as f32;
        Self {
            fb,
            texts: Vec::new(),
            clip_stack: vec![ShellRect::new(0.0, 0.0, w, h)],
        }
    }

    /// Returns the active clip rectangle.
    #[must_use]
    pub fn current_clip(&self) -> ShellRect {
        self.clip_stack.last().copied().unwrap_or_else(|| {
            ShellRect::new(0.0, 0.0, self.fb.width as f32, self.fb.height as f32)
        })
    }

    /// Pushes an intersected clip rectangle onto the stack.
    pub fn push_clip(&mut self, rect: ShellRect) {
        let prev = self.current_clip();
        let x0 = prev.x.max(rect.x);
        let y0 = prev.y.max(rect.y);
        let x1 = prev.right().min(rect.right());
        let y1 = prev.bottom().min(rect.bottom());
        self.clip_stack.push(ShellRect::new(
            x0,
            y0,
            (x1 - x0).max(0.0),
            (y1 - y0).max(0.0),
        ));
    }

    /// Pops the top clip rectangle (preserving the root full-canvas clip).
    pub fn pop_clip(&mut self) {
        if self.clip_stack.len() > 1 {
            self.clip_stack.pop();
        }
    }

    /// Blends a single pixel with coverage in `0.0..=1.0`.
    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: ShellColor, coverage: f32) {
        if coverage <= 0.002 {
            return;
        }
        let clip = self.current_clip();
        let fx = x as f32 + 0.5;
        let fy = y as f32 + 0.5;
        if x < 0
            || y < 0
            || x >= self.fb.width as i32
            || y >= self.fb.height as i32
            || fx < clip.x
            || fy < clip.y
            || fx > clip.right()
            || fy > clip.bottom()
        {
            return;
        }
        let alpha = (f32::from(color.a) / 255.0) * coverage.clamp(0.0, 1.0);
        if alpha <= 0.002 {
            return;
        }
        let idx = ((y as usize) * (self.fb.width as usize) + (x as usize)) * 4;
        if idx + 3 >= self.fb.pixels.len() {
            return;
        }
        let inv = 1.0 - alpha;
        let dr = f32::from(self.fb.pixels[idx]);
        let dg = f32::from(self.fb.pixels[idx + 1]);
        let db = f32::from(self.fb.pixels[idx + 2]);
        self.fb.pixels[idx] = (f32::from(color.r) * alpha + dr * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.fb.pixels[idx + 1] = (f32::from(color.g) * alpha + dg * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.fb.pixels[idx + 2] = (f32::from(color.b) * alpha + db * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.fb.pixels[idx + 3] = 255;
    }

    /// Fills an axis-aligned rectangle.
    pub fn fill_rect(&mut self, rect: ShellRect, color: ShellColor) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.a == 0 {
            return;
        }
        let clip = self.current_clip();
        let x0 = rect.x.max(clip.x).floor().max(0.0) as i32;
        let y0 = rect.y.max(clip.y).floor().max(0.0) as i32;
        let x1 = rect
            .right()
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = rect
            .bottom()
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                self.blend_pixel(x, y, color, 1.0);
            }
        }
    }

    /// Fills a vertical linear gradient inside a rounded rectangle.
    pub fn fill_rounded_rect_gradient(
        &mut self,
        rect: ShellRect,
        radius: f32,
        top: ShellColor,
        bottom: ShellColor,
    ) {
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        let clip = self.current_clip();
        let x0 = (rect.x - 1.0).max(clip.x).floor().max(0.0) as i32;
        let y0 = (rect.y - 1.0).max(clip.y).floor().max(0.0) as i32;
        let x1 = (rect.right() + 1.0)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = (rect.bottom() + 1.0)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let t = ((fy - rect.y) / rect.h.max(1.0)).clamp(0.0, 1.0);
            let col = lerp_color(top, bottom, t);
            for x in x0..x1 {
                let fx = x as f32 + 0.5;
                let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, col, cov);
                }
            }
        }
    }

    /// Fills an anti-aliased rounded rectangle.
    pub fn fill_rounded_rect(&mut self, rect: ShellRect, radius: f32, color: ShellColor) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.a == 0 {
            return;
        }
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        if r <= 0.25 {
            self.fill_rect(rect, color);
            return;
        }
        let clip = self.current_clip();
        let x0 = (rect.x - 1.0).max(clip.x).floor().max(0.0) as i32;
        let y0 = (rect.y - 1.0).max(clip.y).floor().max(0.0) as i32;
        let x1 = (rect.right() + 1.0)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = (rect.bottom() + 1.0)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            for x in x0..x1 {
                let fx = x as f32 + 0.5;
                let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    /// Strokes an anti-aliased rounded rectangle border.
    pub fn stroke_rounded_rect(
        &mut self,
        rect: ShellRect,
        radius: f32,
        thickness: f32,
        color: ShellColor,
    ) {
        if rect.w <= 0.0 || rect.h <= 0.0 || thickness <= 0.0 || color.a == 0 {
            return;
        }
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        let half_t = thickness * 0.5;
        let clip = self.current_clip();
        let x0 = (rect.x - thickness).max(clip.x).floor().max(0.0) as i32;
        let y0 = (rect.y - thickness).max(clip.y).floor().max(0.0) as i32;
        let x1 = (rect.right() + thickness)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = (rect.bottom() + thickness)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = (rect.w - thickness) * 0.5 - (r - half_t).max(0.0);
        let hy = (rect.h - thickness) * 0.5 - (r - half_t).max(0.0);
        let inner_r = (r - half_t).max(0.0);

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            for x in x0..x1 {
                let fx = x as f32 + 0.5;
                let d = rounded_rect_sdf(fx - cx, fy - cy, hx.max(0.0), hy.max(0.0), inner_r).abs()
                    - half_t;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    /// Strokes a dashed rounded rectangle (used for the V2 scope notice card).
    pub fn stroke_dashed_rounded_rect(
        &mut self,
        rect: ShellRect,
        radius: f32,
        thickness: f32,
        dash: f32,
        gap: f32,
        color: ShellColor,
    ) {
        let period = (dash + gap).max(2.0);
        let inset = thickness * 0.5;
        let x0 = rect.x + radius;
        let x1 = rect.right() - radius;
        let y0 = rect.y + radius;
        let y1 = rect.bottom() - radius;
        let mut x = x0;
        while x < x1 {
            let seg_end = (x + dash).min(x1);
            self.draw_line(x, rect.y + inset, seg_end, rect.y + inset, thickness, color);
            self.draw_line(
                x,
                rect.bottom() - inset,
                seg_end,
                rect.bottom() - inset,
                thickness,
                color,
            );
            x += period;
        }
        let mut y = y0;
        while y < y1 {
            let seg_end = (y + dash).min(y1);
            self.draw_line(rect.x + inset, y, rect.x + inset, seg_end, thickness, color);
            self.draw_line(
                rect.right() - inset,
                y,
                rect.right() - inset,
                seg_end,
                thickness,
                color,
            );
            y += period;
        }
        let cr = (radius - inset).max(1.0);
        self.stroke_arc(
            x0,
            y0,
            cr,
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
            thickness,
            color,
        );
        self.stroke_arc(
            x1,
            y0,
            cr,
            1.5 * std::f32::consts::PI,
            std::f32::consts::TAU,
            thickness,
            color,
        );
        self.stroke_arc(
            x1,
            y1,
            cr,
            0.0,
            0.5 * std::f32::consts::PI,
            thickness,
            color,
        );
        self.stroke_arc(
            x0,
            y1,
            cr,
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
            thickness,
            color,
        );
    }

    /// Fills an anti-aliased circle.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: ShellColor) {
        if radius <= 0.0 || color.a == 0 {
            return;
        }
        let clip = self.current_clip();
        let x0 = (cx - radius - 1.0).max(clip.x).floor().max(0.0) as i32;
        let y0 = (cy - radius - 1.0).max(clip.y).floor().max(0.0) as i32;
        let x1 = (cx + radius + 1.0)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = (cy + radius + 1.0)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt() - radius;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    /// Strokes an anti-aliased circle outline.
    pub fn stroke_circle(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
        color: ShellColor,
    ) {
        if radius <= 0.0 || thickness <= 0.0 || color.a == 0 {
            return;
        }
        let half_t = thickness * 0.5;
        let clip = self.current_clip();
        let x0 = (cx - radius - thickness).max(clip.x).floor().max(0.0) as i32;
        let y0 = (cy - radius - thickness).max(clip.y).floor().max(0.0) as i32;
        let x1 = (cx + radius + thickness)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = (cy + radius + thickness)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = ((dx * dx + dy * dy).sqrt() - radius).abs() - half_t;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    /// Strokes an anti-aliased circular arc from `start_rad` to `end_rad` (clockwise from +X).
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_rad: f32,
        end_rad: f32,
        thickness: f32,
        color: ShellColor,
    ) {
        if radius <= 0.0 || thickness <= 0.0 || color.a == 0 {
            return;
        }
        let span = (end_rad - start_rad).abs();
        let steps = ((span * radius) / 2.2).ceil().max(8.0) as usize;
        let mut prev_x = cx + start_rad.cos() * radius;
        let mut prev_y = cy + start_rad.sin() * radius;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let angle = start_rad + (end_rad - start_rad) * t;
            let nx = cx + angle.cos() * radius;
            let ny = cy + angle.sin() * radius;
            self.draw_line(prev_x, prev_y, nx, ny, thickness, color);
            prev_x = nx;
            prev_y = ny;
        }
    }

    /// Draws an anti-aliased thick line segment using capsule SDF distance.
    pub fn draw_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        thickness: f32,
        color: ShellColor,
    ) {
        if thickness <= 0.0 || color.a == 0 {
            return;
        }
        let half_t = thickness * 0.5;
        let pad = half_t + 1.0;
        let clip = self.current_clip();
        let min_x = x0.min(x1).sub_pad(pad).max(clip.x).floor().max(0.0) as i32;
        let min_y = y0.min(y1).sub_pad(pad).max(clip.y).floor().max(0.0) as i32;
        let max_x = x0
            .max(x1)
            .add_pad(pad)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let max_y = y0
            .max(y1)
            .add_pad(pad)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;

        let vx = x1 - x0;
        let vy = y1 - y0;
        let len_sq = vx * vx + vy * vy;

        for y in min_y..max_y {
            let py = y as f32 + 0.5;
            for x in min_x..max_x {
                let px = x as f32 + 0.5;
                let t = if len_sq <= 1e-4 {
                    0.0
                } else {
                    (((px - x0) * vx + (py - y0) * vy) / len_sq).clamp(0.0, 1.0)
                };
                let dx = px - (x0 + vx * t);
                let dy = py - (y0 + vy * t);
                let d = (dx * dx + dy * dy).sqrt() - half_t;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    /// Fills a soft radial glow spot centered at `(cx, cy)`.
    pub fn fill_radial_glow(&mut self, cx: f32, cy: f32, radius: f32, color: ShellColor) {
        if radius <= 1.0 || color.a == 0 {
            return;
        }
        let clip = self.current_clip();
        let x0 = (cx - radius).max(clip.x).floor().max(0.0) as i32;
        let y0 = (cy - radius).max(clip.y).floor().max(0.0) as i32;
        let x1 = (cx + radius)
            .min(clip.right())
            .ceil()
            .min(self.fb.width as f32) as i32;
        let y1 = (cy + radius)
            .min(clip.bottom())
            .ceil()
            .min(self.fb.height as f32) as i32;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < radius {
                    let t = 1.0 - dist / radius;
                    let falloff = t * t;
                    self.blend_pixel(x, y, color, falloff);
                }
            }
        }
    }

    /// Draws the subtle 24 px engineering grid across `rect`.
    pub fn draw_grid(&mut self, rect: ShellRect, pitch: f32, color: ShellColor) {
        if pitch < 4.0 {
            return;
        }
        self.push_clip(rect);
        let mut x = rect.x;
        while x < rect.right() {
            self.fill_rect(ShellRect::new(x, rect.y, 1.0, rect.h), color);
            x += pitch;
        }
        let mut y = rect.y;
        while y < rect.bottom() {
            self.fill_rect(ShellRect::new(rect.x, y, rect.w, 1.0), color);
            y += pitch;
        }
        self.pop_clip();
    }

    /// Fills a single-pixel border line along the top or bottom of `rect`.
    pub fn draw_hline(&mut self, x: f32, y: f32, w: f32, color: ShellColor) {
        self.fill_rect(ShellRect::new(x, y, w, 1.0), color);
    }

    /// Fills a single-pixel vertical divider line.
    pub fn draw_vline(&mut self, x: f32, y: f32, h: f32, color: ShellColor) {
        self.fill_rect(ShellRect::new(x, y, 1.0, h), color);
    }

    /// Queues a single-line or wrapped text command clipped to the active clip rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        rect: ShellRect,
        text: impl Into<String>,
        size_px: f32,
        weight: u16,
        monospace: bool,
        color: ShellColor,
        align: TextAlign,
        wrap: bool,
    ) {
        self.queue_text(
            rect, text, size_px, weight, monospace, color, align, wrap, false,
        );
    }

    /// Queues a single-line text command with ellipsis disabled (for scaled diagram legends).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_no_ellipsis(
        &mut self,
        rect: ShellRect,
        text: impl Into<String>,
        size_px: f32,
        weight: u16,
        monospace: bool,
        color: ShellColor,
        align: TextAlign,
    ) {
        self.queue_text(
            rect, text, size_px, weight, monospace, color, align, false, true,
        );
    }

    /// Queues a single-line UI sans status/numeric text command with `DT_END_ELLIPSIS` disabled.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_numeric_text(
        &mut self,
        rect: ShellRect,
        text: impl Into<String>,
        size_px: f32,
        weight: u16,
        color: ShellColor,
        align: TextAlign,
    ) {
        self.queue_text(
            rect, text, size_px, weight, false, color, align, false, true,
        );
    }

    /// Queues a single-line monospace numeric readout command with `DT_END_ELLIPSIS` disabled.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_mono_numeric_text(
        &mut self,
        rect: ShellRect,
        text: impl Into<String>,
        size_px: f32,
        weight: u16,
        color: ShellColor,
        align: TextAlign,
    ) {
        self.queue_text(rect, text, size_px, weight, true, color, align, false, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn queue_text(
        &mut self,
        rect: ShellRect,
        text: impl Into<String>,
        size_px: f32,
        weight: u16,
        monospace: bool,
        color: ShellColor,
        align: TextAlign,
        wrap: bool,
        no_ellipsis: bool,
    ) {
        let clip = self.current_clip();
        if rect.right() <= clip.x
            || rect.x >= clip.right()
            || rect.bottom() <= clip.y
            || rect.y >= clip.bottom()
        {
            return;
        }
        if rect.y < clip.y - 2.0 || rect.bottom() > clip.bottom() + 2.0 {
            return;
        }
        let clipped_x = rect.x.max(clip.x);
        let clipped_r = rect.right().min(clip.right());
        let clipped_rect =
            ShellRect::new(clipped_x, rect.y, (clipped_r - clipped_x).max(0.0), rect.h);
        if clipped_rect.w <= 1.0 {
            return;
        }
        self.texts.push(TextDrawCmd {
            rect: clipped_rect,
            text: text.into(),
            size_px,
            weight,
            monospace,
            color,
            align,
            wrap,
            no_ellipsis,
        });
    }

    /// Draws the rounded cyan-to-slate `L` LibreGHub app mark inside `rect`.
    pub fn draw_app_mark(&mut self, rect: ShellRect, scale: f32) {
        let radius = 5.0 * scale;
        self.fill_rounded_rect_gradient(
            rect,
            radius,
            ShellColor::rgb(56, 189, 248),
            ShellColor::rgb(14, 165, 233),
        );
        let ink = ShellColor::rgb(7, 19, 26);
        let lw = (rect.w * 0.16).max(1.5);
        let x = rect.x + rect.w * 0.30;
        let top = rect.y + rect.h * 0.22;
        let bottom = rect.y + rect.h * 0.78;
        self.fill_rect(ShellRect::new(x, top, lw, bottom - top), ink);
        self.fill_rect(ShellRect::new(x, bottom - lw, rect.w * 0.44, lw), ink);
    }
}

trait F32Pad {
    fn sub_pad(self, p: f32) -> f32;
    fn add_pad(self, p: f32) -> f32;
}

impl F32Pad for f32 {
    #[inline]
    fn sub_pad(self, p: f32) -> f32 {
        self - p
    }
    #[inline]
    fn add_pad(self, p: f32) -> f32 {
        self + p
    }
}

#[inline]
fn rounded_rect_sdf(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = px.abs() - hx;
    let qy = py.abs() - hy;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

#[inline]
fn lerp_color(a: ShellColor, b: ShellColor, t: f32) -> ShellColor {
    let inv = 1.0 - t;
    ShellColor::rgba(
        (f32::from(a.r) * inv + f32::from(b.r) * t).round() as u8,
        (f32::from(a.g) * inv + f32::from(b.g) * t).round() as u8,
        (f32::from(a.b) * inv + f32::from(b.b) * t).round() as u8,
        (f32::from(a.a) * inv + f32::from(b.a) * t).round() as u8,
    )
}
