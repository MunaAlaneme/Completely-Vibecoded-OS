//! PS/2 mouse driver (aux, IRQ12) + absolute `usb-tablet` API. Render-space,
//! symmetric, sub-pixel, always clamped. Robust + rewritten.

#![allow(dead_code)]

use crate::io::{inb, outb};

const DATA: u16 = 0x60;
const CMD: u16 = 0x64;
const STATUS_AUX: u8 = 0x20; // output-buffer-full of aux data
const STATUS_OBF: u8 = 0x01;

#[derive(Clone, Copy, Default)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    pub left_click: bool,
    pub right_click: bool,
    pub left_release: bool,
}

static mut STATE: MouseState = MouseState { x: 0, y: 0, left: false, right: false, middle: false, left_click: false, right_click: false, left_release: false };
static mut PACKET: [u8; 3] = [0; 3];
static mut PACKET_IDX: usize = 0;
static mut SCREEN_W: i32 = 1280;
static mut SCREEN_H: i32 = 720;
static mut ACC_X: f32 = 0.0;
static mut ACC_Y: f32 = 0.0;
static mut SENSITIVITY: f32 = 1.0;
/// When the virtio absolute tablet is active, PS/2 motion packets are stale
/// relative deltas from QEMU's *other* pointer device. Applying them fights
/// the absolute coordinates and randomly clamps the cursor to a corner.
static mut ABSOLUTE_MODE: bool = false;
/// Fixed calibration offset (in render pixels) for absolute tablets whose
/// reported coordinates are shifted by window decorations / host scaling.
static mut ABS_OFF_X: i32 = 0;
static mut ABS_OFF_Y: i32 = 0;

// ---- i8042 ----------------------------------------------------------------

fn wait_write() { unsafe { let mut t = 100_000u32; while inb(CMD) & 0x02 != 0 && t > 0 { t -= 1; core::hint::spin_loop(); } } }
fn wait_read() { unsafe { let mut t = 100_000u32; while inb(CMD) & STATUS_OBF == 0 && t > 0 { t -= 1; core::hint::spin_loop(); } } }

fn write_cmd(val: u8) { unsafe { wait_write(); outb(CMD, val); } }
fn write_data(val: u8) { unsafe { wait_write(); outb(DATA, val); } }
fn read_data() -> u8 { unsafe { wait_read(); inb(DATA) } }

/// Send a byte to the auxiliary (mouse) device via the i8042.
fn write_aux(val: u8) { write_cmd(0xD4); write_data(val); }
fn read_ack() -> u8 { read_data() }

pub fn init(screen_w: i32, screen_h: i32) {
    set_screen(screen_w, screen_h);
    unsafe {
        (*core::ptr::addr_of_mut!(STATE)).x = SCREEN_W / 2;
        (*core::ptr::addr_of_mut!(STATE)).y = SCREEN_H / 2;
    }
    unsafe {
        // flush output buffer
        let mut t = 100_000u32;
        while inb(CMD) & STATUS_OBF != 0 && t > 0 { let _ = inb(DATA); t -= 1; }
        // enable auxiliary device
        write_cmd(0xA8);
        // read controller command byte; enable keyboard + mouse interrupts; clear disable-mouse
        write_cmd(0x20);
        let cmd_byte = read_data();
        write_cmd(0x60);
        write_data((cmd_byte | 0x01 | 0x02) & !0x20); // KBD_INT|MOUSE_INT, ~DISABLE_MOUSE
        // reset-to-defaults + enable data reporting
        write_aux(0xF6); let _ = read_ack();
        write_aux(0xF4); let _ = read_ack();
    }
    unsafe { PACKET_IDX = 0; ACC_X = 0.0; ACC_Y = 0.0; }
}

// ---- IRQ12 ----------------------------------------------------------------

/// Called from IRQ12.
pub fn on_interrupt() {
    unsafe {
        let byte = inb(DATA);
        handle_byte(byte);
    }
}

pub fn poll() {
    unsafe {
        for _ in 0..16 {
            let status = inb(CMD);
            if status & STATUS_OBF == 0 { break; }
            if status & STATUS_AUX == 0 { break; }
            let byte = inb(DATA);
            handle_byte(byte);
        }
    }
}

unsafe fn handle_byte(byte: u8) {
    unsafe {
        // Drain the i8042, but never let relative deltas move an absolute cursor.
        if ABSOLUTE_MODE { return; }
        // We only want aux data on IRQ12; ignore keyboard byte on shared line.
        // Drop PS/2 protocol responses.
        if byte == 0xFA || byte == 0xFE || byte == 0xEE || byte == 0xAA { return; }
        // resync: byte0 always has bit3=1
        if PACKET_IDX == 0 && (byte & 0x08) == 0 { return; }
        PACKET[PACKET_IDX] = byte;
        PACKET_IDX += 1;
        if PACKET_IDX < 3 { return; }
        PACKET_IDX = 0;

        let b0 = PACKET[0];
        // PS/2 9-bit signed deltas: sign in byte0 bit4 (X) / bit5 (Y)
        let raw_dx = PACKET[1] as i32 - if b0 & 0x10 != 0 { 256 } else { 0 };
        let raw_dy = PACKET[2] as i32 - if b0 & 0x20 != 0 { 256 } else { 0 };

        // convert hardware px -> render space; **symmetric, lossless, no truncation**
        // scale = actual render->hardware ratio (render::present), not just dpi
        let scale = hw_scale();
        let sens = SENSITIVITY;
        const Y_INVERT: bool = true; // PS/2 Y up-positive; screen Y down
        ACC_X += raw_dx as f32 * sens / scale;
        ACC_Y += if Y_INVERT { -(raw_dy as f32) * sens / scale } else { raw_dy as f32 * sens / scale };
        let dx = trunc_i(ACC_X); let dy = trunc_i(ACC_Y);
        ACC_X -= dx as f32; ACC_Y -= dy as f32;

        // buttons
        let prev_left = STATE.left;
        STATE.left = b0 & 0x01 != 0;
        STATE.right = b0 & 0x02 != 0;
        STATE.middle = b0 & 0x04 != 0;
        if STATE.left && !prev_left { STATE.left_click = true; }
        if !STATE.left && prev_left { STATE.left_release = true; }

        // clamp, symmetric
        STATE.x = (STATE.x + dx).clamp(0, SCREEN_W - 1);
        STATE.y = (STATE.y + dy).clamp(0, SCREEN_H - 1);
    }
}

#[inline] fn trunc_i(v: f32) -> i32 { if v >= 0.0 { v as i32 } else { -((-v) as i32) } }
#[inline] fn hw_scale() -> f32 {
    let r = crate::goose::render::renderer();
    let sx = r.fb_width as f32 / (r.width.max(1)) as f32;
    let sy = r.fb_height as f32 / (r.height.max(1)) as f32;
    let s = if sx > sy { sx } else { sy };
    if s < 0.25 { 0.25 } else { s }
}

// ---- screen space ---------------------------------------------------------

pub fn set_screen(w: i32, h: i32) {
    unsafe {
        SCREEN_W = w.max(1); SCREEN_H = h.max(1);
        let s = &mut *core::ptr::addr_of_mut!(STATE);
        s.x = s.x.clamp(0, SCREEN_W - 1); s.y = s.y.clamp(0, SCREEN_H - 1);
    }
}

pub fn screen() -> (i32, i32) { unsafe { (SCREEN_W, SCREEN_H) } }

// ---- absolute (usb-tablet) ------------------------------------------------

pub fn set_absolute(ax: i32, ay: i32) {
    unsafe {
        let s = &mut *core::ptr::addr_of_mut!(STATE);
        let x = ax.wrapping_add(ABS_OFF_X).clamp(0, SCREEN_W - 1);
        let y = ay.wrapping_add(ABS_OFF_Y).clamp(0, SCREEN_H - 1);
        s.x = x; s.y = y;
        ACC_X = 0.0; ACC_Y = 0.0;
    }
}
/// Fixed calibration offset for absolute tablets (render pixels).
pub fn set_absolute_offset(dx: i32, dy: i32) {
    unsafe { ABS_OFF_X = dx; ABS_OFF_Y = dy; }
}
/// Ignore PS/2 relative packets while an absolute tablet supplies coordinates.
pub fn set_absolute_mode(on: bool) { unsafe { ABSOLUTE_MODE = on; ACC_X = 0.0; ACC_Y = 0.0; } }
pub fn set_buttons(left: bool, right: bool, middle: bool) { unsafe { let s=&mut*core::ptr::addr_of_mut!(STATE); let p=s.left; s.left=left; s.right=right; s.middle=middle; if left&&!p {s.left_click=true;} if !left&&p {s.left_release=true;} } }
pub fn set_sensitivity(s: f32) { unsafe { SENSITIVITY = if s < 0.25 { 0.25 } else { s }; } }
pub fn sensitivity() -> f32 { unsafe { SENSITIVITY } }

// ---- query ----------------------------------------------------------------

pub fn state() -> MouseState { unsafe { *core::ptr::addr_of!(STATE) } }
pub fn take_events() -> (bool, bool, bool) { unsafe { let s=&mut*core::ptr::addr_of_mut!(STATE); let e=(s.left_click,s.right_click,s.left_release); s.left_click=false; s.right_click=false; s.left_release=false; e } }
