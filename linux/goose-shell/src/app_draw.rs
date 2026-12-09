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
        App::Ladybird => draw_ladybird(surf, r, st),
        App::Help => draw_help(surf, r, st),
        App::Downloads => draw_downloads(surf, r, st),
        App::Timer => draw_timer(surf, r, st, mouse),
        App::UnitConverter => draw_unit_converter(surf, r, st, mouse),
        App::PasswordGen => draw_password_gen(surf, r, st, mouse),
        App::RockPaperScissors => draw_rps(surf, r, st, mouse),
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
    let visible_n = (list.h / rowh).max(1);
    C::scrollbar(
        surf,
        Rect::new(list.right() - 7, list.y + 2, 5, list.h - 4),
        visible_n,
        total,
        st.files.scroll,
        st,
    );
    // File preview pane (text files; honest message for binary/unpreviewable).
    if !st.files.preview.is_empty() {
        let pv = if list.w > 480 {
            Rect::new(list.x + list.w / 2, list.y, list.w / 2, list.h)
        } else {
            Rect::new(list.x, list.y, list.w, list.h)
        };
        surf.fill(pv, widgets::field(st));
        surf.border(pv, 4, 0x00FFFFFF, if st.dark { 24 } else { 80 });
        let title = C::truncate(&st.files.preview_path, pv.w - 20, Size::Small);
        font::draw(surf, pv.x + 8, pv.y + 6, &title, Size::Small, widgets::muted(st));
        let mut py = pv.y + 26;
        let max_y = pv.bottom() - 10;
        let lines = crate::state::wrap_text(&st.files.preview, pv.w - 20, Size::Small);
        for l in lines {
            if py > max_y { break; }
            font::draw_in(surf, pv, pv.x + 8, py, &l, Size::Small, widgets::text(st));
            py += 14;
        }
    }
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
    let shown = if st.browser.url.is_empty() { "Search or enter URL".to_string() } else { format!("{}|", st.browser.url) };
    let col = if st.browser.url.is_empty() { widgets::muted(st) } else { widgets::text(st) };
    font::draw_in(surf, bar, bar.x + 14, bar.y + 9, &shown, Size::Body, col);
    let status = Rect::new(r.x + 10, r.y + 48, r.w - 20, 18);
    font::draw_in(surf, status, status.x + 4, status.y, &st.browser.status, Size::Small, widgets::muted(st));
    let body = Rect::new(r.x + 16, r.y + 70, r.w - 32, r.h - 82);
    surf.rounded(body, 10, widgets::field(st));
    let mut y = body.y + 10;
    let max_y = body.bottom() - 10;
    for l in st.browser.lines.iter().skip(st.browser.scroll) {
        if y > max_y { break; }
        font::draw_in(surf, body, body.x + 10, y, l, Size::Body, widgets::text(st));
        y += 18;
    }
}

fn draw_ladybird(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Ladybird Browser", st);
    let lines = [
        "Ladybird is the real graphical web browser (HTTPS).",
        "",
        "How to use:",
        "  • Run `ladybird https://example.com` in Terminal to launch it.",
        "  • If Ladybird is installed in the image, it opens as a native app.",
        "  • If not installed, Goose falls back to the built-in HTTPS fetcher.",
        "",
        "Built-in Browser app also supports:",
        "  • Type a URL or search term and press Enter",
        "  • HTTPS via curl/wget/busybox wget",
        "",
        "To package Ladybird: install it in the Linux rootfs/image build.",
    ];
    let mut y = body.y + 8;
    for l in lines {
        font::draw(surf, body.x + 12, y, l, Size::Body, widgets::text(st));
        y += 22;
    }
}

fn draw_help(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Help & Shortcuts", st);
    let lines = [
        "Start menu: click Start or press Esc. Type to search apps, Enter to open.",
        "Taskbar: click icons to open/switch/minimize. Clock opens Clock.",
        "Windows: drag title bar, drag edges to resize, buttons minimize/max/close.",
        "Browser: type URL/search in Browser app, Enter to load (HTTPS via curl/wget).",
        "Terminal: help, ls, pwd, cd, date, browser <url>, ladybird <url>, open <app>.",
        "Files: Up/Down + Enter. Paint: click/drag to draw.",
        "Settings: change accent, dark mode, FPS, sound.",
        "Power: use Start > Power/Restart/Lock, or the Power app.",
        "",
        "Performance: GOOSE_FPS=unlimited (default). On QEMU TCG emulation FPS is CPU-limited.",
    ];
    let mut y = body.y + 8;
    for l in lines {
        font::draw_in(surf, body, body.x + 12, y, l, Size::Small, widgets::text(st));
        y += 20;
    }
}

fn draw_downloads(surf: &mut Surface, r: Rect, st: &State) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Downloads / Fetches", st);
    font::draw(surf, body.x + 12, body.y + 8, "Last browser fetch:", Size::Body, widgets::muted(st));
    font::draw(surf, body.x + 12, body.y + 34, &st.browser.url, Size::Body, widgets::text(st));
    font::draw(surf, body.x + 12, body.y + 58, &st.browser.status, Size::Small, widgets::muted(st));
    font::draw(surf, body.x + 12, body.y + 92, "Use Terminal: browser https://example.com", Size::Small, widgets::muted(st));
    font::draw(surf, body.x + 12, body.y + 114, "Files are shown in the built-in Browser viewer.", Size::Small, widgets::muted(st));
}

fn draw_timer(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Timer", st);
    let time = st.timer.text();
    font::draw_centered(surf, body.x + body.w / 2, body.y + body.h / 2 - 60, &time, Size::Display, widgets::text(st));
    let status = if st.timer.running { "Running" } else if st.timer.remaining <= 0.0 { "Done" } else { "Paused" };
    font::draw_centered(surf, body.x + body.w / 2, body.y + body.h / 2 - 25, status, Size::Body, widgets::muted(st));
    let labels = [if st.timer.running { "Pause" } else { "Start" }, "Reset", "+1m", "-1m"];
    for (i, b) in L::timer_buttons(body).iter().enumerate() {
        let hot = b.contains(mouse.0, mouse.1);
        surf.rounded(*b, 8, if hot { widgets::field(st) } else { widgets::panel(st) });
        font::draw_centered(surf, b.x + b.w / 2, b.y + 8, labels[i], Size::Small, widgets::text(st));
    }
}

fn draw_unit_converter(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Unit Converter", st);
    let kinds = ["Length", "Weight", "Temperature"];
    let w = (body.w - 32 - 8 * 2) / 3;
    for (i, k) in kinds.iter().enumerate() {
        let b = Rect::new(body.x + 16 + i as i32 * (w + 8), body.y + 8, w, 30);
        let on = i == st.unit_kind;
        surf.rounded(b, 8, if on { st.accent } else { widgets::panel(st) });
        font::draw_centered(surf, b.x + b.w / 2, b.y + 8, k, Size::Small, widgets::text(st));
        let _ = mouse;
    }
    let field = Rect::new(body.x + 16, body.y + 52, body.w - 32, 34);
    surf.rounded(field, 8, widgets::field(st));
    let shown = if st.unit_input.is_empty() { "0" } else { &st.unit_input };
    font::draw(surf, field.x + 10, field.y + 9, shown, Size::Body, widgets::text(st));
    let value = st.unit_input.parse::<f64>().unwrap_or(0.0);
    let mut y = field.bottom() + 18;
    for (_, line) in crate::state::unit_conversions(st.unit_kind, value) {
        font::draw(surf, body.x + 18, y, &line, Size::Body, widgets::text(st));
        y += 26;
    }
}

fn draw_password_gen(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Password Generator", st);
    let field = Rect::new(body.x + 16, body.y + 20, body.w - 32, 44);
    surf.rounded(field, 10, widgets::field(st));
    let pw = if st.password.is_empty() { "(empty)" } else { &st.password };
    font::draw_centered(surf, field.x + field.w / 2, field.y + 14, pw, Size::Body, widgets::text(st));
    let b = Rect::new(body.x + body.w / 2 - 70, field.bottom() + 24, 140, 32);
    let hot = b.contains(mouse.0, mouse.1);
    surf.rounded(b, 9, if hot { widgets::field(st) } else { widgets::panel(st) });
    font::draw_centered(surf, b.x + b.w / 2, b.y + 9, "Regenerate", Size::Small, widgets::text(st));
    font::draw_centered(surf, body.x + body.w / 2, body.bottom() - 24, "Enter/Space regenerate - no clipboard in shell", Size::Small, widgets::muted(st));
}

fn draw_rps(surf: &mut Surface, r: Rect, st: &State, mouse: (i32, i32)) {
    C::bg(surf, r, st);
    let body = C::header(surf, r, "Rock Paper Scissors", st);
    let names = ["Rock", "Paper", "Scissors"];
    let symbols = ["R", "P", "S"];
    let w = (body.w - 32 - 8 * 2) / 3;
    for i in 0..3 {
        let b = Rect::new(body.x + 16 + i as i32 * (w + 8), body.y + 18, w, 42);
        let hot = b.contains(mouse.0, mouse.1);
        surf.rounded(b, 10, if hot { widgets::field(st) } else { widgets::panel(st) });
        font::draw_centered(surf, b.x + b.w / 2, b.y + 8, symbols[i], Size::Title, st.accent);
        let _ = names;
    }
    for (i, n) in names.iter().enumerate() {
        let b_x = body.x + 16 + i as i32 * (w + 8);
        font::draw_centered(surf, b_x + w / 2, body.y + 66, n, Size::Small, widgets::muted(st));
    }
    let played = if st.rps.result.starts_with("Pick") { false } else { true };
    let last = if played {
        format!("You: {}   CPU: {}", names[st.rps.player], names[st.rps.cpu])
    } else { "No round yet".into() };
    font::draw_centered(surf, body.x + body.w / 2, body.y + 100, &last, Size::Body, widgets::text(st));
    font::draw_centered(surf, body.x + body.w / 2, body.y + 126, &st.rps.result, Size::Body, widgets::text(st));
    font::draw_centered(
        surf, body.x + body.w / 2, body.y + 164,
        &format!("Win {}  Loss {}  Tie {}", st.rps.wins, st.rps.losses, st.rps.ties),
        Size::Small, widgets::muted(st));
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
    let res_btn = L::display_res_btn(body);
    let dpi_btn = L::display_dpi_btn(body);
    let res_label = L::DISPLAY_RESOLUTION_LABELS.get(st.display_resolution).copied().unwrap_or("1280x720");
    let dpi_label = crate::state::DPI_OPTIONS.get(st.dpi).copied().unwrap_or("1DPI");
    let field_col = widgets::field(st);
    let text_col = widgets::text(st);
    let muted_col = widgets::muted(st);
    let draw_dropdown = |surf: &mut Surface, b: Rect, label: &str, open: bool, x: i32, y: i32| {
        surf.rounded(b, 5, field_col);
        surf.border(b, 5, 0x00FFFFFF, if st.dark { 24 } else { 80 });
        font::draw(surf, x, y + 4, label, Size::Small, text_col);
        let cx = b.right() - 12; let cy = b.y + 9;
        widgets::line(surf, cx - 4, cy + 3, cx, cy + 7, muted_col);
        widgets::line(surf, cx + 4, cy + 3, cx, cy + 7, muted_col);
        let _ = open;
    };
    draw_dropdown(surf, res_btn, res_label, st.display_menu == 1, res_btn.x + 8, res_btn.y);
    draw_dropdown(surf, dpi_btn, dpi_label, st.display_menu == 2, dpi_btn.x + 8, dpi_btn.y);
    if st.display_menu == 1 {
        for (i, opt) in L::DISPLAY_RESOLUTION_LABELS.iter().enumerate() {
            let o = L::display_res_options(body)[i];
            surf.rounded(o, 4, widgets::panel(st));
            let c = if i == st.display_resolution { text_col } else { muted_col };
            font::draw(surf, o.x + 6, o.y + 3, opt, Size::Small, c);
        }
    }
    if st.display_menu == 2 {
        for (i, opt) in crate::state::DPI_OPTIONS.iter().enumerate() {
            let o = L::display_dpi_options(body)[i];
            surf.rounded(o, 4, widgets::panel(st));
            let c = if i == st.dpi { text_col } else { muted_col };
            font::draw(surf, o.x + 6, o.y + 3, opt, Size::Small, c);
        }
    }
    let mut y = info_y + 58;
    let rows = [
        ("Render", format!("{} x {}", surf.w, surf.h)),
        ("Output", st.backend.clone()),
        ("DPI", dpi_label.to_string()),
        ("Font", "Product Sans 11/14/18/26 bitmap".into()),
    ];
    for (k, v) in rows {
        let rr = Rect::new(body.x + 16, y, body.w - 32, 22);
        C::kv(surf, rr, k, &v, st);
        y += 22;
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
        let rr = Rect::new(body.x + 12, y, body.w - 24, 34);
        surf.blend_rect(rr, 0x00FFFFFF, if st.dark { 6 } else { 40 });
        let wireless = std::path::Path::new(&format!("/sys/class/net/{name}/wireless")).exists();
        let oper = C::read_file(&format!("/sys/class/net/{name}/operstate")).unwrap_or_default();
        let mac = C::read_file(&format!("/sys/class/net/{name}/address")).unwrap_or_default();
        let up = oper.trim() == "up";
        let dot = if wireless {
            0x0006B6D4
        } else if up {
            0x0034D399
        } else {
            0x006B7280
        };
        widgets::dot(surf, rr.x + 10, rr.y + 11, 4, dot);
        let label = if wireless { format!("{name}  Wi-Fi") } else { name.to_string() };
        font::draw(surf, rr.x + 22, y + 4, &label, Size::Body, widgets::text(st));
        font::draw(surf, rr.x + 22, y + 21, mac.trim(), Size::Small, widgets::muted(st));
        font::draw_right(surf, rr.right() - 150, y + 8, &C::human(rx), Size::Small, widgets::muted(st));
        font::draw_right(surf, rr.right() - 8, y + 8, &C::human(tx), Size::Small, widgets::muted(st));
        let right = if wireless {
            match wifi_signal(name) {
                Some(dbm) => format!("{dbm} dBm"),
                None => "no link".to_string(),
            }
        } else {
            oper.trim().to_string()
        };
        font::draw_right(surf, rr.right() - 8, y + 22, &right, Size::Small, widgets::muted(st));
        y += 38;
        any = true;
    }
    if !any {
        font::draw(surf, body.x + 14, y + 8, "No non-loopback interfaces found.", Size::Body, widgets::muted(st));
    }
}

/// Signal level (dBm) of a wireless interface from /proc/net/wireless.
fn wifi_signal(name: &str) -> Option<i32> {
    let s = C::read_file("/proc/net/wireless")?;
    for line in s.lines().skip(2) {
        let Some((n, rest)) = line.split_once(':') else { continue };
        if n.trim() != name {
            continue;
        }
        let nums: Vec<&str> = rest.split_whitespace().collect();
        if nums.len() >= 3 {
            return nums[2].trim_end_matches('.').parse().ok();
        }
    }
    None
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
    let apps = format!("Apps: {}", crate::state::ALL_APPS.len());
    let lines = [
        "Version 0.1.1 (option B)",
        "Kernel: Linux (x86_64 / x86)",
        "Font: Product Sans bitmap atlas, transferred",
        "Wallpaper: Blue Bliss, transferred",
        apps.as_str(),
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
