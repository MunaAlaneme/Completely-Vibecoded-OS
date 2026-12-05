//! Grayscale anti-aliased bitmap font renderer (Product Sans atlas).
//! Transferred from the Goose OS no_std renderer; same metrics/baseline/no-crop logic.

use crate::font_generated as bm;
use crate::surface::{Rect, Surface};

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
        bm::SIZES[self.idx()] as i32
    }
    pub fn line_h(self) -> i32 {
        self.px() + self.px() / 3 + 2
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
    glyph(size, c).adv as i32
}

pub fn width(s: &str, size: Size) -> i32 {
    s.bytes().map(|b| advance(size, b)).sum()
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
    let gx = x + g.left as i32;
    let gy = y + g.top as i32;
    let w = g.w as i32;
    let h = g.h as i32;
    let off = g.off as usize;
    if w > 0 && h > 0 {
        for yy in 0..h {
            let py = gy + yy;
            if py < 0 || py >= surf.h {
                continue;
            }
            if let Some(r) = clip {
                if py < r.y || py >= r.bottom() {
                    continue;
                }
            }
            for xx in 0..w {
                let cov = bm::BM_BLOB.get(off + (yy * w + xx) as usize).copied().unwrap_or(0);
                if cov == 0 {
                    continue;
                }
                let px = gx + xx;
                if px < 0 || px >= surf.w {
                    continue;
                }
                if let Some(r) = clip {
                    if px < r.x || px >= r.right() {
                        continue;
                    }
                }
                surf.blend(px, py, color, cov);
            }
        }
    }
    g.adv as i32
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

pub fn draw_right(surf: &mut Surface, rx: i32, y: i32, s: &str, size: Size, color: u32) {
    let w = width(s, size);
    draw(surf, rx - w, y, s, size, color);
}
