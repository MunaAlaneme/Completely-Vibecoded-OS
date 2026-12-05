//! Shared app drawing helpers.

use crate::font::{self, Size};
use crate::state::State;
use crate::surface::{Rect, Surface};
use crate::widgets;

pub fn bg(surf: &mut Surface, r: Rect, st: &State) {
    surf.fill(r, widgets::content_bg(st));
}

pub fn header(surf: &mut Surface, r: Rect, title: &str, st: &State) -> Rect {
    font::draw(surf, r.x + 14, r.y + 9, title, Size::Title, widgets::text(st));
    surf.hline(r.x + 12, r.y + 38, r.w - 24, if st.dark { 0x00334455 } else { 0x00D7DDE5 });
    Rect::new(r.x, r.y + 44, r.w, r.h - 44)
}

pub fn section(surf: &mut Surface, x: i32, y: i32, text: &str, st: &State) {
    font::draw(surf, x, y, text, Size::Small, widgets::muted(st));
}

pub fn kv(surf: &mut Surface, r: Rect, key: &str, value: &str, st: &State) {
    font::draw_in(surf, r, r.x, r.y + (r.h - Size::Body.px()) / 2, key, Size::Body, widgets::muted(st));
    font::draw_right(
        surf,
        r.right() - 4,
        r.y + (r.h - Size::Body.px()) / 2,
        value,
        Size::Body,
        widgets::text(st),
    );
}

pub fn read_file(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

pub fn meminfo() -> Option<(u64, u64)> {
    let s = read_file("/proc/meminfo")?;
    let mut total = 0u64;
    let mut avail = 0u64;
    for line in s.lines() {
        if let Some(v) = line.strip_prefix("MemTotal:") {
            total = parse_kb(v);
        } else if let Some(v) = line.strip_prefix("MemAvailable:") {
            avail = parse_kb(v);
        }
    }
    if total == 0 {
        None
    } else {
        Some((total, avail))
    }
}

fn parse_kb(s: &str) -> u64 {
    s.trim()
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

pub fn cpu_count() -> usize {
    read_file("/proc/cpuinfo")
        .map(|s| s.lines().filter(|l| l.starts_with("processor")).count())
        .unwrap_or(0)
}

pub fn human(bytes: u64) -> String {
    const U: [&str; 5] = ["B", "K", "M", "G", "T"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", bytes, U[0])
    } else {
        format!("{:.1}{}", v, U[i])
    }
}

pub fn truncate(s: &str, width: i32, size: Size) -> String {
    if font::width(s, size) <= width {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        let mut t = out.clone();
        t.push(c);
        t.push('\u{2026}');
        if font::width(&t, size) > width {
            break;
        }
        out.push(c);
    }
    out.push('\u{2026}');
    out
}

/// File/folder tile glyph.
pub fn file_icon(surf: &mut Surface, x: i32, y: i32, dir: bool, color: u32) {
    if dir {
        surf.rounded(Rect::new(x, y + 2, 16, 12), 2, color);
        surf.fill(Rect::new(x + 2, y, 7, 3), color);
    } else {
        surf.rounded(Rect::new(x + 1, y, 12, 15), 2, color);
        surf.fill(Rect::new(x + 3, y + 4, 8, 1), 0x00FFFFFF);
        surf.fill(Rect::new(x + 3, y + 7, 8, 1), 0x00FFFFFF);
        surf.fill(Rect::new(x + 3, y + 10, 6, 1), 0x00FFFFFF);
    }
}

pub fn scrollbar(surf: &mut Surface, track: Rect, visible: i32, total: i32, pos: i32, st: &State) {
    if total <= visible || visible <= 0 {
        return;
    }
    surf.rounded(track, 3, if st.dark { 0x00263040 } else { 0x00DDE3EA });
    let h = (track.h * visible / total).max(18);
    let max = (track.h - h).max(0);
    let off = (pos * max / (total - visible).max(1)).clamp(0, max);
    surf.rounded(Rect::new(track.x, track.y + off, track.w, h), 3, 0x008A94A6);
}

pub fn fmt_hex(c: u32) -> String {
    format!("#{:02X}{:02X}{:02X}", (c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF)
}
