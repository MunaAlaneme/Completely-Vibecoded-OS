//! Minimal USB HID absolute tablet driver for QEMU UHCI (PIIX3).
//!
//! QEMU usb-tablet HID boot report (6 bytes):
//!   [0] buttons bit0=left bit1=right bit2=middle
//!   [1..2] X little-endian, 0..32767
//!   [3..4] Y little-endian, 0..32767
//!   [5] wheel (ignored)
//!
//! Coordinates are absolute; convert to screen pixels and call mouse::set_absolute.

#![allow(dead_code)]

use crate::pci;
use core::sync::atomic::{fence, Ordering};

const UHCI_CLASS: u8 = 0x0C;
const UHCI_SUBCLASS: u8 = 0x03;
const UHCI_PROGIF: u8 = 0x00;

const REG_USBCMD: u16 = 0x00;
const REG_USBSTS: u16 = 0x02;
const REG_USBINTR: u16 = 0x04;
const REG_FRNUM: u16 = 0x06;
const REG_FRBASEADD: u16 = 0x08;
const REG_SOFMOD: u16 = 0x0C;
const REG_PORTSC1: u16 = 0x10;
const REG_PORTSC2: u16 = 0x12;

const USBCMD_RS: u16 = 1 << 0;
const USBCMD_HCRESET: u16 = 1 << 1;
const USBCMD_GRESET: u16 = 1 << 2;
const USBCMD_CF: u16 = 1 << 6;
const USBCMD_MAXP: u16 = 1 << 7;

const USBSTS_USBINT: u16 = 1 << 0;
const USBSTS_ERROR: u16 = 1 << 1;
const USBSTS_RD: u16 = 1 << 2;
const USBSTS_HSE: u16 = 1 << 3;
const USBSTS_HCPE: u16 = 1 << 4;
const USBSTS_HCH: u16 = 1 << 5;

const PORTSC_CCS: u16 = 1 << 0;
const PORTSC_CSC: u16 = 1 << 1;
const PORTSC_PED: u16 = 1 << 2;
const PORTSC_PEDC: u16 = 1 << 3;
const PORTSC_PR: u16 = 1 << 8;
const PORTSC_LSDA: u16 = 1 << 9;

const TD_LINK_PTR_T: u32 = 1 << 0;
const TD_LINK_PTR_QH: u32 = 1 << 1;
const TD_CTRL_ACTLEN: u32 = 0x7FF;
const TD_CTRL_STATUS: u32 = 0xFF << 16;
const TD_CTRL_ACTIVE: u32 = 1 << 23;
const TD_CTRL_IOC: u32 = 1 << 24;
const TD_CTRL_LS: u32 = 1 << 26;
const TD_CTRL_CERR: u32 = 3 << 27;
const TD_CTRL_SPD: u32 = 1 << 29;
const TD_TOKEN_PID_IN: u32 = 0x69;
const TD_TOKEN_PID_OUT: u32 = 0xE1;
const TD_TOKEN_PID_SETUP: u32 = 0x2D;

const QH_HEAD_T: u32 = 1 << 0;
const QH_HEAD_QH: u32 = 1 << 1;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Td {
    link: u32,
    ctrl: u32,
    token: u32,
    buffer: u32,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Qh {
    head: u32,
    elem: u32,
}

#[repr(C, align(32))]
struct Uhci {
    io: u16,
    present: bool,
    addr: u8,
    endpoint: u8,
    max_packet: u16,
    low_speed: bool,
    saw_event: bool,
    intr_toggle: u8,
    frame_list: [u32; 1024],
    qh: Qh,
    tds: [Td; 8],
    ctrl_buf: [u8; 64],
    intr_buf: [u8; 8],
    intr_td: Td,
}

static mut UHCI: Uhci = Uhci {
    io: 0, present: false, addr: 0, endpoint: 1, max_packet: 8, low_speed: false, saw_event: false, intr_toggle: 0,
    frame_list: [0; 1024],
    qh: Qh { head: QH_HEAD_T, elem: TD_LINK_PTR_T },
    tds: [Td { link: TD_LINK_PTR_T, ctrl: 0, token: 0, buffer: 0 }; 8],
    ctrl_buf: [0; 64],
    intr_buf: [0; 8],
    intr_td: Td { link: TD_LINK_PTR_T, ctrl: 0, token: 0, buffer: 0 },
};

#[inline] unsafe fn outw(port: u16, val: u16) { crate::io::outw(port, val); }
#[inline] unsafe fn inw(port: u16) -> u16 { crate::io::inw(port) }
#[inline] unsafe fn outl(port: u16, val: u32) { crate::io::outl(port, val); }
#[inline] unsafe fn inl(port: u16) -> u32 { crate::io::inl(port) }

fn phys_addr<T>(r: &T) -> u32 { r as *const T as u32 }

fn delay_ms(ms: u64) {
    let start = crate::pit::millis();
    while crate::pit::millis().wrapping_sub(start) < ms { core::hint::spin_loop(); }
}

unsafe fn td_token(pid: u32, addr: u8, endp: u8, toggle: u8, len: usize) -> u32 {
    let max_len = if len == 0 { 0x7FFu32 } else { (len as u32 - 1) & 0x7FF };
    pid | ((addr as u32) << 8) | (((endp as u32) & 0xF) << 15) | (((toggle as u32) & 1) << 19) | (max_len << 21)
}

unsafe fn wait_td(td: &Td, timeout_ms: u64) -> bool {
    let start = crate::pit::millis();
    loop {
        let ctrl = core::ptr::read_volatile(&td.ctrl);
        if ctrl & TD_CTRL_ACTIVE == 0 {
            return (ctrl & 0x007F_0000) == 0; // no error bits
        }
        if crate::pit::millis().wrapping_sub(start) > timeout_ms { return false; }
        core::hint::spin_loop();
    }
}

unsafe fn control_transfer(u: &mut Uhci, req_type: u8, req: u8, value: u16, index: u16, len: u16, out_data: bool) -> bool {
    let setup: [u8; 8] = [
        req_type, req,
        (value & 0xFF) as u8, (value >> 8) as u8,
        (index & 0xFF) as u8, (index >> 8) as u8,
        (len & 0xFF) as u8, (len >> 8) as u8,
    ];
    u.ctrl_buf[..8].copy_from_slice(&setup);

    let ls = if u.low_speed { TD_CTRL_LS } else { 0 };
    let mut n = 0usize;
    u.tds[n] = Td {
        link: phys_addr(&u.tds[n + 1]),
        ctrl: TD_CTRL_ACTIVE | TD_CTRL_CERR | ls,
        token: td_token(TD_TOKEN_PID_SETUP, u.addr, 0, 0, 8),
        buffer: phys_addr(&u.ctrl_buf[0]),
    };
    n += 1;

    let mut remaining = len as usize;
    let mut off = 0usize;
    let mut toggle = 1u8;
    let pid = if out_data { TD_TOKEN_PID_OUT } else { TD_TOKEN_PID_IN };
    while remaining > 0 {
        let chunk = remaining.min(u.max_packet as usize).min(u.ctrl_buf.len().saturating_sub(8));
        if out_data {
            // caller should have filled ctrl_buf[8..]
        }
        u.tds[n] = Td {
            link: phys_addr(&u.tds[n + 1]),
            ctrl: TD_CTRL_ACTIVE | TD_CTRL_CERR | TD_CTRL_SPD | ls,
            token: td_token(pid, u.addr, 0, toggle, chunk),
            buffer: phys_addr(&u.ctrl_buf[8 + off]),
        };
        remaining -= chunk;
        off += chunk;
        toggle ^= 1;
        n += 1;
        if n >= u.tds.len() - 1 { break; }
    }

    // Status stage: opposite PID, toggle 1
    let status_pid = if out_data || len == 0 { TD_TOKEN_PID_IN } else { TD_TOKEN_PID_OUT };
    u.tds[n] = Td {
        link: TD_LINK_PTR_T,
        ctrl: TD_CTRL_ACTIVE | TD_CTRL_CERR | TD_CTRL_IOC | ls,
        token: td_token(status_pid, u.addr, 0, 1, 0),
        buffer: 0,
    };

    u.qh.head = QH_HEAD_T;
    u.qh.elem = phys_addr(&u.tds[0]);
    fence(Ordering::SeqCst);

    let ok = wait_td(&u.tds[n], 200);
    u.qh.elem = TD_LINK_PTR_T;
    ok
}

unsafe fn port_reset(u: &mut Uhci, port: u16) -> bool {
    let sc = inw(u.io + port);
    if sc & PORTSC_CCS == 0 { return false; }
    // reset
    outw(u.io + port, PORTSC_PR);
    delay_ms(50);
    outw(u.io + port, 0);
    delay_ms(10);
    let sc = inw(u.io + port);
    if sc & PORTSC_CCS == 0 { return false; }
    u.low_speed = sc & PORTSC_LSDA != 0;
    // enable
    outw(u.io + port, PORTSC_PED | PORTSC_PEDC | PORTSC_CSC);
    delay_ms(10);
    let sc = inw(u.io + port);
    (sc & PORTSC_PED) != 0
}

unsafe fn setup_device(u: &mut Uhci) -> bool {
    u.addr = 0;
    u.max_packet = 8;
    u.endpoint = 1;

    // GET_DESCRIPTOR device, 8 bytes first
    for b in u.ctrl_buf.iter_mut() { *b = 0; }
    if !control_transfer(u, 0x80, 0x06, 0x0100, 0, 8, false) { return false; }
    let mps = u.ctrl_buf[15];
    if mps >= 8 { u.max_packet = mps as u16; }

    // SET_ADDRESS = 1
    if !control_transfer(u, 0x00, 0x05, 1, 0, 0, false) { return false; }
    u.addr = 1;
    delay_ms(5);

    // GET_DESCRIPTOR config (9, then full)
    for b in u.ctrl_buf.iter_mut() { *b = 0; }
    if !control_transfer(u, 0x80, 0x06, 0x0200, 0, 9, false) { return false; }
    let total = (u.ctrl_buf[10] as u16 | ((u.ctrl_buf[11] as u16) << 8)).min(u.ctrl_buf.len() as u16 - 8);
    for b in u.ctrl_buf.iter_mut() { *b = 0; }
    if !control_transfer(u, 0x80, 0x06, 0x0200, 0, total, false) { return false; }

    // Parse config desc for HID interface + interrupt IN endpoint
    let mut off = 8usize; // ctrl_buf[8..] has data
    let end = 8 + total as usize;
    let mut found_hid = false;
    let mut ep = 1u8;
    let mut mps = 8u16;
    while off + 2 <= end && off < u.ctrl_buf.len() {
        let len = u.ctrl_buf[off] as usize;
        let dtype = u.ctrl_buf[off + 1];
        if len == 0 { break; }
        if dtype == 0x04 && len >= 9 { // interface
            let class = u.ctrl_buf[off + 5];
            let proto = u.ctrl_buf[off + 7];
            if class == 0x03 && (proto == 0x02 || proto == 0x00) { found_hid = true; }
        }
        if dtype == 0x05 && len >= 7 && found_hid { // endpoint
            let addr = u.ctrl_buf[off + 2];
            let attr = u.ctrl_buf[off + 3];
            let ep_mps = (u.ctrl_buf[off + 4] as u16) | ((u.ctrl_buf[off + 5] as u16) << 8);
            if (addr & 0x80) != 0 && (attr & 0x03) == 0x03 {
                ep = addr & 0x0F;
                mps = ep_mps.max(4).min(8);
                break;
            }
        }
        off += len;
    }

    // SET_CONFIGURATION 1
    if !control_transfer(u, 0x00, 0x09, 1, 0, 0, false) { return false; }
    delay_ms(5);
    // SET_PROTOCOL boot (0)
    let _ = control_transfer(u, 0x21, 0x0B, 0, 0, 0, false);
    // SET_IDLE 0
    let _ = control_transfer(u, 0x21, 0x0A, 0, 0, 0, false);

    u.endpoint = ep;
    u.max_packet = mps;
    true
}

unsafe fn arm_intr(u: &mut Uhci) {
    let ls = if u.low_speed { TD_CTRL_LS } else { 0 };
    u.intr_td = Td {
        link: TD_LINK_PTR_T,
        ctrl: TD_CTRL_ACTIVE | TD_CTRL_CERR | TD_CTRL_SPD | TD_CTRL_IOC | ls,
        token: td_token(TD_TOKEN_PID_IN, u.addr, u.endpoint, u.intr_toggle, u.max_packet as usize),
        buffer: phys_addr(&u.intr_buf[0]),
    };
    u.intr_toggle ^= 1;
    u.qh.head = QH_HEAD_T;
    u.qh.elem = phys_addr(&u.intr_td);
    fence(Ordering::SeqCst);
}

fn parse_hid_report(report: &[u8]) {
    if report.len() < 6 { return; }
    let buttons = report[0];
    let raw_x = (report[1] as u16) | ((report[2] as u16) << 8);
    let raw_y = (report[3] as u16) | ((report[4] as u16) << 8);

    let (sw, sh) = crate::mouse::screen();
    if sw <= 0 || sh <= 0 { return; }

    // QEMU usb-tablet absolute range is 0..32767
    let max = 32767i32;
    let mut mx = ((raw_x as i32 * sw) / max).max(0);
    let mut my = ((raw_y as i32 * sh) / max).max(0);
    if mx >= sw { mx = sw - 1; }
    if my >= sh { my = sh - 1; }

    crate::mouse::set_absolute(mx, my);
    crate::mouse::set_buttons(buttons & 1 != 0, buttons & 2 != 0, buttons & 4 != 0);
}

pub fn init() -> bool {
    let dev = match pci::find_by_class_prog(UHCI_CLASS, UHCI_SUBCLASS, UHCI_PROGIF) {
        Some(d) => d,
        None => return false,
    };
    unsafe {
        let cmd = dev.read_u32(0x04);
        dev.write_u32(0x04, cmd | 0x05); // IO + bus master
        let bar4 = dev.bar(4);
        if bar4 & 1 == 0 { return false; }
        let io = (bar4 & !0x1F) as u16;
        if io == 0 { return false; }

        let u = &mut *core::ptr::addr_of_mut!(UHCI);
        u.io = io;
        u.present = false;
        u.saw_event = false;
        for e in u.frame_list.iter_mut() { *e = TD_LINK_PTR_T; }

        // global reset
        outw(io + REG_USBCMD, USBCMD_GRESET);
        delay_ms(20);
        outw(io + REG_USBCMD, 0);
        delay_ms(10);

        // host controller reset
        outw(io + REG_USBCMD, USBCMD_HCRESET);
        let start = crate::pit::millis();
        while inw(io + REG_USBCMD) & USBCMD_HCRESET != 0 {
            if crate::pit::millis().wrapping_sub(start) > 100 { return false; }
        }

        outw(io + REG_USBINTR, 0);
        outw(io + REG_FRNUM, 0);
        outl(io + REG_FRBASEADD, phys_addr(&u.frame_list[0]));
        outw(io + REG_SOFMOD, 64);
        outw(io + REG_USBSTS, 0xFFFF);

        let qh_phys = phys_addr(&u.qh) | QH_HEAD_QH;
        for e in u.frame_list.iter_mut() { *e = qh_phys; }
        u.qh.head = QH_HEAD_T;
        u.qh.elem = TD_LINK_PTR_T;

        outw(io + REG_USBCMD, USBCMD_RS | USBCMD_CF | USBCMD_MAXP);
        delay_ms(50);

        let mut ok = false;
        for port in [REG_PORTSC1, REG_PORTSC2] {
            if port_reset(u, port) {
                if setup_device(u) { ok = true; break; }
            }
        }
        if !ok {
            // stop controller
            outw(io + REG_USBCMD, 0);
            return false;
        }

        u.present = true;
        arm_intr(u);
        crate::kprintln!("[usb] UHCI HID tablet ready io={:#x} addr={} ep={} mps={}", io, u.addr, u.endpoint, u.max_packet);
        true
    }
}

pub fn poll() {
    unsafe {
        let u = &mut *core::ptr::addr_of_mut!(UHCI);
        if !u.present { return; }

        // clear status
        let sts = inw(u.io + REG_USBSTS);
        if sts != 0 { outw(u.io + REG_USBSTS, sts); }

        let ctrl = core::ptr::read_volatile(&u.intr_td.ctrl);
        if ctrl & TD_CTRL_ACTIVE != 0 { return; }

        if (ctrl & 0x007F_0000) == 0 {
            let actlen = (ctrl & TD_CTRL_ACTLEN) + 1;
            if actlen >= 6 && actlen != 0x800 {
                let mut report = [0u8; 8];
                for i in 0..(actlen as usize).min(8) { report[i] = core::ptr::read_volatile(&u.intr_buf[i]); }
                parse_hid_report(&report);
                u.saw_event = true;
            }
        }
        arm_intr(u);
    }
}

pub fn is_present() -> bool { unsafe { UHCI.present } }
pub fn has_seen_event() -> bool { unsafe { UHCI.saw_event } }
