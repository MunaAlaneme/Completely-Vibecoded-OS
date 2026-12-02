//! Real **apps** for the Goose UI. Opening an app opens a macOS-style window;
//! apps have actual content and, where possible, actual behavior.

#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq)]
pub enum AppKind {
    Shutdown,
    Terminal,
    Files,
    Browser,
    Sound,
    Network,
    Settings,
    About,
    Calculator,
    Notes,
    Paint,
    Monitor,
    Clock,
    Weather,
    Todo,
    Editor,
    TaskMgr,
    Registry,
    Games,
    SysInfo,
}

impl AppKind {
    pub fn from_name(name: &str) -> AppKind {
        match name {
            "TERMINAL" => AppKind::Terminal,
            "FILES" => AppKind::Files,
            "BROWSER" => AppKind::Browser,
            "SOUND" => AppKind::Sound,
            "NETWORK" => AppKind::Network,
            "SETTINGS" => AppKind::Settings,
            "CALC" | "CALCULATOR" => AppKind::Calculator,
            "NOTES" => AppKind::Notes,
            "PAINT" => AppKind::Paint,
            "MONITOR" => AppKind::Monitor,
            "CLOCK" => AppKind::Clock,
            "WEATHER" => AppKind::Weather,
            "TODO" => AppKind::Todo,
            "EDITOR" => AppKind::Editor,
            "TASKMGR" | "TASK MANAGER" => AppKind::TaskMgr,
            "REGISTRY" | "REGEDIT" => AppKind::Registry,
            "GAMES" | "GAME" => AppKind::Games,
            "SYSINFO" | "SYSTEM INFO" => AppKind::SysInfo,
            _ => AppKind::About,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            AppKind::Terminal => "Terminal",
            AppKind::Files => "Files",
            AppKind::Browser => "Browser",
            AppKind::Sound => "Sound",
            AppKind::Network => "Network",
            AppKind::Settings => "Settings",
            AppKind::About => "About This OS",
            AppKind::Shutdown => "Shut Down",
            AppKind::Calculator => "Calculator",
            AppKind::Notes => "Notes",
            AppKind::Paint => "Paint",
            AppKind::Monitor => "System Monitor",
            AppKind::Clock => "Clock",
            AppKind::Weather => "Weather",
            AppKind::Todo => "Todo",
            AppKind::Editor => "Editor",
            AppKind::TaskMgr => "Task Manager",
            AppKind::Registry => "Registry",
            AppKind::Games => "Games",
            AppKind::SysInfo => "System Info",
        }
    }
    pub fn color(self) -> u32 {
        match self {
            AppKind::Terminal => 0x001F2933,
            AppKind::Files => 0x002563EB,
            AppKind::Browser => 0x00059669,
            AppKind::Sound => 0x00DB2777,
            AppKind::Network => 0x000D9488,
            AppKind::Settings => 0x007C3AED,
            AppKind::About => 0x00EF4444,
            AppKind::Shutdown => 0x00991B1B,
            AppKind::Calculator => 0x004B5563,
            AppKind::Notes => 0x00EAB308,
            AppKind::Paint => 0x008B5CF6,
            AppKind::Monitor => 0x000EA5A4,
            AppKind::Clock => 0x001D4ED8,
            AppKind::Weather => 0x000284C7,
            AppKind::Todo => 0x0016A34A,
            AppKind::Editor => 0x00334155,
            AppKind::TaskMgr => 0x00B91C1C,
            AppKind::Registry => 0x007C3AED,
            AppKind::Games => 0x00DB2777,
            AppKind::SysInfo => 0x000EA5A4,
        }
    }
    pub fn default_size(self) -> (i32, i32) {
        match self {
            AppKind::Terminal => (560, 360),
            AppKind::Files => (460, 360),
            AppKind::Browser => (620, 420),
            AppKind::Sound => (420, 300),
            AppKind::Network => (460, 320),
            AppKind::Settings => (460, 360),
            AppKind::About => (420, 300),
            AppKind::Shutdown => (300, 200),
            AppKind::Calculator => (280, 280),
            AppKind::Notes => (380, 300),
            AppKind::Paint => (420, 320),
            AppKind::Monitor => (460, 320),
            AppKind::Clock => (300, 300),
            AppKind::Weather => (360, 320),
            AppKind::Todo => (360, 360),
            AppKind::Editor => (520, 360),
            AppKind::TaskMgr => (480, 340),
            AppKind::Registry => (440, 360),
            AppKind::Games => (360, 320),
            AppKind::SysInfo => (420, 320),
        }
    }
}
