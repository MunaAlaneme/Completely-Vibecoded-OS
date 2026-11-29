//! Minimal PS/2 keyboard driver (IRQ1, scancode set 1).

use crate::io::inb;
use core::sync::atomic::{AtomicUsize, Ordering};

const DATA_PORT: u16 = 0x60;
const BUF_SIZE: usize = 256;

static mut KEY_BUF: [u8; BUF_SIZE] = [0; BUF_SIZE];
static HEAD: AtomicUsize = AtomicUsize::new(0);
static TAIL: AtomicUsize = AtomicUsize::new(0);

pub fn init() {
    // Drain any pending scancode.
    unsafe { let _ = inb(DATA_PORT); }
}

/// Called from IRQ1.
pub fn on_interrupt() {
    // Don't consume PS/2 mouse (aux) bytes; those raise IRQ12, not IRQ1.
    if unsafe { inb(0x64) } & 0x20 != 0 { return; }
    let scancode = unsafe { inb(DATA_PORT) };
    // Ignore break codes (key releases) for the simple event queue.
    if scancode & 0x80 != 0 {
        return;
    }
    let head = HEAD.load(Ordering::Relaxed);
    let next = (head + 1) % BUF_SIZE;
    if next != TAIL.load(Ordering::Relaxed) {
        unsafe { KEY_BUF[head] = scancode; }
        HEAD.store(next, Ordering::Relaxed);
    }
}

/// Pop a raw scancode if available.
pub fn poll_scancode() -> Option<u8> {
    let tail = TAIL.load(Ordering::Relaxed);
    if tail == HEAD.load(Ordering::Relaxed) {
        return None;
    }
    let sc = unsafe { KEY_BUF[tail] };
    TAIL.store((tail + 1) % BUF_SIZE, Ordering::Relaxed);
    Some(sc)
}

/// Translate scancode-set-1 make codes to ASCII (US layout, subset).
pub fn scancode_to_ascii(sc: u8) -> Option<u8> {
    const TABLE: [u8; 0x3A] = {
        let mut t = [0u8; 0x3A];
        // digits row
        t[0x02] = b'1'; t[0x03] = b'2'; t[0x04] = b'3'; t[0x05] = b'4'; t[0x06] = b'5';
        t[0x07] = b'6'; t[0x08] = b'7'; t[0x09] = b'8'; t[0x0A] = b'9'; t[0x0B] = b'0';
        t[0x0C] = b'-'; t[0x0D] = b'='; t[0x0E] = 8; // backspace
        t[0x0F] = b'\t';
        t[0x10] = b'q'; t[0x11] = b'w'; t[0x12] = b'e'; t[0x13] = b'r'; t[0x14] = b't';
        t[0x15] = b'y'; t[0x16] = b'u'; t[0x17] = b'i'; t[0x18] = b'o'; t[0x19] = b'p';
        t[0x1A] = b'['; t[0x1B] = b']'; t[0x1C] = b'\n';
        t[0x1E] = b'a'; t[0x1F] = b's'; t[0x20] = b'd'; t[0x21] = b'f'; t[0x22] = b'g';
        t[0x23] = b'h'; t[0x24] = b'j'; t[0x25] = b'k'; t[0x26] = b'l'; t[0x27] = b';';
        t[0x28] = b'\''; t[0x29] = b'`'; t[0x2B] = b'\\';
        t[0x2C] = b'z'; t[0x2D] = b'x'; t[0x2E] = b'c'; t[0x2F] = b'v'; t[0x30] = b'b';
        t[0x31] = b'n'; t[0x32] = b'm'; t[0x33] = b','; t[0x34] = b'.'; t[0x35] = b'/';
        t[0x39] = b' ';
        t
    };
    if sc == 0x39 { return Some(b' '); }
    if (sc as usize) < TABLE.len() {
        let c = TABLE[sc as usize];
        if c != 0 { return Some(c); }
    }
    None
}
