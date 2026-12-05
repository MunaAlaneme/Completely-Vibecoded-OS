//! Goose Shell core: window manager, taskbar/start geometry, input handling.

use crate::app_click::{self, Action};
use crate::input::{Event, Key};
use crate::state::{utc_now, App, State, ALL_APPS};
use crate::surface::{Rect, Surface};
use crate::wallpaper;

pub const TASKBAR_H: i32 = 48;
pub const TITLE_H: i32 = 34;
const RESIZE: i32 = 8;
const MENU_W: i32 = 620;
const CELL_H: i32 = 88;

#[derive(Clone, Copy)]
pub struct Window {
    pub app: App,
    pub r: Rect,
    pub min: bool,
    pub max: bool,
    pub restore: Rect,
    pub z: u64,
}

#[derive(Clone, Copy)]
pub(crate) enum Drag {
    Move { idx: usize, ox: i32, oy: i32 },
    Resize { idx: usize, edges: u8, start: Rect, mx: i32, my: i32 },
    Paint { idx: usize },
}

pub struct Shell {
    pub(crate) surf: Surface,
    pub(crate) wallpaper: Surface,
    pub(crate) windows: Vec<Window>,
    pub(crate) next_z: u64,
    pub(crate) start_open: bool,
    pub(crate) start_scroll: i32,
    pub(crate) mouse: (i32, i32),
    pub(crate) mouse_down: bool,
    pub(crate) drag: Option<Drag>,
    pub st: State,
    pub uptime: f64,
    pub frames: u64,
    pub fps: f32,
    pub quit: bool,
    pub(crate) clock: String,
    pub(crate) date: String,
    fps_frames: u64,
    fps_accum: f64,
}

impl Shell {
    pub fn new(w: i32, h: i32) -> Self {
        let w = w.max(640);
        let h = h.max(400);
        let t = utc_now();
        let mut sh = Shell {
            surf: Surface::new(w, h, 0),
            wallpaper: wallpaper::build(w, h),
            windows: Vec::new(),
            next_z: 1,
            start_open: false,
            start_scroll: 0,
            mouse: (w / 2, h / 2),
            mouse_down: false,
            drag: None,
            st: State::new(),
            uptime: 0.0,
            frames: 0,
            fps: 0.0,
            quit: false,
            clock: format!("{:02}:{:02}:{:02}", t.hh, t.mm, t.ss),
            date: format!("{:04}-{:02}-{:02}", t.y, t.mon, t.day),
            fps_frames: 0,
            fps_accum: 0.0,
        };
        sh.st.snap.fps = 0.0;
        sh
    }

    pub fn size(&self) -> (i32, i32) {
        (self.surf.w, self.surf.h)
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        if w == self.surf.w && h == self.surf.h {
            return;
        }
        self.surf = Surface::new(w, h, 0);
        self.wallpaper = wallpaper::build(w, h);
        self.mouse.0 = self.mouse.0.min(w - 1);
        self.mouse.1 = self.mouse.1.min(h - 1);
        for win in self.windows.iter_mut() {
            win.r.x = win.r.x.min((w - 120).max(0));
            win.r.y = win.r.y.min((h - TASKBAR_H - 40).max(0));
            if win.max {
                win.r = Rect::new(0, 0, w, h - TASKBAR_H);
            }
        }
    }

    pub fn open(&mut self, app: App) {
        if let Some(i) = self.windows.iter().position(|w| w.app == app) {
            self.windows[i].min = false;
            self.focus(i);
            self.start_open = false;
            return;
        }
        self.st.open_prep(app);
        let (dw, dh) = app.size();
        let sw = self.surf.w;
        let sh = self.surf.h - TASKBAR_H;
        let w = dw.min(sw - 80).max(300);
        let h = dh.min(sh - 40).max(200);
        let n = self.windows.len() as i32;
        let x = ((sw - w) / 2 + n * 38).clamp(0, (sw - w).max(0));
        let y = ((sh - h) / 2 + n * 30).clamp(0, (sh - h).max(0));
        let r = Rect::new(x, y, w, h);
        self.next_z += 1;
        self.windows.push(Window {
            app,
            r,
            min: false,
            max: false,
            restore: r,
            z: self.next_z,
        });
        self.start_open = false;
        self.st.status = format!("Opened {}", app.title());
    }

    pub fn focus(&mut self, i: usize) {
        if i >= self.windows.len() {
            return;
        }
        self.next_z += 1;
        self.windows[i].z = self.next_z;
        self.windows[i].min = false;
    }

    pub(crate) fn zorder(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.windows.len()).collect();
        v.sort_by_key(|&i| self.windows[i].z);
        v
    }

    fn top_window(&self) -> Option<usize> {
        self.windows
            .iter()
            .enumerate()
            .filter(|(_, w)| !w.min)
            .max_by_key(|(_, w)| w.z)
            .map(|(i, _)| i)
    }

    fn window_at(&self, x: i32, y: i32) -> Option<usize> {
        self.windows
            .iter()
            .enumerate()
            .filter(|(_, w)| !w.min && w.r.contains(x, y))
            .max_by_key(|(_, w)| w.z)
            .map(|(i, _)| i)
    }

    pub fn event(&mut self, ev: Event) {
        match ev {
            Event::MouseMove(dx, dy) => {
                let nx = (self.mouse.0 + dx).clamp(0, self.surf.w - 1);
                let ny = (self.mouse.1 + dy).clamp(0, self.surf.h - 1);
                self.mouse = (nx, ny);
                self.drag_to(nx, ny);
            }
            Event::MouseAbs(x, y) => {
                let nx = if x >= 0 {
                    (x as i64 * self.surf.w as i64 / 32767).clamp(0, self.surf.w as i64 - 1) as i32
                } else {
                    self.mouse.0
                };
                let ny = if y >= 0 {
                    (y as i64 * self.surf.h as i64 / 32767).clamp(0, self.surf.h as i64 - 1) as i32
                } else {
                    self.mouse.1
                };
                self.mouse = (nx, ny);
                self.drag_to(nx, ny);
            }
            Event::MouseButton(down) => {
                if down {
                    self.press();
                } else {
                    self.mouse_down = false;
                    self.drag = None;
                }
            }
            Event::Wheel(d) => self.wheel(d),
            Event::Key(k, true) => self.key_press(k),
            Event::Key(_, false) => {}
        }
    }

    fn press(&mut self) {
        let (mx, my) = self.mouse;
        self.mouse_down = true;

        if self.start_open {
            let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
            if g.start.contains(mx, my) {
                self.start_open = false;
                return;
            }
            if let Some(app) = self.start_hit(mx, my) {
                self.open(app);
                return;
            }
            self.start_open = false;
        }

        if my >= self.surf.h - TASKBAR_H {
            self.taskbar_click(mx, my);
            return;
        }

        let Some(i) = self.window_at(mx, my) else {
            return;
        };
        self.focus(i);
        let w = self.windows[i];
        let cap_x = w.r.right() - 3 * 46;
        if my < w.r.y + TITLE_H && mx >= cap_x {
            let k = (mx - cap_x) / 46;
            match k {
                0 => {
                    self.windows[i].min = true;
                    self.drag = None;
                }
                1 => {
                    if w.max {
                        self.windows[i].r = w.restore;
                        self.windows[i].max = false;
                    } else {
                        self.windows[i].restore = w.r;
                        self.windows[i].r = Rect::new(0, 0, self.surf.w, self.surf.h - TASKBAR_H);
                        self.windows[i].max = true;
                    }
                }
                _ => {
                    self.windows.remove(i);
                    self.drag = None;
                }
            }
            return;
        }
        let e = edge_flags(&w.r, mx, my);
        if e != 0 {
            self.drag = Some(Drag::Resize { idx: i, edges: e, start: w.r, mx, my });
            return;
        }
        if my < w.r.y + TITLE_H {
            self.drag = Some(Drag::Move { idx: i, ox: mx - w.r.x, oy: my - w.r.y });
            return;
        }
        let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 1);
        if w.app == App::Paint {
            if let Some((lx, ly)) = app_click::paint_local(content, mx, my) {
                self.paint_at(i, lx, ly);
                self.drag = Some(Drag::Paint { idx: i });
                return;
            }
        }
        match app_click::click_app(w.app, content, &mut self.st, mx, my) {
            Action::Open(a) => self.open(a),
            Action::Quit => self.quit = true,
            Action::None => {}
        }
    }

    fn drag_to(&mut self, mx: i32, my: i32) {
        match self.drag {
            Some(Drag::Move { idx, ox, oy }) => {
                if idx >= self.windows.len() {
                    return;
                }
                let w = &mut self.windows[idx];
                if w.max {
                    return;
                }
                w.r.x = (mx - ox).clamp(-w.r.w + 120, self.surf.w - 120);
                w.r.y = (my - oy).clamp(0, self.surf.h - TASKBAR_H - 40);
            }
            Some(Drag::Resize { idx, edges, start, mx: sx, my: sy }) => {
                if idx >= self.windows.len() {
                    return;
                }
                let dx = mx - sx;
                let dy = my - sy;
                let mut r = start;
                if edges & 1 != 0 {
                    let right = start.right();
                    r.x = (start.x + dx).min(right - 280).max(0);
                    r.w = right - r.x;
                }
                if edges & 2 != 0 {
                    r.w = (start.w + dx).max(280).min(self.surf.w - start.x);
                }
                if edges & 4 != 0 {
                    let bottom = start.bottom();
                    r.y = (start.y + dy).min(bottom - 180).max(0);
                    r.h = bottom - r.y;
                }
                if edges & 8 != 0 {
                    r.h = (start.h + dy).max(180).min(self.surf.h - TASKBAR_H - start.y);
                }
                self.windows[idx].r = r;
                self.windows[idx].max = false;
            }
            Some(Drag::Paint { idx }) => {
                if idx >= self.windows.len() || !self.mouse_down {
                    return;
                }
                let w = self.windows[idx];
                let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 1);
                if let Some((lx, ly)) = app_click::paint_local(content, mx, my) {
                    self.paint_at(idx, lx, ly);
                }
            }
            None => {}
        }
    }

    fn paint_at(&mut self, _idx: usize, lx: i32, ly: i32) {
        let c = self.st.paint_color;
        for dy in -3..=3 {
            for dx in -3..=3 {
                if dx * dx + dy * dy <= 9 {
                    let x = lx + dx;
                    let y = ly + dy;
                    if x >= 0 && y >= 0 && x < self.st.paint.w && y < self.st.paint.h {
                        self.st.paint.px[(y * self.st.paint.w + x) as usize] = c;
                    }
                }
            }
        }
    }

    fn wheel(&mut self, d: i32) {
        if self.start_open {
            let mr = menu_rect(self.surf.w, self.surf.h);
            let max = ((ALL_APPS.len() as i32 + 3) / 4 - menu_rows(mr)).max(0);
            self.start_scroll = (self.start_scroll - d).clamp(0, max);
            return;
        }
        if let Some(i) = self.window_at(self.mouse.0, self.mouse.1) {
            if self.windows[i].app == App::Files {
                let n = self.st.files.entries.len() as i32;
                let vis = (self.surf.h / 24).max(1);
                self.st.files.scroll = (self.st.files.scroll - d).clamp(0, (n - vis).max(0));
            }
        }
    }

    fn taskbar_click(&mut self, mx: i32, my: i32) {
        let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
        if g.start.contains(mx, my) {
            self.start_open = !self.start_open;
            self.start_scroll = 0;
            return;
        }
        if g.search.contains(mx, my) {
            self.start_open = true;
            self.start_scroll = 0;
            return;
        }
        for (r, app) in &g.pinned {
            if r.contains(mx, my) {
                self.open(*app);
                return;
            }
        }
        for (r, i) in &g.open {
            if r.contains(mx, my) {
                if self.windows[*i].min {
                    self.windows[*i].min = false;
                    self.focus(*i);
                } else if self.top_window() == Some(*i) && !self.start_open {
                    self.windows[*i].min = true;
                } else {
                    self.focus(*i);
                }
                return;
            }
        }
        if g.clock.contains(mx, my) {
            self.open(App::Clock);
        } else if g.sound.contains(mx, my) {
            self.open(App::Sound);
        } else if g.net.contains(mx, my) {
            self.open(App::Network);
        }
    }

    fn key_press(&mut self, k: Key) {
        if k == Key::Escape {
            self.start_open = !self.start_open;
            return;
        }
        let Some(i) = self.top_window() else {
            return;
        };
        let app = self.windows[i].app;
        match app {
            App::Terminal => match k {
                Key::Char(c) => self.st.term_input.push(c),
                Key::Space => self.st.term_input.push(' '),
                Key::Backspace => {
                    self.st.term_input.pop();
                }
                Key::Enter => self.st.terminal_exec(),
                _ => {}
            },
            App::Notes | App::Editor | App::Notepad => match k {
                Key::Char(c) => self.st.notes.push(c),
                Key::Space => self.st.notes.push(' '),
                Key::Enter => self.st.notes.push('\n'),
                Key::Tab => self.st.notes.push_str("    "),
                Key::Backspace => {
                    self.st.notes.pop();
                }
                _ => {}
            },
            App::Todo => match k {
                Key::Char(c) => self.st.todo_input.push(c),
                Key::Space => self.st.todo_input.push(' '),
                Key::Backspace => {
                    self.st.todo_input.pop();
                }
                Key::Enter => self.st.todo_add(),
                _ => {}
            },
            App::Calculator => match k {
                Key::Char(c) if c.is_ascii_digit() => self.st.calc.digit(c),
                Key::Char('.') => self.st.calc.dot(),
                Key::Char(op @ ('+' | '-' | '*' | '/')) => self.st.calc.operator(op),
                Key::Enter => self.st.calc.equals(),
                Key::Backspace => self.st.calc.back(),
                Key::Escape => self.st.calc.clear(),
                _ => {}
            },
            App::Files => match k {
                Key::Down => {
                    if self.st.files.sel + 1 < self.st.files.entries.len() {
                        self.st.files.sel += 1;
                    }
                }
                Key::Up => {
                    self.st.files.sel = self.st.files.sel.saturating_sub(1);
                }
                Key::Enter => self.st.files.activate(self.st.files.sel),
                _ => {}
            },
            App::Games => {
                if let Key::Char(c) = k {
                    if let Some(d) = c.to_digit(10) {
                        if d >= 1 && d <= 9 {
                            self.st.ttt_click(d as usize - 1);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn start_hit(&self, x: i32, y: i32) -> Option<App> {
        let mr = menu_rect(self.surf.w, self.surf.h);
        if !mr.contains(x, y) {
            return None;
        }
        let footer = Rect::new(mr.right() - 128, mr.bottom() - 42, 112, 28);
        if footer.contains(x, y) {
            return Some(App::Shutdown);
        }
        for i in 0..ALL_APPS.len() as i32 {
            let row = i / 4 - self.start_scroll;
            if row < 0 || row >= menu_rows(mr) {
                continue;
            }
            let c = menu_cell(mr, i, self.start_scroll);
            if c.contains(x, y) {
                return Some(ALL_APPS[i as usize]);
            }
        }
        None
    }

    pub fn tick(&mut self, dt: f64) {
        self.uptime += dt;
        self.frames += 1;
        self.fps_frames += 1;
        self.fps_accum += dt;
        if self.fps_accum >= 0.5 {
            self.fps = (self.fps_frames as f64 / self.fps_accum) as f32;
            self.fps_frames = 0;
            self.fps_accum = 0.0;
        }
        self.st.snap.fps = self.fps;
        self.st.snap.frames = self.frames;
        self.st.snap.uptime = self.uptime;
        self.st.snap.windows = self.windows.iter().map(|w| (w.app, w.min)).collect();
        self.st.stopwatch.tick(dt);
        let t = utc_now();
        self.clock = format!("{:02}:{:02}:{:02}", t.hh, t.mm, t.ss);
        self.date = format!("{:04}-{:02}-{:02}", t.y, t.mon, t.day);
    }

    pub fn set_backend(&mut self, b: &str) {
        self.st.backend = b.to_string();
    }
}

fn edge_flags(r: &Rect, x: i32, y: i32) -> u8 {
    let mut e = 0;
    if x < r.x + RESIZE {
        e |= 1;
    }
    if x > r.right() - RESIZE {
        e |= 2;
    }
    if y < r.y + RESIZE {
        e |= 4;
    }
    if y > r.bottom() - RESIZE {
        e |= 8;
    }
    e
}

pub(crate) struct TaskbarGeom {
    pub start: Rect,
    pub search: Rect,
    pub pinned: Vec<(Rect, App)>,
    pub open: Vec<(Rect, usize)>,
    pub clock: Rect,
    pub sound: Rect,
    pub net: Rect,
}

pub(crate) fn taskbar_geom(sw: i32, sh: i32, windows: &[Window]) -> TaskbarGeom {
    let y = sh - TASKBAR_H;
    let pinned_apps = [App::Terminal, App::Files, App::Settings, App::Browser];
    let open_w = windows.len() as i32 * 44;
    let total = 44 + 8 + 150 + 12 + pinned_apps.len() as i32 * 44
        + if windows.is_empty() { 0 } else { 8 + open_w };
    let mut x = (sw - total) / 2;
    let start = Rect::new(x, y + 6, 44, 36);
    x += 52;
    let search = Rect::new(x, y + 8, 150, 32);
    x += 162;
    let mut pinned = Vec::new();
    for a in pinned_apps {
        pinned.push((Rect::new(x, y + 6, 36, 36), a));
        x += 44;
    }
    let mut open = Vec::new();
    if !windows.is_empty() {
        x += 8;
        for i in 0..windows.len() {
            open.push((Rect::new(x, y + 6, 40, 36), i));
            x += 44;
        }
    }
    TaskbarGeom {
        start,
        search,
        pinned,
        open,
        clock: Rect::new(sw - 196, y + 6, 108, 36),
        sound: Rect::new(sw - 66, y + 12, 22, 24),
        net: Rect::new(sw - 38, y + 12, 22, 24),
    }
}

pub(crate) fn menu_rect(sw: i32, sh: i32) -> Rect {
    let w = MENU_W.min(sw - 60);
    let h = 560.min(sh - TASKBAR_H - 32);
    let x = (sw - w) / 2;
    let y = sh - TASKBAR_H - 8 - h;
    Rect::new(x, y, w, h)
}

pub(crate) fn menu_rows(mr: Rect) -> i32 {
    ((mr.h - 96 - 52) / CELL_H).max(1)
}

pub(crate) fn menu_cell(mr: Rect, index: i32, scroll: i32) -> Rect {
    let pad = 12;
    let cw = (mr.w - pad * 2) / 4;
    let row = index / 4 - scroll;
    let col = index % 4;
    Rect::new(mr.x + pad + col * cw, mr.y + 92 + row * CELL_H, cw - 4, CELL_H - 4)
}
