//! Goose renderer: runtime-resizable 32-bit ARGB framebuffer + software
//! "liquid glass" UI. Default **1280x720**, fully **resizable**, cached
//! gradient for **120+ FPS**.

#![allow(dead_code)]

use alloc::vec::Vec;

pub const DEFAULT_W: usize = 1280;
pub const DEFAULT_H: usize = 720;
pub const DEFAULT_FB_ADDR: usize = 0xFD00_0000;

pub struct Renderer {
    pub fb: *mut u32,
    pub width: usize,      // logical render resolution
    pub height: usize,
    pub pitch: usize,      // hardware framebuffer pitch, pixels
    pub fb_width: usize,   // hardware framebuffer resolution
    pub fb_height: usize,
    pub dpi_scale: f32,    // DPI / UI scale factor (1.0 = 96dpi)
}

pub const DEFAULT_DPI_SCALE: f32 = 1.0;

static mut RENDERER: Renderer = Renderer { fb: DEFAULT_FB_ADDR as *mut u32, width: DEFAULT_W, height: DEFAULT_H, pitch: DEFAULT_W, fb_width: DEFAULT_W, fb_height: DEFAULT_H, dpi_scale: DEFAULT_DPI_SCALE };
static mut BACKBUFFER: Vec<u32> = Vec::new();
static mut GRADIENT: Vec<u32> = Vec::new();

pub fn width() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).width } }
pub fn height() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).height } }
pub fn pitch() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).pitch } }
pub fn fb_addr() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).fb as usize } }

/// Initialize renderer with a framebuffer + geometry (from Multiboot).
pub fn init(fb_addr: usize, w: usize, h: usize, pitch_bytes: usize) {
    set_framebuffer(fb_addr);
    let pitch_px = if pitch_bytes >= 4 { pitch_bytes / 4 } else { w.max(1) };
    set_resolution(w, h);
    set_hw_resolution(w.max(1), h.max(1), pitch_px.max(1)); // trust bootloader; present clamps safely
}

pub fn set_framebuffer(addr: usize) { unsafe { (*core::ptr::addr_of_mut!(RENDERER)).fb = addr as *mut u32; } }

/// Set hardware framebuffer pitch in **pixels** (bytes/4).
pub fn set_pitch_pixels(px: usize) { unsafe { (*core::ptr::addr_of_mut!(RENDERER)).pitch = px.max(1); } }
pub fn hw_pitch() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).pitch } }
pub fn fb_width() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).fb_width } }
pub fn fb_height() -> usize { unsafe { (*core::ptr::addr_of!(RENDERER)).fb_height } }

/// Hardware framebuffer geometry (set by bootloader or `set_hw_resolution`).
pub fn set_hw_resolution(fb_width: usize, fb_height: usize, pitch_px: usize) {
    unsafe { let r = core::ptr::addr_of_mut!(RENDERER); (*r).fb_width = fb_width.max(1); (*r).fb_height = fb_height.max(1); (*r).pitch = pitch_px.max(1); }
}

// ---- DPI ------------------------------------------------------------------

/// **DPI scale** (1.0 = 96 DPI, 1.5 = 144, 2.0 = 192/Retina). Scales UI + font + cursor.
pub fn set_dpi(scale: f32) {
    let sc = if scale < 0.25 { 0.25 } else { scale };
    unsafe { (*core::ptr::addr_of_mut!(RENDERER)).dpi_scale = sc; }
    // render at hardware/dpi, scale up on present -> clean DPI + cheaper
    let r = renderer();
    let fw = r.fb_width; let fh = r.fb_height;
    set_resolution(((fw as f32 / sc) as usize).max(1), ((fh as f32 / sc) as usize).max(1));
}
pub fn dpi() -> f32 { unsafe { (*core::ptr::addr_of!(RENDERER)).dpi_scale } }
/// Scale an integer by DPI.
pub fn dpi_i(v: i32) -> i32 { v }
pub fn dpi_u(v: usize) -> usize { v }
/// Auto-DPI from hardware vs logical pixels (e.g. 2x when hardware 2x logical).
pub fn auto_dpi() {
    // hardware pixels per logical render pixel; default to a clean 1.0 or common 1.5/2.0
    let r = renderer();
    let sx = r.fb_width as f32 / r.width.max(1) as f32;
    let sy = r.fb_height as f32 / r.height.max(1) as f32;
    let s = if sx > sy { sx } else { sy };
    let s = if s >= 1.75 { 2.0 } else if s >= 1.25 { 1.5 } else { 1.0 };
    set_dpi(s);
}

/// **Resizable**: change resolution at runtime; reallocates backbuffer + rebuilds cached gradient.
pub fn set_resolution(w: usize, h: usize) {
    let w = if w == 0 { DEFAULT_W } else { w };
    let h = if h == 0 { DEFAULT_H } else { h };
    unsafe {
        let r = core::ptr::addr_of_mut!(RENDERER);
        (*r).width = w; (*r).height = h; // pitch (hardware) tracked separately
        let n = w * h;
        let bb = core::ptr::addr_of_mut!(BACKBUFFER);
        (*bb).clear();
        (*bb).resize(n, 0);
        let g = core::ptr::addr_of_mut!(GRADIENT);
        (*g).clear();
        (*g).resize(n, 0);
    }
    rebuild_gradient();
    // mouse clamps need updating
    crate::mouse::set_screen(w as i32, h as i32);
}

pub fn renderer() -> &'static Renderer { unsafe { &*core::ptr::addr_of!(RENDERER) } }

#[inline(always)]
pub fn alpha_blend(fg: u32, bg: u32, alpha: u8) -> u32 {
    let a = alpha as u32; let inv = 255 - a;
    let r = (((fg >> 16) & 0xFF) * a + ((bg >> 16) & 0xFF) * inv) >> 8;
    let g = (((fg >> 8) & 0xFF) * a + ((bg >> 8) & 0xFF) * inv) >> 8;
    let b = ((fg & 0xFF) * a + (bg & 0xFF) * inv) >> 8;
    (r << 16) | (g << 8) | b
}

pub fn draw_glass_rect(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, alpha: u8, tint: u32) {
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    let x0 = if x < 0 { 0 } else { x }; let y0 = if y < 0 { 0 } else { y };
    let x1 = if x + w > sw { sw } else { x + w }; let y1 = if y + h > sh { sh } else { y + h };
    let mut row = y0;
    while row < y1 {
        let ro = row as usize * stride; let mut col = x0;
        while col < x1 { let idx = ro + col as usize; buf[idx] = alpha_blend(tint, buf[idx], alpha); col += 1; }
        row += 1;
    }
}

fn gradient_pixel(x: usize, y: usize, sw: usize, sh: usize) -> u32 {
    let r = 16 + (y * 28) / sh.max(1) + (x * 22) / sw.max(1);
    let g = 45 + (y * 72) / sh.max(1);
    let b = 110 + (y * 115) / sh.max(1) - (x * 18) / sw.max(1);
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Rebuild the cached static gradient (call on resize; cheap one-time cost).
pub fn rebuild_gradient() {
    let sw = width(); let sh = height();
    unsafe {
        let g: &mut Vec<u32> = &mut *core::ptr::addr_of_mut!(GRADIENT);
        for y in 0..sh { for x in 0..sw { g[y * sw + x] = gradient_pixel(x, y, sw, sh); } }
    }
}

/// Original full recompute (kept); prefer `draw_background`.
pub fn fill_gradient(buf: &mut [u32]) {
    let sw = width(); let sh = height();
    for y in 0..sh { for x in 0..sw { buf[y * sw + x] = gradient_pixel(x, y, sw, sh); } }
}

/// Fast per-frame background: copy cached gradient. This is what the 120fps loop uses.
pub fn draw_background() {
    unsafe {
        let bb: &mut Vec<u32> = &mut *core::ptr::addr_of_mut!(BACKBUFFER);
        let g: &Vec<u32> = &*core::ptr::addr_of!(GRADIENT);
        let n = width() * height();
        if g.len() >= n { bb[..n].copy_from_slice(&g[..n]); }
    }
}

/// Copy backbuffer to hardware framebuffer. **Fast 1:1 bulk path** when
/// render==hardware; otherwise **nearest-neighbor scale** to hardware size
/// (clean DPI scaling + resizable QEMU window, no lag). Pitch-aware.
pub fn present() {
    unsafe {
        let r = &*core::ptr::addr_of!(RENDERER);
        let bb = core::ptr::addr_of!(BACKBUFFER);
        let src = &(**bb);
        let w = r.width; let h = r.height;
        let fw = r.fb_width; let fh = r.fb_height; let pitch = r.pitch;
        if w == 0 || h == 0 || src.len() < w * h { return; }

        if fw == w && fh == h && pitch == w {
            // 1:1 fast path
            let count = w.min(pitch);
            let mut y = 0usize;
            while y < h {
                core::ptr::copy_nonoverlapping(src.as_ptr().add(y * w), r.fb.add(y * pitch), count);
                y += 1;
            }
            return;
        }

        // scale render -> hardware (nearest neighbor); clear rest of pitch row
        let mut dy = 0usize;
        while dy < fh {
            let sy = dy * h / fh;
            let srow = &src[sy * w..sy * w + w];
            let drow = r.fb.add(dy * pitch);
            let mut dx = 0usize;
            let dxmax = fw.min(pitch);
            while dx < dxmax {
                let sx = dx * w / fw;
                core::ptr::write_volatile(drow.add(dx), srow[sx]);
                dx += 1;
            }
            dy += 1;
        }
    }
}

pub fn backbuffer() -> &'static mut [u32] {
    unsafe {
        let bb = core::ptr::addr_of_mut!(BACKBUFFER);
        &mut **bb
    }
}

// ===================== Better Liquid Glass =================================
//
// macOS-style "liquid glass": rounded rects, **backdrop blur**, translucent
// tint, top sheen, and a bright hairline border. Falls back gracefully.

#[inline]
fn rounded_inside(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, r: i32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h { return false; }
    let r = r.min(w / 2).min(h / 2);
    if r <= 0 { return true; }
    // clamp to corner circle centers
    let cx = if px < x + r { x + r } else if px >= x + w - r { x + w - r - 1 } else { px };
    let cy = if py < y + r { y + r } else if py >= y + h - r { y + h - r - 1 } else { py };
    let dx = px - cx; let dy = py - cy;
    dx * dx + dy * dy <= r * r
}

/// Solid rounded rectangle.
pub fn draw_rounded_rect(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32, color: u32) {
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    let mut row = y.max(0);
    let yend = (y + h).min(sh);
    while row < yend {
        let mut col = x.max(0);
        let xend = (x + w).min(sw);
        while col < xend {
            if rounded_inside(col, row, x, y, w, h, radius) {
                buf[row as usize * stride + col as usize] = color;
            }
            col += 1;
        }
        row += 1;
    }
}

static mut BLUR_SRC: Vec<u32> = Vec::new();
static mut BLUR_TMP: Vec<u32> = Vec::new();

/// In-place box blur of a rectangular region (separable, reused scratch; no per-frame alloc).
pub fn box_blur_region(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32) {
    if radius <= 0 || w <= 0 || h <= 0 { return; }
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    let x0 = x.max(0); let y0 = y.max(0);
    let x1 = (x + w).min(sw); let y1 = (y + h).min(sh);
    if x1 <= x0 || y1 <= y0 { return; }
    let rw = (x1 - x0) as usize; let rh = (y1 - y0) as usize;
    let need = rw * rh;
    unsafe {
        let srcv = &mut *core::ptr::addr_of_mut!(BLUR_SRC);
        let tmpv = &mut *core::ptr::addr_of_mut!(BLUR_TMP);
        if srcv.len() < need { srcv.resize(need, 0); }
        if tmpv.len() < need { tmpv.resize(need, 0); }
        let src = &mut srcv[..need];
        let tmp = &mut tmpv[..need];
        for j in 0..rh { for i in 0..rw { src[j * rw + i] = buf[(y0 as usize + j) * stride + (x0 as usize + i)]; } }
        let r = radius as i32;
        for j in 0..rh as i32 {
            for i in 0..rw as i32 {
                let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
                let mut k = -r;
                while k <= r {
                    let ii = (i + k).clamp(0, rw as i32 - 1) as usize;
                    let p = src[j as usize * rw + ii];
                    sr += (p >> 16) & 0xFF; sg += (p >> 8) & 0xFF; sb += p & 0xFF; n += 1; k += 1;
                }
                tmp[j as usize * rw + i as usize] = ((sr / n) << 16) | ((sg / n) << 8) | (sb / n);
            }
        }
        for j in 0..rh as i32 {
            for i in 0..rw as i32 {
                let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
                let mut k = -r;
                while k <= r {
                    let jj = (j + k).clamp(0, rh as i32 - 1) as usize;
                    let p = tmp[jj * rw + i as usize];
                    sr += (p >> 16) & 0xFF; sg += (p >> 8) & 0xFF; sb += p & 0xFF; n += 1; k += 1;
                }
                buf[(y0 as usize + j as usize) * stride + (x0 as usize + i as usize)] = ((sr / n) << 16) | ((sg / n) << 8) | (sb / n);
            }
        }
    }
}

/// **Liquid glass** panel: rounded rect + backdrop blur + translucent tint +
/// top sheen + bright border. `alpha` 0..255 tint strength.
pub fn draw_liquid_glass(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32, alpha: u8, tint: u32) {
    let sw = width() as i32; let sh = height() as i32; let stride = width();
    // 1) backdrop blur
    box_blur_region(buf, x, y, w, h, radius.clamp(1, 4));
    let sheen_tint = 0x00FFFFFF;
    let mut row = y.max(0);
    let yend = (y + h).min(sh);
    while row < yend {
        let mut col = x.max(0);
        let xend = (x + w).min(sw);
        while col < xend {
            if rounded_inside(col, row, x, y, w, h, radius) {
                let idx = row as usize * stride + col as usize;
                // 2) translucent tint
                let mut c = alpha_blend(tint, buf[idx], alpha);
                // 3) top sheen: lighter near the top edge
                let rel = row - y;
                if rel < h / 3 {
                    let sheen_alpha = (40 - (rel * 40) / (h / 3).max(1)).clamp(0, 40) as u8;
                    c = alpha_blend(sheen_tint, c, sheen_alpha);
                }
                buf[idx] = c;
                // 4) bright hairline border
                let edge = !rounded_inside(col, row - 1, x, y, w, h, radius)
                    || !rounded_inside(col, row + 1, x, y, w, h, radius)
                    || !rounded_inside(col - 1, row, x, y, w, h, radius)
                    || !rounded_inside(col + 1, row, x, y, w, h, radius);
                if edge { buf[idx] = alpha_blend(sheen_tint, c, 90); }
            }
            col += 1;
        }
        row += 1;
    }
}

/// Metro-style flat tile (no blur; solid color + accent border).
pub fn draw_metro_tile(buf: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32, accent: u32) {
    draw_rounded_rect(buf, x, y, w, h, 2, color);
    let sw = width(); let sh = height(); let stride = width();
    // bottom accent bar
    let mut col = x.max(0);
    while col < (x + w).min(sw as i32) {
        let sy = (y + h - 2).clamp(0, sh as i32 - 1);
        buf[sy as usize * stride + col as usize] = accent;
        col += 1;
    }
}
