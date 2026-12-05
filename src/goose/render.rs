//! **Goose renderer — rewritten.** Runtime-resizable 32-bit ARGB framebuffer,
//! **logical render resolution separate from hardware pitch**, cached gradient,
//! **bounds-checked** drawing, fast 1:1 + nearest-neighbor **`present`** scaling
//! (DPI + resizable + QEMU), **liquid glass** + **Metro**. **no per-frame alloc.**
//! **Any size/resolution**, **correct widths/heights**, cached glass blur,
//! bulk present, 240 FPS target.

#![allow(dead_code)]

use alloc::vec::Vec;

pub const DEFAULT_W: usize = 1920;
pub const DEFAULT_H: usize = 1080;
/// Logical resolution never drops below the Windows-11-style baseline.
pub const MIN_W: usize = 1280;
pub const MIN_H: usize = 720;
pub const DEFAULT_FB_ADDR: usize = 0xFD00_0000;
pub const DEFAULT_DPI_SCALE: f32 = 1.0;

pub struct Renderer {
    pub fb: *mut u32,
    pub width: usize,    // logical render width
    pub height: usize,   // logical render height
    pub pitch: usize,    // hardware pitch, pixels
    pub fb_width: usize, // hardware width
    pub fb_height: usize,// hardware height
    pub dpi_scale: f32,
}

static mut RENDERER: Renderer = Renderer { fb: DEFAULT_FB_ADDR as *mut u32, width: DEFAULT_W, height: DEFAULT_H, pitch: DEFAULT_W, fb_width: DEFAULT_W, fb_height: DEFAULT_H, dpi_scale: DEFAULT_DPI_SCALE };
static mut BACKBUFFER: Vec<u32> = Vec::new();
static mut GRADIENT: Vec<u32> = Vec::new();
/// Pre-blurred wallpaper: liquid glass samples this instead of blurring every
/// widget every frame (the old per-frame box blur was the main FPS killer).
static mut BLURRED: Vec<u32> = Vec::new();
static mut BLUR_SRC: Vec<u32> = Vec::new();
static mut BLUR_TMP: Vec<u32> = Vec::new();
/// Optional shadow copy of the scene. With more RAM we diff against this and
/// write only changed pixels to the (slow, MMIO) QEMU framebuffer.
static mut SHADOW: Vec<u32> = Vec::new();
static mut CACHE_LEVEL: u8 = 1; // 0=compact, 1=cached scene, 2=dirty-rect shadow
static mut GENERATION: u64 = 1;

// ---- geometry -------------------------------------------------------------

pub fn width() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).width } }
pub fn height() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).height } }
pub fn hw_pitch() -> usize { pitch() }
pub fn pitch() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).pitch } }
pub fn fb_width() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).fb_width } }
pub fn fb_height() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).fb_height } }
pub fn fb_addr() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).fb as usize } }
pub fn dpi() -> f32 { unsafe { (*core::ptr::addr_of!(RENDERER)).dpi_scale } }
pub fn renderer() -> &'static Renderer { unsafe { &*core::ptr::addr_of!(RENDERER) } }
pub fn generation() -> u64 { unsafe { GENERATION } }
pub fn cache_level() -> u8 { unsafe { CACHE_LEVEL } }

/// Pick a render cache profile from detected RAM. Bigger RAM => more cache:
/// level 2 keeps a shadow frame so only dirty pixels are pushed to the
/// framebuffer (a large win under TCG). 100 MB already gets level 1.
pub fn set_cache_policy(ram_bytes: usize) {
    let mb = ram_bytes / (1024 * 1024);
    let level = if mb >= 192 { 2 } else if mb >= 64 { 1 } else { 0 };
    unsafe { CACHE_LEVEL = level; }
    crate::kprintln!("[render] RAM={} MB -> cache level {} ({})", mb, level,
        if level >= 2 { "shadow dirty-rect present" } else if level == 1 { "cached scene + live cursor" } else { "compact" });
}

pub fn init(fb_addr: usize, w: usize, h: usize, pitch_bytes: usize) {
    init_logical(fb_addr, w, h, pitch_bytes, w, h);
}

/// Like `init`, but render at a smaller logical size and let `present` scale
/// up to the hardware framebuffer (used on low-RAM machines).
pub fn init_logical(fb_addr: usize, fw: usize, fh: usize, pitch_bytes: usize, lw: usize, lh: usize) {
    set_framebuffer(fb_addr);
    let pitch_px = if pitch_bytes >= 4 { pitch_bytes / 4 } else { fw.max(1) };
    set_resolution(lw.max(1), lh.max(1));
    set_hw_resolution(fw.max(1), fh.max(1), pitch_px.max(1));
}
pub fn set_framebuffer(addr: usize) { unsafe { (*core::ptr::addr_of_mut!(RENDERER)).fb = addr as *mut u32; } }
pub fn set_pitch_pixels(px: usize) { unsafe { (*core::ptr::addr_of_mut!(RENDERER)).pitch = px.max(1); } }
pub fn set_hw_resolution(fb_width: usize, fb_height: usize, pitch_px: usize) {
    unsafe { let r = core::ptr::addr_of_mut!(RENDERER); (*r).fb_width = fb_width.max(1); (*r).fb_height = fb_height.max(1); (*r).pitch = pitch_px.max(1); }
}

/// **Resizable**: any size; realloc + rebuild gradient; clamp mouse.
pub fn set_resolution(w: usize, h: usize) {
    let w = w.max(MIN_W); let h = h.max(MIN_H);
    set_resolution_raw(w, h);
}

/// Logical resolution without the minimum clamp (used by DPI scaling so
/// 1920x1080 @ 2x can render at 960x540 and scale up 2x to hardware).
pub fn set_resolution_raw(w: usize, h: usize) {
    let w = w.max(1); let h = h.max(1);
    // No-op if unchanged AND buffers already sized: avoids full realloc +
    // gradient rebuild + redraw. But never skip initial allocation.
    let need = w.saturating_mul(h);
    unsafe {
        let r = &*core::ptr::addr_of!(RENDERER);
        let sized = core::ptr::addr_of!(BACKBUFFER).read().len() >= need
            && core::ptr::addr_of!(GRADIENT).read().len() >= need
            && core::ptr::addr_of!(BLURRED).read().len() >= need;
        if r.width == w && r.height == h && sized { return; }
    }
    unsafe {
        let r = core::ptr::addr_of_mut!(RENDERER); (*r).width = w; (*r).height = h;
        let n = w.saturating_mul(h);
        // Reuse buffers when capacity already suffices; only grow when needed.
        let bb = &mut *core::ptr::addr_of_mut!(BACKBUFFER); if bb.len() < n { bb.resize(n, 0); }
        let g = &mut *core::ptr::addr_of_mut!(GRADIENT); if g.len() < n { g.resize(n, 0); }
        let b = &mut *core::ptr::addr_of_mut!(BLURRED); if b.len() < n { b.resize(n, 0); }
        let s = &mut *core::ptr::addr_of_mut!(SHADOW); if s.len() < n { s.resize(n, 0); }
        GENERATION = GENERATION.wrapping_add(1);
        crate::goose::cursor::clear_live();
    }
    rebuild_gradient();
    crate::mouse::set_screen(w as i32, h as i32);
    unsafe {
        let glen = core::ptr::addr_of!(GRADIENT).read().len();
        let blen = core::ptr::addr_of!(BACKBUFFER).read().len();
    }
}

/// **DPI**: render at hardware/dpi, scale on `present`. Reads hw before mutating.
pub fn set_dpi(scale: f32) {
    let sc = if scale < 0.25 { 0.25 } else { scale };
    let r = renderer();
    if r.dpi_scale == sc { return; }                 // already at this DPI
    let (fw, fh) = (r.fb_width, r.fb_height);
    unsafe { (*core::ptr::addr_of_mut!(RENDERER)).dpi_scale = sc; }
    set_resolution_raw(((fw as f32 / sc) as usize).max(1), ((fh as f32 / sc) as usize).max(1));
}
pub fn auto_dpi() {
    let r = renderer();
    let sx = r.fb_width as f32 / r.width.max(1) as f32; let sy = r.fb_height as f32 / r.height.max(1) as f32;
    let s = if sx > sy { sx } else { sy };
    set_dpi(if s >= 1.75 { 2.0 } else if s >= 1.25 { 1.5 } else { 1.0 });
}

// ---- buffers --------------------------------------------------------------

pub fn backbuffer() -> &'static mut [u32] { unsafe { &mut *core::ptr::addr_of_mut!(BACKBUFFER) } }

#[allow(static_mut_refs)]
fn blurred_slice() -> &'static [u32] { unsafe { &*core::ptr::addr_of!(BLURRED) } }

// ---- color ----------------------------------------------------------------

#[inline(always)]
pub fn alpha_blend(fg: u32, bg: u32, alpha: u8) -> u32 {
    let a = alpha as u32; let inv = 255 - a;
    let r = (((fg >> 16) & 0xFF) * a + ((bg >> 16) & 0xFF) * inv) >> 8;
    let g = (((fg >> 8) & 0xFF) * a + ((bg >> 8) & 0xFF) * inv) >> 8;
    let b = ((fg & 0xFF) * a + (bg & 0xFF) * inv) >> 8;
    (r << 16) | (g << 8) | b
}

// ---- background -----------------------------------------------------------

/// Sample the embedded Win11-SE wallpaper (nearest-neighbor scale).
fn wallpaper_pixel(x: usize, y: usize, sw: usize, sh: usize) -> u32 {
    use crate::wallpaper_generated::{WALLPAPER, WP_W, WP_H};
    let sx = (x * WP_W / sw.max(1)).min(WP_W - 1);
    let sy = (y * WP_H / sh.max(1)).min(WP_H - 1);
    WALLPAPER[sy * WP_W + sx]
}

#[allow(dead_code)]
fn gradient_pixel(x: usize, y: usize, sw: usize, sh: usize) -> u32 {
    let sh1 = sh.max(1) as i32; let sw1 = sw.max(1) as i32;
    let xf = x as i32; let yf = y as i32;
    // Windows 11 SE-inspired soft bloom: light blue/cyan/purple/pink.
    let mut r = 78 + (xf * 40) / sw1 - (yf * 18) / sh1;
    let mut g = 140 + (xf * 35) / sw1 + (yf * 10) / sh1;
    let mut b = 210 + (yf * 25) / sh1 + (xf * 10) / sw1;

    let dx1 = xf - (sw1 * 2 / 3); let dy1 = yf - (sh1 / 3);
    let d1 = (dx1 * dx1 + dy1 * dy1) / 72;
    let c1 = (2600i32.saturating_sub(d1)).max(0) / 26;
    r += c1 / 5; g += c1; b += c1; // cyan

    let dx2 = xf - (sw1 / 3); let dy2 = yf - (sh1 * 2 / 3);
    let d2 = (dx2 * dx2 + dy2 * dy2) / 72;
    let c2 = (2200i32.saturating_sub(d2)).max(0) / 28;
    r += c2; g += c2 / 3; b += c2; // purple/pink

    let dx3 = xf - (sw1 / 2); let dy3 = yf - (sh1 / 2);
    let d3 = (dx3 * dx3 + dy3 * dy3) / 90;
    let c3 = (1600i32.saturating_sub(d3)).max(0) / 40;
    r += c3; g += c3; b += c3 / 3; // warm center

    let r = r.clamp(0, 255) as u32;
    let g = g.clamp(0, 255) as u32;
    let b = b.clamp(0, 255) as u32;
    (r << 16) | (g << 8) | b
}

#[inline(always)]
fn avg3(a: u32, b: u32, c: u32) -> u32 {
    let r = ((a >> 16) & 0xFF) + ((b >> 16) & 0xFF) + ((c >> 16) & 0xFF);
    let g = ((a >> 8) & 0xFF) + ((b >> 8) & 0xFF) + ((c >> 8) & 0xFF);
    let b2 = (a & 0xFF) + (b & 0xFF) + (c & 0xFF);
    ((r / 3) << 16) | ((g / 3) << 8) | (b2 / 3)
}

/// Build the wallpaper once (on init/resize), plus its cached 3x3 blur.
/// Liquid glass reads `BLURRED` instead of blurring widgets at 240 FPS.
pub fn rebuild_gradient() {
    let sw = width(); let sh = height(); let n = sw * sh;
    unsafe {
        let g = &mut *core::ptr::addr_of_mut!(GRADIENT);
        if g.len() < n { g.resize(n, 0); }
        for y in 0..sh { for x in 0..sw { g[y * sw + x] = wallpaper_pixel(x, y, sw, sh); } }

        let tmp = &mut *core::ptr::addr_of_mut!(BLUR_SRC);
        if tmp.len() < n { tmp.resize(n, 0); }
        let blurred = &mut *core::ptr::addr_of_mut!(BLURRED);
        if blurred.len() < n { blurred.resize(n, 0); }

        // horizontal pass
        for y in 0..sh {
            let row = y * sw;
            for x in 0..sw {
                let l = g[row + x.saturating_sub(1)];
                let c = g[row + x];
                let r = g[row + (x + 1).min(sw - 1)];
                tmp[row + x] = avg3(l, c, r);
            }
        }
        // vertical pass
        for y in 0..sh {
            let row = y * sw;
            let up = y.saturating_sub(1) * sw;
            let dn = (y + 1).min(sh - 1) * sw;
            for x in 0..sw {
                blurred[row + x] = avg3(tmp[up + x], tmp[row + x], tmp[dn + x]);
            }
        }
    }
}

pub fn draw_background() {
    let sw = width(); let sh = height(); let n = sw * sh;
    unsafe {
        let bb = &mut *core::ptr::addr_of_mut!(BACKBUFFER);
        let g = &*core::ptr::addr_of!(GRADIENT);
        if g.len() >= n && bb.len() >= n { bb[..n].copy_from_slice(&g[..n]); }
    }
}

pub fn fill_gradient(buf: &mut [u32]) {
    let sw = width(); let sh = height(); let n = sw * sh; let lim = n.min(buf.len());
    for i in 0..lim { let x = i % sw; let y = i / sw; buf[i] = gradient_pixel(x, y, sw, sh); }
}

// ---- safe pixel + rect primitives (correct widths/heights, clamped) -------

#[inline] pub fn put_px(buf: &mut [u32], stride: usize, sw: i32, sh: i32, x: i32, y: i32, color: u32) {
    if x >= 0 && y >= 0 && x < sw && y < sh {
        let idx = y as usize * stride + x as usize; if idx < buf.len() { buf[idx] = color; }
    }
}

fn clip_rect(x: i32, y: i32, w: i32, h: i32, sw: i32, sh: i32) -> Option<(i32, i32, i32, i32)> {
    if w <= 0 || h <= 0 { return None; }
    let x0 = x.max(0); let y0 = y.max(0); let x1 = (x + w).min(sw); let y1 = (y + h).min(sh);
    if x1 <= x0 || y1 <= y0 { None } else { Some((x0, y0, x1, y1)) }
}

extern "C" {
    fn asm_fill_rect(buf: *mut u32, stride: i32, sw: i32, sh: i32,
                     x: i32, y: i32, w: i32, h: i32, color: u32);
}

pub fn draw_rect(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32) {
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    if stride == 0 || w <= 0 || h <= 0 { return; }
    let x0 = x.max(0); let y0 = y.max(0); let x1 = (x + w).min(sw); let y1 = (y + h).min(sh);
    let mut row = y0;
    while row < y1 {
        let ro = row as usize * stride;
        let mut col = x0;
        while col < x1 { let idx = ro + col as usize; if idx < buf.len() { buf[idx] = color; } col += 1; }
        row += 1;
    }
}

pub fn draw_glass_rect(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, alpha: u8, tint: u32) {
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    if stride == 0 { return; }
    if let Some((x0, y0, x1, y1)) = clip_rect(x, y, w, h, sw, sh) {
        let mut row = y0; while row < y1 { let ro = row as usize * stride; let mut col = x0; while col < x1 { let idx = ro + col as usize; if idx < buf.len() { buf[idx] = alpha_blend(tint, buf[idx], alpha); } col += 1; } row += 1; }
    }
}

#[inline] pub fn rounded_inside(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, r: i32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h { return false; }
    let r = r.min(w / 2).min(h / 2); if r <= 0 { return true; }
    let cx = if px < x + r { x + r } else if px >= x + w - r { x + w - r - 1 } else { px };
    let cy = if py < y + r { y + r } else if py >= y + h - r { y + h - r - 1 } else { py };
    let dx = px - cx; let dy = py - cy; dx * dx + dy * dy <= r * r
}

pub fn draw_rounded_rect(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32, color: u32) {
    if radius <= 0 { draw_rect(buf, x, y, w, h, color); return; }
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    if w <= 0 || h <= 0 || stride == 0 { return; }
    let r = radius.min(w / 2).min(h / 2).max(0);
    let r2 = r * r;
    if let Some((x0, y0, x1, y1)) = clip_rect(x, y, w, h, sw, sh) {
        let mut row = y0;
        while row < y1 {
            let ro = row as usize * stride;
            let rel_y = row - y; let from_bottom = (y + h - 1 - row).max(0);
            let in_ty = rel_y < r; let in_by = from_bottom < r;
            let mut col = x0;
            while col < x1 {
                let rel_x = col - x; let from_right = (x + w - 1 - col).max(0);
                let in_lx = rel_x < r; let in_rx = from_right < r;
                let inside = if r > 0 && (in_ty || in_by) && (in_lx || in_rx) {
                    let cxr = if in_lx { x + r } else { x + w - r - 1 };
                    let cyr = if in_ty { y + r } else { y + h - r - 1 };
                    let dx = col - cxr; let dy = row - cyr;
                    dx * dx + dy * dy <= r2
                } else { true };
                if inside {
                    let idx = ro + col as usize;
                    if idx < buf.len() { buf[idx] = color; }
                }
                col += 1;
            }
            row += 1;
        }
    }
}

// ---- box blur (reused scratch, no alloc, bounds-checked) ------------------

pub fn box_blur_region(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32) {
    if radius <= 0 || w <= 0 || h <= 0 { return; }
    let sw = width() as i32; let sh = height() as i32; let stride = width(); if stride == 0 { return; }
    let (x0, y0, x1, y1) = match clip_rect(x, y, w, h, sw, sh) { Some(c) => c, None => return };
    let rw = (x1 - x0) as usize; let rh = (y1 - y0) as usize; let need = rw * rh;
    unsafe {
        let srcv = &mut *core::ptr::addr_of_mut!(BLUR_SRC); let tmpv = &mut *core::ptr::addr_of_mut!(BLUR_TMP);
        if srcv.len() < need { srcv.resize(need, 0); } if tmpv.len() < need { tmpv.resize(need, 0); }
        let src = &mut srcv[..need]; let tmp = &mut tmpv[..need]; let blen = buf.len();
        for j in 0..rh { for i in 0..rw { let idx = (y0 as usize + j) * stride + (x0 as usize + i); src[j * rw + i] = if idx < blen { buf[idx] } else { 0 }; } }
        let r = radius as i32;
        for j in 0..rh as i32 { for i in 0..rw as i32 { let (mut sr, mut sg, mut sb, mut n) = (0u32,0u32,0u32,0u32); let mut k=-r; while k<=r { let ii=(i+k).clamp(0,rw as i32-1) as usize; let p=src[j as usize*rw+ii]; sr+=(p>>16)&0xFF; sg+=(p>>8)&0xFF; sb+=p&0xFF; n+=1; k+=1; } tmp[j as usize*rw+i as usize]=((sr/n)<<16)|((sg/n)<<8)|(sb/n); } }
        for j in 0..rh as i32 { for i in 0..rw as i32 { let (mut sr, mut sg, mut sb, mut n) = (0u32,0u32,0u32,0u32); let mut k=-r; while k<=r { let jj=(j+k).clamp(0,rh as i32-1) as usize; let p=tmp[jj*rw+i as usize]; sr+=(p>>16)&0xFF; sg+=(p>>8)&0xFF; sb+=p&0xFF; n+=1; k+=1; } let idx=(y0 as usize+j as usize)*stride+(x0 as usize+i as usize); if idx<blen { buf[idx]=((sr/n)<<16)|((sg/n)<<8)|(sb/n); } } }
    }
}

// ---- liquid glass + metro -------------------------------------------------

pub fn draw_liquid_glass(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32, alpha: u8, tint: u32) {
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    if w <= 0 || h <= 0 || stride == 0 { return; }
    let (x0, y0, x1, y1) = match clip_rect(x, y, w, h, sw, sh) { Some(c) => c, None => return };

    // Fast frosted glass: blurred backdrop sample + tint + top sheen.
    // Avoids per-pixel neighbor rim checks for smoothness with multiple windows.
    let n = width() * height();
    let blurred = blurred_slice();
    let cached = blurred.len() >= n;
    let sheen = 0x00FFFFFF;
    let rim_dark = 0x000F172A;
    let h_top = (h / 2).max(1);
    let blen = buf.len();
    let r = radius.min(w / 2).min(h / 2).max(0);
    let r2 = r * r;

    let mut row = y0;
    while row < y1 {
        let ro = row as usize * stride;
        let rel_y = row - y;
        let from_bottom = (y + h - 1 - row).max(0);
        let in_top_corner = rel_y < r;
        let in_bottom_corner = from_bottom < r;
        let mut col = x0;
        while col < x1 {
            let rel_x = col - x;
            let from_right = (x + w - 1 - col).max(0);
            let in_left_corner = rel_x < r;
            let in_right_corner = from_right < r;
            let in_corner = (in_top_corner || in_bottom_corner) && (in_left_corner || in_right_corner);

            let mut inside = true;
            let edge;
            if in_corner && r > 0 {
                let cxr = if in_left_corner { x + r } else { x + w - r - 1 };
                let cyr = if in_top_corner { y + r } else { y + h - r - 1 };
                let dx = col - cxr;
                let dy = row - cyr;
                let d2 = dx * dx + dy * dy;
                inside = d2 <= r2;
                edge = inside && d2 >= (r - 1).max(0) * (r - 1).max(0);
            } else {
                edge = rel_x == 0 || from_right == 0 || rel_y == 0 || from_bottom == 0;
            }
            if inside {
                let idx = ro + col as usize;
                if idx < blen {
                    let bg = if cached { blurred[idx] } else { buf[idx] };
                    let mut c = alpha_blend(tint, bg, alpha);
                    if rel_y < h_top {
                        let sa = (40 - (rel_y * 40) / h_top).clamp(0, 40) as u8;
                        c = alpha_blend(sheen, c, sa);
                    }
                    if from_bottom < 8 {
                        let da = (12 - from_bottom * 2).clamp(0, 12) as u8;
                        c = alpha_blend(rim_dark, c, da);
                    }
                    if edge {
                        let top_edge = rel_y <= r / 2;
                        let edge_a = if top_edge { 90 } else { 30 };
                        let edge_c = if top_edge { sheen } else { rim_dark };
                        c = alpha_blend(edge_c, c, edge_a);
                    }
                    buf[idx] = c;
                }
            }
            col += 1;
        }
        row += 1;
    }
}

pub fn draw_metro_tile(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32, accent: u32) {
    draw_rounded_rect(buf, x, y, w, h, 2, color);
    let sw = width(); let sh = height(); let stride = width();
    let mut col = x.max(0); let sy = (y + h - 2).clamp(0, sh as i32 - 1);
    while col < (x + w).min(sw as i32) { let idx = sy as usize * stride + col as usize; if idx < buf.len() { buf[idx] = accent; } col += 1; }
}

// ---- present (fast 1:1 + nearest-neighbor scale; pitch-aware) -------------

#[allow(static_mut_refs)]
fn sync_shadow(bb: &[u32]) {
    unsafe {
        if CACHE_LEVEL < 2 { return; }
        let n = width() * height();
        let s = &mut *core::ptr::addr_of_mut!(SHADOW);
        if s.len() < n { s.clear(); s.resize(n, 0); }
        if bb.len() >= n { s[..n].copy_from_slice(&bb[..n]); }
    }
}

#[inline]
fn bilerp(c00: u32, c10: u32, c01: u32, c11: u32, tx: f32, ty: f32) -> u32 {
    let lerp = |a: u32, b: u32, t: f32| -> u32 { (a as f32 + (b as f32 - a as f32) * t) as u32 };
    let r0 = lerp(c00 & 0xFF0000, c10 & 0xFF0000, tx); let r1 = lerp(c01 & 0xFF0000, c11 & 0xFF0000, tx);
    let g0 = lerp(c00 & 0xFF00, c10 & 0xFF00, tx); let g1 = lerp(c01 & 0xFF00, c11 & 0xFF00, tx);
    let b0 = lerp(c00 & 0xFF, c10 & 0xFF, tx); let b1 = lerp(c01 & 0xFF, c11 & 0xFF, tx);
    (lerp(r0, r1, ty) & 0xFF0000) | (lerp(g0, g1, ty) & 0xFF00) | (lerp(b0, b1, ty) & 0xFF)
}

#[inline(always)]
unsafe fn hw_put(r: &Renderer, x: usize, y: usize, c: u32) {
    core::ptr::write_volatile(r.fb.add(y * r.pitch + x), c);
}

/// Present a logical rectangle (used for full frames and cursor restore).
pub fn present_rect(lx: i32, ly: i32, lw: i32, lh: i32) {
    unsafe {
        let r = &*core::ptr::addr_of!(RENDERER); let bb = &*core::ptr::addr_of!(BACKBUFFER);
        let w = r.width as i32; let h = r.height as i32;
        if w <= 0 || h <= 0 || bb.len() < (w as usize) * (h as usize) { return; }
        let x0 = lx.max(0); let y0 = ly.max(0);
        let x1 = (lx + lw).min(w); let y1 = (ly + lh).min(h);
        if x1 <= x0 || y1 <= y0 { return; }

        if r.fb_width == r.width && r.fb_height == r.height && r.pitch == r.width {
            let len = (x1 - x0) as usize;
            let mut y = y0 as usize;
            while y < y1 as usize {
                core::ptr::copy_nonoverlapping(
                    bb.as_ptr().add(y * r.width + x0 as usize),
                    r.fb.add(y * r.pitch + x0 as usize), len);
                y += 1;
            }
            return;
        }

        let dx0 = (x0 as usize * r.fb_width) / r.width;
        let dx1 = ((x1 as usize * r.fb_width) / r.width).max(dx0 + 1).min(r.pitch);
        let dy0 = (y0 as usize * r.fb_height) / r.height;
        let dy1 = ((y1 as usize * r.fb_height) / r.height).max(dy0 + 1).min(r.fb_height);
        let mut dy = dy0;
        let hw = r.width; let hh = r.height;
        while dy < dy1 {
            // bilinear sample position in logical space
            let fy = ((dy as f32 + 0.5) * hh as f32 / r.fb_height as f32 - 0.5).clamp(0.0, (hh - 1) as f32);
            let sy0 = fy as usize; let sy1 = (sy0 + 1).min(hh - 1);
            let ty = fy - sy0 as f32;
            let mut dx = dx0;
            while dx < dx1 {
                let fx = ((dx as f32 + 0.5) * hw as f32 / r.fb_width as f32 - 0.5).clamp(0.0, (hw - 1) as f32);
                let sx0 = fx as usize; let sx1 = (sx0 + 1).min(hw - 1);
                let tx = fx - sx0 as f32;
                // 4 neighbours
                let c00 = bb[sy0 * hw + sx0]; let c10 = bb[sy0 * hw + sx1];
                let c01 = bb[sy1 * hw + sx0]; let c11 = bb[sy1 * hw + sx1];
                hw_put(r, dx, dy, bilerp(c00, c10, c01, c11, tx, ty));
                dx += 1;
            }
            dy += 1;
        }
    }
}

pub fn present() {
    unsafe {
        let r = &*core::ptr::addr_of!(RENDERER); let bb = &*core::ptr::addr_of!(BACKBUFFER);
        let w = r.width; let h = r.height;
        if w == 0 || h == 0 || bb.len() < w * h { return; }
        if r.fb_width == w && r.fb_height == h && r.pitch == w {
            // Single bulk memcpy: one call instead of 720 row copies.
            core::ptr::copy_nonoverlapping(bb.as_ptr(), r.fb, w * h);
        } else {
            present_rect(0, 0, w as i32, h as i32);
        }
        sync_shadow(bb);
    }
}

/// With >=192 MB RAM we keep a shadow frame and push only changed pixels/rows.
/// MMIO framebuffer writes are the expensive part under TCG; this is the
/// concrete reason "bigger RAM = faster" here.
#[allow(static_mut_refs)]
pub fn present_smart() { if cache_level() >= 2 { present_dirty() } else { present() } }

pub fn present_dirty() {
    unsafe {
        let r = &*core::ptr::addr_of!(RENDERER); let bb = &*core::ptr::addr_of!(BACKBUFFER);
        let sh = &*core::ptr::addr_of!(SHADOW);
        let w = r.width; let h = r.height; let n = w * h;
        if CACHE_LEVEL < 2 || bb.len() < n || sh.len() < n { present(); return; }

        // If a large part of the scene changed (startup, Genie animation),
        // scanning is pure overhead: use the one-shot bulk present instead.
        // Sparse changes (hover, cursor-area repaint) take the dirty path.
        let mut samples = 0usize;
        let mut changed_samples = 0usize;
        let mut sy = 0usize;
        while sy < h {
            let base = sy * w;
            let mut sx = 0usize;
            while sx < w {
                samples += 1;
                if bb[base + sx] != sh[base + sx] { changed_samples += 1; break; }
                sx += 64;
            }
            sy += 8;
        }
        if samples > 0 && changed_samples * 3 > samples { present(); return; }

        if r.fb_width == w && r.fb_height == h && r.pitch == w {
            let mut y = 0usize;
            while y < h {
                let base = y * w;
                let mut changed = false;
                let mut x = 0usize;
                while x < w { if bb[base + x] != sh[base + x] { changed = true; break; } x += 1; }
                if changed {
                    core::ptr::copy_nonoverlapping(bb.as_ptr().add(base), r.fb.add(y * r.pitch), w);
                }
                y += 1;
            }
        } else {
            let mut dy = 0usize;
            while dy < r.fb_height {
                let sy = (dy * h) / r.fb_height;
                let mut dx = 0usize;
                while dx < r.fb_width.min(r.pitch) {
                    let sx = (dx * w) / r.fb_width;
                    let idx = sy * w + sx;
                    if bb[idx] != sh[idx] { hw_put(r, dx, dy, bb[idx]); }
                    dx += 1;
                }
                dy += 1;
            }
        }
        sync_shadow(bb);
    }
}

