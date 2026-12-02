//! **Goose cursor** — 32-bit x86 assembly (`src/asm/cursor.s`), ported verbatim
//! from **xdos-main** (`kernel/kernel.asm`: `cursor:` + `arrow:`). 11x16 arrow:
//! `X`=white, `o`=black, `.`=transparent; hotspot=tip. Render-space,
//! bounds-checked, drawn last; `render::present` scales output (DPI + resize).
//! `show-cursor=off`. Rust wrapper over `goose_cursor_draw` / `..._scaled`.

#![allow(dead_code)]

use crate::goose::render;

extern "C" {
    fn goose_cursor_draw(bb: *mut u32, stride: i32, sw: i32, sh: i32, x: i32, y: i32, pressed: i32, kind: i32);
    fn goose_cursor_draw_scaled(bb: *mut u32, stride: i32, sw: i32, sh: i32, x: i32, y: i32, dw: i32, dh: i32, kind: i32);
    fn goose_cursor_version() -> u32;
}

pub const CURSOR_W: i32 = 11;
pub const CURSOR_H: i32 = 16; // xdos-main arrow

/// Last logical rect occupied by the live cursor. It is restored from the
/// cached scene before the next draw, so moving the arrow costs ~176 writes.
static mut LAST_RECT: Option<(i32, i32)> = None;
static mut LAST_GEN: u64 = u64::MAX;
static mut LAST_KIND: CursorKind = CursorKind::Arrow;

#[derive(Clone, Copy, PartialEq)]
pub enum CursorKind { Arrow, Text, Crosshair, ResizeH, ResizeV, ResizeD, Move, Wait, No }

impl CursorKind {
    #[inline] fn id(self) -> i32 { match self { CursorKind::Arrow => 0, CursorKind::Text => 1, CursorKind::Crosshair => 2, _ => 0 } }
    #[inline] fn is_asm(self) -> bool { matches!(self, CursorKind::Arrow | CursorKind::Text | CursorKind::Crosshair) }
}

pub fn draw_cursor(bb: &mut [u32], x: i32, y: i32, pressed: bool) { draw_cursor_kind(bb, x, y, pressed, CursorKind::Arrow); }

pub fn draw_cursor_kind(bb: &mut [u32], x: i32, y: i32, pressed: bool, kind: CursorKind) {
    let sw = render::width() as i32;
    let sh = render::height() as i32;
    let stride = render::width() as i32;
    if sw <= 0 || sh <= 0 || stride <= 0 { return; }
    unsafe { goose_cursor_draw(bb.as_mut_ptr(), stride, sw, sh, x, y, pressed as i32, kind.id()); }
}

/// Restore the previous live rect from the cached scene, then forget it.
/// Must be called after a full scene present: with the shadow/dirty-rect path
/// the old arrow pixels survive in the framebuffer, so without this restore
/// the next arrow position leaves a ghost trail.
pub fn clear_live() {
    unsafe {
        let gen = render::generation();
        if let Some((px, py)) = *core::ptr::addr_of!(LAST_RECT) {
            if *core::ptr::addr_of!(LAST_GEN) == gen {
                render::present_rect(px, py, CURSOR_W, CURSOR_H);
            }
        }
        core::ptr::addr_of_mut!(LAST_RECT).write(None);
        core::ptr::addr_of_mut!(LAST_GEN).write(gen);
    }
}

/// Draw/refresh the cursor directly into the hardware framebuffer.
///
/// The previous arrow area is first restored from `BACKBUFFER` (the cached
/// scene, which never contains the cursor). This keeps the cursor lag-free
/// even when the UI is static and we are pacing at 240 FPS.
pub fn draw_cursor_live(x: i32, y: i32, pressed: bool, kind: CursorKind) {
    let r = render::renderer();
    let w = r.width as i32; let h = r.height as i32;
    let fw = r.fb_width as i32; let fh = r.fb_height as i32;
    if w < CURSOR_W || h < CURSOR_H || fw <= 0 || fh <= 0 { return; }

    // Keep the whole arrow on screen (hotspot=tip, xdos bitmap extends right/down).
    let lx = x.clamp(0, w - CURSOR_W);
    let ly = y.clamp(0, h - CURSOR_H);

    let gen = render::generation();
    unsafe {
        let last_gen = *core::ptr::addr_of!(LAST_GEN);
        let last_rect = *core::ptr::addr_of!(LAST_RECT);
        if last_gen == gen {
            if let Some((px, py)) = last_rect {
                if px == lx && py == ly && *core::ptr::addr_of!(LAST_KIND) == kind { return; }
                render::present_rect(px, py, CURSOR_W, CURSOR_H);
            }
        } else {
            core::ptr::addr_of_mut!(LAST_RECT).write(None);
        }
    }

    // Map logical hotspot -> hardware pixels with integer nearest-neighbour.
    let hx = (lx * fw / w).clamp(0, fw - 1);
    let hy = (ly * fh / h).clamp(0, fh - 1);

    unsafe {
        if kind.is_asm() {
            let dw = (((CURSOR_W * fw + w - 1) / w).max(1) as i32).min(fw - hx);
            let dh = (((CURSOR_H * fh + h - 1) / h).max(1) as i32).min(fh - hy);
            goose_cursor_draw_scaled(r.fb, r.pitch as i32, fw, fh, hx, hy, dw, dh, kind.id());
        } else {
            // Resize/Move/Wait/No cursors drawn in Rust, centered on hotspot.
            let cxh = (hx + (CURSOR_W * fw / w) / 2).clamp(0, fw - 1);
            let cyh = (hy + (CURSOR_H * fh / h) / 2).clamp(0, fh - 1);
            draw_kind_rust(r, cxh, cyh, kind);
        }
        core::ptr::addr_of_mut!(LAST_RECT).write(Some((lx, ly)));
        core::ptr::addr_of_mut!(LAST_GEN).write(gen);
        core::ptr::addr_of_mut!(LAST_KIND).write(kind);
    }
    let _ = pressed;
}

#[inline]
unsafe fn put_hw(r: &render::Renderer, x: i32, y: i32, color: u32) {
    if x < 0 || y < 0 || x >= r.fb_width as i32 || y >= r.fb_height as i32 { return; }
    let off = (y as usize * r.pitch + x as usize) as isize;
    core::ptr::write_volatile(r.fb.offset(off), color);
}

/// Rust fallback renderer for resize/move/wait/no cursors (small 17px sprites).
unsafe fn draw_kind_rust(r: &render::Renderer, cx: i32, cy: i32, kind: CursorKind) {
    let black = 0x00000000; let white = 0x00FFFFFF;
    match kind {
        CursorKind::ResizeH => {
            // left-right arrow
            for d in -6..=6 { put_hw(r, cx + d, cy, black); }
            put_hw(r, cx - 7, cy, black); put_hw(r, cx + 7, cy, black);
            for d in 1..=3 { put_hw(r, cx - 7 + d, cy - d, black); put_hw(r, cx - 7 + d, cy + d, black); put_hw(r, cx + 7 - d, cy - d, black); put_hw(r, cx + 7 - d, cy + d, black); }
            for d in -5..=5 { put_hw(r, cx + d, cy, white); }
            put_hw(r, cx - 6, cy, white); put_hw(r, cx + 6, cy, white);
        }
        CursorKind::ResizeV => {
            for d in -6..=6 { put_hw(r, cx, cy + d, black); }
            put_hw(r, cx, cy - 7, black); put_hw(r, cx, cy + 7, black);
            for d in 1..=3 { put_hw(r, cx - d, cy - 7 + d, black); put_hw(r, cx + d, cy - 7 + d, black); put_hw(r, cx - d, cy + 7 - d, black); put_hw(r, cx + d, cy + 7 - d, black); }
            for d in -5..=5 { put_hw(r, cx, cy + d, white); }
            put_hw(r, cx, cy - 6, white); put_hw(r, cx, cy + 6, white);
        }
        CursorKind::ResizeD => {
            for d in -5..=5 { put_hw(r, cx + d, cy - d, black); put_hw(r, cx + d, cy + d, black); }
            put_hw(r, cx - 7, cy - 7, black); put_hw(r, cx + 7, cy + 7, black); put_hw(r, cx - 7, cy + 7, black); put_hw(r, cx + 7, cy - 7, black);
            for d in -4..=4 { put_hw(r, cx + d, cy - d, white); put_hw(r, cx + d, cy + d, white); }
        }
        CursorKind::Move => {
            for d in -5..=5 { put_hw(r, cx + d, cy, black); put_hw(r, cx, cy + d, black); }
            put_hw(r, cx - 6, cy, black); put_hw(r, cx + 6, cy, black); put_hw(r, cx, cy - 6, black); put_hw(r, cx, cy + 6, black);
            for d in -4..=4 { put_hw(r, cx + d, cy, white); put_hw(r, cx, cy + d, white); }
        }
        CursorKind::Wait => {
            // hourglass
            for d in -6..=6 { put_hw(r, cx + d, cy - 7, black); put_hw(r, cx + d, cy + 7, black); }
            for d in -6..=6 { put_hw(r, cx + d, cy + d/2, white); put_hw(r, cx + d, cy - d/2, white); }
            put_hw(r, cx, cy, black); put_hw(r, cx - 1, cy, black); put_hw(r, cx + 1, cy, black);
        }
        CursorKind::No => {
            for d in -7..=7 { put_hw(r, cx + d, cy + d, black); put_hw(r, cx + d, cy - d, black); }
            // red slash
            for d in -6..=6 { put_hw(r, cx + d, cy - d, 0x00EF4444); }
            put_hw(r, cx, cy, white);
        }
        _ => {}
    }
}

pub fn version() -> u32 { unsafe { goose_cursor_version() } }
