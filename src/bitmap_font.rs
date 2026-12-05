//! Bitmap font renderer: grayscale anti-aliased bitmap atlas (Product Sans).
//! No cropping, bounds-checked, correct baseline/size/position. no_std.

#![allow(dead_code)]

use crate::bitmap_font_generated as bm;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BmSize { Small, Body, Title, Display }

impl BmSize {
    #[inline] pub fn px(self) -> usize { match self { BmSize::Small => 11, BmSize::Body => 14, BmSize::Title => 18, BmSize::Display => 26 } }
    #[inline] fn idx(self) -> usize { match self { BmSize::Small => 0, BmSize::Body => 1, BmSize::Title => 2, BmSize::Display => 3 } }
}

#[inline]
fn glyph(size: BmSize, c: u8) -> &'static bm::BmGlyph {
    let c = if (bm::FIRST_CHAR..bm::FIRST_CHAR + bm::GLYPH_COUNT as u8).contains(&c) { c - bm::FIRST_CHAR } else { 0 };
    let i = size.idx() * bm::GLYPH_COUNT + c as usize;
    &bm::BM_GLYPHS[i]
}

#[inline]
pub fn advance(size: BmSize, c: u8) -> i32 { glyph(size, c).adv as i32 }
#[inline]
pub fn str_width(s: &str, size: BmSize) -> i32 { s.bytes().map(|b| advance(size, b)).sum() }
#[inline]
pub fn line_height(size: BmSize) -> usize { size.px() + 4 }

/// Draw one bitmap glyph (coverage alpha). No cropping.
pub fn draw_char(buf: &mut [u32], stride: usize, sw: i32, sh: i32,
                 x: i32, y: i32, c: u8, size: BmSize, color: u32) -> i32 {
    let g = glyph(size, c);
    let gx = x + g.left as i32; let gy = y + g.top as i32;
    let w = g.w as usize; let h = g.h as usize; let off = g.off as usize;
    for yy in 0..h {
        let py = gy + yy as i32; if py < 0 || py >= sh { continue; }
        for xx in 0..w {
            let cov = bm::BM_BLOB.get(off + yy * w + xx).copied().unwrap_or(0); if cov == 0 { continue; }
            let px = gx + xx as i32; if px < 0 || px >= sw { continue; }
            let idx = py as usize * stride + px as usize; if idx >= buf.len() { continue; }
            if cov == 255 { buf[idx] = color; }
            else { let inv = 255 - cov as u32; let r = (((color >> 16) & 0xFF) * cov as u32 + ((buf[idx] >> 16) & 0xFF) * inv) / 255; let gg = (((color >> 8) & 0xFF) * cov as u32 + ((buf[idx] >> 8) & 0xFF) * inv) / 255; let b = ((color & 0xFF) * cov as u32 + (buf[idx] & 0xFF) * inv) / 255; buf[idx] = (r << 16) | (gg << 8) | b; }
        }
    }
    g.adv as i32
}

#[inline]
pub fn draw_str(buf: &mut [u32], stride: usize, sw: i32, sh: i32, x: i32, y: i32, s: &str, size: BmSize, color: u32) -> i32 {
    let mut cx = x; for b in s.bytes() { cx += draw_char(buf, stride, sw, sh, cx, y, b, size, color); } cx - x
}
