//! App rendering: interactive/utility apps.

use crate::app_common as C;
use crate::app_layout as L;
use crate::font::{self, Size};
use crate::state::{utc_now, App, State};
use crate::surface::{lerp_rgb, rgb, Rect, Surface};
use crate::widgets;

pub fn draw_fun(surf: &mut Surface, r: Rect, app: App, st: &State, mouse: (i32, i32)) {
    match app {
        App::Calculator => draw_calc(surf, r, st, mouse),
        App::Paint => draw_paint(surf, r, st, mouse),
        App::Monitor => draw_monitor(surf, r, st),
        App::Clock => draw_clock(surf, r, st),
        App::Weather => draw_weather(surf, r, st),
        App::Todo => draw_todo(surf, r, st, mouse),
        App::Calendar => draw_calendar(surf, r, st, mouse),
        App::ImageViewer => draw_image(surf, r, st),
        App::Stopwatch => draw_stopwatch(surf, r, st, mouse),
        App::Piano => draw_piano(surf, r, st),
        App::Dice => draw_dice(surf, r, st),
        App::CoinFlip => draw_coin(surf, r, st),
        App::ColorPicker => draw_picker(surf, r, st, mouse),
        App::Keyboard => draw_keyboard(surf, r, st, mouse),
        App::Map => draw_map(surf, r, st),
        App::Media => draw_media(surf, r, st, mouse),
        App::Games | App::Games2 => draw_games(surf, r, st, mouse),
        App::Snake => draw_snake(surf, r, st),
        App::Mines => draw_mines(surf, r, st, mouse),
        App::Mail => draw_mail(surf, r, st, mouse),
        App::Camera => draw_camera(surf, r, st, mouse),
        App::Music => draw_music(surf, r, st, mouse),
        App::G2048 => draw_2048(surf, r, st),
        App::Pong => draw_pong(surf, r, st),
        App::Memory => draw_memory(surf, r, st, mouse),
        App::Gallery => draw_gallery(surf, r, st, mouse),
        App::WorldClock => draw_world_clock(surf, r, st, mouse),
        App::Stocks => draw_stocks(surf, r, st, mouse),
        App::Tetris => draw_tetris(surf, r, st),
        App::Breakout => draw_breakout(surf, r, st),
        App::Whack => draw_whack(surf, r, st, mouse),
        App::Typing => draw_typing(surf, r, st),
        App::Puzzle15 => draw_puzzle(surf, r, st, mouse),
        App::Simon => draw_simon(surf, r, st, mouse),
        App::Metronome => draw_metronome(surf, r, st, mouse),
        _ => {
            C::bg(surf, r, st);
            font::draw_centered(surf, r.x + r.w / 2, r.y + r.h / 2, app.title(), Size::Title, widgets::text(st));
        }
    }
}

fn draw_calc(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let disp = Rect::new(r.x + 8, r.y + 8, r.w - 16, 78);
    surf.rounded(disp, 8, widgets::field(st));
    let shown = C::truncate(&st.calc.display, disp.w - 24, Size::Display);
    font::draw_right(
        surf,
        disp.right() - 12,
        disp.y + disp.h - Size::Display.px() - 14,
        &shown,
        Size::Display,
        widgets::text(st),
    );
    let cells = L::calc_cells(r);
    for (i, cell) in cells.iter().enumerate() {
        let k = L::CALC_KEYS[i];
        let is_op = matches!(k, "/" | "*" | "-" | "+" | "=" | "%");
        let bg = if k == "=" {
            st.accent
        } else if is_op {
            if st.dark { 0x0031425A } else { 0x00DCE6F5 }
        } else if k == "C" {
            0x00B91C1C
        } else {
            widgets::panel(st)
        };
        let fg = if k == "=" || k == "C" { 0x00FFFFFF } else { widgets::text(st) };
        widgets::button(surf, *cell, k, bg, fg, cell.contains(mouse.0, mouse.1), st);
    }
}

fn draw_paint(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let bar = L::paint_toolbar(r);
    surf.rounded(bar, 6, widgets::panel(st));
    for (i, sw) in L::paint_swatches(r).iter().enumerate() {
        surf.rounded(*sw, 4, L::PAINT_COLORS[i]);
        if st.paint_color == L::PAINT_COLORS[i] {
            surf.border(sw.inset(-2), 5, st.accent, 255);
        }
        if sw.contains(mouse.0, mouse.1) {
            surf.border(*sw, 4, 0x00FFFFFF, 140);
        }
    }
    let cv = L::paint_canvas(r);
    surf.fill(cv, 0x00FFFFFF);
    // blit canvas 1:1, clipped
    let src = &st.paint;
    let Some(area) = cv.intersect(&surf.bounds()) else { return };
    for y in area.y..area.bottom() {
        let sy = y - cv.y;
        if sy < 0 || sy >= src.h {
            continue;
        }
        for x in area.x..area.right() {
            let sx = x - cv.x;
            if sx < 0 || sx >= src.w {
                continue;
            }
            surf.put(x, y, src.px[(sy * src.w + sx) as usize]);
        }
    }
    surf.border(cv, 4, 0x008A94A6, 120);
}

fn draw_monitor(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Monitor", st);
    let cx = body.x + body.w / 2;
    font::draw_centered(surf, cx, body.y + 20, &format!("{:.0}", st.snap.fps), Size::Display, st.accent);
    font::draw_centered(surf, cx, body.y + 56, "frames per second", Size::Small, widgets::muted(st));
    let bw = body.w - 80;
    let bx = body.x + 40;
    let by = body.y + 100;
    let rows = [
        ("Frames", st.snap.frames.to_string()),
        ("Uptime", format!("{:.1}s", st.snap.uptime)),
        ("Windows", st.snap.windows.len().to_string()),
        ("Backend", st.backend.clone()),
        ("Resolution", format!("{}x{}", surf.w, surf.h)),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let rr = Rect::new(bx, by + i as i32 * 27, bw, 24);
        C::kv(surf, rr, k, v, st);
    }
    // fps gauge bar
    let gy = by + rows.len() as i32 * 27 + 12;
    let bar = Rect::new(bx, gy, bw, 12);
    surf.rounded(bar, 6, if st.dark { 0x002A3648 } else { 0x00D9DFE8 });
    let f = (st.snap.fps / 240.0).clamp(0.0, 1.0);
    surf.rounded(Rect::new(bar.x, bar.y, ((bar.w as f32 * f) as i32).max(6), bar.h), 6, st.accent);
    font::draw(surf, bx, gy + 18, "target 240 FPS", Size::Small, widgets::muted(st));
}

fn draw_clock(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let t = crate::state::utc_now();
    let cx = r.x + r.w / 2;
    let cy = r.y + r.h / 2 - 6;
    let rad = (r.w.min(r.h) / 2 - 34).max(40);
    for y in -rad..=rad {
        for x in -rad..=rad {
            let d = x * x + y * y;
            if (d - rad * rad).abs() <= rad * 2 {
                surf.put(cx + x, cy + y, widgets::text(st));
            }
        }
    }
    for i in 0..60 {
        let ang = i as f32 * core::f32::consts::PI / 30.0;
        let inner = if i % 5 == 0 { rad - 12 } else { rad - 6 };
        let x0 = cx + (inner as f32 * ang.sin()) as i32;
        let y0 = cy - (inner as f32 * ang.cos()) as i32;
        let x1 = cx + (rad as f32 * ang.sin()) as i32;
        let y1 = cy - (rad as f32 * ang.cos()) as i32;
        widgets::line(surf, x0, y0, x1, y1, widgets::text(st));
    }
    let sec = t.ss as f32 + t.mm as f32 * 60.0 + t.hh as f32 * 3600.0;
    let hands = [
        (sec / 120.0 * core::f32::consts::PI / 180.0, (rad - 14) as f32, st.accent, 1),
        ((t.mm as f32 + t.ss as f32 / 60.0) * core::f32::consts::PI / 30.0, (rad - 24) as f32, widgets::text(st), 2),
        (((t.hh % 12) as f32 + t.mm as f32 / 60.0) * core::f32::consts::PI / 6.0, (rad as f32 * 0.55), widgets::text(st), 3),
    ];
    for (ang, len, col, w) in hands {
        let x = cx + (len * ang.sin()) as i32;
        let y = cy - (len * ang.cos()) as i32;
        widgets::line_w(surf, cx, cy, x, y, w, col);
    }
    widgets::dot(surf, cx, cy, 4, st.accent);
    font::draw_centered(
        surf,
        cx,
        cy + rad + 16,
        &format!("{:02}:{:02}:{:02} UTC  {}", t.hh, t.mm, t.ss, t.wday_name),
        Size::Body,
        widgets::muted(st),
    );
}

fn draw_weather(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Weather", st);
    let cx = body.x + body.w / 2;
    // sun
    widgets::dot(surf, cx, body.y + 60, 28, 0x00FBBF24);
    for i in 0..12 {
        let a = i as f32 * core::f32::consts::PI / 6.0;
        let x0 = cx + (34.0 * a.cos()) as i32;
        let y0 = body.y + 60 + (34.0 * a.sin()) as i32;
        let x1 = cx + (46.0 * a.cos()) as i32;
        let y1 = body.y + 60 + (46.0 * a.sin()) as i32;
        widgets::line(surf, x0, y0, x1, y1, 0x00FBBF24);
    }
    font::draw_centered(surf, cx, body.y + 104, "21\u{00B0}C", Size::Display, widgets::text(st));
    font::draw_centered(surf, cx, body.y + 136, "Sunny  |  demo data", Size::Body, widgets::muted(st));
    let days = ["Mon 23\u{00B0}", "Tue 24\u{00B0}", "Wed 22\u{00B0}", "Thu 20\u{00B0}", "Fri 21\u{00B0}"];
    let cw = (body.w - 32) / days.len() as i32;
    for (i, d) in days.iter().enumerate() {
        let bx = body.x + 16 + i as i32 * cw;
        let rr = Rect::new(bx, body.y + 176, cw - 8, 54);
        surf.rounded(rr, 8, widgets::panel(st));
        font::draw_centered(surf, rr.x + rr.w / 2, rr.y + 18, d, Size::Small, widgets::text(st));
    }
}

fn draw_todo(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let inp = L::todo_input(r);
    surf.rounded(inp, 6, widgets::field(st));
    surf.border(inp, 6, 0x00FFFFFF, if st.dark { 20 } else { 80 });
    let txt = if st.todo_input.is_empty() { "Add a task and press Enter" } else { &st.todo_input };
    font::draw_in(
        surf,
        inp,
        inp.x + 10,
        inp.y + (inp.h - Size::Body.px()) / 2,
        txt,
        Size::Body,
        if st.todo_input.is_empty() { widgets::muted(st) } else { widgets::text(st) },
    );
    for (i, (text, done)) in st.todo.iter().enumerate() {
        let rr = L::todo_row(r, i as i32);
        if rr.bottom() > r.bottom() - 8 {
            break;
        }
        if rr.contains(mouse.0, mouse.1) {
            surf.blend_rect(rr, 0x00FFFFFF, 10);
        }
        let boxr = Rect::new(rr.x + 4, rr.y + 5, 18, 18);
        surf.rounded(boxr, 4, if *done { st.accent } else { widgets::field(st) });
        surf.border(boxr, 4, 0x00FFFFFF, if *done { 60 } else { 80 });
        if *done {
            widgets::line(surf, boxr.x + 4, boxr.y + 9, boxr.x + 8, boxr.y + 13, 0x00FFFFFF);
            widgets::line(surf, boxr.x + 8, boxr.y + 13, boxr.x + 14, boxr.y + 5, 0x00FFFFFF);
        }
        let col = if *done { widgets::muted(st) } else { widgets::text(st) };
        font::draw_in(surf, rr, rr.x + 32, rr.y + 4, text, Size::Body, col);
    }
}

fn draw_calendar(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    let (prev, next) = L::calendar_nav(r);
    for (b, lbl) in [(prev, "<"), (next, ">")] {
        widgets::button(surf, b, lbl, widgets::panel(st), widgets::text(st), b.contains(mouse.0, mouse.1), st);
    }
    let title = format!("{} {}", MONTHS[(st.cal.1 - 1).clamp(0, 11) as usize], st.cal.0);
    font::draw_centered(surf, r.x + r.w / 2, r.y + 14, &title, Size::Title, widgets::text(st));
    let cells = L::calendar_cells(r);
    const WD: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    for (i, w) in WD.iter().enumerate() {
        font::draw_centered(surf, cells[i].x + cells[i].w / 2, r.y + 44, w, Size::Small, widgets::muted(st));
    }
    let first = crate::state::first_wday(st.cal.0, st.cal.1);
    let dim = crate::state::days_in_month(st.cal.0, st.cal.1);
    let today = crate::state::utc_now();
    for i in 0..42u32 {
        let rr = cells[i as usize];
        let d = i as i32 - first as i32 + 1;
        if d < 1 || d > dim as i32 {
            continue;
        }
        if d as u32 == today.day && st.cal.0 == today.y && st.cal.1 == today.mon {
            surf.rounded(rr.inset(4), 6, st.accent);
        } else if rr.contains(mouse.0, mouse.1) {
            surf.rounded(rr.inset(4), 6, 0x00FFFFFF);
            surf.blend_rect(rr.inset(4), 0x00FFFFFF, 20);
        }
        font::draw_centered(
            surf,
            rr.x + rr.w / 2,
            rr.y + 8,
            &d.to_string(),
            Size::Body,
            if d as u32 == today.day && st.cal.0 == today.y && st.cal.1 == today.mon {
                0x00FFFFFF
            } else {
                widgets::text(st)
            },
        );
    }
}

fn draw_image(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Images", st);
    let img = body.inset(12);
    for y in 0..img.h {
        let t = (y as f32 / img.h.max(1) as f32 * 255.0) as u8;
        let base = lerp_rgb(0x001E3A8A, 0x000EA5E9, t);
        for x in 0..img.w {
            let wave = (((x + y) / 24) % 2) as u32;
            let c = if wave == 0 { base } else { lerp_rgb(base, 0x00FFFFFF, 18) };
            surf.put(img.x + x, img.y + y, c);
        }
    }
    // decorative arc
    let cx = img.x + img.w / 2;
    let cy = img.y + img.h / 2;
    for a in 0..360 {
        let t = a as f32 * core::f32::consts::PI / 180.0;
        let rr = (img.w.min(img.h) / 3) as f32;
        surf.put(cx + (rr * t.cos()) as i32, cy + (rr * t.sin()) as i32, 0x00FFFFFF);
    }
    font::draw(surf, img.x + 10, img.bottom() - 24, "generated blue-bliss.png", Size::Small, 0x00FFFFFF);
}

fn draw_stopwatch(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    font::draw_centered(surf, r.x + r.w / 2, r.y + 40, &st.stopwatch.text(), Size::Display, widgets::text(st));
    let buttons = L::stopwatch_buttons(r);
    let labels = [
        if st.stopwatch.running { "Pause" } else { "Start" },
        "Reset",
        "Lap",
    ];
    for (i, b) in buttons.iter().enumerate() {
        let bg = if i == 0 { st.accent } else { widgets::panel(st) };
        let fg = if i == 0 { 0x00FFFFFF } else { widgets::text(st) };
        widgets::button(surf, *b, labels[i], bg, fg, b.contains(mouse.0, mouse.1), st);
    }
}

fn draw_piano(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let keys = L::piano_keys(r);
    for k in keys.iter().filter(|k| !k.black) {
        surf.rounded(k.r, 4, 0x00F8FAFC);
        surf.border(k.r, 4, 0x00334155, 140);
        font::draw_centered(surf, k.r.x + k.r.w / 2, k.r.bottom() - 22, k.note, Size::Small, 0x00475569);
    }
    for k in keys.iter().filter(|k| k.black) {
        surf.rounded(k.r, 3, 0x00111827);
    }
    font::draw(
        surf,
        r.x + 12,
        r.y + r.h - 16,
        &format!("note: {}", if st.kb_last.is_empty() { "-" } else { &st.kb_last }),
        Size::Small,
        widgets::muted(st),
    );
}

fn draw_dice(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let size = (r.w.min(r.h) - 120).max(90);
    let cube = Rect::new(r.x + (r.w - size) / 2, r.y + 30, size, size);
    surf.rounded(cube, 18, 0x00FFFFFF);
    surf.border(cube, 18, 0x00CBD5E1, 200);
    // pips
    let pip = size / 12;
    let cells: [(i32, i32); 7] = [
        (1, 1), (1, 0), (1, 2), (0, 0), (2, 2), (0, 2), (2, 0),
    ];
    let pattern: &[usize] = match st.dice {
        1 => &[3],
        2 => &[0, 4],
        3 => &[0, 3, 4],
        4 => &[0, 1, 3, 4],
        5 => &[0, 1, 3, 4, 5],
        _ => &[0, 1, 2, 3, 4, 5],
    };
    for &p in pattern {
        let (gx, gy) = cells[p];
        let cx = cube.x + size / 4 + gx * size / 4;
        let cy = cube.y + size / 4 + gy * size / 4;
        widgets::dot(surf, cx, cy, pip, 0x00111827);
    }
    font::draw_centered(
        surf,
        r.x + r.w / 2,
        cube.bottom() + 26,
        "Click to roll",
        Size::Body,
        widgets::muted(st),
    );
}

fn draw_coin(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let cx = r.x + r.w / 2;
    let cy = r.y + r.h / 2 - 30;
    widgets::dot(surf, cx, cy, 62, 0x00F6C445);
    widgets::dot(surf, cx, cy, 56, 0x00FBBF24);
    let txt = if st.coin { "H" } else { "T" };
    font::draw_centered(surf, cx, cy - Size::Display.px() / 2, txt, Size::Display, 0x00713F12);
    font::draw_centered(
        surf,
        cx,
        cy + 92,
        if st.coin { "Heads" } else { "Tails" },
        Size::Title,
        widgets::text(st),
    );
    font::draw_centered(surf, cx, cy + 120, "Click to flip", Size::Small, widgets::muted(st));
}

fn draw_picker(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let (pr, pg, pb) = st.picker;
    let pick = rgb(pr, pg, pb);
    let preview = Rect::new(r.x + 24, r.y + 16, r.w - 48, 80);
    surf.rounded(preview, 10, pick);
    surf.border(preview, 10, 0x00FFFFFF, 90);
    font::draw_centered(
        surf,
        r.x + r.w / 2,
        preview.bottom() + 10,
        &format!("#{:02X}{:02X}{:02X}", pr, pg, pb),
        Size::Title,
        widgets::text(st),
    );
    let sw = L::color_palette(r);
    for (i, rr) in sw.iter().enumerate() {
        surf.rounded(*rr, 6, L::COLOR_SWATCHES[i]);
        if st.picker == unpack(L::COLOR_SWATCHES[i]) {
            surf.border(rr.inset(-2), 8, 0x00FFFFFF, 220);
        }
        if rr.contains(mouse.0, mouse.1) {
            surf.border(*rr, 6, 0x00FFFFFF, 110);
        }
    }
}

fn unpack(c: u32) -> (u8, u8, u8) {
    (((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8)
}

fn draw_keyboard(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let keys = L::keyboard_rows(r);
    for (rr, k) in keys {
        let hot = rr.contains(mouse.0, mouse.1);
        let pressed = st.kb_last == k;
        let bg = if pressed {
            st.accent
        } else if hot {
            widgets::lighten(widgets::panel(st), 12)
        } else {
            widgets::panel(st)
        };
        surf.rounded(rr, 6, bg);
        surf.border(rr, 6, 0x00FFFFFF, 40);
        font::draw_centered(surf, rr.x + rr.w / 2, rr.y + rr.h / 2 - 7, k, Size::Body, widgets::text(st));
    }
    font::draw(
        surf,
        r.x + 12,
        r.bottom() - 18,
        &format!("last key: {}", if st.kb_last.is_empty() { "-" } else { &st.kb_last }),
        Size::Small,
        widgets::muted(st),
    );
}

fn draw_map(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Maps", st);
    let map = body.inset(12);
    surf.rounded(map, 10, 0x0025604B);
    for x in (map.x + 20..map.right()).step_by(60) {
        surf.vline(x, map.y + 8, map.h - 16, 0x0034D399);
    }
    for y in (map.y + 20..map.bottom()).step_by(60) {
        surf.hline(map.x + 8, y, map.w - 16, 0x0034D399);
    }
    let cx = map.x + map.w / 2;
    let cy = map.y + map.h / 2;
    widgets::dot(surf, cx, cy, 12, 0x00F59E0B);
    widgets::dot(surf, cx, cy, 5, 0x00FFFFFF);
    font::draw(
        surf,
        cx + 18,
        cy - 8,
        "you are here",
        Size::Small,
        0x00FFFFFF,
    );
    font::draw(surf, map.x + 12, map.bottom() - 22, "demo map grid", Size::Small, 0x00A7F3D0);
}

fn draw_media(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Media Player", st);
    let tracks = ["Blue Bliss", "Glass Waves", "Taskbar Dreams"];
    let mut y = body.y + 10;
    for (i, t) in tracks.iter().enumerate() {
        let rr = Rect::new(body.x + 12, y, body.w - 24, 34);
        if i == st.media_track {
            surf.rounded(rr, 6, st.accent);
        }
        font::draw(
            surf,
            rr.x + 10,
            rr.y + 9,
            t,
            Size::Body,
            if i == st.media_track { 0x00FFFFFF } else { widgets::text(st) },
        );
        y += 38;
    }
    let bar = Rect::new(body.x + 16, body.bottom() - 78, body.w - 32, 8);
    surf.rounded(bar, 4, if st.dark { 0x002A3648 } else { 0x00D9DFE8 });
    let frac = if st.media_playing { 0.35 } else { 0.0 };
    surf.rounded(Rect::new(bar.x, bar.y, (bar.w as f32 * frac) as i32, bar.h), 4, st.accent);
    let ctrl = L::media_controls(body);
    let labels = ["Prev", if st.media_playing { "Pause" } else { "Play" }, "Next"];
    for (i, b) in ctrl.iter().enumerate() {
        widgets::button(
            surf,
            *b,
            labels[i],
            if i == 1 { st.accent } else { widgets::panel(st) },
            if i == 1 { 0x00FFFFFF } else { widgets::text(st) },
            b.contains(mouse.0, mouse.1),
            st,
        );
    }
}

fn draw_games(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    font::draw_centered(surf, r.x + r.w / 2, r.y + 8, "Tic-tac-toe", Size::Title, widgets::text(st));
    let cells = L::ttt_cells(r);
    for (i, rr) in cells.iter().enumerate() {
        if rr.contains(mouse.0, mouse.1) && st.ttt[i] == 0 {
            surf.blend_rect(*rr, 0x00FFFFFF, 12);
        }
        surf.border(*rr, 0, 0x008A94A6, 160);
        let mark = st.ttt[i];
        if mark != 0 {
            let c = if mark == 1 { st.accent } else { 0x00EF4444 };
            let p = rr.inset(rr.w / 4);
            if mark == 1 {
                widgets::line_w(surf, p.x, p.y, p.right(), p.bottom(), 4, c);
                widgets::line_w(surf, p.right(), p.y, p.x, p.bottom(), 4, c);
            } else {
                for a in 0..360 {
                    let t = a as f32 * core::f32::consts::PI / 180.0;
                    surf.put(
                        p.x + p.w / 2 + ((p.w / 2) as f32 * t.cos()) as i32,
                        p.y + p.h / 2 + ((p.h / 2) as f32 * t.sin()) as i32,
                        c,
                    );
                }
            }
        }
    }
    let msg = if st.ttt.iter().all(|&v| v != 0) {
        "Round over \u{2014} click to restart"
    } else if st.ttt_turn == 1 {
        "Your move (X)"
    } else {
        "Goose's move (O)"
    };
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 24, msg, Size::Small, widgets::muted(st));
}

fn draw_snake(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Snake", st);
    font::draw_right(
        surf,
        body.right() - 14,
        body.y + 8,
        &format!("Score {}", st.snake.score),
        Size::Body,
        widgets::text(st),
    );
    let b = L::snake_board(r);
    surf.rounded(b.inset(-4), 10, if st.dark { 0x000E1622 } else { 0x00E7EDF5 });
    surf.border(b.inset(-4), 10, 0x00FFFFFF, 30);
    let cw = (b.w / st.snake.w).max(1);
    let ch = (b.h / st.snake.h).max(1);
    for y in 0..st.snake.h {
        for x in 0..st.snake.w {
            if (x + y) % 2 == 0 {
                surf.fill(
                    Rect::new(b.x + x * cw, b.y + y * ch, cw, ch),
                    if st.dark { 0x00141E2C } else { 0x00F2F6FA },
                );
            }
        }
    }
    let f = st.snake.food;
    widgets::dot(
        surf,
        b.x + f.0 * cw + cw / 2,
        b.y + f.1 * ch + ch / 2,
        (cw.min(ch) / 2 - 2).max(2),
        0x00EF4444,
    );
    for (i, &(x, y)) in st.snake.body.iter().enumerate() {
        let c = if i == 0 {
            0x0016A34A
        } else if st.snake.alive {
            0x0022C55E
        } else {
            0x006B7280
        };
        surf.rounded(Rect::new(b.x + x * cw + 1, b.y + y * ch + 1, cw - 2, ch - 2), 4, c);
    }
    if !st.snake.alive {
        surf.rounded_blend(b, 8, 0x00000000, 120);
        font::draw_centered(surf, b.x + b.w / 2, b.y + b.h / 2 - 14, "Game over", Size::Title, 0x00FFFFFF);
        font::draw_centered(surf, b.x + b.w / 2, b.y + b.h / 2 + 16, "Click to restart", Size::Small, 0x00DDE3EA);
    }
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 22, "Arrow keys to steer", Size::Small, widgets::muted(st));
}

fn draw_mines(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Minesweeper", st);
    let fb = L::mines_flag_button(r);
    let on = st.mines.flag_mode;
    widgets::button(
        surf,
        fb,
        if on { "Flag: on" } else { "Flag: off" },
        if on { 0x00DC2626 } else { widgets::panel(st) },
        if on { 0x00FFFFFF } else { widgets::text(st) },
        fb.contains(mouse.0, mouse.1),
        st,
    );
    let cells = L::mines_cells(r);
    const NUM: [u32; 9] = [
        0x008A94A6, 0x002563EB, 0x0016A34A, 0x00DC2626, 0x007C3AED,
        0x00B45309, 0x0006B6D4, 0x00111827, 0x006B7280,
    ];
    for (i, c) in cells.iter().enumerate() {
        if st.mines.revealed[i] {
            surf.fill(*c, if st.dark { 0x001A2433 } else { 0x00E2E8F0 });
            surf.border(*c, 0, 0x008A94A6, 30);
            let n = st.mines.cells[i];
            if n == 9 {
                widgets::dot(surf, c.x + c.w / 2, c.y + c.h / 2, (c.w.min(c.h) / 4).max(2), 0x00111827);
            } else if n > 0 {
                font::draw_centered(
                    surf,
                    c.x + c.w / 2,
                    c.y + (c.h - Size::Body.px()) / 2,
                    &n.to_string(),
                    Size::Body,
                    NUM[n as usize],
                );
            }
        } else {
            surf.rounded(*c, 3, if st.dark { 0x002B3A4F } else { 0x00F4F7FB });
            surf.border(*c, 3, 0x00FFFFFF, if st.dark { 26 } else { 90 });
            if st.mines.flagged[i] {
                widgets::line_w(surf, c.x + c.w / 2, c.y + 5, c.x + c.w / 2, c.bottom() - 5, 2, 0x00111827);
                for yy in 0..(c.h / 3) {
                    for xx in 0..(c.w / 3) {
                        if xx + yy < c.w / 3 {
                            surf.put(c.x + c.w / 2 + 1 + xx, c.y + 6 + yy, 0x00DC2626);
                        }
                    }
                }
            }
        }
    }
    let msg = if st.mines.won {
        "Cleared! Click to restart"
    } else if st.mines.over {
        "Boom \u{2014} click to restart"
    } else if st.mines.flag_mode {
        "Click a cell to flag it"
    } else {
        "Click a cell to reveal"
    };
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 22, msg, Size::Small, widgets::muted(st));
}

const MAIL: [(&str, &str, &str); 5] = [
    ("Goose Team", "Welcome to Goose Mail", "Your inbox now lives in the shell. All 42 apps ship in one binary."),
    ("Build Bot", "Option B ISO ready", "The Linux kernel and the Windows-11-style shell were packaged into one bootable image."),
    ("Design", "Liquid glass refresh", "The taskbar, Start menu and dock now use real backdrop blur with specular edges."),
    ("Wine", ".exe support", "Install Wine in the rootfs to run Windows executables on Option B."),
    ("QEMU", "Boot tips", "Use -vga std and a USB tablet for the smoothest pointer in the UI."),
];

fn draw_mail(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Mail", st);
    let rows = L::mail_rows(r);
    for (i, row) in rows.iter().enumerate() {
        let sel = i == st.mail_sel;
        let hot = row.contains(mouse.0, mouse.1);
        surf.rounded(*row, 8, if sel { st.accent } else if hot { widgets::panel(st) } else { widgets::field(st) });
        surf.border(*row, 8, 0x00FFFFFF, if sel { 40 } else { 26 });
        let fg = if sel { 0x00FFFFFF } else { widgets::text(st) };
        let sub = if sel { 0x00DCE7FF } else { widgets::muted(st) };
        let (from, subject, _) = MAIL[i];
        font::draw(surf, row.x + 12, row.y + 8, from, Size::Small, sub);
        font::draw(surf, row.x + 12, row.y + 24, subject, Size::Body, fg);
        if !sel {
            widgets::dot(surf, row.right() - 16, row.y + row.h / 2, 3, st.accent);
        }
    }
    let top = rows[4].bottom() + 8;
    let pane = Rect::new(r.x + 8, top, r.w - 16, r.bottom() - top - 8);
    if pane.h > 40 {
        surf.rounded(pane, 8, widgets::field(st));
        surf.border(pane, 8, 0x00FFFFFF, 26);
        let (from, subject, body) = MAIL[st.mail_sel];
        font::draw(surf, pane.x + 12, pane.y + 10, subject, Size::Title, widgets::text(st));
        font::draw(surf, pane.x + 12, pane.y + 40, &format!("From {from}"), Size::Small, widgets::muted(st));
        font::draw_in(surf, pane.inset(12), pane.x + 12, pane.y + 64, body, Size::Body, widgets::text(st));
    }
}

fn draw_camera(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Camera", st);
    let f = L::camera_frame(r);
    surf.rounded(f.inset(-2), 8, 0x00101820);
    let s = st.camera_seed;
    let hue = ((s >> 8) & 0xFF) as u32;
    let top = 0x002563EBu32.wrapping_add((hue & 0x7F) << 9) & 0x00FFFFFF;
    let bottom = 0x00DB2777u32.wrapping_add((((s >> 16) & 0x3F) as u32) << 10) & 0x00FFFFFF;
    surf.vgradient(f, top, bottom);
    // sun
    let cx = f.x + f.w / 3 + ((s >> 4) as i32 % (f.w / 3).max(1));
    let cy = f.y + f.h / 3;
    widgets::dot(surf, cx, cy, (f.h / 10).max(6), 0x00FFF3C4);
    // hills
    for x in 0..f.w {
        let h = (f.h as f64 * 0.18
            + (x as f64 * 0.02 + (s & 0xFF) as f64 * 0.01).sin() * f.h as f64 * 0.06) as i32;
        surf.fill(Rect::new(f.x + x, f.bottom() - h, 1, h), 0x000F2A1E);
    }
    // viewfinder corners
    for (dx, dy, sx, sy) in [(0, 0, 1, 1), (1, 0, -1, 1), (0, 1, 1, -1), (1, 1, -1, -1)] {
        let x = if dx == 0 { f.x + 6 } else { f.right() - 6 };
        let y = if dy == 0 { f.y + 6 } else { f.bottom() - 6 };
        surf.fill(Rect::new(x, y, 18 * sx, 2), 0x00FFFFFF);
        surf.fill(Rect::new(x, y, 2, 18 * sy), 0x00FFFFFF);
    }
    // shutter
    let sh = L::camera_shutter(r);
    let hot = sh.contains(mouse.0, mouse.1);
    let rad = sh.w / 2;
    widgets::dot(surf, sh.x + rad, sh.y + rad, rad, 0x00FFFFFF);
    widgets::dot(surf, sh.x + rad, sh.y + rad, rad - 5, if hot { st.accent } else { 0x00E2E8F0 });
    widgets::dot(surf, sh.x + rad, sh.y + rad, rad - 10, if hot { 0x00FFFFFF } else { st.accent });
    font::draw(surf, sh.x - 6, sh.y + sh.h + 6, "SNAP", Size::Small, widgets::muted(st));
    font::draw(
        surf,
        r.x + 16,
        r.bottom() - 38,
        &format!("Frame #{:06X}", st.camera_seed & 0xFFFFFF),
        Size::Small,
        widgets::muted(st),
    );
}

fn draw_music(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Music", st);
    let art = Rect::new(r.x + 16, r.y + 56, 120, 120);
    surf.rounded(art, 12, st.accent);
    surf.rounded_blend(art, 12, 0x00FFFFFF, 20);
    font::draw_centered(surf, art.x + art.w / 2, art.y + art.h / 2 - 13, "G", Size::Display, 0x00FFFFFF);
    font::draw(surf, art.right() + 18, art.y + 8, "Glass Waves", Size::Title, widgets::text(st));
    font::draw(surf, art.right() + 18, art.y + 40, "Goose Sound \u{2014} Option B", Size::Small, widgets::muted(st));
    font::draw(surf, art.right() + 18, art.y + 62, if st.music_level > 0.5 { "Playing" } else { "Paused" }, Size::Body, widgets::muted(st));
    let bars = L::music_bars(r);
    let n = 28;
    let bw = (bars.w / n).max(2);
    let t = st.snap.uptime as f32;
    for i in 0..n {
        let phase = i as f32 * 0.42;
        let amp = if st.music_level > 0.5 { 1.0 } else { 0.25 };
        let v = (0.25 + (t * 3.2 + phase).sin().abs() * 0.55 + (t * 1.3 + phase * 2.0).cos().abs() * 0.2) * amp;
        let h = (bars.h as f32 * v).max(4.0) as i32;
        let c = lerp_rgb(st.accent, 0x00DB2777, ((i * 255 / n) as u8).min(255));
        surf.rounded(Rect::new(bars.x + i as i32 * bw, bars.bottom() - h, bw - 2, h), 3, c);
    }
    let pb = L::music_play(r);
    widgets::button(
        surf,
        pb,
        if st.music_level > 0.5 { "Pause" } else { "Play" },
        st.accent,
        0x00FFFFFF,
        pb.contains(mouse.0, mouse.1),
        st,
    );
}

fn draw_2048(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "2048", st);
    font::draw_right(
        surf,
        body.right() - 14,
        body.y + 8,
        &format!("Score {}", st.g2048.score),
        Size::Body,
        widgets::text(st),
    );
    for (i, c) in L::g2048_cells(r).iter().enumerate() {
        let v = st.g2048.cells[i];
        let (bg, fg) = match v {
            0 => (if st.dark { 0x00222C3A } else { 0x00E5EAF1 }, widgets::muted(st)),
            2 => (0x00EEE4DA, 0x00776E65),
            4 => (0x00EDE0C8, 0x00776E65),
            8 => (0x00F2B179, 0x00FFFFFF),
            16 => (0x00F59563, 0x00FFFFFF),
            32 => (0x00F67C5F, 0x00FFFFFF),
            64 => (0x00F65E3B, 0x00FFFFFF),
            128 => (0x00EDCF72, 0x00FFFFFF),
            256 => (0x00EDCC61, 0x00FFFFFF),
            512 => (0x00EDC850, 0x00FFFFFF),
            1024 => (0x00EDC53F, 0x00FFFFFF),
            _ => (0x00EDC22E, 0x00FFFFFF),
        };
        surf.rounded(*c, 6, bg);
        if v != 0 {
            let t = v.to_string();
            let size = if v < 100 {
                Size::Title
            } else if v < 1000 {
                Size::Body
            } else {
                Size::Small
            };
            font::draw_centered(surf, c.x + c.w / 2, c.y + (c.h - size.px()) / 2, &t, size, fg);
        }
    }
    let msg = if st.g2048.over {
        "Game over - click to restart"
    } else {
        "Arrow keys to slide"
    };
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 24, msg, Size::Small, widgets::muted(st));
}

fn draw_pong(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    C::header(surf, r, "Pong", st);
    let f = L::pong_field(r);
    surf.rounded(f, 10, 0x000B1220);
    surf.border(f, 10, 0x00FFFFFF, 20);
    for y in (f.y..f.bottom()).step_by(24) {
        surf.fill(Rect::new(f.x + f.w / 2 - 1, y, 2, 12), 0x002A3A52);
    }
    let sx = f.w as f32 / 1000.0;
    let sy = f.h as f32 / 600.0;
    let px = |x: i32| f.x + (x as f32 * sx) as i32;
    let py = |y: i32| f.y + (y as f32 * sy) as i32;
    surf.rounded(Rect::new(px(20), py(st.pong.p1 - 60), 8, (120.0 * sy) as i32), 4, st.accent);
    surf.rounded(Rect::new(px(972), py(st.pong.p2 - 60), 8, (120.0 * sy) as i32), 4, 0x00FFFFFF);
    widgets::dot(surf, px(st.pong.ball.0), py(st.pong.ball.1), (6.0 * sx).max(3.0) as i32, 0x00FFFFFF);
    font::draw_centered(
        surf,
        f.x + f.w / 2,
        f.y + 10,
        &format!("{}  :  {}", st.pong.score.0, st.pong.score.1),
        Size::Title,
        widgets::muted(st),
    );
    font::draw_centered(
        surf,
        r.x + r.w / 2,
        r.bottom() - 20,
        "Move the mouse to steer your paddle",
        Size::Small,
        widgets::muted(st),
    );
}

const MEM_SYM: [&str; 8] = ["A", "B", "C", "D", "E", "F", "G", "H"];

fn draw_memory(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Memory", st);
    font::draw_right(
        surf,
        r.right() - 14,
        r.y + 10,
        &format!("{} moves", st.memory.moves),
        Size::Body,
        widgets::muted(st),
    );
    for (i, c) in L::memory_cards(r).iter().enumerate() {
        let face = st.memory.matched[i] || st.memory.open.contains(&i);
        if face {
            let v = st.memory.cards[i] as usize % 8;
            surf.rounded(*c, 8, if st.memory.matched[i] { 0x0016A34A } else { st.accent });
            font::draw_centered(
                surf,
                c.x + c.w / 2,
                c.y + (c.h - Size::Title.px()) / 2,
                MEM_SYM[v],
                Size::Title,
                0x00FFFFFF,
            );
        } else {
            surf.rounded(*c, 8, if st.dark { 0x00223045 } else { 0x00DDE3EC });
            if c.contains(mouse.0, mouse.1) {
                surf.rounded(*c, 8, 0x00FFFFFF);
                surf.blend_rect(*c, 0x00FFFFFF, 20);
            }
            surf.border(*c, 8, 0x00FFFFFF, 26);
            font::draw_centered(
                surf,
                c.x + c.w / 2,
                c.y + (c.h - Size::Title.px()) / 2,
                "G",
                Size::Title,
                widgets::muted(st),
            );
        }
    }
}

const GRAD: [(u32, u32); 6] = [
    (0x002563EB, 0x00DB2777),
    (0x0016A34A, 0x00F59E0B),
    (0x007C3AED, 0x0006B6D4),
    (0x00DC2626, 0x00F59E0B),
    (0x000EA5E9, 0x00111827),
    (0x00EC4899, 0x008B5CF6),
];

fn draw_photo(surf: &mut Surface, r: Rect, idx: usize) {
    let (top, bot) = GRAD[idx % 6];
    surf.vgradient(r, top, bot);
    let cx = r.x + r.w / 3 + (idx as i32 * 37) % (r.w / 3).max(1);
    let cy = r.y + r.h / 3;
    widgets::dot(surf, cx, cy, (r.h / 10).max(4), 0x00FFF3C4);
    for x in 0..r.w {
        let h = (r.h as f64 * 0.2
            + (x as f64 * 0.02 + idx as f64 * 0.7).sin() * r.h as f64 * 0.07) as i32;
        surf.fill(Rect::new(r.x + x, r.bottom() - h, 1, h), 0x000F2A1E);
    }
}

fn draw_gallery(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Gallery", st);
    for (i, t) in L::gallery_thumbs(r).iter().enumerate() {
        draw_photo(surf, *t, i);
        let sel = i == st.gallery_sel;
        surf.border(*t, 0, if sel { st.accent } else { 0x00FFFFFF }, if sel { 200 } else { 40 });
        if t.contains(mouse.0, mouse.1) {
            surf.blend_rect(*t, 0x00FFFFFF, 14);
        }
        if sel {
            surf.fill(Rect::new(t.x, t.bottom() - 3, t.w, 3), st.accent);
        }
    }
    let main = L::gallery_main(r);
    if main.h > 40 {
        draw_photo(surf, main, st.gallery_sel);
        surf.border(main, 0, 0x00FFFFFF, 50);
        font::draw(surf, main.x + 10, main.y + 8, &format!("IMG_{:04}.GIF", st.gallery_sel + 1), Size::Small, 0x00FFFFFF);
    }
}

const CITIES: [(&str, f32); 8] = [
    ("San Francisco", -8.0),
    ("New York", -5.0),
    ("London", 0.0),
    ("Berlin", 1.0),
    ("Dubai", 4.0),
    ("Mumbai", 5.5),
    ("Tokyo", 9.0),
    ("Sydney", 11.0),
];

fn draw_world_clock(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "World Clock", st);
    let t = utc_now();
    let now_min = (t.hh * 60 + t.mm) as i32;
    for (i, row) in L::world_rows(r).iter().enumerate() {
        let (city, off) = CITIES[i];
        let sel = i == st.wc_sel;
        let hot = row.contains(mouse.0, mouse.1);
        surf.rounded(*row, 8, if sel { st.accent } else if hot { widgets::panel(st) } else { widgets::field(st) });
        let fg = if sel { 0x00FFFFFF } else { widgets::text(st) };
        let sub = if sel { 0x00DCE7FF } else { widgets::muted(st) };
        font::draw(surf, row.x + 12, row.y + 11, city, Size::Body, fg);
        let mins = (now_min + (off * 60.0) as i32).rem_euclid(1440);
        let time = format!("{:02}:{:02}", mins / 60, mins % 60);
        font::draw_right(surf, row.right() - 12, row.y + 11, &time, Size::Body, fg);
        let date_off = ((now_min + (off * 60.0) as i32) / 1440) as i32;
        let label = if date_off > 0 {
            "tomorrow"
        } else if date_off < 0 {
            "yesterday"
        } else {
            "today"
        };
        font::draw_right(surf, row.right() - 12, row.y + 28, label, Size::Small, sub);
    }
}

const STOCKS: [(&str, &str, f32); 6] = [
    ("AAPL", "Apple", 232.4),
    ("GOOG", "Alphabet", 178.9),
    ("MSFT", "Microsoft", 451.2),
    ("NVDA", "Nvidia", 128.7),
    ("AMZN", "Amazon", 203.1),
    ("TSLA", "Tesla", 242.6),
];

fn stock_series(i: usize) -> [f32; 24] {
    let mut s = (i as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15);
    let mut v = STOCKS[i].2;
    let mut out = [0.0f32; 24];
    for o in out.iter_mut() {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        v *= 1.0 + (((s >> 40) & 0xFF) as f32 / 255.0 - 0.5) * 0.04;
        *o = v;
    }
    out
}

fn draw_spark(surf: &mut Surface, r: Rect, series: &[f32; 24], c: u32) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for &v in series {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let span = (hi - lo).max(0.01);
    let mut prev: Option<(i32, i32)> = None;
    for (i, &v) in series.iter().enumerate() {
        let x = r.x + i as i32 * (r.w - 1) / (series.len() as i32 - 1).max(1);
        let y = r.bottom() - 1 - (((v - lo) / span) * (r.h - 2) as f32) as i32;
        if let Some((px, py)) = prev {
            widgets::line(surf, px, py, x, y, c);
        }
        prev = Some((x, y));
    }
}

fn draw_stocks(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Stocks", st);
    for (i, row) in L::stocks_rows(r).iter().enumerate() {
        let sel = i == st.stocks_sel;
        let hot = row.contains(mouse.0, mouse.1);
        surf.rounded(*row, 8, if sel { st.accent } else if hot { widgets::panel(st) } else { widgets::field(st) });
        let fg = if sel { 0x00FFFFFF } else { widgets::text(st) };
        let sub = if sel { 0x00DCE7FF } else { widgets::muted(st) };
        let (sym, name, base) = STOCKS[i];
        let series = stock_series(i);
        let last = series[23];
        let pct = (last / series[0] - 1.0) * 100.0;
        font::draw(surf, row.x + 12, row.y + 8, sym, Size::Body, fg);
        font::draw(surf, row.x + 12, row.y + 26, name, Size::Small, sub);
        let spark = Rect::new(row.x + row.w / 2 - 40, row.y + 10, 110, row.h - 20);
        draw_spark(surf, spark, &series, if pct >= 0.0 { 0x0022C55E } else { 0x00EF4444 });
        let price = format!("{:.2}", last.max(base * 0.5));
        font::draw_right(surf, row.right() - 12, row.y + 8, &price, Size::Body, fg);
        let chg = format!("{}{:.2}%", if pct >= 0.0 { "+" } else { "" }, pct);
        font::draw_right(surf, row.right() - 12, row.y + 26, &chg, Size::Small, if pct >= 0.0 { 0x0022C55E } else { 0x00EF4444 });
    }
}

const TETRO_COLORS: [u32; 7] = [
    0x0006B6D4, 0x00EAB308, 0x00A855F7, 0x0022C55E, 0x00EF4444, 0x002563EB, 0x00F97316,
];

fn draw_tetris(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    C::header(surf, r, "Tetris", st);
    font::draw_right(surf, r.right() - 14, r.y + 10, &format!("Score {}", st.tetris.score), Size::Body, widgets::text(st));
    let b = L::tetris_board(r);
    surf.rounded(b.inset(-4), 8, if st.dark { 0x000E1622 } else { 0x00E7EDF5 });
    surf.border(b.inset(-4), 8, 0x00FFFFFF, 30);
    let cell = (b.w / 10).max(1);
    for y in 0..20usize {
        for x in 0..10usize {
            let v = st.tetris.board[y][x];
            let cr = Rect::new(b.x + x as i32 * cell, b.y + y as i32 * cell, cell - 1, cell - 1);
            if v != 0 {
                surf.rounded(cr, 2, TETRO_COLORS[(v as usize - 1) % 7]);
            } else if (x + y) % 2 == 0 {
                surf.fill(cr, if st.dark { 0x00141E2C } else { 0x00F2F6FA });
            }
        }
    }
    if st.tetris.alive {
        for k in 0..4 {
            let (x, y) = crate::state::tetro_cell(st.tetris.piece as usize, st.tetris.rot, k);
            let bx = st.tetris.px + x;
            let by = st.tetris.py + y;
            if by >= 0 && bx >= 0 && bx < 10 && by < 20 {
                surf.rounded(
                    Rect::new(b.x + bx * cell, b.y + by * cell, cell - 1, cell - 1),
                    2,
                    TETRO_COLORS[st.tetris.piece as usize % 7],
                );
            }
        }
    } else {
        surf.rounded_blend(b, 8, 0x00000000, 140);
        font::draw_centered(surf, b.x + b.w / 2, b.y + b.h / 2 - 14, "Game over", Size::Title, 0x00FFFFFF);
        font::draw_centered(surf, b.x + b.w / 2, b.y + b.h / 2 + 16, "Click or Enter to restart", Size::Small, 0x00DDE3EA);
    }
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 20, "Arrows move/rotate, Space drops", Size::Small, widgets::muted(st));
}

const BRICK_COLORS: [u32; 5] = [0x00EF4444, 0x00F97316, 0x00EAB308, 0x0022C55E, 0x0006B6D4];

fn draw_breakout(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    C::header(surf, r, "Breakout", st);
    font::draw_right(surf, r.right() - 14, r.y + 10, &format!("Score {}  Lives {}", st.breakout.score, st.breakout.lives), Size::Body, widgets::text(st));
    let f = L::breakout_field(r);
    surf.rounded(f, 10, 0x000B1220);
    surf.border(f, 10, 0x00FFFFFF, 20);
    let sx = f.w as f32 / 1000.0;
    let sy = f.h as f32 / 600.0;
    for i in 0..60usize {
        if st.breakout.bricks[i] == 0 {
            continue;
        }
        let col = (i % 12) as f32;
        let row = (i / 12) as f32;
        let br = Rect::new(
            f.x + (40.0 * sx) as i32 + (col * 76.0 * sx) as i32,
            f.y + (70.0 * sy) as i32 + (row * 34.0 * sy) as i32,
            (72.0 * sx) as i32,
            (28.0 * sy) as i32,
        );
        surf.rounded(br, 3, BRICK_COLORS[(row as usize) % 5]);
    }
    let pw = (180.0 * sx) as i32;
    let ph = ((20.0 * sy) as i32).max(6);
    let paddle_x = f.x + (st.breakout.paddle as f32 * sx) as i32 - pw / 2;
    surf.rounded(
        Rect::new(paddle_x, f.y + (560.0 * sy) as i32, pw, ph),
        6,
        st.accent,
    );
    widgets::dot(surf, f.x + (st.breakout.ball.0 as f32 * sx) as i32, f.y + (st.breakout.ball.1 as f32 * sy) as i32, 5, 0x00FFFFFF);
    if st.breakout.cleared() {
        font::draw_centered(surf, f.x + f.w / 2, f.y + f.h / 2, "Cleared!", Size::Title, 0x00FFFFFF);
    }
}

fn draw_whack(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Whack", st);
    font::draw_right(surf, r.right() - 14, r.y + 10, &format!("Score {}  Misses {}", st.whack.score, st.whack.misses), Size::Body, widgets::text(st));
    for (i, h) in L::whack_holes(r).iter().enumerate() {
        surf.rounded(*h, h.w / 2, if st.dark { 0x002A1B12 } else { 0x00D8C7B4 });
        surf.rounded(h.inset(6), (h.w - 12) / 2, if st.dark { 0x00140D08 } else { 0x00B89E85 });
        if i == st.whack.hole {
            let hot = h.contains(mouse.0, mouse.1);
            let c = if hot { 0x00A855F7 } else { 0x008B5CF6 };
            widgets::dot(surf, h.x + h.w / 2, h.y + h.h / 2, h.w / 3, c);
            widgets::dot(surf, h.x + h.w / 2 - h.w / 9, h.y + h.h / 2 - 6, 4, 0x00111827);
            widgets::dot(surf, h.x + h.w / 2 + h.w / 9, h.y + h.h / 2 - 6, 4, 0x00111827);
            surf.rounded(Rect::new(h.x + h.w / 2 - 8, h.y + h.h / 2 + 8, 16, 4), 2, 0x00111827);
        } else {
            widgets::dot(surf, h.x + h.w / 2, h.y + h.h / 2, h.w / 6, if st.dark { 0x00201510 } else { 0x00A88F76 });
        }
    }
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 20, "Click the purple mole", Size::Small, widgets::muted(st));
}

fn draw_typing(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    C::header(surf, r, "Typing", st);
    let wpm = st.typing.wpm();
    font::draw_right(
        surf,
        r.right() - 14,
        r.y + 10,
        &format!("{:.0} WPM  {} err", wpm, st.typing.errors),
        Size::Body,
        widgets::muted(st),
    );
    let f = L::typing_field(r);
    surf.rounded(f, 10, widgets::field(st));
    surf.border(f, 10, 0x00FFFFFF, 30);
    // render text with correct/incorrect colouring, wrapping at the field
    let mut x = f.x + 12;
    let mut y = f.y + 14;
    let line_h = Size::Body.line_h();
    let max = st.typing.typed.len().min(f.w as usize);
    for (i, ch) in st.typing.text.chars().enumerate() {
        if i >= max + 40 {
            break;
        }
        if x + font::advance(Size::Body, ch as u8) > f.right() - 12 {
            x = f.x + 12;
            y += line_h;
        }
        if y + Size::Body.px() > f.bottom() - 8 {
            break;
        }
        let (c, col) = if i < st.typing.typed.len() {
            let ok = st.typing.typed.as_bytes()[i] == ch as u8;
            (ch, if ok { st.accent } else { 0x00EF4444 })
        } else if i == st.typing.typed.len() {
            let shown = if (st.snap.frames / 30) % 2 == 0 { '_' } else { ch };
            (shown, widgets::text(st))
        } else {
            (ch, widgets::muted(st))
        };
        x += font::draw(surf, x, y, &c.to_string(), Size::Body, col);
    }
    let msg = if st.typing.done() {
        format!("Done - {:.0} WPM with {} errors. Enter to restart", wpm, st.typing.errors)
    } else {
        "Type the text above; Enter restarts".to_string()
    };
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 26, &msg, Size::Small, widgets::muted(st));
}

fn draw_puzzle(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Puzzle 15", st);
    font::draw_right(
        surf,
        r.right() - 14,
        r.y + 10,
        &format!("{} moves", st.puzzle.moves),
        Size::Body,
        widgets::muted(st),
    );
    for (i, c) in L::puzzle_cells(r).iter().enumerate() {
        let v = st.puzzle.tiles[i];
        if v == 0 {
            continue;
        }
        let hot = c.contains(mouse.0, mouse.1);
        surf.rounded(*c, 8, if hot { widgets::lighten(st.accent, 20) } else { st.accent });
        surf.border(*c, 8, 0x00FFFFFF, 40);
        font::draw_centered(
            surf,
            c.x + c.w / 2,
            c.y + (c.h - Size::Title.px()) / 2,
            &v.to_string(),
            Size::Title,
            0x00FFFFFF,
        );
    }
    let msg = if st.puzzle.won() { "Solved! Click to shuffle again" } else { "Click a tile next to the gap" };
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 24, msg, Size::Small, widgets::muted(st));
}

const SIMON_COLORS: [u32; 4] = [0x0022C55E, 0x00EF4444, 0x00EAB308, 0x002563EB];

fn draw_simon(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Simon", st);
    font::draw_right(
        surf,
        r.right() - 14,
        r.y + 10,
        &format!("Score {}", st.simon.score),
        Size::Body,
        widgets::muted(st),
    );
    let pads = L::simon_pads(r);
    for (i, p) in pads.iter().enumerate() {
        let lit = st.simon.flash == i as i32 || (st.simon.playing && p.contains(mouse.0, mouse.1));
        let c = if lit { 0x00FFFFFF } else { SIMON_COLORS[i] };
        surf.rounded(*p, 16, c);
        if lit {
            surf.rounded(p.inset(6), 12, SIMON_COLORS[i]);
        }
        font::draw_centered(
            surf,
            p.x + p.w / 2,
            p.y + p.h / 2 - Size::Title.px() / 2,
            &(i + 1).to_string(),
            Size::Title,
            if lit { 0x00FFFFFF } else { 0x00FFFFFF },
        );
    }
    let msg = if !st.simon.alive {
        "Wrong! Click to restart"
    } else if st.simon.playing {
        "Your turn - click the pads in order"
    } else {
        "Watch the sequence"
    };
    font::draw_centered(surf, r.x + r.w / 2, r.bottom() - 24, msg, Size::Small, widgets::muted(st));
}

fn draw_metronome(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    C::header(surf, r, "Metronome", st);
    font::draw_centered(surf, r.x + r.w / 2, r.y + 60, &format!("{} BPM", st.metronome.bpm), Size::Display, widgets::text(st));
    // four beat dots
    let cy = r.y + 130;
    for b in 0..4usize {
        let cx = r.x + r.w / 2 - 60 + b as i32 * 40;
        let active = st.metronome.running && st.metronome.beat as usize == b;
        widgets::dot(surf, cx, cy, if active { 11 } else { 7 }, if active { st.accent } else { widgets::muted(st) });
    }
    // pendulum arm
    let ang = if st.metronome.running { ((st.metronome.acc / (60.0 / st.metronome.bpm.max(30) as f64)) as f32 - 0.5) * 0.7 } else { 0.0 };
    let cx = r.x + r.w / 2;
    let base = r.y + 210;
    let len = (r.h - 300).clamp(40, 120);
    let ex = cx + (ang.sin() * len as f32) as i32;
    let ey = base - (ang.cos() * len as f32) as i32;
    widgets::line_w(surf, cx, base, ex, ey, 4, st.accent);
    widgets::dot(surf, cx, base, 6, widgets::text(st));
    let b = L::metronome_buttons(r);
    widgets::button(surf, b[0], "-", widgets::panel(st), widgets::text(st), b[0].contains(mouse.0, mouse.1), st);
    widgets::button(
        surf,
        b[1],
        if st.metronome.running { "Stop" } else { "Start" },
        st.accent,
        0x00FFFFFF,
        b[1].contains(mouse.0, mouse.1),
        st,
    );
    widgets::button(surf, b[2], "+", widgets::panel(st), widgets::text(st), b[2].contains(mouse.0, mouse.1), st);
}
