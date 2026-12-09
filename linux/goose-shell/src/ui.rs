//! Goose Shell core: window manager, taskbar/start geometry, input handling.

use crate::app_click::{self, Action};
use crate::input::{Event, Key};
use crate::state::{utc_now, App, State, ALL_APPS};
use crate::surface::{Rect, Surface};
use crate::wallpaper;

pub const TASKBAR_H: i32 = 64;
pub const TITLE_H: i32 = 34;
const RESIZE: i32 = 8;
const MENU_W: i32 = 640;
const CELL_H: i32 = 92;
const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn short_date(t: &crate::state::TimeParts) -> String {
    format!(
        "{:.3}, {} {}",
        t.wday_name,
        MONTH_SHORT[(t.mon as usize).saturating_sub(1).min(11)],
        t.day
    )
}

/// Full-screen session state: startup, lock, desktop, power transitions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Preloader,
    Boot,
    Lock,
    Desktop,
    Shutdown,
    Restart,
}

#[derive(Clone, Copy)]
pub struct Window {
    pub app: App,
    pub r: Rect,
    pub min: bool,
    pub max: bool,
    pub restore: Rect,
    pub z: u64,
    pub anim: f32,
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
    /// Reused offscreen buffer for window content (no per-frame allocation).
    pub(crate) scratch: Surface,
    /// Set when something changed; the main loop skips draw/present when clear.
    pub needs_draw: bool,
    /// Region that changed without a full redraw (present only these rows).
    pub present_region: Option<Rect>,
    /// Pointer position at the start of a burst of motion events.
    pointer_from: Option<(i32, i32)>,
    /// Start-menu open tween (0 = closed, 1 = fully open).
    pub start_anim: f32,
    /// Per-dock-item hover tween (pinned items first, then open windows).
    pub dock_anims: Vec<f32>,
    /// True once the whole surface has been painted at least once.
    pub painted: bool,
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
    pub phase: Phase,
    pub phase_t: f64,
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
            scratch: Surface::new(1, 1, 0),
            needs_draw: true,
            present_region: None,
            pointer_from: None,
            start_anim: 0.0,
            dock_anims: Vec::new(),
            painted: false,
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
            phase: Phase::Preloader,
            phase_t: 0.0,
            clock: format!("{:02}:{:02}:{:02}", t.hh, t.mm, t.ss),
            date: short_date(&t),
            fps_frames: 0,
            fps_accum: 0.0,
        };
        sh.st.snap.fps = 0.0;
        sh
    }

    pub fn size(&self) -> (i32, i32) {
        (self.surf.w, self.surf.h)
    }

    pub fn set_phase(&mut self, p: Phase) {
        self.phase = p;
        self.phase_t = 0.0;
        self.needs_draw = true;
        if p == Phase::Desktop {
            self.start_open = false;
        }
    }

    /// Startup/lock/power screens: advance on click or key. Returns true when
    /// the event was consumed by a non-desktop phase.
    fn phase_event(&mut self, pressed: bool) -> bool {
        if !pressed {
            return self.phase != Phase::Desktop;
        }
        match self.phase {
            Phase::Preloader => self.set_phase(Phase::Boot),
            Phase::Boot => self.set_phase(Phase::Lock),
            Phase::Lock => {
                self.st.audio.chime();
                self.set_phase(Phase::Desktop);
            }
            Phase::Shutdown => {
                if self.phase_t > 0.8 {
                    self.set_phase(Phase::Restart);
                }
            }
            Phase::Restart => {
                if self.phase_t > 0.8 {
                    self.set_phase(Phase::Boot);
                }
            }
            Phase::Desktop => return false,
        }
        true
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
            anim: 0.0,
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
        // Pointer motion is coalesced by flush_pointer(); other events need a
        // full redraw.
        if !matches!(ev, Event::MouseMove(_, _) | Event::MouseAbs(_, _)) {
            self.needs_draw = true;
        }
        if self.phase != Phase::Desktop {
            match ev {
                Event::MouseButton(down) => {
                    self.phase_event(down);
                }
                Event::Key(_, true) => {
                    self.phase_event(true);
                }
                Event::MouseMove(dx, dy) => {
                    self.mouse.0 = (self.mouse.0 + dx).clamp(0, self.surf.w - 1);
                    self.mouse.1 = (self.mouse.1 + dy).clamp(0, self.surf.h - 1);
                }
                Event::MouseAbs(x, y) => {
                    if x >= 0 {
                        self.mouse.0 = (x as i64 * self.surf.w as i64 / 32767) as i32;
                    }
                    if y >= 0 {
                        self.mouse.1 = (y as i64 * self.surf.h as i64 / 32767) as i32;
                    }
                }
                _ => {}
            }
            return;
        }
        match ev {
            Event::MouseMove(dx, dy) => {
                let nx = (self.mouse.0 + dx).clamp(0, self.surf.w - 1);
                let ny = (self.mouse.1 + dy).clamp(0, self.surf.h - 1);
                self.pointer_move(nx, ny);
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
                self.pointer_move(nx, ny);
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
            let mr = menu_rect(self.surf.w, self.surf.h);
            let (restart, shutdown) = start_power(mr);
            if restart.contains(mx, my) {
                self.set_phase(Phase::Restart);
                return;
            }
            if shutdown.contains(mx, my) {
                self.set_phase(Phase::Shutdown);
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
                    // Fix stale drag indices after removal.
                    if let Some(d) = self.drag {
                        self.drag = match d {
                            Drag::Move { idx, .. } if idx == i => None,
                            Drag::Move { idx, ox, oy } if idx > i => Some(Drag::Move { idx: idx - 1, ox, oy }),
                            Drag::Resize { idx, .. } if idx == i => None,
                            Drag::Resize { idx, edges, start, mx, my } if idx > i => {
                                Some(Drag::Resize { idx: idx - 1, edges, start, mx, my })
                            }
                            Drag::Paint { idx } if idx == i => None,
                            Drag::Paint { idx } if idx > i => Some(Drag::Paint { idx: idx - 1 }),
                            other => Some(other),
                        };
                    }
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
        let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 2);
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
            Action::Reboot => self.set_phase(Phase::Restart),
            Action::PowerOff => self.set_phase(Phase::Shutdown),
            Action::None => {}
        }
    }

    /// Move the pointer. Repainting is deferred so a burst of motion events
    /// costs a single repaint (see `flush_pointer`).
    fn pointer_move(&mut self, nx: i32, ny: i32) {
        let old = self.mouse;
        self.mouse = (nx, ny);
        if self.drag.is_some() || !self.painted || self.phase != Phase::Desktop {
            // A burst of motion events inside a frame costs one `drag_to` per
            // rendered frame, not one per raw input event. This keeps window
            // move/resize responsive at high FPS and low lag.
            self.needs_draw = true;
            self.pointer_from = None;
            return;
        }
        if self.pointer_from.is_none() {
            self.pointer_from = Some(old);
        }
    }

    /// Repaint once for all pointer motion accumulated since the last frame.
    pub fn flush_pointer(&mut self) {
        if self.drag.is_some() {
            let (mx, my) = self.mouse;
            self.drag_to(mx, my); // once per rendered frame
            self.pointer_from = None;
            return;
        }
        let Some(from) = self.pointer_from.take() else { return };
        if self.needs_draw {
            return; // a full redraw covers it
        }
        self.repaint_pointer(from, self.mouse);
    }

    /// Bounding box of the software cursor at `p`.
    pub fn cursor_rect(p: (i32, i32)) -> Rect {
        Rect::new(p.0, p.1, 15, 21)
    }

    /// Repaint the regions that can differ after moving the pointer:
    /// the old/new cursor boxes and any hovered surface.
    fn repaint_pointer(&mut self, old: (i32, i32), new: (i32, i32)) {
        let mut regions: Vec<Rect> = Vec::new();
        // Always repaint old + new cursor boxes.
        regions.push(self.expand_glass(Self::cursor_rect(old)));
        regions.push(self.expand_glass(Self::cursor_rect(new)));
        // Don't render the same hovered surface twice per frame.
        let hr_old = self.hover_region(old);
        let hr_new = self.hover_region(new);
        if hr_old.w > 0 && hr_old.h > 0 {
            regions.push(self.expand_glass(hr_old));
        }
        if hr_new.w > 0 && hr_new.h > 0 && hr_new != hr_old {
            regions.push(self.expand_glass(hr_new));
        }
        // exact-duplicate removal
        let mut dedup: Vec<Rect> = Vec::with_capacity(regions.len());
        for r in regions {
            if !dedup.contains(&r) { dedup.push(r); }
        }
        let regions = dedup;
        let mut union: Option<Rect> = None;
        for r in regions {
            self.draw_desktop_region(r);
            union = Some(match union {
                None => r,
                Some(u) => u.union(&r),
            });
        }
        let (mx, my) = self.mouse;
        crate::widgets::cursor(&mut self.surf, mx, my);
        if let Some(u) = union {
            self.present_region = Some(match self.present_region {
                None => u,
                Some(p) => p.union(&u),
            });
        }
    }

    /// Expand a region overlapping a glass panel to the whole panel: the
    /// backdrop blur must be computed over the full panel to match.
    fn expand_glass(&self, r: Rect) -> Rect {
        let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
        if r.intersect(&g.bar).is_some() {
            return g.bar;
        }
        if self.start_open {
            let mr = menu_rect(self.surf.w, self.surf.h);
            if r.intersect(&mr).is_some() {
                return mr;
            }
        }
        r
    }

    /// The surface whose appearance depends on the pointer being at `p`.
    fn hover_region(&self, p: (i32, i32)) -> Rect {
        let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
        if g.bar.contains(p.0, p.1) {
            return g.bar;
        }
        if self.start_open {
            let mr = menu_rect(self.surf.w, self.surf.h);
            if mr.contains(p.0, p.1) {
                return mr;
            }
        }
        for w in &self.windows {
            if !w.min && w.r.contains(p.0, p.1) {
                return w.r;
            }
        }
        Rect::new(0, 0, 0, 0)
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
                let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 2);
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
                let w = self.windows[i].r;
                let content = Rect::new(0, 0, (w.w - 2).max(1), (w.h - TITLE_H - 2).max(1));
                let list = crate::app_layout::files_list(content);
                let vis = (list.h / crate::app_layout::FILES_ROW).max(1);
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
        if self.start_open {
            match k {
                Key::Escape => { self.start_open = false; self.st.search_query.clear(); }
                Key::Backspace => { self.st.search_query.pop(); self.start_scroll = 0; }
                Key::Enter => {
                    let q = self.st.search_query.to_lowercase();
                    let app = ALL_APPS.iter().copied().find(|a| {
                        a.title().to_lowercase().contains(&q) || a.desc().to_lowercase().contains(&q)
                    });
                    if let Some(a) = app { self.open(a); }
                    self.st.search_query.clear();
                    self.start_scroll = 0;
                    self.start_open = false;
                }
                Key::Char(c) => { self.st.search_query.push(c); self.start_scroll = 0; }
                Key::Space => { self.st.search_query.push(' '); self.start_scroll = 0; }
                _ => {}
            }
            return;
        }
        if k == Key::Escape {
            self.start_open = true;
            return;
        }
        let Some(i) = self.top_window() else {
            return;
        };
        let app = self.windows[i].app;
        match app {
            App::Terminal | App::Console2 => match k {
                Key::Char(c) => self.st.term_input.push(c),
                Key::Space => self.st.term_input.push(' '),
                Key::Backspace => {
                    self.st.term_input.pop();
                }
                Key::Enter => self.st.terminal_exec(),
                _ => {}
            },
            App::Notes | App::Notes2 | App::Editor | App::Notepad => match k {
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
            App::UnitConverter => match k {
                Key::Char(c) if c.is_ascii_digit() => self.st.unit_input.push(c),
                Key::Char('.') if !self.st.unit_input.contains('.') => self.st.unit_input.push('.'),
                Key::Char('-') if self.st.unit_input.is_empty() => self.st.unit_input.push('-'),
                Key::Space => {}
                Key::Backspace => { self.st.unit_input.pop(); }
                _ => {}
            },
            App::RockPaperScissors => match k {
                Key::Char('1') => self.st.rps.choose(0),
                Key::Char('2') => self.st.rps.choose(1),
                Key::Char('3') => self.st.rps.choose(2),
                _ => {}
            },
            App::PasswordGen => match k {
                Key::Enter | Key::Space => { self.st.password = crate::state::random_password(16); }
                _ => {}
            },
            App::Timer => match k {
                Key::Enter | Key::Space => self.st.timer.toggle(),
                Key::Backspace => self.st.timer.reset(),
                Key::Up => self.st.timer.add_minute(),
                Key::Down => self.st.timer.sub_minute(),
                _ => {}
            },
            App::Files => match k {
                Key::Down => {
                    if self.st.files.sel + 1 < self.st.files.entries.len() {
                        self.st.files.sel += 1;
                        self.sync_files_scroll(i);
                    }
                }
                Key::Up => {
                    self.st.files.sel = self.st.files.sel.saturating_sub(1);
                    self.sync_files_scroll(i);
                }
                Key::Enter => self.st.files.activate(self.st.files.sel),
                _ => {}
            },
            App::Browser => match k {
                Key::Char(c) => self.st.browser.url.push(c),
                Key::Space => self.st.browser.url.push(' '),
                Key::Backspace => { self.st.browser.url.pop(); }
                Key::Enter => {
                    let url = self.st.browser.url.trim().to_string();
                    let url = if url.contains("://") || url.starts_with("localhost") {
                        url
                    } else if url.contains('.') && !url.contains(' ') {
                        format!("https://{url}")
                    } else {
                        format!("https://duckduckgo.com/html/?q={}", url.replace(' ', "+"))
                    };
                    self.st.browser.fetch(&url);
                }
                Key::Down => { self.st.browser.scroll = self.st.browser.scroll.saturating_add(3); }
                Key::Up => { self.st.browser.scroll = self.st.browser.scroll.saturating_sub(3); }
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
            App::Snake => match k {
                Key::Left => self.st.snake.turn(-1, 0),
                Key::Right => self.st.snake.turn(1, 0),
                Key::Up => self.st.snake.turn(0, -1),
                Key::Down => self.st.snake.turn(0, 1),
                Key::Enter => self.st.snake.reset(),
                _ => {}
            },
            App::Mail => match k {
                Key::Down => self.st.mail_sel = (self.st.mail_sel + 1).min(4),
                Key::Up => self.st.mail_sel = self.st.mail_sel.saturating_sub(1),
                _ => {}
            },
            App::G2048 => match k {
                Key::Left => self.st.g2048.slide(-1, 0),
                Key::Right => self.st.g2048.slide(1, 0),
                Key::Up => self.st.g2048.slide(0, -1),
                Key::Down => self.st.g2048.slide(0, 1),
                Key::Enter if self.st.g2048.over => self.st.g2048.reset(),
                _ => {}
            },
            App::Tetris => match k {
                Key::Left => self.st.tetris.move_by(-1, 0),
                Key::Right => self.st.tetris.move_by(1, 0),
                Key::Down => self.st.tetris.move_by(0, 1),
                Key::Up => self.st.tetris.rotate(),
                Key::Space => self.st.tetris.hard_drop(),
                Key::Enter if !self.st.tetris.alive => self.st.tetris.reset(),
                _ => {}
            },
            App::Typing => match k {
                Key::Char(c) => self.st.typing.push(c),
                Key::Space => self.st.typing.push(' '),
                Key::Backspace => self.st.typing.back(),
                Key::Enter => self.st.typing.reset(),
                _ => {}
            },
            App::Puzzle15 => match k {
                Key::Left => self.st.puzzle.slide(-1, 0),
                Key::Right => self.st.puzzle.slide(1, 0),
                Key::Up => self.st.puzzle.slide(0, -1),
                Key::Down => self.st.puzzle.slide(0, 1),
                _ => {}
            },
            App::Simon => {
                if let Key::Char(c) = k {
                    if let Some(d) = c.to_digit(10) {
                        if (1..=4).contains(&d) {
                            if let Some(t) = self.st.simon.press(d as usize - 1) {
                                self.st.audio.tone(t, 200);
                            }
                        }
                    }
                }
            }
            App::Metronome => match k {
                Key::Space => {
                    self.st.metronome.running = !self.st.metronome.running;
                    self.st.metronome.acc = 0.0;
                }
                Key::Up => self.st.metronome.bpm = (self.st.metronome.bpm + 5).min(300),
                Key::Down => self.st.metronome.bpm = self.st.metronome.bpm.saturating_sub(5).max(30),
                _ => {}
            },
            App::Music if k == Key::Enter => self.st.toggle_music(),
            App::Camera if k == Key::Enter => self.st.snap_camera(),
            _ => {}
        }
    }

    fn sync_files_scroll(&mut self, i: usize) {
        if i >= self.windows.len() { return; }
        let w = self.windows[i].r;
        let content = Rect::new(0, 0, (w.w - 2).max(1), (w.h - TITLE_H - 2).max(1));
        let list = crate::app_layout::files_list(content);
        let visible = (list.h / crate::app_layout::FILES_ROW).max(1);
        let total = self.st.files.entries.len() as i32;
        let sel = self.st.files.sel as i32;
        let mut scroll = self.st.files.scroll;
        if sel < scroll { scroll = sel; }
        if sel >= scroll + visible { scroll = sel - visible + 1; }
        let max = (total - visible).max(0);
        self.st.files.scroll = scroll.clamp(0, max);
    }

    fn filtered_apps(&self) -> Vec<App> {
        let q = self.st.search_query.trim().to_lowercase();
        if q.is_empty() { return ALL_APPS.to_vec(); }
        ALL_APPS.iter().copied().filter(|a| {
            a.title().to_lowercase().contains(&q) || a.desc().to_lowercase().contains(&q)
        }).collect()
    }

    fn start_hit(&self, x: i32, y: i32) -> Option<App> {
        let mr = menu_rect(self.surf.w, self.surf.h);
        if !mr.contains(x, y) {
            return None;
        }
        let apps = self.filtered_apps();
        for i in 0..apps.len() as i32 {
            let row = i / 4 - self.start_scroll;
            if row < 0 || row >= menu_rows(mr) {
                continue;
            }
            let c = menu_cell(mr, i, self.start_scroll);
            if c.contains(x, y) {
                return Some(apps[i as usize]);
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
        self.st.timer.tick(dt);
        // per-window open tween
        let mut win_animating = false;
        for w in self.windows.iter_mut() {
            if w.anim < 1.0 {
                w.anim += (1.0 - w.anim) * (dt as f32 * 14.0).min(1.0);
                if 1.0 - w.anim < 0.005 { w.anim = 1.0; }
                else { win_animating = true; }
            }
        }
        if win_animating { self.needs_draw = true; }
        // Network app refreshes interface/counters/status without spamming I/O every frame.
        if self.windows.iter().any(|w| w.app == App::Network && !w.min) && self.frames % 30 == 0 {
            self.needs_draw = true;
        }

        // Snake only advances while its window is visible.
        if self.windows.iter().any(|w| w.app == App::Snake && !w.min) {
            self.st.snake.acc += dt;
            while self.st.snake.acc >= 0.14 {
                self.st.snake.acc -= 0.14;
                self.st.snake.step();
            }
        }

        // Tetris gravity.
        if self.windows.iter().any(|w| w.app == App::Tetris && !w.min) {
            self.st.tetris.acc += dt;
            while self.st.tetris.acc >= 0.45 {
                self.st.tetris.acc -= 0.45;
                self.st.tetris.step();
            }
        }

        // Breakout: paddle follows the mouse, ball on a fixed timestep.
        if let Some(w) = self.windows.iter().find(|w| w.app == App::Breakout && !w.min) {
            let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 2);
            let f = crate::app_layout::breakout_field(content);
            if f.w > 0 {
                let sx = f.w as f32 / 1000.0;
                self.st.breakout.paddle =
                    (((self.mouse.0 - f.x) as f32 / sx) as i32).clamp(90, 910);
            }
            self.st.breakout.acc += dt;
            while self.st.breakout.acc >= 0.010 {
                self.st.breakout.acc -= 0.010;
                self.st.breakout.step();
            }
        }

        // Whack: mole lifetime.
        if self.windows.iter().any(|w| w.app == App::Whack && !w.min) {
            self.st.whack.tick(dt);
        }

        // Typing timer.
        if self.windows.iter().any(|w| w.app == App::Typing && !w.min) {
            self.st.typing.tick(dt);
        }

        // Simon sequence playback.
        if self.windows.iter().any(|w| w.app == App::Simon && !w.min) {
            self.st.simon.tick(dt);
        }

        // Metronome beats.
        if self.windows.iter().any(|w| w.app == App::Metronome && !w.min) {
            if let Some(t) = self.st.metronome.step(dt) {
                self.st.audio.tone(t, 60);
            }
        }

        // Pong: the  player paddle follows the mouse, the ball advances on a
        // fixed timestep while the window is visible.
        if let Some(w) = self.windows.iter().find(|w| w.app == App::Pong && !w.min) {
            let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 2);
            let f = crate::app_layout::pong_field(content);
            if f.h > 0 {
                let py = (self.mouse.1 - f.y) as f32 / f.h as f32 * 600.0;
                self.st.pong.p1 = (py as i32).clamp(60, 540);
            }
            self.st.pong.acc += dt;
            while self.st.pong.acc >= 0.016 {
                self.st.pong.acc -= 0.016;
                self.st.pong.step();
            }
        }

        // Session transitions: startup -> lock -> desktop, power screens.
        self.phase_t += dt;
        match self.phase {
            Phase::Preloader if self.phase_t > 1.35 => self.set_phase(Phase::Boot),
            Phase::Boot if self.phase_t > 3.0 => self.set_phase(Phase::Lock),
            Phase::Restart if self.phase_t > 2.4 => self.set_phase(Phase::Boot),
            _ => {}
        }

        // ---- smooth UI tweens -------------------------------------------
        // Start menu slides/fades in and out.
        let target = if self.start_open { 1.0 } else { 0.0 };
        self.start_anim += (target - self.start_anim) * (dt as f32 * 18.0).min(1.0);
        if (target - self.start_anim).abs() < 0.005 {
            self.start_anim = target;
        } else {
            self.needs_draw = true;
        }
        // Dock icons grow under the pointer.
        let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
        let items: Vec<Rect> = g
            .pinned
            .iter()
            .map(|(r, _)| *r)
            .chain(g.open.iter().map(|(r, _)| *r))
            .collect();
        if self.dock_anims.len() != items.len() {
            self.dock_anims.resize(items.len(), 0.0);
        }
        for (i, r) in items.iter().enumerate() {
            let want = if r.contains(self.mouse.0, self.mouse.1) { 1.0 } else { 0.0 };
            let a = &mut self.dock_anims[i];
            *a += (want - *a) * (dt as f32 * 16.0).min(1.0);
            if (want - *a).abs() < 0.005 {
                *a = want;
            } else {
                self.needs_draw = true;
            }
        }

        // Redraw only when something actually changes. Full-screen phases and
        // a few live apps animate continuously; otherwise a once-per-second
        // clock update is enough (huge CPU win in VMs).
        if self.phase != Phase::Desktop {
            self.needs_draw = true;
        } else if self.animating() {
            self.needs_draw = true;
        }

        let t = utc_now();
        let clock = format!("{:02}:{:02}:{:02}", t.hh, t.mm, t.ss);
        if clock != self.clock {
            self.clock = clock;
            self.date = short_date(&t);
            self.needs_draw = true;
        }
    }

    pub fn set_backend(&mut self, b: &str) {
        self.st.backend = b.to_string();
    }

    /// True while a visible surface animates and needs continuous redraws.
    fn animating(&self) -> bool {
        let visible = |app: App| self.windows.iter().any(|w| w.app == app && !w.min);
        self.st.media_playing
            || self.st.stopwatch.running
            || self.st.timer.running
            || (visible(App::Typing) && self.st.typing.started && !self.st.typing.done())
            || (visible(App::Simon) && self.st.simon.alive && !self.st.simon.playing)
            || (visible(App::Metronome) && self.st.metronome.running)
            || self.windows.iter().any(|w| {
                !w.min
                    && matches!(
                        w.app,
                        App::Snake
                            | App::Pong
                            | App::Tetris
                            | App::Breakout
                            | App::Whack
                            | App::Music
                            | App::Media
                            | App::Stopwatch
                            | App::Terminal
                            | App::Console2
                    )
            })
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
    pub bar: Rect,
    pub start: Rect,
    pub search: Rect,
    pub pinned: Vec<(Rect, App)>,
    pub open: Vec<(Rect, usize)>,
    pub clock: Rect,
    pub sound: Rect,
    pub net: Rect,
}

/// Floating acrylic bar: Windows-11 taskbar content in a macOS-style dock pill.
pub(crate) fn taskbar_geom(sw: i32, sh: i32, windows: &[Window]) -> TaskbarGeom {
    let bar = Rect::new(10, sh - TASKBAR_H + 8, sw - 20, 48);
    let y = bar.y;
    let pinned_apps = [App::Terminal, App::Files, App::Browser, App::Settings, App::Music];
    let mut x = bar.x + 8;
    let start = Rect::new(x, y + 6, 40, 36);
    x += 48;
    let search = Rect::new(x, y + 8, 140, 32);
    x += 152;
    let mut pinned = Vec::new();
    for a in pinned_apps {
        pinned.push((Rect::new(x, y + 6, 36, 36), a));
        x += 42;
    }
    let mut open = Vec::new();
    if !windows.is_empty() {
        x += 6;
        for i in 0..windows.len() {
            open.push((Rect::new(x, y + 6, 36, 36), i));
            x += 40;
        }
    }
    TaskbarGeom {
        bar,
        start,
        search,
        pinned,
        open,
        clock: Rect::new(bar.right() - 186, y + 4, 104, 40),
        sound: Rect::new(bar.right() - 70, y + 12, 22, 24),
        net: Rect::new(bar.right() - 42, y + 12, 22, 24),
    }
}

/// Restart / shut-down buttons in the Start menu header (right side).
pub(crate) fn start_power(mr: Rect) -> (Rect, Rect) {
    let size = 30;
    let y = mr.y + 14;
    let shut = Rect::new(mr.right() - 16 - size, y, size, size);
    let restart = Rect::new(shut.x - 8 - size, y, size, size);
    (restart, shut)
}

pub(crate) fn menu_rect(sw: i32, sh: i32) -> Rect {
    let w = MENU_W.min(sw - 60);
    let h = 560.min(sh - TASKBAR_H - 32);
    let x = (sw - w) / 2;
    let y = sh - TASKBAR_H - 8 - h;
    Rect::new(x, y, w, h)
}

/// Vertical offset of the app grid inside the Start menu (below the label).
pub(crate) const MENU_GRID_TOP: i32 = 116;

pub(crate) fn menu_rows(mr: Rect) -> i32 {
    ((mr.h - MENU_GRID_TOP - 52) / CELL_H).max(1)
}

pub(crate) fn menu_cell(mr: Rect, index: i32, scroll: i32) -> Rect {
    let pad = 12;
    let cw = (mr.w - pad * 2) / 4;
    let row = index / 4 - scroll;
    let col = index % 4;
    Rect::new(mr.x + pad + col * cw, mr.y + MENU_GRID_TOP + row * CELL_H, cw - 4, CELL_H - 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_menu_search_filters_and_opens_app() {
        let mut s = Shell::new(1280, 720);
        s.phase = Phase::Desktop;
        s.start_open = true;
        for c in "calc".chars() { s.event(Event::Key(Key::Char(c), true)); }
        let results = s.filtered_apps();
        assert!(results.contains(&App::Calculator));
        assert!(!results.contains(&App::Terminal));
        assert_eq!(s.st.search_query, "calc");
        s.event(Event::Key(Key::Enter, true));
        assert!(!s.start_open);
        assert!(s.st.search_query.is_empty());
        assert!(s.windows.iter().any(|w| w.app == App::Calculator && !w.min));
    }

    /// A clipped, region-only repaint must be pixel-identical to a full draw.
    #[test]
    fn pointer_repaint_matches_full_redraw() {
        let mut a = Shell::new(640, 400);
        a.mouse = (10, 10);
        a.draw();
        a.painted = true;
        // move across the desktop, then over the taskbar
        a.pointer_move(200, 150);
        a.flush_pointer();
        a.pointer_move(300, 360);
        a.flush_pointer();

        let mut b = Shell::new(640, 400);
        b.mouse = (300, 360);
        b.draw();
        assert_eq!(a.surf.px, b.surf.px);
    }
}
