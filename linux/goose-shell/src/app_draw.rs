//! App rendering: dispatch + "document/system" apps.

use crate::app_common as C;
use crate::app_layout as L;
use crate::font::{self, Size};
use crate::state::{days_in_month, first_wday, App, State};
use crate::surface::{Rect, Surface};
use crate::widgets;

pub fn draw_app(surf: &mut Surface, r: Rect, app: App, st: &State, mouse: (i32, i32)) {
    if r.w < 40 || r.h < 30 {
        return;
    }
    match app {
        App::Terminal | App::Console2 => draw_terminal(surf, r, st),
        App::Files => draw_files(surf, r, st),
        App::Browser => draw_browser(surf, r, st),
        App::Settings | App::Theme => draw_settings(surf, r, st, mouse),
        App::Notes | App::Notes2 | App::Editor | App::Notepad => draw_notes(surf, r, app, st),
        App::TaskMgr => draw_taskmgr(surf, r, st),
        App::Registry => draw_registry(surf, r, st),
        App::SysInfo | App::Disks => draw_sysinfo(surf, r, st),
        App::Network => draw_network(surf, r, st),
        App::Sound => draw_sound(surf, r, st, mouse),
        App::About => draw_about(surf, r, st),
        App::RecycleBin => draw_recycle(surf, r, st),
        App::Shutdown => draw_shutdown(surf, r, st, mouse),
        _ => crate::app_fun_draw::draw_fun(surf, r, app, st, mouse),
    }
}

fn draw_terminal(surf: &mut Surface, r: Rect, st: &State) {
    surf.fill(r, 0x000B0F14);
    let lh = 16;
    let max = ((r.h - 30) / lh).max(1) as usize;
    let start = st.term_lines.len().saturating_sub(max);
    let mut y = r.y + 8;
    for line in &st.term_lines[start..] {
        font::draw_in(surf, r, r.x + 10, y, line, Size::Small, 0x00C9F7D3);
        y += lh;
    }
    let prompt = format!("$ {}", st.term_input);
    font::draw_in(surf, r, r.x + 10, y, &prompt, Size::Small, 0x007CFF9A);
    let cx = r.x + 13 + font::width(&prompt, Size::Small);
    if (st.snap.frames / 30) % 2 == 0 {
        surf.fill(Rect::new(cx, y, 7, 12), 0x007CFF9A);
    }
}

fn draw_files(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let bar = L::files_toolbar(r);
    surf.rounded(bar, 6, widgets::field(st));
    surf.border(bar, 6, 0x00FFFFFF, if st.dark { 20 } else { 80 });
    font::draw_in(
        surf,
        bar,
        bar.x + 10,
        bar.y + (bar.h - Size::Body.px()) / 2,
        &C::truncate(&st.files.path_text(), bar.w - 70, Size::Body),
        Size::Body,
        widgets::text(st),
    );
    font::draw_right(
        surf,
        bar.right() - 8,
        bar.y + (bar.h - Size::Body.px()) / 2,
        &format!("{} items", st.files.entries.len()),
        Size::Small,
        widgets::muted(st),
    );
    let list = L::files_list(r);
    surf.fill(list, widgets::field(st));
    if !st.files.err.is_empty() {
        font::draw(surf, list.x + 10, list.y + 10, &st.files.err, Size::Body, 0x00EF4444);
        return;
    }
    let rowh = L::FILES_ROW;
    let visible = (list.h / rowh).max(1);
    let start = st.files.scroll.max(0);
    for row in 0..visible {
        let idx = (start + row) as usize;
        if idx >= st.files.entries.len() {
            break;
        }
        let e = &st.files.entries[idx];
        let rr = Rect::new(list.x, list.y + row * rowh, list.w, rowh);
        if idx == st.files.sel {
            surf.fill(rr, 0x003B82F6);
        } else if row % 2 == 1 {
            surf.blend_rect(rr, 0x00FFFFFF, 8);
        }
        C::file_icon(
            surf,
            rr.x + 8,
            rr.y + 5,
            e.dir,
            if e.dir { 0x00F6C445 } else { 0x008FC4FF },
        );
        let col = if idx == st.files.sel { 0x00FFFFFF } else { widgets::text(st) };
        font::draw_in(
            surf,
            rr,
            rr.x + 32,
            rr.y + (rowh - Size::Body.px()) / 2,
            &e.name,
            Size::Body,
            col,
        );
        if !e.dir {
            font::draw_right(
                surf,
                rr.right() - 8,
                rr.y + (rowh - Size::Small.px()) / 2,
                &C::human(e.size),
                Size::Small,
                if idx == st.files.sel { 0x00E5EDFF } else { widgets::muted(st) },
            );
        }
    }
    let total = st.files.entries.len() as i32;
    C::scrollbar(
        surf,
        Rect::new(list.right() - 7, list.y + 2, 5, list.h - 4),
        total,
        total,
        st.files.scroll,
        st,
    );
    font::draw(
        surf,
        r.x + 12,
        r.bottom() - 16,
        &st.status,
        Size::Small,
        widgets::muted(st),
    );
}

fn draw_browser(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let bar = Rect::new(r.x + 10, r.y + 10, r.w - 20, 34);
    surf.rounded(bar, 17, widgets::field(st));
    surf.border(bar, 17, 0x00FFFFFF, if st.dark { 24 } else { 80 });
    font::draw_in(surf, bar, bar.x + 14, bar.y + 9, "goose://home", Size::Body, widgets::muted(st));
    let body = Rect::new(r.x + 24, r.y + 58, r.w - 48, r.h - 70);
    font::draw(surf, body.x, body.y, "Goose Browser", Size::Display, widgets::text(st));
    let lines = crate::state::wrap_text(
        "This page is rendered by the userspace shell, not a web engine.\n\n\
         The Windows-11 UI, the anti-aliased Product Sans bitmap atlas, and the \
         Blue Bliss wallpaper were transferred from Goose OS into this Linux app.\n\n\
         Add WebKitGTK or Ladybird as a separate process for real web content.",
        body.w,
        Size::Body,
    );
    let mut y = body.y + 44;
    for l in lines {
        font::draw_in(surf, body, body.x, y, &l, Size::Body, widgets::text(st));
        y += 20;
    }
    let _ = st;
}

fn draw_settings(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Settings", st);
    C::section(surf, body.x + 16, body.y + 4, "Accent color", st);
    for (i, sw) in L::accent_swatches(body).iter().enumerate() {
        surf.rounded(*sw, 8, L::ACCENTS[i]);
        if st.accent == L::ACCENTS[i] {
            surf.border(sw.inset(-2), 10, 0x00FFFFFF, 220);
        }
        if sw.contains(mouse.0, mouse.1) {
            surf.border(*sw, 8, 0x00FFFFFF, 120);
        }
    }
    let tg = L::settings_toggles(body);
    let labels = ["Dark mode", "Show FPS", "Sound"];
    let on = [st.dark, st.show_fps, st.sound_on];
    for i in 0..3 {
        let y = tg[i].y;
        font::draw(surf, body.x + 16, y + 4, labels[i], Size::Body, widgets::text(st));
        widgets::toggle(surf, tg[i], on[i], st);
    }
    let info_y = body.y + 240;
    C::section(surf, body.x + 16, info_y, "Display", st);
    let mut y = info_y + 22;
    let rows = [
        ("Resolution", format!("{} x {}", surf.w, surf.h)),
        ("Backend", st.backend.clone()),
        ("DPI scale", "1.0 (native framebuffer)".into()),
        ("Font", "Product Sans 11/14/18/26 bitmap".into()),
    ];
    for (k, v) in rows {
        let rr = Rect::new(body.x + 16, y, body.w - 32, 24);
        C::kv(surf, rr, k, &v, st);
        y += 24;
    }
    font::draw(
        surf,
        body.x + 16,
        body.bottom() - 22,
        "Changes apply immediately.",
        Size::Small,
        widgets::muted(st),
    );
}

fn draw_notes(surf: &mut Surface, r: Rect, app: App, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, app.title(), st);
    let page = Rect::new(body.x + 12, body.y + 10, body.w - 24, body.h - 34);
    surf.fill(page, widgets::field(st));
    surf.border(page, 4, 0x00FFFFFF, if st.dark { 20 } else { 80 });
    let lines = crate::state::wrap_text(&st.notes, page.w - 20, Size::Body);
    let mut y = page.y + 8;
    for l in lines {
        if y > page.bottom() - 20 {
            break;
        }
        font::draw_in(surf, page, page.x + 10, y, &l, Size::Body, widgets::text(st));
        y += 20;
    }
    if (st.snap.frames / 30) % 2 == 0 {
        let last = st.notes.rsplit('\n').next().unwrap_or("");
        let w = font::width(last, Size::Body).min(page.w - 20);
        surf.fill(Rect::new(page.x + 10 + w, y - 16, 2, 16), st.accent);
    }
    font::draw(
        surf,
        page.x + 2,
        body.bottom() - 16,
        &format!("{} chars", st.notes.chars().count()),
        Size::Small,
        widgets::muted(st),
    );
}

fn draw_taskmgr(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Task Manager", st);
    font::draw(surf, body.x + 16, body.y + 8, &format!("{:.0} FPS", st.snap.fps), Size::Display, st.accent);
    font::draw(
        surf,
        body.x + 16,
        body.y + 44,
        &format!("{} frames  |  {:.1}s uptime  |  {} windows", st.snap.frames, st.snap.uptime, st.snap.windows.len()),
        Size::Small,
        widgets::muted(st),
    );
    let mut y = body.y + 74;
    let hdr = Rect::new(body.x + 16, y, body.w - 32, 22);
    font::draw(surf, hdr.x, y, "App", Size::Small, widgets::muted(st));
    font::draw_right(surf, hdr.right() - 90, y, "State", Size::Small, widgets::muted(st));
    surf.hline(hdr.x, y + 20, hdr.w, if st.dark { 0x00304052 } else { 0x00D8DEE7 });
    y += 26;
    for (app, min) in &st.snap.windows {
        let rr = Rect::new(body.x + 16, y, body.w - 32, 24);
        if rr.bottom() > body.bottom() - 10 {
            break;
        }
        widgets::app_icon(surf, Rect::new(rr.x, rr.y + 2, 20, 20), *app, st);
        font::draw(surf, rr.x + 28, y + 4, app.title(), Size::Body, widgets::text(st));
        font::draw_right(
            surf,
            rr.right() - 8,
            y + 4,
            if *min { "Minimized" } else { "Running" },
            Size::Small,
            if *min { widgets::muted(st) } else { 0x0034D399 },
        );
        y += 24;
    }
}

fn draw_registry(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Registry (shell settings)", st);
    let rows = [
        ("HKCU\\Software\\Goose\\Shell", "Accent", C::fmt_hex(st.accent)),
        ("HKCU\\Software\\Goose\\Shell", "DarkMode", st.dark.to_string()),
        ("HKCU\\Software\\Goose\\Shell", "ShowFps", st.show_fps.to_string()),
        ("HKCU\\Software\\Goose\\Shell", "Backend", st.backend.clone()),
        ("HKCU\\Software\\Goose\\Shell", "Font", "Product Sans".into()),
        ("HKCU\\Software\\Goose\\Shell", "Taskbar", "Centered".into()),
        ("HKCU\\Software\\Goose\\Shell", "Wallpaper", "BlueBliss".into()),
    ];
    let mut y = body.y + 10;
    for (k, n, v) in rows {
        let rr = Rect::new(body.x + 12, y, body.w - 24, 26);
        surf.blend_rect(rr, 0x00FFFFFF, if st.dark { 8 } else { 40 });
        font::draw_in(surf, rr, rr.x + 8, y + 5, &format!("{k}\\{n}"), Size::Small, widgets::muted(st));
        font::draw_right(surf, rr.right() - 8, y + 5, &v, Size::Small, widgets::text(st));
        y += 28;
    }
}

fn draw_sysinfo(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "System Info", st);
    let mut y = body.y + 10;
    let (cpus, mem) = (C::cpu_count(), C::meminfo());
    let rows: Vec<(String, String)> = vec![
        ("OS".into(), "Goose Shell on Linux (userspace)".into()),
        ("Architecture".into(), std::env::consts::ARCH.into()),
        ("CPU cores".into(), if cpus == 0 { "n/a".into() } else { cpus.to_string() }),
        (
            "Memory".into(),
            match mem {
                Some((t, a)) => format!("{} total / {} available", C::human(t * 1024), C::human(a * 1024)),
                None => "n/a".into(),
            },
        ),
        ("Backend".into(), st.backend.clone()),
        ("Font".into(), "Product Sans bitmap (AA)".into()),
        ("UI".into(), "Windows 11 style, 240 FPS target".into()),
    ];
    for (k, v) in rows {
        let rr = Rect::new(body.x + 14, y, body.w - 28, 26);
        C::kv(surf, rr, &k, &v, st);
        y += 27;
    }
    if let Some((t, a)) = mem {
        let used = t.saturating_sub(a);
        let bar = Rect::new(body.x + 14, y + 8, body.w - 28, 14);
        surf.rounded(bar, 7, if st.dark { 0x002A3648 } else { 0x00D9DFE8 });
        let frac = (used as f64 / t as f64) as f32;
        surf.rounded(
            Rect::new(bar.x, bar.y, ((bar.w as f32 * frac) as i32).max(8), bar.h),
            7,
            st.accent,
        );
        font::draw(
            surf,
            bar.x,
            bar.bottom() + 6,
            &format!("{} used of {}", C::human(used * 1024), C::human(t * 1024)),
            Size::Small,
            widgets::muted(st),
        );
    }
}

fn draw_network(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Network", st);
    let txt = C::read_file("/proc/net/dev").unwrap_or_default();
    let mut y = body.y + 8;
    let hdr = Rect::new(body.x + 12, y, body.w - 24, 22);
    font::draw(surf, hdr.x, y, "Interface", Size::Small, widgets::muted(st));
    font::draw_right(surf, hdr.right() - 150, y, "RX", Size::Small, widgets::muted(st));
    font::draw_right(surf, hdr.right() - 8, y, "TX", Size::Small, widgets::muted(st));
    y += 24;
    let mut any = false;
    for line in txt.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else { continue };
        let name = name.trim();
        if name == "lo" {
            continue;
        }
        let nums: Vec<&str> = rest.split_whitespace().collect();
        if nums.len() < 9 {
            continue;
        }
        let rx: u64 = nums[0].parse().unwrap_or(0);
        let tx: u64 = nums[8].parse().unwrap_or(0);
        let rr = Rect::new(body.x + 12, y, body.w - 24, 26);
        surf.blend_rect(rr, 0x00FFFFFF, if st.dark { 6 } else { 40 });
        widgets::dot(surf, rr.x + 10, rr.y + 13, 4, 0x0034D399);
        font::draw(surf, rr.x + 22, y + 5, name, Size::Body, widgets::text(st));
        font::draw_right(surf, rr.right() - 150, y + 5, &C::human(rx), Size::Small, widgets::muted(st));
        font::draw_right(surf, rr.right() - 8, y + 5, &C::human(tx), Size::Small, widgets::muted(st));
        y += 28;
        any = true;
    }
    if !any {
        font::draw(surf, body.x + 14, y + 8, "No non-loopback interfaces found.", Size::Body, widgets::muted(st));
    }
}

fn draw_sound(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Sound", st);
    let cx = body.x + body.w / 2;
    let cy = body.y + 70;
    // speaker glyph
    surf.rounded(Rect::new(cx - 34, cy - 14, 18, 28), 3, st.accent);
    surf.fill(Rect::new(cx - 18, cy - 8, 12, 16), st.accent);
    for i in 1..=3 {
        let rad = 10 + i * 8;
        for a in -50..=50 {
            let t = a as f32 * 3.14159 / 180.0;
            let x = cx + 2 + (rad as f32 * t.cos()) as i32;
            let y = cy + (rad as f32 * t.sin()) as i32;
            surf.put(x, y, st.accent);
        }
    }
    let label = if st.sound_on { "Output enabled" } else { "Muted" };
    font::draw_centered(surf, cx, cy + 46, label, Size::Body, widgets::text(st));
    let tg = Rect::new(cx - 22, cy + 74, 44, 22);
    widgets::toggle(surf, tg, st.sound_on, st);
    font::draw(
        surf,
        body.x + 16,
        body.bottom() - 40,
        "Backend: userspace demo (no audio device opened).",
        Size::Small,
        widgets::muted(st),
    );
    let _ = mouse;
}

fn draw_about(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let cx = r.x + r.w / 2;
    widgets::app_icon(surf, Rect::new(cx - 36, r.y + 20, 72, 72), App::About, st);
    font::draw_centered(surf, cx, r.y + 104, "Goose Shell", Size::Display, widgets::text(st));
    font::draw_centered(surf, cx, r.y + 136, "Windows-11-style shell for Linux", Size::Body, widgets::muted(st));
    let lines = [
        "Version 0.1.0 (option B)",
        "Kernel: Linux (x86_64 / x86)",
        "Font: Product Sans bitmap atlas, transferred",
        "Wallpaper: Blue Bliss, transferred",
        "Apps: 32",
        "Renders into the Linux framebuffer.",
    ];
    let mut y = r.y + 180;
    for l in lines {
        font::draw_centered(surf, cx, y, l, Size::Body, widgets::text(st));
        y += 24;
    }
}

fn draw_recycle(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let cx = r.x + r.w / 2;
    let cy = r.y + r.h / 2 - 20;
    surf.rounded(Rect::new(cx - 34, cy - 24, 68, 54), 8, widgets::panel(st));
    surf.fill(Rect::new(cx - 40, cy - 32, 80, 10), widgets::panel(st));
    surf.fill(Rect::new(cx - 10, cy - 40, 20, 8), widgets::panel(st));
    font::draw_centered(surf, cx, cy + 48, "Recycle Bin is empty", Size::Title, widgets::text(st));
    font::draw_centered(surf, cx, cy + 76, "Deleted items would appear here.", Size::Body, widgets::muted(st));
}

fn draw_shutdown(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let _ = mouse;
    let cx = r.x + r.w / 2;
    font::draw_centered(surf, cx, r.y + 34, "Power", Size::Display, widgets::text(st));
    font::draw_centered(surf, cx, r.y + 70, "Choose what to do", Size::Body, widgets::muted(st));
    let bx = r.x + 40;
    let by = r.y + 120;
    let bw = r.w - 80;
    let _ = mouse;
    widgets::button(surf, Rect::new(bx, by, bw, 44), "Restart", widgets::panel(st), widgets::text(st), false, st);
    widgets::button(
        surf,
        Rect::new(bx, by + 56, bw, 44),
        "Shut down",
        0x00DC2626,
        0x00FFFFFF,
        false,
        st,
    );
    font::draw_centered(surf, cx, r.bottom() - 28, "The shell exits cleanly.", Size::Small, widgets::muted(st));
}

// keep imports used even when refactoring arms
#[allow(dead_code)]
fn _unused(st: &State) -> (i32, u32) {
    let _ = days_in_month(2024, 2);
    let _ = first_wday(2024, 2);
    (L::CALC_KEYS.len() as i32, st.accent)
}
