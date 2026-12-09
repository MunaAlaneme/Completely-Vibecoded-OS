//! Shell painting: boot/lock/power screens, windows, glass taskbar, Start menu.

use crate::app_draw;
use crate::font::{self, Size};
use crate::state::{utc_now, App, ALL_APPS};
use crate::surface::{lerp_rgb, Rect};
use crate::ui::{
    menu_cell, menu_rect, menu_rows, start_power, taskbar_geom, Phase, Shell, TITLE_H,
};
use crate::widgets;

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

impl Shell {
    pub fn draw(&mut self) {
        let dpi = match self.st.dpi { 1 => 1.5, 2 => 2.0, _ => 1.0 };
        font::set_dpi(dpi);
        match self.phase {
            Phase::Preloader => self.draw_preloader(),
            Phase::Boot => self.draw_boot(),
            Phase::Lock => self.draw_lock(),
            Phase::Shutdown | Phase::Restart => self.draw_power(),
            Phase::Desktop => self.draw_desktop(),
        }
        if !matches!(self.phase, Phase::Boot | Phase::Preloader) {
            let (mx, my) = self.mouse;
            widgets::cursor(&mut self.surf, mx, my);
        }
        self.painted = true;
    }

    /// Repaint the desktop clipped to `region` (cursor excluded).
    pub fn draw_desktop_region(&mut self, region: Rect) {
        if region.w <= 0 || region.h <= 0 {
            return;
        }
        self.surf.set_clip(region);
        self.surf.blit(0, 0, &self.wallpaper);
        let order = self.zorder();
        for i in order {
            self.draw_window(i);
        }
        self.draw_taskbar();
        if self.start_open || self.start_anim > 0.02 {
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
        self.surf.clear_clip();
    }

    fn draw_desktop(&mut self) {
        self.draw_desktop_region(self.surf.bounds());
    }

    // -------------------------------------------------------------- preloader
    fn draw_preloader(&mut self) {
        let (w, h) = (self.surf.w, self.surf.h);
        let cx = w / 2;
        let cy = h / 2;
        let t = self.phase_t;
        let intro = ease_out((t / 0.42).clamp(0.0, 1.0) as f32);
        let progress = ease_out((t / 1.35).clamp(0.0, 1.0) as f32);
        self.surf.vgradient(self.surf.bounds(), 0x0007111F, 0x0018325B);

        // soft aurora glows (macOS liquid glass) without per-pixel cost blowup
        let glow = (42.0 * intro) as i32;
        widgets::dot(&mut self.surf, cx - 160, cy - 80, glow + 60, 0x0010315C);
        widgets::dot(&mut self.surf, cx + 170, cy + 50, glow + 50, 0x000F4C5C);
        widgets::dot(&mut self.surf, cx, cy + 130, glow + 44, 0x00162A56);

        let base_w = 420;
        let base_h = 236;
        let inset = ((1.0 - intro) * 26.0) as i32;
        let panel = Rect::new(cx - base_w / 2 + inset, cy - base_h / 2 + inset, base_w - inset * 2, base_h - inset * 2);
        self.surf.shadow(panel, 24, (110.0 * intro) as u8);
        self.surf.liquid_glass(panel, 24, 0x00121B2A, (175.0 * intro) as u8, 12);

        // logo + name + status, all eased
        let rad = 34;
        let logo_y = panel.y + 54;
        widgets::dot(&mut self.surf, cx, logo_y, rad, 0x002563EB);
        widgets::dot(&mut self.surf, cx, logo_y - 3, rad - 3, 0x003B82F6);
        self.surf.rounded_blend(Rect::new(cx - rad, logo_y - rad, rad * 2, rad * 2), rad, 0x00FFFFFF, (24.0 * intro) as u8);
        font::draw_centered(&mut self.surf, cx, logo_y - 16, "G", Size::Title, 0x00FFFFFF);
        font::draw_centered(&mut self.surf, cx, logo_y + rad + 14, "Goose OS", Size::Title, 0x00FFFFFF);
        font::draw_centered(&mut self.surf, cx, logo_y + rad + 38, "Windows 11 + macOS liquid glass", Size::Small, 0x009DB5D6);

        let pw = (panel.w - 96).max(120);
        let px = cx - pw / 2;
        let py = panel.bottom() - 38;
        self.surf.rounded(Rect::new(px, py, pw, 6), 3, 0x00213452);
        self.surf.rounded(Rect::new(px, py, ((pw as f32 * progress) as i32).max(6), 6), 3, 0x004A9EFF);
        font::draw_centered(&mut self.surf, cx, py + 14, "Preloading shell, apps and rendering caches", Size::Small, 0x008AA3C4);
    }

    // ---------------------------------------------------------------- boot
    fn draw_boot(&mut self) {
        let (w, h) = (self.surf.w, self.surf.h);
        self.surf.vgradient(self.surf.bounds(), 0x00081120, 0x001B3A66);
        // faint glow behind the logo
        let cx = w / 2;
        let cy = h / 2 - 30;
        for i in (18..=90).step_by(6) {
            widgets::dot(&mut self.surf, cx, cy, i, 0x00102A4D);
        }
        let rad = 44;
        widgets::dot(&mut self.surf, cx, cy, rad, 0x002563EB);
        widgets::dot(&mut self.surf, cx, cy - 4, rad - 3, 0x003B82F6);
        self.surf.rounded_blend(
            Rect::new(cx - rad, cy - rad, rad * 2, rad * 2),
            rad,
            0x00FFFFFF,
            16,
        );
        font::draw_centered(&mut self.surf, cx, cy - 17, "G", Size::Display, 0x00FFFFFF);

        font::draw_centered(&mut self.surf, cx, cy + rad + 30, "Goose OS", Size::Title, 0x00FFFFFF);
        font::draw_centered(
            &mut self.surf,
            cx,
            cy + rad + 56,
            "Windows 11 + macOS liquid glass",
            Size::Small,
            0x009DB5D6,
        );

        // spinner: eight dots fading around a circle
        let t = self.phase_t;
        for i in 0..8 {
            let a = t * 3.2 + i as f64 * std::f64::consts::PI / 4.0;
            let x = cx + (26.0 * a.cos()) as i32;
            let y = cy + 92 + (26.0 * a.sin()) as i32;
            let alpha = (40.0 + 200.0 * ((i as f64 / 8.0 + t) % 1.0)) as u8;
            widgets::dot(&mut self.surf, x, y, 3, 0x007FB2FF);
            self.surf.blend_rect(Rect::new(x - 1, y - 1, 2, 2), 0x00FFFFFF, alpha);
        }

        // progress bar
        let pw = 280;
        let px = cx - pw / 2;
        let py = h - 96;
        self.surf.rounded(Rect::new(px, py, pw, 6), 3, 0x00213452);
        let frac = ease_out((t / 3.0).clamp(0.0, 1.0) as f32);
        self.surf.rounded(Rect::new(px, py, ((pw as f32 * frac) as i32).max(6), 6), 3, 0x004A9EFF);
        font::draw_centered(
            &mut self.surf,
            cx,
            py + 18,
            "Starting Linux kernel and Goose shell",
            Size::Small,
            0x008AA3C4,
        );
    }

    // ---------------------------------------------------------------- lock
    fn draw_lock(&mut self) {
        let (w, h) = (self.surf.w, self.surf.h);
        self.surf.blit(0, 0, &self.wallpaper);
        self.surf.blend_rect(self.surf.bounds(), 0x00030A14, 96);

        let t = utc_now();
        let hhmm: String = self.clock.chars().take(5).collect();
        font::draw_centered_scaled(&mut self.surf, w / 2, h / 4, &hhmm, Size::Display, 0x00FFFFFF, 3);
        let date = format!(
            "{}  {} {}, {}",
            t.wday_name,
            MONTHS[(t.mon as usize).saturating_sub(1).min(11)],
            t.day,
            t.y
        );
        font::draw_centered(&mut self.surf, w / 2, h / 4 + Size::Display.px() * 3 + 18, &date, Size::Body, 0x00C8D6EA);

        // frosted user card
        let card = Rect::new(w / 2 - 220, h * 2 / 3, 440, 132);
        self.surf.shadow(card, 24, 90);
        self.surf.liquid_glass(card, 24, 0x00FFFFFF, 26, 12);
        let av = Rect::new(card.x + 22, card.y + 26, 40, 40);
        widgets::dot(&mut self.surf, av.x + 20, av.y + 20, 20, self.st.accent);
        font::draw_centered(&mut self.surf, av.x + 20, av.y + 10, "G", Size::Body, 0x00FFFFFF);
        font::draw(&mut self.surf, av.right() + 14, card.y + 28, "Goose", Size::Title, 0x00FFFFFF);
        font::draw(
            &mut self.surf,
            av.right() + 14,
            card.y + 52,
            "Local account",
            Size::Small,
            0x00B6C6DC,
        );
        font::draw_centered(
            &mut self.surf,
            card.x + card.w / 2,
            card.y + 96,
            "Click or press any key to unlock",
            Size::Small,
            0x00DCE7F5,
        );
    }

    // ---------------------------------------------------------- power screens
    fn draw_power(&mut self) {
        let (w, h) = (self.surf.w, self.surf.h);
        self.surf.blit(0, 0, &self.wallpaper);
        self.surf.blend_rect(self.surf.bounds(), 0x00030A14, 150);

        let card = Rect::new(w / 2 - 240, h / 2 - 130, 480, 260);
        self.surf.shadow(card, 26, 100);
        self.surf.liquid_glass(card, 26, 0x00FFFFFF, 22, 12);

        let cx = card.x + card.w / 2;
        let cy = card.y + 84;
        // spinner ring
        let t = self.phase_t;
        for i in 0..12 {
            let a = t * 4.0 + i as f64 * std::f64::consts::PI / 6.0;
            let x = cx + (30.0 * a.cos()) as i32;
            let y = cy + (30.0 * a.sin()) as i32;
            let fade = ((i as f64 / 12.0 + t) % 1.0) as f32;
            let c = lerp_rgb(0x001D4ED8, 0x00BFDBFE, (fade * 255.0) as u8);
            widgets::dot(&mut self.surf, x, y, 4, c);
        }
        let (title, sub) = match self.phase {
            Phase::Shutdown => ("Shutting down", "Goodbye from Goose OS"),
            _ => ("Restarting", "Back in a moment"),
        };
        font::draw_centered(&mut self.surf, cx, card.y + 140, title, Size::Title, 0x00FFFFFF);
        font::draw_centered(&mut self.surf, cx, card.y + 168, sub, Size::Small, 0x00B6C6DC);
        if self.phase_t > 0.8 {
            let hint = match self.phase {
                Phase::Shutdown => "Click to restart",
                _ => "Click to boot",
            };
            font::draw_centered(&mut self.surf, cx, card.y + 208, hint, Size::Small, 0x00DCE7F5);
        }
    }

    // -------------------------------------------------------------- windows
    fn draw_window(&mut self, i: usize) {
        let w = self.windows[i];
        if w.min || w.r.intersect(&self.surf.clip()).is_none() {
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

        // Full open tween (fade + elevation) while keeping Win11 layout and macOS glass.
        let a = ease_out(w.anim);
        let shadow_a = (70.0 * a) as u8;
        let shadow_b = (60.0 * a) as u8;
        self.surf.rounded_blend(Rect::new(w.r.x + 6, w.r.y + 10, w.r.w, w.r.h), 14, 0x00000000, shadow_a);
        self.surf.rounded_blend(Rect::new(w.r.x + 2, w.r.y + 4, w.r.w, w.r.h), 12, 0x00000000, shadow_b);

        let body = if self.st.dark { 0x00161E2C } else { 0x00F4F7FB };
        self.surf.rounded_blend(w.r, 8, body, (248.0 * (0.75 + 0.25 * a)) as u8);
        // glassy title-bar sheen + top specular edge
        let sheen = if self.st.dark { 10 } else { 30 };
        self.surf.blend_rect(Rect::new(w.r.x + 1, w.r.y, w.r.w - 2, TITLE_H), 0x00FFFFFF, (sheen as f32 * a) as u8);
        self.surf.rounded_blend(Rect::new(w.r.x + 10, w.r.y, w.r.w - 20, 1), 0, 0x00FFFFFF, (90.0 * a) as u8);
        self.surf.border(
            w.r,
            8,
            if focused { self.st.accent } else { 0x00FFFFFF },
            if focused { (120.0 * a) as u8 } else { (40.0 * a) as u8 },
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
                self.surf.fill(r, c);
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

        // Render the app into the reused offscreen buffer, then blit it
        // through a rounded mask so the window keeps its rounded corners.
        let content = Rect::new(w.r.x + 1, w.r.y + TITLE_H, w.r.w - 2, w.r.h - TITLE_H - 2);
        if self.scratch.w != content.w || self.scratch.h != content.h {
            self.scratch = crate::surface::Surface::new(content.w, content.h, 0);
        }
        let local = Rect::new(0, 0, content.w, content.h);
        // Only render the part of the app that the current clip can show.
        let clip = self.surf.region_in(&content);
        let local_clip = Rect::new(clip.x - content.x, clip.y - content.y, clip.w, clip.h);
        self.scratch.set_clip(local_clip);
        self.scratch.fill(local, widgets::content_bg(&self.st));
        let mouse = (self.mouse.0 - content.x, self.mouse.1 - content.y);
        app_draw::draw_app(&mut self.scratch, local, w.app, &self.st, mouse);
        if !focused {
            self.scratch.blend_rect(local, 0x00000000, 24);
        }
        self.scratch.clear_clip();
        self.surf.blit_rounded(content.x, content.y, &self.scratch, 8);
    }

    // -------------------------------------------------------- glass taskbar
    fn draw_taskbar(&mut self) {
        let g = taskbar_geom(self.surf.w, self.surf.h, &self.windows);
        let dark = self.st.dark;
        self.surf.shadow(g.bar, 16, 70);
        self.surf.liquid_glass(
            g.bar,
            16,
            if dark { 0x000E1724 } else { 0x00F5F8FC },
            if dark { 150 } else { 175 },
            8,
        );

        // start button
        let hot = g.start.contains(self.mouse.0, self.mouse.1);
        if hot || self.start_open {
            self.surf.rounded(g.start, 9, 0x00FFFFFF);
            self.surf.blend_rect(g.start, 0x00FFFFFF, 20);
        }
        let cx = g.start.x + g.start.w / 2;
        let cy = g.start.y + g.start.h / 2;
        for (dx, dy) in [(-7, -7), (1, -7), (-7, 1), (1, 1)] {
            self.surf.rounded(Rect::new(cx + dx, cy + dy, 6, 6), 2, 0x004A9EFF);
        }

        // search pill
        self.surf.rounded(g.search, 16, if dark { 0x001A2433 } else { 0x00FFFFFF });
        self.surf.border(g.search, 16, 0x00FFFFFF, if dark { 20 } else { 80 });
        let sx = g.search.x + 14;
        let sy = g.search.y + g.search.h / 2;
        for a in 0..360 {
            let t = a as f32 * core::f32::consts::PI / 180.0;
            self.surf.put(sx + (5.0 * t.cos()) as i32, sy + (5.0 * t.sin()) as i32, widgets::muted(&self.st));
        }
        widgets::line(&mut self.surf, sx + 4, sy + 4, sx + 9, sy + 9, widgets::muted(&self.st));
        let search_label: &str = if self.start_open && !self.st.search_query.is_empty() {
            &self.st.search_query
        } else {
            "Search"
        };
        font::draw(
            &mut self.surf,
            sx + 16,
            g.search.y + 9,
            search_label,
            Size::Small,
            if self.start_open && !self.st.search_query.is_empty() { widgets::text(&self.st) } else { widgets::muted(&self.st) },
        );

        // dock: pinned + open apps, hover grows the icon with a tween
        for (i, (r, app)) in g.pinned.iter().enumerate() {
            let a = self.dock_anims.get(i).copied().unwrap_or(0.0);
            let grow = (ease_out(a) * 5.0) as i32;
            let rr = r.inset(-grow);
            if a > 0.02 {
                self.surf.rounded(rr, 8, 0x00FFFFFF);
                self.surf.blend_rect(rr, 0x00FFFFFF, (20.0 * a) as u8);
            }
            widgets::app_icon(&mut self.surf, Rect::new(rr.x + 4, rr.y + 4, rr.w - 8, rr.h - 8), *app, &self.st);
        }
        let base = g.pinned.len();
        for (i, (r, wi)) in g.open.iter().enumerate() {
            let w = &self.windows[*wi];
            let a = self.dock_anims.get(base + i).copied().unwrap_or(0.0);
            let grow = (ease_out(a) * 5.0) as i32;
            let rr = r.inset(-grow);
            if a > 0.02 || (!w.min && self.top_is(*wi)) {
                self.surf.rounded(rr, 8, 0x00FFFFFF);
                self.surf.blend_rect(rr, 0x00FFFFFF, (16.0 * a.max(0.35)) as u8);
            }
            widgets::app_icon(&mut self.surf, Rect::new(rr.x + 4, rr.y + 4, rr.w - 8, rr.h - 8), w.app, &self.st);
            let dot = if w.min { 0x00708498 } else { self.st.accent };
            self.surf.rounded(Rect::new(r.x + 14, r.bottom() - 4, 8, 3), 2, dot);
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

    // -------------------------------------------------------- glass Start
    fn draw_start(&mut self) {
        let t = ease_out(self.start_anim);
        let dy = ((1.0 - t) * 30.0) as i32;
        let base = menu_rect(self.surf.w, self.surf.h);
        let mr = Rect::new(base.x, base.y + dy, base.w, base.h);
        let dark = self.st.dark;
        let fade = |v: u8| ((v as f32) * (0.6 + 0.4 * t)) as u8;
        self.surf.shadow(mr, 22, 100);
        self.surf.liquid_glass(
            mr,
            22,
            if dark { 0x00121B2A } else { 0x00F7F9FC },
            fade(if dark { 175 } else { 190 }),
            12,
        );

        // header: avatar + name + power controls
        let av = Rect::new(mr.x + 18, mr.y + 16, 30, 30);
        widgets::dot(&mut self.surf, av.x + 15, av.y + 15, 15, self.st.accent);
        font::draw_centered(&mut self.surf, av.x + 15, av.y + 7, "G", Size::Body, 0x00FFFFFF);
        font::draw(&mut self.surf, av.right() + 10, av.y + 4, "Goose", Size::Body, widgets::text(&self.st));

        let (restart, shutdown) = start_power(mr);
        for (r, kind) in [(restart, 0u8), (shutdown, 1u8)] {
            let hot = r.contains(self.mouse.0, self.mouse.1);
            self.surf.rounded(r, 8, if hot {
                if kind == 1 { 0x00C42B1C } else { 0x00FFFFFF }
            } else {
                0x00FFFFFF
            });
            self.surf.blend_rect(r, 0x00FFFFFF, if hot { 26 } else { 10 });
            let c = if hot && kind == 1 { 0x00FFFFFF } else { widgets::text(&self.st) };
            let cx = r.x + r.w / 2;
            let cy = r.y + r.h / 2;
            if kind == 1 {
                // power glyph
                for a in 20..340 {
                    let t = a as f32 * core::f32::consts::PI / 180.0;
                    self.surf.put(cx + (8.0 * t.cos()) as i32, cy + 1 + (8.0 * t.sin()) as i32, c);
                }
                self.surf.vline(cx, cy - 8, 9, c);
            } else {
                // restart arrow
                for a in 40..330 {
                    let t = a as f32 * core::f32::consts::PI / 180.0;
                    self.surf.put(cx + (8.0 * t.cos()) as i32, cy + (8.0 * t.sin()) as i32, c);
                }
                widgets::line(&mut self.surf, cx - 3, cy - 10, cx + 3, cy - 10, c);
                widgets::line(&mut self.surf, cx + 3, cy - 10, cx + 3, cy - 4, c);
            }
        }

        // search
        let sf = Rect::new(mr.x + 14, mr.y + 58, mr.w - 28, 38);
        self.surf.rounded(sf, 19, widgets::field(&self.st));
        self.surf.border(sf, 19, 0x00FFFFFF, if dark { 24 } else { 80 });
        let sx = sf.x + 16;
        let sy = sf.y + sf.h / 2;
        for a in 0..360 {
            let t = a as f32 * core::f32::consts::PI / 180.0;
            self.surf.put(sx + (5.0 * t.cos()) as i32, sy + (5.0 * t.sin()) as i32, widgets::muted(&self.st));
        }
        widgets::line(&mut self.surf, sx + 4, sy + 4, sx + 9, sy + 9, widgets::muted(&self.st));
        let qf = self.st.search_query.trim().to_lowercase();
        let filtered: Vec<App> = if qf.is_empty() { ALL_APPS.to_vec() } else {
            ALL_APPS.iter().copied().filter(|a| a.title().to_lowercase().contains(&qf) || a.desc().to_lowercase().contains(&qf)).collect()
        };
        let slabel = if self.st.search_query.is_empty() { "Search apps (type to filter)".to_string() } else { format!("{}|", self.st.search_query) };
        font::draw(&mut self.surf, sx + 16, sf.y + 10, &slabel, Size::Body, if self.st.search_query.is_empty() { widgets::muted(&self.st) } else { widgets::text(&self.st) });
        font::draw_right(
            &mut self.surf,
            sf.right() - 12,
            sf.y + 11,
            &format!("{} apps", filtered.len()),
            Size::Small,
            widgets::muted(&self.st),
        );

        font::draw(&mut self.surf, mr.x + 18, mr.y + 96, if qf.is_empty() { "Pinned" } else { "Results" }, Size::Small, widgets::muted(&self.st));

        let rows = menu_rows(mr);
        for row in 0..rows {
            for col in 0..4 {
                let idx = (self.start_scroll + row) * 4 + col;
                if idx < 0 || (idx as usize) >= filtered.len() {
                    continue;
                }
                let cell = menu_cell(mr, idx, self.start_scroll);
                let app = filtered[idx as usize];
                if cell.contains(self.mouse.0, self.mouse.1) {
                    self.surf.rounded(cell, 12, 0x00FFFFFF);
                    self.surf.blend_rect(cell, 0x00FFFFFF, 18);
                }
                widgets::app_icon(&mut self.surf, Rect::new(cell.x + cell.w / 2 - 20, cell.y + 8, 40, 40), app, &self.st);
                let tw = cell.w - 8;
                let t = cell_text(app.title(), tw);
                font::draw_centered(
                    &mut self.surf,
                    cell.x + cell.w / 2,
                    cell.y + 56,
                    &t,
                    Size::Small,
                    widgets::text(&self.st),
                );
            }
        }

        // scrollbar
        let total_rows = ((ALL_APPS.len() as i32 + 3) / 4).max(1);
        if total_rows > rows {
            let track = Rect::new(mr.right() - 8, mr.y + crate::ui::MENU_GRID_TOP, 4, rows * 92 - 8);
            self.surf.rounded(track, 2, if dark { 0x00263040 } else { 0x00DDE3EA });
            let h = (track.h * rows / total_rows).max(20);
            let max = track.h - h;
            let off = (self.start_scroll * max / (total_rows - rows).max(1)).clamp(0, max);
            self.surf.rounded(Rect::new(track.x, track.y + off, track.w, h), 2, 0x008A94A6);
        }

        // footer
        self.surf.hline(mr.x + 14, mr.bottom() - 46, mr.w - 28, if dark { 0x00303C4E } else { 0x00D8DEE7 });
        let footer = format!("{} apps \u{00B7} Windows 11 + macOS liquid glass", ALL_APPS.len());
        font::draw(
            &mut self.surf,
            mr.x + 18,
            mr.bottom() - 30,
            &footer,
            Size::Small,
            widgets::muted(&self.st),
        );
        font::draw_right(
            &mut self.surf,
            mr.right() - 18,
            mr.bottom() - 30,
            &self.st.backend,
            Size::Small,
            widgets::muted(&self.st),
        );
    }
}

/// Cubic ease-out for UI tweens.
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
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
