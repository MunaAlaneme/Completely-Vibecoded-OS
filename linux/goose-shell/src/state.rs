//! Shared shell state: app catalog, per-app state, date/time helpers.

use crate::audio::Audio;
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
    Snake,
    Mines,
    Mail,
    Camera,
    Music,
    G2048,
    Pong,
    Memory,
    Gallery,
    WorldClock,
    Stocks,
    Tetris,
    Breakout,
    Whack,
    Typing,
    Puzzle15,
    Simon,
    Metronome,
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
    Ladybird,
    Help,
    Downloads,
    Timer,
    UnitConverter,
    PasswordGen,
    RockPaperScissors,
    Shutdown,
}

pub const ALL_APPS: [App; 62] = [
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
    App::Snake,
    App::Mines,
    App::Mail,
    App::Camera,
    App::Music,
    App::G2048,
    App::Pong,
    App::Memory,
    App::Gallery,
    App::WorldClock,
    App::Stocks,
    App::Tetris,
    App::Breakout,
    App::Whack,
    App::Typing,
    App::Puzzle15,
    App::Simon,
    App::Metronome,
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
    App::Ladybird,
    App::Help,
    App::Downloads,
    App::Timer,
    App::UnitConverter,
    App::PasswordGen,
    App::RockPaperScissors,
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
            App::Snake => "Snake",
            App::Mines => "Mines",
            App::Mail => "Mail",
            App::Camera => "Camera",
            App::Music => "Music",
            App::G2048 => "2048",
            App::Pong => "Pong",
            App::Memory => "Memory",
            App::Gallery => "Gallery",
            App::WorldClock => "World Clock",
            App::Stocks => "Stocks",
            App::Tetris => "Tetris",
            App::Breakout => "Breakout",
            App::Whack => "Whack",
            App::Typing => "Typing",
            App::Puzzle15 => "Puzzle 15",
            App::Simon => "Simon",
            App::Metronome => "Metronome",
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
            App::Ladybird => "Ladybird",
            App::Help => "Help",
            App::Downloads => "Downloads",
            App::Timer => "Timer",
            App::UnitConverter => "Convert",
            App::PasswordGen => "Password",
            App::RockPaperScissors => "RPS",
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
            App::Snake => 0x0022C55E,
            App::Mines => 0x0064748B,
            App::Mail => 0x000EA5E9,
            App::Camera => 0x00F43F5E,
            App::Music => 0x00A855F7,
            App::G2048 => 0x00F59E0B,
            App::Pong => 0x0016A34A,
            App::Memory => 0x008B5CF6,
            App::Gallery => 0x00EC4899,
            App::WorldClock => 0x0006B6D4,
            App::Stocks => 0x0022C55E,
            App::Tetris => 0x006366F1,
            App::Breakout => 0x00F59E0B,
            App::Whack => 0x008B5CF6,
            App::Typing => 0x0014B8A6,
            App::Puzzle15 => 0x00F43F5E,
            App::Simon => 0x00A855F7,
            App::Metronome => 0x003B82F6,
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
            App::Ladybird => 0x00F97316,
            App::Help => 0x003B82F6,
            App::Downloads => 0x0010B981,
            App::Timer => 0x00F59E0B,
            App::UnitConverter => 0x008B5CF6,
            App::PasswordGen => 0x0022C55E,
            App::RockPaperScissors => 0x00F43F5E,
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
            App::Snake => (560, 520),
            App::Mines => (520, 540),
            App::Mail => (720, 500),
            App::Camera => (640, 480),
            App::Music => (620, 440),
            App::G2048 => (420, 520),
            App::Pong => (720, 480),
            App::Memory => (520, 540),
            App::Gallery => (760, 520),
            App::WorldClock => (560, 480),
            App::Stocks => (700, 480),
            App::Tetris => (420, 620),
            App::Breakout => (760, 520),
            App::Whack => (480, 540),
            App::Typing => (720, 380),
            App::Puzzle15 => (460, 520),
            App::Simon => (480, 540),
            App::Metronome => (420, 460),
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
            App::Ladybird => (980, 640),
            App::Help => (700, 520),
            App::Downloads => (700, 460),
            App::Timer => (420, 360),
            App::UnitConverter => (520, 420),
            App::PasswordGen => (420, 320),
            App::RockPaperScissors => (480, 360),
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
            App::Snake => "Arrow keys to play",
            App::Mines => "Clear the minefield",
            App::Mail => "Inbox demo",
            App::Camera => "Generated snapshots",
            App::Music => "Visualizer demo",
            App::G2048 => "Slide and merge",
            App::Pong => "Retro paddle game",
            App::Memory => "Match the pairs",
            App::Gallery => "Generated photos",
            App::WorldClock => "Cities and times",
            App::Stocks => "Market demo",
            App::Tetris => "Falling blocks",
            App::Breakout => "Smash the bricks",
            App::Whack => "Whack the mole",
            App::Typing => "Words per minute",
            App::Puzzle15 => "Sliding tiles",
            App::Simon => "Repeat the sequence",
            App::Metronome => "Steady beat",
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
            App::Ladybird => "Real web browser (HTTPS)",
            App::Help => "Tips & shortcuts",
            App::Downloads => "Fetched files",
            App::Timer => "Countdown timer",
            App::UnitConverter => "Length weight temp",
            App::PasswordGen => "Random passwords",
            App::RockPaperScissors => "Rock paper scissors",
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
    pub preview_path: String,
    pub preview: String,
}

impl FilesState {
    pub fn new() -> Self {
        let cwd0 = if PathBuf::from("/mnt/disk").is_dir() {
            PathBuf::from("/mnt/disk")
        } else if PathBuf::from("/mnt").is_dir() {
            PathBuf::from("/mnt")
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
        };
        let mut f = FilesState {
            cwd: cwd0,
            entries: Vec::new(),
            sel: 0,
            scroll: 0,
            err: String::new(),
            preview_path: String::new(),
            preview: String::new(),
        };
        f.load();
        f
    }
    pub fn load(&mut self) {
        self.entries.clear();
        self.err.clear();
        self.preview_path.clear();
        self.preview.clear();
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
        let Some(e) = self.entries.get(i).cloned() else { return };
        if !e.dir {
            let path = self.cwd.join(&e.name);
            self.preview_path = path.to_string_lossy().to_string();
            let meta_len = path.metadata().map(|m| m.len()).unwrap_or(0);
            match std::fs::read_to_string(&path) {
                Ok(mut text) => {
                    if text.len() > 64 * 1024 {
                        let mut cut = 64 * 1024;
                        while !text.is_char_boundary(cut) { cut -= 1; }
                        text.truncate(cut);
                        text.push_str("\n...(truncated)");
                    }
                    self.preview = text;
                    if self.preview.is_empty() { self.preview = "(empty file)".into(); }
                }
                Err(_) => {
                    self.preview = if meta_len == 0 {
                        "(binary or empty file - cannot preview)".into()
                    } else {
                        format!("(cannot preview binary file, {} bytes)", meta_len)
                    };
                }
            }
            return;
        }
        if e.name == ".." {
            if let Some(p) = self.cwd.parent() { self.cwd = p.to_path_buf(); }
        } else {
            self.cwd = self.cwd.join(&e.name);
        }
        self.load();
    }
    pub fn path_text(&self) -> String {
        self.cwd.to_string_lossy().to_string()
    }
}

pub struct TimerState {
    pub remaining: f64,
    pub duration: f64,
    pub running: bool,
}
impl TimerState {
    pub fn new() -> Self { TimerState { remaining: 60.0, duration: 60.0, running: false } }
    pub fn tick(&mut self, dt: f64) {
        if self.running {
            self.remaining = (self.remaining - dt).max(0.0);
            if self.remaining <= 0.0 { self.running = false; }
        }
    }
    pub fn toggle(&mut self) {
        if !self.running && self.remaining <= 0.0 { self.remaining = self.duration; }
        self.running = !self.running;
    }
    pub fn reset(&mut self) { self.remaining = self.duration; self.running = false; }
    pub fn add_minute(&mut self) { self.duration += 60.0; self.remaining += 60.0; }
    pub fn sub_minute(&mut self) { let d = 60.0_f64.min(self.duration); self.duration -= d; self.remaining = (self.remaining - d).max(0.0); }
    pub fn text(&self) -> String {
        let total = self.remaining.ceil().max(0.0) as u64;
        format!("{:02}:{:02}", total / 60, total % 60)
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

pub struct SnakeState {
    pub body: Vec<(i32, i32)>,
    pub dir: (i32, i32),
    pub next_dir: (i32, i32),
    pub food: (i32, i32),
    pub alive: bool,
    pub score: u32,
    pub acc: f64,
    pub w: i32,
    pub h: i32,
}

impl SnakeState {
    pub fn new() -> Self {
        let mut s = SnakeState {
            body: Vec::new(),
            dir: (1, 0),
            next_dir: (1, 0),
            food: (0, 0),
            alive: true,
            score: 0,
            acc: 0.0,
            w: 22,
            h: 15,
        };
        s.reset();
        s
    }
    pub fn reset(&mut self) {
        self.body = vec![(5, self.h / 2), (4, self.h / 2), (3, self.h / 2)];
        self.dir = (1, 0);
        self.next_dir = (1, 0);
        self.alive = true;
        self.score = 0;
        self.acc = 0.0;
        self.place_food();
    }
    fn place_food(&mut self) {
        let mut v = (seed() % (self.w as u64 * self.h as u64)) as i32;
        for _ in 0..(self.w * self.h) {
            let p = (v % self.w, v / self.w);
            if !self.body.contains(&p) {
                self.food = p;
                return;
            }
            v = (v + 7) % (self.w * self.h);
        }
        self.food = (0, 0);
    }
    pub fn turn(&mut self, dx: i32, dy: i32) {
        if (dx, dy) != (-self.dir.0, -self.dir.1) {
            self.next_dir = (dx, dy);
        }
    }
    pub fn step(&mut self) {
        if !self.alive {
            return;
        }
        self.dir = self.next_dir;
        let head = self.body[0];
        let np = (head.0 + self.dir.0, head.1 + self.dir.1);
        if np.0 < 0 || np.1 < 0 || np.0 >= self.w || np.1 >= self.h
            || self.body[..self.body.len().saturating_sub(1)].contains(&np)
        {
            self.alive = false;
            return;
        }
        self.body.insert(0, np);
        if np == self.food {
            self.score += 1;
            self.place_food();
        } else {
            self.body.pop();
        }
    }
}

pub struct MinesState {
    pub cells: Vec<u8>,
    pub revealed: Vec<bool>,
    pub flagged: Vec<bool>,
    pub w: i32,
    pub h: i32,
    pub over: bool,
    pub won: bool,
    pub flag_mode: bool,
}

impl MinesState {
    pub fn new() -> Self {
        let (w, h) = (9, 9);
        let mut m = MinesState {
            cells: vec![0; (w * h) as usize],
            revealed: vec![false; (w * h) as usize],
            flagged: vec![false; (w * h) as usize],
            w,
            h,
            over: false,
            won: false,
            flag_mode: false,
        };
        m.reset();
        m
    }
    pub fn reset(&mut self) {
        let n = (self.w * self.h) as usize;
        self.cells = vec![0; n];
        self.revealed = vec![false; n];
        self.flagged = vec![false; n];
        self.over = false;
        self.won = false;
        let mut s = seed();
        let mut placed = 0;
        while placed < 10 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let i = (s >> 33) as usize % n;
            if self.cells[i] != 9 {
                self.cells[i] = 9;
                placed += 1;
            }
        }
        for i in 0..n {
            if self.cells[i] == 9 {
                continue;
            }
            let x = (i as i32) % self.w;
            let y = (i as i32) / self.w;
            let mut c = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && nx < self.w && ny < self.h {
                        if self.cells[(ny * self.w + nx) as usize] == 9 {
                            c += 1;
                        }
                    }
                }
            }
            self.cells[i] = c;
        }
    }
    fn reveal(&mut self, i: usize) {
        if i >= self.cells.len() || self.revealed[i] || self.flagged[i] || self.over {
            return;
        }
        self.revealed[i] = true;
        if self.cells[i] == 9 {
            self.over = true;
            return;
        }
        if self.cells[i] == 0 {
            let x = (i as i32) % self.w;
            let y = (i as i32) / self.w;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && nx < self.w && ny < self.h {
                        let j = (ny * self.w + nx) as usize;
                        if !self.revealed[j] {
                            self.reveal(j);
                        }
                    }
                }
            }
        }
        self.won = self
            .cells
            .iter()
            .zip(self.revealed.iter())
            .all(|(&c, &r)| c == 9 || r);
    }
    pub fn click(&mut self, i: usize, flag: bool) {
        if i >= self.cells.len() {
            return;
        }
        if flag {
            if !self.revealed[i] {
                self.flagged[i] = !self.flagged[i];
            }
        } else {
            self.reveal(i);
        }
    }
}

pub struct G2048 {
    pub cells: [u32; 16],
    pub score: u32,
    pub over: bool,
}

impl G2048 {
    pub fn new() -> Self {
        let mut g = G2048 { cells: [0; 16], score: 0, over: false };
        g.spawn();
        g.spawn();
        g
    }
    pub fn reset(&mut self) {
        *self = G2048::new();
    }
    fn spawn(&mut self) {
        let empty: Vec<usize> = (0..16).filter(|&i| self.cells[i] == 0).collect();
        if empty.is_empty() {
            self.over = !self.can_move();
            return;
        }
        let i = empty[(seed() as usize) % empty.len()];
        self.cells[i] = if seed() % 10 == 0 { 4 } else { 2 };
    }
    fn can_move(&self) -> bool {
        for y in 0..4 {
            for x in 0..4 {
                let i = y * 4 + x;
                if self.cells[i] == 0 {
                    return true;
                }
                if x < 3 && self.cells[i] == self.cells[i + 1] {
                    return true;
                }
                if y < 3 && self.cells[i] == self.cells[i + 4] {
                    return true;
                }
            }
        }
        false
    }
    pub fn slide(&mut self, dx: i32, dy: i32) {
        if self.over {
            return;
        }
        let mut moved = false;
        for line in 0..4 {
            let pos = |k: i32| -> usize {
                let (x, y) = match (dx, dy) {
                    (1, 0) => (3 - k, line),
                    (-1, 0) => (k, line),
                    (0, 1) => (line, 3 - k),
                    _ => (line, k),
                };
                (y * 4 + x) as usize
            };
            let vals = [0, 1, 2, 3].map(|k| self.cells[pos(k)]);
            let mut out = [0u32; 4];
            let mut n = 0;
            for &v in vals.iter().filter(|&&v| v != 0) {
                out[n] = v;
                n += 1;
            }
            let mut merged = [0u32; 4];
            let mut j = 0;
            let mut i = 0;
            while i < 4 {
                if i + 1 < 4 && out[i] != 0 && out[i] == out[i + 1] {
                    merged[j] = out[i] * 2;
                    self.score += out[i] * 2;
                    i += 2;
                } else {
                    merged[j] = out[i];
                    i += 1;
                }
                j += 1;
            }
            for k in 0..4 {
                let p = pos(k as i32);
                if self.cells[p] != merged[k] {
                    moved = true;
                }
                self.cells[p] = merged[k];
            }
        }
        if moved {
            self.spawn();
        }
    }
}

pub struct PongState {
    pub ball: (i32, i32),
    pub vel: (i32, i32),
    pub p1: i32,
    pub p2: i32,
    pub score: (u32, u32),
    pub acc: f64,
}

impl PongState {
    pub fn new() -> Self {
        PongState { ball: (500, 300), vel: (8, 5), p1: 300, p2: 300, score: (0, 0), acc: 0.0 }
    }
    pub fn reset(&mut self) {
        *self = PongState::new();
    }
    pub fn step(&mut self) {
        let (mut x, mut y) = self.ball;
        let (mut vx, mut vy) = self.vel;
        x += vx;
        y += vy;
        if y < 12 {
            y = 12;
            vy = vy.abs();
        }
        if y > 588 {
            y = 588;
            vy = -vy.abs();
        }
        if x < 36 && (y - self.p1).abs() < 70 && vx < 0 {
            x = 36;
            vx = vx.abs() + 1;
        }
        if x > 964 && (y - self.p2).abs() < 70 && vx > 0 {
            x = 964;
            vx = -vx.abs() - 1;
        }
        if x < 0 {
            self.score.1 += 1;
            self.ball = (500, 300);
            self.vel = (8, 5);
            return;
        }
        if x > 1000 {
            self.score.0 += 1;
            self.ball = (500, 300);
            self.vel = (-8, 5);
            return;
        }
        self.ball = (x, y);
        self.vel = (vx, vy);
        // simple AI paddle
        self.p2 += (y - self.p2).clamp(-5, 5);
    }
}

pub struct MemoryState {
    pub cards: [u8; 16],
    pub open: Vec<usize>,
    pub matched: [bool; 16],
    pub moves: u32,
}

impl MemoryState {
    pub fn new() -> Self {
        let mut m = MemoryState { cards: [0; 16], open: Vec::new(), matched: [false; 16], moves: 0 };
        m.reset();
        m
    }
    pub fn reset(&mut self) {
        let mut vals = [0u8; 16];
        for i in 0..8usize {
            vals[i * 2] = i as u8;
            vals[i * 2 + 1] = i as u8;
        }
        let mut s = seed();
        for i in (1..16usize).rev() {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = (s >> 33) as usize % (i + 1);
            vals.swap(i, j);
        }
        self.cards = vals;
        self.open.clear();
        self.matched = [false; 16];
        self.moves = 0;
    }
    pub fn flip(&mut self, i: usize) {
        if i >= 16 || self.matched[i] || self.open.contains(&i) {
            return;
        }
        self.open.push(i);
        if self.open.len() == 2 {
            self.moves += 1;
            let (a, b) = (self.open[0], self.open[1]);
            if self.cards[a] == self.cards[b] {
                self.matched[a] = true;
                self.matched[b] = true;
            }
            self.open.clear();
        }
    }
}

const BASE_SHAPES: [[(i32, i32); 4]; 7] = [
    [(0, 1), (1, 1), (2, 1), (3, 1)], // I
    [(1, 0), (2, 0), (1, 1), (2, 1)], // O
    [(1, 0), (0, 1), (1, 1), (2, 1)], // T
    [(1, 0), (2, 0), (0, 1), (1, 1)], // S
    [(0, 0), (1, 0), (1, 1), (2, 1)], // Z
    [(0, 0), (0, 1), (1, 1), (2, 1)], // J
    [(2, 0), (0, 1), (1, 1), (2, 1)], // L
];

pub fn tetro_cell(piece: usize, rot: u8, k: usize) -> (i32, i32) {
    let (mut x, mut y) = BASE_SHAPES[piece % 7][k % 4];
    for _ in 0..(rot % 4) {
        let nx = 3 - y;
        y = x;
        x = nx;
    }
    (x, y)
}

pub struct Tetris {
    pub board: [[u8; 10]; 20],
    pub piece: u8,
    pub rot: u8,
    pub px: i32,
    pub py: i32,
    pub score: u32,
    pub alive: bool,
    pub acc: f64,
}

impl Tetris {
    pub fn new() -> Self {
        let mut t = Tetris {
            board: [[0; 10]; 20],
            piece: 0,
            rot: 0,
            px: 4,
            py: 0,
            score: 0,
            alive: true,
            acc: 0.0,
        };
        t.spawn();
        t
    }
    pub fn reset(&mut self) {
        *self = Tetris::new();
    }
    fn fits(&self, px: i32, py: i32, rot: u8) -> bool {
        for k in 0..4 {
            let (x, y) = tetro_cell(self.piece as usize, rot, k);
            let bx = px + x;
            let by = py + y;
            if bx < 0 || bx >= 10 || by >= 20 {
                return false;
            }
            if by >= 0 && self.board[by as usize][bx as usize] != 0 {
                return false;
            }
        }
        true
    }
    fn spawn(&mut self) {
        self.piece = (seed() % 7) as u8;
        self.rot = 0;
        self.px = 4;
        self.py = 0;
        if !self.fits(self.px, self.py, self.rot) {
            self.alive = false;
        }
    }
    pub fn move_by(&mut self, dx: i32, dy: i32) {
        if !self.alive {
            return;
        }
        if self.fits(self.px + dx, self.py + dy, self.rot) {
            self.px += dx;
            self.py += dy;
        } else if dy != 0 {
            self.lock();
        }
    }
    pub fn rotate(&mut self) {
        if !self.alive {
            return;
        }
        let nr = (self.rot + 1) % 4;
        if self.fits(self.px, self.py, nr) {
            self.rot = nr;
        }
    }
    fn lock(&mut self) {
        for k in 0..4 {
            let (x, y) = tetro_cell(self.piece as usize, self.rot, k);
            let by = self.py + y;
            let bx = self.px + x;
            if by >= 0 && by < 20 && bx >= 0 && bx < 10 {
                self.board[by as usize][bx as usize] = self.piece + 1;
            }
        }
        let mut cleared = 0usize;
        let mut y = 19i32;
        while y >= 0 {
            if self.board[y as usize].iter().all(|&c| c != 0) {
                for yy in (1..=y as usize).rev() {
                    self.board[yy] = self.board[yy - 1];
                }
                self.board[0] = [0; 10];
                cleared += 1;
            } else {
                y -= 1;
            }
        }
        const PTS: [u32; 5] = [0, 40, 100, 300, 1200];
        self.score += PTS[cleared.min(4)];
        self.spawn();
    }
    pub fn step(&mut self) {
        self.move_by(0, 1);
    }
    pub fn hard_drop(&mut self) {
        if !self.alive {
            return;
        }
        while self.fits(self.px, self.py + 1, self.rot) {
            self.py += 1;
        }
        self.lock();
    }
}

pub struct Breakout {
    pub ball: (i32, i32),
    pub vel: (i32, i32),
    pub paddle: i32,
    pub bricks: [u8; 60],
    pub score: u32,
    pub lives: u8,
    pub acc: f64,
}

impl Breakout {
    pub fn new() -> Self {
        Breakout {
            ball: (500, 360),
            vel: (6, -7),
            paddle: 500,
            bricks: [1; 60],
            score: 0,
            lives: 3,
            acc: 0.0,
        }
    }
    pub fn reset(&mut self) {
        *self = Breakout::new();
    }
    pub fn step(&mut self) {
        let (mut x, mut y) = self.ball;
        let (mut vx, mut vy) = self.vel;
        x += vx;
        y += vy;
        if x < 10 {
            x = 10;
            vx = vx.abs();
        }
        if x > 990 {
            x = 990;
            vx = -vx.abs();
        }
        if y < 10 {
            y = 10;
            vy = vy.abs();
        }
        if y > 560 && y < 592 && (x - self.paddle).abs() < 90 && vy > 0 {
            y = 560;
            vy = -vy.abs();
            vx = (vx + (x - self.paddle) / 30).clamp(-12, 12);
        }
        if y > 600 {
            self.lives = self.lives.saturating_sub(1);
            self.ball = (500, 360);
            self.vel = (6, -7);
            if self.lives == 0 {
                self.reset();
            }
            return;
        }
        let bx = (x - 40) / 76;
        let by = (y - 70) / 34;
        if (0..12).contains(&bx) && (0..5).contains(&by) {
            let i = (by * 12 + bx) as usize;
            if self.bricks[i] > 0 {
                self.bricks[i] = 0;
                self.score += 10;
                vy = -vy;
            }
        }
        self.ball = (x, y);
        self.vel = (vx, vy);
    }
    pub fn cleared(&self) -> bool {
        self.bricks.iter().all(|&b| b == 0)
    }
}

pub struct Whack {
    pub hole: usize,
    pub score: u32,
    pub misses: u32,
    pub ttl: f64,
}

impl Whack {
    pub fn new() -> Self {
        Whack { hole: (seed() % 9) as usize, score: 0, misses: 0, ttl: 1.3 }
    }
    pub fn reset(&mut self) {
        *self = Whack::new();
    }
    pub fn tick(&mut self, dt: f64) {
        self.ttl -= dt;
        if self.ttl <= 0.0 {
            self.misses += 1;
            self.hole = (seed() % 9) as usize;
            self.ttl = 1.3;
        }
    }
    pub fn whack(&mut self, i: usize) {
        if i == self.hole {
            self.score += 1;
            self.hole = (seed() % 9) as usize;
            self.ttl = 1.3;
        } else {
            self.misses = self.misses.saturating_add(1);
        }
    }
}

pub struct Typing {
    pub text: &'static str,
    pub typed: String,
    pub errors: u32,
    pub elapsed: f64,
    pub started: bool,
}

impl Typing {
    pub fn new() -> Self {
        Typing {
            text: "the quick brown fox jumps over the lazy dog and keeps running through the glass desktop",
            typed: String::new(),
            errors: 0,
            elapsed: 0.0,
            started: false,
        }
    }
    pub fn reset(&mut self) {
        *self = Typing::new();
    }
    pub fn done(&self) -> bool {
        self.typed.len() >= self.text.len()
    }
    pub fn wpm(&self) -> f32 {
        if self.elapsed <= 0.0 {
            0.0
        } else {
            (self.typed.len() as f32 / 5.0) / (self.elapsed as f32 / 60.0)
        }
    }
    pub fn push(&mut self, c: char) {
        if self.done() {
            return;
        }
        self.started = true;
        let want = self.text.as_bytes().get(self.typed.len()).copied().unwrap_or(0) as char;
        if c != want {
            self.errors += 1;
        }
        self.typed.push(c);
    }
    pub fn back(&mut self) {
        self.typed.pop();
    }
    pub fn tick(&mut self, dt: f64) {
        if self.started && !self.done() {
            self.elapsed += dt;
        }
    }
}

pub fn tile_neighbours(i: usize) -> Vec<usize> {
    let x = (i % 4) as i32;
    let y = (i / 4) as i32;
    let mut v = Vec::new();
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        let nx = x + dx;
        let ny = y + dy;
        if nx >= 0 && ny >= 0 && nx < 4 && ny < 4 {
            v.push((ny * 4 + nx) as usize);
        }
    }
    v
}

pub struct Puzzle15 {
    pub tiles: [u8; 16],
    pub moves: u32,
}

impl Puzzle15 {
    pub fn new() -> Self {
        let mut p = Puzzle15 { tiles: [0; 16], moves: 0 };
        p.reset();
        p
    }
    pub fn reset(&mut self) {
        for (i, t) in self.tiles.iter_mut().enumerate() {
            *t = (i + 1) as u8;
        }
        self.tiles[15] = 0;
        self.moves = 0;
        let mut s = seed();
        let mut empty = 15usize;
        for _ in 0..300 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let nb = tile_neighbours(empty);
            let n = nb[(s >> 33) as usize % nb.len()];
            self.tiles.swap(empty, n);
            empty = n;
        }
    }
    pub fn won(&self) -> bool {
        (0..15).all(|i| self.tiles[i] == (i + 1) as u8)
    }
    pub fn click(&mut self, i: usize) {
        if self.won() {
            return;
        }
        let empty = self.tiles.iter().position(|&t| t == 0).unwrap_or(15);
        if tile_neighbours(empty).contains(&i) {
            self.tiles.swap(empty, i);
            self.moves += 1;
        }
    }
    pub fn slide(&mut self, dx: i32, dy: i32) {
        let empty = self.tiles.iter().position(|&t| t == 0).unwrap_or(15);
        let x = (empty % 4) as i32 + dx;
        let y = (empty / 4) as i32 + dy;
        if x < 0 || y < 0 || x >= 4 || y >= 4 {
            return;
        }
        let n = (y * 4 + x) as usize;
        self.tiles.swap(empty, n);
        self.moves += 1;
    }
}

pub const SIMON_TONES: [f32; 4] = [329.63, 392.00, 523.25, 659.25];

pub struct Simon {
    pub seq: Vec<u8>,
    pub show_t: f64,
    pub input: usize,
    pub playing: bool,
    pub score: u32,
    pub alive: bool,
    pub flash: i32,
}

impl Simon {
    pub fn new() -> Self {
        let mut s = Simon {
            seq: Vec::new(),
            show_t: 0.0,
            input: 0,
            playing: false,
            score: 0,
            alive: true,
            flash: -1,
        };
        s.next();
        s
    }
    pub fn reset(&mut self) {
        *self = Simon::new();
    }
    pub fn next(&mut self) {
        self.seq.push((seed() % 4) as u8);
        self.show_t = 0.0;
        self.input = 0;
        self.playing = false;
        self.flash = -1;
    }
    pub fn tick(&mut self, dt: f64) {
        if self.playing || self.seq.is_empty() {
            return;
        }
        self.show_t += dt;
        let step = (self.show_t / 0.5) as usize;
        if step >= self.seq.len() * 2 {
            self.playing = true;
            self.flash = -1;
        } else {
            self.flash = if step % 2 == 0 { self.seq[step / 2] as i32 } else { -1 };
        }
    }
    /// Returns the tone to play when the press was accepted.
    pub fn press(&mut self, c: usize) -> Option<f32> {
        if !self.playing || self.seq.is_empty() {
            return None;
        }
        if c == self.seq[self.input] as usize {
            self.input += 1;
            if self.input >= self.seq.len() {
                self.score += 1;
                self.next();
            }
            Some(SIMON_TONES[c % 4])
        } else {
            self.alive = false;
            self.playing = false;
            None
        }
    }
}

pub struct Metronome {
    pub bpm: u32,
    pub running: bool,
    pub acc: f64,
    pub beat: u32,
}

impl Metronome {
    pub fn new() -> Self {
        Metronome { bpm: 100, running: false, acc: 0.0, beat: 0 }
    }
    /// Advance; returns a tone frequency when a beat fires.
    pub fn step(&mut self, dt: f64) -> Option<f32> {
        if !self.running {
            return None;
        }
        self.acc += dt;
        let interval = 60.0 / self.bpm.max(30) as f64;
        if self.acc >= interval {
            self.acc -= interval;
            self.beat = (self.beat + 1) % 4;
            return Some(if self.beat == 0 { 1320.0 } else { 880.0 });
        }
        None
    }
}

pub const DISPLAY_RESOLUTIONS: [(i32, i32); 4] = [
    (1280, 720),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
];
pub const DPI_OPTIONS: [&str; 3] = ["1DPI", "1.5DPI", "2DPI"];

pub fn unit_conversions(kind: usize, value: f64) -> Vec<(String, String)> {
    match kind {
        1 => vec![
            ("kg".into(), format!("{value} kg = {:.4} lb", value * 2.20462)),
            ("kg".into(), format!("{value} kg = {:.4} oz", value * 35.274)),
            ("g".into(), format!("{value} g = {:.4} oz", value / 28.3495)),
        ],
        2 => vec![
            ("C".into(), format!("{value} C = {:.2} F", value * 9.0 / 5.0 + 32.0)),
            ("C".into(), format!("{value} C = {:.2} K", value + 273.15)),
            ("F".into(), format!("{value} F = {:.2} C", (value - 32.0) * 5.0 / 9.0)),
        ],
        _ => vec![
            ("km".into(), format!("{value} km = {:.4} mi", value * 0.621371)),
            ("m".into(), format!("{value} m = {:.4} ft", value * 3.28084)),
            ("m".into(), format!("{value} m = {:.4} cm", value * 100.0)),
            ("in".into(), format!("{value} in = {:.4} cm", value * 2.54)),
        ],
    }
}

pub struct RpsState {
    pub player: usize,
    pub cpu: usize,
    pub result: String,
    pub wins: u32,
    pub losses: u32,
    pub ties: u32,
}
impl RpsState {
    pub fn new() -> Self { RpsState { player: 0, cpu: 1, result: "Pick rock, paper or scissors".into(), wins: 0, losses: 0, ties: 0 } }
    pub fn choose(&mut self, p: usize) {
        let p = p.min(2);
        let c = (seed() % 3) as usize;
        self.player = p; self.cpu = c;
        let names = ["Rock", "Paper", "Scissors"];
        if p == c { self.ties += 1; self.result = format!("Tie: {} vs {}", names[p], names[c]); }
        else if (p + 1) % 3 == c { self.losses += 1; self.result = format!("You lose: {} vs {}", names[p], names[c]); }
        else { self.wins += 1; self.result = format!("You win: {} vs {}", names[p], names[c]); }
    }
}

pub fn random_password(len: usize) -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_";
    let mut out = String::with_capacity(len);
    for _ in 0..len { out.push(CHARS[(seed() % CHARS.len() as u64) as usize] as char); }
    out
}

pub struct BrowserState {
    pub url: String,
    pub status: String,
    pub lines: Vec<String>,
    pub scroll: usize,
}

impl BrowserState {
    pub fn new() -> Self {
        BrowserState {
            url: "https://example.com".into(),
            status: "Ready. Type `browser <url>` in Terminal to load a page (HTTPS via curl/wget).".into(),
            lines: vec![
                "Goose Browser".into(),
                "".into(),
                "HTTPS support: uses curl/wget/busybox wget when available.".into(),
                "Ladybird: open the Ladybird app or run `ladybird <url>` in Terminal.".into(),
                "".into(),
                "Try:".into(),
                "  browser https://example.com".into(),
                "  browser http://example.com".into(),
                "  ladybird https://example.com".into(),
            ],
            scroll: 0,
        }
    }

    pub fn fetch(&mut self, url: &str) {
        let url = url.trim();
        if url.is_empty() { return; }
        self.url = url.to_string();
        self.status = format!("Loading {url} ...");
        let attempts: &[(&str, &[&str])] = &[
            ("curl", &["-fsSL", "--max-time", "10", "-A", "GooseShell/1.0", url]),
            ("wget", &["-qO-", "-T", "10", url]),
            ("busybox", &["wget", "-q", "-O", "-", "-T", "10", url]),
        ];
        let mut out: Option<String> = None;
        let mut err = String::new();
        for (cmd, args) in attempts {
            match std::process::Command::new(cmd).args(*args).output() {
                Ok(o) if o.status.success() => {
                    out = Some(String::from_utf8_lossy(&o.stdout).into_owned());
                    break;
                }
                Ok(o) => {
                    let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    if !e.is_empty() { err = e; }
                }
                Err(e) => { err = e.to_string(); }
            }
        }
        match out {
            Some(body) => {
                self.lines = html_to_text(&body);
                self.status = format!("Loaded {} ({} lines)", url, self.lines.len());
                self.scroll = 0;
            }
            None => {
                self.lines = vec![
                    format!("Could not load {url}"),
                    String::new(),
                    "HTTPS fetching needs curl or wget with TLS support in the image.".into(),
                    format!("Last error: {err}"),
                ];
                self.status = "Load failed".into();
            }
        }
    }
}

fn html_to_text(html: &str) -> Vec<String> {
    let mut s = String::with_capacity(html.len().min(32000));
    let mut in_tag = false;
    let mut tag = String::new();
    let mut skip = false;
    for c in html.chars().take(64000) {
        if in_tag {
            if c == '>' {
                in_tag = false;
                let t = tag.to_ascii_lowercase();
                if t.starts_with("script") || t.starts_with("style") { skip = true; }
                if t.starts_with("/script") || t.starts_with("/style") { skip = false; }
                if t.starts_with("br") || t.starts_with("p") || t.starts_with("/p")
                    || t.starts_with("div") || t.starts_with("/div") || t.starts_with("li")
                    || t.starts_with("h1") || t.starts_with("h2") || t.starts_with("h3")
                    || t.starts_with("tr") { s.push('\n'); }
                if t.starts_with("li") { s.push_str("- "); }
                tag.clear();
            } else if tag.len() < 32 { tag.push(c); }
            continue;
        }
        if c == '<' { in_tag = true; tag.clear(); continue; }
        if skip { continue; }
        s.push(c);
    }
    let s = s.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<")
        .replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&mdash;", "-");
    let mut out = Vec::new();
    for line in s.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if out.last().map(|l: &String| !l.is_empty()).unwrap_or(false) { out.push(String::new()); }
        } else {
            let mut cur = line.as_str();
            while cur.len() > 100 {
                let cut = cur[..100].rfind(' ').unwrap_or(100);
                out.push(cur[..cut].to_string());
                cur = cur[cut..].trim_start();
            }
            if !cur.is_empty() { out.push(cur.to_string()); }
        }
        if out.len() > 400 { break; }
    }
    if out.is_empty() { out.push("(empty page)".into()); }
    out
}

pub struct State {
    pub search_query: String,
    pub display_resolution: usize,
    pub dpi: usize,
    pub display_menu: u8,
    pub requested_resolution: Option<(i32, i32)>,
    pub unit_input: String,
    pub unit_kind: usize,
    pub password: String,
    pub rps: RpsState,
    pub notes: String,
    pub term_lines: Vec<String>,
    pub term_input: String,
    pub calc: Calc,
    pub files: FilesState,
    pub paint: Surface,
    pub paint_color: u32,
    pub stopwatch: Stopwatch,
    pub timer: TimerState,
    pub todo: Vec<(String, bool)>,
    pub todo_input: String,
    pub browser: BrowserState,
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
    pub snake: SnakeState,
    pub mines: MinesState,
    pub mail_sel: usize,
    pub camera_seed: u64,
    pub music_level: f32,
    pub g2048: G2048,
    pub pong: PongState,
    pub memory: MemoryState,
    pub gallery_sel: usize,
    pub wc_sel: usize,
    pub stocks_sel: usize,
    pub tetris: Tetris,
    pub breakout: Breakout,
    pub whack: Whack,
    pub typing: Typing,
    pub puzzle: Puzzle15,
    pub simon: Simon,
    pub metronome: Metronome,
    pub audio: Audio,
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
            search_query: String::new(),
            display_resolution: 1,
            dpi: 0,
            display_menu: 0,
            requested_resolution: None,
            unit_input: "1".into(),
            unit_kind: 0,
            password: random_password(16),
            rps: RpsState::new(),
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
            timer: TimerState::new(),
            todo: vec![
                ("Port the Windows-11 shell to Linux".into(), true),
                ("Transfer bitmap + vector fonts".into(), true),
                ("Wire the appliance build".into(), false),
                ("Add Wine for .exe".into(), false),
            ],
            todo_input: String::new(),
            browser: BrowserState::new(),
            dice: 6,
            coin: false,
            picker: (37, 99, 235),
            kb_last: String::new(),
            sound_on: true,
            media_playing: false,
            media_track: 0,
            accent: 0x0078D4,
            dark: true,
            show_fps: true,
            status: "Ready".into(),
            cal: (tp.y, tp.mon),
            ttt: [0; 9],
            ttt_turn: 1,
            snake: SnakeState::new(),
            mines: MinesState::new(),
            mail_sel: 0,
            camera_seed: 1234567,
            music_level: 0.0,
            g2048: G2048::new(),
            pong: PongState::new(),
            memory: MemoryState::new(),
            gallery_sel: 0,
            wc_sel: 0,
            stocks_sel: 0,
            tetris: Tetris::new(),
            breakout: Breakout::new(),
            whack: Whack::new(),
            typing: Typing::new(),
            puzzle: Puzzle15::new(),
            simon: Simon::new(),
            metronome: Metronome::new(),
            audio: Audio::open(),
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
            App::Snake => self.snake.reset(),
            App::Mines => self.mines.reset(),
            App::Camera => self.camera_seed = seed(),
            App::G2048 => self.g2048.reset(),
            App::Pong => self.pong.reset(),
            App::Memory => self.memory.reset(),
            App::Tetris => self.tetris.reset(),
            App::Breakout => self.breakout.reset(),
            App::Whack => self.whack.reset(),
            App::Typing => self.typing.reset(),
            App::Puzzle15 => self.puzzle.reset(),
            App::Simon => self.simon.reset(),
            _ => {}
        }
    }

    pub fn roll_dice(&mut self) {
        self.dice = (seed() % 6) as u32 + 1;
    }
    pub fn snap_camera(&mut self) {
        self.camera_seed = seed();
    }
    pub fn toggle_music(&mut self) {
        self.music_level = if self.music_level > 0.5 { 0.0 } else { 1.0 };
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
                self.term_lines.push("built-ins: help ls pwd cd date ver echo clear open dpi about browser ladybird".into());
                self.term_lines.push("anything else runs in /bin/sh; .exe files run through wine".into());
            }
            "browser" | "fetch" | "curl" | "wget" => {
                let url = cmd.split_whitespace().nth(1).unwrap_or("https://example.com");
                self.browser.fetch(url);
                self.term_lines.push(format!("browser: {}", self.browser.status));
                self.status = self.browser.status.clone();
            }
            "ladybird" => {
                let url = cmd.split_whitespace().nth(1).unwrap_or("https://example.com");
                let candidates = ["ladybird", "Ladybird", "ladybird-browser", "/usr/bin/ladybird", "/usr/local/bin/ladybird"];
                let mut launched = false;
                for c in candidates {
                    match std::process::Command::new(c).arg(url).spawn() {
                        Ok(_) => { self.term_lines.push(format!("launched {c} {url}")); launched = true; break; }
                        Err(_) => {}
                    }
                }
                if !launched {
                    self.browser.fetch(url);
                    self.term_lines.push("Ladybird not installed; loaded page in built-in browser instead.".into());
                    self.term_lines.push("Install Ladybird in the rootfs for a full graphical browser.".into());
                }
            }
            "wine" => {
                self.term_lines.push("wine: running .exe files needs wine in the rootfs".into());
                self.term_lines.push("install it on a full distro image (pacman -S wine / apt install wine)".into());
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
            "ver" => self.term_lines.push("Goose Shell 0.1.1 (Linux userspace, option B)".into()),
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
            other => {
                let _ = other;
                self.term_run(&cmd);
            }
        }
        if self.term_lines.len() > 400 {
            let cut = self.term_lines.len() - 400;
            self.term_lines.drain(0..cut);
        }
        self.status = format!("Ran '{cmd}'");
    }

    /// Run a command line in /bin/sh and capture its output. `.exe` targets
    /// go through Wine when it is installed in the rootfs.
    fn term_run(&mut self, cmd: &str) {
        let lower = cmd.to_lowercase();
        let first = lower.split_whitespace().next().unwrap_or("");
        let exe = lower.ends_with(".exe") || first.ends_with(".exe");
        let goose = lower.ends_with(".goose") || first.ends_with(".goose");
        let full = if exe {
            // Try wine first; for C#/.NET managed exes also try mono.
            let wine = ["/usr/bin/wine", "/usr/local/bin/wine", "/bin/wine", "/usr/bin/wine64"]
                .iter().copied().find(|p| std::path::Path::new(p).exists());
            let mono = ["/usr/bin/mono", "/usr/local/bin/mono", "/bin/mono"]
                .iter().copied().find(|p| std::path::Path::new(p).exists());
            if let Some(w) = wine {
                format!("{w} {cmd}")
            } else if let Some(m) = mono {
                format!("{m} {cmd}")
            } else {
                self.term_lines.push("No .exe runtime found. Install wine (Windows/C# apps) or mono (C#/.NET exe) in the image.".into());
                return;
            }
        } else if goose {
            let interp = ["/usr/bin/goose", "/usr/local/bin/goose", "/bin/goose"]
                .iter().copied().find(|p| std::path::Path::new(p).exists());
            match interp {
                Some(g) => format!("{g} {cmd}"),
                None => { self.term_lines.push("Goose language interpreter not found (.goose). Install `goose` or run via GoOS.".into()); return; }
            }
        } else {
            cmd.to_string()
        };
        match std::process::Command::new("/bin/sh").arg("-c").arg(&full).output() {
            Ok(o) => {
                for l in String::from_utf8_lossy(&o.stdout).lines() {
                    self.term_lines.push(l.to_string());
                }
                for l in String::from_utf8_lossy(&o.stderr).lines() {
                    self.term_lines.push(l.to_string());
                }
                if !o.status.success() {
                    self.term_lines.push(format!("[exit {}]", o.status.code().unwrap_or(-1)));
                }
            }
            Err(e) => self.term_lines.push(format!("{cmd}: {e}")),
        }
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
