//! PS/2 mouse driver (auxiliary device, IRQ12, 3-byte packets).

#![allow(dead_code)]

use crate::io::{inb, outb};

const DATA: u16 = 0x60;
const CMD: u16 = 0x64;
const STATUS_AUX: u8 = 0x20; // output buffer full of aux data

#[derive(Clone, Copy, Default)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    // pending edge events
    pub left_click: bool,
    pub right_click: bool,
    pub left_release: bool,
}

static mut STATE: MouseState = MouseState {
    x: 400, y: 300, left: false, right: false, middle: false,
    left_click: false, right_click: false, left_release: false,
};

static mut PACKET: [u8; 3] = [0; 3];
static mut PACKET_IDX: usize = 0;
static mut SCREEN_W: i32 = 800;
static mut SCREEN_H: i32 = 600;

fn wait_write() { unsafe { let mut t = 100000u32; while inb(CMD) & 0x02 != 0 && t > 0 { t -= 1; } } }
fn wait_read() { unsafe { let mut t = 100000u32; while inb(CMD) & 0x01 == 0 && t > 0 { t -= 1; } } }

fn write_aux(val: u8) {
    unsafe {
        wait_write(); outb(CMD, 0xD4);
        wait_write(); outb(DATA, val);
    }
}

fn read_ack() -> u8 { unsafe { wait_read(); inb(DATA) } }

pub fn init(screen_w: i32, screen_h: i32) {
    set_screen(screen_w, screen_h);
    unsafe {
        STATE.x = screen_w / 2; STATE.y = screen_h / 2;
        // Flush output buffer.
        while inb(CMD) & 0x01 != 0 { let _ = inb(DATA); }
        // Enable auxiliary mouse device.
        wait_write(); outb(CMD, 0xA8);
        // Read controller command byte, then enable mouse IRQ (bit1) + keyboard IRQ (bit0).
        wait_write(); outb(CMD, 0x20);
        wait_read(); let cmd_byte = inb(DATA);
        wait_write(); outb(CMD, 0x60);
        wait_write(); outb(DATA, (cmd_byte | 0x03) & !0x20); // mouse_int|kbd_int, clear disable-mouse
        // Set defaults + enable data reporting.
        write_aux(0xF6); let _ = read_ack();
        write_aux(0xF4); let _ = read_ack();
        PACKET_IDX = 0;

    }
}

/// Called from IRQ12.
pub fn on_interrupt() {
    unsafe {
        let byte = inb(DATA);
        // Drop PS/2 protocol bytes (ACK/NAK/...).
        if byte == 0xFA || byte == 0xFE || byte == 0xEE || byte == 0xAA { return; }
        // Only accept aux bytes; resync on byte0 bit3.
        if PACKET_IDX == 0 && (byte & 0x08) == 0 { return; }
        PACKET[PACKET_IDX] = byte;
        PACKET_IDX += 1;
        if PACKET_IDX < 3 { return; }
        PACKET_IDX = 0;


        let b0 = PACKET[0];
        let dx = PACKET[1] as i32 - if b0 & 0x10 != 0 { 256 } else { 0 };
        let mut dy = PACKET[2] as i32 - if b0 & 0x20 != 0 { 256 } else { 0 };
        dy = -dy; // PS/2 Y is up-positive; screen Y is down

        let prev_left = STATE.left;
        STATE.left = b0 & 0x01 != 0;
        STATE.right = b0 & 0x02 != 0;
        STATE.middle = b0 & 0x04 != 0;

        STATE.x = (STATE.x + dx).clamp(0, SCREEN_W - 1);
        STATE.y = (STATE.y + dy).clamp(0, SCREEN_H - 1);

        if STATE.left && !prev_left { STATE.left_click = true; }
        if !STATE.left && prev_left { STATE.left_release = true; }
        if !STATE.left && prev_left { /* noop */ }
    }
}

pub fn set_screen(w: i32, h: i32) {
    unsafe {
        SCREEN_W = w.max(1); SCREEN_H = h.max(1);
        // re-clamp current position
        let s = &mut *core::ptr::addr_of_mut!(STATE);
        s.x = s.x.clamp(0, SCREEN_W - 1); s.y = s.y.clamp(0, SCREEN_H - 1);
    }
}

pub fn state() -> MouseState { unsafe { *core::ptr::addr_of!(STATE) } }

/// Read + clear pending edge events.
pub fn take_events() -> (bool, bool, bool) {
    unsafe {
        let s = &mut *core::ptr::addr_of_mut!(STATE);
        let e = (s.left_click, s.right_click, s.left_release);
        s.left_click = false; s.right_click = false; s.left_release = false;
        e
    }
}
