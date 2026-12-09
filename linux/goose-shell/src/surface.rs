//! 32-bit ARGB-free software surface (0x00RRGGBB) with clipped primitives.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }
    #[inline]
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    #[inline]
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    #[inline]
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.right() && py < self.bottom()
    }
    pub fn inset(&self, d: i32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2 * d).max(0), (self.h - 2 * d).max(0))
    }
    /// Smallest rectangle containing both rects.
    pub fn union(&self, o: &Rect) -> Rect {
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        let x1 = self.right().max(o.right());
        let y1 = self.bottom().max(o.bottom());
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        if x1 <= x0 || y1 <= y0 {
            None
        } else {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        }
    }
}

#[derive(Clone)]
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// Drawing is restricted to this rectangle (used for partial redraws).
    clip: Rect,
}

impl Surface {
    pub fn new(w: i32, h: i32, fill: u32) -> Self {
        Surface { w, h, px: vec![fill; (w.max(1) * h.max(1)) as usize], clip: Rect::new(0, 0, w, h) }
    }

    #[inline]
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }

    pub fn set_clip(&mut self, r: Rect) {
        self.clip = match r.intersect(&self.bounds()) {
            Some(c) => c,
            None => Rect::new(0, 0, 0, 0),
        };
    }

    pub fn clear_clip(&mut self) {
        self.clip = self.bounds();
    }

    #[inline]
    pub fn clip(&self) -> Rect {
        self.clip
    }

    /// The current clip intersected with `r` (empty when disjoint).
    pub fn region_in(&self, r: &Rect) -> Rect {
        r.intersect(&self.clip).unwrap_or(Rect::new(r.x, r.y, 0, 0))
    }

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: u32) {
        if x >= self.clip.x && y >= self.clip.y && x < self.clip.right() && y < self.clip.bottom() {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: u32, a: u8) {
        if a == 0
            || x < self.clip.x
            || y < self.clip.y
            || x >= self.clip.right()
            || y >= self.clip.bottom()
        {
            return;
        }
        let i = (y * self.w + x) as usize;
        self.px[i] = blend_px(self.px[i], c, a);
    }

    pub fn fill(&mut self, r: Rect, c: u32) {
        let Some(r) = r.intersect(&self.clip) else { return };
        let w = self.w as usize;
        let x0 = r.x as usize;
        let x1 = r.right() as usize;
        for y in r.y..r.bottom() {
            let row = y as usize * w;
            self.px[row + x0..row + x1].fill(c);
        }
    }

    pub fn blend_rect(&mut self, r: Rect, c: u32, a: u8) {
        if a == 0 { return; }
        if a == 255 { self.fill(r, c); return; }
        let Some(r) = r.intersect(&self.clip) else { return };
        let w = self.w as usize;
        let x0 = r.x as usize;
        let x1 = r.right() as usize;
        let ia = 255u32 - a as u32;
        let aa = a as u32;
        let sr = ((c >> 16) & 0xFF) * aa;
        let sg = ((c >> 8) & 0xFF) * aa;
        let sb = (c & 0xFF) * aa;
        for y in r.y..r.bottom() {
            let row = y as usize * w;
            let slice = &mut self.px[row + x0..row + x1];
            for p in slice.iter_mut() {
                let d = *p;
                let r = (((d >> 16) & 0xFF) * ia + sr) / 255;
                let g = (((d >> 8) & 0xFF) * ia + sg) / 255;
                let b = ((d & 0xFF) * ia + sb) / 255;
                *p = (r << 16) | (g << 8) | b;
            }
        }
    }

    /// Filled rounded rectangle (radius clamped to half the smaller side).
    pub fn rounded(&mut self, r: Rect, rad: i32, c: u32) {
        self.rounded_blend(r, rad, c, 255);
    }

    pub fn rounded_blend(&mut self, r: Rect, rad: i32, c: u32, a: u8) {
        let Some(r) = r.intersect(&self.clip) else { return };
        let rad = rad.max(0).min(r.w / 2).min(r.h / 2);
        for y in 0..r.h {
            let dy = if y < rad {
                rad - y - 1
            } else if y >= r.h - rad {
                y - (r.h - rad) + 1
            } else {
                0
            };
            let inside = if rad == 0 {
                r.w
            } else {
                // horizontal half-width of a circle inset from the straight edge
                let rr = rad as i64;
                let mut inset = 0i32;
                while inset < rad {
                    let dx = rad - inset;
                    if (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64) <= rr * rr {
                        break;
                    }
                    inset += 1;
                }
                inset
            };
            let x0 = r.x + inside;
            let x1 = r.right() - inside;
            for x in x0..x1 {
                if a == 255 {
                    self.put(x, r.y + y, c);
                } else {
                    self.blend(x, r.y + y, c, a);
                }
            }
        }
    }

    /// Glass panel: translucent tint + 1px light top edge + subtle border.
    pub fn glass(&mut self, r: Rect, tint: u32, alpha: u8) {
        self.rounded_blend(r, 10, tint, alpha);
        // top highlight
        self.rounded_blend(
            Rect::new(r.x + 8, r.y, r.w - 16, 1),
            0,
            0x00FFFFFF,
            40,
        );
        // border
        self.border(r, 10, 0x00FFFFFF, 26);
    }

    /// Box blur of the pixels inside `r` using running sums (separable,
    /// edge-clamped). O(area) per pass instead of O(area * radius).
    pub fn blur_region(&mut self, r: Rect, radius: i32) {
        let Some(r) = r.intersect(&self.clip) else { return };
        let rad = radius.max(1) as usize;
        let w = r.w as usize;
        let h = r.h as usize;
        if w == 0 || h == 0 { return; }
        let stride = self.w as usize;
        thread_local! { static BLUR_TMP: std::cell::RefCell<Vec<u32>> = std::cell::RefCell::new(Vec::new()); }
        BLUR_TMP.with(|cell| {
            let mut tmp = cell.borrow_mut();
            let need = w * h;
            if tmp.len() < need { tmp.resize(need, 0); }
            let tmp = &mut tmp[..need];

            // horizontal pass
            for y in 0..h {
                let row = (r.y as usize + y) * stride + r.x as usize;
                let (mut cr, mut cg, mut cb) = (0u32, 0u32, 0u32);
                let mut x1 = rad.min(w - 1);
                for xx in 0..=x1 {
                    let p = self.px[row + xx];
                    cr += (p >> 16) & 0xFF; cg += (p >> 8) & 0xFF; cb += p & 0xFF;
                }
                for x in 0..w {
                    let n = (x1 - x.saturating_sub(rad) + 1) as u32;
                    tmp[y * w + x] = ((cr / n) << 16) | ((cg / n) << 8) | (cb / n);
                    if x >= rad {
                        let p = self.px[row + x - rad];
                        cr -= (p >> 16) & 0xFF; cg -= (p >> 8) & 0xFF; cb -= p & 0xFF;
                    }
                    if x1 + 1 < w {
                        x1 += 1;
                        let p = self.px[row + x1];
                        cr += (p >> 16) & 0xFF; cg += (p >> 8) & 0xFF; cb += p & 0xFF;
                    }
                }
            }
            // vertical pass
            for x in 0..w {
                let (mut cr, mut cg, mut cb) = (0u32, 0u32, 0u32);
                let mut y1 = rad.min(h - 1);
                for yy in 0..=y1 {
                    let p = tmp[yy * w + x];
                    cr += (p >> 16) & 0xFF; cg += (p >> 8) & 0xFF; cb += p & 0xFF;
                }
                for y in 0..h {
                    let n = (y1 - y.saturating_sub(rad) + 1) as u32;
                    let c = ((cr / n) << 16) | ((cg / n) << 8) | (cb / n);
                    self.px[(r.y as usize + y) * stride + r.x as usize + x] = c;
                    if y >= rad {
                        let p = tmp[(y - rad) * w + x];
                        cr -= (p >> 16) & 0xFF; cg -= (p >> 8) & 0xFF; cb -= p & 0xFF;
                    }
                    if y1 + 1 < h {
                        y1 += 1;
                        let p = tmp[y1 * w + x];
                        cr += (p >> 16) & 0xFF; cg += (p >> 8) & 0xFF; cb += p & 0xFF;
                    }
                }
            }
        });
    }

    /// Liquid-glass panel: real backdrop blur, frosted tint, specular edges.
    /// The Windows-11 "acrylic" look with the macOS glass curvature.
    pub fn liquid_glass(&mut self, r: Rect, rad: i32, tint: u32, alpha: u8, blur: i32) {
        let Some(rr) = r.intersect(&self.clip) else { return };
        if blur > 0 {
            self.blur_region(rr, blur);
        }
        let rad = rad.max(0).min(rr.w / 2).min(rr.h / 2);
        let h = rr.h.max(1) as u32;
        for y in rr.y..rr.bottom() {
            // tint fades toward the bottom: light frosted top, clearer bottom
            let t = ((y - rr.y) as u32 * 255) / h;
            let a = ((alpha as u32) * (255 - t / 3)) / 255;
            for x in rr.x..rr.right() {
                if !in_rounded(rr, rad, x, y) {
                    continue;
                }
                self.blend(x, y, tint, a as u8);
                let dy = y - rr.y;
                let dx_left = x - rr.x;
                let dx_right = rr.right() - 1 - x;
                // Mostly Windows 11 acrylic/mica readability + subtle macOS liquid-glass edge.
                if dy == 0 { self.blend(x, y, 0x00FFFFFF, 48); }
                else if dy == 1 { self.blend(x, y, 0x00FFFFFF, 18); }
                if dx_left == 0 || dx_right == 0 { self.blend(x, y, 0x00FFFFFF, 16); }
                if y >= rr.bottom() - 2 { self.blend(x, y, 0x00000000, 28); }
                else if y >= rr.bottom() - 6 { self.blend(x, y, 0x00000000, 8); }
            }
        }
        self.border(rr, rad, 0x00FFFFFF, 42);
    }

    /// Soft drop shadow with a few falloff passes.
    pub fn shadow(&mut self, r: Rect, rad: i32, strength: u8) {
        for (i, a) in [(8, strength / 4), (5, strength / 3), (2, strength / 2)] {
            self.rounded_blend(
                Rect::new(r.x + i, r.y + i, r.w, r.h),
                rad + i,
                0x00000000,
                a,
            );
        }
    }

    pub fn border(&mut self, r: Rect, rad: i32, c: u32, a: u8) {
        if r.w <= 2 || r.h <= 2 {
            return;
        }
        // top/bottom
        self.rounded_blend(Rect::new(r.x + rad / 2, r.y, r.w - rad, 1), 0, c, a);
        self.rounded_blend(Rect::new(r.x + rad / 2, r.bottom() - 1, r.w - rad, 1), 0, c, a);
        // left/right
        self.rounded_blend(Rect::new(r.x, r.y + rad / 2, 1, r.h - rad), 0, c, a);
        self.rounded_blend(Rect::new(r.right() - 1, r.y + rad / 2, 1, r.h - rad), 0, c, a);
    }

    /// Blit an RGBA-ish opaque surface at (dx,dy).
    pub fn blit(&mut self, dx: i32, dy: i32, src: &Surface) {
        let dst = Rect::new(dx, dy, src.w, src.h);
        let Some(r) = dst.intersect(&self.clip) else { return };
        for y in r.y..r.bottom() {
            let sy = y - dy;
            for x in r.x..r.right() {
                let sx = x - dx;
                self.put(x, y, src.px[(sy * src.w + sx) as usize]);
            }
        }
    }

    /// Blit only inside a rounded rectangle, so window content never paints
    /// square corners over the rounded window body.
    pub fn blit_rounded(&mut self, dx: i32, dy: i32, src: &Surface, rad: i32) {
        let dst = Rect::new(dx, dy, src.w, src.h);
        let Some(r) = dst.intersect(&self.clip) else { return };
        for y in r.y..r.bottom() {
            let sy = y - dy;
            for x in r.x..r.right() {
                let sx = x - dx;
                if in_rounded(dst, rad, x, y) {
                    self.put(x, y, src.px[(sy * src.w + sx) as usize]);
                }
            }
        }
    }

    /// Draw a vertical linear gradient inside a rect.
    pub fn vgradient(&mut self, r: Rect, top: u32, bottom: u32) {
        let Some(r) = r.intersect(&self.clip) else { return };
        let denom = (r.h - 1).max(1) as u32;
        for y in 0..r.h {
            let t = (y as u32 * 255) / denom;
            let c = lerp_rgb(top, bottom, t as u8);
            self.fill(Rect::new(r.x, r.y + y, r.w, 1), c);
        }
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, c: u32) {
        self.fill(Rect::new(x, y, w, 1), c);
    }
    pub fn vline(&mut self, x: i32, y: i32, h: i32, c: u32) {
        self.fill(Rect::new(x, y, 1, h), c);
    }
}

/// Point-in-rounded-rect test matching `Surface::rounded`.
#[inline]
pub fn in_rounded(r: Rect, rad: i32, x: i32, y: i32) -> bool {
    let rad = rad.max(0).min(r.w / 2).min(r.h / 2);
    let lx = x - r.x;
    let ly = y - r.y;
    if lx < 0 || ly < 0 || lx >= r.w || ly >= r.h {
        return false;
    }
    if rad == 0 {
        return true;
    }
    let (cx, cy) = if lx < rad && ly < rad {
        (rad, rad)
    } else if lx >= r.w - rad && ly < rad {
        (r.w - rad - 1, rad)
    } else if lx < rad && ly >= r.h - rad {
        (rad, r.h - rad - 1)
    } else if lx >= r.w - rad && ly >= r.h - rad {
        (r.w - rad - 1, r.h - rad - 1)
    } else {
        return true;
    };
    let dx = lx - cx;
    let dy = ly - cy;
    dx * dx + dy * dy <= rad * rad
}

#[inline]
pub fn blend_px(bg: u32, fg: u32, a: u8) -> u32 {
    if a == 255 {
        return fg;
    }
    let ia = 255 - a as u32;
    let a = a as u32;
    let r = (((fg >> 16) & 0xFF) * a + ((bg >> 16) & 0xFF) * ia) / 255;
    let g = (((fg >> 8) & 0xFF) * a + ((bg >> 8) & 0xFF) * ia) / 255;
    let b = ((fg & 0xFF) * a + (bg & 0xFF) * ia) / 255;
    (r << 16) | (g << 8) | b
}

#[inline]
pub fn lerp_rgb(a: u32, b: u32, t: u8) -> u32 {
    let t = t as u32;
    let it = 255 - t;
    let r = (((a >> 16) & 0xFF) * it + ((b >> 16) & 0xFF) * t) / 255;
    let g = (((a >> 8) & 0xFF) * it + ((b >> 8) & 0xFF) * t) / 255;
    let bl = ((a & 0xFF) * it + (b & 0xFF) * t) / 255;
    (r << 16) | (g << 8) | bl
}

#[inline]
pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}
