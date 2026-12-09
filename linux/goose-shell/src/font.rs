//! Grayscale anti-aliased bitmap font renderer (Product Sans atlas).
//! Transferred from the Goose OS no_std renderer; same metrics/baseline/no-crop logic.

use crate::font_generated as bm;
use crate::surface::{Rect, Surface};
use std::sync::atomic::{AtomicU32, Ordering};

static DPI_SCALE: AtomicU32 = AtomicU32::new(100); // percent

pub fn set_dpi(scale: f32) {
    let pct = (scale.clamp(0.5, 4.0) * 100.0).round() as u32;
    DPI_SCALE.store(pct.max(50), Ordering::Relaxed);
}
pub fn dpi_scale() -> f32 { DPI_SCALE.load(Ordering::Relaxed) as f32 / 100.0 }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Body,
    Title,
    Display,
}

impl Size {
    pub fn idx(self) -> usize {
        match self {
            Size::Small => 0,
            Size::Body => 1,
            Size::Title => 2,
            Size::Display => 3,
        }
    }
    pub fn px(self) -> i32 {
        let base = bm::SIZES[self.idx()] as i32;
        ((base as f32) * dpi_scale()).round().max(1.0) as i32
    }
    pub fn line_h(self) -> i32 {
        let px = self.px();
        px + px / 3 + ((2.0 * dpi_scale()).round() as i32).max(1)
    }
}

#[inline]
fn glyph(size: Size, c: u8) -> &'static bm::BmGlyph {
    let c = if (bm::FIRST_CHAR..bm::FIRST_CHAR + bm::GLYPH_COUNT as u8).contains(&c) {
        c - bm::FIRST_CHAR
    } else {
        0
    };
    let i = size.idx() * bm::GLYPH_COUNT + c as usize;
    &bm::BM_GLYPHS[i]
}

#[inline]
pub fn advance(size: Size, c: u8) -> i32 {
    ((glyph(size, c).adv as i32 as f32) * dpi_scale()).round() as i32
}

pub fn width(s: &str, size: Size) -> i32 {
    let src: i32 = s.bytes().map(|b| glyph(size, b).adv as i32).sum();
    ((src as f32) * dpi_scale()).round() as i32
}

fn draw_char_clip(
    surf: &mut Surface,
    x: i32,
    y: i32,
    c: u8,
    size: Size,
    color: u32,
    clip: Option<Rect>,
) -> i32 {
    let g = glyph(size, c);
    let scale = dpi_scale();
    let gx = (x as f32 + g.left as f32 * scale).round() as i32;
    let gy = (y as f32 + g.top as f32 * scale).round() as i32;
    let w = g.w as i32;
    let h = g.h as i32;
    let off = g.off as usize;
    if w > 0 && h > 0 {
        let out_w = ((w as f32 * scale).ceil() as i32).max(1);
        let out_h = ((h as f32 * scale).ceil() as i32).max(1);
        for oy in 0..out_h {
            let sy = (((oy as f32) / scale).floor() as i32).min(h - 1);
            let py = gy + oy;
            if py < 0 || py >= surf.h { continue; }
            if let Some(r) = clip { if py < r.y || py >= r.bottom() { continue; } }
            for ox in 0..out_w {
                let sx = (((ox as f32) / scale).floor() as i32).min(w - 1);
                let cov = bm::BM_BLOB.get(off + (sy * w + sx) as usize).copied().unwrap_or(0);
                if cov == 0 { continue; }
                let px = gx + ox;
                if px < 0 || px >= surf.w { continue; }
                if let Some(r) = clip { if px < r.x || px >= r.right() { continue; } }
                surf.blend(px, py, color, cov);
            }
        }
    }
    ((g.adv as i32 as f32) * scale).round() as i32
}

/// Draw one glyph. `y` is the line's ascender top.
pub fn draw_char(surf: &mut Surface, x: i32, y: i32, c: u8, size: Size, color: u32) -> i32 {
    draw_char_clip(surf, x, y, c, size, color, None)
}

fn draw_clip(
    surf: &mut Surface,
    x: i32,
    y: i32,
    s: &str,
    size: Size,
    color: u32,
    clip: Option<Rect>,
) -> i32 {
    let mut cx = x;
    for b in s.bytes() {
        cx += draw_char_clip(surf, cx, y, b, size, color, clip);
    }
    cx - x
}

pub fn draw(surf: &mut Surface, x: i32, y: i32, s: &str, size: Size, color: u32) -> i32 {
    draw_clip(surf, x, y, s, size, color, None)
}

pub fn draw_in(
    surf: &mut Surface,
    clip: Rect,
    x: i32,
    y: i32,
    s: &str,
    size: Size,
    color: u32,
) -> i32 {
    draw_clip(surf, x, y, s, size, color, Some(clip))
}

pub fn draw_centered(surf: &mut Surface, cx: i32, y: i32, s: &str, size: Size, color: u32) {
    let w = width(s, size);
    draw(surf, cx - w / 2, y, s, size, color);
}

/// Width of text rendered with an integer pixel scale.
pub fn width_scaled(s: &str, size: Size, scale: i32) -> i32 {
    width(s, size) * scale.max(1)
}

/// Draw text with nearest-neighbour integer scaling (lock-screen clock).
pub fn draw_scaled(
    surf: &mut Surface,
    x: i32,
    y: i32,
    s: &str,
    size: Size,
    color: u32,
    scale: i32,
) -> i32 {
    let scale = scale.max(1);
    let mut cx = x;
    for b in s.bytes() {
        let g = glyph(size, b);
        let gx = cx + g.left as i32 * scale;
        let gy = y + g.top as i32 * scale;
        let w = g.w as i32;
        let h = g.h as i32;
        let off = g.off as usize;
        for yy in 0..h {
            for xx in 0..w {
                let cov = bm::BM_BLOB.get(off + (yy * w + xx) as usize).copied().unwrap_or(0);
                if cov == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        surf.blend(
                            gx + xx * scale + sx,
                            gy + yy * scale + sy,
                            color,
                            cov,
                        );
                    }
                }
            }
        }
        cx += g.adv as i32 * scale;
    }
    cx - x
}

pub fn draw_centered_scaled(
    surf: &mut Surface,
    cx: i32,
    y: i32,
    s: &str,
    size: Size,
    color: u32,
    scale: i32,
) {
    let w = width_scaled(s, size, scale);
    draw_scaled(surf, cx - w / 2, y, s, size, color, scale);
}

pub fn draw_right(surf: &mut Surface, rx: i32, y: i32, s: &str, size: Size, color: u32) {
    let w = width(s, size);
    draw(surf, rx - w, y, s, size, color);
}
