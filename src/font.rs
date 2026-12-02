//! Layered font front-end.
//!  - Early boot / panic: src/early_font.rs (self-contained bitmap font).
//!  - UI text: Product Sans outlines (src/fonts_generated.rs) rasterized at
//!    any size with a cache (src/vector_font.rs).
//!  - Shaping: ASCII/Latin subset (no HarfBuzz/BiDi in the no_std kernel).

#![allow(dead_code)]

use crate::vector_font as vf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextSize { Small, Body, Title, Display }

impl TextSize {
    #[inline] pub fn index(self) -> usize {
        match self { TextSize::Small => 0, TextSize::Body => 1, TextSize::Title => 2, TextSize::Display => 3 }
    }
    #[inline] pub fn px(self) -> usize { SIZES[self.index()] }
}

const SIZES: [usize; 4] = [11, 14, 18, 26];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FontFace {
    ProductSans,
    ProductSansBold,
    ProductSansItalic,
    ProductSansBoldItalic,
    Marlett,
}

#[inline]
fn face(f: FontFace) -> vf::FaceId {
    match f {
        FontFace::ProductSans => vf::FaceId::Regular,
        FontFace::ProductSansBold => vf::FaceId::Bold,
        FontFace::ProductSansItalic => vf::FaceId::Italic,
        FontFace::ProductSansBoldItalic => vf::FaceId::BoldItalic,
        FontFace::Marlett => vf::FaceId::Marlett,
    }
}

#[inline]
pub fn font_available(_face: FontFace) -> bool { true }

#[inline]
pub fn line_height(size: TextSize) -> usize { size.px() + 4 }

#[inline]
pub fn str_width_face(s: &str, size: TextSize, f: FontFace) -> i32 {
    vf::str_width(s, size.px() as i32, face(f))
}

#[inline]
pub fn str_width(s: &str, size: TextSize) -> i32 {
    str_width_face(s, size, FontFace::ProductSans)
}

#[inline]
pub fn draw_char_face(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                      x: i32, y: i32, c: u8, size: TextSize,
                      color: u32, f: FontFace) -> i32 {
    vf::draw_char(buf, stride, sw as i32, sh as i32, x, y, c,
                  size.px() as i32, color, face(f), false, false)
}

#[inline]
pub fn draw_str_face(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                     x: i32, y: i32, s: &str, size: TextSize,
                     color: u32, f: FontFace) -> i32 {
    let mut cx = x;
    for b in s.bytes() {
        cx += draw_char_face(buf, stride, sw, sh, cx, y, b, size, color, f);
    }
    cx - x
}

#[inline]
pub fn draw_str(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                x: i32, y: i32, s: &str, size: TextSize, color: u32) -> i32 {
    draw_str_face(buf, stride, sw, sh, x, y, s, size, color, FontFace::ProductSans)
}

#[inline]
pub fn draw_str_centered(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                         cx: i32, y: i32, s: &str, size: TextSize,
                         color: u32, f: FontFace) {
    let x = cx - str_width_face(s, size, f) / 2;
    draw_str_face(buf, stride, sw, sh, x, y, s, size, color, f);
}

#[inline]
pub fn draw_str_right(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                      right: i32, y: i32, s: &str, size: TextSize,
                      color: u32, f: FontFace) {
    let x = right - str_width_face(s, size, f);
    draw_str_face(buf, stride, sw, sh, x, y, s, size, color, f);
}

#[inline]
pub fn draw_marlett(buf: &mut [u32], stride: usize, sw: usize, sh: usize,
                    x: i32, y: i32, c: u8, size: TextSize, color: u32) {
    draw_char_face(buf, stride, sw, sh, x, y, c, size, color, FontFace::Marlett);
}
