//! Minimal audio output for the shell.
//!
//! Writes 16-bit stereo PCM to the OSS emulation device (`/dev/dsp`), which
//! the appliance kernel provides through `SND_PCM_OSS`. Notes are synthesized
//! on a background thread so drawing never blocks. On hosts without the
//! device (e.g. macOS) everything is a silent no-op.

use std::fs::File;
use std::io::Write;
use std::os::raw::c_ulong;
use std::os::unix::io::AsRawFd;
use std::sync::mpsc::{channel, Sender};
use std::thread;

const SNDCTL_DSP_SETFMT: c_ulong = 0xC004_5005;
const SNDCTL_DSP_CHANNELS: c_ulong = 0xC004_5006;
const SNDCTL_DSP_SPEED: c_ulong = 0xC004_5002;
const AFMT_S16_LE: i32 = 0x10;

extern "C" {
    fn ioctl(fd: i32, request: c_ulong, ...) -> i32;
}

pub struct Audio {
    tx: Option<Sender<(f32, u32)>>,
}

impl Audio {
    pub fn open() -> Self {
        let (tx, rx) = channel::<(f32, u32)>();
        let spawned = thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let Ok(mut dev) = File::options().write(true).open("/dev/dsp") else {
                    return;
                };
                let fd = dev.as_raw_fd();
                let ok = unsafe {
                    let mut fmt = AFMT_S16_LE;
                    let mut ch = 2;
                    let mut rate = 44100;
                    ioctl(fd, SNDCTL_DSP_SETFMT, &mut fmt as *mut i32) == 0
                        && ioctl(fd, SNDCTL_DSP_CHANNELS, &mut ch as *mut i32) == 0
                        && ioctl(fd, SNDCTL_DSP_SPEED, &mut rate as *mut i32) == 0
                };
                if !ok {
                    return;
                }
                for (freq, ms) in rx {
                    write_tone(&mut dev, freq, ms);
                }
            })
            .is_ok();
        Audio { tx: if spawned { Some(tx) } else { None } }
    }

    pub fn tone(&self, freq: f32, ms: u32) {
        if let Some(tx) = &self.tx {
            let _ = tx.send((freq, ms));
        }
    }

    pub fn click(&self) {
        self.tone(700.0, 22);
    }

    pub fn chime(&self) {
        self.tone(523.25, 130);
        self.tone(659.25, 130);
        self.tone(783.99, 200);
    }
}

fn write_tone(dev: &mut File, freq: f32, ms: u32) {
    const RATE: u32 = 44100;
    let n = (RATE as u64 * ms as u64 / 1000) as usize;
    if n == 0 {
        return;
    }
    let mut buf = Vec::with_capacity(n * 4);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let attack = (i as f32 / 220.0).min(1.0);
        let decay = 1.0 - i as f32 / n as f32;
        let v = ((t * freq * std::f32::consts::TAU).sin() * attack * decay * 7000.0) as i16;
        buf.extend_from_slice(&v.to_le_bytes());
        buf.extend_from_slice(&v.to_le_bytes());
    }
    let _ = dev.write_all(&buf);
    let _ = dev.flush();
}

/// Frequency of a note name like `C#4` or `A5` (equal temperament, A4=440).
pub fn note_freq(name: &str) -> f32 {
    let mut it = name.chars();
    let mut semi: i32 = match it.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => 0,
    };
    let mut octave: i32 = 4;
    for ch in it {
        match ch {
            '#' => semi += 1,
            'b' => semi -= 1,
            d if d.is_ascii_digit() => octave = d.to_digit(10).unwrap_or(4) as i32,
            _ => {}
        }
    }
    let midi = 12 * (octave + 1) + semi;
    440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0)
}
