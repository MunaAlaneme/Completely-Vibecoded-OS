//! Windows-11 Blue Bliss wallpaper: embed the transferred 256x144 procedural
//! image and bilinearly scale it once per resolution.

use crate::surface::Surface;
use crate::wallpaper_data::{WALLPAPER, WP_H, WP_W};

#[inline]
fn chan(c: u32, shift: u32) -> u32 {
    (c >> shift) & 0xFF
}

#[inline]
fn lerp_u32(a: u32, b: u32, t: u32) -> u32 {
    (a * (256 - t) + b * t) >> 8
}

fn sample(x: i32, y: i32) -> u32 {
    let x = x.clamp(0, WP_W as i32 - 1) as usize;
    let y = y.clamp(0, WP_H as i32 - 1) as usize;
    WALLPAPER[y * WP_W + x]
}

fn bilerp(fx: f32, fy: f32) -> u32 {
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = ((fx - x0 as f32) * 256.0) as u32;
    let ty = ((fy - y0 as f32) * 256.0) as u32;
    let c00 = sample(x0, y0);
    let c10 = sample(x0 + 1, y0);
    let c01 = sample(x0, y0 + 1);
    let c11 = sample(x0 + 1, y0 + 1);
    let mut out = 0u32;
    for shift in [16u32, 8, 0] {
        let top = lerp_u32(chan(c00, shift), chan(c10, shift), tx);
        let bot = lerp_u32(chan(c01, shift), chan(c11, shift), tx);
        out |= lerp_u32(top, bot, ty) << shift;
    }
    out
}

/// Build a full-screen wallpaper surface (bilinear, no repeated per-frame cost).
pub fn build(w: i32, h: i32) -> Surface {
    let w = w.max(1);
    let h = h.max(1);
    let mut s = Surface::new(w, h, 0);
    let sx = (WP_W as f32 - 1.001) / (w as f32 - 1.0).max(1.0);
    let sy = (WP_H as f32 - 1.001) / (h as f32 - 1.0).max(1.0);
    for y in 0..h {
        for x in 0..w {
            s.px[(y * w + x) as usize] = bilerp(x as f32 * sx, y as f32 * sy);
        }
    }
    s
}
