//! Small drawing widgets shared by the shell and apps.

use crate::font::{self, Size};
use crate::state::{App, State};
use crate::surface::{blend_px, Rect, Surface};

pub fn text(st: &State) -> u32 {
    if st.dark { 0x00E7EDF7 } else { 0x00141A24 }
}
pub fn muted(st: &State) -> u32 {
    if st.dark { 0x009AA8BE } else { 0x005B6676 }
}
pub fn panel(st: &State) -> u32 {
    if st.dark { 0x001E2838 } else { 0x00E9EDF3 }
}
pub fn field(st: &State) -> u32 {
    if st.dark { 0x00121A28 } else { 0x00FFFFFF }
}
pub fn content_bg(st: &State) -> u32 {
    if st.dark { 0x00151C29 } else { 0x00F7F9FC }
}

pub fn panel_rect(surf: &mut Surface, r: Rect, st: &State) {
    surf.rounded(r, 8, panel(st));
    surf.border(r, 8, 0x00FFFFFF, if st.dark { 18 } else { 90 });
}

pub fn button(
    surf: &mut Surface,
    r: Rect,
    label: &str,
    bg: u32,
    fg: u32,
    hovered: bool,
    st: &State,
) {
    let bg = if hovered { lighten(bg, 18) } else { bg };
    surf.rounded(r, 6, bg);
    surf.border(r, 6, 0x00FFFFFF, if st.dark { 24 } else { 70 });
    let y = r.y + (r.h - Size::Body.px()) / 2 - 1;
    font::draw_centered(surf, r.x + r.w / 2, y, label, Size::Body, fg);
}

pub fn toggle(surf: &mut Surface, r: Rect, on: bool, st: &State) {
    let track = if on { st.accent } else { 0x00808A99 };
    surf.rounded(r, r.h / 2, track);
    let knob = if on { r.right() - r.h / 2 } else { r.x + r.h / 2 };
    surf.rounded(
        Rect::new(knob - r.h / 2 + 2, r.y + 2, r.h - 4, r.h - 4),
        (r.h - 4) / 2,
        0x00FFFFFF,
    );
}

/// Colored app tile with a two-letter monogram (transferred app identity).
pub fn app_icon(surf: &mut Surface, r: Rect, app: App, st: &State) {
    let a = app.accent();
    surf.rounded(r, (r.w.min(r.h) / 5).max(6), a);
    surf.blend_rect(Rect::new(r.x, r.y, r.w, r.h / 2), 0x00FFFFFF, 18);
    let t = app.title();
    let mut mono: String = t.chars().take(1).collect();
    if let Some(c) = t.chars().skip(1).find(|c| c.is_ascii_uppercase() || c.is_ascii_lowercase()) {
        // second capital for multi-word names
        if t.contains(' ') {
            mono.push(c);
        }
    }
    let size = if r.w >= 56 { Size::Title } else { Size::Body };
    let tx = r.x + (r.w - font::width(&mono, size)) / 2;
    let ty = r.y + (r.h - size.px()) / 2;
    font::draw(surf, tx, ty, &mono, size, 0x00FFFFFF);
    let _ = st;
}

pub fn line(surf: &mut Surface, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let (mut x, mut y) = (x0, y0);
    loop {
        surf.put(x, y, c);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

pub fn line_w(surf: &mut Surface, x0: i32, y0: i32, x1: i32, y1: i32, w: i32, c: u32) {
    for o in -(w / 2)..=(w / 2) {
        line(surf, x0 + o, y0, x1 + o, y1, c);
    }
}

pub fn cursor(surf: &mut Surface, x: i32, y: i32) {
    const ARROW: [&str; 19] = [
        "X          ",
        "XX         ",
        "X.X        ",
        "X..X       ",
        "X...X      ",
        "X....X     ",
        "X.....X    ",
        "X......X   ",
        "X.......X  ",
        "X........X ",
        "X.....XXXXX",
        "X..X..X    ",
        "X.X X..X   ",
        "XX  X..X   ",
        "X    X..X  ",
        "     X..X  ",
        "      X..X ",
        "      X..X ",
        "       XX  ",
    ];
    // soft shadow
    for (yy, row) in ARROW.iter().enumerate() {
        for (xx, ch) in row.bytes().enumerate() {
            if ch != b' ' {
                surf.blend(x + xx as i32 + 2, y + yy as i32 + 2, 0x00000000, 90);
            }
        }
    }
    for (yy, row) in ARROW.iter().enumerate() {
        for (xx, ch) in row.bytes().enumerate() {
            let px = x + xx as i32;
            let py = y + yy as i32;
            match ch {
                b'X' => surf.put(px, py, 0x00000000),
                b'.' => surf.put(px, py, 0x00FFFFFF),
                _ => {}
            }
        }
    }
}

pub fn lighten(c: u32, amt: u32) -> u32 {
    let r = (((c >> 16) & 0xFF) + amt).min(255);
    let g = (((c >> 8) & 0xFF) + amt).min(255);
    let b = ((c & 0xFF) + amt).min(255);
    (r << 16) | (g << 8) | b
}

pub fn darken(c: u32, amt: u32) -> u32 {
    let r = ((c >> 16) & 0xFF).saturating_sub(amt);
    let g = ((c >> 8) & 0xFF).saturating_sub(amt);
    let b = (c & 0xFF).saturating_sub(amt);
    (r << 16) | (g << 8) | b
}

/// Small colored dot/status light.
pub fn dot(surf: &mut Surface, cx: i32, cy: i32, rad: i32, c: u32) {
    for y in -rad..=rad {
        for x in -rad..=rad {
            if x * x + y * y <= rad * rad {
                surf.put(cx + x, cy + y, c);
            }
        }
    }
}

pub fn blend_onto(dst: &mut Surface, src: &Surface, dx: i32, dy: i32, clip: Rect) {
    let Some(r) = clip.intersect(&dst.bounds()) else { return };
    for y in r.y..r.bottom() {
        let sy = y - dy;
        if sy < 0 || sy >= src.h {
            continue;
        }
        for x in r.x..r.right() {
            let sx = x - dx;
            if sx < 0 || sx >= src.w {
                continue;
            }
            let c = src.px[(sy * src.w + sx) as usize];
            if c != 0 {
                dst.put(x, y, blend_px(dst.get(x, y), c, 255));
            }
        }
    }
}
