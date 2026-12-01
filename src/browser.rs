//! **Browser** app. Honest scope: no TCP/TLS + no full HTML engine in no_std
//! 100 MB i386. Minimal **HTML -> text** renderer + address bar + local pages.
//! Wired e1000 exists but no TCP/HTTP; can load local FS pages + `goose-os://`.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone)]
pub struct Page { pub url: String, pub title: String, pub text: Vec<String>, }

impl Page {
    pub fn home() -> Page { Page { url: "goose-os://home".into(), title: "Goose OS".into(), text: alloc::vec![
        "WELCOME TO GOOSE OS".into(), "Rust + C + C++ + asm + Goose + Python".into(),
        "sound + wifi + .exe + fs + 120fps + liquid glass".into(), "CPU + memory + DPI + resizable".into(),
        "Links: goose-os://about  goose-os://apps  goose-os://source".into()] } }
    pub fn about() -> Page { Page { url: "goose-os://about".into(), title: "About".into(), text: alloc::vec!["Completely Vibecoded OS".into(),"engine: Goose".into(),"100 MB".into(),"Rust no_std kernel + C/C++/asm".into()] } }
    pub fn apps() -> Page { Page { url: "goose-os://apps".into(), title: "Apps".into(), text: alloc::vec!["Terminal, Files, Browser, Sound".into(),"Network, Settings, Calculator".into(),"Notes, Paint, Monitor, Clock".into(),"Weather, Todo, Editor".into()] } }
    pub fn source() -> Page { Page { url: "goose-os://source".into(), title: "Source".into(), text: alloc::vec!["src/main.rs, src/ui.rs, src/apps.rs".into(),"src/browser.rs (Rust HTML renderer)".into(),"src/asm/cursor.s (xdos arrow)".into(),"tools/build.py, tools/run.sh".into()] } }
}

pub const PAGES: [&str; 4] = ["goose-os://home", "goose-os://about", "goose-os://apps", "goose-os://source"];

/// Minimal HTML -> plain text lines (strip tags, extract `<title>`, block tags -> newline).
pub fn render_html(html: &str) -> (String, Vec<String>) {
    let mut title = String::new(); let mut lines = Vec::new(); let mut cur = String::new();
    let b = html.as_bytes(); let mut i = 0; let mut in_tag = false; let mut tag = String::new();
    let mut in_title = false;
    while i < b.len() {
        let c = b[i] as char;
        if in_tag {
            if c == '>' {
                in_tag = false; let t = tag.trim().to_lowercase();
                let block = matches!(t.as_str(), "p"|"/p"|"br"|"/br"|"div"|"/div"|"h1"|"/h1"|"h2"|"/h2"|"h3"|"/h3"|"li"|"/li"|"ul"|"/ul"|"tr"|"td"|"hr"|"body"|"section");
                if block { flush(&mut cur, &mut lines); }
                if t == "title" { in_title = true; } if t == "/title" { in_title = false; }
                tag.clear();
            } else { tag.push(c); }
        } else if c == '<' { in_tag = true; }
        else { if in_title { title.push(c); } else { cur.push(c); } }
        i += 1;
    }
    flush(&mut cur, &mut lines);
    // entities
    for l in lines.iter_mut() { *l = l.replace("&amp;","&").replace("&lt;","<").replace("&gt;",">").replace("&quot;","\"").replace("&#39;","'").replace("&nbsp;"," "); }
    if title.is_empty() { title = "Goose Browser".into(); }
    (title.trim().to_string(), lines)
}

fn flush(cur: &mut String, lines: &mut Vec<String>) { let t = cur.trim().to_string(); if !t.is_empty() { lines.push(t); } cur.clear(); }

/// `goose-os://home`, `goose-os://about`, or load HTML from `fs` path.
pub fn navigate(url: &str) -> Page {
    match url.trim() {
        "goose-os://home" | "" | "goose-os:" => Page::home(),
        "goose-os://about" => Page::about(),
        "goose-os://apps" => Page::apps(),
        "goose-os://source" => Page::source(),
        _ => {
            // try local filesystem
            if let Ok(bytes) = crate::fs::vfs().read_file(url) {
                if let Ok(s) = core::str::from_utf8(&bytes) { let (title, text)=render_html(s); return Page{url:url.into(),title,text}; }
            }
            Page { url: url.into(), title: "Not found".into(), text: alloc::vec![alloc::format!("Cannot reach {} (no TCP/HTTP in kernel; local pages only)", url)] }
        }
    }
}
