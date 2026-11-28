//! Goose renderer: 32-bit ARGB framebuffer + software "liquid glass" UI.

#![allow(dead_code)]

use core::ptr::{addr_of_mut, addr_of};

pub const SCREEN_W: usize = 800;
pub const SCREEN_H: usize = 600;
pub const FB_PIXELS: usize = SCREEN_W * SCREEN_H;

pub const DEFAULT_FB_ADDR: usize = 0xFD00_0000;

static mut BACKBUFFER: [u32; FB_PIXELS] = [0; FB_PIXELS];

pub struct Renderer {
    pub fb: *mut u32,
    pub width: usize,
    pub height: usize,
    pub pitch: usize,
}

static mut RENDERER: Renderer = Renderer { fb: DEFAULT_FB_ADDR as *mut u32, width: SCREEN_W, height: SCREEN_H, pitch: SCREEN_W };

/// Initialize renderer with a framebuffer address + geometry (from Multiboot).
pub fn init(fb_addr: usize, width: usize, height: usize, pitch_bytes: usize) {
    unsafe {
        let r = addr_of_mut!(RENDERER);
        (*r).fb = fb_addr as *mut u32;
        (*r).width = if width == 0 { SCREEN_W } else { width };
        (*r).height = if height == 0 { SCREEN_H } else { height };
        let px_pitch = if pitch_bytes >= 4 { pitch_bytes / 4 } else { width };
        (*r).pitch = if px_pitch == 0 { SCREEN_W } else { px_pitch };
    }
}

pub fn renderer() -> &'static Renderer { unsafe { &*addr_of!(RENDERER) } }

#[inline(always)]
pub fn alpha_blend(fg: u32, bg: u32, alpha: u8) -> u32 {
    let a = alpha as u32;
    let inv = 255 - a;
    let r = (((fg >> 16) & 0xFF) * a + ((bg >> 16) & 0xFF) * inv) >> 8;
    let g = (((fg >> 8) & 0xFF) * a + ((bg >> 8) & 0xFF) * inv) >> 8;
    let b = ((fg & 0xFF) * a + (bg & 0xFF) * inv) >> 8;
    (r << 16) | (g << 8) | b
}

pub fn draw_glass_rect(buf: &mut [u32; FB_PIXELS], x: i32, y: i32, w: i32, h: i32, alpha: u8, tint: u32) {
    let sw = SCREEN_W as i32;
    let sh = SCREEN_H as i32;
    let x0 = if x < 0 { 0 } else { x };
    let y0 = if y < 0 { 0 } else { y };
    let x1 = if x + w > sw { sw } else { x + w };
    let y1 = if y + h > sh { sh } else { y + h };
    let mut row = y0;
    while row < y1 {
        let ro = row as usize * SCREEN_W;
        let mut col = x0;
        while col < x1 {
            let idx = ro + col as usize;
            buf[idx] = alpha_blend(tint, buf[idx], alpha);
            col += 1;
        }
        row += 1;
    }
}

/// Fill background gradient (Goose default theme).
pub fn fill_gradient(buf: &mut [u32; FB_PIXELS]) {
    let mut y = 0usize;
    while y < SCREEN_H {
        let ro = y * SCREEN_W;
        let mut x = 0usize;
        while x < SCREEN_W {
            let r = 16 + (y * 28) / SCREEN_H + (x * 22) / SCREEN_W;
            let g = 45 + (y * 72) / SCREEN_H;
            let b = 110 + (y * 115) / SCREEN_H - (x * 18) / SCREEN_W;
            buf[ro + x] = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            x += 1;
        }
        y += 1;
    }
}

/// Copy backbuffer to the hardware framebuffer.
pub fn present() {
    unsafe {
        let r = &*addr_of!(RENDERER);
        let bb = addr_of!(BACKBUFFER);
        let src_len = FB_PIXELS.min(r.width * r.height);
        let _ = src_len;
        // Copy pixel-perfect into framebuffer (pitch-aware).
        let mut y = 0usize;
        while y < r.height.min(SCREEN_H) {
            let dst = r.fb.add(y * r.pitch);
            let src = (*bb).as_ptr().add(y * SCREEN_W);
            let count = r.width.min(SCREEN_W);
            core::ptr::copy_nonoverlapping(src, dst, count);
            y += 1;
        }
    }
}

pub fn backbuffer() -> &'static mut [u32; FB_PIXELS] {
    unsafe { &mut *addr_of_mut!(BACKBUFFER) }
}
