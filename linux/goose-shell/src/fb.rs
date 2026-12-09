//! Frame presentation: Linux framebuffer (/dev/fb0) or headless PPM.

use crate::surface::{Rect, Surface};
use std::path::PathBuf;

#[derive(Clone, Default)]
pub struct Options {
    /// Write the last frame as a binary PPM.
    pub ppm: Option<PathBuf>,
    /// Try /dev/fb0 (Linux only).
    pub framebuffer: bool,
}

pub struct Presenter {
    #[cfg(target_os = "linux")]
    fb: Option<FbDev>,
    ppm: Option<PathBuf>,
    ppm_written: bool,
    /// Previous frame, used to write only changed rows to the framebuffer.
    last: Option<Vec<u32>>,
    /// Render at this size and scale to physical framebuffer when set.
    render_override: Option<(i32, i32)>,
}

impl Presenter {
    pub fn open(opts: &Options) -> Self {
        #[cfg(target_os = "linux")]
        {
            let fb = if opts.framebuffer {
                match FbDev::open() {
                    Ok(d) => {
                        eprintln!("[goose-shell] framebuffer {}x{} {}bpp", d.w, d.h, d.bpp);
                        Some(d)
                    }
                    Err(e) => {
                        eprintln!("[goose-shell] no framebuffer: {e} (headless)");
                        None
                    }
                }
            } else {
                None
            };
            Presenter { fb, ppm: opts.ppm.clone(), ppm_written: false, last: None, render_override: None }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = opts.framebuffer;
            Presenter { ppm: opts.ppm.clone(), ppm_written: false, last: None, render_override: None }
        }
    }

    pub fn present(&mut self, s: &Surface, render: bool) {
        #[cfg(target_os = "linux")]
        if let Some(fb) = self.fb.as_mut() {
            if self.render_override.is_some() {
                fb.present_scaled(s);
                return;
            }
            // Only push rows that changed: a moving cursor costs a few rows
            // instead of a full 1080p framebuffer write (huge win in VMs).
            let stride = s.w as usize;
            match self.last.as_mut() {
                Some(prev) if prev.len() == s.px.len() => {
                    let h = s.h as usize;
                    let mut y = 0usize;
                    while y < h {
                        if s.px[y * stride..(y + 1) * stride] == prev[y * stride..(y + 1) * stride] {
                            y += 1;
                            continue;
                        }
                        let y0 = y;
                        while y < h
                            && s.px[y * stride..(y + 1) * stride]
                                != prev[y * stride..(y + 1) * stride]
                        {
                            y += 1;
                        }
                        prev[y0 * stride..y * stride].copy_from_slice(&s.px[y0 * stride..y * stride]);
                        fb.present_rows(y0 as i32, &s.px[y0 * stride..y * stride], stride);
                    }
                }
                _ => {
                    fb.present(s);
                    self.last = Some(s.px.clone());
                }
            }
            return;
        }
        let _ = render;
        if let Some(p) = &self.ppm {
            if !self.ppm_written {
                if let Err(e) = write_ppm(p, s) {
                    eprintln!("[goose-shell] ppm write failed: {e}");
                }
                self.ppm_written = true;
            }
        }
    }

    /// Present only `region` (rows already known to have changed), skipping
    /// the full-frame comparison.
    pub fn present_region(&mut self, s: &Surface, region: Rect) {
        #[cfg(target_os = "linux")]
        if let Some(fb) = self.fb.as_mut() {
            if self.render_override.is_some() {
                fb.present_scaled(s);
                return;
            }
            let Some(r) = region.intersect(&s.bounds()) else { return };
            let stride = s.w as usize;
            let rows = &s.px[r.y as usize * stride..r.bottom() as usize * stride];
            fb.present_rows(r.y, rows, stride);
            if let Some(prev) = self.last.as_mut() {
                if prev.len() == s.px.len() {
                    prev[r.y as usize * stride..r.bottom() as usize * stride].copy_from_slice(rows);
                }
            }
            return;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = region;
        self.present(s, true);
    }

    /// Try to change actual framebuffer output resolution. Returns true only
    /// when a live fbdev mode was set; caller can use render scaling fallback.
    pub fn change_resolution(&mut self, w: i32, h: i32) -> bool {
        #[cfg(target_os = "linux")]
        {
            let w = w.clamp(1, 7680); let h = h.clamp(1, 4320);
            if let Some(fb) = self.fb.as_mut() {
                if fb.set_resolution(w, h).is_ok() {
                    if let Ok(fresh) = FbDev::open() {
                        *fb = fresh;
                        self.last = None;
                        return true;
                    }
                }
            }
            false
        }
        #[cfg(not(target_os = "linux"))]
        { let _ = (w, h); false }
    }

    pub fn render_override(&self) -> Option<(i32, i32)> { self.render_override }

    pub fn set_render_override(&mut self, size: Option<(i32, i32)>) {
        self.render_override = size;
        #[cfg(target_os = "linux")]
        { self.last = None; }
    }

    /// Re-open the framebuffer if the kernel changed its resolution
    /// (e.g. VirtualBox autofit or a manual mode change).
    pub fn reprobe(&mut self) {
        #[cfg(target_os = "linux")]
        {
            let Some((w, h)) = probe_size() else { return };
            let changed = self.fb.as_ref().map(|fb| fb.w != w || fb.h != h).unwrap_or(false);
            if changed {
                self.fb = FbDev::open().ok();
                self.last = None;
            }
        }
    }

    pub fn backend(&self) -> &'static str {
        #[cfg(target_os = "linux")]
        if self.fb.is_some() {
            return "fbdev";
        }
        if self.ppm.is_some() {
            "ppm"
        } else {
            "headless"
        }
    }
}

pub fn probe_size() -> Option<(i32, i32)> {
    #[cfg(target_os = "linux")]
    {
        let t = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size").ok()?;
        let (w, h) = t.trim().split_once(',')?;
        return Some((w.trim().parse().ok()?, h.trim().parse().ok()?));
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

pub fn write_ppm(path: &PathBuf, s: &Surface) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = Vec::with_capacity((s.w * s.h * 3 + 32) as usize);
    out.extend_from_slice(format!("P6\n{} {}\n255\n", s.w, s.h).as_bytes());
    for &p in &s.px {
        out.push(((p >> 16) & 0xFF) as u8);
        out.push(((p >> 8) & 0xFF) as u8);
        out.push((p & 0xFF) as u8);
    }
    let mut f = std::fs::File::create(path)?;
    f.write_all(&out)
}

#[cfg(target_os = "linux")]
struct FbDev {
    file: std::fs::File,
    w: i32,
    h: i32,
    bpp: u32,
    stride: usize,
    buf: Vec<u8>,
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FbBitfield { offset: u32, length: u32, msb_right: u32 }

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FbVarScreenInfo {
    xres: u32, yres: u32,
    xres_virtual: u32, yres_virtual: u32,
    xoffset: u32, yoffset: u32,
    bits_per_pixel: u32, grayscale: u32,
    red: FbBitfield, green: FbBitfield, blue: FbBitfield, transp: FbBitfield,
    nonstd: u32, activate: u32, height: u32, width: u32, accel_flags: u32,
    pixclock: u32, left_margin: u32, right_margin: u32, upper_margin: u32, lower_margin: u32,
    hsync_len: u32, vsync_len: u32, sync: u32, vmode: u32, rotate: u32, colorspace: u32,
    reserved: [u32; 4],
}

#[cfg(target_os = "linux")]
unsafe extern "C" { fn ioctl(fd: i32, request: usize, arg: *mut FbVarScreenInfo) -> i32; }

#[cfg(target_os = "linux")]
const FBIOGET_VSCREENINFO: usize = 0x4600;
#[cfg(target_os = "linux")]
const FBIOPUT_VSCREENINFO: usize = 0x4601;

#[cfg(target_os = "linux")]
impl FbDev {
    fn open() -> std::io::Result<Self> {
        use std::fs;
        let (w, h) = probe_size()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "virtual_size"))?;
        let bpp: u32 = fs::read_to_string("/sys/class/graphics/fb0/bits_per_pixel")
            .ok()
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(32);
        let stride = fs::read_to_string("/sys/class/graphics/fb0/stride")
            .ok()
            .and_then(|t| t.trim().parse::<usize>().ok())
            .unwrap_or((w as usize) * (bpp as usize / 8));
        let file = fs::OpenOptions::new().write(true).open("/dev/fb0")?;
        let buf = vec![0u8; stride * h as usize];
        Ok(FbDev { file, w, h, bpp, stride, buf })
    }

    /// Ask the framebuffer driver for a real output mode change.
    fn set_resolution(&mut self, w: i32, h: i32) -> std::io::Result<()> {
        use std::os::unix::io::AsRawFd;
        let w = w.clamp(1, 7680) as u32;
        let h = h.clamp(1, 4320) as u32;
        let mut var = FbVarScreenInfo::default();
        let fd = self.file.as_raw_fd();
        let rc = unsafe { ioctl(fd, FBIOGET_VSCREENINFO, &mut var as *mut FbVarScreenInfo) };
        if rc != 0 { return Err(std::io::Error::last_os_error()); }
        var.xres = w; var.yres = h;
        var.xres_virtual = w; var.yres_virtual = h;
        var.xoffset = 0; var.yoffset = 0;
        var.bits_per_pixel = if var.bits_per_pixel == 0 { 32 } else { var.bits_per_pixel };
        var.activate = 0;
        let rc = unsafe { ioctl(fd, FBIOPUT_VSCREENINFO, &mut var as *mut FbVarScreenInfo) };
        if rc != 0 { return Err(std::io::Error::last_os_error()); }
        Ok(())
    }

    /// Write a run of rows starting at y0 in one seek+write.
    fn present_rows(&mut self, y0: i32, rows: &[u32], stride: usize) {
        use std::io::{Seek, SeekFrom, Write};
        if y0 < 0 || stride != self.w as usize || rows.is_empty() || rows.len() % stride != 0 {
            return;
        }
        let count = rows.len() / stride;
        if y0 + count as i32 > self.h {
            return;
        }
        let off = y0 as usize * self.stride;
        let n = match self.bpp {
            32 => {
                for (i, &p) in rows.iter().enumerate() {
                    let j = i * 4;
                    self.buf[j] = (p & 0xFF) as u8;
                    self.buf[j + 1] = ((p >> 8) & 0xFF) as u8;
                    self.buf[j + 2] = ((p >> 16) & 0xFF) as u8;
                    self.buf[j + 3] = 0;
                }
                rows.len() * 4
            }
            16 => {
                for (i, &p) in rows.iter().enumerate() {
                    let r = ((p >> 16) & 0xFF) as u16 >> 3;
                    let g = ((p >> 8) & 0xFF) as u16 >> 2;
                    let b = (p & 0xFF) as u16 >> 3;
                    let v = (r << 11) | (g << 5) | b;
                    let j = i * 2;
                    self.buf[j] = (v & 0xFF) as u8;
                    self.buf[j + 1] = (v >> 8) as u8;
                }
                rows.len() * 2
            }
            _ => return,
        };
        if self.file.seek(SeekFrom::Start(off as u64)).is_ok() {
            let _ = self.file.write_all(&self.buf[..n]);
            let _ = self.file.flush();
        }
    }

    /// Nearest-neighbor scale `s` into the framebuffer size, output one row at a time.
    fn present_scaled(&mut self, s: &Surface) {
        if s.w <= 0 || s.h <= 0 || self.w <= 0 || self.h <= 0 || s.px.is_empty() { return; }
        let out_w = self.w as usize;
        let src_w = s.w as usize;
        let src_h = s.h as usize;
        let mut row = vec![0u32; out_w];
        for oy in 0..self.h {
            let sy = (oy as usize * src_h / self.h as usize).min(src_h - 1);
            for ox in 0..out_w {
                let sx = (ox * src_w / out_w).min(src_w - 1);
                row[ox] = s.px[(sy * src_w + sx).min(s.px.len() - 1)];
            }
            self.present_rows(oy, &row, out_w);
        }
    }

    fn present(&mut self, s: &Surface) {
        use std::io::{Seek, SeekFrom, Write};
        if s.w != self.w || s.h != self.h {
            return;
        }
        match self.bpp {
            32 => {
                for y in 0..self.h {
                    let row = y as usize * self.stride;
                    for x in 0..self.w {
                        let p = s.px[(y * self.w + x) as usize];
                        let i = row + x as usize * 4;
                        self.buf[i] = (p & 0xFF) as u8;
                        self.buf[i + 1] = ((p >> 8) & 0xFF) as u8;
                        self.buf[i + 2] = ((p >> 16) & 0xFF) as u8;
                        self.buf[i + 3] = 0;
                    }
                }
            }
            16 => {
                for y in 0..self.h {
                    let row = y as usize * self.stride;
                    for x in 0..self.w {
                        let p = s.px[(y * self.w + x) as usize];
                        let r = ((p >> 16) & 0xFF) as u16 >> 3;
                        let g = ((p >> 8) & 0xFF) as u16 >> 2;
                        let b = (p & 0xFF) as u16 >> 3;
                        let v = (r << 11) | (g << 5) | b;
                        let i = row + x as usize * 2;
                        self.buf[i] = (v & 0xFF) as u8;
                        self.buf[i + 1] = (v >> 8) as u8;
                    }
                }
            }
            _ => return,
        }
        if self.file.seek(SeekFrom::Start(0)).is_ok() {
            let _ = self.file.write_all(&self.buf);
            let _ = self.file.flush();
        }
    }
}
