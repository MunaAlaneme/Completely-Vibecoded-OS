//! **Fonts** — real Product Sans + Marlett, pre-rasterised by
//! `tools/gen_fonts.py` into tightly-cropped 1-bit bitmaps at 11/14/18/24 px.
//!
//! Every glyph stores its ink box (`w`,`h`), bearings (`xoff`,`yoff`) and
//! `advance`, so text is placed by its visible ink instead of by a padded
//! 14x18 cell. This fixes the old garbled glyphs (out-of-range bit shifts),
//! overlapping lines and inconsistent sizes. No TTF parser runs in the kernel.

#![allow(dead_code)]

pub use crate::fonts_generated::*;

/// Physical pixel sizes baked into the atlas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextSize { Small, Body, Title, Display }

impl TextSize {
    #[inline] pub fn index(self) -> usize {
        match self { TextSize::Small => 0, TextSize::Body => 1, TextSize::Title => 2, TextSize::Display => 3 }
    }
    #[inline] pub fn px(self) -> usize { SIZES[self.index()] }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FontFace {
    ProductSans,
    ProductSansBold,
    ProductSansItalic,
    ProductSansBoldItalic,
    Marlett,
}

impl FontFace {
    #[inline] fn index(self) -> usize {
        match self {
            FontFace::ProductSans => 0,
            FontFace::ProductSansBold => 1,
            FontFace::ProductSansItalic => 2,
            FontFace::ProductSansBoldItalic => 3,
            FontFace::Marlett => 4,
        }
    }
}

#[inline]
pub fn font(face: FontFace, size: TextSize) -> &'static Font {
    FONTS[size.index()][face.index()]
}

pub fn font_available(face: FontFace) -> bool {
    match face {
        FontFace::ProductSans => PS_REGULAR_AVAILABLE,
        FontFace::ProductSansBold => PS_BOLD_AVAILABLE,
        FontFace::ProductSansItalic => PS_ITALIC_AVAILABLE,
        FontFace::ProductSansBoldItalic => PS_BOLD_ITALIC_AVAILABLE,
        FontFace::Marlett => MARLETT_AVAILABLE,
    }
}

#[inline]
fn glyph_index(c: u8) -> Option<usize> {
    if (FIRST_CHAR..FIRST_CHAR + GLYPH_COUNT as u8).contains(&c) {
        Some((c - FIRST_CHAR) as usize)
    } else { None }
}

#[inline]
pub fn glyph(face: FontFace, size: TextSize, c: u8) -> Option<&'static Glyph> {
    let f = font(face, size);
    glyph_index(c).map(|i| &f.glyphs[i])
}

#[inline]
pub fn line_height(size: TextSize) -> usize { font(FontFace::ProductSans, size).line_h }

#[inline]
fn advance(face: FontFace, size: TextSize, c: u8) -> i32 {
    glyph(face, size, c).map(|g| g.advance as i32).unwrap_or(size.px() as i32 / 2)
}

pub fn str_width_face(s: &str, size: TextSize, face: FontFace) -> i32 {
    s.bytes().map(|b| advance(face, size, b)).sum()
}

#[inline]
pub fn str_width(s: &str, size: TextSize) -> i32 {
    str_width_face(s, size, FontFace::ProductSans)
}

/// Top bearing of a string: the smallest glyph `yoff`. `draw_str_*` uses this
/// so callers can pass the y of the **first visible pixel**, not a cell top.
fn top_bearing(s: &str, size: TextSize, face: FontFace) -> i16 {
    let mut top = i16::MAX;
    for b in s.bytes() {
        if let Some(g) = glyph(face, size, b) {
            if g.h > 0 && g.yoff < top { top = g.yoff; }
        }
    }
    if top == i16::MAX { 0 } else { top }
}

#[inline]
fn put(buf: &mut [u32], stride: usize, sw: usize, sh: usize, x: i32, y: i32, color: u32) {
    if x >= 0 && y >= 0 && (x as usize) < sw && (y as usize) < sh {
        buf[y as usize * stride + x as usize] = color;
    }
}

/// Draw `c` with pen origin at `(x,y)`. Returns the pen advance.
pub fn draw_char_face(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                      x: i32, y: i32, c: u8, size: TextSize,
                      color: u32, face: FontFace) -> i32 {
    let adv = advance(face, size, c);
    if let Some(g) = glyph(face, size, c) {
        let bpr = (g.w + 7) / 8;
        for row in 0..g.h {
            for col in 0..g.w {
                // Bits are MSB-left inside each byte. The old decoder shifted
                // by `g.w - 1 - col` (>= 8 for wide glyphs), which silently
                // dropped or duplicated pixels.
                let byte = g.bits[row * bpr + (col / 8)];
                if (byte >> (7 - (col & 7))) & 1 == 0 { continue; }
                put(buf, stride, sw, sh,
                    x + g.xoff as i32 + col as i32,
                    y + g.yoff as i32 + row as i32, color);
            }
        }
    }
    adv
}

/// Draw a string with its first ink pixel at `(x,y)`. Returns its width.
pub fn draw_str_face(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                     x: i32, y: i32, s: &str, size: TextSize,
                     color: u32, face: FontFace) -> i32 {
    let bias = top_bearing(s, size, face);
    let mut cx = x;
    for b in s.bytes() {
        draw_char_face(buf, stride, sw, sh, cx, y - bias as i32, b, size, color, face);
        cx += advance(face, size, b);
    }
    cx - x
}

#[inline]
pub fn draw_str(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                x: i32, y: i32, s: &str, size: TextSize, color: u32) -> i32 {
    draw_str_face(buf, stride, sw, sh, x, y, s, size, color, FontFace::ProductSans)
}

/// Draw a string horizontally centred on `cx` (ink top at `y`).
pub fn draw_str_centered(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                         cx: i32, y: i32, s: &str, size: TextSize,
                         color: u32, face: FontFace) {
    let x = cx - str_width_face(s, size, face) / 2;
    draw_str_face(buf, stride, sw, sh, x, y, s, size, color, face);
}

/// Draw a string right-aligned to `right` (ink top at `y`).
pub fn draw_str_right(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                      right: i32, y: i32, s: &str, size: TextSize,
                      color: u32, face: FontFace) {
    let x = right - str_width_face(s, size, face);
    draw_str_face(buf, stride, sw, sh, x, y, s, size, color, face);
}

#[inline]
pub fn draw_marlett(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                    x: i32, y: i32, c: u8, size: TextSize, color: u32) {
    draw_char_face(buf, stride, sw, sh, x, y, c, size, color, FontFace::Marlett);
}
