//! Real **apps** for the Goose UI. Opening an app opens a macOS-style window;
//! apps have actual content and, where possible, actual behavior.

#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq)]
pub enum AppKind {
    Terminal,
    Files,
    Browser,
    Sound,
    Network,
    Settings,
    About,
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
        }
    }
    pub fn color(self) -> u32 {
        match self {
            AppKind::Terminal => 0x00222222,
            AppKind::Files => 0x002563EB,
            AppKind::Browser => 0x00059669,
            AppKind::Sound => 0x00DB2777,
            AppKind::Network => 0x00F59E0B,
            AppKind::Settings => 0x007C3AED,
            AppKind::About => 0x00EF4444,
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
        }
    }
}
