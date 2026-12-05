//! Frame presentation: Linux framebuffer (/dev/fb0) or headless PPM.

use crate::surface::Surface;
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
            Presenter { fb, ppm: opts.ppm.clone(), ppm_written: false }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = opts.framebuffer;
            Presenter { ppm: opts.ppm.clone(), ppm_written: false }
        }
    }

    pub fn present(&mut self, s: &Surface, render: bool) {
        #[cfg(target_os = "linux")]
        if let Some(fb) = self.fb.as_mut() {
            fb.present(s);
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
