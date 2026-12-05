//! Vector font rasterizer (Product Sans outlines) with anti-aliasing + cache.
//!
//! Layer 2 of the font pipeline. `fonts_generated.rs` provides glyph outlines
//! (flattened at build time). `font.rs` provides the API. No allocation, no
//! TTF parser in the kernel. Correct baseline, clamping, and bounds-checking.

#![allow(dead_code)]

use crate::fonts_generated as gen;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FaceId { Regular, Bold, Italic, BoldItalic, Marlett }

const CACHE_W: usize = 64;
const CACHE_H: usize = 64;
const CACHE_BYTES: usize = CACHE_W * CACHE_H;
const CACHE_SLOTS: usize = 256;

#[derive(Clone, Copy)]
struct CachedGlyph {
    key: u64,
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    bits: [u8; CACHE_BYTES],
}

static mut CACHE: [CachedGlyph; CACHE_SLOTS] =
    [CachedGlyph { key: u64::MAX, left: 0, top: 0, w: 0, h: 0, bits: [0; CACHE_BYTES] }; CACHE_SLOTS];
static mut CACHE_NEXT: usize = 0;

#[inline]
fn face_index(f: FaceId) -> usize {
    match f { FaceId::Regular => 0, FaceId::Bold => 1, FaceId::Italic => 2, FaceId::BoldItalic => 3, FaceId::Marlett => 4 }
}

#[inline]
fn face_glyphs(f: FaceId) -> &'static [gen::OutlineGlyph; 95] {
    match f {
        FaceId::Regular => &gen::PS_REGULAR,
        FaceId::Bold => &gen::PS_BOLD,
        FaceId::Italic => &gen::PS_ITALIC,
        FaceId::BoldItalic => &gen::PS_BOLD_ITALIC,
        FaceId::Marlett => &gen::MARLETT,
    }
}

#[inline]
fn face_meta(f: FaceId) -> (i32, i32) {
    let (_, upem, cap) = gen::FONT_META[face_index(f)];
    (upem, cap)
}

#[inline]
fn glyph_index(c: u8) -> usize { if (0x20..=0x7E).contains(&c) { (c - 0x20) as usize } else { 0 } }

#[inline]
fn cache_key(f: FaceId, c: u8, px: i32) -> u64 {
    (face_index(f) as u64) << 24 | (c as u64) << 16 | ((px & 0xFFFF) as u64)
}

// ---- integer float helpers (no_std) ---------------------------------------
#[inline] fn f_floor(v: f32) -> i32 { let i = v as i32; if (i as f32) > v { i - 1 } else { i } }
#[inline] fn f_ceil(v: f32) -> i32 { let i = v as i32; if (i as f32) < v { i + 1 } else { i } }
#[inline] fn clampf(v: f32, lo: f32, hi: f32) -> f32 { if v < lo { lo } else if v > hi { hi } else { v } }

/// Rasterize one glyph at pixel size `px` into a coverage bitmap.
/// Returns (left, top, w, h); baseline/cap origin handled by generated data.
fn rasterize(g: &'static gen::OutlineGlyph, px: i32, upem: i32,
             out: &mut [u8; CACHE_BYTES]) -> (i32, i32, usize, usize) {
    let scale = px as f32 / upem as f32;
    let mut minx = f32::INFINITY; let mut miny = f32::INFINITY;
    let mut maxx = f32::NEG_INFINITY; let mut maxy = f32::NEG_INFINITY;
    for cont in g.contours {
        for &(x, y) in cont.iter() {
            let sx = x as f32 * scale; let sy = y as f32 * scale;
            if sx < minx { minx = sx; } if sx > maxx { maxx = sx; }
            if sy < miny { miny = sy; } if sy > maxy { maxy = sy; }
        }
    }
    for v in out.iter_mut() { *v = 0; }
    if !minx.is_finite() || maxx < minx { return (0, 0, 0, 0); }

    let ox = f_floor(minx); let oy = f_floor(miny);
    let w = (f_ceil(maxx - minx) as usize + 2).min(CACHE_W);
    let h = (f_ceil(maxy - miny) as usize + 2).min(CACHE_H);

    let mut xs: [f32; 64] = [0.0; 64];
    let py_start = oy; let py_end = oy + h as i32;
    let mut row = py_start;
    while row <= py_end {
        let scan = row as f32 + 0.5;
        let mut nx = 0usize;
        for cont in g.contours {
            let n = cont.len(); if n < 2 { continue; }
            let mut i = 0;
            while i < n {
                let (x0, y0) = cont[i]; let (x1, y1) = cont[(i + 1) % n];
                let sy0 = y0 as f32 * scale; let sy1 = y1 as f32 * scale;
                if (sy0 <= scan && sy1 > scan) || (sy1 <= scan && sy0 > scan) {
                    let t = (scan - sy0) / (sy1 - sy0);
                    let ix = x0 as f32 * scale + t * (x1 as f32 - x0 as f32) * scale;
                    if nx < xs.len() { xs[nx] = ix; nx += 1; }
                }
                i += 1;
            }
        }
        let mut a = 1;
        while a < nx { let v = xs[a]; let mut b = a; while b > 0 && xs[b - 1] > v { xs[b] = xs[b - 1]; b -= 1; } xs[b] = v; a += 1; }
        let mut p = 0;
        while p + 1 < nx {
            let x0 = clampf(xs[p], ox as f32, ox as f32 + w as f32);
            let x1 = clampf(xs[p + 1], ox as f32, ox as f32 + w as f32);
            let mut x = f_ceil(x0);
            while (x as f32) < x1 {
                let col = (x - ox) as usize; let yy = (row - oy) as usize;
                if col < w && yy < h {
                    let idx = yy * CACHE_W + col;
                    if idx < out.len() { out[idx] = 255; }
                }
                x += 1;
            }
            p += 2;
        }
        row += 1;
    }

    // anti-aliasing: 3x3 box blur on coverage
    let mut tmp = [0u8; CACHE_BYTES];
    for i in 0..(w * h).min(out.len()) { tmp[i] = out[i]; }
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0u32;
            for dy in 0..3i32 { let yy = y as i32 + dy - 1;
                for dx in 0..3i32 { let xx = x as i32 + dx - 1;
                    if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                        acc += tmp[yy as usize * CACHE_W + xx as usize] as u32;
                    }
                }
            }
            let idx = y * CACHE_W + x;
            if idx < out.len() { out[idx] = (acc / 9) as u8; }
        }
    }
    (ox, oy, w, h)
}

#[inline]
fn blit(buf: &mut [u32], stride: usize, sw: i32, sh: i32,
        x: i32, y: i32, w: usize, h: usize, bits: &[u8], color: u32) {
    for yy in 0..h {
        let py = y + yy as i32; if py < 0 || py >= sh { continue; }
        for xx in 0..w {
            let bi = yy * CACHE_W + xx;
            if bi >= bits.len() { continue; }
            let cov = bits[bi]; if cov == 0 { continue; }
            let px = x + xx as i32; if px < 0 || px >= sw { continue; }
            let idx = py as usize * stride + px as usize; if idx >= buf.len() { continue; }
            if cov == 255 { buf[idx] = color; }
            else {
                let ca = cov as u32; let inv = 255 - ca;
                let r = (((color >> 16) & 0xFF) * ca + ((buf[idx] >> 16) & 0xFF) * inv) / 255;
                let g = (((color >> 8) & 0xFF) * ca + ((buf[idx] >> 8) & 0xFF) * inv) / 255;
                let b = ((color & 0xFF) * ca + (buf[idx] & 0xFF) * inv) / 255;
                buf[idx] = (r << 16) | (g << 8) | b;
            }
        }
    }
}

/// Draw a Product Sans character; returns advance in pixels.
pub fn draw_char(buf: &mut [u32], stride: usize, sw: i32, sh: i32,
                 x: i32, y: i32, c: u8, px: i32, color: u32, f: FaceId,
                 bold: bool, _italic: bool) -> i32 {
    let key = cache_key(f, c, px);
    let (upem, _cap) = face_meta(f);
    let gs = face_glyphs(f);
    let g = &gs[glyph_index(c)];
    let adv = ((g.adv as f32 * px as f32 / upem as f32) as i32).max(1);
    let _ = bold;

    unsafe {
        let cache = &mut *core::ptr::addr_of_mut!(CACHE);
        let mut found = None;
        for i in 0..CACHE_SLOTS { if cache[i].key == key { found = Some(i); break; } }
        let slot = match found {
            Some(i) => i,
            None => {
                let i = *core::ptr::addr_of!(CACHE_NEXT);
                *core::ptr::addr_of_mut!(CACHE_NEXT) = (i + 1) % CACHE_SLOTS;
                let (left, top, w, h) = rasterize(g, px, upem, &mut cache[i].bits);
                cache[i].left = left; cache[i].top = top; cache[i].w = w; cache[i].h = h; cache[i].key = key;
                i
            }
        };
        let e = &cache[slot];
        blit(buf, stride, sw, sh, x + e.left, y + e.top, e.w, e.h, &e.bits, color);
    }
    adv
}

#[inline]
pub fn advance_px(c: u8, px: i32, f: FaceId) -> i32 {
    let (upem, _) = face_meta(f);
    let g = &face_glyphs(f)[glyph_index(c)];
    ((g.adv as f32 * px as f32 / upem as f32) as i32).max(1)
}

#[inline]
pub fn str_width(s: &str, px: i32, f: FaceId) -> i32 { s.bytes().map(|b| advance_px(b, px, f)).sum() }
