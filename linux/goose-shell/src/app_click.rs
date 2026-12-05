//! App hit-testing + state updates. Layout is shared with rendering.

use crate::app_layout as L;
use crate::state::{App, State};
use crate::surface::Rect;

pub enum Action {
    None,
    Open(App),
    Quit,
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
        App::Settings => {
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
            if list.contains(x, y) {
                let row = (y - list.y) / L::FILES_ROW;
                let idx = st.files.scroll + row;
                if idx >= 0 && (idx as usize) < st.files.entries.len() {
                    let i = idx as usize;
                    if i == st.files.sel && st.files.entries[i].dir {
                        st.files.activate(i);
                    } else {
                        st.files.sel = i;
                        if st.files.entries[i].dir {
                            st.files.activate(i);
                        }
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
                    return Action::None;
                }
            }
            for k in keys.iter().filter(|k| !k.black) {
                if k.r.contains(x, y) {
                    st.kb_last = k.note.to_string();
                    st.status = format!("Note {}", k.note);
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
            if Rect::new(bx, by, bw, 44).contains(x, y) || Rect::new(bx, by + 56, bw, 44).contains(x, y) {
                return Action::Quit;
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
        "/" | "*" | "-" | "+" => st.calc.operator(k.chars().next().unwrap()),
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
