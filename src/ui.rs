//! **Goose UI** — macOS-style start menu + dock + start button, **Windows 7
//! Aero** smoothness, **tweened** animation (see `goose::tween`).
//!
//! Start menu: spring scale + fade + slide (macOS) + smooth slide (Win7).
//! Buttons: hover lift/scale tween, press squash, spring release.
//! Dock: macOS **magnification** + lift tween on hover.

#![allow(dead_code)]

use crate::font;
use crate::goose::render;
use crate::goose::tween::{Easing, Tween};
use crate::mouse;

// ---- dock geometry --------------------------------------------------------

pub const DOCK_ICON: i32 = 40;
pub const DOCK_GAP: i32 = 8;
pub const DOCK_PAD: i32 = 10;
pub const DOCK_MARGIN_BOTTOM: i32 = 8;
pub const START_BTN: i32 = 44;

// ---- DPI handled by renderer scaling, not drawing ------------------------

#[inline] pub fn s() -> f32 { 1.0 }
#[inline] fn d(v: i32) -> i32 { v }
#[inline] fn dock_icon() -> i32 { DOCK_ICON }
#[inline] fn dock_gap() -> i32 { DOCK_GAP }
#[inline] fn dock_pad() -> i32 { DOCK_PAD }
#[inline] fn dock_margin_bottom() -> i32 { DOCK_MARGIN_BOTTOM }
#[inline] fn start_btn() -> i32 { START_BTN }

// ---- apps -----------------------------------------------------------------

pub struct App { pub name: &'static str, pub color: u32 }

pub const APPS: &[App] = &[
    App { name: "TERMINAL", color: 0x00222222 },
    App { name: "FILES",    color: 0x002563EB },
    App { name: "BROWSER",  color: 0x00059669 },
    App { name: "SOUND",    color: 0x00DB2777 },
    App { name: "NETWORK",  color: 0x00F59E0B },
    App { name: "SETTINGS", color: 0x007C3AED },
    App { name: "ABOUT",    color: 0x00EF4444 },
];

const N_APPS: usize = 7;

// ---- animation constants --------------------------------------------------

const MENU_MS: u32 = 240;
const HOVER_MS: u32 = 130;
const PRESS_MS: u32 = 90;
const RELEASE_MS: u32 = 200;

// ---- UI state -------------------------------------------------------------

pub struct Ui {
    pub start_menu_open: bool,
    pub hovered_dock: i32,
    pub hovered_menu: i32,
    pub hovered_start: bool,
    // tweens
    pub menu_anim: Tween,                    // 0..1 start-menu open (spring)
    pub start_hover: Tween,                  // start button hover
    pub start_press: Tween,                  // start button press squash
    pub dock_hover: [Tween; N_APPS],         // per-icon magnify
    pub menu_hover: Tween,                   // start-menu item hover
}

impl Ui {
    pub const fn new() -> Self {
        Ui {
            start_menu_open: false,
            hovered_dock: -1, hovered_menu: -1, hovered_start: false,
            menu_anim: Tween::idle(0.0),
            start_hover: Tween::idle(0.0),
            start_press: Tween::idle(0.0),
            dock_hover: [Tween::idle(0.0); N_APPS],
            menu_hover: Tween::idle(0.0),
        }
    }
}

fn retarget(t: &mut Tween, to: f32, ms: u32, e: Easing) {
    if (t.target() - to).abs() > 0.001 { t.to(to, ms, e); }
}

// ---- layout ---------------------------------------------------------------

pub fn dock_width(count: i32) -> i32 { crate::goose_lang::dock_width(count) }
pub fn goose_dock_width_rust(count: i32) -> i32 { count * dock_icon() + (count - 1).max(0) * dock_gap() + 2 * dock_pad() }
pub fn dock_origin_x(screen_w: i32, count: i32) -> i32 { (screen_w - dock_width(count)) / 2 }
pub fn dock_origin_y(screen_h: i32) -> i32 { screen_h - dock_icon() - dock_pad() * 2 - dock_margin_bottom() }
pub fn dock_item_rect(screen_w: i32, screen_h: i32, count: i32, index: i32) -> (i32, i32, i32, i32) {
    let x = dock_origin_x(screen_w, count) + dock_pad() + index * (dock_icon() + dock_gap());
    let y = dock_origin_y(screen_h) + dock_pad();
    (x, y, dock_icon(), dock_icon())
}
pub fn start_btn_rect(screen_h: i32) -> (i32, i32, i32, i32) { (8, screen_h - start_btn() - 8, start_btn(), start_btn()) }

pub fn start_menu_rect(screen_h: i32) -> (i32, i32, i32, i32) {
    let (bx, _by, _bw, _bh) = start_btn_rect(screen_h);
    let w = d(220); let h = (APPS.len() as i32 * d(28) + d(16) + d(24));
    (bx, screen_h - start_btn() - d(8) - h - d(8), w, h)
}

fn point_in(px: i32, py: i32, r: (i32, i32, i32, i32)) -> bool {
    px >= r.0 && px < r.0 + r.2 && py >= r.1 && py < r.1 + r.3
}

// ---- rendering ------------------------------------------------------------

pub fn draw_rect(bb: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32) {
    let sw = render::width() as i32; let sh = render::height() as i32; let stride = render::width();
    let x0 = x.max(0); let y0 = y.max(0); let x1 = (x + w).min(sw); let y1 = (y + h).min(sh);
    let mut row = y0;
    while row < y1 { let ro = row as usize * stride; let mut col = x0; while col < x1 { bb[ro + col as usize] = color; col += 1; } row += 1; }
}

fn draw_text(bb: &mut [u32], x: i32, y: i32, s: &str, scale: i32, color: u32) {
    font::draw_str(bb, render::width(), render::width(), render::height(), x, y, s, scale.max(1), color);
}

pub fn render(ui: &Ui, bb: &mut [u32]) {
    let sw = render::width() as i32; let sh = render::height() as i32;
    let count = APPS.len() as i32;
    let ms = mouse::state();

    // --- Start button (bottom-left, hover + press tween) ---
    let sr = start_btn_rect(sh);
    let sh_t = ui.start_hover.value().clamp(0.0, 1.0);
    let sp_t = ui.start_press.value().clamp(0.0, 1.0);
    let scale = 1.0 + 0.06 * sh_t - 0.10 * sp_t; // macOS press squash
    let extra = ((start_btn() as f32) * (scale - 1.0)) as i32;
    let bx0 = sr.0 - extra / 2; let by0 = sr.1 - extra / 2; let bs = start_btn() + extra;
    render::draw_liquid_glass(bb, bx0, by0, bs, bs, 12, 200 + (sh_t * 38.0) as u8, 0x001E293B);
    let icon_c = 0x0038BDF8;
    draw_rect(bb, bx0 + 10, by0 + 10, bs - 20, bs - 20, icon_c);
    draw_text(bb, sr.0 + 8, sr.1 + sr.3 + 2, "START", 1, 0x00FFFFFF);

    // --- Dock (bottom-center macOS, magnify + lift tween) ---
    let dw = dock_width(count);
    let dx = dock_origin_x(sw, count);
    let dy = dock_origin_y(sh);
    render::draw_liquid_glass(bb, dx, dy, dw, dock_icon() + dock_pad() * 2, d(18), 170, 0x001E293B);
    for i in 0..count {
        let r = dock_item_rect(sw, sh, count, i);
        let hot = point_in(ms.x, ms.y, r);
        let t = ui.dock_hover[i as usize].value().clamp(0.0, 1.0);
        let mag = 1.0 + 0.28 * t;                 // macOS magnification
        let lift = (8.0 * t) as i32;              // spring lift
        let isize = ((dock_icon() as f32) * mag) as i32;
        let extra = isize - dock_icon();
        let ix = r.0 - extra / 2; let iy = r.1 - lift - extra / 2;
        let app = &APPS[i as usize];
        render::draw_rounded_rect(bb, ix, iy, isize, isize, (9.0 * mag) as i32, app.color);
        draw_rect(bb, ix + 4, iy + 4, isize - 8, ((6.0 * mag) as i32).max(3), 0x00FFFFFF);
        if hot {
            let tw = font::str_width(app.name, 1) + 8;
            render::draw_liquid_glass(bb, r.0 + r.2 / 2 - tw / 2, iy - 22, tw, 14, 7, 220, 0x00000000);
            draw_text(bb, r.0 + r.2 / 2 - tw / 2 + 4, iy - 20, app.name, 1, 0x00FFFFFF);
        }
    }

    // --- Start menu (spring scale + fade + slide; macOS + Windows7) ---
    let t = ui.menu_anim.value().clamp(0.0, 1.0);
    if t > 0.001 {
        let mr = start_menu_rect(sh);
        let scale = 0.90 + 0.10 * t;
        let mw = (mr.2 as f32 * scale) as i32; let mh = (mr.3 as f32 * scale) as i32;
        let slide = ((1.0 - t) * 16.0) as i32; // Windows7 slide-up
        let mx = mr.0; let my = mr.1 + (mh - mr.3) / 2 + slide;
        let alpha = (235.0 * t) as u8;
        render::draw_liquid_glass(bb, mx, my, mw, mh, 14, alpha.max(1), 0x001E293B);
        render::draw_rounded_rect(bb, mx, my, mw, (24.0 * scale) as i32, 14, 0x000F172A);
        draw_text(bb, mx + 8, my + 6, "GOOSE", 1, 0x0038BDF8);
        draw_text(bb, mx + 60, my + 6, "OS", 1, 0x00FFFFFF);
        if t > 0.45 {
            let reveal = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
            let slide_items = ((1.0 - reveal) * 10.0) as i32;
            for i in 0..count {
                let iy = my + (24.0 * scale) as i32 + 8 + (i as f32 * 28.0 * scale) as i32 + slide_items;
                let item_rect = (mx + 4, iy, mw - 8, (24.0 * scale) as i32);
                let hot = point_in(ms.x, ms.y, item_rect);
                if hot { render::draw_rounded_rect(bb, item_rect.0, item_rect.1, item_rect.2, item_rect.3, 6, 0x002563EB); }
                let app = &APPS[i as usize];
                render::draw_rounded_rect(bb, mx + 10, iy + 4, 16, 16, 4, app.color);
                draw_text(bb, mx + 32, iy + 6, app.name, 1, 0x00FFFFFF);
            }
        }
    }

    // --- Mouse cursor ---
    draw_cursor(bb, ms.x, ms.y, ms.left);
}

fn draw_cursor(bb: &mut [u32], x: i32, y: i32, pressed: bool) {
    const ARROW: [&str; 17] = [
        "#X.........","#XX........","#XXX.......","#XXXX......","#XXXXX.....","#XXXXXX....","#XXXXXXX...","#XXXXXXXX..","#XXXXXXXXX.","#XXXXXXXXXX",
        "#XXXXX.....","#XX.XXX....","#X..XXX....","#....XXX...","#.....XXX..","......XXX..","......XX...",
    ];
    let fg: u32 = if pressed { 0x0000FF00 } else { 0x00FFFFFF };
    let sw = render::width() as i32; let sh = render::height() as i32; let stride = render::width();
    let cs = render::dpi().max(1.0); // DPI-scaled cursor (output scaled by renderer too)
    for (row, line) in ARROW.iter().enumerate() {
        for (col, ch) in line.bytes().enumerate() {
            if ch == b'.' { continue; }
            let color = if ch == b'#' { 0 } else { fg };
            // DPI-scaled block per arrow cell
            let cell = if render::width() == render::fb_width() { (cs as i32).max(1) } else { 1 };
            let mut oy = 0; while oy < cell {
                let mut ox = 0; while ox < cell {
                    let sx = x + col as i32 * cell + ox; let sy = y + row as i32 * cell + oy;
                    if sx >= 0 && sy >= 0 && sx < sw && sy < sh { bb[sy as usize * stride + sx as usize] = color; }
                    ox += 1;
                } oy += 1;
            }
        }
    }
}

// ---- input + animation ----------------------------------------------------

/// Advance all tweens by `dt_ms`.
pub fn update_anim(ui: &mut Ui, dt_ms: u32) {
    ui.menu_anim.update(dt_ms);
    ui.start_hover.update(dt_ms);
    ui.start_press.update(dt_ms);
    ui.menu_hover.update(dt_ms);
    for t in ui.dock_hover.iter_mut() { t.update(dt_ms); }
}

pub fn update_input(ui: &mut Ui) {
    let sw = render::width() as i32; let sh = render::height() as i32;
    let count = APPS.len() as i32;
    let ms = mouse::state();
    let (left_click, _right_click, _left_release) = mouse::take_events();

    // hover tween targets
    let sr = start_btn_rect(sh);
    ui.hovered_start = point_in(ms.x, ms.y, sr);
    retarget(&mut ui.start_hover, if ui.hovered_start { 1.0 } else { 0.0 }, HOVER_MS, Easing::CubicOut);
    // press squash + spring release
    if ms.left && ui.hovered_start { retarget(&mut ui.start_press, 1.0, PRESS_MS, Easing::CubicOut); }
    else { retarget(&mut ui.start_press, 0.0, RELEASE_MS, Easing::BackOut); }

    ui.hovered_dock = -1;
    for i in 0..count {
        let hot = point_in(ms.x, ms.y, dock_item_rect(sw, sh, count, i));
        if hot { ui.hovered_dock = i; }
        retarget(&mut ui.dock_hover[i as usize], if hot { 1.0 } else { 0.0 }, HOVER_MS, Easing::Spring);
    }

    if !left_click { return; }

    if point_in(ms.x, ms.y, sr) {
        ui.start_menu_open = !ui.start_menu_open;
        ui.menu_anim.to(if ui.start_menu_open { 1.0 } else { 0.0 }, MENU_MS, Easing::Spring);
        button_sound();
        crate::kprintln!("[ui] start menu {}", if ui.start_menu_open { "open" } else { "closed" });
        return;
    }

    if ui.start_menu_open {
        let mr = start_menu_rect(sh);
        let scale = 0.90 + 0.10 * ui.menu_anim.value().clamp(0.0, 1.0);
        let mw = (mr.2 as f32 * scale) as i32; let mh = (mr.3 as f32 * scale) as i32;
        let mx = mr.0; let my = mr.1 + (mh - mr.3) / 2;
        for i in 0..count {
            let iy = my + (24.0 * scale) as i32 + 8 + (i as f32 * 28.0 * scale) as i32;
            if point_in(ms.x, ms.y, (mx + 4, iy, mw - 8, (24.0 * scale) as i32)) {
                button_sound();
                launch_app(APPS[i as usize].name);
                ui.start_menu_open = false;
                ui.menu_anim.to(0.0, MENU_MS, Easing::Spring);
                return;
            }
        }
        if !point_in(ms.x, ms.y, (mx, my, mw, mh)) {
            ui.start_menu_open = false; ui.menu_anim.to(0.0, MENU_MS, Easing::Spring);
        }
    }

    for i in 0..count {
        if point_in(ms.x, ms.y, dock_item_rect(sw, sh, count, i)) {
            // press squash on dock
            retarget(&mut ui.dock_hover[i as usize], 1.0, PRESS_MS, Easing::CubicOut);
            button_sound();
            launch_app(APPS[i as usize].name);
            return;
        }
    }
}

/// Play a click sound for any UI button.
pub fn button_sound() { crate::goose::audio::tone(720, 28); }

fn launch_app(name: &str) {
    crate::kprintln!("[ui] launch app: {}", name);
    crate::goose::audio::tone(880, 30);
}
