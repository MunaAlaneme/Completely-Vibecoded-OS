//! App rendering: interactive/utility apps.

use crate::app_common as C;
use crate::app_layout as L;
use crate::font::{self, Size};
use crate::state::{App, State};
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
