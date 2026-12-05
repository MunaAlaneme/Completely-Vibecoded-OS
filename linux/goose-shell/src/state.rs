//! Shared shell state: app catalog, per-app state, date/time helpers.

use crate::font::{self, Size};
use crate::surface::Surface;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum App {
    Terminal,
    Files,
    Browser,
    Sound,
    Network,
    Settings,
    Calculator,
    Notes,
    Notes2,
    Paint,
    Monitor,
    Clock,
    Weather,
    Todo,
    Editor,
    TaskMgr,
    Registry,
    Games,
    Games2,
    SysInfo,
    Calendar,
    ImageViewer,
    RecycleBin,
    Stopwatch,
    Piano,
    Dice,
    CoinFlip,
    ColorPicker,
    Keyboard,
    Notepad,
    Map,
    Media,
    Console2,
    Theme,
    Disks,
    About,
    Shutdown,
}

pub const ALL_APPS: [App; 37] = [
    App::Terminal,
    App::Files,
    App::Browser,
    App::Sound,
    App::Network,
    App::Settings,
    App::Calculator,
    App::Notes,
    App::Notes2,
    App::Paint,
    App::Monitor,
    App::Clock,
    App::Weather,
    App::Todo,
    App::Editor,
    App::TaskMgr,
    App::Registry,
    App::Games,
    App::Games2,
    App::SysInfo,
    App::Calendar,
    App::ImageViewer,
    App::RecycleBin,
    App::Stopwatch,
    App::Piano,
    App::Dice,
    App::CoinFlip,
    App::ColorPicker,
    App::Keyboard,
    App::Notepad,
    App::Map,
    App::Media,
    App::Console2,
    App::Theme,
    App::Disks,
    App::About,
    App::Shutdown,
];

impl App {
    pub fn title(self) -> &'static str {
        match self {
            App::Terminal => "Terminal",
            App::Files => "Files",
            App::Browser => "Browser",
            App::Sound => "Sound",
            App::Network => "Network",
            App::Settings => "Settings",
            App::Calculator => "Calculator",
            App::Notes => "Notes",
            App::Notes2 => "Notes+",
            App::Paint => "Paint",
            App::Monitor => "Monitor",
            App::Clock => "Clock",
            App::Weather => "Weather",
            App::Todo => "To-do",
            App::Editor => "Editor",
            App::TaskMgr => "Task Manager",
            App::Registry => "Registry",
            App::Games => "Games",
            App::Games2 => "Games+",
            App::SysInfo => "System Info",
            App::Calendar => "Calendar",
            App::ImageViewer => "Images",
            App::RecycleBin => "Recycle Bin",
            App::Stopwatch => "Stopwatch",
            App::Piano => "Piano",
            App::Dice => "Dice",
            App::CoinFlip => "Coin Flip",
            App::ColorPicker => "Color Picker",
            App::Keyboard => "Keyboard",
            App::Notepad => "Notepad",
            App::Map => "Maps",
            App::Media => "Media Player",
            App::Console2 => "Console",
            App::Theme => "Theme",
            App::Disks => "Disks",
            App::About => "About Goose",
            App::Shutdown => "Power",
        }
    }

    pub fn accent(self) -> u32 {
        match self {
            App::Terminal => 0x00111827,
            App::Files => 0x002563EB,
            App::Browser => 0x000EA5E9,
            App::Sound => 0x008B5CF6,
            App::Network => 0x0006B6D4,
            App::Settings => 0x0064748B,
            App::Calculator => 0x00F59E0B,
            App::Notes => 0x00EAB308,
            App::Notes2 => 0x00EAB308,
            App::Paint => 0x00EC4899,
            App::Monitor => 0x0022C55E,
            App::Clock => 0x003B82F6,
            App::Weather => 0x0038BDF8,
            App::Todo => 0x0014B8A6,
            App::Editor => 0x006366F1,
            App::TaskMgr => 0x00EF4444,
            App::Registry => 0x007C3AED,
            App::Games => 0x00F97316,
            App::Games2 => 0x00DB2777,
            App::SysInfo => 0x000284C7,
            App::Calendar => 0x00DC2626,
            App::ImageViewer => 0x00A855F7,
            App::RecycleBin => 0x006B7280,
            App::Stopwatch => 0x00F43F5E,
            App::Piano => 0x001F2937,
            App::Dice => 0x00EF4444,
            App::CoinFlip => 0x00EAB308,
            App::ColorPicker => 0x00DB2777,
            App::Keyboard => 0x00475569,
            App::Notepad => 0x000D9488,
            App::Map => 0x0016A34A,
            App::Media => 0x008B5CF6,
            App::Console2 => 0x00111827,
            App::Theme => 0x00DB2777,
            App::Disks => 0x006B7280,
            App::About => 0x002563EB,
            App::Shutdown => 0x00DC2626,
        }
    }

    pub fn size(self) -> (i32, i32) {
        match self {
            App::Terminal => (660, 420),
            App::Files => (720, 480),
            App::Browser => (860, 560),
            App::Sound => (460, 320),
            App::Network => (560, 400),
            App::Settings => (620, 480),
            App::Calculator => (340, 480),
            App::Notes => (560, 440),
            App::Notes2 => (560, 440),
            App::Paint => (820, 560),
            App::Monitor => (620, 420),
            App::Clock => (420, 420),
            App::Weather => (480, 380),
            App::Todo => (460, 460),
            App::Editor => (760, 520),
            App::TaskMgr => (660, 460),
            App::Registry => (640, 460),
            App::Games => (520, 540),
            App::Games2 => (520, 540),
            App::SysInfo => (560, 460),
            App::Calendar => (560, 460),
            App::ImageViewer => (700, 500),
            App::RecycleBin => (560, 400),
            App::Stopwatch => (440, 360),
            App::Piano => (820, 340),
            App::Dice => (380, 380),
            App::CoinFlip => (380, 400),
            App::ColorPicker => (480, 440),
            App::Keyboard => (760, 340),
            App::Notepad => (620, 460),
            App::Map => (640, 460),
            App::Media => (520, 360),
            App::Console2 => (660, 420),
            App::Theme => (480, 440),
            App::Disks => (620, 420),
            App::About => (560, 420),
            App::Shutdown => (420, 280),
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            App::Terminal => "Command shell",
            App::Files => "Browse the filesystem",
            App::Browser => "Read a local page",
            App::Sound => "Output & volume",
            App::Network => "Interfaces & counters",
            App::Settings => "Personalize the shell",
            App::Calculator => "Standard calculator",
            App::Notes => "Quick notes",
            App::Notes2 => "More notes",
            App::Paint => "Draw on a canvas",
            App::Monitor => "Render statistics",
            App::Clock => "Analog clock",
            App::Weather => "Forecast (demo)",
            App::Todo => "Task list",
            App::Editor => "Text editor",
            App::TaskMgr => "Windows & renderer",
            App::Registry => "Shell settings",
            App::Games => "Tic-tac-toe",
            App::Games2 => "More games",
            App::SysInfo => "CPU & memory",
            App::Calendar => "Month view",
            App::ImageViewer => "Generated image",
            App::RecycleBin => "Deleted items",
            App::Stopwatch => "Precision timer",
            App::Piano => "Play notes",
            App::Dice => "Roll a die",
            App::CoinFlip => "Flip a coin",
            App::ColorPicker => "Pick an accent",
            App::Keyboard => "On-screen keys",
            App::Notepad => "Plain text",
            App::Map => "World grid",
            App::Media => "Playlist demo",
            App::Console2 => "Secondary terminal",
            App::Theme => "Pick a color theme",
            App::Disks => "Storage volumes",
            App::About => "Version & credits",
            App::Shutdown => "Restart or shut down",
        }
    }
}

pub struct Calc {
    pub display: String,
    acc: f64,
    op: Option<char>,
    fresh: bool,
}

impl Calc {
    pub fn new() -> Self {
        Calc { display: "0".into(), acc: 0.0, op: None, fresh: true }
    }
    fn show(&mut self, v: f64) {
        let s = if v.fract().abs() < 1e-9 {
            format!("{:.0}", v)
        } else {
            format!("{:.10}", v).trim_end_matches('0').trim_end_matches('.').to_string()
        };
        self.display = if s.len() > 18 { format!("{:.6e}", v) } else { s };
    }
    pub fn digit(&mut self, d: char) {
        if self.fresh || self.display == "0" {
            self.display.clear();
            self.fresh = false;
        }
        if self.display.len() < 16 {
            self.display.push(d);
        }
    }
    pub fn dot(&mut self) {
        if self.fresh {
            self.display = "0".into();
            self.fresh = false;
        }
        if !self.display.contains('.') {
            self.display.push('.');
        }
    }
    pub fn neg(&mut self) {
        if let Ok(v) = self.display.parse::<f64>() {
            self.show(-v);
        }
    }
    pub fn pct(&mut self) {
        if let Ok(v) = self.display.parse::<f64>() {
            self.show(v / 100.0);
        }
    }
    pub fn operator(&mut self, op: char) {
        let v = self.display.parse::<f64>().unwrap_or(0.0);
        if let Some(prev) = self.op {
            self.acc = apply(prev, self.acc, v);
        } else {
            self.acc = v;
        }
        self.op = Some(op);
        self.display = self.acc.to_string();
        self.fresh = true;
    }
    pub fn equals(&mut self) {
        let v = self.display.parse::<f64>().unwrap_or(0.0);
        if let Some(prev) = self.op.take() {
            self.acc = apply(prev, self.acc, v);
            self.show(self.acc);
            self.fresh = true;
        }
    }
    pub fn clear(&mut self) {
        *self = Calc::new();
    }
    pub fn back(&mut self) {
        if !self.fresh {
            self.display.pop();
            if self.display.is_empty() || self.display == "-" {
                self.display = "0".into();
                self.fresh = true;
            }
        }
    }
}

fn apply(op: char, a: f64, b: f64) -> f64 {
    match op {
        '+' => a + b,
        '-' => a - b,
        '*' => a * b,
        '/' => {
            if b == 0.0 {
                a
            } else {
                a / b
            }
        }
        _ => b,
    }
}

#[derive(Clone)]
pub struct FileEntry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
}

pub struct FilesState {
    pub cwd: PathBuf,
    pub entries: Vec<FileEntry>,
    pub sel: usize,
    pub scroll: i32,
    pub err: String,
}

impl FilesState {
    pub fn new() -> Self {
        let mut f = FilesState {
            cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")),
            entries: Vec::new(),
            sel: 0,
            scroll: 0,
            err: String::new(),
        };
        f.load();
        f
    }
    pub fn load(&mut self) {
        self.entries.clear();
        self.err.clear();
        self.sel = 0;
        self.scroll = 0;
        let rd = std::fs::read_dir(&self.cwd);
        match rd {
            Ok(rd) => {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    let md = e.metadata().ok();
                    let dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                    let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
                    self.entries.push(FileEntry { name, dir, size });
                }
                self.entries.sort_by(|a, b| {
                    b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                if self.cwd.parent().is_some() {
                    self.entries.insert(
                        0,
                        FileEntry { name: "..".into(), dir: true, size: 0 },
                    );
                }
            }
            Err(e) => self.err = e.to_string(),
        }
    }
    pub fn activate(&mut self, i: usize) {
        let Some(e) = self.entries.get(i) else { return };
        if !e.dir {
            return;
        }
        if e.name == ".." {
            if let Some(p) = self.cwd.parent() {
                self.cwd = p.to_path_buf();
            }
        } else {
            self.cwd = self.cwd.join(&e.name);
        }
        self.load();
    }
    pub fn path_text(&self) -> String {
        self.cwd.to_string_lossy().to_string()
    }
}

pub struct Stopwatch {
    pub running: bool,
    pub t: f64,
}

impl Stopwatch {
    pub fn new() -> Self {
        Stopwatch { running: false, t: 0.0 }
    }
    pub fn tick(&mut self, dt: f64) {
        if self.running {
            self.t += dt;
        }
    }
    pub fn text(&self) -> String {
        let cs = (self.t * 100.0).floor() as u64;
        let h = cs / 360000;
        let m = (cs / 6000) % 60;
        let s = (cs / 100) % 60;
        let c = cs % 100;
        if h > 0 {
            format!("{h}:{m:02}:{s:02}.{c:02}")
        } else {
            format!("{m:02}:{s:02}.{c:02}")
        }
    }
}

pub struct State {
    pub notes: String,
    pub term_lines: Vec<String>,
    pub term_input: String,
    pub calc: Calc,
    pub files: FilesState,
    pub paint: Surface,
    pub paint_color: u32,
    pub stopwatch: Stopwatch,
    pub todo: Vec<(String, bool)>,
    pub todo_input: String,
    pub dice: u32,
    pub coin: bool,
    pub picker: (u8, u8, u8),
    pub kb_last: String,
    pub sound_on: bool,
    pub media_playing: bool,
    pub media_track: usize,
    pub accent: u32,
    pub dark: bool,
    pub show_fps: bool,
    pub status: String,
    pub cal: (i32, u32),
    pub ttt: [u8; 9],
    pub ttt_turn: u8,
    pub backend: String,
    pub snap: Snap,
}

#[derive(Default)]
pub struct Snap {
    pub fps: f32,
    pub frames: u64,
    pub uptime: f64,
    pub windows: Vec<(App, bool)>,
}


impl State {
    pub fn new() -> Self {
        let tp = utc_now();
        let mut st = State {
            notes: "Goose Shell on Linux.\n\nThis is the Windows-11-style shell running as a\nuserspace app. The bitmap font and wallpaper data are\ntransferred from Goose OS.\n\nType here with the keyboard.".into(),
            term_lines: vec![
                "Goose Shell terminal (userspace)".into(),
                "Type 'help' for commands.".into(),
            ],
            term_input: String::new(),
            calc: Calc::new(),
            files: FilesState::new(),
            paint: Surface::new(900, 520, 0x00FFFFFF),
            paint_color: 0x002563EB,
            stopwatch: Stopwatch::new(),
            todo: vec![
                ("Port the Windows-11 shell to Linux".into(), true),
                ("Transfer bitmap + vector fonts".into(), true),
                ("Wire the appliance build".into(), false),
                ("Add Wine for .exe".into(), false),
            ],
            todo_input: String::new(),
            dice: 6,
            coin: false,
            picker: (37, 99, 235),
            kb_last: String::new(),
            sound_on: true,
            media_playing: false,
            media_track: 0,
            accent: 0x002563EB,
            dark: true,
            show_fps: true,
            status: "Ready".into(),
            cal: (tp.y, tp.mon),
            ttt: [0; 9],
            ttt_turn: 1,
            backend: "headless".into(),
            snap: Snap::default(),
        };
        st.pick_from_accent();
        st
    }

    pub fn pick_from_accent(&mut self) {
        let a = self.accent;
        self.picker = (((a >> 16) & 0xFF) as u8, ((a >> 8) & 0xFF) as u8, (a & 0xFF) as u8);
    }

    pub fn open_prep(&mut self, app: App) {
        match app {
            App::Files => self.files.load(),
            App::Paint => {
                self.paint = Surface::new(900, 520, 0x00FFFFFF);
            }
            App::Dice => self.roll_dice(),
            App::CoinFlip => self.flip_coin(),
            _ => {}
        }
    }

    pub fn roll_dice(&mut self) {
        self.dice = (seed() % 6) as u32 + 1;
    }
    pub fn flip_coin(&mut self) {
        self.coin = seed() % 2 == 0;
    }

    pub fn terminal_exec(&mut self) {
        let line = std::mem::take(&mut self.term_input);
        let cmd = line.trim().to_string();
        self.term_lines.push(format!("$ {cmd}"));
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        match parts.first().copied().unwrap_or("") {
            "" => {}
            "help" => {
                self.term_lines.push("commands: help ls pwd cd date ver echo clear open dpi about".into());
            }
            "ls" => match std::fs::read_dir(".") {
                Ok(rd) => {
                    let mut names: Vec<String> =
                        rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
                    names.sort();
                    for c in names.chunks(4) {
                        self.term_lines.push(c.join("  "));
                    }
                }
                Err(e) => self.term_lines.push(format!("ls: {e}")),
            },
            "pwd" => {
                let p = std::env::current_dir().unwrap_or_default();
                self.term_lines.push(p.to_string_lossy().to_string());
            }
            "cd" => {
                if let Some(d) = parts.get(1) {
                    if std::env::set_current_dir(d).is_err() {
                        self.term_lines.push(format!("cd: no such directory: {d}"));
                    }
                }
            }
            "date" => {
                let t = utc_now();
                self.term_lines.push(format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC ({})",
                    t.y, t.mon, t.day, t.hh, t.mm, t.ss, t.wday_name
                ));
            }
            "ver" => self.term_lines.push("Goose Shell 0.1 (Linux userspace, option B)".into()),
            "echo" => {
                let rest = cmd.strip_prefix("echo").unwrap_or("").trim_start();
                self.term_lines.push(rest.to_string());
            }
            "clear" => self.term_lines.clear(),
            "dpi" => self.term_lines.push("native framebuffer; bitmap sizes 11/14/18/26 px".into()),
            "about" => self.term_lines.push("Windows-11-style shell, transferred fonts + wallpaper".into()),
            "open" => {
                if let Some(name) = parts.get(1) {
                    let lower = name.to_lowercase();
                    if let Some(a) = ALL_APPS
                        .iter()
                        .find(|a| a.title().to_lowercase().starts_with(&lower))
                    {
                        self.term_lines.push(format!("opening {}", a.title()));
                    } else {
                        self.term_lines.push(format!("open: unknown app '{name}'"));
                    }
                }
            }
            other => self.term_lines.push(format!("{other}: command not found")),
        }
        if self.term_lines.len() > 400 {
            let cut = self.term_lines.len() - 400;
            self.term_lines.drain(0..cut);
        }
        self.status = format!("Ran '{cmd}'");
    }

    pub fn todo_add(&mut self) {
        let t = self.todo_input.trim().to_string();
        if !t.is_empty() {
            self.todo.push((t, false));
            self.todo_input.clear();
        }
    }

    pub fn ttt_click(&mut self, cell: usize) {
        if cell >= 9 || self.ttt[cell] != 0 {
            return;
        }
        if self.ttt_turn == 1 {
            self.ttt[cell] = 1;
            if !self.ttt_win(1) {
                self.ttt_turn = 2;
                if let Some(c) = self.ttt_best() {
                    self.ttt[c] = 2;
                    if !self.ttt_win(2) {
                        self.ttt_turn = 1;
                    }
                }
            }
        }
        if self.ttt_win(1) || self.ttt_win(2) || self.ttt.iter().all(|&v| v != 0) {
            // round finished; leave board until reset
        }
    }

    pub fn ttt_win(&self, p: u8) -> bool {        const L: [[usize; 3]; 8] = [
            [0, 1, 2], [3, 4, 5], [6, 7, 8],
            [0, 3, 6], [1, 4, 7], [2, 5, 8],
            [0, 4, 8], [2, 4, 6],
        ];
        L.iter().any(|l| l.iter().all(|&i| self.ttt[i] == p))
    }

    fn ttt_best(&self) -> Option<usize> {
        const L: [[usize; 3]; 8] = [
            [0, 1, 2], [3, 4, 5], [6, 7, 8],
            [0, 3, 6], [1, 4, 7], [2, 5, 8],
            [0, 4, 8], [2, 4, 6],
        ];
        for &p in &[2u8, 1u8] {
            for l in L.iter() {
                let mine = l.iter().filter(|&&i| self.ttt[i] == p).count();
                let empty: Vec<usize> =
                    l.iter().copied().filter(|&i| self.ttt[i] == 0).collect();
                if mine == 2 && empty.len() == 1 {
                    return Some(empty[0]);
                }
            }
        }
        if self.ttt[4] == 0 {
            return Some(4);
        }
        (0..9).find(|&i| self.ttt[i] == 0)
    }
}

#[inline]
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

pub struct TimeParts {
    pub y: i32,
    pub mon: u32,
    pub day: u32,
    pub hh: u32,
    pub mm: u32,
    pub ss: u32,
    pub wday: i64,
    pub wday_name: &'static str,
}

pub fn utc_now() -> TimeParts {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, mon, day) = civil_from_days(days);
    const WD: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    let wday = (days + 4).rem_euclid(7);
    TimeParts {
        y,
        mon,
        day,
        hh: (rem / 3600) as u32,
        mm: ((rem / 60) % 60) as u32,
        ss: (rem % 60) as u32,
        wday,
        wday_name: WD[wday as usize],
    }
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + (m <= 2) as i64) as i32, m, d)
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// First weekday (0=Sunday) for a year/month.
pub fn first_wday(y: i32, m: u32) -> u32 {
    ((days_from_civil(y, m, 1) + 4).rem_euclid(7)) as u32
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

pub fn wrap_text(text: &str, width: i32, size: Size) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split('\n') {
        if raw.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in raw.split(' ') {
            let cand = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if font::width(&cand, size) > width && !line.is_empty() {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
            }
            while font::width(&line, size) > width && line.len() > 1 {
                // hard break very long words
                let mut cut = line.len() - 1;
                while cut > 1 && font::width(&line[..cut], size) > width {
                    cut -= 1;
                }
                out.push(line[..cut].to_string());
                line = line[cut..].to_string();
            }
        }
        out.push(line);
    }
    out
}
