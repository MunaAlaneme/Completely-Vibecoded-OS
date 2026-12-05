//! **Goose UI** — macOS-style start menu + dock + start button, **Windows 7
//! Aero** smoothness, **tweened** animation (see `goose::tween`).
//!
//! Start menu: spring scale + fade + slide (macOS) + smooth slide (Win7).
//! Buttons: hover lift/scale tween, press squash, spring release.
//! Dock: macOS **magnification** + lift tween on hover.

#![allow(dead_code)]

extern crate alloc;

use alloc::string::{String, ToString};

use crate::font::{self, FontFace, TextSize};
use crate::goose::render;
use crate::goose::tween::{Easing, Tween};
use crate::mouse;
use crate::apps::AppKind;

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
    App { name: "CALC",     color: 0x004B5563 },
    App { name: "NOTES",    color: 0x00EAB308 },
    App { name: "PAINT",    color: 0x008B5CF6 },
    App { name: "MONITOR",  color: 0x000EA5A4 },
    App { name: "CLOCK",    color: 0x001D4ED8 },
    App { name: "WEATHER",  color: 0x000284C7 },
    App { name: "TODO",     color: 0x0016A34A },
    App { name: "EDITOR",   color: 0x00334155 },
    App { name: "ABOUT",    color: 0x00EF4444 },
    App { name: "TASKMGR",  color: 0x00B91C1C },
    App { name: "REGISTRY", color: 0x007C3AED },
    App { name: "GAMES",    color: 0x00DB2777 },
    App { name: "SYSINFO",  color: 0x000EA5A4 },
    App { name: "CALENDAR", color: 0x002563EB },
    App { name: "IMAGES",   color: 0x00DB2777 },
    App { name: "RECYCLE",  color: 0x006B7280 },
    App { name: "STOPWATCH", color: 0x0016A34A },
    App { name: "PIANO",    color: 0x001D4ED8 },
    App { name: "DICE",     color: 0x00EF4444 },
    App { name: "COINFLIP", color: 0x00F59E0B },
    App { name: "COLORPICKER", color: 0x008B5CF6 },
    App { name: "KEYBOARD", color: 0x00334155 },
    App { name: "NOTEPAD",  color: 0x00EAB308 },
    App { name: "MAP",      color: 0x0016A34A },
    App { name: "MEDIA",    color: 0x008B5CF6 },
    App { name: "CONSOLE",  color: 0x00111827 },
    App { name: "THEME",    color: 0x00DB2777 },
    App { name: "DISKS",    color: 0x006B7280 },
];

const N_APPS: usize = APPS.len();

// ---- animation constants --------------------------------------------------

const MENU_MS: u32 = 240;
const HOVER_MS: u32 = 130;
const PRESS_MS: u32 = 90;
const RELEASE_MS: u32 = 200;

// ---- UI state -------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Window {
    pub kind: AppKind,
    pub x: i32, pub y: i32, pub w: i32, pub h: i32,
    pub open: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub normal: (i32, i32, i32, i32),
    pub open_anim: Tween,   // macOS **Genie** open tween (0..1)
    pub src_x: i32, pub src_y: i32, // genie source (dock icon / start)
}

pub const MAX_WINDOWS: usize = 8;

/// Pocket calculator state (no heap, no allocations).
#[derive(Clone, Copy)]
pub struct CalcState {
    pub acc: i32,
    pub value: i32,
    pub op: u8,       // 0 none, 1 +, 2 -, 3 *, 4 /
    pub fresh: bool,
}

pub const PAINT_W: usize = 32;
pub const PAINT_H: usize = 12;

pub struct Ui {
    pub start_menu_open: bool,
    pub hovered_dock: i32,
    pub hovered_menu: i32,
    pub hovered_start: bool,
    pub menu_scroll: i32,
    // tweens
    pub menu_anim: Tween,                    // 0..1 start-menu open (spring)
    pub start_hover: Tween,                  // start button hover
    pub start_press: Tween,                  // start button press squash
    pub dock_hover: [Tween; N_APPS],         // per-icon magnify
    pub menu_hover: Tween,                   // start-menu item hover
    // open app windows
    pub windows: [Window; MAX_WINDOWS],
    pub window_count: usize,
    pub focused: usize,
    // window management (Windows-style)
    pub drag_win: Option<usize>,
    pub drag_ox: i32,
    pub drag_oy: i32,
    pub resize_win: Option<usize>,
    pub resize_edge: u8, // 1=L 2=R 4=T 8=B bitmask
    pub resize_orig: (i32, i32, i32, i32),
    pub resize_mouse: (i32, i32),
    // app state
    pub calc: CalcState,
    pub note_page: usize,
    pub browser_page: usize,
    pub todo_done: [bool; 4],
    pub term_last: u8,
    pub paint: [u8; PAINT_W * PAINT_H],
    pub paint_color: u8,
    // functional app state (fixed buffers: Ui::new is const, no allocator)
    pub files_path: [u8; 128],
    pub files_path_len: usize,
    pub files_sel: usize,
    pub files_scroll: usize,
    pub files_view: [u8; 256],
    pub files_view_len: usize,
    pub files_view_open: bool,
    pub editor_text: [u8; 256],
    pub editor_len: usize,
    pub term_line: [u8; 64],
    pub term_len: usize,
    pub search_text: [u8; 32],
    pub search_len: usize,
    pub clock_24h: bool,
    pub weather_city: usize,
    pub about_page: usize,
    pub term_reply: [u8; 256],
    pub term_reply_len: usize,
    pub net_refresh: usize,
    pub search_focused: bool,
    pub task_refresh: usize,
    pub reg_expand: [bool; 4],
    pub files_hscroll: usize,
    pub game_score: u32,
    pub game_best: u32,
    pub cal_month: i32,
    pub recycle: [bool; 4],
    pub sw_running: bool,
    pub sw_start: u64,
    pub sw_acc: u64,
    pub dice_face: u8,
    pub coin_heads: bool,
    pub picked_color: u32,
}

impl Ui {
    pub const fn new() -> Self {
        Ui {
            calc: CalcState { acc: 0, value: 0, op: 0, fresh: true },
            note_page: 0,
            browser_page: 0,
            todo_done: [false; 4],
            term_last: 0,
            paint: [0; PAINT_W * PAINT_H],
            paint_color: 1,
            files_path: [b'/'; 128], files_path_len: 1,
            files_sel: 0, files_scroll: 0,
            files_view: [0; 256], files_view_len: 0, files_view_open: false,
            editor_text: [0; 256], editor_len: 0,
            term_line: [0; 64], term_len: 0,
            search_text: [0; 32], search_len: 0,
            clock_24h: true, weather_city: 0, about_page: 0,
            term_reply: [0; 256], term_reply_len: 0, net_refresh: 0, search_focused: false,
            task_refresh: 0, reg_expand: [false; 4], files_hscroll: 0,
            game_score: 0, game_best: 0, cal_month: 0, recycle: [false; 4],
            sw_running: false, sw_start: 0, sw_acc: 0,
            dice_face: 1, coin_heads: true, picked_color: 0x002563EB,
            start_menu_open: false,
            hovered_dock: -1, hovered_menu: -1, hovered_start: false, menu_scroll: 0,
            menu_anim: Tween::idle(0.0),
            start_hover: Tween::idle(0.0),
            start_press: Tween::idle(0.0),
            dock_hover: [Tween::idle(0.0); N_APPS],
            menu_hover: Tween::idle(0.0),
            windows: [Window { kind: AppKind::About, x: 0, y: 0, w: 0, h: 0, open: false, minimized: false, maximized: false, normal: (0,0,0,0), open_anim: Tween::idle(1.0), src_x: 0, src_y: 0 }; MAX_WINDOWS],
            window_count: 0, focused: 0,
            drag_win: None, drag_ox: 0, drag_oy: 0,
            resize_win: None, resize_edge: 0, resize_orig: (0,0,0,0), resize_mouse: (0,0),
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

pub const MENU_HEADER: i32 = 30;
pub const MENU_SEARCH_H: i32 = 24;
pub const MENU_ITEM_H: i32 = 28;
pub const MENU_FOOTER: i32 = 28;
pub const MENU_PAD: i32 = 8;
pub const MENU_W: i32 = 240;

pub fn start_menu_rect(screen_h: i32) -> (i32, i32, i32, i32) {
    let (bx, _by, _bw, _bh) = start_btn_rect(screen_h);
    let w = d(MENU_W);
    let full = d(MENU_HEADER) + d(MENU_PAD) + d(MENU_SEARCH_H) + d(MENU_PAD)
        + APPS.len() as i32 * d(MENU_ITEM_H) + d(MENU_PAD) + d(MENU_FOOTER);
    // max-height: never exceed available vertical space
    let max_h = (screen_h - start_btn() - d(8) - d(8)).max(200);
    let h = full.min(max_h);
    (bx, screen_h - start_btn() - d(8) - h - d(8), w, h)
}

/// top y of the app list (below header + search).
pub fn menu_apps_top(my: i32, scale: f32) -> i32 { my + (MENU_HEADER as f32 * scale) as i32 + MENU_PAD + (MENU_SEARCH_H as f32 * scale) as i32 + MENU_PAD }
pub fn menu_item_y(my: i32, scale: f32, i: i32) -> i32 { menu_apps_top(my, scale) + (i as f32 * MENU_ITEM_H as f32 * scale) as i32 }
pub fn menu_item_h(scale: f32) -> i32 { (MENU_ITEM_H as f32 * scale) as i32 }

fn point_in(px: i32, py: i32, r: (i32, i32, i32, i32)) -> bool {
    px >= r.0 && px < r.0 + r.2 && py >= r.1 && py < r.1 + r.3
}

// ---- rendering ------------------------------------------------------------

pub fn draw_rect(bb: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32) {
    // bound-checked; routes to assembly asm_fill_rect via render::draw_rect
    crate::goose::render::draw_rect(bb, x, y, w, h, color);
}

/// Rounded rectangle blended over whatever is already in the backbuffer. Used
/// for soft window shadows and glass highlights instead of opaque black boxes.
fn draw_rounded_alpha(bb: &mut [u32], x: i32, y: i32, w: i32, h: i32, radius: i32, color: u32, alpha: u8) {
    let sw = render::width() as i32; let sh = render::height() as i32; let stride = render::width();
    let x0 = x.max(0); let y0 = y.max(0); let x1 = (x + w).min(sw); let y1 = (y + h).min(sh);
    let r = radius.min(w / 2).min(h / 2).max(0);
    let r2 = r * r;
    let mut row = y0;
    while row < y1 {
        let ro = row as usize * stride;
        let rel_y = row - y;
        let from_bottom = (y + h - 1 - row).max(0);
        let in_ty = rel_y < r;
        let in_by = from_bottom < r;
        let mut col = x0;
        while col < x1 {
            let rel_x = col - x;
            let from_right = (x + w - 1 - col).max(0);
            let in_lx = rel_x < r;
            let in_rx = from_right < r;
            let inside = if r > 0 && (in_ty || in_by) && (in_lx || in_rx) {
                let cxr = if in_lx { x + r } else { x + w - r - 1 };
                let cyr = if in_ty { y + r } else { y + h - r - 1 };
                let dx = col - cxr; let dy = row - cyr;
                dx * dx + dy * dy <= r2
            } else { true };
            if inside {
                let idx = ro + col as usize;
                if idx < bb.len() { bb[idx] = render::alpha_blend(color, bb[idx], alpha); }
            }
            col += 1;
        }
        row += 1;
    }
}

// ---- scrollbars -----------------------------------------------------------
pub const SB_THICK: i32 = 12;

#[inline]
fn sb_track_color() -> u32 { 0x00E5E7EB }
#[inline]
fn sb_thumb_color() -> u32 { 0x009CA3AF }

pub fn sb_thumb_len(track: i32, total: i32, visible: i32) -> i32 {
    if total <= visible || total <= 0 { return track; }
    (track * visible / total).max(16).min(track)
}
pub fn sb_thumb_pos(track: i32, total: i32, visible: i32, scroll: i32) -> i32 {
    let len = sb_thumb_len(track, total, visible);
    let max_scroll = (total - visible).max(1);
    (track - len) * scroll.clamp(0, max_scroll) / max_scroll
}

pub fn draw_scrollbar_v(bb: &mut [u32], x: i32, y: i32, h: i32, total: i32, visible: i32, scroll: i32) {
    draw_rect(bb, x, y, SB_THICK, h, sb_track_color());
    let len = sb_thumb_len(h, total, visible);
    let pos = sb_thumb_pos(h, total, visible, scroll);
    render::draw_rounded_rect(bb, x + 2, y + pos + 1, SB_THICK - 4, (len - 2).max(4), 3, sb_thumb_color());
}

pub fn draw_scrollbar_h(bb: &mut [u32], x: i32, y: i32, w: i32, total: i32, visible: i32, scroll: i32) {
    draw_rect(bb, x, y, w, SB_THICK, sb_track_color());
    let len = sb_thumb_len(w, total, visible);
    let pos = sb_thumb_pos(w, total, visible, scroll);
    render::draw_rounded_rect(bb, x + pos + 1, y + 2, (len - 2).max(4), SB_THICK - 4, 3, sb_thumb_color());
}

/// Map a click on a vertical track to a scroll offset (page click).
pub fn sb_v_scroll_at(track_y: i32, track_h: i32, click_y: i32, total: i32, visible: i32) -> i32 {
    let max_scroll = (total - visible).max(0);
    if max_scroll == 0 { return 0; }
    ((click_y - track_y) * max_scroll / track_h.max(1)).clamp(0, max_scroll)
}

// ---- app icons ------------------------------------------------------------

/// 12x12 pixel art: `.` transparent, `W` white, `K` near-black, `g` slate.
/// Crisp at any icon size because cells are mapped with integer nearest-neighbour.
fn icon_art(kind: AppKind) -> &'static [&'static str; 12] {
    match kind {
        AppKind::Terminal => &[
            "............", ".WW.........", "..WW........", "..WWWWWW....",
            "..WW........", ".WW.........", "............", "..WWWWWWWW..",
            "............", "............", "............", "............",
        ],
        AppKind::Files => &[
            "............", ".WWWWW......", ".WKKKW......", ".WWWWWWWWWW.",
            ".WKKKKKKKKW.", ".WKKKKKKKKW.", ".WKKKKKKKKW.", ".WKKKKKKKKW.",
            ".WWWWWWWWWW.", "............", "............", "............",
        ],
        AppKind::Browser => &[
            "............", "....WWWW....", "..WWggggWW..", ".WggggggggW.",
            "WggWWggWWggW", "WgWWWWWWWWgW", "WgWWWWWWWWgW", "WggWWggWWggW",
            ".WggggggggW.", "..WWggggWW..", "....WWWW....", "............",
        ],
        AppKind::Sound => &[
            "............", ".......WW...", "......WWWW..", ".....WW..WW.",
            ".WWWWW..WW..", ".WWWWWWWWW..", ".WWWWW..WW..", ".....WW..WW.",
            "......WWWW..", ".......WW...", "............", "............",
        ],
        AppKind::Network => &[
            "............", "..WWW..WWW..", ".W...WW...W.", "W....WW....W",
            "W..WWWWWW..W", "W..W....W..W", ".W.W....W.W.", "..W......W..",
            "..WW....WW..", "...W....W...", "............", "............",
        ],
        AppKind::Settings => &[
            "....WWWW....", "..WWWWWWWW..", ".WWKWWWWKWW.", "WWKKWWWWKKWW",
            "WWKKWWWWKKWW", "WWWWWKKWWWWW", "WWWWWKKWWWWW", "WWKKWWWWKKWW",
            "WWKKWWWWKKWW", ".WWKWWWWKWW.", "..WWWWWWWW..", "....WWWW....",
        ],
        AppKind::TaskMgr => &[
            "WWWWWWWWWWWW", "WKKKKKKKKKKW", "WKKWWKKKWWWK", "WKWWWWKWWWWK",
            "WKKKKKKKKKKW", "WKWWKKKWWKKW", "WKKKKKKKKKKW", "WKKWWKWWKWWW",
            "WKKKKKKKKKKW", "WWWWWWWWWWWW", "............", "............",
        ],
        AppKind::Games => &[
            "WWWWWWWWWWWW", "WKWKWKWKWKWK", "WKKKKKKKKKWK", "WKKWKKKKWKWK",
            "WKKKKKKKKKWK", "WKWKKKKKKWWK", "WKKKKKKKKKWK", "WKKKWKKWKKWK",
            "WKKKKKKKKKWK", "WWWWWWWWWWWW", "............", "............",
        ],
        AppKind::Console2 => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKWWKKKKKKKW","WKKWKKKKKKKW","WKWWKKKKKKKW","WKKKKKKKKKKW","WKKKKKKKKKWW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............","............"],
        AppKind::Theme => &["WWWWWWWWWWWW","WKWKWKWKWKWK","WKKKWKKWKKWK","WKWWWKWWWKWK","WKKKKKKKKKWK","WKWWWKWWWKWK","WKKKWKKWKKWK","WKWKWKWKWKWK","WWWWWWWWWWWW","............","............","............"],
        AppKind::Disks => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKWWWWWWWWKW","WKKKKKKKKKKW","WKWKWKWKWKWK","WKKKKKKKKKKW","WKWWWWWWWWKW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............","............"],
        AppKind::Notes2 => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKWWWWWWWWWK","WKKKKKKKKKKW","WKWWWWKKKKKW","WKKKKKKKKKKW","WKWWWWWWKKWK","WKKKKKKKKKKW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............"],
        AppKind::Notepad => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKWWWWWWWWWK","WKKKKKKKKKKW","WKWWWWKKKKKW","WKKKKKKKKKKW","WKWWWWWWKKWK","WKKKKKKKKKKW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............"],
        AppKind::Map => &["WWWWWWWWWWWW","WKWWWKWWWKWK","WKKWKWKWKKWK","WKWWWKWKWKWK","WKKKKWKWKKKW","WKWWWKWKWKWK","WKKWKWKWKKWK","WKWWWKWWWKWK","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............"],
        AppKind::Games2 => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKWKWKWKWKWK","WKKKWKKWKKWK","WKWKKWKKKWKW","WKKKKKKKKKWK","WKKWKWKWKKWK","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............","............"],
        AppKind::Media => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKKWWKKKKKKW","WKKWKWKKKKKW","WKKWKKWKKKKW","WKKWKKKWKKKW","WKKWKKKKWKKW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............","............"],
        AppKind::Dice => &["WWWWWWWWWWWW","WKKKKKKKKKKW","WKKKWKKWKKWK","WKKKKKKKKKKW","WKKWKKWKKWKW","WKKKKKKKKKKW","WKKWKKWKKWKW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............","............"],
        AppKind::CoinFlip => &["....WWWW....","..WWWWWWWW..",".WWWKKKKWWW.","WWWKKKKKWWWW","WWWKWWWWKWWW","WWWKKKKKWWWW",".WWWKKKKWWW.","..WWWWWWWW..","....WWWW....","............","............","............"],
        AppKind::ColorPicker => &["WWWWWWWWWWWW","WKWKWKWKWKWK","WKKWWWKKWKWK","WKWKKKWKWKWK","WKKKWKKWKWKK","WKWWWKKWKWKW","WKKKKKKKKKWK","WKKKKKKKKKWK","WWWWWWWWWWWW","............","............","............"],
        AppKind::Keyboard => &["WWWWWWWWWWWW","WKWKWKWKWKWK","WKKKKKKKKKKW","WKWKWKWKWKWK","WKKKKKKKKKKW","WKWWWWWWWWWW","WKKKKKKKKKKW","WKKKKKKKKKKW","WWWWWWWWWWWW","............","............","............"],
        AppKind::Stopwatch => &[
            "....WWWW....", "...WWWWWW...", "..WWWWWWWW..", ".WWWWWWWWWW.",
            ".WWWKWWWWWW.", ".WWKKWWWWWW.", ".WWWWWWWWWW.", ".WWWWWWWWWW.",
            "..WWWWWWWW..", "...WWWWWW...", "....WWWW....", "............",
        ],
        AppKind::Piano => &[
            "WWWWWWWWWWWW", "WKWKKWKWKKWK", "WKWKKWKWKKWK", "WKWKKWKWKKWK",
            "WKWKKWKWKKWK", "WKKKKKKKKKKK", "WKKKKKKKKKKK", "WKKKKKKKKKKK",
            "WWWWWWWWWWWW", "............", "............", "............",
        ],
        AppKind::Calendar => &[
            "WWWWWWWWWWWW", "WKKKKKKKKKKW", "WKWKWKWKWKKW", "WKKKKKKKKKKW",
            "WKWWWKKWWWKW", "WKKKKKKKKKKW", "WKWWKKWWKKWW", "WKKKKKKKKKKW",
            "WKWKKWKWWKKW", "WKKKKKKKKKKW", "WWWWWWWWWWWW", "............",
        ],
        AppKind::ImageViewer => &[
            "WWWWWWWWWWWW", "WKKKKKKKKKKW", "WKKWWWKKWWKW", "WKKWKKWKKWKW",
            "WKKWWWKKKKWK", "WKKKKKKKKKKW", "WKKKWKKKKKWK", "WKKKKKKWKWKK",
            "WKKKKKKKKKWK", "WWWWWWWWWWWW", "............", "............",
        ],
        AppKind::RecycleBin => &[
            "WWWWWWWWWWWW", "WKKKKKKKKKKW", "WKKKKKKKKKWK", "WKWKWKWKWKWK",
            "WKWKWKWKWKWK", "WKWKWKWKWKWK", "WKKWKWKWKWKK", "WKKKKKKKKKKW",
            "WKKKKKKKKKKW", "WWWWWWWWWWWW", "............", "............",
        ],
        AppKind::SysInfo => &[
            "WWWWWWWWWWWW", "WKKKKKKKKKKW", "WKWWWWWWWWKW", "WKWKWWWWKWKW",
            "WKWWWWWWWWKW", "WKKKKKKKKKKW", "WKKWKKKKKKWK", "WKWKKKKKKKWK",
            "WKKKKKKKKKKW", "WWWWWWWWWWWW", "............", "............",
        ],
        AppKind::Registry => &[
            "WWWWWWWWWWWW", "WKWKWKWKWKWK", "WWWWWWWWWWWW", "WKWWWWWWWWWK",
            "WKKWKKKKKKWK", "WKKKWKKKKKWK", "WKWWWWWWWWWK", "WKKKKKKKKKWK",
            "WKKKKKKKKKWK", "WWWWWWWWWWWW", "............", "............",
        ],
        AppKind::About => &[
            "............", "....WWWW....", "...WKKKKW...", "..WKWWWWKW..",
            "..WKWKKWKW..", "..WKWKKWKW..", "..WKWWWWKW..", "..WKKKKKKW..",
            "..WKW....WK.", "...WWWWWW...", "............", "............",
        ],
        AppKind::Calculator => &[
            "............", ".WWWWWWWWWW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WKWKWKWKWK.", ".WWWWWWWWWW.", ".WKWKWKWKWK.",
            ".WWWWWWWWWW.", ".WKWKWKWKWK.", "...WWWWWW...", "............",
        ],
        AppKind::Notes => &[
            "............", ".WWWWWWWWWW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WKWWWWWWKW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WWWWWWWWWW.", "............", "............",
        ],
        AppKind::Paint => &[
            "............", "....WWWW....", "..WWKKKKWW..", ".WKKWWWWKKW.",
            "WKWKKWWKKKW.", "WKKWKKWKKKW.", "WKKWKKWKKKW.", "WKWKKWWKKKW.",
            ".WKKWWWWKKW.", "..WWKKKKWW..", "....WWWW....", "............",
        ],
        AppKind::Monitor => &[
            "............", ".WWWWWWWWWW.", ".WKKKKKKKKW.", ".WKKKKKKKKW.",
            ".WKWWKKKKKW.", ".WKWKWKKWKW.", ".WKWKWWKWKW.", ".WKWKKKKWKW.",
            ".WKWWKKWWKW.", ".WKKKKKKKKW.", ".WWWWWWWWWW.", "............",
        ],
        AppKind::Clock => &[
            "............", "....WWWW....", "...WKKKKW...", "..WKWWWWKW..",
            ".WKW....WKW.", ".WKW.WW.WKW.", ".WKW.WW.WKW.", ".WKW....WKW.",
            "..WKWWWWKW..", "...WKKKKW...", "....WWWW....", "............",
        ],
        AppKind::Weather => &[
            "............", "....WWWW....", "..WWWWWWWW..", ".WWKKKKKKWW.",
            "WWKKKKKKKKWW", "WWKKWWWWKKWW", "WWKKWWWWKKWW", "WWKKKKKKKKWW",
            ".WWKKKKKKWW.", "..WWWWWWWW..", "............", "............",
        ],
        AppKind::Todo => &[
            "............", ".WWWWWWWWWW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WKWWWWWWKW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WWWWWWWWWW.", "............", "............",
        ],
        AppKind::Editor => &[
            "............", ".WWWWWWWWWW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WKWWWWWWKW.", ".WKKKKKKKKW.", ".WKWWWWWWKW.",
            ".WKKKKKKKKW.", ".WWWWWWWWWW.", "............", "............",
        ],
        AppKind::Shutdown => &[
            "............", "....WWWW....", "..WWK..KWW..", ".WK......KW.",
            "WK........KW", "W....KK....W", "W....KK....W", "WK........KW",
            ".WK......KW.", "..WWK..KWW..", "....WWWW....", "............",
        ],
    }
}

fn draw_app_icon(bb: &mut [u32], kind: AppKind, x: i32, y: i32, size: i32) {
    if size <= 0 { return; }
    render::draw_rounded_rect(bb, x, y, size, size, (size / 4).max(2), kind.color());
    // top inset highlight (subtle glass edge)
    draw_rect(bb, x + 2, y + 2, (size - 4).max(0), 1, 0x008894A8);
    let art = icon_art(kind);
    for row in 0usize..12 {
        let py = y + ((row as i32) * size) / 12;
        let ph = (((row as i32) + 1) * size) / 12 - ((row as i32) * size) / 12;
        for col in 0usize..12 {
            let row_str = art.get(row).copied().unwrap_or("............");
            let ch = row_str.as_bytes().get(col).copied().unwrap_or(b'.');
            if ch == b'.' { continue; }
            let color = match ch { b'W' => 0x00FFFFFF, b'g' => 0x00CBD5E1, _ => 0x00111827 };
            let px = x + ((col as i32) * size) / 12;
            let pw = (((col as i32) + 1) * size) / 12 - ((col as i32) * size) / 12;
            draw_rect(bb, px, py, pw, ph, color);
        }
    }
}

/// Text is positioned by its first visible pixel (ink top), never by a
/// padded cell, so every label lands where its box says it should.
fn draw_text(bb: &mut [u32], x: i32, y: i32, s: &str, size: TextSize, color: u32) -> i32 {
    font::draw_str(bb, render::width(), render::width(), render::height(), x, y, s, size, color)
}
fn draw_text_centered(bb: &mut [u32], cx: i32, y: i32, s: &str, size: TextSize, color: u32) {
    font::draw_str_centered(bb, render::width(), render::width(), render::height(), cx, y, s, size, color, FontFace::ProductSans);
}
fn draw_text_bold(bb: &mut [u32], x: i32, y: i32, s: &str, size: TextSize, color: u32) {
    font::draw_str_face(bb, render::width(), render::width(), render::height(), x, y, s, size, color, FontFace::ProductSansBold);
}

/// Render the whole desktop **without** the cursor. The cursor is composited
/// separately (live, into the hardware framebuffer) so mouse movement never
/// invalidates this cached scene.
pub fn render_scene(ui: &Ui, bb: &mut [u32]) {
    let sw = render::width() as i32; let sh = render::height() as i32;
    let count = APPS.len() as i32;
    let ms = mouse::state();

    // Desktop liquid-glass branding
    draw_text_bold(bb, 28, 28, "Goose OS", TextSize::Display, 0x00F8FAFC);
    draw_text(bb, 30, 64, "Rust + Goose + C + C++ + ASM", TextSize::Body, 0x00DDE7F3);
    draw_text(bb, 30, 86, "Liquid Glass UI  |  PE32 .exe  |  240 FPS target", TextSize::Small, 0x00C7D8EA);

    // --- Start button (bottom-left, hover + press tween) ---
    let sr = start_btn_rect(sh);
    let sh_t = ui.start_hover.value().clamp(0.0, 1.0);
    let sp_t = ui.start_press.value().clamp(0.0, 1.0);
    let scale = 1.0 + 0.06 * sh_t - 0.10 * sp_t; // macOS press squash
    let extra = ((start_btn() as f32) * (scale - 1.0)) as i32;
    let bx0 = sr.0 - extra / 2; let by0 = sr.1 - extra / 2; let bs = start_btn() + extra;
    render::draw_liquid_glass(bb, bx0, by0, bs, bs, 12, 200 + (sh_t * 38.0) as u8, 0x001E293B);
    // 2x2 launchpad grid (crisper than the old solid blue square)
    let gx = bx0 + 10; let gy = by0 + 8; let gs = (bs - 20) / 2;
    draw_rect(bb, gx, gy, gs - 2, gs - 2, 0x00FF5F57);
    draw_rect(bb, gx + gs, gy, gs - 2, gs - 2, 0x00FEBB2C);
    draw_rect(bb, gx, gy + gs, gs - 2, gs - 2, 0x0038BDF8);
    draw_rect(bb, gx + gs, gy + gs, gs - 2, gs - 2, 0x0034C759);
    draw_text_centered(bb, bx0 + bs / 2, by0 + bs - 13, "START", TextSize::Small, 0x00FFFFFF);

    // --- Dock (bottom-center macOS, magnify + lift tween) ---
    let dw = dock_width(count);
    let dx = dock_origin_x(sw, count);
    let dy = dock_origin_y(sh);
    // macOS dock: bigger blur + lower tint for a cleaner liquid-glass shelf
    render::draw_liquid_glass(bb, dx, dy, dw, dock_icon() + dock_pad() * 2, d(18), 150, 0x001E293B);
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
        draw_app_icon(bb, AppKind::from_name(app.name), ix, iy, isize);
        if hot {
            let tw = font::str_width(app.name, TextSize::Small) + 12;
            render::draw_liquid_glass(bb, r.0 + r.2 / 2 - tw / 2, iy - 24, tw, 18, 7, 220, 0x00000000);
            draw_text_centered(bb, r.0 + r.2 / 2, iy - 21, app.name, TextSize::Small, 0x00FFFFFF);
        }
    }

    // --- Taskbar clock (12/24h + date), bottom-right ---
    let sh2 = sh;
    let dt = crate::rtc::DateTime::default();
    let h24 = dt.hour24 as i32;
    let hh = if ui.clock_24h { h24 } else { let x = h24 % 12; if x == 0 { 12 } else { x } };
    let ampm = if h24 < 12 { "AM" } else { "PM" };
    let time_str = if ui.clock_24h { alloc::format!("{:02}:{:02}:{:02}", hh, dt.minute, dt.second) }
                   else { alloc::format!("{:02}:{:02}:{:02} {}", hh, dt.minute, dt.second, ampm) };
    let date_str = alloc::format!("{}/{:02}/{:02}", dt.year, dt.month, dt.day);
    let rx = sw - 8;
    let ty = dock_origin_y(sh2) - 22;
    let tw = font::str_width(&time_str, TextSize::Small);
    let dw = font::str_width(&date_str, TextSize::Small);
    draw_text(bb, rx - tw, ty, &time_str, TextSize::Small, 0x00FFFFFF);
    draw_text(bb, rx - dw, ty + 13, &date_str, TextSize::Small, 0x00DDE7F3);

    // --- Start menu (spring scale + fade + slide; macOS + Windows7) ---
    let t = ui.menu_anim.value().clamp(0.0, 1.0);
    if t > 0.001 {
        let mr = start_menu_rect(sh);
        let scale = 0.90 + 0.10 * t;
        let mw = (mr.2 as f32 * scale) as i32; let mh = (mr.3 as f32 * scale) as i32;
        let slide = ((1.0 - t) * 16.0) as i32; // Windows7 slide-up
        let mx = mr.0; let my = mr.1 + (mh - mr.3) / 2 + slide;
        let alpha = (235.0 * t) as u8;
        // **Windows + Ubuntu + macOS** style start menu: liquid-glass panel,
        // accent header, brand, search bar, app list, footer, shutdown.
        render::draw_liquid_glass(bb, mx, my, mw, mh, 14, alpha.max(1), 0x001E293B);
        render::draw_rounded_rect(bb, mx, my, mw, (MENU_HEADER as f32 * scale) as i32, 14, 0x000F172A); // header
        render::draw_rounded_rect(bb, mx + 8, my + 6, 16, 16, 8, 0x0038BDF8);              // brand dot (macOS/Ubuntu)
        draw_text_bold(bb, mx + 30, my + 8, "GOOSE OS", TextSize::Body, 0x00FFFFFF);          // Windows/Ubuntu title
        // search box (Windows 11 / macOS Spotlight / Ubuntu)
        render::draw_rounded_rect(bb, mx + 6, my + (MENU_HEADER as f32*scale) as i32 + MENU_PAD, mw - 12, (MENU_SEARCH_H as f32*scale) as i32, 6, 0x00334155);
        if ui.search_len > 0 {
            draw_text(bb, mx + 12, my + (MENU_HEADER as f32*scale) as i32 + MENU_PAD + 6, &alloc::format!("Search: {}", search_str(ui)), TextSize::Small, 0x00FFFFFF);
        } else {
            draw_text(bb, mx + 12, my + (MENU_HEADER as f32*scale) as i32 + MENU_PAD + 6, "Search (type to filter)", TextSize::Small, 0x0094A3B8);
        }
        if t > 0.45 {
            let reveal = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
            let slide_items = ((1.0 - reveal) * 10.0) as i32;
            let item_h = menu_item_h(scale).max(1);
            let list_top = menu_apps_top(my, scale) + slide_items;
            let list_h = (my + mh - MENU_FOOTER - list_top).max(item_h);
            let visible = (list_h / item_h).max(1);
            // count matching apps for scrollbar + clamp scroll
            let total = (0..count).filter(|&i| search_matches(ui, APPS[i as usize].name)).count() as i32;
            let scroll = ui.menu_scroll.clamp(0, (total - visible).max(0));
            let mut shown = 0i32;
            for i in 0..count {
                let app = &APPS[i as usize];
                if !search_matches(ui, app.name) { continue; }
                if shown < scroll { shown += 1; continue; }
                let row = shown - scroll;
                if row >= visible { shown += 1; continue; }
                let iy = list_top + row * item_h;
                let item_rect = (mx + 4, iy, mw - 8 - SB_THICK, item_h);
                let hot = point_in(ms.x, ms.y, item_rect);
                if hot { render::draw_rounded_rect(bb, item_rect.0, item_rect.1, item_rect.2, item_rect.3, 6, 0x002563EB); }
                draw_app_icon(bb, AppKind::from_name(app.name), mx + 10, iy + 4, 16);
                draw_text(bb, mx + 32, iy + 7, app.name, TextSize::Body, 0x00FFFFFF);
                shown += 1;
            }
            // vertical scrollbar for the start menu
            draw_scrollbar_v(bb, mx + mw - SB_THICK - 2, list_top, list_h, total, visible, scroll);
        }
        // footer (Windows power / Ubuntu / macOS): shutdown
        let fy = my + mh - MENU_FOOTER;
        render::draw_rounded_rect(bb, mx + 1, fy - 2, mw - 2, MENU_FOOTER, 0, 0x000F172A);
        render::draw_liquid_glass(bb, mx + mw - 92, fy + 2, 84, 18, 7, 235, 0x00991B1B);
        draw_text(bb, mx + mw - 84, fy + 6, "SHUTDOWN", TextSize::Small, 0x00FFFFFF);
    }

    // --- Open app windows ---
    render_windows(ui, bb, sw, sh);
}

/// Compatibility entry point: full frame including cursor (used by tools /
/// tests that want a single call). The fast main loop uses `render_scene` +
/// `goose::cursor::draw_cursor_live`.
pub fn render(ui: &Ui, bb: &mut [u32]) {
    render_scene(ui, bb);
    let ms = mouse::state();
    crate::goose::cursor::draw_cursor(bb, ms.x, ms.y, ms.left);
}

// ---- scene cache key ------------------------------------------------------

#[inline]
fn mix(h: &mut u64, v: u64) {
    *h ^= v.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    *h = h.rotate_left(31).wrapping_add(0xD1B5_4A32_D192_ED03);
}

#[inline]
fn q(v: f32) -> u64 { ((v.clamp(-2.0, 2.0) * 64.0) as i32) as u64 }

/// Hash everything that affects the desktop image (but NOT raw mouse
/// position: that only moves the live cursor). Used to skip full redraws.
pub fn scene_state(ui: &Ui) -> u64 {
    let mut h = 0x243F_6A88_85A3_08D3u64;
    mix(&mut h, render::generation());
    mix(&mut h, render::width() as u64);
    mix(&mut h, render::height() as u64);
    mix(&mut h, ui.start_menu_open as u64);
    mix(&mut h, ui.window_count as u64);
    mix(&mut h, ui.focused as u64);
    mix(&mut h, q(ui.menu_anim.value()));
    mix(&mut h, q(ui.start_hover.value()));
    mix(&mut h, q(ui.start_press.value()));
    mix(&mut h, q(ui.menu_hover.value()));
    for t in ui.dock_hover.iter() { mix(&mut h, q(t.value())); }
    for i in 0..ui.window_count {
        let w = &ui.windows[i];
        mix(&mut h, w.kind as u64);
        mix(&mut h, (w.x as i64) as u64);
        mix(&mut h, (w.y as i64) as u64);
        mix(&mut h, (w.w as i64) as u64);
        mix(&mut h, (w.h as i64) as u64);
        mix(&mut h, w.minimized as u64);
        mix(&mut h, w.maximized as u64);
        mix(&mut h, q(w.open_anim.value()));
    }

    // Direct (non-tweened) hover highlights: start button, dock tooltips,
    // and start-menu item highlights.
    let ms = mouse::state();
    let sw = render::width() as i32; let sh = render::height() as i32;
    let mut hover = if point_in(ms.x, ms.y, start_btn_rect(sh)) { 1u64 } else { 0 };
    for i in 0..APPS.len() as i32 {
        if point_in(ms.x, ms.y, dock_item_rect(sw, sh, APPS.len() as i32, i)) { hover |= 1u64 << (i + 1); }
    }
    if ui.start_menu_open {
        let mr = start_menu_rect(sh);
        let t = ui.menu_anim.value().clamp(0.0, 1.0);
        let scale = 0.90 + 0.10 * t;
        let mw = (mr.2 as f32 * scale) as i32; let mh = (mr.3 as f32 * scale) as i32;
        let slide = ((1.0 - t) * 16.0) as i32;
        let mx = mr.0; let my = mr.1 + (mh - mr.3) / 2 + slide;
        if t > 0.45 {
            let slide_items = ((1.0 - ((t - 0.45) / 0.55).clamp(0.0, 1.0)) * 10.0) as i32;
            for i in 0..APPS.len() as i32 {
                let iy = menu_item_y(my, scale, i) + slide_items;
                if point_in(ms.x, ms.y, (mx + 4, iy, mw - 8, menu_item_h(scale).max(1))) { hover |= 1u64 << (20 + i); }
            }
        }
    }
    mix(&mut h, hover);

    // Interactive app state (must trigger a redraw when it changes).
    mix(&mut h, ui.calc.acc as u64);
    mix(&mut h, ui.calc.value as u64);
    mix(&mut h, ui.calc.op as u64);
    mix(&mut h, ui.calc.fresh as u64);
    mix(&mut h, ui.note_page as u64);
    mix(&mut h, ui.browser_page as u64);
    for d in ui.todo_done.iter() { mix(&mut h, *d as u64); }
    mix(&mut h, ui.term_last as u64);
    mix(&mut h, ui.paint_color as u64);
    for &p in ui.paint.iter() { mix(&mut h, p as u64); }
    mix(&mut h, crate::fs::generation());
    mix(&mut h, ui.drag_win.unwrap_or(usize::MAX) as u64);
    mix(&mut h, ui.resize_win.unwrap_or(usize::MAX) as u64);
    mix(&mut h, ui.resize_edge as u64);
    // Keep time/heap-dependent apps fresh (Clock/Monitor) with a low-rate tick.
    mix(&mut h, (crate::pit::ticks() / 1000) as u64);
    h
}

// ---- input + animation ----------------------------------------------------

/// Advance all tweens by `dt_ms`.
pub fn update_anim(ui: &mut Ui, dt_ms: u32) {
    ui.menu_anim.update(dt_ms);
    ui.start_hover.update(dt_ms);
    ui.start_press.update(dt_ms);
    ui.menu_hover.update(dt_ms);
    for t in ui.dock_hover.iter_mut() { t.update(dt_ms); }
    for i in 0..ui.window_count { ui.windows[i].open_anim.update(dt_ms); }
}

// ---- helper buffers --------------------------------------------------------

#[inline] pub fn files_path_str(ui: &Ui) -> &str {
    core::str::from_utf8(&ui.files_path[..ui.files_path_len]).unwrap_or("/")
}
#[inline] pub fn file_view_str(ui: &Ui) -> &str {
    core::str::from_utf8(&ui.files_view[..ui.files_view_len]).unwrap_or("")
}
#[inline] pub fn editor_str(ui: &Ui) -> &str {
    core::str::from_utf8(&ui.editor_text[..ui.editor_len]).unwrap_or("")
}
#[inline] pub fn term_str(ui: &Ui) -> &str {
    core::str::from_utf8(&ui.term_line[..ui.term_len]).unwrap_or("")
}
#[inline] pub fn search_str(ui: &Ui) -> &str {
    core::str::from_utf8(&ui.search_text[..ui.search_len]).unwrap_or("")
}
pub fn search_matches(ui: &Ui, name: &str) -> bool {
    let q = search_str(ui);
    if q.is_empty() { return true; }
    let mut low = [0u8; 32];
    for (i, b) in name.bytes().enumerate().take(32) { low[i] = b.to_ascii_lowercase(); }
    let needle = q.as_bytes();
    low[..name.len().min(32)].windows(needle.len()).any(|w| w == needle)
}

fn buf_set(dst: &mut [u8], len: &mut usize, s: &str) {
    let cap = dst.len();
    let b = s.as_bytes(); let n = b.len().min(cap);
    dst[..n].copy_from_slice(&b[..n]); *len = n;
}
fn buf_push(dst: &mut [u8], len: &mut usize, byte: u8) {
    let cap = dst.len();
    if *len < cap { dst[*len] = byte; *len += 1; }
}

pub fn set_files_path(ui: &mut Ui, path: &str) {
    let n = path.len().min(ui.files_path.len());
    ui.files_path[..n].copy_from_slice(&path.as_bytes()[..n]);
    ui.files_path_len = n;
    ui.files_sel = 0; ui.files_scroll = 0; ui.files_view_open = false;
}

fn files_join(dir: &str, name: &str, out: &mut [u8; 128]) -> usize {
    let mut s = if dir.ends_with('/') { alloc::string::String::from(dir) } else { alloc::format!("{}/", dir) };
    s.push_str(name);
    let n = s.len().min(out.len());
    out[..n].copy_from_slice(&s.as_bytes()[..n]);
    n
}

fn files_parent(ui: &mut Ui) {
    let p = files_path_str(ui);
    let parent = if p == "/" { "/".to_string() } else {
        let t = p.trim_end_matches('/');
        match t.rfind('/') { Some(0) => "/".to_string(), Some(i) => t[..i].to_string(), None => "/".to_string() }
    };
    set_files_path(ui, &parent);
}

/// Keyboard input routed to the focused app.
pub fn on_key(ui: &mut Ui, c: u8) {
    let focused_kind = if ui.focused < ui.window_count { Some(ui.windows[ui.focused].kind) } else { None };
    match c {
        8 => { // backspace
            if ui.start_menu_open && ui.search_len > 0 { ui.search_len -= 1; return; }
            match focused_kind {
                Some(AppKind::Editor) => { if ui.editor_len > 0 { ui.editor_len -= 1; } }
                Some(AppKind::Terminal) => { if ui.term_len > 0 { ui.term_len -= 1; } }
                _ => {}
            }
            return;
        }
        13 | 10 => { // enter
            if focused_kind == Some(AppKind::Terminal) {
                let cmd = term_str(ui).to_string();
                let reply = match cmd.as_str() {
                    "help" => "help | echo | ver | ls | clear | date".to_string(),
                    "ver" => "Goose OS 8.0 (Rust + Goose + C/C++ + ASM)".to_string(),
                    "echo" => "".to_string(),
                    "ls" => crate::fs::vfs().list("/").map(|v| v.join("  ")).unwrap_or_else(|_| "(empty)".to_string()),
                    "clear" => { ui.term_len = 0; String::new() }
                    "date" => "Goose OS uptime from PIT ticks".to_string(),
                    _ if cmd.starts_with("echo ") => cmd[5..].to_string(),
                    _ if cmd.is_empty() => String::new(),
                    _ => "unknown command (try help)".to_string(),
                };
                buf_set(&mut ui.term_reply, &mut ui.term_reply_len, &reply);
                ui.term_len = 0;
            }
            return;
        }
        27 => { ui.files_view_open = false; ui.start_menu_open = false; return; } // escape
        _ => {}
    }
    if c < 0x20 { return; }
    match focused_kind {
        Some(AppKind::Editor) => buf_push(&mut ui.editor_text, &mut ui.editor_len, c),
        Some(AppKind::Terminal) => buf_push(&mut ui.term_line, &mut ui.term_len, c),
        _ => {}
    }
    if ui.start_menu_open && ui.search_len < ui.search_text.len() {
        buf_push(&mut ui.search_text, &mut ui.search_len, c);
    }
}

/// Dynamic cursor kind depending on what's under the pointer.
pub fn cursor_at(ui: &Ui, mx: i32, my: i32) -> crate::goose::cursor::CursorKind {
    use crate::goose::cursor::CursorKind::*;
    // Paint canvas -> crosshair
    let count = APPS.len() as i32;
    // scan windows top-down (last = topmost)
    let mut i = ui.window_count;
    while i > 0 {
        i -= 1;
        let win = &ui.windows[i];
        if !win.open || win.minimized { continue; }
        let (x, y, w, h) = (win.x, win.y, win.w, win.h);
        if mx < x - 6 || mx > x + w + 6 || my < y - 6 || my > y + h + 6 { continue; }
        if !win.maximized {
            let m = 6;
            let on_l = mx >= x - m && mx <= x + m;
            let on_r = mx >= x + w - m && mx <= x + w + m;
            let on_t = my >= y - m && my <= y + m;
            let on_b = my >= y + h - m && my <= y + h + m;
            if (on_l || on_r) && (on_t || on_b) { return ResizeD; }
            if on_l || on_r { return ResizeH; }
            if on_t || on_b { return ResizeV; }
        }
        if my >= y && my < y + TITLEBAR { return Move; }
        if win.kind == AppKind::Paint {
            let px0 = x + 14; let py0 = y + TITLEBAR + 12;
            if point_in(mx, my, paint_rect(px0, py0)) { return Crosshair; }
        }
        if win.kind == AppKind::Editor { return Text; }
        if win.kind == AppKind::Terminal && my > y + TITLEBAR { return Text; }
        return Arrow;
    }
    let _ = count;
    Arrow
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

    // ---- window interaction (Windows-style move/resize/min/max/close) ----
    if !ms.left {
        ui.drag_win = None;
        ui.resize_win = None;
    }
    if ms.left {
        if let Some(di) = ui.drag_win {
            if di < ui.window_count && ui.windows[di].open && !ui.windows[di].maximized {
                let sw2 = sw; let sh2 = sh;
                let w2 = ui.windows[di].w; let _h2 = ui.windows[di].h;
                ui.windows[di].x = (ms.x - ui.drag_ox).clamp(-w2 + 80, sw2 - 80);
                ui.windows[di].y = (ms.y - ui.drag_oy).clamp(0, sh2 - 60);
                ui.windows[di].normal = (ui.windows[di].x, ui.windows[di].y, ui.windows[di].w, ui.windows[di].h);
            }
            return;
        }
        if let Some(ri) = ui.resize_win {
            if ri < ui.window_count && ui.windows[ri].open {
                let (ox, oy, ow, oh) = ui.resize_orig;
                let dx = ms.x - ui.resize_mouse.0;
                let dy = ms.y - ui.resize_mouse.1;
                let e = ui.resize_edge;
                let mut nx = ox; let mut ny = oy; let mut nw = ow; let mut nh = oh;
                if e & 1 != 0 { nx = ox + dx; nw = ow - dx; }
                if e & 2 != 0 { nw = ow + dx; }
                if e & 4 != 0 { ny = oy + dy; nh = oh - dy; }
                if e & 8 != 0 { nh = oh + dy; }
                let sw2 = render::width() as i32;
                let sh2 = render::height() as i32;
                nw = nw.clamp(220, sw2.max(220));
                nh = nh.clamp(120, sh2.max(120));
                if e & 1 != 0 { nx = ox + ow - nw; }
                if e & 4 != 0 { ny = oy + oh - nh; }
                nx = nx.clamp(0, (sw2 - 80).max(0));
                ny = ny.clamp(0, (sh2 - 60).max(0));
                ui.windows[ri].x = nx; ui.windows[ri].y = ny; ui.windows[ri].w = nw; ui.windows[ri].h = nh;
                ui.windows[ri].normal = (nx,ny,nw,nh);
            }
            return;
        }
    }

    if left_click {
        let mut i = ui.window_count;
        while i > 0 {
            i -= 1;
            let win = ui.windows[i];
            if !win.open || win.minimized { continue; }
            let (x,y,w,h)=(win.x,win.y,win.w,win.h);
            let bw = 28; let bh = 20; let by = y + 4;
            let close_x = x + w - bw - 6;
            let max_x = close_x - bw - 2;
            let min_x = max_x - bw - 2;
            if point_in(ms.x, ms.y, (close_x, by, bw, bh)) { close_window(ui, i); button_sound(); return; }
            if point_in(ms.x, ms.y, (max_x, by, bw, bh)) { focus_window(ui, i); toggle_maximize(ui, ui.focused); button_sound(); return; }
            if point_in(ms.x, ms.y, (min_x, by, bw, bh)) { focus_window(ui, i); minimize_window(ui, ui.focused); button_sound(); return; }
            // resize edges
            let edge = window_resize_edge(&win, ms.x, ms.y);
            if edge != 0 {
                focus_window(ui, i);
                ui.resize_win = Some(ui.focused);
                ui.resize_edge = edge;
                let fw = ui.windows[ui.focused];
                ui.resize_orig = (fw.x, fw.y, fw.w, fw.h);
                ui.resize_mouse = (ms.x, ms.y);
                return;
            }
            // titlebar drag
            if point_in(ms.x, ms.y, (x, y, w, TITLEBAR)) {
                focus_window(ui, i);
                let fw = ui.windows[ui.focused];
                if !fw.maximized {
                    ui.drag_win = Some(ui.focused);
                    ui.drag_ox = ms.x - fw.x;
                    ui.drag_oy = ms.y - fw.y;
                }
                return;
            }
            // app-specific buttons
            let cx=x+14; let cy=y+TITLEBAR+12;
            match win.kind {
                AppKind::Sound => {
                    if point_in(ms.x, ms.y, (cx, cy+42, 96, 30)) { focus_window(ui, i); button_sound(); crate::goose::audio::tone(523,120); crate::goose::audio::tone(784,120); return; }
                }
                AppKind::Shutdown => {
                    if point_in(ms.x, ms.y, (cx, cy+30, 120, 30)) { focus_window(ui, i); button_sound(); crate::kprintln!("[shutdown] powering off..."); crate::shutdown::shutdown(); }
                }
                AppKind::Settings => {
                    if point_in(ms.x, ms.y, (cx, cy+40, 52, 26)) { focus_window(ui, i); crate::goose::render::set_dpi(1.0); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+60, cy+40, 52, 26)) { focus_window(ui, i); crate::goose::render::set_dpi(1.5); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+120, cy+40, 52, 26)) { focus_window(ui, i); crate::goose::render::set_dpi(2.0); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx, cy+104, 52, 26)) { focus_window(ui, i); crate::goose::render::set_resolution(1280, 720); clamp_windows(ui); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+60, cy+104, 52, 26)) { focus_window(ui, i); crate::goose::render::set_resolution(1366, 768); clamp_windows(ui); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+120, cy+104, 52, 26)) { focus_window(ui, i); crate::goose::render::set_resolution(1600, 900); clamp_windows(ui); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx, cy+132, 52, 26)) { focus_window(ui, i); crate::goose::render::set_resolution(1920, 1080); clamp_windows(ui); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx, cy+186, 52, 26)) { focus_window(ui, i); crate::mouse::set_sensitivity(0.5); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+60, cy+186, 52, 26)) { focus_window(ui, i); crate::mouse::set_sensitivity(1.0); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+120, cy+186, 52, 26)) { focus_window(ui, i); crate::mouse::set_sensitivity(2.0); button_sound(); return; }
                }
                AppKind::Network => {
                    if point_in(ms.x, ms.y, (cx, cy + 72, 96, 24)) {
                        focus_window(ui, i); ui.net_refresh = ui.net_refresh.wrapping_add(1);
                        button_sound(); return;
                    }
                }
                AppKind::About => {
                    if point_in(ms.x, ms.y, (cx, cy + 96, 72, 24)) {
                        focus_window(ui, i); ui.about_page = (ui.about_page + 1) % 3;
                        button_sound(); return;
                    }
                }
                AppKind::Clock => {
                    if point_in(ms.x, ms.y, (cx, cy + 246, 120, 24)) {
                        focus_window(ui, i); ui.clock_24h = !ui.clock_24h;
                        button_sound(); return;
                    }
                }
                AppKind::Weather => {
                    if point_in(ms.x, ms.y, (cx + 120, cy + 22, 64, 22)) {
                        focus_window(ui, i); ui.weather_city = (ui.weather_city + 1) % 4;
                        button_sound(); return;
                    }
                }
                AppKind::Monitor => {
                    if point_in(ms.x, ms.y, (cx, cy + 124, 96, 24)) {
                        focus_window(ui, i);
                        let mut v = alloc::vec![0u8; 4096];
                        for b in v.iter_mut() { *b = 1; }
                        button_sound(); return;
                    }
                }
                AppKind::TaskMgr => {
                    if point_in(ms.x, ms.y, (cx + 120, cy, 96, 22)) { focus_window(ui, i); ui.task_refresh = ui.task_refresh.wrapping_add(1); button_sound(); return; }
                }
                AppKind::Registry => {
                    let mut ly = cy + 26;
                    for ki in 0..4usize {
                        if point_in(ms.x, ms.y, (cx + 4, ly, 200, 18)) {
                            focus_window(ui, i); ui.reg_expand[ki % ui.reg_expand.len()] = !ui.reg_expand[ki % ui.reg_expand.len()];
                            button_sound(); return;
                        }
                        ly += 18;
                    }
                }
                AppKind::Games => {
                    if point_in(ms.x, ms.y, (cx + 70, cy + 170, 120, 30)) {
                        focus_window(ui, i); ui.game_score += 1; if ui.game_score > ui.game_best { ui.game_best = ui.game_score; }
                        button_sound(); return;
                    }
                }
                AppKind::Calendar => {
                    if point_in(ms.x, ms.y, (cx + 4, cy + h - TITLEBAR - 22, 28, 18)) { focus_window(ui, i); ui.cal_month -= 1; button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx + 36, cy + h - TITLEBAR - 22, 28, 18)) { focus_window(ui, i); ui.cal_month += 1; button_sound(); return; }
                }
                AppKind::RecycleBin => {
                    if point_in(ms.x, ms.y, (cx + 4, cy + h - TITLEBAR - 40, 110, 20)) { focus_window(ui, i); ui.recycle = [true; 4]; button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx + 120, cy + h - TITLEBAR - 40, 90, 20)) { focus_window(ui, i); ui.recycle = [false; 4]; button_sound(); return; }
                    for k in 0..4usize { if point_in(ms.x, ms.y, (cx + 4, cy + 24 + k as i32*20, 200, 18)) { focus_window(ui, i); ui.recycle[k] = !ui.recycle[k]; button_sound(); return; } }
                }
                AppKind::Stopwatch => {
                    let now = crate::pit::ticks();
                    if point_in(ms.x, ms.y, (cx + 10, cy + h - TITLEBAR - 52, 90, 26)) {
                        focus_window(ui, i);
                        if ui.sw_running { ui.sw_acc = ui.sw_acc.wrapping_add(now.wrapping_sub(ui.sw_start)); ui.sw_running = false; }
                        else { ui.sw_start = now; ui.sw_running = true; }
                        button_sound(); return;
                    }
                    if point_in(ms.x, ms.y, (cx + 110, cy + h - TITLEBAR - 52, 90, 26)) { focus_window(ui, i); ui.sw_running=false; ui.sw_acc=0; ui.sw_start=now; button_sound(); return; }
                }
                AppKind::Piano => {
                    let freqs = [262u32, 294, 330, 349, 392, 440, 494, 523];
                    let kw = (w - 28 - 8) / 8; let kh = h - TITLEBAR - 40;
                    for k in 0..8i32 {
                        let kx = cx + 4 + k * kw;
                        if point_in(ms.x, ms.y, (kx, cy + 24, kw - 2, kh)) {
                            focus_window(ui, i); crate::goose::audio::tone(freqs[k as usize], 120); return;
                        }
                    }
                }
                AppKind::Dice => { if point_in(ms.x, ms.y, (cx + w/2 - 50, cy + h - TITLEBAR - 56, 100, 26)) { focus_window(ui, i); let t = crate::pit::ticks(); ui.dice_face = (t % 6) as u8 + 1; button_sound(); return; } }
                AppKind::CoinFlip => { if point_in(ms.x, ms.y, (cx + w/2 - 50, cy + h - TITLEBAR - 56, 100, 26)) { focus_window(ui, i); ui.coin_heads = (crate::pit::ticks() % 2) == 0; button_sound(); return; } }
                AppKind::ColorPicker => {
                    let cols = [0x00EF4444u32,0x00F59E0B,0x00EAB308,0x0016A34A,0x00059669,0x000284C7,0x002563EB,0x008B5CF6,0x00DB2777,0x00111111,0x00FFFFFF,0x006B7280];
                    for (i, c) in cols.iter().enumerate() { let kx = cx + (i%6) as i32 * 44; let ky = cy + 24 + (i/6) as i32 * 44; if point_in(ms.x, ms.y, (kx, ky, 36, 36)) { focus_window(ui, i); ui.picked_color = *c; button_sound(); return; } }
                }
                AppKind::Calculator => {
                    for row in 0..4 {
                        for col in 0..4 {
                            if point_in(ms.x, ms.y, calc_key_rect(cx, cy, col, row)) {
                                focus_window(ui, i);
                                let key = CALC_KEYS[row as usize][col as usize];
                                match key {
                                    "C" => { ui.calc.acc = 0; ui.calc.value = 0; ui.calc.op = 0; ui.calc.fresh = true; }
                                    "=" => calc_apply(&mut ui.calc),
                                    "+" | "-" | "*" | "/" => {
                                        calc_apply(&mut ui.calc);
                                        ui.calc.acc = ui.calc.value;
                                        ui.calc.op = match key { "+" => 1, "-" => 2, "*" => 3, _ => 4 };
                                        ui.calc.fresh = true;
                                    }
                                    _ => {
                                        if let Ok(d) = key.parse::<i32>() {
                                            ui.calc.value = if ui.calc.fresh { d } else { ui.calc.value.wrapping_mul(10).wrapping_add(d) };
                                            ui.calc.fresh = false;
                                        }
                                    }
                                }
                                button_sound(); return;
                            }
                        }
                    }
                }
                AppKind::Notes => {
                    if point_in(ms.x, ms.y, (cx + w - 102, cy + h - TITLEBAR - 58, 64, 26)) {
                        focus_window(ui, i);
                        ui.note_page = (ui.note_page + 1) % 3;
                        button_sound(); return;
                    }
                }
                AppKind::Todo => {
                    for ti in 0..4 {
                        if point_in(ms.x, ms.y, (cx, cy + 24 + ti as i32 * 22, w, 18)) {
                            focus_window(ui, i);
                            ui.todo_done[ti] = !ui.todo_done[ti];
                            button_sound(); return;
                        }
                    }
                }
                AppKind::Paint => {
                    for pi in 0..7 {
                        if point_in(ms.x, ms.y, (cx + pi as i32 * 30, cy + h - TITLEBAR - 52, 24, 20)) {
                            focus_window(ui, i);
                            ui.paint_color = pi as u8;
                            button_sound(); return;
                        }
                    }
                }
                AppKind::Browser => {
                    if point_in(ms.x, ms.y, (cx, cy, 24, 22)) {
                        focus_window(ui, i);
                        if ui.browser_page > 0 { ui.browser_page -= 1; }
                        button_sound(); return;
                    }
                    if point_in(ms.x, ms.y, (cx+28, cy, 24, 22)) {
                        focus_window(ui, i);
                        if ui.browser_page + 1 < crate::browser::PAGES.len() { ui.browser_page += 1; }
                        button_sound(); return;
                    }
                    if point_in(ms.x, ms.y, (cx+56, cy, 24, 22)) {
                        focus_window(ui, i);
                        ui.browser_page = 0;
                        button_sound(); return;
                    }
                }
                AppKind::Files => {
                    let dir = files_path_str(ui).to_string();
                    // toolbar: back / up / new / delete
                    if point_in(ms.x, ms.y, (cx, cy, 34, 20)) { focus_window(ui, i); files_parent(ui); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+38, cy, 34, 20)) { focus_window(ui, i); files_parent(ui); button_sound(); return; }
                    if point_in(ms.x, ms.y, (cx+76, cy, 40, 20)) {
                        focus_window(ui, i);
                        let p = if dir == "/" { "/new.txt".to_string() } else { alloc::format!("{}/new.txt", dir) };
                        crate::fs::vfs_mut().write_file(&p, b"New file\n").ok();
                        button_sound(); return;
                    }
                    if point_in(ms.x, ms.y, (cx+120, cy, 40, 20)) {
                        focus_window(ui, i);
                        if let Ok(entries) = crate::fs::vfs().list(&dir) {
                            if ui.files_sel > 0 && ui.files_sel <= entries.len() {
                                let name = &entries[ui.files_sel - 1];
                                let full = if dir == "/" { alloc::format!("/{}", name) } else { alloc::format!("{}/{}", dir, name) };
                                crate::fs::vfs_mut().remove(&full).ok();
                            }
                        }
                        button_sound(); return;
                    }
                    // viewer close
                    if ui.files_view_open && point_in(ms.x, ms.y, (cx + w - 34, cy, 30, 20)) {
                        ui.files_view_open = false; focus_window(ui, i); button_sound(); return;
                    }
                    if let Ok(entries) = crate::fs::vfs().list(&dir) {
                        let mut iy = cy + 24;
                        let mut idx = 0usize;
                        if dir != "/" {
                            if point_in(ms.x, ms.y, (cx, iy, w - 20, 16)) { focus_window(ui, i); files_parent(ui); button_sound(); return; }
                            iy += 16;
                        }
                        let skip = ui.files_scroll * 10;
                        for it in entries.iter().skip(skip).take(10) {
                            idx += 1;
                            if point_in(ms.x, ms.y, (cx, iy, w - 20, 16)) {
                                focus_window(ui, i);
                                ui.files_sel = skip + idx;
                                let full = if dir == "/" { alloc::format!("/{}", it) } else { alloc::format!("{}/{}", dir, it) };
                                if crate::fs::vfs().is_dir(&full) {
                                    set_files_path(ui, &full);
                                } else if it.to_ascii_lowercase().ends_with(".exe") {
                                    let data = crate::fs::vfs().read_file(&full).ok();
                                    if let Some(bytes) = data {
                                        let mut scratch = alloc::vec![0u8; 256 * 1024];
                                        let base = scratch.as_ptr() as u32;
                                        match crate::pe::run_exe(&bytes, &mut scratch, base) {
                                            Ok(code) => { buf_set(&mut ui.files_view, &mut ui.files_view_len, &alloc::format!("{} exited {}", it, code)); ui.files_view_open = true; }
                                            Err(e) => { buf_set(&mut ui.files_view, &mut ui.files_view_len, &alloc::format!("error {:?}", e)); ui.files_view_open = true; }
                                        }
                                    }
                                } else if let Ok(data) = crate::fs::vfs().read_file(&full) {
                                    let text = String::from_utf8_lossy(&data[..data.len().min(240)]).to_string();
                                    buf_set(&mut ui.files_view, &mut ui.files_view_len, &text);
                                    ui.files_view_open = true;
                                }
                                button_sound(); return;
                            }
                            iy += 16;
                        }
                        // vertical scrollbar track click
                        let sbx = cx + w - 28;
                        let sby = cy + 40;
                        let sbh = (h - 56).max(20);
                        if point_in(ms.x, ms.y, (sbx, sby, SB_THICK, sbh)) {
                            ui.files_scroll = sb_v_scroll_at(sby, sbh, ms.y, entries.len() as i32, 10) as usize / 10;
                            button_sound(); return;
                        }
                        // horizontal scrollbar track click
                        let hbar_y = cy + h - 14;
                        if point_in(ms.x, ms.y, (cx + 4, hbar_y, w - 26, SB_THICK)) {
                            let max_name = entries.iter().map(|n| n.len() as i32 + 10).max().unwrap_or(0);
                            ui.files_hscroll = sb_v_scroll_at(cx + 4, w - 26, ms.x, max_name, (w / 7).max(10)) as usize;
                            button_sound(); return;
                        }
                    }
                }
                _ => {}
            }
            // click inside window: consume
            if point_in(ms.x, ms.y, (x,y,w,h)) { focus_window(ui, i); return; }
        }
    }

    // Paint: continuous drawing while the button is held (not just on click).
    if ms.left {
        for i in 0..ui.window_count {
            let win = ui.windows[i];
            if !win.open || win.kind != AppKind::Paint { continue; }
            let px0 = win.x + 14; let py0 = win.y + TITLEBAR + 12;
            let pr = paint_rect(px0, py0);
            if point_in(ms.x, ms.y, pr) {
                let ix = ((ms.x - pr.0) / 8) as usize;
                let iy = ((ms.y - pr.1) / 8) as usize;
                if ix < PAINT_W && iy < PAINT_H { ui.paint[iy * PAINT_W + ix] = ui.paint_color; }
            }
        }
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
        let t = ui.menu_anim.value().clamp(0.0, 1.0);
        let scale = 0.90 + 0.10 * t;
        let mw = (mr.2 as f32 * scale) as i32; let mh = (mr.3 as f32 * scale) as i32;
        let slide = ((1.0 - t) * 16.0) as i32;
        let mx = mr.0; let my = mr.1 + (mh - mr.3) / 2 + slide;
        // search box focus
        if point_in(ms.x, ms.y, (mx + 6, my + (MENU_HEADER as f32*scale) as i32 + MENU_PAD, mw - 12, (MENU_SEARCH_H as f32*scale) as i32)) {
            ui.search_focused = true; button_sound(); return;
        }
        // footer power button
        if point_in(ms.x, ms.y, (mx + mw - 92, my + mh - MENU_FOOTER, 88, MENU_FOOTER)) {
            button_sound(); launch_app(ui, "SHUTDOWN"); return;
        }
        let slide_items = if t > 0.45 { ((1.0 - ((t - 0.45) / 0.55).clamp(0.0, 1.0)) * 10.0) as i32 } else { 0 };
        let item_h = menu_item_h(scale).max(1);
        let list_top = menu_apps_top(my, scale) + if t > 0.45 { slide_items } else { 0 };
        let list_h = (my + mh - MENU_FOOTER - list_top).max(item_h);
        let visible = (list_h / item_h).max(1);
        let total = (0..count).filter(|&i| search_matches(ui, APPS[i as usize].name)).count() as i32;
        let scroll = ui.menu_scroll.clamp(0, (total - visible).max(0));
        // scrollbar track click
        if t > 0.45 && point_in(ms.x, ms.y, (mx + mw - SB_THICK - 2, list_top, SB_THICK, list_h)) {
            ui.menu_scroll = sb_v_scroll_at(list_top, list_h, ms.y, total, visible);
            button_sound(); return;
        }
        let mut shown = 0i32;
        for i in 0..count {
            let app_name = APPS[i as usize].name;
            if !search_matches(ui, app_name) { continue; }
            // Items are not drawn until t > 0.45; ignore clicks before reveal.
            if t <= 0.45 { shown += 1; continue; }
            if shown < scroll { shown += 1; continue; }
            let row = shown - scroll;
            shown += 1;
            if row >= visible { continue; }
            let iy = list_top + row * item_h;
            if point_in(ms.x, ms.y, (mx + 4, iy, mw - 8 - SB_THICK, item_h)) {
                if !search_matches(ui, APPS[i as usize].name) { continue; }
                button_sound();
                launch_app(ui, APPS[i as usize].name);
                ui.search_len = 0; ui.search_focused = false;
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
            launch_app(ui, APPS[i as usize].name);
            return;
        }
    }
}


/// Open (or focus) an app window.
pub fn open_app_window(ui: &mut Ui, kind: AppKind) {
    // if already open, restore/focus it
    for i in 0..ui.window_count {
        if ui.windows[i].open && ui.windows[i].kind == kind {
            ui.windows[i].minimized = false;
            focus_window(ui, i);
            return;
        }
    }
    if ui.window_count >= MAX_WINDOWS { return; }
    let (w, h) = kind.default_size();
    let sw = render::width() as i32; let sh = render::height() as i32;
    let n = ui.window_count as i32;
    let idx = ui.window_count;
    let x = ((sw - w) / 2 + n * 28).clamp(0, (sw - 80).max(0));
    let y = ((sh - h) / 2 + n * 24).clamp(24, (sh - 80).max(24));
    // macOS Genie: window springs/scales out from source point
    let src_x = sw / 2; let src_y = sh - 60; // dock area
    let mut anim = Tween::new(0.0, 1.0, 320, Easing::Spring);
    anim.update(0);
    ui.windows[idx] = Window { kind, x, y, w, h, open: true, minimized: false, maximized: false, normal: (x,y,w,h), open_anim: anim, src_x, src_y };
    ui.window_count += 1;
    ui.focused = idx;
}

pub fn close_window(ui: &mut Ui, idx: usize) {
    if idx < ui.window_count { ui.windows[idx].open = false; }
    ui.drag_win = None;
    ui.resize_win = None;
    // compact
    let mut w = [Window { kind: AppKind::About, x:0,y:0,w:0,h:0,open:false, minimized:false, maximized:false, normal:(0,0,0,0), open_anim: Tween::idle(1.0), src_x:0,src_y:0 }; MAX_WINDOWS];
    let mut n = 0usize;
    for i in 0..ui.window_count { if ui.windows[i].open { w[n]=ui.windows[i]; n+=1; } }
    ui.windows = w; ui.window_count = n;
    if ui.focused >= ui.window_count { ui.focused = ui.window_count.saturating_sub(1); }
}

fn focus_window(ui: &mut Ui, idx: usize) {
    if idx >= ui.window_count { return; }
    let w = ui.windows[idx];
    for j in idx..ui.window_count - 1 { ui.windows[j] = ui.windows[j + 1]; }
    ui.windows[ui.window_count - 1] = w;
    ui.focused = ui.window_count - 1;
}

fn work_area(sw: i32, sh: i32) -> (i32, i32, i32, i32) {
    let top = 0;
    let bottom = dock_origin_y(sh) - 8;
    (0, top, sw, (bottom - top).max(120))
}

fn toggle_maximize(ui: &mut Ui, idx: usize) {
    if idx >= ui.window_count { return; }
    let sw = render::width() as i32; let sh = render::height() as i32;
    let w = &mut ui.windows[idx];
    if w.maximized {
        let (nx, ny, nw, nh) = w.normal;
        w.x = nx; w.y = ny; w.w = nw; w.h = nh;
        w.maximized = false;
    } else {
        w.normal = (w.x, w.y, w.w, w.h);
        let wa = work_area(sw, sh);
        w.x = wa.0; w.y = wa.1; w.w = wa.2; w.h = wa.3;
        w.maximized = true;
    }
}

fn minimize_window(ui: &mut Ui, idx: usize) {
    if idx < ui.window_count { ui.windows[idx].minimized = true; }
}

fn clamp_windows(ui: &mut Ui) {
    let sw = render::width() as i32;
    let sh = render::height() as i32;
    let wa = work_area(sw, sh);
    for i in 0..ui.window_count {
        let w = &mut ui.windows[i];
        if !w.open { continue; }
        if w.maximized {
            w.x = wa.0; w.y = wa.1; w.w = wa.2; w.h = wa.3;
            continue;
        }
        w.w = w.w.clamp(220, sw.max(220));
        w.h = w.h.clamp(120, sh.max(120));
        w.x = w.x.clamp(0, (sw - 80).max(0));
        w.y = w.y.clamp(0, (sh - 80).max(0));
        w.normal = (w.x, w.y, w.w, w.h);
    }
}

fn window_resize_edge(win: &Window, mx: i32, my: i32) -> u8 {
    if win.maximized || win.minimized { return 0; }
    let (x, y, w, h) = (win.x, win.y, win.w, win.h);
    let m = 6;
    let on_l = mx >= x - m && mx <= x + m;
    let on_r = mx >= x + w - m && mx <= x + w + m;
    let on_t = my >= y - m && my <= y + m;
    let on_b = my >= y + h - m && my <= y + h + m;
    if !(mx >= x - m && mx <= x + w + m && my >= y - m && my <= y + h + m) { return 0; }
    let mut e = 0u8;
    if on_l { e |= 1; } if on_r { e |= 2; } if on_t { e |= 4; } if on_b { e |= 8; }
    e
}

fn render_windows(ui: &Ui, bb: &mut [u32], sw: i32, sh: i32) {
    for i in 0..ui.window_count {
        let win = &ui.windows[i];
        if !win.open || win.minimized { continue; }
        draw_window(bb, win, i == ui.focused, sw, sh, ui);
    }
}

const TITLEBAR: i32 = 28;

fn draw_window(bb: &mut [u32], win: &Window, focused: bool, _sw: i32, _sh: i32, ui: &Ui) {
    // macOS **Genie**: spring scale + fade + slide out of source toward target.
    let g = win.open_anim.value().clamp(0.0, 1.6);
    let base_w = win.w; let base_h = win.h;
    let scale = 0.08 + 0.92 * g.min(1.0);                 // 0.08 -> 1 (+ spring overshoot)
    let w = ((base_w as f32) * scale) as i32;
    let h = ((base_h as f32) * scale) as i32;
    // interpolate center from genie source -> window center
    let tcx = win.x + base_w / 2; let tcy = win.y + base_h / 2;
    let k = (1.0 - g.min(1.0)).max(0.0);
    let cx = (tcx as f32 + (win.src_x - tcx) as f32 * k) as i32;
    let cy = (tcy as f32 + (win.src_y - tcy) as f32 * k) as i32;
    let x = cx - w / 2; let y = cy - h / 2;
    let (x,y,w,h)=(x,y,w,h);
    // two soft shadow passes (no hard black box)
    draw_rounded_alpha(bb, x+8, y+10, w, h, 16, 0x00000000, 36);
    draw_rounded_alpha(bb, x+3, y+4, w, h, 14, 0x00081420, 56);
    // liquid glass panel
    let glass_tint = if focused { 0x00F8FAFC } else { 0x00E2E8F0 };
    let glass_alpha = if focused { 210 } else { 190 };
    render::draw_liquid_glass(bb, x, y, w, h, 14, glass_alpha, glass_tint);
    // titlebar glass strip
    render::draw_liquid_glass(bb, x+1, y+1, (w-2).max(1), TITLEBAR, 13, if focused { 120 } else { 90 }, 0x00FFFFFF);
    draw_rect(bb, x + 10, y + TITLEBAR, (w - 20).max(0), 1, 0x0094A3B8);
    // Windows-style caption buttons on right: minimize, maximize, close
    let bw = 28; let bh = 20; let by = y + 4;
    let close_x = x + w - bw - 6;
    let max_x = close_x - bw - 2;
    let min_x = max_x - bw - 2;
    render::draw_liquid_glass(bb, min_x, by, bw, bh, 4, 170, 0x00E5E7EB);
    render::draw_liquid_glass(bb, max_x, by, bw, bh, 4, 170, 0x00E5E7EB);
    render::draw_liquid_glass(bb, close_x, by, bw, bh, 4, 210, 0x00EF4444);
    draw_text_centered(bb, min_x + bw/2, by + 4, "_", TextSize::Small, 0x00111827);
    draw_text_centered(bb, max_x + bw/2, by + 4, if win.maximized { "=" } else { "[]"}, TextSize::Small, 0x00111827);
    draw_text_centered(bb, close_x + bw/2, by + 4, "X", TextSize::Small, 0x00FFFFFF);
    // title
    draw_text(bb, x + 12, y + 7, win.kind.title(), TextSize::Body, 0x00111111);

    // content area
    let cx = x + 14; let cy = y + TITLEBAR + 12; let cw = w - 28; let ch = h - TITLEBAR - 24;
    draw_app_content(bb, win.kind, cx, cy, cw, ch, ui);
}

/// Decimal formatter for stat panels (no `alloc`, no `format!`).
fn fmt_i32(v: i32) -> ([u8; 12], usize) {
    let mut buf = [b'0'; 12];
    let neg = v < 0;
    let mut n: u32 = if neg { v.wrapping_neg() as u32 } else { v as u32 };
    let mut end = 12usize;
    if n == 0 { end -= 1; buf[end] = b'0'; }
    while n > 0 { end -= 1; buf[end] = b'0' + (n % 10) as u8; n /= 10; }
    if neg { end -= 1; buf[end] = b'-'; }
    (buf, 12 - end)
}

fn draw_i32(bb: &mut [u32], x: i32, y: i32, v: i32, size: TextSize, color: u32) {
    let (buf, len) = fmt_i32(v);
    if let Ok(s) = core::str::from_utf8(&buf[12 - len..]) {
        draw_text(bb, x, y, s, size, color);
    }
}

const CALC_KEYS: [[&str; 4]; 4] = [
    ["7", "8", "9", "/"],
    ["4", "5", "6", "*"],
    ["1", "2", "3", "-"],
    ["C", "0", "=", "+"],
];

fn calc_key_rect(cx: i32, cy: i32, col: i32, row: i32) -> (i32, i32, i32, i32) {
    (cx + col * 48, cy + 48 + row * 42, 44, 38)
}

fn paint_rect(cx: i32, cy: i32) -> (i32, i32, i32, i32) {
    (cx, cy + 24, (PAINT_W * 8) as i32, (PAINT_H * 8) as i32)
}

fn calc_apply(c: &mut CalcState) {
    c.value = match c.op {
        1 => c.acc.wrapping_add(c.value),
        2 => c.acc.wrapping_sub(c.value),
        3 => c.acc.wrapping_mul(c.value),
        4 => if c.value == 0 || (c.acc == i32::MIN && c.value == -1) { 0 } else { c.acc / c.value },
        _ => c.value,
    };
    c.op = 0; c.acc = 0; c.fresh = true;
}

fn draw_app_content(bb: &mut [u32], kind: AppKind, cx: i32, cy: i32, cw: i32, ch: i32, ui: &Ui) {
    match kind {
        AppKind::Terminal => {
            render::draw_rounded_rect(bb, cx, cy, cw, ch, 8, 0x00111111);
            draw_text(bb, cx+10, cy+8, "GOOSE-OS TERMINAL  (type: help)", TextSize::Small, 0x0058D68D);
            draw_text(bb, cx+10, cy+26, "goose-os$ hello", TextSize::Small, 0x00FFFFFF);
            draw_text(bb, cx+10, cy+42, "Hello from Goose OS!", TextSize::Small, 0x00CCCCCC);
            if ui.term_reply_len > 0 {
                let r = core::str::from_utf8(&ui.term_reply[..ui.term_reply_len]).unwrap_or("");
                let mut ly = cy + 58;
                for part in r.as_bytes().chunks(48).take(6) {
                    if let Ok(line) = core::str::from_utf8(part) { draw_text(bb, cx+10, ly, line, TextSize::Small, 0x00A7F3D0); }
                    ly += 15;
                }
            }
            let prompt = alloc::format!("goose-os$ {}", term_str(ui));
            draw_text(bb, cx+10, cy + ch - 28, &prompt, TextSize::Small, 0x0058D68D);
            draw_rect(bb, cx + 10 + font::str_width(&prompt, TextSize::Small), cy + ch - 28, 6, 12, 0x0058D68D);
        }
        AppKind::Files => {
            let dir = files_path_str(ui).to_string();
            draw_text_bold(bb, cx, cy, &alloc::format!("FILES {}", dir), TextSize::Small, 0x00111111);
            // toolbar
            let tools = ["[..]", "[UP]", "[NEW]", "[DEL]"];
            for (ti, t) in tools.iter().enumerate() {
                let tx = cx + (ti as i32) * 38;
                render::draw_liquid_glass(bb, tx, cy + 18, if ti < 2 { 34 } else { 40 }, 18, 4, 220, 0x00E2E8F0);
                draw_text_centered(bb, tx + 17, cy + 22, t, TextSize::Small, 0x00111827);
            }
            let mut iy = cy + 40;
            if let Ok(entries) = crate::fs::vfs().list(&dir) {
                if dir != "/" {
                    draw_text(bb, cx + 4, iy, "../", TextSize::Small, 0x006B7280);
                    iy += 16;
                }
                let skip = ui.files_scroll * 10;
                let mut row = skip;
                let total = entries.len() as i32;
                let sbx = cx + cw - 16;
                let sby = cy + 40;
                let sbh = (ch - 56).max(20);
                let hscroll_chars = ui.files_hscroll;
                for it in entries.iter().skip(skip).take(10) {
                    let full = if dir == "/" { alloc::format!("/{}", it) } else { alloc::format!("{}/{}", dir, it) };
                    let is_dir = crate::fs::vfs().is_dir(&full);
                    let sz = crate::fs::vfs().size(&full).unwrap_or(0);
                    if row + 1 == ui.files_sel {
                        render::draw_rounded_rect(bb, cx, iy - 1, cw - 18, 16, 3, 0x00DBEAFE);
                    }
                    render::draw_rounded_rect(bb, cx + 4, iy + 2, 10, 10, 2, if is_dir { 0x00F59E0B } else { 0x002563EB });
                    let label = if is_dir { alloc::format!("[D] {}", it) } else { alloc::format!("{} ({}B)", it, sz) };
                    let label_scroll = if hscroll_chars < label.len() { &label[hscroll_chars..] } else { "" };
                    draw_text(bb, cx + 20, iy, label_scroll, TextSize::Small, 0x00222222);
                    iy += 16;
                    row += 1;
                }
                if entries.is_empty() { draw_text(bb, cx + 4, iy, "(empty)", TextSize::Small, 0x006B7280); }
                // vertical scrollbar
                draw_scrollbar_v(bb, sbx, sby, sbh, total, 10, ui.files_scroll as i32 * 10);
                // horizontal scrollbar (for long names)
                let hbar_y = cy + ch - 14;
                let max_name = entries.iter().map(|n| n.len() as i32 + 10).max().unwrap_or(0);
                draw_scrollbar_h(bb, cx + 4, hbar_y, cw - 22, max_name, (cw / 7).max(10), hscroll_chars as i32);
            }
            if ui.files_view_open {
                let vx = cx + 8; let vy = cy + 40;
                let vw = (cw - 24).max(100); let vh = (ch - 60).max(80);
                render::draw_liquid_glass(bb, vx, vy, vw, vh, 10, 245, 0x00FFFFFF);
                render::draw_liquid_glass(bb, vx + vw - 34, vy + 4, 30, 18, 4, 230, 0x00EF4444);
                draw_text_centered(bb, vx + vw - 19, vy + 8, "X", TextSize::Small, 0x00FFFFFF);
                draw_text_bold(bb, vx + 8, vy + 8, "FILE VIEWER", TextSize::Small, 0x001D4ED8);
                let txt = file_view_str(ui);
                let mut ly = vy + 26;
                for part in txt.as_bytes().chunks(42).take(8) {
                    if let Ok(line) = core::str::from_utf8(part) { draw_text(bb, vx + 8, ly, line, TextSize::Small, 0x00111827); }
                    ly += 15;
                }
                if txt.is_empty() { draw_text(bb, vx + 8, ly, "(empty file)", TextSize::Small, 0x006B7280); }
            }
        }
        AppKind::Browser => {
            let idx = ui.browser_page % crate::browser::PAGES.len();
            let page = crate::browser::navigate(crate::browser::PAGES[idx]);
            // toolbar with prev/next/home
            render::draw_liquid_glass(bb, cx, cy, 24, 22, 6, 230, 0x00E2E8F0);
            draw_text_centered(bb, cx+12, cy+6, "<", TextSize::Small, 0x00111827);
            render::draw_liquid_glass(bb, cx+28, cy, 24, 22, 6, 230, 0x00E2E8F0);
            draw_text_centered(bb, cx+40, cy+6, ">", TextSize::Small, 0x00111827);
            render::draw_liquid_glass(bb, cx+56, cy, 24, 22, 6, 230, 0x00E2E8F0);
            draw_text_centered(bb, cx+68, cy+6, "H", TextSize::Small, 0x00111827);
            render::draw_liquid_glass(bb, cx+84, cy, (cw-84).max(20), 22, 6, 225, 0x00FFFFFF);
            draw_text(bb, cx+92, cy+6, &page.url, TextSize::Small, 0x00555555);
            // title
            draw_text_bold(bb, cx, cy+28, &page.title, TextSize::Body, 0x00059669);
            // body lines
            let mut ly = cy + 50;
            for line in page.text.iter().take(9) { draw_text(bb, cx, ly, line, TextSize::Small, 0x00222222); ly += 16; }
            draw_text(bb, cx, cy + ch - 14, "Rust HTML renderer (local pages)", TextSize::Small, 0x0094A3B8);
        }
        AppKind::Sound => {
            draw_text_bold(bb, cx, cy, "SOUND", TextSize::Body, 0x00DB2777);
            draw_text(bb, cx, cy+20, "AC97 + PC speaker", TextSize::Small, 0x00222222);
            // PLAY button
            render::draw_liquid_glass(bb, cx, cy+42, 96, 30, 8, 230, 0x00DB2777);
            draw_text_centered(bb, cx+48, cy+51, "PLAY", TextSize::Small, 0x00FFFFFF);
            // store clickable rect via a sentinel: handled in update_input
        }
        AppKind::Network => {
            draw_text_bold(bb, cx, cy, "NETWORK", TextSize::Body, 0x00F59E0B);
            draw_text(bb, cx, cy+22, "e1000 wired + Wi-Fi", TextSize::Small, 0x00222222);
            draw_text(bb, cx, cy+40, "IP 10.0.2.15  GW 10.0.2.2", TextSize::Small, 0x00222222);
            let pkts = 12 + ui.net_refresh * 7;
            draw_text(bb, cx, cy+58, &alloc::format!("Link up | packets {}", pkts), TextSize::Small, 0x00555555);
            render::draw_liquid_glass(bb, cx, cy+72, 96, 24, 6, 230, 0x00F59E0B);
            draw_text_centered(bb, cx+48, cy+78, "REFRESH", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::Settings => {
            draw_text_bold(bb, cx, cy, "SETTINGS", TextSize::Body, 0x007C3AED);
            draw_text(bb, cx, cy+21, "DPI:", TextSize::Small, 0x00222222);
            // DPI buttons 1 / 1.5 / 2 ; drawn; clicks handled in update_input
            draw_dpi_button(bb, cx,      cy+40, "1",   crate::goose::render::dpi() >= 0.99 && crate::goose::render::dpi() < 1.25);
            draw_dpi_button(bb, cx+60,   cy+40, "1.5", crate::goose::render::dpi() >= 1.25 && crate::goose::render::dpi() < 1.75);
            draw_dpi_button(bb, cx+120,  cy+40, "2",   crate::goose::render::dpi() >= 1.75);
            draw_text(bb, cx, cy+88, "RESOLUTION", TextSize::Small, 0x00222222);
            let (rw, rh) = (crate::goose::render::width(), crate::goose::render::height());
            draw_dpi_button(bb, cx,      cy+104, "1280", rw == 1280 && rh == 720);
            draw_dpi_button(bb, cx+60,   cy+104, "1366", rw == 1366 && rh == 768);
            draw_dpi_button(bb, cx+120,  cy+104, "1600", rw == 1600 && rh == 900);
            draw_dpi_button(bb, cx,      cy+132, "1920", rw == 1920 && rh == 1080);
            draw_text(bb, cx, cy+168, "POINTER SPEED", TextSize::Small, 0x00222222);
            draw_dpi_button(bb, cx,      cy+186, "0.5", crate::mouse::sensitivity() >= 0.4 && crate::mouse::sensitivity() < 0.75);
            draw_dpi_button(bb, cx+60,   cy+186, "1",   crate::mouse::sensitivity() >= 0.75 && crate::mouse::sensitivity() < 1.5);
            draw_dpi_button(bb, cx+120,  cy+186, "2",   crate::mouse::sensitivity() >= 1.5);
        }
        AppKind::Shutdown => {
            draw_text_bold(bb, cx, cy, "SHUT DOWN", TextSize::Body, 0x00991B1B);
            render::draw_liquid_glass(bb, cx, cy+30, 120, 30, 8, 235, 0x00991B1B);
            draw_text_centered(bb, cx+60, cy+39, "POWER OFF", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::About => {
            draw_text_bold(bb, cx, cy, "ABOUT", TextSize::Body, 0x00EF4444);
            let lines: [&str; 9] = [
                "COMPLETELY VIBECODED OS", "Rust + Goose language", "engine: Goose",
                "C / C++ / C# / ASM / Goose", "RAM adaptive + sound", "240 FPS target",
                "PE32 .exe loader + VFS", "Product Sans vector font", "1280x720 minimum",
            ];
            let page = ui.about_page;
            for i in 0..3 {
                draw_text(bb, cx, cy + 22 + i as i32 * 20, lines[page * 3 + i], TextSize::Small, 0x00222222);
            }
            render::draw_liquid_glass(bb, cx, cy+96, 72, 24, 6, 230, 0x00EF4444);
            draw_text_centered(bb, cx+36, cy+102, "NEXT", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::Calculator => {
            let dw = cw.min(188);
            render::draw_rounded_rect(bb, cx, cy + 2, dw, 36, 7, 0x001B2430);
            let (digits, len) = fmt_i32(ui.calc.value);
            if let Ok(s) = core::str::from_utf8(&digits[12 - len..]) {
                font::draw_str_right(bb, render::width(), render::width(), render::height(),
                                     cx + dw - 12, cy + 11, s, TextSize::Body, 0x00FFFFFF, FontFace::ProductSans);
            }
            for row in 0..4 {
                for col in 0..4 {
                    let r = calc_key_rect(cx, cy, col, row);
                    render::draw_liquid_glass(bb, r.0, r.1, r.2, r.3, 7, 235, 0x00E2E8F0);
                    draw_text_centered(bb, r.0 + r.2 / 2, r.1 + 12, CALC_KEYS[row as usize][col as usize],
                                       TextSize::Body, 0x00111827);
                }
            }
        }
        AppKind::Notes => {
            let notes: [(&str, &str); 3] = [
                ("Welcome", "Goose OS notes. Click NEXT for more."),
                ("Shortcuts", "Start menu: bottom left. Dock: bottom center."),
                ("Engine", "Goose language + Rust no_std kernel."),
            ];
            let p = ui.note_page % notes.len();
            draw_text_bold(bb, cx, cy, notes[p].0, TextSize::Title, 0x00A16207);
            draw_rect(bb, cx, cy + 28, (cw - 10).min(220), 2, 0x00EAB308);
            draw_text(bb, cx, cy + 44, notes[p].1, TextSize::Small, 0x00222222);
            draw_text(bb, cx, cy + 64, "Page 1 of 3", TextSize::Small, 0x006B7280);
            let bx = cx + cw - 74; let by = cy + ch - 34;
            render::draw_liquid_glass(bb, bx, by, 64, 26, 7, 235, 0x00EAB308);
            draw_text_centered(bb, bx + 32, by + 7, "NEXT", TextSize::Small, 0x00111827);
        }
        AppKind::Paint => {
            let pr = paint_rect(cx, cy);
            draw_rect(bb, pr.0 - 2, pr.1 - 2, pr.2 + 4, pr.3 + 4, 0x00111827);
            draw_rect(bb, pr.0, pr.1, pr.2, pr.3, 0x00FFFFFF);
            let palette = [0x00000000u32, 0x00EF4444, 0x00F59E0B, 0x00EAB308,
                           0x0022C55E, 0x003B82F6, 0x008B5CF6];
            for y in 0..PAINT_H {
                for x in 0..PAINT_W {
                    let c = ui.paint[y * PAINT_W + x] as usize;
                    if c == 0 { continue; }
                    draw_rect(bb, pr.0 + x as i32 * 8, pr.1 + y as i32 * 8, 8, 8,
                              palette.get(c).copied().unwrap_or(0x00000000));
                }
            }
            draw_text(bb, cx, cy + 2, "PAINT - drag to draw", TextSize::Small, 0x006B7280);
            for (i, col) in palette.iter().enumerate() {
                let sx = cx + i as i32 * 30;
                let sy = cy + ch - 28;
                draw_rect(bb, sx, sy, 24, 20, *col);
                if i == ui.paint_color as usize { draw_rect(bb, sx, sy + 20, 24, 2, 0x00FFFFFF); }
            }
        }
        AppKind::Clock => {
            draw_text_bold(bb, cx, cy, "CLOCK", TextSize::Body, 0x001D4ED8);
            render::draw_rounded_rect(bb, cx, cy+24, 200, 200, 100, 0x00DBEAFE);
            let dt = crate::rtc::read();
            let h24 = dt.hour24 as i32;
            let h = if ui.clock_24h { h24 } else { let x = h24 % 12; if x == 0 { 12 } else { x } };
            let ampm = if h24 < 12 { " AM" } else { " PM" };
            let txt = alloc::format!("{:02}:{:02}:{:02}{}", h, dt.minute, dt.second, if ui.clock_24h { "" } else { ampm });
            draw_text_centered(bb, cx+100, cy+104, &txt, TextSize::Title, 0x001D4ED8);
            let date = alloc::format!("{} {}, {}, {}", crate::rtc::month_name(&dt), dt.day, dt.year, crate::rtc::weekday_name(&dt));
            draw_text_centered(bb, cx+100, cy+150, &date, TextSize::Small, 0x001D4ED8);
            render::draw_liquid_glass(bb, cx, cy+246, 120, 24, 6, 230, 0x001D4ED8);
            draw_text_centered(bb, cx+60, cy+252, if ui.clock_24h { "24H" } else { "12H" }, TextSize::Small, 0x00FFFFFF);
        }
        AppKind::Weather => {
            draw_text_bold(bb, cx, cy, "WEATHER", TextSize::Body, 0x000284C7);
            let cities = ["Goose City", "Aurora Bay", "Glass Valley", "Pixel Town"];
            let temps = [21, 18, 24, 16];
            let ci = ui.weather_city;
            draw_text(bb, cx, cy+24, &alloc::format!("{}: {} C, Sunny", cities[ci], temps[ci]), TextSize::Small, 0x00222222);
            draw_text(bb, cx, cy+44, &alloc::format!("Wind {} km/h  Humidity {}%", 12 + ci*3, 48 + ci*7), TextSize::Small, 0x00555555);
            render::draw_liquid_glass(bb, cx+120, cy+22, 64, 22, 5, 230, 0x000284C7);
            draw_text_centered(bb, cx+152, cy+27, "NEXT", TextSize::Small, 0x00FFFFFF);
            for i in 0..5 {
                let x = cx + i as i32 * 60;
                draw_rect(bb, x, cy+76, 48, 60, 0x00E0F2FE);
                draw_text_centered(bb, x+24, cy+84, &["Mon","Tue","Wed","Thu","Fri"][i], TextSize::Small, 0x000369A1);
            }
        }
        AppKind::Todo => {
            draw_text_bold(bb, cx, cy, "TODO", TextSize::Body, 0x0016A34A);
            let items = ["Ship OS", "Fix cursor", "Add browser", "Test QEMU"];
            for (i, it) in items.iter().enumerate() {
                let y = cy + 24 + i as i32 * 22;
                render::draw_rounded_rect(bb, cx, y, 16, 16, 4, if ui.todo_done[i] { 0x0016A34A } else { 0x00D1D5DB });
                if ui.todo_done[i] { draw_text(bb, cx+3, y+1, "X", TextSize::Small, 0x00FFFFFF); }
                draw_text(bb, cx+24, y+2, it, TextSize::Small, 0x00222222);
            }
            draw_text(bb, cx, cy + 116, "Click an item to toggle", TextSize::Small, 0x006B7280);
        }
        AppKind::Editor => {
            draw_text_bold(bb, cx, cy, "EDITOR  (type to edit)", TextSize::Small, 0x00334155);
            draw_rect(bb, cx, cy+22, cw-8, ch-38, 0x00F8FAFC);
            let txt = editor_str(ui);
            if txt.is_empty() {
                draw_text(bb, cx+6, cy+30, "(type here - click this window first)", TextSize::Small, 0x0094A3B8);
            } else {
                let mut ly = cy + 30;
                for part in txt.as_bytes().chunks(52).take(10) {
                    if let Ok(line) = core::str::from_utf8(part) { draw_text(bb, cx+6, ly, line, TextSize::Small, 0x00111827); }
                    ly += 15;
                }
            }
            draw_rect(bb, cx + 6 + (txt.len() % 52) as i32 * 7, cy + 30 + (txt.len() / 52) as i32 * 15, 6, 12, 0x00334155);
        }
        AppKind::Monitor => {
            draw_text_bold(bb, cx, cy, "SYSTEM MONITOR", TextSize::Body, 0x000EA5A4);
            let mb = crate::memory::heap_capacity() / (1024 * 1024);
            let used = crate::memory::heap_used() / 1024;
            let rows: [(&str, i32); 4] = [
                ("RAM cache", crate::goose::render::cache_level() as i32),
                ("Heap MiB", mb as i32),
                ("Heap used KiB", used as i32),
                ("Render px", crate::goose::render::width() as i32),
            ];
            for (i, (label, value)) in rows.iter().enumerate() {
                let y = cy + 24 + i as i32 * 22;
                draw_text(bb, cx, y, label, TextSize::Small, 0x00374151);
                draw_i32(bb, cx + 150, y, *value, TextSize::Small, 0x00111827);
            }
            draw_text(bb, cx, cy + 118, "240 FPS target / cached scene", TextSize::Small, 0x006B7280);
            render::draw_liquid_glass(bb, cx, cy + 124, 96, 24, 6, 230, 0x000EA5A4);
            draw_text_centered(bb, cx + 48, cy + 130, "ALLOC 4K", TextSize::Small, 0x00FFFFFF);
            // little load graph
            let gx = cx + 200; let gy = cy + 24;
            for i in 0..12 {
                let hgt = 6 + ((i * 7 + 5) % 26);
                draw_rect(bb, gx + i as i32 * 8, gy + 30 - hgt, 6, hgt as i32, 0x000EA5A4);
            }
        }
        AppKind::TaskMgr => {
            draw_text_bold(bb, cx, cy, "TASK MANAGER", TextSize::Body, 0x00B91C1C);
            render::draw_liquid_glass(bb, cx + 120, cy, 96, 22, 5, 230, 0x00B91C1C);
            draw_text_centered(bb, cx + 168, cy + 5, "REFRESH", TextSize::Small, 0x00FFFFFF);
            draw_text(bb, cx, cy + 26, "Process           CPU    MEM", TextSize::Small, 0x00555555);
            let procs = [("goose-shell", 3, 8), ("kernel", 1, 12), ("terminal", 0, 2), ("idle", 0, 0)];
            for (i, (name, cpu, mem)) in procs.iter().enumerate() {
                let y = cy + 44 + i as i32 * 22;
                let cpu_adj = cpu + (ui.task_refresh % 3) as i32;
                draw_text(bb, cx, y, name, TextSize::Small, 0x00111827);
                draw_text(bb, cx + 110, y, &alloc::format!("{}%", cpu_adj), TextSize::Small, 0x00222222);
                draw_text(bb, cx + 160, y, &alloc::format!("{}MB", mem), TextSize::Small, 0x00555555);
            }
            let (used, cap) = (crate::memory::heap_used()/1024, crate::memory::heap_capacity()/1024);
            draw_text(bb, cx, cy + ch - 18, &alloc::format!("Heap {}K/{}K", used, cap), TextSize::Small, 0x006B7280);
        }
        AppKind::Registry => {
            draw_text_bold(bb, cx, cy, "REGISTRY", TextSize::Body, 0x007C3AED);
            let keys = ["HKEY_LOCAL_MACHINE", "SYSTEM", "SOFTWARE", "HKEY_CURRENT_USER", "HKEY_CLASSES_ROOT"];
            let mut ly = cy + 26;
            for (ki, k) in keys.iter().enumerate() {
                let exp = ui.reg_expand[ki % ui.reg_expand.len()];
                draw_text(bb, cx + 4, ly, &alloc::format!("{} {}", if exp { "-" } else { "+" }, k), TextSize::Small, 0x00111827);
                ly += 18;
                if exp {
                    draw_text(bb, cx + 16, ly, "  (value) = 1", TextSize::Small, 0x006B7280);
                    ly += 16;
                }
            }
            draw_text(bb, cx, cy + ch - 14, "click +/- to expand", TextSize::Small, 0x0094A3B8);
        }

        AppKind::Games => {
            draw_text_bold(bb, cx, cy, "GOOSE CLICKER", TextSize::Body, 0x00DB2777);
            render::draw_rounded_rect(bb, cx + 60, cy + 30, 140, 120, 16, 0x00FCE7F3);
            draw_text_centered(bb, cx + 130, cy + 80, &alloc::format!("{}", ui.game_score), TextSize::Display, 0x00DB2777);
            render::draw_liquid_glass(bb, cx + 70, cy + 170, 120, 30, 10, 235, 0x00DB2777);
            draw_text_centered(bb, cx + 130, cy + 179, "CLICK +1", TextSize::Small, 0x00FFFFFF);
            draw_text(bb, cx + 4, cy + ch - 14, &alloc::format!("Best {}", ui.game_best), TextSize::Small, 0x006B7280);
        }
        AppKind::SysInfo => {
            draw_text_bold(bb, cx, cy, "SYSTEM INFO", TextSize::Body, 0x000EA5A4);
            let dt = crate::rtc::read();
            let rows = [
                ("OS", "Goose OS 8.0"),
                ("Resolution", ""),
                ("RAM used KiB", ""),
                ("FPS", "240"),
                ("Time", ""),
                ("DPI", ""),
            ];
            let (rw, rh) = (crate::goose::render::width(), crate::goose::render::height());
            let mut ly = cy + 24;
            for (label, _) in rows.iter() {
                draw_text(bb, cx, ly, label, TextSize::Small, 0x00374151); ly += 20;
            }
            // values
            draw_text(bb, cx + 150, cy + 24, "Goose OS 8.0", TextSize::Small, 0x00111827);
            draw_text(bb, cx + 150, cy + 44, &alloc::format!("{}x{}", rw, rh), TextSize::Small, 0x00111827);
            draw_text(bb, cx + 150, cy + 64, &alloc::format!("{}", crate::memory::heap_used()/1024), TextSize::Small, 0x00111827);
            draw_text(bb, cx + 150, cy + 84, "240", TextSize::Small, 0x00111827);
            draw_text(bb, cx + 150, cy + 104, &alloc::format!("{:02}:{:02}:{:02}", dt.hour24, dt.minute, dt.second), TextSize::Small, 0x00111827);
            draw_text(bb, cx + 150, cy + 124, &alloc::format!("{:.2}", crate::goose::render::dpi()), TextSize::Small, 0x00111827);
        }
        AppKind::Calendar => {
            draw_text_bold(bb, cx, cy, "CALENDAR", TextSize::Body, 0x002563EB);
            let dt = crate::rtc::read();
            let month = dt.month as i32 + ui.cal_month;
            let mname = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"][(month.rem_euclid(12)) as usize % 12];
            draw_text_bold(bb, cx + 4, cy + 22, &alloc::format!("{} {}", mname, dt.year), TextSize::Small, 0x00111827);
            let cellw = 38; let cellh = 22;
            let days = ["S","M","T","W","T","F","S"];
            for d in 0..7 { draw_text(bb, cx + 4 + d * cellw, cy + 42, days[d as usize], TextSize::Small, 0x006B7280); }
            // first weekday of month + dim days of adjacent months
            let first = (crate::rtc::weekday(&crate::rtc::DateTime{ second:0,minute:0,hour24:0,day:1,month:(month.rem_euclid(12)+1) as u8, year: dt.year }) ) as i32;
            let mdays = [31,28,31,30,31,30,31,31,30,31,30,31][(month.rem_euclid(12)) as usize % 12];
            let leap = dt.year % 4 == 0 && (dt.year % 100 != 0 || dt.year % 400 == 0);
            let mdays = if month.rem_euclid(12) == 1 { mdays + if leap {1} else {0} } else { mdays };
            let today = dt.day as i32;
            for day in 1..=mdays {
                let pos = first + day - 1;
                let col = pos % 7; let row = pos / 7;
                let x = cx + 4 + col * cellw; let y = cy + 60 + row * cellh;
                let is_today = day == today && ui.cal_month == 0;
                if is_today { render::draw_rounded_rect(bb, x - 2, y - 1, cellw - 4, cellh - 2, 4, 0x002563EB); }
                draw_text(bb, x, y + 3, &alloc::format!("{}", day), TextSize::Small, if is_today { 0x00FFFFFF } else { 0x00111827 });
            }
            // prev/next month
            render::draw_liquid_glass(bb, cx + 4, cy + ch - 22, 28, 18, 4, 220, 0x00E2E8F0); draw_text_centered(bb, cx+18, cy+ch-18, "<", TextSize::Small, 0x00111827);
            render::draw_liquid_glass(bb, cx + 36, cy + ch - 22, 28, 18, 4, 220, 0x00E2E8F0); draw_text_centered(bb, cx+50, cy+ch-18, ">", TextSize::Small, 0x00111827);
        }
        AppKind::ImageViewer => {
            draw_text_bold(bb, cx, cy, "IMAGE VIEWER", TextSize::Body, 0x00DB2777);
            // built-in test pattern + checkerboard (no external image decode in no_std kernel)
            let ix = cx + 8; let iy = cy + 28; let size = (cw - 16).min(ch - 40).max(16);
            for yy in 0..size { for xx in 0..size {
                let checker = ((xx / 12) + (yy / 12)) % 2 == 0;
                let grad = ((xx * 255 / size) << 16) | ((yy * 255 / size) << 8) | 0x80;
                let c = if checker { grad } else { 0x00FFFFFF };
                draw_rect(bb, ix + xx, iy + yy, 1, 1, c as u32);
            } }
            draw_text(bb, cx + 8, iy + size + 6, "test pattern (no PNG/JPG decoder in kernel)", TextSize::Small, 0x006B7280);
        }
        AppKind::RecycleBin => {
            draw_text_bold(bb, cx, cy, "RECYCLE BIN", TextSize::Body, 0x006B7280);
            let items = ["deleted.txt", "old.log", "temp.tmp", "backup.bak"];
            for (i, it) in items.iter().enumerate() {
                let y = cy + 24 + i as i32 * 20;
                if ui.recycle[i] {
                    render::draw_rounded_rect(bb, cx + 4, y + 4, 8, 8, 2, 0x0016A34A);
                    draw_text(bb, cx + 20, y + 2, &alloc::format!("{} (restored)", it), TextSize::Small, 0x006B7280);
                } else {
                    render::draw_rounded_rect(bb, cx + 4, y + 4, 8, 8, 2, 0x006B7280);
                    draw_text(bb, cx + 20, y + 2, it, TextSize::Small, 0x00222222);
                }
            }
            render::draw_liquid_glass(bb, cx + 4, cy + ch - 24, 110, 20, 5, 230, 0x0016A34A); draw_text_centered(bb, cx+59, cy+ch-20, "RESTORE ALL", TextSize::Small, 0x00FFFFFF);
            render::draw_liquid_glass(bb, cx + 120, cy + ch - 24, 90, 20, 5, 230, 0x00EF4444); draw_text_centered(bb, cx+165, cy+ch-20, "EMPTY", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::Stopwatch => {
            draw_text_bold(bb, cx, cy, "STOPWATCH", TextSize::Body, 0x0016A34A);
            let now = crate::pit::ticks();
            let elapsed = ui.sw_acc + if ui.sw_running { now.wrapping_sub(ui.sw_start) } else { 0 };
            let cs = elapsed % 100; let sec = (elapsed / 100) % 60; let min = elapsed / 6000;
            draw_text_centered(bb, cx + cw/2, cy + 40, &alloc::format!("{:02}:{:02}.{:02}", min, sec, cs), TextSize::Title, 0x00111827);
            render::draw_liquid_glass(bb, cx + 10, cy + ch - 36, 90, 26, 6, 235, if ui.sw_running {0x00EF4444} else {0x0016A34A});
            draw_text_centered(bb, cx + 55, cy + ch - 30, if ui.sw_running {"STOP"} else {"START"}, TextSize::Small, 0x00FFFFFF);
            render::draw_liquid_glass(bb, cx + 110, cy + ch - 36, 90, 26, 6, 235, 0x006B7280); draw_text_centered(bb, cx+155, cy+ch-30, "RESET", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::Piano => {
            draw_text_bold(bb, cx, cy, "PIANO", TextSize::Body, 0x001D4ED8);
            // 8 clickable keys; frequencies ~C4..C5
            let freqs = [262u32, 294, 330, 349, 392, 440, 494, 523];
            let kw = (cw - 8) / 8; let kh = ch - 30;
            for k in 0..8 {
                let kx = cx + 4 + k * kw;
                render::draw_rounded_rect(bb, kx, cy + 24, kw - 2, kh, 3, 0x00FFFFFF);
                render::draw_rounded_rect(bb, kx, cy + 24, kw - 2, 1, 0, 0x00111827);
                let _ = freqs[k as usize];
            }
        }
        AppKind::Dice => {
            draw_text_bold(bb, cx, cy, "DICE", TextSize::Body, 0x00EF4444);
            let d = ui.dice_face; let cxw = cx + cw/2; let cyh = cy + 80; let sz = 90;
            render::draw_rounded_rect(bb, cxw - sz/2, cyh - sz/2, sz, sz, 10, 0x00FFFFFF); render::draw_rounded_rect(bb, cxw - sz/2, cyh - sz/2, sz, 1, 0, 0x00111827);
            // pips
            let pip = |dx: i32, dy: i32, bb: &mut [u32]| render::draw_rounded_rect(bb, cxw + dx - 5, cyh + dy - 5, 10, 10, 5, 0x00111827);
            if d == 1 { pip(0,0,bb); }
            if d >= 2 { pip(-25,-25,bb); pip(25,25,bb); }
            if d >= 3 { pip(25,-25,bb); pip(-25,25,bb); }
            if d >= 4 { pip(-25,0,bb); pip(25,0,bb); }
            if d == 6 { pip(-25,25,bb); pip(25,25,bb); pip(-25,-25,bb); pip(25,-25,bb); pip(-25,0,bb); pip(25,0,bb); }
            if d == 5 { pip(0,0,bb); pip(-25,-25,bb); pip(25,-25,bb); pip(-25,25,bb); pip(25,25,bb); }
            render::draw_liquid_glass(bb, cxw - 50, cy + ch - 36, 100, 26, 6, 235, 0x00EF4444); draw_text_centered(bb, cxw, cy + ch - 30, "ROLL", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::CoinFlip => {
            draw_text_bold(bb, cx, cy, "COIN FLIP", TextSize::Body, 0x00F59E0B);
            let cxw = cx + cw/2; let cyh = cy + 80;
            render::draw_rounded_rect(bb, cxw - 45, cyh - 45, 90, 90, 45, 0x00FCD34D); render::draw_rounded_rect(bb, cxw - 35, cyh - 35, 70, 70, 35, 0x00FBBF24);
            draw_text_centered(bb, cxw, cyh - 6, if ui.coin_heads {"H"} else {"T"}, TextSize::Display, 0x0092400E);
            render::draw_liquid_glass(bb, cxw - 50, cy + ch - 36, 100, 26, 6, 235, 0x00F59E0B); draw_text_centered(bb, cxw, cy + ch - 30, "FLIP", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::ColorPicker => {
            draw_text_bold(bb, cx, cy, "COLOR PICKER", TextSize::Small, 0x008B5CF6);
            let cols = [0x00EF4444,0x00F59E0B,0x00EAB308,0x0016A34A,0x00059669,0x000284C7,0x002563EB,0x008B5CF6,0x00DB2777,0x00111111,0x00FFFFFF,0x006B7280];
            for (i, c) in cols.iter().enumerate() { let kx = cx + (i%6) as i32 * 44; let ky = cy + 24 + (i/6) as i32 * 44; render::draw_rounded_rect(bb, kx, ky, 36, 36, 6, *c); if *c == ui.picked_color { render::draw_rounded_rect(bb, kx, ky, 36, 2, 0, 0x002563EB); } }
            render::draw_rounded_rect(bb, cx, cy + ch - 32, 60, 24, 6, ui.picked_color); draw_text(bb, cx + 70, cy + ch - 28, &alloc::format!("#{:06X}", ui.picked_color), TextSize::Small, 0x00111827);
        }
        AppKind::Keyboard => {
            draw_text_bold(bb, cx, cy, "KEYBOARD", TextSize::Small, 0x00334155);
            draw_text(bb, cx + 8, cy + 24, &alloc::format!("last key: {} (0x{:02X})", if ui.term_last>=32 && ui.term_last<127 { ui.term_last as char } else { '.' }, ui.term_last), TextSize::Small, 0x00111827);
            let keys = "QWERTYUIOPASDFGHJKLZXCVBNM";
            for (i, ch) in keys.bytes().enumerate() { let kx = cx + 8 + (i%10) as i32 * 32; let ky = cy + 48 + (i/10) as i32 * 28; render::draw_rounded_rect(bb, kx, ky, 28, 24, 4, 0x00E2E8F0); let mut b=[0u8;1]; b[0]=ch; draw_text_centered(bb, kx+14, ky+6, core::str::from_utf8(&b).unwrap_or("?"), TextSize::Small, 0x00111827); }
        }

        AppKind::Notepad => {
            draw_text_bold(bb, cx, cy, "NOTEPAD", TextSize::Small, 0x00EAB308);
            draw_rect(bb, cx, cy+20, cw-8, ch-32, 0x00F8FAFC); draw_text(bb, cx+6, cy+28, "(type here; also see Editor)", TextSize::Small, 0x0094A3B8);
        }
        AppKind::Map => {
            draw_text_bold(bb, cx, cy, "MAPS", TextSize::Small, 0x0016A34A);
            render::draw_rounded_rect(bb, cx+4, cy+22, cw-8, ch-32, 8, 0x00D1FAE5);
            for k in 1..6 { render::draw_rounded_rect(bb, cx+4+k*((cw-8)/6), cy+22, 1, ch-32, 0, 0x00A7F3D0); render::draw_rounded_rect(bb, cx+4, cy+22+k*((ch-32)/6), cw-8, 1, 0, 0x00A7F3D0); }
            render::draw_rounded_rect(bb, cx+cw/2-4, cy+ch/2-4, 8, 8, 4, 0x00EF4444); draw_text(bb, cx+8, cy+ch-14, "offline map scaffold", TextSize::Small, 0x006B7280);
        }
        AppKind::Games2 => { draw_text_bold(bb, cx, cy, "GAMES+", TextSize::Small, 0x00DB2777); draw_text(bb, cx, cy+24, "see Games / Piano / Dice", TextSize::Small, 0x00555555); }
        AppKind::Media => {
            draw_text_bold(bb, cx, cy, "MEDIA PLAYER", TextSize::Small, 0x008B5CF6);
            render::draw_liquid_glass(bb, cx+8, cy+24, cw-16, ch-50, 8, 230, 0x000F172A); draw_text_centered(bb, cx+cw/2, cy+ch/2-6, "Goose Audio", TextSize::Body, 0x00FFFFFF);
            render::draw_liquid_glass(bb, cx+cw/2-60, cy+ch-22, 120, 18, 5, 230, 0x008B5CF6); draw_text_centered(bb, cx+cw/2, cy+ch-19, "PLAY", TextSize::Small, 0x00FFFFFF);
        }
        AppKind::Console2 => { draw_text_bold(bb, cx, cy, "CONSOLE", TextSize::Small, 0x00A7F3D0); draw_rect(bb, cx, cy+20, cw-8, ch-32, 0x00111111); draw_text(bb, cx+6, cy+28, "$ _", TextSize::Small, 0x00A7F3D0); }
        AppKind::Theme => {
            draw_text_bold(bb, cx, cy, "THEME", TextSize::Small, 0x00DB2777);
            let cols=[0x002563EBu32,0x008B5CF6,0x00DB2777,0x0016A34A,0x00EF4444,0x00F59E0B,0x00111827,0x00FFFFFF];
            for (i,c) in cols.iter().enumerate(){ render::draw_rounded_rect(bb, cx+4+(i%4) as i32*((cw-8)/4), cy+24+(i/4) as i32*44, (cw-8)/4-4, 36, 6, *c); }
        }
        AppKind::Disks => {
            draw_text_bold(bb, cx, cy, "DISKS", TextSize::Small, 0x006B7280);
            render::draw_rounded_rect(bb, cx+4, cy+24, cw-8, 44, 8, 0x00E2E8F0); draw_text(bb, cx+12, cy+38, "RAMFS root", TextSize::Small, 0x00111827);
            let used=crate::memory::heap_used()/1024; let cap=crate::memory::heap_capacity()/1024; render::draw_rounded_rect(bb, cx+4, cy+74, cw-8, 12, 4, 0x00D1D5DB); render::draw_rounded_rect(bb, cx+4, cy+74, ((cw-8) as u64*used as u64/(cap.max(1) as u64)).max(4) as i32, 12, 4, 0x002563EB);
            draw_text(bb, cx+4, cy+96, &alloc::format!("{}K/{}K", used, cap), TextSize::Small, 0x006B7280);
        }
        AppKind::Notes2 => { draw_text_bold(bb, cx, cy, "NOTES+", TextSize::Small, 0x00EAB308); draw_text(bb, cx, cy+24, "see Notes / Notepad / Editor", TextSize::Small, 0x00555555); }
    }
    let _ = ch;
}

fn draw_dpi_button(bb:&mut [u32], x:i32,y:i32,label:&str,active:bool){
    render::draw_liquid_glass(bb,x,y,52,26,7,if active{235}else{190},if active{0x002563EB}else{0x00CCCCCC});
    draw_text_centered(bb, x+26, y+7, label, TextSize::Small, 0x00FFFFFF);
}

/// Play a click sound for any UI button.
pub fn button_sound() { crate::goose::audio::tone(720, 28); }

fn launch_app(ui: &mut Ui, name: &str) {
    if name == "SHUTDOWN" {
        crate::kprintln!("[shutdown] powering off...");
        crate::goose::audio::tone(440, 100);
        crate::shutdown::shutdown();
    }
    open_app_window(ui, AppKind::from_name(name));
    crate::kprintln!("[app] open {}", name);
    crate::goose::audio::tone(880, 30);
}
