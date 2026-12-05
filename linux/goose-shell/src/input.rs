//! Linux input (evdev) -> shell events. Non-Linux builds get a no-op source so
//! the shell still compiles and can render headless PPM frames on any host.

use std::sync::mpsc::{channel, Receiver};
#[cfg(target_os = "linux")]
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    Escape,
    Tab,
    Space,
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    MouseMove(i32, i32),
    MouseAbs(i32, i32),
    MouseButton(bool),
    Wheel(i32),
    Key(Key, bool),
}

#[cfg(target_os = "linux")]
pub fn spawn() -> Receiver<Event> {
    use std::fs;
    use std::thread;

    let (tx, rx) = channel::<Event>();
    let mut spawned = 0;
    if let Ok(rd) = fs::read_dir("/dev/input") {
        for e in rd.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("event") {
                continue;
            }
            let path = format!("/dev/input/{name}");
            let tx = tx.clone();
            if thread::Builder::new()
                .name(format!("evdev-{name}"))
                .spawn(move || read_device(&path, tx))
                .is_ok()
            {
                spawned += 1;
            }
        }
    }
    if spawned == 0 {
        eprintln!("[goose-shell] no /dev/input/event* devices (headless input)");
    }
    drop(tx);
    rx
}

#[cfg(target_os = "linux")]
fn read_device(path: &str, tx: Sender<Event>) {
    use std::fs::File;
    use std::io::Read;

    let ev_size = if std::mem::size_of::<usize>() == 8 { 24 } else { 16 };
    let (t_off, c_off, v_off) = if ev_size == 24 {
        (16usize, 18usize, 20usize)
    } else {
        (8usize, 10usize, 12usize)
    };
    let mut f = match File::open(path) {
        Ok(f) => f,
        Err(_) => return,
    };
    let mut buf = [0u8; 24];
    let mut shift = false;
    loop {
        if f.read_exact(&mut buf[..ev_size]).is_err() {
            return;
        }
        let ty = u16::from_le_bytes([buf[t_off], buf[t_off + 1]]);
        let code = u16::from_le_bytes([buf[c_off], buf[c_off + 1]]);
        let val = i32::from_le_bytes([buf[v_off], buf[v_off + 1], buf[v_off + 2], buf[v_off + 3]]);
        let ev = match ty {
            1 => {
                // EV_KEY
                match code {
                    0x110 => Some(Event::MouseButton(val != 0)), // BTN_LEFT
                    42 | 54 => {
                        shift = val != 0;
                        None
                    }
                    0..=1 => None,
                    _ => key_for(code, shift).map(|k| Event::Key(k, val != 0)),
                }
            }
            2 => {
                // EV_REL
                match code {
                    0 => Some(Event::MouseMove(val, 0)),
                    1 => Some(Event::MouseMove(0, val)),
                    8 => Some(Event::Wheel(val)),
                    _ => None,
                }
            }
            3 => {
                // EV_ABS (tablet, 0..=0x7FFF typical)
                match code {
                    0 => Some(Event::MouseAbs(val, -1)),
                    1 => Some(Event::MouseAbs(-1, val)),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(ev) = ev {
            if tx.send(ev).is_err() {
                return;
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn key_for(code: u16, shift: bool) -> Option<Key> {
    let ch = match code {
        2..=10 => {
            let digits = ['1', '2', '3', '4', '5', '6', '7', '8', '9'];
            let syms = ['!', '@', '#', '$', '%', '^', '&', '*', '('];
            let i = (code - 2) as usize;
            if shift { syms[i] } else { digits[i] }
        }
        11 => {
            if shift { ')' } else { '0' }
        }
        12 => {
            if shift { '_' } else { '-' }
        }
        13 => {
            if shift { '+' } else { '=' }
        }
        16..=25 => {
            let row = ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'];
            letter(row[(code - 16) as usize], shift)
        }
        26 => {
            if shift { '{' } else { '[' }
        }
        27 => {
            if shift { '}' } else { ']' }
        }
        30..=38 => {
            let row = ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'];
            letter(row[(code - 30) as usize], shift)
        }
        39 => {
            if shift { ':' } else { ';' }
        }
        40 => {
            if shift { '"' } else { '\'' }
        }
        41 => {
            if shift { '~' } else { '`' }
        }
        43 => {
            if shift { '|' } else { '\\' }
        }
        44..=50 => {
            let row = ['z', 'x', 'c', 'v', 'b', 'n', 'm'];
            letter(row[(code - 44) as usize], shift)
        }
        51 => {
            if shift { '<' } else { ',' }
        }
        52 => {
            if shift { '>' } else { '.' }
        }
        53 => {
            if shift { '?' } else { '/' }
        }
        28 | 96 => return Some(Key::Enter),
        14 => return Some(Key::Backspace),
        1 => return Some(Key::Escape),
        15 => return Some(Key::Tab),
        57 => return Some(Key::Space),
        103 => return Some(Key::Up),
        105 => return Some(Key::Left),
        106 => return Some(Key::Right),
        108 => return Some(Key::Down),
        _ => return None,
    };
    Some(Key::Char(ch))
}

#[cfg(target_os = "linux")]
#[inline]
fn letter(c: char, shift: bool) -> char {
    if shift {
        c.to_ascii_uppercase()
    } else {
        c
    }
}

#[cfg(not(target_os = "linux"))]
pub fn spawn() -> Receiver<Event> {
    let (_tx, rx) = channel::<Event>();
    rx
}
