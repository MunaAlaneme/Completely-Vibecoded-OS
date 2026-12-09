//! Deterministic layouts shared by drawing and hit-testing (no mismatch bugs).

use crate::surface::Rect;

pub const CALC_KEYS: [&str; 20] = [
    "C", "+/-", "%", "/", "7", "8", "9", "*", "4", "5", "6", "-", "1", "2", "3", "+", "0", ".", "=", "DEL",
];

pub fn calc_cells(r: Rect) -> [Rect; 20] {
    let top = r.y + 94;
    let gap = 8;
    let cw = (r.w - 16 - gap * 3) / 4;
    let ch = ((r.bottom() - 10 - top) - gap * 4) / 5;
    let mut out = [Rect::new(0, 0, 0, 0); 20];
    for i in 0..20 {
        let c = (i % 4) as i32;
        let row = (i / 4) as i32;
        out[i] = Rect::new(r.x + 8 + c * (cw + gap), top + row * (ch + gap), cw, ch);
    }
    out
}

pub const ACCENTS: [u32; 8] = [
    0x002563EB, 0x008B5CF6, 0x00DB2777, 0x00DC2626, 0x00F59E0B, 0x0016A34A, 0x0006B6D4, 0x0064748B,
];

pub fn accent_swatches(r: Rect) -> [Rect; 8] {
    let gap = 8;
    let size = 36;
    let total = 8 * size + 7 * gap;
    let x0 = r.x + (r.w - total) / 2;
    let mut out = [Rect::new(0, 0, 0, 0); 8];
    for (i, o) in out.iter_mut().enumerate() {
        *o = Rect::new(x0 + i as i32 * (size + gap), r.y + 56, size, size);
    }
    out
}

pub fn settings_toggles(r: Rect) -> [Rect; 3] {
    // dark, fps, sound
    let x = r.right() - 64;
    [
        Rect::new(x, r.y + 118, 44, 22),
        Rect::new(x, r.y + 158, 44, 22),
        Rect::new(x, r.y + 198, 44, 22),
    ]
}

pub fn files_toolbar(r: Rect) -> Rect {
    Rect::new(r.x + 8, r.y + 8, r.w - 16, 34)
}
pub fn files_list(r: Rect) -> Rect {
    Rect::new(r.x + 8, r.y + 52, r.w - 16, r.h - 60)
}
pub const FILES_ROW: i32 = 24;

pub fn paint_toolbar(r: Rect) -> Rect {
    Rect::new(r.x + 8, r.y + 8, r.w - 16, 34)
}
pub fn paint_canvas(r: Rect) -> Rect {
    Rect::new(r.x + 8, r.y + 50, r.w - 16, r.h - 58)
}
pub fn paint_swatches(r: Rect) -> [Rect; 8] {
    let mut out = [Rect::new(0, 0, 0, 0); 8];
    let size = 22;
    for (i, o) in out.iter_mut().enumerate() {
        *o = Rect::new(r.x + 8 + i as i32 * (size + 6), r.y + 14, size, size);
    }
    out
}
pub const PAINT_COLORS: [u32; 8] = [
    0x002563EB, 0x00E11D48, 0x00F59E0B, 0x0016A34A, 0x0006B6D4, 0x008B5CF6, 0x00000000, 0x00FFFFFF,
];

pub fn todo_row(r: Rect, i: i32) -> Rect {
    Rect::new(r.x + 8, r.y + 52 + i * 32, r.w - 16, 28)
}
pub fn todo_input(r: Rect) -> Rect {
    Rect::new(r.x + 8, r.y + 8, r.w - 16, 34)
}

pub fn calendar_nav(r: Rect) -> (Rect, Rect) {
    (
        Rect::new(r.x + 8, r.y + 8, 32, 28),
        Rect::new(r.right() - 40, r.y + 8, 32, 28),
    )
}
pub fn calendar_cells(r: Rect) -> [Rect; 42] {
    let top = r.y + 68;
    let cw = (r.w - 16) / 7;
    let ch = ((r.h - (top - r.y) - 8) / 6).max(20);
    let mut out = [Rect::new(0, 0, 0, 0); 42];
    for i in 0..42 {
        let c = (i % 7) as i32;
        let row = (i / 7) as i32;
        out[i] = Rect::new(r.x + 8 + c * cw, top + row * ch, cw, ch);
    }
    out
}

pub fn stopwatch_buttons(r: Rect) -> [Rect; 3] {
    let y = r.bottom() - 52;
    let w = (r.w - 16 - 16) / 3;
    [
        Rect::new(r.x + 8, y, w, 40),
        Rect::new(r.x + 8 + w + 8, y, w, 40),
        Rect::new(r.x + 8 + 2 * (w + 8), y, w, 40),
    ]
}

pub fn media_controls(r: Rect) -> [Rect; 3] {
    let y = r.bottom() - 48;
    let w = 90;
    let total = w * 3 + 16;
    let x = r.x + (r.w - total) / 2;
    [
        Rect::new(x, y, w, 36),
        Rect::new(x + w + 8, y, w, 36),
        Rect::new(x + 2 * (w + 8), y, w, 36),
    ]
}

pub fn color_palette(r: Rect) -> [Rect; 24] {
    let cols = 8;
    let gap = 8;
    let cw = (r.w - 16 - gap * (cols - 1)) / cols;
    let ch = 34;
    let top = r.bottom() - 10 - 3 * ch - 2 * gap;
    let mut out = [Rect::new(0, 0, 0, 0); 24];
    for i in 0..24usize {
        let c = (i % cols as usize) as i32;
        let row = (i / cols as usize) as i32;
        out[i] = Rect::new(r.x + 8 + c * (cw + gap), top + row * (ch + gap), cw, ch);
    }
    out
}

pub const COLOR_SWATCHES: [u32; 24] = [
    0x002563EB, 0x003B82F6, 0x0006B6D4, 0x0014B8A6, 0x0016A34A, 0x0084CC16, 0x00EAB308, 0x00F59E0B,
    0x00F97316, 0x00EF4444, 0x00DC2626, 0x00E11D48, 0x00DB2777, 0x00D946EF, 0x00A855F7, 0x008B5CF6,
    0x006366F1, 0x00475569, 0x006B7280, 0x009CA3AF, 0x00D1D5DB, 0x00F3F4F6, 0x00FFFFFF, 0x00111827,
];

pub fn ttt_cells(r: Rect) -> [Rect; 9] {
    let side = (r.w.min(r.h) - 40).max(120);
    let x0 = r.x + (r.w - side) / 2;
    let y0 = r.y + (r.h - side) / 2 + 10;
    let cell = side / 3;
    let mut out = [Rect::new(0, 0, 0, 0); 9];
    for i in 0..9 {
        let c = (i % 3) as i32;
        let row = (i / 3) as i32;
        out[i] = Rect::new(x0 + c * cell, y0 + row * cell, cell, cell);
    }
    out
}

pub struct PianoKey {
    pub r: Rect,
    pub black: bool,
    pub note: &'static str,
}

pub fn piano_keys(r: Rect) -> Vec<PianoKey> {
    // two octaves, C4..B5 whites
    const NAMES: [&str; 14] = [
        "C4", "D4", "E4", "F4", "G4", "A4", "B4", "C5", "D5", "E5", "F5", "G5", "A5", "B5",
    ];
    let top = r.y + 16;
    let h = r.h - 32;
    let w = (r.w - 16) / 14;
    let mut keys = Vec::new();
    for (i, n) in NAMES.iter().enumerate() {
        keys.push(PianoKey {
            r: Rect::new(r.x + 8 + i as i32 * w, top, w - 2, h),
            black: false,
            note: n,
        });
    }
    // black keys after C,D,F,G,A in each octave
    for oct in 0..2 {
        for (off, name) in [(1, "C#"), (2, "D#"), (4, "F#"), (5, "G#"), (6, "A#")] {
            let i = oct * 7 + off;
            let x = r.x + 8 + i as i32 * w - w / 3;
            let bw = (w * 2) / 3;
            keys.push(PianoKey {
                r: Rect::new(x, top, bw, (h * 3) / 5),
                black: true,
                note: match name {
                    "C#" => if oct == 0 { "C#4" } else { "C#5" },
                    "D#" => if oct == 0 { "D#4" } else { "D#5" },
                    "F#" => if oct == 0 { "F#4" } else { "F#5" },
                    "G#" => if oct == 0 { "G#4" } else { "G#5" },
                    _ => if oct == 0 { "A#4" } else { "A#5" },
                },
            });
        }
    }
    keys
}

pub fn snake_board(r: Rect) -> Rect {
    let top = r.y + 44;
    let side = (r.w - 16).min(((r.h - top + r.y - 12) * 22) / 15);
    let bw = side;
    let bh = (side * 15) / 22;
    Rect::new(r.x + (r.w - bw) / 2, top + ((r.bottom() - top - bh) / 2).max(0), bw, bh)
}

pub fn mines_cells(r: Rect) -> [Rect; 81] {
    let side = (r.w.min(r.h) - 48).max(180);
    let x0 = r.x + (r.w - side) / 2;
    let y0 = r.y + 40 + ((r.h - 40 - side) / 2).max(0);
    let cell = side / 9;
    let mut out = [Rect::new(0, 0, 0, 0); 81];
    for i in 0..81 {
        let c = (i % 9) as i32;
        let row = (i / 9) as i32;
        out[i] = Rect::new(x0 + c * cell, y0 + row * cell, cell - 1, cell - 1);
    }
    out
}

pub fn mail_rows(r: Rect) -> [Rect; 5] {
    let mut out = [Rect::new(0, 0, 0, 0); 5];
    for (i, o) in out.iter_mut().enumerate() {
        *o = Rect::new(r.x + 8, r.y + 44 + i as i32 * 56, r.w - 16, 50);
    }
    out
}

pub fn camera_shutter(r: Rect) -> Rect {
    Rect::new(r.right() - 72, r.bottom() - 56, 48, 48)
}

pub fn camera_frame(r: Rect) -> Rect {
    Rect::new(r.x + 10, r.y + 10, r.w - 20, r.h - 78)
}

pub fn music_bars(r: Rect) -> Rect {
    Rect::new(r.x + 12, r.y + 44, r.w - 24, r.h - 100)
}

pub fn music_play(r: Rect) -> Rect {
    Rect::new(r.x + 16, r.bottom() - 52, 120, 36)
}

pub fn mines_flag_button(r: Rect) -> Rect {
    Rect::new(r.right() - 90, r.y + 8, 74, 26)
}

pub fn g2048_cells(r: Rect) -> [Rect; 16] {
    let top = r.y + 54;
    let side = (r.w - 24).min(r.h - (top - r.y) - 60).max(160);
    let x0 = r.x + (r.w - side) / 2;
    let cell = side / 4;
    let mut out = [Rect::new(0, 0, 0, 0); 16];
    for i in 0..16 {
        let c = (i % 4) as i32;
        let row = (i / 4) as i32;
        out[i] = Rect::new(x0 + c * cell + 3, top + row * cell + 3, cell - 6, cell - 6);
    }
    out
}

pub fn pong_field(r: Rect) -> Rect {
    Rect::new(r.x + 12, r.y + 48, r.w - 24, r.h - 64)
}

pub fn memory_cards(r: Rect) -> [Rect; 16] {
    let side = (r.w - 40).min(r.h - 80).max(200);
    let x0 = r.x + (r.w - side) / 2;
    let y0 = r.y + 48;
    let cell = side / 4;
    let mut out = [Rect::new(0, 0, 0, 0); 16];
    for i in 0..16 {
        let c = (i % 4) as i32;
        let row = (i / 4) as i32;
        out[i] = Rect::new(x0 + c * cell + 4, y0 + row * cell + 4, cell - 8, cell - 8);
    }
    out
}

pub fn gallery_thumbs(r: Rect) -> [Rect; 6] {
    let top = r.y + 48;
    let area_h = ((r.h - 60) * 45) / 100;
    let cw = (r.w - 24 - 16) / 3;
    let ch = (area_h - 8) / 2;
    let mut out = [Rect::new(0, 0, 0, 0); 6];
    for i in 0..6 {
        let c = (i % 3) as i32;
        let row = (i / 3) as i32;
        out[i] = Rect::new(r.x + 12 + c * (cw + 8), top + row * (ch + 8), cw, ch);
    }
    out
}

pub fn gallery_main(r: Rect) -> Rect {
    let top = r.y + 48 + ((r.h - 60) * 45) / 100 + 18;
    Rect::new(r.x + 12, top, r.w - 24, (r.bottom() - top - 12).max(60))
}

pub fn world_rows(r: Rect) -> [Rect; 8] {
    let mut out = [Rect::new(0, 0, 0, 0); 8];
    for (i, o) in out.iter_mut().enumerate() {
        *o = Rect::new(r.x + 8, r.y + 46 + i as i32 * 46, r.w - 16, 42);
    }
    out
}

pub fn stocks_rows(r: Rect) -> [Rect; 6] {
    let mut out = [Rect::new(0, 0, 0, 0); 6];
    for (i, o) in out.iter_mut().enumerate() {
        *o = Rect::new(r.x + 8, r.y + 46 + i as i32 * 54, r.w - 16, 48);
    }
    out
}

pub fn tetris_board(r: Rect) -> Rect {
    let top = r.y + 48;
    let cell = ((r.h - (top - r.y) - 44) / 20).min((r.w - 40) / 10).max(8);
    let bw = cell * 10;
    let bh = cell * 20;
    Rect::new(r.x + (r.w - bw) / 2, top, bw, bh)
}

pub fn breakout_field(r: Rect) -> Rect {
    Rect::new(r.x + 8, r.y + 44, r.w - 16, r.h - 52)
}

pub fn typing_field(r: Rect) -> Rect {
    Rect::new(r.x + 16, r.y + 56, r.w - 32, 96)
}

pub fn puzzle_cells(r: Rect) -> [Rect; 16] {
    let side = (r.w - 40).min(r.h - 90).max(180);
    let x0 = r.x + (r.w - side) / 2;
    let y0 = r.y + 48 + ((r.h - 48 - side) / 2).max(0);
    let cell = side / 4;
    let mut out = [Rect::new(0, 0, 0, 0); 16];
    for i in 0..16 {
        let c = (i % 4) as i32;
        let row = (i / 4) as i32;
        out[i] = Rect::new(x0 + c * cell + 3, y0 + row * cell + 3, cell - 6, cell - 6);
    }
    out
}

pub fn simon_pads(r: Rect) -> [Rect; 4] {
    let side = (r.w - 48).min(r.h - 120).max(180);
    let x0 = r.x + (r.w - side) / 2;
    let y0 = r.y + 52;
    let cell = side / 2;
    let mut out = [Rect::new(0, 0, 0, 0); 4];
    for (i, o) in out.iter_mut().enumerate() {
        let c = (i % 2) as i32;
        let row = (i / 2) as i32;
        *o = Rect::new(x0 + c * cell + 5, y0 + row * cell + 5, cell - 10, cell - 10);
    }
    out
}

pub fn metronome_buttons(r: Rect) -> [Rect; 3] {
    let y = r.bottom() - 64;
    let w = 84;
    let total = w * 3 + 16;
    let x = r.x + (r.w - total) / 2;
    [
        Rect::new(x, y, w, 44),
        Rect::new(x + w + 8, y, w, 44),
        Rect::new(x + 2 * (w + 8), y, w, 44),
    ]
}

pub fn whack_holes(r: Rect) -> [Rect; 9] {
    let top = r.y + 52;
    let side = (r.w - 40).min(r.h - (top - r.y) - 50).max(150);
    let x0 = r.x + (r.w - side) / 2;
    let cell = side / 3;
    let mut out = [Rect::new(0, 0, 0, 0); 9];
    for (i, o) in out.iter_mut().enumerate() {
        let c = (i % 3) as i32;
        let row = (i / 3) as i32;
        *o = Rect::new(x0 + c * cell + 6, top + row * cell + 6, cell - 12, cell - 12);
    }
    out
}

pub fn keyboard_rows(r: Rect) -> Vec<(Rect, &'static str)> {
    let rows: [&[&'static str]; 3] = [
        &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
        &["A", "S", "D", "F", "G", "H", "J", "K", "L"],
        &["Z", "X", "C", "V", "B", "N", "M"],
    ];
    let mut out = Vec::new();
    let kw = 58;
    let kh = 54;
    let gap = 8;
    for (row, keys) in rows.iter().enumerate() {
        let total = keys.len() as i32 * kw + (keys.len() as i32 - 1) * gap;
        let x0 = r.x + (r.w - total) / 2;
        let y = r.y + 30 + row as i32 * (kh + gap);
        for (i, k) in keys.iter().enumerate() {
            out.push((Rect::new(x0 + i as i32 * (kw + gap), y, kw, kh), *k));
        }
    }
    out
}

// ---- Display picker (Settings) --------------------------------------------
pub const DISPLAY_RESOLUTION_LABELS: [&str; 4] = ["1280x720", "1920x1080", "2560x1440", "3840x2160"];

pub fn display_res_btn(r: Rect) -> Rect { Rect::new(r.x + 16, r.y + 240 + 22, (r.w - 32) / 2 - 8, 24) }
pub fn display_dpi_btn(r: Rect) -> Rect { Rect::new(r.x + 24 + (r.w - 32) / 2, r.y + 240 + 22, (r.w - 32) / 2 - 8, 24) }

pub fn display_res_options(r: Rect) -> Vec<Rect> {
    let b = display_res_btn(r);
    (0..4).map(|i| Rect::new(b.x, b.y + b.h + 4 + i * 22, b.w, 20)).collect()
}
pub fn display_dpi_options(r: Rect) -> Vec<Rect> {
    let b = display_dpi_btn(r);
    (0..3).map(|i| Rect::new(b.x, b.y + b.h + 4 + i * 22, b.w, 20)).collect()
}

pub fn timer_buttons(r: Rect) -> [Rect; 4] {
    let y = r.bottom() - 64;
    let w = (r.w - 16 - 8 * 3) / 4;
    [
        Rect::new(r.x + 8, y, w, 30),
        Rect::new(r.x + 8 + (w + 8), y, w, 30),
        Rect::new(r.x + 8 + (w + 8) * 2, y, w, 30),
        Rect::new(r.x + 8 + (w + 8) * 3, y, w, 30),
    ]
}
