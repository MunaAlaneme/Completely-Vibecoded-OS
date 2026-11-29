//! **Goose cursor** — robust macOS-style arrow, rendered in render-space.
//! `render::present` scales output (DPI + resizable); mouse in render space.
//! Rewritten to be bulletproof: no leftovers, bounds-checked, always restored.

#![allow(dead_code)]

use crate::goose::render;

/// Classic macOS arrow (black border `#`, white fill `X`, transparent `.`).
const ARROW: [&str; 17] = [
    "#X.........",
    "#XX........",
    "#XXX.......",
    "#XXXX......",
    "#XXXXX.....",
    "#XXXXXX....",
    "#XXXXXXX...",
    "#XXXXXXXX..",
    "#XXXXXXXXX.",
    "#XXXXXXXXXX",
    "#XXXXX.....",
    "#XX.XXX....",
    "#X..XXX....",
    "#....XXX...",
    "#.....XXX..",
    "......XXX..",
    "......XX...",
];

pub const CURSOR_W: i32 = 11;
pub const CURSOR_H: i32 = 17;

#[derive(Clone, Copy, PartialEq)]
pub enum CursorKind { Arrow, Hand, Text, Crosshair, Wait }

pub fn draw_cursor(bb: &mut [u32], x: i32, y: i32, pressed: bool) {
    draw_cursor_kind(bb, x, y, pressed, CursorKind::Arrow);
}

/// Draw cursor. `x,y` = hotspot (arrow tip). Always drawn LAST. Nothing is
/// left behind because the whole framebuffer is restored from `draw_background`.
pub fn draw_cursor_kind(bb: &mut [u32], x: i32, y: i32, pressed: bool, kind: CursorKind) {
    let sw = render::width() as i32;
    let sh = render::height() as i32;
    let stride = render::width();
    if sw <= 0 || sh <= 0 || stride == 0 || bb.len() < stride.saturating_mul(sh as usize) { return; }

    let fg: u32 = if pressed { 0x0000FF00 } else { 0x00FFFFFF };
    let border: u32 = 0x00000000;

    match kind {
        CursorKind::Arrow | CursorKind::Hand | CursorKind::Wait => {
            // arrow body (Hand uses same shape; a real hand would differ)
            for (row, line) in ARROW.iter().enumerate() {
                for (col, ch) in line.bytes().enumerate() {
                    if ch == b'.' { continue; }
                    put(bb, stride, sw, sh, x + col as i32, y + row as i32, if ch == b'#' { border } else { fg });
                }
            }
            if kind == CursorKind::Wait { put(bb, stride, sw, sh, x, y, 0x00F59E0B); }
        }
        CursorKind::Text => {
            // I-beam
            for dy in 0..CURSOR_H { put(bb, stride, sw, sh, x, y + dy, border); }
            for dx in -3..=3 { put(bb, stride, sw, sh, x + dx, y, border); put(bb, stride, sw, sh, x + dx, y + CURSOR_H - 1, border); }
        }
        CursorKind::Crosshair => {
            for d in 0..8 { put(bb, stride, sw, sh, x + d, y, border); put(bb, stride, sw, sh, x, y + d, border); }
            for d in -3..=3 { put(bb, stride, sw, sh, x + d, y, fg); put(bb, stride, sw, sh, x, y + d, fg); }
        }
    }
}

#[inline]
fn put(bb: &mut [u32], stride: usize, sw: i32, sh: i32, x: i32, y: i32, color: u32) {
    if x >= 0 && y >= 0 && x < sw && y < sh {
        let idx = y as usize * stride + x as usize;
        if idx < bb.len() { bb[idx] = color; }
    }
}
