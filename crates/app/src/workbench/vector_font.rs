//! Clean anti-aliased geometric vector stroke font for headless PNG previews.
//!
//! On Windows, native ClearType `Segoe UI` and `Consolas` text is drawn by `win32-shell`.
//! This font keeps `--render-preview` on macOS/Linux dependency-free and sharp at 1x and 2x DPI.

use win32_shell::{ShellColor, TextAlign, TextDrawCmd};

use crate::workbench::canvas::Canvas;

/// Glyph normalized on a `0..=10` horizontal by `0..=14` vertical box (baseline at `y = 11`).
struct Glyph {
    advance: f32,
    strokes: &'static [&'static [(f32, f32)]],
}

/// Renders all [`TextDrawCmd`] items into `canvas.fb` for headless preview output.
pub fn rasterize_text_commands(canvas: &mut Canvas, commands: &[TextDrawCmd]) {
    for cmd in commands {
        draw_text_cmd(canvas, cmd);
    }
}

/// Estimates rendered line width in pixels for layout helpers.
#[must_use]
pub fn measure_text_width(text: &str, size_px: f32, monospace: bool) -> f32 {
    let unit = size_px / 14.0;
    let mut w = 0.0f32;
    for ch in text.chars() {
        let g = glyph_for(ch);
        let adv = if monospace {
            8.2
        } else if ch.is_ascii_digit() {
            7.4
        } else {
            g.advance
        };
        w += adv * unit;
    }
    w
}

fn draw_text_cmd(canvas: &mut Canvas, cmd: &TextDrawCmd) {
    if cmd.text.is_empty() || cmd.rect.w <= 1.0 || cmd.rect.h <= 1.0 {
        return;
    }
    let scale = (cmd.size_px / 13.5).max(0.5);
    let thickness = match cmd.weight {
        0..=450 => (1.12 * scale).max(0.95),
        451..=649 => (1.35 * scale).max(1.10),
        _ => (1.58 * scale).max(1.25),
    };
    let line_h = (cmd.size_px * 1.32).max(cmd.size_px + 2.0);
    let owned_lines: Vec<String>;
    let owned_refs: Vec<&str>;
    let single_line: [&str; 1];
    let lines: &[&str] = if cmd.wrap {
        owned_lines = wrap_lines(&cmd.text, cmd.rect.w, cmd.size_px, cmd.monospace);
        owned_refs = owned_lines.iter().map(String::as_str).collect();
        &owned_refs
    } else if !cmd.no_ellipsis
        && measure_text_width(&cmd.text, cmd.size_px, cmd.monospace) > cmd.rect.w
    {
        owned_lines = vec![ellipsize_line(
            &cmd.text,
            cmd.rect.w,
            cmd.size_px,
            cmd.monospace,
        )];
        owned_refs = owned_lines.iter().map(String::as_str).collect();
        &owned_refs
    } else {
        single_line = [cmd.text.as_str()];
        &single_line
    };

    canvas.push_clip(cmd.rect);
    let start_y = if cmd.wrap {
        cmd.rect.y
    } else {
        cmd.rect.y + ((cmd.rect.h - cmd.size_px) * 0.5).max(0.0)
    };

    for (line_idx, line) in lines.iter().enumerate() {
        let y_top = start_y + (line_idx as f32) * line_h;
        if y_top > cmd.rect.bottom() {
            break;
        }
        let lw = measure_text_width(line, cmd.size_px, cmd.monospace);
        let mut x = match cmd.align {
            TextAlign::Left => cmd.rect.x,
            TextAlign::Center => cmd.rect.x + ((cmd.rect.w - lw) * 0.5).max(0.0),
            TextAlign::Right => (cmd.rect.right() - lw).max(cmd.rect.x),
        };
        let unit = cmd.size_px / 14.0;
        for ch in line.chars() {
            let g = glyph_for(ch);
            let adv = if cmd.monospace {
                8.2
            } else if ch.is_ascii_digit() {
                7.4
            } else {
                g.advance
            };
            let x_scale = if cmd.monospace && g.advance > adv - 0.4 {
                ((adv - 0.4) / g.advance).max(0.65)
            } else {
                1.0
            };
            let cell_offset = if cmd.monospace || ch.is_ascii_digit() {
                ((adv - g.advance * x_scale) * 0.5).max(0.0) * unit
            } else {
                0.0
            };
            if ch == '●' || ch == '·' {
                let r = if ch == '●' { 2.8 * unit } else { 1.15 * unit };
                let cx = x + cell_offset + (g.advance * x_scale * 0.5) * unit;
                let cy = y_top + 6.5 * unit;
                canvas.fill_circle(cx, cy, r.max(0.9), cmd.color);
            } else {
                for poly in g.strokes {
                    if poly.len() == 1 {
                        let (px, py) = poly[0];
                        canvas.fill_circle(
                            x + cell_offset + px * x_scale * unit,
                            y_top + py * unit,
                            (thickness * 0.68).max(0.8),
                            cmd.color,
                        );
                        continue;
                    }
                    for pair in poly.windows(2) {
                        let (x0, y0) = pair[0];
                        let (x1, y1) = pair[1];
                        draw_stroke(
                            canvas,
                            x + cell_offset + x0 * x_scale * unit,
                            y_top + y0 * unit,
                            x + cell_offset + x1 * x_scale * unit,
                            y_top + y1 * unit,
                            thickness,
                            cmd.color,
                        );
                    }
                }
            }
            x += adv * unit;
        }
    }
    canvas.pop_clip();
}

#[inline]
fn draw_stroke(
    canvas: &mut Canvas,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    thickness: f32,
    color: ShellColor,
) {
    canvas.draw_line(x0, y0, x1, y1, thickness, color);
}

#[inline]
fn char_advance_px(ch: char, size_px: f32, monospace: bool) -> f32 {
    let unit = size_px / 14.0;
    let adv = if monospace {
        8.2
    } else if ch.is_ascii_digit() {
        7.4
    } else {
        glyph_for(ch).advance
    };
    adv * unit
}

fn ellipsize_line(text: &str, max_width: f32, size_px: f32, monospace: bool) -> String {
    if measure_text_width(text, size_px, monospace) <= max_width {
        return text.to_string();
    }
    let ellipsis = "...";
    let ellipsis_w = measure_text_width(ellipsis, size_px, monospace);
    if ellipsis_w >= max_width {
        return String::new();
    }
    let limit = max_width - ellipsis_w;
    let mut out = String::with_capacity(text.len().min(32) + 3);
    let mut acc_w = 0.0f32;
    for ch in text.chars() {
        let ch_w = char_advance_px(ch, size_px, monospace);
        if acc_w + ch_w > limit {
            break;
        }
        acc_w += ch_w;
        out.push(ch);
    }
    let trimmed = out.trim_end();
    if trimmed.is_empty() {
        ellipsis.to_string()
    } else {
        format!("{trimmed}{ellipsis}")
    }
}

fn wrap_lines(text: &str, max_width: f32, size_px: f32, monospace: bool) -> Vec<String> {
    let mut out = Vec::new();
    let space_w = char_advance_px(' ', size_px, monospace);
    for raw_line in text.split('\n') {
        let mut current = String::new();
        let mut current_w = 0.0f32;
        for word in raw_line.split_whitespace() {
            let word_w = measure_text_width(word, size_px, monospace);
            let combined_w = if current.is_empty() {
                word_w
            } else {
                current_w + space_w + word_w
            };
            if combined_w <= max_width || current.is_empty() {
                if combined_w > max_width {
                    for ch in word.chars() {
                        let ch_w = char_advance_px(ch, size_px, monospace);
                        if !current.is_empty() && current_w + ch_w > max_width {
                            out.push(std::mem::take(&mut current));
                            current_w = 0.0;
                        }
                        current.push(ch);
                        current_w += ch_w;
                    }
                } else {
                    if !current.is_empty() {
                        current.push(' ');
                    }
                    current.push_str(word);
                    current_w = combined_w;
                }
            } else {
                out.push(std::mem::take(&mut current));
                current_w = 0.0;
                if word_w > max_width {
                    for ch in word.chars() {
                        let ch_w = char_advance_px(ch, size_px, monospace);
                        if !current.is_empty() && current_w + ch_w > max_width {
                            out.push(std::mem::take(&mut current));
                            current_w = 0.0;
                        }
                        current.push(ch);
                        current_w += ch_w;
                    }
                } else {
                    current.push_str(word);
                    current_w = word_w;
                }
            }
        }
        out.push(current);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Returns geometric vector strokes for a character (cap `y = 2`, x-height `y = 5`, base `y = 11`).
fn glyph_for(ch: char) -> Glyph {
    match ch {
        ' ' => Glyph {
            advance: 4.0,
            strokes: &[],
        },
        '!' => Glyph {
            advance: 4.0,
            strokes: &[&[(2.0, 2.0), (2.0, 8.2)], &[(2.0, 10.6)]],
        },
        '"' => Glyph {
            advance: 5.0,
            strokes: &[&[(1.6, 2.0), (1.6, 4.6)], &[(3.6, 2.0), (3.6, 4.6)]],
        },
        '#' => Glyph {
            advance: 7.5,
            strokes: &[
                &[(2.4, 2.2), (1.8, 10.8)],
                &[(5.4, 2.2), (4.8, 10.8)],
                &[(0.9, 5.2), (6.5, 5.2)],
                &[(0.7, 8.0), (6.3, 8.0)],
            ],
        },
        '$' => Glyph {
            advance: 7.2,
            strokes: &[
                &[(3.6, 1.2), (3.6, 11.8)],
                &[
                    (5.8, 3.6),
                    (4.8, 2.6),
                    (2.4, 2.6),
                    (1.5, 3.8),
                    (1.5, 5.0),
                    (2.6, 6.0),
                    (4.8, 6.6),
                    (5.9, 7.6),
                    (5.9, 9.2),
                    (4.6, 10.4),
                    (2.2, 10.4),
                    (1.2, 9.4),
                ],
            ],
        },
        '%' => Glyph {
            advance: 8.6,
            strokes: &[
                &[(7.0, 2.4), (1.6, 10.8)],
                &[
                    (1.6, 2.8),
                    (2.8, 2.8),
                    (3.2, 3.8),
                    (2.8, 4.8),
                    (1.6, 4.8),
                    (1.2, 3.8),
                    (1.6, 2.8),
                ],
                &[
                    (5.8, 8.2),
                    (7.0, 8.2),
                    (7.4, 9.2),
                    (7.0, 10.2),
                    (5.8, 10.2),
                    (5.4, 9.2),
                    (5.8, 8.2),
                ],
            ],
        },
        '&' => Glyph {
            advance: 8.0,
            strokes: &[&[
                (6.8, 10.8),
                (1.8, 4.4),
                (1.8, 3.0),
                (2.8, 2.0),
                (4.4, 2.0),
                (5.4, 3.0),
                (5.4, 4.2),
                (1.4, 7.6),
                (1.4, 9.4),
                (2.8, 10.8),
                (4.8, 10.8),
                (6.8, 7.6),
            ]],
        },
        '\'' => Glyph {
            advance: 3.4,
            strokes: &[&[(1.7, 2.0), (1.7, 4.6)]],
        },
        '`' => Glyph {
            advance: 4.4,
            strokes: &[&[(1.4, 2.0), (3.0, 4.4)]],
        },
        '(' => Glyph {
            advance: 4.5,
            strokes: &[&[(3.4, 1.8), (1.8, 4.6), (1.8, 8.4), (3.4, 11.4)]],
        },
        ')' => Glyph {
            advance: 4.5,
            strokes: &[&[(1.2, 1.8), (2.8, 4.6), (2.8, 8.4), (1.2, 11.4)]],
        },
        '*' => Glyph {
            advance: 6.0,
            strokes: &[
                &[(3.0, 3.0), (3.0, 7.6)],
                &[(1.1, 4.2), (4.9, 6.4)],
                &[(4.9, 4.2), (1.1, 6.4)],
            ],
        },
        '+' => Glyph {
            advance: 6.8,
            strokes: &[&[(3.4, 3.8), (3.4, 9.2)], &[(1.0, 6.5), (5.8, 6.5)]],
        },
        ',' => Glyph {
            advance: 3.8,
            strokes: &[&[(2.0, 10.2), (1.2, 12.6)]],
        },
        '-' => Glyph {
            advance: 5.2,
            strokes: &[&[(1.0, 6.8), (4.2, 6.8)]],
        },
        '–' | '—' => Glyph {
            advance: 7.4,
            strokes: &[&[(0.8, 6.8), (6.6, 6.8)]],
        },
        '.' => Glyph {
            advance: 3.8,
            strokes: &[&[(1.9, 10.5)]],
        },
        '·' | '●' => Glyph {
            advance: 4.6,
            strokes: &[],
        },
        '/' => Glyph {
            advance: 5.6,
            strokes: &[&[(4.6, 2.0), (1.0, 11.4)]],
        },
        '|' => Glyph {
            advance: 4.4,
            strokes: &[&[(2.2, 1.4), (2.2, 12.2)]],
        },
        '\\' => Glyph {
            advance: 5.6,
            strokes: &[&[(1.0, 2.0), (4.6, 11.4)]],
        },
        ':' => Glyph {
            advance: 3.8,
            strokes: &[&[(1.9, 5.6)], &[(1.9, 10.4)]],
        },
        ';' => Glyph {
            advance: 3.8,
            strokes: &[&[(1.9, 5.6)], &[(2.0, 10.2), (1.2, 12.4)]],
        },
        '<' => Glyph {
            advance: 6.4,
            strokes: &[&[(5.2, 3.8), (1.2, 6.6), (5.2, 9.4)]],
        },
        '>' => Glyph {
            advance: 6.4,
            strokes: &[&[(1.2, 3.8), (5.2, 6.6), (1.2, 9.4)]],
        },
        '=' => Glyph {
            advance: 6.6,
            strokes: &[&[(1.0, 5.2), (5.6, 5.2)], &[(1.0, 8.0), (5.6, 8.0)]],
        },
        '?' => Glyph {
            advance: 6.8,
            strokes: &[
                &[
                    (1.4, 3.6),
                    (2.4, 2.2),
                    (4.6, 2.2),
                    (5.6, 3.4),
                    (5.6, 4.8),
                    (3.4, 6.6),
                    (3.4, 8.0),
                ],
                &[(3.4, 10.5)],
            ],
        },
        '@' => Glyph {
            advance: 9.0,
            strokes: &[&[
                (7.4, 9.6),
                (5.8, 10.8),
                (2.8, 10.8),
                (1.2, 8.8),
                (1.2, 4.4),
                (2.8, 2.2),
                (6.0, 2.2),
                (7.6, 4.0),
                (7.6, 7.6),
                (6.6, 8.4),
                (5.4, 7.6),
                (5.4, 4.8),
                (4.4, 4.2),
                (3.2, 4.8),
                (3.2, 7.6),
                (4.2, 8.4),
                (5.4, 7.6),
            ]],
        },
        '_' => Glyph {
            advance: 6.4,
            strokes: &[&[(0.4, 11.4), (6.0, 11.4)]],
        },
        '[' => Glyph {
            advance: 4.5,
            strokes: &[&[(3.6, 1.8), (1.6, 1.8), (1.6, 11.4), (3.6, 11.4)]],
        },
        ']' => Glyph {
            advance: 4.5,
            strokes: &[&[(1.0, 1.8), (3.0, 1.8), (3.0, 11.4), (1.0, 11.4)]],
        },
        '→' => Glyph {
            advance: 8.6,
            strokes: &[
                &[(0.8, 6.6), (7.4, 6.6)],
                &[(5.0, 4.0), (7.6, 6.6), (5.0, 9.2)],
            ],
        },
        '←' => Glyph {
            advance: 8.6,
            strokes: &[
                &[(7.6, 6.6), (1.0, 6.6)],
                &[(3.4, 4.0), (0.8, 6.6), (3.4, 9.2)],
            ],
        },
        '×' => Glyph {
            advance: 6.6,
            strokes: &[&[(1.4, 4.4), (5.2, 8.6)], &[(5.2, 4.4), (1.4, 8.6)]],
        },
        '□' => Glyph {
            advance: 7.8,
            strokes: &[&[(1.2, 3.0), (6.6, 3.0), (6.6, 9.8), (1.2, 9.8), (1.2, 3.0)]],
        },
        '✓' => Glyph {
            advance: 7.8,
            strokes: &[&[(1.2, 6.6), (3.2, 9.4), (6.8, 3.4)]],
        },
        '0' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (2.4, 2.2),
                (5.0, 2.2),
                (6.2, 4.0),
                (6.2, 9.0),
                (5.0, 10.8),
                (2.4, 10.8),
                (1.2, 9.0),
                (1.2, 4.0),
                (2.4, 2.2),
            ]],
        },
        '1' => Glyph {
            advance: 7.4,
            strokes: &[
                &[(1.9, 3.8), (3.9, 2.2), (3.9, 10.8)],
                &[(2.0, 10.8), (5.6, 10.8)],
            ],
        },
        '2' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (1.4, 4.0),
                (2.6, 2.2),
                (4.8, 2.2),
                (6.0, 3.8),
                (6.0, 5.2),
                (1.2, 10.8),
                (6.2, 10.8),
            ]],
        },
        '3' => Glyph {
            advance: 7.4,
            strokes: &[
                &[
                    (1.4, 3.4),
                    (2.6, 2.2),
                    (4.8, 2.2),
                    (6.0, 3.6),
                    (6.0, 5.0),
                    (4.6, 6.2),
                    (3.0, 6.2),
                ],
                &[
                    (4.6, 6.2),
                    (6.1, 7.6),
                    (6.1, 9.2),
                    (4.8, 10.8),
                    (2.4, 10.8),
                    (1.3, 9.5),
                ],
            ],
        },
        '4' => Glyph {
            advance: 7.4,
            strokes: &[&[(5.0, 10.8), (5.0, 2.2), (1.0, 8.0), (6.5, 8.0)]],
        },
        '5' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (5.8, 2.2),
                (1.8, 2.2),
                (1.4, 6.2),
                (2.6, 5.4),
                (4.8, 5.4),
                (6.1, 6.8),
                (6.1, 9.2),
                (4.8, 10.8),
                (2.4, 10.8),
                (1.3, 9.6),
            ]],
        },
        '6' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (5.6, 3.0),
                (4.4, 2.2),
                (2.6, 2.2),
                (1.3, 4.2),
                (1.3, 9.0),
                (2.6, 10.8),
                (4.8, 10.8),
                (6.1, 9.2),
                (6.1, 7.4),
                (4.8, 6.0),
                (2.4, 6.0),
                (1.3, 7.2),
            ]],
        },
        '7' => Glyph {
            advance: 7.4,
            strokes: &[&[(1.2, 2.2), (6.2, 2.2), (2.6, 10.8)]],
        },
        '8' => Glyph {
            advance: 7.4,
            strokes: &[
                &[
                    (2.6, 2.2),
                    (4.8, 2.2),
                    (5.9, 3.4),
                    (5.9, 4.8),
                    (4.8, 6.0),
                    (2.6, 6.0),
                    (1.5, 4.8),
                    (1.5, 3.4),
                    (2.6, 2.2),
                ],
                &[
                    (2.6, 6.0),
                    (4.8, 6.0),
                    (6.2, 7.4),
                    (6.2, 9.2),
                    (4.8, 10.8),
                    (2.6, 10.8),
                    (1.2, 9.2),
                    (1.2, 7.4),
                    (2.6, 6.0),
                ],
            ],
        },
        '9' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (6.1, 5.4),
                (4.8, 6.6),
                (2.6, 6.6),
                (1.3, 5.2),
                (1.3, 3.6),
                (2.6, 2.2),
                (4.8, 2.2),
                (6.1, 3.8),
                (6.1, 8.8),
                (4.6, 10.8),
                (2.4, 10.8),
                (1.6, 10.0),
            ]],
        },
        'A' => Glyph {
            advance: 8.2,
            strokes: &[
                &[(0.9, 10.8), (4.1, 2.2), (7.3, 10.8)],
                &[(2.0, 8.0), (6.2, 8.0)],
            ],
        },
        'B' => Glyph {
            advance: 7.8,
            strokes: &[
                &[
                    (1.4, 10.8),
                    (1.4, 2.2),
                    (4.8, 2.2),
                    (6.2, 3.4),
                    (6.2, 5.0),
                    (4.8, 6.2),
                    (1.4, 6.2),
                ],
                &[(4.8, 6.2), (6.5, 7.4), (6.5, 9.4), (5.0, 10.8), (1.4, 10.8)],
            ],
        },
        'C' => Glyph {
            advance: 7.8,
            strokes: &[&[
                (6.6, 3.8),
                (5.2, 2.2),
                (2.8, 2.2),
                (1.2, 4.2),
                (1.2, 8.8),
                (2.8, 10.8),
                (5.2, 10.8),
                (6.6, 9.2),
            ]],
        },
        'D' => Glyph {
            advance: 8.2,
            strokes: &[&[
                (1.4, 10.8),
                (1.4, 2.2),
                (4.4, 2.2),
                (6.6, 4.2),
                (6.6, 8.8),
                (4.4, 10.8),
                (1.4, 10.8),
            ]],
        },
        'E' => Glyph {
            advance: 7.2,
            strokes: &[
                &[(6.0, 2.2), (1.4, 2.2), (1.4, 10.8), (6.0, 10.8)],
                &[(1.4, 6.2), (5.2, 6.2)],
            ],
        },
        'F' => Glyph {
            advance: 6.8,
            strokes: &[
                &[(5.8, 2.2), (1.4, 2.2), (1.4, 10.8)],
                &[(1.4, 6.2), (5.0, 6.2)],
            ],
        },
        'G' => Glyph {
            advance: 8.2,
            strokes: &[&[
                (6.8, 3.8),
                (5.4, 2.2),
                (2.8, 2.2),
                (1.2, 4.2),
                (1.2, 8.8),
                (2.8, 10.8),
                (5.4, 10.8),
                (6.8, 9.0),
                (6.8, 6.6),
                (4.4, 6.6),
            ]],
        },
        'H' => Glyph {
            advance: 8.0,
            strokes: &[
                &[(1.4, 2.2), (1.4, 10.8)],
                &[(6.6, 2.2), (6.6, 10.8)],
                &[(1.4, 6.2), (6.6, 6.2)],
            ],
        },
        'I' => Glyph {
            advance: 3.6,
            strokes: &[&[(1.8, 2.2), (1.8, 10.8)]],
        },
        'J' => Glyph {
            advance: 6.0,
            strokes: &[&[(4.6, 2.2), (4.6, 8.8), (3.4, 10.8), (1.8, 10.8), (1.0, 9.6)]],
        },
        'K' => Glyph {
            advance: 7.6,
            strokes: &[
                &[(1.4, 2.2), (1.4, 10.8)],
                &[(6.4, 2.2), (1.4, 7.0)],
                &[(3.2, 5.4), (6.6, 10.8)],
            ],
        },
        'L' => Glyph {
            advance: 6.6,
            strokes: &[&[(1.4, 2.2), (1.4, 10.8), (5.8, 10.8)]],
        },
        'M' => Glyph {
            advance: 9.4,
            strokes: &[&[(1.2, 10.8), (1.2, 2.2), (4.7, 8.6), (8.2, 2.2), (8.2, 10.8)]],
        },
        'N' => Glyph {
            advance: 8.2,
            strokes: &[&[(1.4, 10.8), (1.4, 2.2), (6.8, 10.8), (6.8, 2.2)]],
        },
        'O' => Glyph {
            advance: 8.4,
            strokes: &[&[
                (2.8, 2.2),
                (5.6, 2.2),
                (7.2, 4.2),
                (7.2, 8.8),
                (5.6, 10.8),
                (2.8, 10.8),
                (1.2, 8.8),
                (1.2, 4.2),
                (2.8, 2.2),
            ]],
        },
        'P' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (1.4, 10.8),
                (1.4, 2.2),
                (4.8, 2.2),
                (6.2, 3.6),
                (6.2, 5.4),
                (4.8, 6.8),
                (1.4, 6.8),
            ]],
        },
        'Q' => Glyph {
            advance: 8.4,
            strokes: &[
                &[
                    (2.8, 2.2),
                    (5.6, 2.2),
                    (7.2, 4.2),
                    (7.2, 8.8),
                    (5.6, 10.8),
                    (2.8, 10.8),
                    (1.2, 8.8),
                    (1.2, 4.2),
                    (2.8, 2.2),
                ],
                &[(4.8, 8.6), (7.4, 11.4)],
            ],
        },
        'R' => Glyph {
            advance: 7.6,
            strokes: &[
                &[
                    (1.4, 10.8),
                    (1.4, 2.2),
                    (4.8, 2.2),
                    (6.2, 3.6),
                    (6.2, 5.2),
                    (4.8, 6.6),
                    (1.4, 6.6),
                ],
                &[(4.2, 6.6), (6.4, 10.8)],
            ],
        },
        'S' => Glyph {
            advance: 7.4,
            strokes: &[&[
                (6.1, 3.4),
                (4.8, 2.2),
                (2.4, 2.2),
                (1.3, 3.4),
                (1.3, 4.8),
                (2.4, 5.9),
                (4.9, 6.6),
                (6.2, 7.8),
                (6.2, 9.4),
                (4.8, 10.8),
                (2.4, 10.8),
                (1.2, 9.4),
            ]],
        },
        'T' => Glyph {
            advance: 7.4,
            strokes: &[&[(0.8, 2.2), (6.6, 2.2)], &[(3.7, 2.2), (3.7, 10.8)]],
        },
        'U' => Glyph {
            advance: 8.0,
            strokes: &[&[
                (1.4, 2.2),
                (1.4, 8.6),
                (2.8, 10.8),
                (5.2, 10.8),
                (6.6, 8.6),
                (6.6, 2.2),
            ]],
        },
        'V' => Glyph {
            advance: 7.8,
            strokes: &[&[(0.9, 2.2), (3.9, 10.8), (6.9, 2.2)]],
        },
        'W' => Glyph {
            advance: 10.2,
            strokes: &[&[(0.9, 2.2), (2.9, 10.8), (5.1, 4.8), (7.3, 10.8), (9.3, 2.2)]],
        },
        'X' => Glyph {
            advance: 7.6,
            strokes: &[&[(1.2, 2.2), (6.4, 10.8)], &[(6.4, 2.2), (1.2, 10.8)]],
        },
        'Y' => Glyph {
            advance: 7.6,
            strokes: &[
                &[(1.0, 2.2), (3.8, 6.6), (6.6, 2.2)],
                &[(3.8, 6.6), (3.8, 10.8)],
            ],
        },
        'Z' => Glyph {
            advance: 7.4,
            strokes: &[&[(1.2, 2.2), (6.2, 2.2), (1.2, 10.8), (6.2, 10.8)]],
        },
        'a' => Glyph {
            advance: 6.4,
            strokes: &[
                &[(1.4, 6.0), (2.6, 5.0), (4.4, 5.0), (5.4, 6.2), (5.4, 10.8)],
                &[
                    (5.4, 7.6),
                    (2.4, 7.6),
                    (1.2, 8.6),
                    (1.2, 9.8),
                    (2.4, 10.8),
                    (4.2, 10.8),
                    (5.4, 9.6),
                ],
            ],
        },
        'b' => Glyph {
            advance: 6.8,
            strokes: &[
                &[(1.3, 1.8), (1.3, 10.8)],
                &[
                    (1.3, 6.6),
                    (2.6, 5.0),
                    (4.6, 5.0),
                    (5.7, 6.6),
                    (5.7, 9.2),
                    (4.6, 10.8),
                    (2.6, 10.8),
                    (1.3, 9.2),
                ],
            ],
        },
        'c' => Glyph {
            advance: 6.2,
            strokes: &[&[
                (5.3, 6.2),
                (4.2, 5.0),
                (2.4, 5.0),
                (1.2, 6.4),
                (1.2, 9.4),
                (2.4, 10.8),
                (4.2, 10.8),
                (5.3, 9.6),
            ]],
        },
        'd' => Glyph {
            advance: 6.8,
            strokes: &[
                &[(5.5, 1.8), (5.5, 10.8)],
                &[
                    (5.5, 6.6),
                    (4.2, 5.0),
                    (2.2, 5.0),
                    (1.1, 6.6),
                    (1.1, 9.2),
                    (2.2, 10.8),
                    (4.2, 10.8),
                    (5.5, 9.2),
                ],
            ],
        },
        'e' => Glyph {
            advance: 6.4,
            strokes: &[&[
                (1.2, 7.8),
                (5.4, 7.8),
                (5.4, 6.4),
                (4.2, 5.0),
                (2.4, 5.0),
                (1.2, 6.4),
                (1.2, 9.4),
                (2.4, 10.8),
                (4.4, 10.8),
                (5.3, 9.8),
            ]],
        },
        'f' => Glyph {
            advance: 4.4,
            strokes: &[
                &[(4.0, 2.2), (2.8, 2.0), (2.0, 3.0), (2.0, 10.8)],
                &[(0.8, 5.2), (3.6, 5.2)],
            ],
        },
        'g' => Glyph {
            advance: 6.6,
            strokes: &[
                &[
                    (5.4, 6.4),
                    (4.2, 5.0),
                    (2.4, 5.0),
                    (1.2, 6.4),
                    (1.2, 9.2),
                    (2.4, 10.6),
                    (4.2, 10.6),
                    (5.4, 9.2),
                ],
                &[
                    (5.4, 5.0),
                    (5.4, 11.4),
                    (4.2, 12.8),
                    (2.2, 12.8),
                    (1.4, 12.0),
                ],
            ],
        },
        'h' => Glyph {
            advance: 6.6,
            strokes: &[
                &[(1.3, 1.8), (1.3, 10.8)],
                &[(1.3, 6.6), (2.6, 5.0), (4.4, 5.0), (5.4, 6.4), (5.4, 10.8)],
            ],
        },
        'i' => Glyph {
            advance: 3.1,
            strokes: &[&[(1.6, 5.0), (1.6, 10.8)], &[(1.6, 2.5)]],
        },
        'j' => Glyph {
            advance: 3.4,
            strokes: &[
                &[(2.0, 5.0), (2.0, 11.6), (1.2, 12.8), (0.6, 12.6)],
                &[(2.0, 2.5)],
            ],
        },
        'k' => Glyph {
            advance: 6.2,
            strokes: &[
                &[(1.3, 1.8), (1.3, 10.8)],
                &[(5.2, 5.0), (1.3, 8.2)],
                &[(2.8, 7.0), (5.4, 10.8)],
            ],
        },
        'l' => Glyph {
            advance: 3.1,
            strokes: &[&[(1.6, 1.8), (1.6, 10.8)]],
        },
        'm' => Glyph {
            advance: 9.8,
            strokes: &[
                &[(1.2, 5.0), (1.2, 10.8)],
                &[(1.2, 6.4), (2.4, 5.0), (3.8, 5.0), (4.9, 6.4), (4.9, 10.8)],
                &[(4.9, 6.4), (6.0, 5.0), (7.4, 5.0), (8.6, 6.4), (8.6, 10.8)],
            ],
        },
        'n' => Glyph {
            advance: 6.6,
            strokes: &[
                &[(1.3, 5.0), (1.3, 10.8)],
                &[(1.3, 6.6), (2.6, 5.0), (4.4, 5.0), (5.4, 6.4), (5.4, 10.8)],
            ],
        },
        'o' => Glyph {
            advance: 6.6,
            strokes: &[&[
                (2.4, 5.0),
                (4.2, 5.0),
                (5.5, 6.4),
                (5.5, 9.4),
                (4.2, 10.8),
                (2.4, 10.8),
                (1.1, 9.4),
                (1.1, 6.4),
                (2.4, 5.0),
            ]],
        },
        'p' => Glyph {
            advance: 6.8,
            strokes: &[
                &[(1.3, 5.0), (1.3, 12.8)],
                &[
                    (1.3, 6.6),
                    (2.6, 5.0),
                    (4.6, 5.0),
                    (5.7, 6.6),
                    (5.7, 9.2),
                    (4.6, 10.8),
                    (2.6, 10.8),
                    (1.3, 9.2),
                ],
            ],
        },
        'q' => Glyph {
            advance: 6.8,
            strokes: &[
                &[(5.5, 5.0), (5.5, 12.8)],
                &[
                    (5.5, 6.6),
                    (4.2, 5.0),
                    (2.2, 5.0),
                    (1.1, 6.6),
                    (1.1, 9.2),
                    (2.2, 10.8),
                    (4.2, 10.8),
                    (5.5, 9.2),
                ],
            ],
        },
        'r' => Glyph {
            advance: 4.4,
            strokes: &[
                &[(1.3, 5.0), (1.3, 10.8)],
                &[(1.3, 6.8), (2.6, 5.0), (3.8, 5.0)],
            ],
        },
        's' => Glyph {
            advance: 5.8,
            strokes: &[&[
                (4.8, 6.0),
                (3.8, 5.0),
                (2.0, 5.0),
                (1.1, 5.9),
                (1.1, 6.8),
                (2.0, 7.6),
                (4.0, 8.0),
                (4.9, 8.9),
                (4.9, 9.8),
                (3.8, 10.8),
                (2.0, 10.8),
                (1.0, 9.8),
            ]],
        },
        't' => Glyph {
            advance: 4.4,
            strokes: &[
                &[(2.1, 2.6), (2.1, 9.6), (3.0, 10.8), (3.8, 10.6)],
                &[(0.8, 5.0), (3.6, 5.0)],
            ],
        },
        'u' => Glyph {
            advance: 6.6,
            strokes: &[
                &[(1.3, 5.0), (1.3, 9.2), (2.4, 10.8), (4.2, 10.8), (5.4, 9.2)],
                &[(5.4, 5.0), (5.4, 10.8)],
            ],
        },
        'v' => Glyph {
            advance: 6.0,
            strokes: &[&[(0.8, 5.0), (3.0, 10.8), (5.2, 5.0)]],
        },
        'w' => Glyph {
            advance: 8.6,
            strokes: &[&[(0.8, 5.0), (2.4, 10.8), (4.3, 6.2), (6.2, 10.8), (7.8, 5.0)]],
        },
        'x' => Glyph {
            advance: 5.8,
            strokes: &[&[(1.0, 5.0), (4.8, 10.8)], &[(4.8, 5.0), (1.0, 10.8)]],
        },
        'y' => Glyph {
            advance: 6.0,
            strokes: &[
                &[(0.9, 5.0), (3.0, 10.6)],
                &[(5.1, 5.0), (2.2, 12.6), (1.2, 12.8)],
            ],
        },
        'z' => Glyph {
            advance: 5.8,
            strokes: &[&[(1.0, 5.0), (4.8, 5.0), (1.0, 10.8), (4.8, 10.8)]],
        },
        '~' => Glyph {
            advance: 7.0,
            strokes: &[&[
                (0.9, 7.6),
                (2.0, 6.2),
                (3.1, 6.2),
                (4.0, 7.6),
                (5.1, 7.6),
                (6.1, 6.2),
            ]],
        },
        '−' => Glyph {
            advance: 6.4,
            strokes: &[&[(1.2, 7.0), (5.2, 7.0)]],
        },
        '▾' => Glyph {
            advance: 6.6,
            strokes: &[&[(1.5, 5.4), (5.1, 5.4), (3.3, 8.6), (1.5, 5.4)]],
        },
        '▴' => Glyph {
            advance: 6.6,
            strokes: &[&[(1.5, 8.6), (5.1, 8.6), (3.3, 5.4), (1.5, 8.6)]],
        },
        '★' | '☆' => Glyph {
            advance: 7.6,
            strokes: &[&[
                (3.8, 2.4),
                (4.7, 5.4),
                (6.8, 5.4),
                (5.1, 7.3),
                (5.8, 10.2),
                (3.8, 8.5),
                (1.8, 10.2),
                (2.5, 7.3),
                (0.8, 5.4),
                (2.9, 5.4),
                (3.8, 2.4),
            ]],
        },
        '◎' => Glyph {
            advance: 7.8,
            strokes: &[
                &[
                    (3.9, 3.0),
                    (5.9, 3.8),
                    (6.8, 6.2),
                    (5.9, 8.8),
                    (3.9, 9.8),
                    (1.9, 8.8),
                    (1.0, 6.2),
                    (1.9, 3.8),
                    (3.9, 3.0),
                ],
                &[(3.9, 5.8), (4.3, 6.4), (3.9, 7.0), (3.5, 6.4), (3.9, 5.8)],
            ],
        },
        '↵' => Glyph {
            advance: 7.2,
            strokes: &[
                &[(5.6, 3.6), (5.6, 8.2), (1.6, 8.2)],
                &[(3.2, 6.6), (1.6, 8.2), (3.2, 9.8)],
            ],
        },
        _ => Glyph {
            advance: 6.2,
            strokes: &[&[(1.2, 3.0), (5.0, 3.0), (5.0, 10.4), (1.2, 10.4), (1.2, 3.0)]],
        },
    }
}
