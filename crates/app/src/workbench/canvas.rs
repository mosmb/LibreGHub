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

    /// Reuses an existing [`FrameBuffer`] allocation cleared to opaque `bg`.
    #[must_use]
    pub fn reuse(mut fb: FrameBuffer, bg: ShellColor) -> Self {
        let opaque = ShellColor::rgba(bg.r, bg.g, bg.b, 255);
        fb.clear(opaque);
        let w = fb.width as f32;
        let h = fb.height as f32;
        Self {
            fb,
            texts: Vec::with_capacity(96),
            clip_stack: vec![ShellRect::new(0.0, 0.0, w, h)],
        }
    }

    /// Reuses an existing [`FrameBuffer`] allocation resized to `width x height` and cleared to opaque `bg`.
    #[must_use]
    pub fn reuse_resized(mut fb: FrameBuffer, width: u32, height: u32, bg: ShellColor) -> Self {
        let opaque = ShellColor::rgba(bg.r, bg.g, bg.b, 255);
        fb.clear_and_resize(width, height, opaque);
        Self {
            fb,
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

    #[inline]
    fn clip_i32_bounds(
        &self,
        x_min: f32,
        y_min: f32,
        x_max: f32,
        y_max: f32,
    ) -> (i32, i32, i32, i32) {
        let clip = self.current_clip();
        let cx0 = x_min.max(clip.x);
        let cy0 = y_min.max(clip.y);
        let cx1 = x_max.min(clip.right());
        let cy1 = y_max.min(clip.bottom());
        let ix0 = (cx0 - 0.5).ceil().max(0.0) as i32;
        let iy0 = (cy0 - 0.5).ceil().max(0.0) as i32;
        let ix1 = (cx1 - 0.5)
            .floor()
            .add_pad(1.0)
            .min(self.fb.width as f32)
            .max(0.0) as i32;
        let iy1 = (cy1 - 0.5)
            .floor()
            .add_pad(1.0)
            .min(self.fb.height as f32)
            .max(0.0) as i32;
        (ix0, iy0, ix1, iy1)
    }

    #[inline]
    fn blend_pixel_unchecked(&mut self, x: usize, y: usize, color: ShellColor, alpha: u32) {
        if alpha == 0 {
            return;
        }
        let idx = (y * (self.fb.width as usize) + x) * 4;
        let px = &mut self.fb.pixels[idx..idx + 4];
        if alpha == 255 {
            px[0] = color.r;
            px[1] = color.g;
            px[2] = color.b;
            px[3] = 255;
            return;
        }
        let inv = 255 - alpha;
        px[0] = div255_round(u32::from(color.r) * alpha + u32::from(px[0]) * inv);
        px[1] = div255_round(u32::from(color.g) * alpha + u32::from(px[1]) * inv);
        px[2] = div255_round(u32::from(color.b) * alpha + u32::from(px[2]) * inv);
        px[3] = 255;
    }

    #[inline]
    fn fill_span_alpha(&mut self, y: usize, x0: usize, x1: usize, color: ShellColor, alpha: u32) {
        if x0 >= x1 || alpha == 0 {
            return;
        }
        let w = self.fb.width as usize;
        let start = (y * w + x0) * 4;
        let end = (y * w + x1) * 4;
        let span = &mut self.fb.pixels[start..end];
        if alpha == 255 {
            let pattern = [color.r, color.g, color.b, 255];
            if pattern[0] == pattern[1] && pattern[1] == pattern[2] && pattern[2] == 255 {
                span.fill(255);
                return;
            }
            const TILE_BYTES: usize = 128;
            if span.len() >= TILE_BYTES {
                let mut tile = [0u8; TILE_BYTES];
                for chunk in tile.chunks_exact_mut(4) {
                    chunk.copy_from_slice(&pattern);
                }
                let mut iter = span.chunks_exact_mut(TILE_BYTES);
                for dst in &mut iter {
                    dst.copy_from_slice(&tile);
                }
                let rem = iter.into_remainder();
                let rem_len = rem.len();
                if rem_len > 0 {
                    rem.copy_from_slice(&tile[..rem_len]);
                }
            } else {
                for px in span.chunks_exact_mut(4) {
                    px.copy_from_slice(&pattern);
                }
            }
            return;
        }
        let sr = u32::from(color.r) * alpha;
        let sg = u32::from(color.g) * alpha;
        let sb = u32::from(color.b) * alpha;
        let inv = 255 - alpha;
        for px in span.chunks_exact_mut(4) {
            px[0] = div255_round(sr + u32::from(px[0]) * inv);
            px[1] = div255_round(sg + u32::from(px[1]) * inv);
            px[2] = div255_round(sb + u32::from(px[2]) * inv);
            px[3] = 255;
        }
    }

    /// Blends a single pixel with coverage in `0.0..=1.0`.
    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: ShellColor, coverage: f32) {
        if coverage <= 0.002 || x < 0 || y < 0 {
            return;
        }
        let clip = self.current_clip();
        let fx = x as f32 + 0.5;
        let fy = y as f32 + 0.5;
        if x >= self.fb.width as i32
            || y >= self.fb.height as i32
            || fx < clip.x
            || fy < clip.y
            || fx > clip.right()
            || fy > clip.bottom()
        {
            return;
        }
        let cov_u32 = (coverage.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let alpha = div255_u32(u32::from(color.a) * cov_u32);
        if alpha == 0 {
            return;
        }
        let idx = ((y as usize) * (self.fb.width as usize) + (x as usize)) * 4;
        if idx + 3 >= self.fb.pixels.len() {
            return;
        }
        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
    }

    /// Fills an axis-aligned rectangle.
    pub fn fill_rect(&mut self, rect: ShellRect, color: ShellColor) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.a == 0 {
            return;
        }
        let (x0, y0, x1, y1) = self.clip_i32_bounds(rect.x, rect.y, rect.right(), rect.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let alpha = u32::from(color.a);
        let ux0 = x0 as usize;
        let ux1 = x1 as usize;
        for y in (y0 as usize)..(y1 as usize) {
            self.fill_span_alpha(y, ux0, ux1, color, alpha);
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
        let (x0, y0, x1, y1) = self.clip_i32_bounds(
            rect.x - 1.0,
            rect.y - 1.0,
            rect.right() + 1.0,
            rect.bottom() + 1.0,
        );
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;
        let inv_h = 1.0 / rect.h.max(1.0);
        let inner_x0 = (cx - hx).ceil().max(x0 as f32).min(x1 as f32) as i32;
        let inner_x1 = (cx + hx).floor().max(inner_x0 as f32).min(x1 as f32) as i32;
        let mid_x0 = rect.x.ceil().max(x0 as f32).min(x1 as f32) as i32;
        let mid_x1 = rect.right().floor().max(mid_x0 as f32).min(x1 as f32) as i32;

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let t = ((fy - rect.y) * inv_h).clamp(0.0, 1.0);
            let col = lerp_color(top, bottom, t);
            let col_a = u32::from(col.a);
            if col_a == 0 {
                continue;
            }
            let dy = (fy - cy).abs();
            let qy = dy - hy;
            if qy <= 0.0 {
                let row_alpha = coverage_alpha(0.5 - (qy - r), col_a);
                for x in x0..mid_x0 {
                    let fx = x as f32 + 0.5;
                    let d = ((fx - cx).abs() - hx).max(qy) - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, col, alpha);
                    }
                }
                self.fill_span_alpha(y as usize, mid_x0 as usize, mid_x1 as usize, col, row_alpha);
                for x in mid_x1..x1 {
                    let fx = x as f32 + 0.5;
                    let d = ((fx - cx).abs() - hx).max(qy) - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, col, alpha);
                    }
                }
            } else {
                let mid_alpha = coverage_alpha(0.5 - (qy - r), col_a);
                self.fill_span_alpha(
                    y as usize,
                    inner_x0 as usize,
                    inner_x1 as usize,
                    col,
                    mid_alpha,
                );
                let qy_sq = qy * qy;
                for x in x0..inner_x0 {
                    let qx = (x as f32 + 0.5 - cx).abs() - hx;
                    let d = (qx.max(0.0).powi(2) + qy_sq).sqrt() - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, col, alpha);
                    }
                }
                for x in inner_x1..x1 {
                    let qx = (x as f32 + 0.5 - cx).abs() - hx;
                    let d = (qx.max(0.0).powi(2) + qy_sq).sqrt() - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, col, alpha);
                    }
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
        let (x0, y0, x1, y1) = self.clip_i32_bounds(
            rect.x - 1.0,
            rect.y - 1.0,
            rect.right() + 1.0,
            rect.bottom() + 1.0,
        );
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;
        let col_a = u32::from(color.a);
        let inner_x0 = (cx - hx).ceil().max(x0 as f32).min(x1 as f32) as i32;
        let inner_x1 = (cx + hx).floor().max(inner_x0 as f32).min(x1 as f32) as i32;
        let mid_x0 = rect.x.ceil().max(x0 as f32).min(x1 as f32) as i32;
        let mid_x1 = rect.right().floor().max(mid_x0 as f32).min(x1 as f32) as i32;

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let qy = (fy - cy).abs() - hy;
            if qy <= 0.0 {
                let row_alpha = coverage_alpha(0.5 - (qy - r), col_a);
                for x in x0..mid_x0 {
                    let d = ((x as f32 + 0.5 - cx).abs() - hx).max(qy) - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
                }
                self.fill_span_alpha(
                    y as usize,
                    mid_x0 as usize,
                    mid_x1 as usize,
                    color,
                    row_alpha,
                );
                for x in mid_x1..x1 {
                    let d = ((x as f32 + 0.5 - cx).abs() - hx).max(qy) - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
                }
            } else {
                let mid_alpha = coverage_alpha(0.5 - (qy - r), col_a);
                self.fill_span_alpha(
                    y as usize,
                    inner_x0 as usize,
                    inner_x1 as usize,
                    color,
                    mid_alpha,
                );
                let qy_sq = qy * qy;
                for x in x0..inner_x0 {
                    let qx = (x as f32 + 0.5 - cx).abs() - hx;
                    let d = (qx.max(0.0).powi(2) + qy_sq).sqrt() - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
                }
                for x in inner_x1..x1 {
                    let qx = (x as f32 + 0.5 - cx).abs() - hx;
                    let d = (qx.max(0.0).powi(2) + qy_sq).sqrt() - r;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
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
        let (x0, y0, x1, y1) = self.clip_i32_bounds(
            rect.x - thickness,
            rect.y - thickness,
            rect.right() + thickness,
            rect.bottom() + thickness,
        );
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let inner_r = (r - half_t).max(0.0);
        let hx = ((rect.w - thickness) * 0.5 - inner_r).max(0.0);
        let hy = ((rect.h - thickness) * 0.5 - inner_r).max(0.0);
        let col_a = u32::from(color.a);
        let side_pad = thickness + 1.0;
        let corner_pad = r.max(thickness) + 1.0;
        let side_x0 = (rect.x + side_pad).ceil() as i32;
        let side_x1 = (rect.right() - side_pad).floor() as i32;
        let corner_x0 = (rect.x + corner_pad).ceil() as i32;
        let corner_x1 = (rect.right() - corner_pad).floor() as i32;
        let outer_y0 = (rect.y + side_pad).ceil() as i32;
        let outer_y1 = (rect.bottom() - side_pad).floor() as i32;
        let mid_y0 = (rect.y + corner_pad).ceil() as i32;
        let mid_y1 = (rect.bottom() - corner_pad).floor() as i32;

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let hole = if y >= mid_y0 && y <= mid_y1 && side_x0 < side_x1 {
                Some((side_x0, side_x1))
            } else if y >= outer_y0 && y <= outer_y1 && corner_x0 < corner_x1 {
                Some((corner_x0, corner_x1))
            } else {
                None
            };
            if let Some((hole_x0, hole_x1)) = hole {
                let left_end = hole_x0.clamp(x0, x1);
                let right_start = hole_x1.clamp(left_end, x1);
                for x in x0..left_end {
                    let fx = x as f32 + 0.5;
                    let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, inner_r).abs() - half_t;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
                }
                for x in right_start..x1 {
                    let fx = x as f32 + 0.5;
                    let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, inner_r).abs() - half_t;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
                }
            } else {
                for x in x0..x1 {
                    let fx = x as f32 + 0.5;
                    let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, inner_r).abs() - half_t;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
                }
            }
        }
    }

    /// Strokes a dashed rounded rectangle.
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
        let (x0, y0, x1, y1) = self.clip_i32_bounds(
            cx - radius - 1.0,
            cy - radius - 1.0,
            cx + radius + 1.0,
            cy + radius + 1.0,
        );
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let col_a = u32::from(color.a);
        let inner_r = (radius - 0.5).max(0.0);
        let outer_r = radius + 0.5;
        let inner_sq = inner_r * inner_r;
        let outer_sq = outer_r * outer_r;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let dy_sq = dy * dy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let dist_sq = dx * dx + dy_sq;
                if dist_sq >= outer_sq {
                    continue;
                }
                if dist_sq <= inner_sq && radius > 0.5 {
                    self.blend_pixel_unchecked(x as usize, y as usize, color, col_a);
                } else {
                    let d = dist_sq.sqrt() - radius;
                    let alpha = coverage_alpha(0.5 - d, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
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
        let (x0, y0, x1, y1) = self.clip_i32_bounds(
            cx - radius - thickness,
            cy - radius - thickness,
            cx + radius + thickness,
            cy + radius + thickness,
        );
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let col_a = u32::from(color.a);
        let min_r = (radius - half_t - 0.5).max(0.0);
        let max_r = radius + half_t + 0.5;
        let min_sq = min_r * min_r;
        let max_sq = max_r * max_r;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let dy_sq = dy * dy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let dist_sq = dx * dx + dy_sq;
                if dist_sq > max_sq || dist_sq < min_sq {
                    continue;
                }
                let d = (dist_sq.sqrt() - radius).abs() - half_t;
                let alpha = coverage_alpha(0.5 - d, col_a);
                if alpha > 0 {
                    self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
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
        let (min_x, min_y, max_x, max_y) = self.clip_i32_bounds(
            x0.min(x1).sub_pad(pad),
            y0.min(y1).sub_pad(pad),
            x0.max(x1).add_pad(pad),
            y0.max(y1).add_pad(pad),
        );
        if min_x >= max_x || min_y >= max_y {
            return;
        }

        let vx = x1 - x0;
        let vy = y1 - y0;
        let len_sq = vx * vx + vy * vy;
        let inv_len_sq = if len_sq <= 1e-4 { 0.0 } else { 1.0 / len_sq };
        let outer = half_t + 0.5;
        let outer_sq = outer * outer;
        let col_a = u32::from(color.a);

        for y in min_y..max_y {
            let py = y as f32 + 0.5;
            let ry = py - y0;
            for x in min_x..max_x {
                let px = x as f32 + 0.5;
                let rx = px - x0;
                let t = ((rx * vx + ry * vy) * inv_len_sq).clamp(0.0, 1.0);
                let dx = rx - vx * t;
                let dy = ry - vy * t;
                let dist_sq = dx * dx + dy * dy;
                if dist_sq >= outer_sq {
                    continue;
                }
                let d = dist_sq.sqrt() - half_t;
                let alpha = coverage_alpha(0.5 - d, col_a);
                if alpha > 0 {
                    self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                }
            }
        }
    }

    /// Fills a soft radial glow spot centered at `(cx, cy)`.
    pub fn fill_radial_glow(&mut self, cx: f32, cy: f32, radius: f32, color: ShellColor) {
        if radius <= 1.0 || color.a == 0 {
            return;
        }
        let (x0, y0, x1, y1) =
            self.clip_i32_bounds(cx - radius, cy - radius, cx + radius, cy + radius);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let r_sq = radius * radius;
        let inv_r = 1.0 / radius;
        let col_a = u32::from(color.a);
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let dy_sq = dy * dy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let dist_sq = dx * dx + dy_sq;
                if dist_sq < r_sq {
                    let t = 1.0 - dist_sq.sqrt() * inv_r;
                    let alpha = coverage_alpha(t * t, col_a);
                    if alpha > 0 {
                        self.blend_pixel_unchecked(x as usize, y as usize, color, alpha);
                    }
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
const fn div255_u32(x: u32) -> u32 {
    let t = x + 128;
    (t + (t >> 8)) >> 8
}

#[inline]
const fn div255_round(x: u32) -> u8 {
    div255_u32(x) as u8
}

#[inline]
fn coverage_alpha(coverage: f32, color_a: u32) -> u32 {
    if coverage <= 0.002 {
        return 0;
    }
    if coverage >= 1.0 {
        return color_a;
    }
    let cov_u32 = (coverage * 255.0 + 0.5) as u32;
    div255_u32(color_a * cov_u32)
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
    let t_u32 = (t.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let inv = 255 - t_u32;
    ShellColor::rgba(
        div255_round(u32::from(a.r) * inv + u32::from(b.r) * t_u32),
        div255_round(u32::from(a.g) * inv + u32::from(b.g) * t_u32),
        div255_round(u32::from(a.b) * inv + u32::from(b.b) * t_u32),
        div255_round(u32::from(a.a) * inv + u32::from(b.a) * t_u32),
    )
}

#[cfg(test)]
mod tests {
    use super::{div255_round, rounded_rect_sdf, Canvas};
    use win32_shell::{FrameBuffer, ShellColor, ShellRect};

    #[test]
    fn div255_round_matches_float_round_exactly() {
        for alpha in [0u32, 1, 64, 127, 128, 200, 254, 255] {
            for src in [0u32, 17, 127, 128, 200, 255] {
                for dst in [0u32, 42, 128, 213, 255] {
                    let got = div255_round(src * alpha + dst * (255 - alpha));
                    let expected = ((src as f32 * alpha as f32 + dst as f32 * (255 - alpha) as f32)
                        / 255.0)
                        .round() as u8;
                    assert_eq!(got, expected, "a={alpha} src={src} dst={dst}");
                }
            }
        }
    }

    #[test]
    fn fill_rounded_rect_span_path_matches_reference_sdf() {
        let bg = ShellColor::rgb(10, 15, 25);
        let fg = ShellColor::rgba(56, 189, 248, 210);
        let rect = ShellRect::new(4.3, 3.7, 51.4, 32.6);
        let r = 8.5;

        let mut fast = Canvas::new(64, 48, bg);
        fast.fill_rounded_rect(rect, r, fg);

        let mut ref_fb = FrameBuffer::new(64, 48, bg);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;
        for y in 0..48usize {
            let fy = y as f32 + 0.5;
            for x in 0..64usize {
                let fx = x as f32 + 0.5;
                let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    let a = (f32::from(fg.a) / 255.0) * cov;
                    let idx = (y * 64 + x) * 4;
                    ref_fb.pixels[idx] = (f32::from(fg.r) * a
                        + f32::from(ref_fb.pixels[idx]) * (1.0 - a))
                        .round() as u8;
                    ref_fb.pixels[idx + 1] = (f32::from(fg.g) * a
                        + f32::from(ref_fb.pixels[idx + 1]) * (1.0 - a))
                        .round() as u8;
                    ref_fb.pixels[idx + 2] = (f32::from(fg.b) * a
                        + f32::from(ref_fb.pixels[idx + 2]) * (1.0 - a))
                        .round() as u8;
                }
            }
        }

        let max_diff = fast
            .fb
            .pixels
            .iter()
            .zip(ref_fb.pixels.iter())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        assert!(max_diff <= 1, "max channel diff {max_diff} exceeded 1 LSB");
    }

    #[test]
    fn fill_rounded_rect_gradient_matches_reference_sdf_with_fractional_zero_radius() {
        let bg = ShellColor::rgb(10, 15, 25);
        let top = ShellColor::rgba(56, 189, 248, 220);
        let bottom = ShellColor::rgba(14, 165, 233, 180);
        let rect = ShellRect::new(4.1, 4.1, 28.3, 18.6);
        let r = 0.0;

        let mut fast = Canvas::new(40, 32, bg);
        fast.fill_rounded_rect_gradient(rect, r, top, bottom);

        let mut ref_fb = FrameBuffer::new(40, 32, bg);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;
        let inv_h = 1.0 / rect.h.max(1.0);
        for y in 0..32usize {
            let fy = y as f32 + 0.5;
            let t = ((fy - rect.y) * inv_h).clamp(0.0, 1.0);
            let col = super::lerp_color(top, bottom, t);
            for x in 0..40usize {
                let fx = x as f32 + 0.5;
                let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    let a = (f32::from(col.a) / 255.0) * cov;
                    let idx = (y * 40 + x) * 4;
                    ref_fb.pixels[idx] = (f32::from(col.r) * a
                        + f32::from(ref_fb.pixels[idx]) * (1.0 - a))
                        .round() as u8;
                    ref_fb.pixels[idx + 1] = (f32::from(col.g) * a
                        + f32::from(ref_fb.pixels[idx + 1]) * (1.0 - a))
                        .round() as u8;
                    ref_fb.pixels[idx + 2] = (f32::from(col.b) * a
                        + f32::from(ref_fb.pixels[idx + 2]) * (1.0 - a))
                        .round() as u8;
                }
            }
        }

        let max_diff = fast
            .fb
            .pixels
            .iter()
            .zip(ref_fb.pixels.iter())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        assert!(max_diff <= 1, "max channel diff {max_diff} exceeded 1 LSB");
    }

    #[test]
    fn fill_rounded_rect_small_radius_matches_reference_sdf() {
        let bg = ShellColor::rgb(10, 15, 25);
        let fg = ShellColor::rgba(56, 189, 248, 210);
        let rect = ShellRect::new(4.1, 4.1, 24.3, 16.6);
        let r = 0.4;

        let mut fast = Canvas::new(36, 28, bg);
        fast.fill_rounded_rect(rect, r, fg);

        let mut ref_fb = FrameBuffer::new(36, 28, bg);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = rect.w * 0.5 - r;
        let hy = rect.h * 0.5 - r;
        for y in 0..28usize {
            let fy = y as f32 + 0.5;
            for x in 0..36usize {
                let fx = x as f32 + 0.5;
                let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    let a = (f32::from(fg.a) / 255.0) * cov;
                    let idx = (y * 36 + x) * 4;
                    ref_fb.pixels[idx] = (f32::from(fg.r) * a
                        + f32::from(ref_fb.pixels[idx]) * (1.0 - a))
                        .round() as u8;
                    ref_fb.pixels[idx + 1] = (f32::from(fg.g) * a
                        + f32::from(ref_fb.pixels[idx + 1]) * (1.0 - a))
                        .round() as u8;
                    ref_fb.pixels[idx + 2] = (f32::from(fg.b) * a
                        + f32::from(ref_fb.pixels[idx + 2]) * (1.0 - a))
                        .round() as u8;
                }
            }
        }

        let max_diff = fast
            .fb
            .pixels
            .iter()
            .zip(ref_fb.pixels.iter())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        assert!(max_diff <= 1, "max channel diff {max_diff} exceeded 1 LSB");
    }

    #[test]
    fn stroke_rounded_rect_matches_reference_sdf() {
        let bg = ShellColor::rgb(10, 15, 25);
        let fg = ShellColor::rgba(56, 189, 248, 220);
        let cases = [
            (
                ShellRect::new(4.2, 4.3, 56.0, 44.0),
                12.0,
                1.5,
                68u32,
                56u32,
            ),
            (ShellRect::new(4.5, 4.5, 80.0, 40.0), 20.0, 2.0, 92, 52),
            (ShellRect::new(6.0, 6.0, 40.0, 32.0), 0.0, 4.0, 56, 48),
        ];

        for (rect, radius, thickness, w, h) in cases {
            let mut fast = Canvas::new(w, h, bg);
            fast.stroke_rounded_rect(rect, radius, thickness, fg);

            let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
            let half_t = thickness * 0.5;
            let inner_r = (r - half_t).max(0.0);
            let cx = rect.x + rect.w * 0.5;
            let cy = rect.y + rect.h * 0.5;
            let hx = ((rect.w - thickness) * 0.5 - inner_r).max(0.0);
            let hy = ((rect.h - thickness) * 0.5 - inner_r).max(0.0);

            let mut ref_fb = FrameBuffer::new(w, h, bg);
            for y in 0..h as usize {
                let fy = y as f32 + 0.5;
                for x in 0..w as usize {
                    let fx = x as f32 + 0.5;
                    let d = rounded_rect_sdf(fx - cx, fy - cy, hx, hy, inner_r).abs() - half_t;
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        let a = (f32::from(fg.a) / 255.0) * cov;
                        let idx = (y * w as usize + x) * 4;
                        ref_fb.pixels[idx] = (f32::from(fg.r) * a
                            + f32::from(ref_fb.pixels[idx]) * (1.0 - a))
                            .round() as u8;
                        ref_fb.pixels[idx + 1] = (f32::from(fg.g) * a
                            + f32::from(ref_fb.pixels[idx + 1]) * (1.0 - a))
                            .round() as u8;
                        ref_fb.pixels[idx + 2] = (f32::from(fg.b) * a
                            + f32::from(ref_fb.pixels[idx + 2]) * (1.0 - a))
                            .round() as u8;
                    }
                }
            }

            let max_diff = fast
                .fb
                .pixels
                .iter()
                .zip(ref_fb.pixels.iter())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(
                max_diff <= 1,
                "case r={radius} t={thickness}: max channel diff {max_diff} exceeded 1 LSB"
            );
        }
    }

    #[test]
    fn canvas_reuse_reuses_backing_buffer_allocation() {
        let fb = FrameBuffer::new(32, 24, ShellColor::rgb(0, 0, 0));
        let cap = fb.pixels.capacity();
        let canvas = Canvas::reuse(fb, ShellColor::rgb(12, 34, 56));
        assert_eq!(canvas.fb.pixels.capacity(), cap);
        assert!(canvas
            .fb
            .pixels
            .chunks_exact(4)
            .all(|px| px == [12, 34, 56, 255]));
    }
}
