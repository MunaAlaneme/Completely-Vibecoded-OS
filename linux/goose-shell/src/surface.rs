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
}

impl Surface {
    pub fn new(w: i32, h: i32, fill: u32) -> Self {
        Surface { w, h, px: vec![fill; (w.max(1) * h.max(1)) as usize] }
    }

    #[inline]
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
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
        if a == 0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = (y * self.w + x) as usize;
        self.px[i] = blend_px(self.px[i], c, a);
    }

    pub fn fill(&mut self, r: Rect, c: u32) {
        let Some(r) = r.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let base = (y * self.w) as usize;
            for x in r.x..r.right() {
                self.px[base + x as usize] = c;
            }
        }
    }

    pub fn blend_rect(&mut self, r: Rect, c: u32, a: u8) {
        if a == 0 {
            return;
        }
        let Some(r) = r.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let base = (y * self.w) as usize;
            for x in r.x..r.right() {
                let i = base + x as usize;
                self.px[i] = blend_px(self.px[i], c, a);
            }
        }
    }

    /// Filled rounded rectangle (radius clamped to half the smaller side).
    pub fn rounded(&mut self, r: Rect, rad: i32, c: u32) {
        self.rounded_blend(r, rad, c, 255);
    }

    pub fn rounded_blend(&mut self, r: Rect, rad: i32, c: u32, a: u8) {
        let Some(r) = r.intersect(&self.bounds()) else { return };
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
        let Some(r) = dst.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let sy = y - dy;
            for x in r.x..r.right() {
                let sx = x - dx;
                self.put(x, y, src.px[(sy * src.w + sx) as usize]);
            }
        }
    }

    /// Draw a vertical linear gradient inside a rect.
    pub fn vgradient(&mut self, r: Rect, top: u32, bottom: u32) {
        let Some(r) = r.intersect(&self.bounds()) else { return };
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
