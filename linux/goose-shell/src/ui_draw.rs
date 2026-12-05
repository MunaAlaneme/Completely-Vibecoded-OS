//! Shell painting: windows, taskbar, start menu, overlays.

use crate::app_draw;
use crate::font::{self, Size};
use crate::state::{App, ALL_APPS};
use crate::surface::Rect;
use crate::ui::{menu_cell, menu_rect, menu_rows, taskbar_geom, Shell, TASKBAR_H, TITLE_H};
use crate::widgets;

impl Shell {
    pub fn draw(&mut self) {
        self.surf.blit(0, 0, &self.wallpaper);
        let order = self.zorder();
        for i in order {
            self.draw_window(i);
        }
        self.draw_taskbar();
        if self.start_open {
            self.draw_start();
        }
        if self.st.show_fps {
            let txt = format!("{:.0} FPS", self.fps);
            let w = font::width(&txt, Size::Small) + 16;
            let r = Rect::new(self.surf.w - w - 10, 10, w, 22);
            self.surf.rounded(r, 6, 0x00101825);
            self.surf.blend_rect(r, 0x00FFFFFF, 8);
            font::draw_centered(&mut self.surf, r.x + r.w / 2, r.y + 5, &txt, Size::Small, 0x00A7F3D0);
        }
        let (mx, my) = self.mouse;
        widgets::cursor(&mut self.surf, mx, my);
    }

    fn draw_window(&mut self, i: usize) {
        let w = self.windows[i];
        if w.min {
            return;
        }
        let focused = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, x)| !x.min)
            .max_by_key(|(_, x)| x.z)
            .map(|(k, _)| k)
            == Some(i);

        // soft shadow
        self.surf.rounded_blend(Rect::new(w.r.x + 6, w.r.y + 10, w.r.w, w.r.h), 16, 0x00000000, 70);
        self.surf.rounded_blend(Rect::new(w.r.x + 2, w.r.y + 4, w.r.w, w.r.h), 14, 0x00000000, 60);

        let body = if self.st.dark { 0x00161E2C } else { 0x00F4F7FB };
        self.surf.rounded_blend(w.r, 12, body, 248);
        self.surf.border(
            w.r,
            12,
            if focused { self.st.accent } else { 0x00FFFFFF },
            if focused { 120 } else { 40 },
        );

        // title bar
        let title = w.app.title();
        widgets::app_icon(
            &mut self.surf,
            Rect::new(w.r.x + 10, w.r.y + 7, 20, 20),
            w.app,
            &self.st,
        );
        font::draw_in(
            &mut self.surf,
            Rect::new(w.r.x + 36, w.r.y, w.r.w - 36 - 140, TITLE_H),
            w.r.x + 36,
            w.r.y + 10,
            title,
            Size::Small,
            widgets::text(&self.st),
        );

        // caption buttons: minimize, maximize, close (right to left)
        let cap_x = w.r.right() - 3 * 46;
        for k in 0..3 {
            let r = Rect::new(cap_x + k * 46, w.r.y, 46, TITLE_H);
            let hot = r.contains(self.mouse.0, self.mouse.1);
            if hot {
                let c = if k == 2 { 0x00C42B1C } else if self.st.dark { 0x0031425A } else { 0x00E2E7EE };
                self.surf.rounded(r.inset(3), 6, c);
            }
            let cx = r.x + r.w / 2;
            let cy = r.y + r.h / 2;
            let col = if hot && k == 2 { 0x00FFFFFF } else { widgets::text(&self.st) };
            match k {
                0 => self.surf.hline(cx - 6, cy, 12, col),
                1 => {
                    let rr = Rect::new(cx - 6, cy - 6, 12, 12);
                    self.surf.border(rr, 2, col, 230);
                }
                _ => {
                    widgets::line(&mut self.surf, cx - 6, cy - 6, cx + 6, cy + 6, col);
                    widgets::line(&mut self.surf, cx + 6, cy - 6, cx - 6, cy + 6, col);
                }
            }
        }
        self.surf.hline(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, if self.st.dark { 0x002A3546 } else { 0x00D8DEE7 });

        let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 1);
        self.surf.fill(content, widgets::content_bg(&self.st));
        app_draw::draw_app(
            &mut self.surf,
            content,
            w.app,
            &self.st,
            self.mouse,
        );
        if !focused {
            self.surf.blend_rect(content, 0x00000000, 24);
        }
    }

    fn draw_taskbar(&mut self) {
        let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
        let y = self.surf.h - TASKBAR_H;
        let bar = Rect::new(0, y, self.surf.w, TASKBAR_H);
        self.surf.fill(bar, if self.st.dark { 0x000D1522 } else { 0x00EEF2F7 });
        self.surf.blend_rect(bar, 0x00FFFFFF, if self.st.dark { 8 } else { 60 });
        self.surf.hline(0, y, self.surf.w, if self.st.dark { 0x00263345 } else { 0x00D5DCE5 });

        // start button
        let hot = g.start.contains(self.mouse.0, self.mouse.1);
        if hot || self.start_open {
            self.surf.rounded(g.start, 8, 0x00FFFFFF);
            self.surf.blend_rect(g.start, 0x00FFFFFF, 22);
        }
        let cx = g.start.x + g.start.w / 2;
        let cy = g.start.y + g.start.h / 2;
        for (dx, dy) in [(-7, -7), (1, -7), (-7, 1), (1, 1)] {
            self.surf.rounded(Rect::new(cx + dx, cy + dy, 6, 6), 1, 0x004A9EFF);
        }

        // search pill
        self.surf.rounded(g.search, 16, if self.st.dark { 0x001A2433 } else { 0x00FFFFFF });
        self.surf.border(g.search, 16, 0x00FFFFFF, if self.st.dark { 20 } else { 80 });
        let sx = g.search.x + 14;
        let sy = g.search.y + g.search.h / 2;
        for a in 0..360 {
            let t = a as f32 * core::f32::consts::PI / 180.0;
            self.surf.put(sx + (5.0 * t.cos()) as i32, sy + (5.0 * t.sin()) as i32, widgets::muted(&self.st));
        }
        widgets::line(&mut self.surf, sx + 4, sy + 4, sx + 9, sy + 9, widgets::muted(&self.st));
        font::draw(
            &mut self.surf,
            sx + 16,
            g.search.y + 9,
            "Search",
            Size::Small,
            widgets::muted(&self.st),
        );

        // pinned + open buttons
        for (r, app) in &g.pinned {
            let hot = r.contains(self.mouse.0, self.mouse.1);
            if hot {
                self.surf.rounded(r.inset(2), 6, 0x00FFFFFF);
                self.surf.blend_rect(r.inset(2), 0x00FFFFFF, 18);
            }
            widgets::app_icon(&mut self.surf, Rect::new(r.x + 4, r.y + 4, 28, 28), *app, &self.st);
        }
        for (r, i) in &g.open {
            let w = &self.windows[*i];
            let hot = r.contains(self.mouse.0, self.mouse.1);
            if hot || !w.min && self.top_is(*i) {
                self.surf.rounded(r.inset(2), 6, 0x00FFFFFF);
                self.surf.blend_rect(r.inset(2), 0x00FFFFFF, 16);
            }
            widgets::app_icon(&mut self.surf, Rect::new(r.x + 6, r.y + 5, 26, 26), w.app, &self.st);
            let dot = if w.min { 0x00708498 } else { self.st.accent };
            self.surf.rounded(Rect::new(r.x + 16, r.bottom() - 4, 8, 3), 2, dot);
        }

        // clock
        font::draw_right(&mut self.surf, g.clock.right() - 4, g.clock.y + 2, &self.clock, Size::Small, widgets::text(&self.st));
        font::draw_right(&mut self.surf, g.clock.right() - 4, g.clock.y + 19, &self.date, Size::Small, widgets::muted(&self.st));

        // tray glyphs
        let s = g.sound;
        self.surf.rounded(Rect::new(s.x + 3, s.y + 8, 6, 9), 1, widgets::muted(&self.st));
        self.surf.fill(Rect::new(s.x + 8, s.y + 5, 5, 15), widgets::muted(&self.st));
        for i in 0..3 {
            let a = i as f32 * 0.5;
            widgets::line(
                &mut self.surf,
                s.x + 14,
                s.y + 12 - i,
                s.x + 14 + (6.0 * a.cos()) as i32,
                s.y + 12,
                widgets::muted(&self.st),
            );
        }
        let n = g.net;
        for i in 1..3 {
            let rad = 4 + i * 4;
            for a in 200..340 {
                let t = a as f32 * core::f32::consts::PI / 180.0;
                self.surf.put(
                    n.x + 10 + (rad as f32 * t.cos()) as i32,
                    n.y + 16 + (rad as f32 * t.sin()) as i32,
                    widgets::muted(&self.st),
                );
            }
        }
        widgets::dot(&mut self.surf, n.x + 10, n.y + 18, 2, widgets::muted(&self.st));
    }

    fn top_is(&self, i: usize) -> bool {
        self.windows
            .iter()
            .enumerate()
            .filter(|(_, w)| !w.min)
            .max_by_key(|(_, w)| w.z)
            .map(|(k, _)| k)
            == Some(i)
    }

    fn draw_start(&mut self) {
        let mr = menu_rect(self.surf.w, self.surf.h);
        self.surf.rounded_blend(Rect::new(mr.x + 4, mr.y + 8, mr.w, mr.h), 16, 0x00000000, 90);
        let bg = if self.st.dark { 0x001A2332 } else { 0x00F7F9FC };
        self.surf.rounded_blend(mr, 12, bg, 252);
        self.surf.border(mr, 12, 0x00FFFFFF, if self.st.dark { 40 } else { 120 });

        // search
        let sf = Rect::new(mr.x + 12, mr.y + 12, mr.w - 24, 38);
        self.surf.rounded(sf, 19, widgets::field(&self.st));
        self.surf.border(sf, 19, 0x00FFFFFF, if self.st.dark { 24 } else { 80 });
        let sx = sf.x + 16;
        let sy = sf.y + sf.h / 2;
        for a in 0..360 {
            let t = a as f32 * core::f32::consts::PI / 180.0;
            self.surf.put(sx + (5.0 * t.cos()) as i32, sy + (5.0 * t.sin()) as i32, widgets::muted(&self.st));
        }
        widgets::line(&mut self.surf, sx + 4, sy + 4, sx + 9, sy + 9, widgets::muted(&self.st));
        font::draw(&mut self.surf, sx + 16, sf.y + 10, "Search apps", Size::Body, widgets::muted(&self.st));
        font::draw_right(&mut self.surf, sf.right() - 12, sf.y + 11, "32 apps", Size::Small, widgets::muted(&self.st));

        font::draw(&mut self.surf, mr.x + 16, mr.y + 64, "Pinned", Size::Small, widgets::muted(&self.st));

        let rows = menu_rows(mr);
        for row in 0..rows {
            for col in 0..4 {
                let idx = (self.start_scroll + row) * 4 + col;
                if idx < 0 || (idx as usize) >= ALL_APPS.len() {
                    continue;
                }
                let cell = menu_cell(mr, idx, self.start_scroll);
                let app = ALL_APPS[idx as usize];
                if cell.contains(self.mouse.0, self.mouse.1) {
                    self.surf.rounded(cell, 8, 0x00FFFFFF);
                    self.surf.blend_rect(cell, 0x00FFFFFF, 16);
                }
                widgets::app_icon(&mut self.surf, Rect::new(cell.x + cell.w / 2 - 20, cell.y + 8, 40, 40), app, &self.st);
                let tw = cell.w - 8;
                let t = cell_text(app.title(), tw);
                font::draw_centered(
                    &mut self.surf,
                    cell.x + cell.w / 2,
                    cell.y + 54,
                    &t,
                    Size::Small,
                    widgets::text(&self.st),
                );
            }
        }

        // scrollbar
        let total_rows = ((ALL_APPS.len() as i32 + 3) / 4).max(1);
        if total_rows > rows {
            let track = Rect::new(mr.right() - 8, mr.y + 92, 4, rows * 88 - 8);
            self.surf.rounded(track, 2, if self.st.dark { 0x00263040 } else { 0x00DDE3EA });
            let h = (track.h * rows / total_rows).max(20);
            let max = track.h - h;
            let off = (self.start_scroll * max / (total_rows - rows).max(1)).clamp(0, max);
            self.surf.rounded(Rect::new(track.x, track.y + off, track.w, h), 2, 0x008A94A6);
        }

        // footer
        self.surf.hline(mr.x + 12, mr.bottom() - 52, mr.w - 24, if self.st.dark { 0x00303C4E } else { 0x00D8DEE7 });
        let av = Rect::new(mr.x + 16, mr.bottom() - 42, 28, 28);
        widgets::dot(&mut self.surf, av.x + 14, av.y + 14, 14, self.st.accent);
        font::draw_centered(&mut self.surf, av.x + 14, av.y + 7, "G", Size::Body, 0x00FFFFFF);
        font::draw(&mut self.surf, av.right() + 10, av.y + 7, "Goose", Size::Body, widgets::text(&self.st));
        let pw = Rect::new(mr.right() - 128, mr.bottom() - 42, 112, 28);
        let hot = pw.contains(self.mouse.0, self.mouse.1);
        if hot {
            self.surf.rounded(pw, 6, 0x00C42B1C);
        }
        font::draw_centered(
            &mut self.surf,
            pw.x + pw.w / 2,
            pw.y + 6,
            "Shut down",
            Size::Small,
            if hot { 0x00FFFFFF } else { widgets::text(&self.st) },
        );
    }
}

fn cell_text(s: &str, width: i32) -> String {
    if font::width(s, Size::Small) <= width {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        let mut t = out.clone();
        t.push(c);
        t.push('\u{2026}');
        if font::width(&t, Size::Small) > width {
            break;
        }
        out.push(c);
    }
    out.push('\u{2026}');
    out
}

#[allow(dead_code)]
fn _keep(_a: App) {}
