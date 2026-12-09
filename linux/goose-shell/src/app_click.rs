//! App hit-testing + state updates. Layout is shared with rendering.

use crate::app_layout as L;
use crate::state::{App, State};
use crate::surface::Rect;

pub enum Action {
    None,
    Open(App),
    Quit,
    Reboot,
    PowerOff,
}

pub fn click_app(app: App, r: Rect, st: &mut State, x: i32, y: i32) -> Action {
    match app {
        App::Calculator => {
            for (i, c) in L::calc_cells(r).iter().enumerate() {
                if c.contains(x, y) {
                    calc_key(st, L::CALC_KEYS[i]);
                    return Action::None;
                }
            }
        }
        App::Settings | App::Theme => {
            // Display picker (dropdowns + lists), shared layout with rendering.
            let body = Rect::new(r.x, r.y + 44, r.w, r.h - 44);
            let res_btn = L::display_res_btn(body);
            let dpi_btn = L::display_dpi_btn(body);
            if res_btn.contains(x, y) { st.display_menu = if st.display_menu == 1 { 0 } else { 1 }; return Action::None; }
            if dpi_btn.contains(x, y) { st.display_menu = if st.display_menu == 2 { 0 } else { 2 }; return Action::None; }
            if st.display_menu == 1 {
                for (i, o) in L::display_res_options(body).iter().enumerate() {
                    if o.contains(x, y) {
                        let (w, h) = crate::state::DISPLAY_RESOLUTIONS[i];
                        st.display_resolution = i;
                        st.requested_resolution = Some((w, h));
                        st.display_menu = 0;
                        return Action::None;
                    }
                }
            }
            if st.display_menu == 2 {
                for (i, o) in L::display_dpi_options(body).iter().enumerate() {
                    if o.contains(x, y) { st.dpi = i; st.display_menu = 0; return Action::None; }
                }
            }
            for (i, sw) in L::accent_swatches(r).iter().enumerate() {
                if sw.contains(x, y) {
                    st.accent = L::ACCENTS[i];
                    st.pick_from_accent();
                    return Action::None;
                }
            }
            for (i, t) in L::settings_toggles(r).iter().enumerate() {
                if t.inset(-6).contains(x, y) {
                    match i {
                        0 => st.dark = !st.dark,
                        1 => st.show_fps = !st.show_fps,
                        _ => st.sound_on = !st.sound_on,
                    }
                    return Action::None;
                }
            }
        }
        App::Files => {
            let list = L::files_list(r);
            let preview_open = !st.files.preview.is_empty();
            let pv = if list.w > 480 { Rect::new(list.x + list.w / 2, list.y, list.w / 2, list.h) } else { list };
            if preview_open && pv.contains(x, y) { return Action::None; }
            if list.contains(x, y) {
                let row = (y - list.y) / L::FILES_ROW;
                let idx = st.files.scroll + row;
                if idx >= 0 && (idx as usize) < st.files.entries.len() {
                    let i = idx as usize;
                    let was_sel = i == st.files.sel;
                    st.files.sel = i;
                    // dirs open on repeat click; files preview on first click
                    if st.files.entries[i].dir {
                        if was_sel { st.files.activate(i); }
                    } else {
                        st.files.activate(i);
                    }
                }
            }
        }
        App::Todo => {
            for i in 0..st.todo.len() {
                let rr = L::todo_row(r, i as i32);
                if rr.contains(x, y) {
                    st.todo[i].1 = !st.todo[i].1;
                    return Action::None;
                }
            }
        }
        App::Calendar => {
            let (prev, next) = L::calendar_nav(r);
            if prev.contains(x, y) {
                cal_step(st, -1);
            } else if next.contains(x, y) {
                cal_step(st, 1);
            }
        }
        App::UnitConverter => {
            let body = Rect::new(r.x, r.y + 44, r.w, r.h - 44);
            let kinds_n = 3;
            let w = (body.w - 32 - 8 * 2) / kinds_n;
            for i in 0..kinds_n {
                let b = Rect::new(body.x + 16 + i * (w + 8), body.y + 8, w, 30);
                if b.contains(x, y) { st.unit_kind = i as usize; return Action::None; }
            }
        }
        App::RockPaperScissors => {
            let body = Rect::new(r.x, r.y + 44, r.w, r.h - 44);
            let w = (body.w - 32 - 8 * 2) / 3;
            for i in 0..3 {
                let b = Rect::new(body.x + 16 + i * (w + 8), body.y + 18, w, 42);
                if b.contains(x, y) { st.rps.choose(i as usize); return Action::None; }
            }
        }
        App::PasswordGen => {
            let body = Rect::new(r.x, r.y + 44, r.w, r.h - 44);
            let field = Rect::new(body.x + 16, body.y + 20, body.w - 32, 44);
            let b = Rect::new(body.x + body.w / 2 - 70, field.bottom() + 24, 140, 32);
            if b.contains(x, y) { st.password = crate::state::random_password(16); }
        }
        App::Timer => {
            let body = Rect::new(r.x, r.y + 44, r.w, r.h - 44);
            for (i, b) in L::timer_buttons(body).iter().enumerate() {
                if b.contains(x, y) {
                    match i {
                        0 => st.timer.toggle(),
                        1 => st.timer.reset(),
                        2 => st.timer.add_minute(),
                        _ => st.timer.sub_minute(),
                    }
                    return Action::None;
                }
            }
        }
        App::Stopwatch => {
            let b = L::stopwatch_buttons(r);
            if b[0].contains(x, y) {
                st.stopwatch.running = !st.stopwatch.running;
            } else if b[1].contains(x, y) {
                st.stopwatch.t = 0.0;
                st.stopwatch.running = false;
            } else if b[2].contains(x, y) {
                st.status = format!("Lap {}", st.stopwatch.text());
            }
        }
        App::Dice => {
            st.roll_dice();
            st.status = format!("Rolled {}", st.dice);
        }
        App::CoinFlip => {
            st.flip_coin();
            st.status = if st.coin { "Heads".into() } else { "Tails".into() };
        }
        App::ColorPicker => {
            for (i, sw) in L::color_palette(r).iter().enumerate() {
                if sw.contains(x, y) {
                    let c = L::COLOR_SWATCHES[i];
                    st.picker = (((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8);
                    return Action::None;
                }
            }
            let preview = Rect::new(r.x + 24, r.y + 16, r.w - 48, 80);
            if preview.contains(x, y) {
                let (pr, pg, pb) = st.picker;
                st.accent = ((pr as u32) << 16) | ((pg as u32) << 8) | pb as u32;
                st.status = "Accent updated".into();
            }
        }
        App::Keyboard => {
            for (rr, k) in L::keyboard_rows(r) {
                if rr.contains(x, y) {
                    st.kb_last = k.to_string();
                    st.status = format!("Key {k}");
                    return Action::None;
                }
            }
        }
        App::Piano => {
            let keys = L::piano_keys(r);
            for k in keys.iter().filter(|k| k.black) {
                if k.r.contains(x, y) {
                    st.kb_last = k.note.to_string();
                    st.status = format!("Note {}", k.note);
                    st.audio.tone(crate::audio::note_freq(k.note), 240);
                    return Action::None;
                }
            }
            for k in keys.iter().filter(|k| !k.black) {
                if k.r.contains(x, y) {
                    st.kb_last = k.note.to_string();
                    st.status = format!("Note {}", k.note);
                    st.audio.tone(crate::audio::note_freq(k.note), 240);
                    return Action::None;
                }
            }
        }
        App::Media => {
            let tracks_top = r.y + 44 + 10;
            for i in 0..3usize {
                let rr = Rect::new(r.x + 12, tracks_top + i as i32 * 38, r.w - 24, 34);
                if rr.contains(x, y) {
                    st.media_track = i;
                    st.media_playing = true;
                    return Action::None;
                }
            }
            let b = L::media_controls(r);
            if b[0].contains(x, y) {
                st.media_track = (st.media_track + 2) % 3;
            } else if b[1].contains(x, y) {
                st.media_playing = !st.media_playing;
            } else if b[2].contains(x, y) {
                st.media_track = (st.media_track + 1) % 3;
            }
        }
        App::Games => {
            if st.ttt.iter().all(|&v| v != 0) || st.ttt_win(1) || st.ttt_win(2) {
                st.ttt = [0; 9];
                st.ttt_turn = 1;
                return Action::None;
            }
            for (i, c) in L::ttt_cells(r).iter().enumerate() {
                if c.contains(x, y) {
                    st.ttt_click(i);
                    return Action::None;
                }
            }
        }
        App::Sound => {
            let cx = r.x + r.w / 2;
            let cy = r.y + 44 + 70;
            let tg = Rect::new(cx - 22, cy + 74, 44, 22);
            if tg.inset(-8).contains(x, y) {
                st.sound_on = !st.sound_on;
            }
        }
        App::Paint => {
            for (i, sw) in L::paint_swatches(r).iter().enumerate() {
                if sw.contains(x, y) {
                    st.paint_color = L::PAINT_COLORS[i];
                    return Action::None;
                }
            }
        }
        App::Shutdown => {
            let bx = r.x + 40;
            let bw = r.w - 80;
            let by = r.y + 120;
            if Rect::new(bx, by, bw, 44).contains(x, y) {
                return Action::Reboot;
            }
            if Rect::new(bx, by + 56, bw, 44).contains(x, y) {
                return Action::PowerOff;
            }
        }
        App::Snake => {
            if !st.snake.alive {
                st.snake.reset();
            }
        }
        App::Mines => {
            if L::mines_flag_button(r).contains(x, y) {
                st.mines.flag_mode = !st.mines.flag_mode;
                return Action::None;
            }
            for (i, c) in L::mines_cells(r).iter().enumerate() {
                if c.contains(x, y) {
                    if st.mines.over || st.mines.won {
                        st.mines.reset();
                    } else {
                        st.mines.click(i, st.mines.flag_mode);
                    }
                    return Action::None;
                }
            }
        }
        App::Mail => {
            for (i, row) in L::mail_rows(r).iter().enumerate() {
                if row.contains(x, y) {
                    st.mail_sel = i;
                    return Action::None;
                }
            }
        }
        App::Camera => {
            if L::camera_shutter(r).contains(x, y) {
                st.snap_camera();
            }
        }
        App::Music => {
            if L::music_play(r).contains(x, y) {
                st.toggle_music();
            }
        }
        App::G2048 => {
            if st.g2048.over && r.contains(x, y) {
                st.g2048.reset();
            }
        }
        App::Memory => {
            for (i, c) in L::memory_cards(r).iter().enumerate() {
                if c.contains(x, y) {
                    st.memory.flip(i);
                    return Action::None;
                }
            }
        }
        App::Gallery => {
            for (i, t) in L::gallery_thumbs(r).iter().enumerate() {
                if t.contains(x, y) {
                    st.gallery_sel = i;
                    return Action::None;
                }
            }
        }
        App::WorldClock => {
            for (i, row) in L::world_rows(r).iter().enumerate() {
                if row.contains(x, y) {
                    st.wc_sel = i;
                    return Action::None;
                }
            }
        }
        App::Stocks => {
            for (i, row) in L::stocks_rows(r).iter().enumerate() {
                if row.contains(x, y) {
                    st.stocks_sel = i;
                    return Action::None;
                }
            }
        }
        App::Tetris => {
            if !st.tetris.alive {
                st.tetris.reset();
            }
        }
        App::Whack => {
            for (i, h) in L::whack_holes(r).iter().enumerate() {
                if h.contains(x, y) {
                    st.whack.whack(i);
                    return Action::None;
                }
            }
        }
        App::Typing => {
            st.typing.reset();
        }
        App::Puzzle15 => {
            if st.puzzle.won() {
                st.puzzle.reset();
                return Action::None;
            }
            for (i, c) in L::puzzle_cells(r).iter().enumerate() {
                if c.contains(x, y) {
                    st.puzzle.click(i);
                    return Action::None;
                }
            }
        }
        App::Simon => {
            if !st.simon.alive {
                st.simon.reset();
                return Action::None;
            }
            for (i, p) in L::simon_pads(r).iter().enumerate() {
                if p.contains(x, y) {
                    if let Some(t) = st.simon.press(i) {
                        st.audio.tone(t, 200);
                    }
                    return Action::None;
                }
            }
        }
        App::Metronome => {
            let b = L::metronome_buttons(r);
            if b[0].contains(x, y) {
                st.metronome.bpm = st.metronome.bpm.saturating_sub(5).max(30);
            } else if b[1].contains(x, y) {
                st.metronome.running = !st.metronome.running;
                st.metronome.acc = 0.0;
            } else if b[2].contains(x, y) {
                st.metronome.bpm = (st.metronome.bpm + 5).min(300);
            }
        }
        _ => {}
    }
    Action::None
}

/// Canvas-local coordinates for Paint (None when click is on the toolbar).
pub fn paint_local(r: Rect, x: i32, y: i32) -> Option<(i32, i32)> {
    let cv = L::paint_canvas(r);
    if cv.contains(x, y) {
        Some((x - cv.x, y - cv.y))
    } else {
        None
    }
}

fn calc_key(st: &mut State, k: &str) {
    match k {
        "C" => st.calc.clear(),
        "DEL" => st.calc.back(),
        "+/-" => st.calc.neg(),
        "%" => st.calc.pct(),
        "=" => st.calc.equals(),
        "." => st.calc.dot(),
        "/" | "*" | "-" | "+" => {
                if let Some(op) = k.chars().next() { st.calc.operator(op); }
            }
        d => {
            if let Some(c) = d.chars().next() {
                if c.is_ascii_digit() {
                    st.calc.digit(c);
                }
            }
        }
    }
}

fn cal_step(st: &mut State, dir: i32) {
    let mut y = st.cal.0;
    let mut m = st.cal.1 as i32 + dir;
    if m < 1 {
        m = 12;
        y -= 1;
    } else if m > 12 {
        m = 1;
        y += 1;
    }
    st.cal = (y, m as u32);
}
