//! **Absolute pointer driver** — minimal `virtio-input` tablet over modern
//! virtio-PCI. Fixes QEMU/macOS cursor warp/jitter: the guest receives exact
//! host coordinates instead of relative PS/2 deltas. No interrupts, no alloc
//! per frame; one small virtqueue polled from the render loop.
//!
//! QEMU: `-device virtio-tablet-pci`. The host cursor is hidden with
//! `-display cocoa,show-cursor=off`; this driver feeds `mouse::set_absolute`.

#![allow(dead_code)]

use crate::pci;
use alloc::vec::Vec;
use core::sync::atomic::{fence, Ordering};

const VIRTIO_VENDOR: u16 = 0x1AF4;
const VIRTIO_INPUT_DEVICE: u16 = 0x1052; // virtio-input (tablet)

const PCI_CAP_ID_VNDR: u8 = 0x09;
const VIRTIO_PCI_CAP_COMMON_CFG: u8 = 1;
const VIRTIO_PCI_CAP_NOTIFY_CFG: u8 = 2;
const VIRTIO_PCI_CAP_DEVICE_CFG: u8 = 4;

// virtio common-config offsets (modern PCI)
const C_DEVICE_FEAT_SEL: u32 = 0x00;
const C_DEVICE_FEAT: u32 = 0x04;
const C_DRIVER_FEAT_SEL: u32 = 0x08;
const C_DRIVER_FEAT: u32 = 0x0C;
const C_DEVICE_STATUS: u32 = 0x14;
const C_QUEUE_SELECT: u32 = 0x16;
const C_QUEUE_SIZE: u32 = 0x18;
const C_QUEUE_ENABLE: u32 = 0x1C;
const C_QUEUE_NOTIFY_OFF: u32 = 0x1E;
const C_QUEUE_DESC: u32 = 0x20;
const C_QUEUE_DRIVER: u32 = 0x28;
const C_QUEUE_DEVICE: u32 = 0x30;

// device status bits
const STATUS_ACK: u8 = 1;
const STATUS_DRIVER: u8 = 2;
const STATUS_FEATURES_OK: u8 = 8;
const STATUS_DRIVER_OK: u8 = 4;

const DESC_F_WRITE: u16 = 2;

// Linux input-event codes used by virtio-tablet
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_TOUCH: u16 = 0x14A;
// QEMU virtio-tablet usually reports ABS range 0..32767; some builds use
// 0..16383. Read the real range from device config when available.
const ABS_MAX_DEFAULT: u32 = 0x7FFF;
// virtio-input may deliver several 8-byte events in one descriptor. Keep one
// buffer large enough for a batch; parsing loops over `len / 8`.
const BUF_SIZE: usize = 64;
const DEBUG: bool = false;

#[derive(Clone, Copy)]
struct Input {
    present: bool,
    common: u32,
    notify: u32,
    qnotify: u32,
    qlen: usize,
    desc: u32,
    avail: u32,
    used: u32,
    buffers: u32,
    avail_idx: u16,
    last_used: u16,
    raw_x: u32,
    raw_y: u32,
    abs_max_x: u32,
    abs_max_y: u32,
    buttons: u8, // bit0 left, bit1 right, bit2 middle
    dirty: bool, // an axis changed during this poll batch
    saw_event: bool,
}

static mut DEV: Input = Input {
    present: false, common: 0, notify: 0, qnotify: 0, qlen: 0,
    desc: 0, avail: 0, used: 0, buffers: 0,
    avail_idx: 0, last_used: 0, raw_x: 0, raw_y: 0,
    abs_max_x: ABS_MAX_DEFAULT, abs_max_y: ABS_MAX_DEFAULT,
    buttons: 0, dirty: false, saw_event: false,
};
/// Keeps the queue DMA memory alive for the lifetime of the kernel.
static mut QUEUE_MEM: Vec<u8> = Vec::new();

// ---- volatile MMIO helpers -------------------------------------------------

#[inline] unsafe fn rd8(a: u32) -> u8 { core::ptr::read_volatile(a as *const u8) }
#[inline] unsafe fn rd16(a: u32) -> u16 { core::ptr::read_volatile(a as *const u16) }
#[inline] unsafe fn rd32(a: u32) -> u32 { core::ptr::read_volatile(a as *const u32) }
#[inline] unsafe fn wr8(a: u32, v: u8) { core::ptr::write_volatile(a as *mut u8, v); }
#[inline] unsafe fn wr16(a: u32, v: u16) { core::ptr::write_volatile(a as *mut u16, v); }
#[inline] unsafe fn wr32(a: u32, v: u32) { core::ptr::write_volatile(a as *mut u32, v); }
#[inline] unsafe fn wr64(a: u32, v: u64) {
    core::ptr::write_volatile(a as *mut u32, v as u32);
    core::ptr::write_volatile((a + 4) as *mut u32, (v >> 32) as u32);
}

/// Find virtio config BARs from the PCI capability list.
fn find_caps(d: &pci::PciDevice) -> (u32, u32, u32, u32) {
    let (mut common, mut notify, mut multiplier, mut device_cfg) = (0u32, 0u32, 0u32, 0u32);
    let mut cap = d.read_u8(0x34) & 0xFC;
    let mut guard = 0u32;
    while cap != 0 && guard < 64 {
        if d.read_u8(cap) == PCI_CAP_ID_VNDR {
            let cfg_type = d.read_u8(cap + 3);
            let bar = d.read_u8(cap + 4);
            let offset = d.read_u32(cap + 8);
            let base = d.bar_mem_base(bar);
            if base != 0 {
                match cfg_type {
                    VIRTIO_PCI_CAP_COMMON_CFG => common = base.wrapping_add(offset),
                    VIRTIO_PCI_CAP_NOTIFY_CFG => {
                        notify = base.wrapping_add(offset);
                        multiplier = d.read_u32(cap + 16);
                    }
                    VIRTIO_PCI_CAP_DEVICE_CFG => device_cfg = base.wrapping_add(offset),
                    _ => {}
                }
            }
        }
        cap = d.read_u8(cap + 1) & 0xFC;
        guard += 1;
    }
    (common, notify, multiplier, device_cfg)
}

fn read_abs_max(device_cfg: u32, axis: u16) -> Option<u32> {
    if device_cfg == 0 { return None; }
    unsafe {
        // virtio_input_config: select(u8), subsel(u8), size(u8), reserved[5], u[128]
        wr8(device_cfg, EV_ABS as u8);
        wr8(device_cfg + 1, axis as u8);
        fence(Ordering::SeqCst);
        let size = rd8(device_cfg + 2);
        if size < 20 { return None; } // abs info: min,max,fuzz,flat,res (5*u32)
        let max = rd32(device_cfg + 8 + 4); // u.abs.max
        if max == 0 { None } else { Some(max) }
    }
}

/// Probe and initialise the virtio-input tablet. Returns true when ready.
pub fn init() -> bool {
    let d = match pci::find_by_id(VIRTIO_VENDOR, VIRTIO_INPUT_DEVICE) {
        Some(d) => d,
        None => return false,
    };
    unsafe {
        let cmd = d.read_u32(0x04);
        d.write_u32(0x04, cmd | 0x01 | 0x02 | 0x04); // IO + MEM + bus master

        let (common, notify, multiplier, device_cfg) = find_caps(&d);
        if common == 0 || notify == 0 { return false; }

        // Virtio status sequence: reset -> ACK -> DRIVER -> FEATURES_OK -> DRIVER_OK
        wr8(common + C_DEVICE_STATUS, 0);
        for _ in 0..100000 { core::hint::spin_loop(); }
        wr8(common + C_DEVICE_STATUS, STATUS_ACK);
        wr8(common + C_DEVICE_STATUS, STATUS_ACK | STATUS_DRIVER);

        // Accept VERSION_1 if offered (required by modern virtio-pci).
        wr32(common + C_DEVICE_FEAT_SEL, 1);
        let dev_feat_hi = rd32(common + C_DEVICE_FEAT);
        wr32(common + C_DRIVER_FEAT_SEL, 1);
        wr32(common + C_DRIVER_FEAT, dev_feat_hi & 1); // VIRTIO_F_VERSION_1
        wr32(common + C_DEVICE_FEAT_SEL, 0);
        let _dev_feat_lo = rd32(common + C_DEVICE_FEAT);
        wr32(common + C_DRIVER_FEAT_SEL, 0);
        wr32(common + C_DRIVER_FEAT, 0); // no other features needed (eventq only)

        wr8(common + C_DEVICE_STATUS, STATUS_ACK | STATUS_DRIVER | STATUS_FEATURES_OK);
        fence(Ordering::SeqCst);
        if rd8(common + C_DEVICE_STATUS) & STATUS_FEATURES_OK == 0 { return false; }

        let abs_max_x = read_abs_max(device_cfg, ABS_X).unwrap_or(ABS_MAX_DEFAULT);
        let abs_max_y = read_abs_max(device_cfg, ABS_Y).unwrap_or(ABS_MAX_DEFAULT);

        // Queue 0 = event queue; fill it with writable 8-byte event buffers.
        wr16(common + C_QUEUE_SELECT, 0);
        let size = rd16(common + C_QUEUE_SIZE) as usize;
        if size == 0 { return false; }
        let qlen = size.min(8);

        let desc_sz = 16 * qlen;
        let avail_sz = 4 + 2 * qlen + 2;
        let used_sz = 4 + 8 * qlen + 2;
        let bufs_sz = BUF_SIZE * qlen;
        let total = 16 + desc_sz + avail_sz + 16 + used_sz + 16 + bufs_sz + 64;

        let qmem = &mut *core::ptr::addr_of_mut!(QUEUE_MEM);
        qmem.clear();
        qmem.resize(total, 0);
        let ptr = qmem.as_ptr() as u32;
        let base = (ptr + 15) & !15;
        let desc = base;
        let avail = desc + desc_sz as u32;
        let used = (avail + avail_sz as u32 + 15) & !15;
        let buffers = (used + used_sz as u32 + (BUF_SIZE as u32 - 1)) & !(BUF_SIZE as u32 - 1);

        // Descriptors: one writable 8-byte buffer each.
        for i in 0..qlen {
            let dsc = desc + (i * 16) as u32;
            wr64(dsc, (buffers + (i * BUF_SIZE) as u32) as u64);
            wr32(dsc + 8, BUF_SIZE as u32);
            wr16(dsc + 12, DESC_F_WRITE);
            wr16(dsc + 14, 0);
        }

        // Available ring: offer every descriptor once.
        for i in 0..qlen { wr16(avail + 4 + (2 * i) as u32, i as u16); }
        fence(Ordering::SeqCst);
        wr16(avail + 2, qlen as u16);

        // Program queue addresses in common config and enable it.
        wr64(common + C_QUEUE_DESC, desc as u64);
        wr64(common + C_QUEUE_DRIVER, avail as u64);
        wr64(common + C_QUEUE_DEVICE, used as u64);
        let qno = rd16(common + C_QUEUE_NOTIFY_OFF) as u32;
        wr16(common + C_QUEUE_ENABLE, 1);
        fence(Ordering::SeqCst);
        wr8(common + C_DEVICE_STATUS, STATUS_ACK | STATUS_DRIVER | STATUS_FEATURES_OK | STATUS_DRIVER_OK);

        let qnotify = notify.wrapping_add(qno.wrapping_mul(if multiplier == 0 { 1 } else { multiplier }));
        DEV = Input {
            present: true, common, notify, qnotify, qlen, desc, avail, used, buffers,
            avail_idx: qlen as u16, last_used: 0,
            raw_x: abs_max_x / 2, raw_y: abs_max_y / 2,
            abs_max_x, abs_max_y,
            buttons: 0, dirty: false, saw_event: false,
        };
        wr16(qnotify, 0); // kick the device
        let dev_snapshot = DEV;
        publish(&dev_snapshot); // put cursor at center immediately
        crate::kprintln!("[input] virtio-tablet abs x=0..{} y=0..{}", abs_max_x, abs_max_y);
        true
    }
}

#[inline] unsafe fn wr8_status_ok(common: u32) -> bool {
    rd8(common + C_DEVICE_STATUS) & STATUS_FEATURES_OK != 0
}

/// Process one `virtio_input_event` (type, code, value).
fn event(dev: &mut Input, typ: u16, code: u16, value: i32) {
    if DEBUG {
        static mut DBG: u32 = 0;
        unsafe {
            let n = &mut *core::ptr::addr_of_mut!(DBG);
            if *n < 12 { *n += 1; crate::kprintln!("[input-debug] type={} code={:#x} value={}", typ, code, value); }
        }
    }
    match (typ, code) {
        // QEMU emits ABS_X and ABS_Y as two separate events. Publishing after
        // each one exposes an intermediate (new-x, stale-y) position, which
        // shows up as a random jump toward a corner. Publish once per batch.
        (EV_ABS, ABS_X) => { dev.raw_x = if value < 0 { 0 } else { value as u32 }; dev.dirty = true; }
        (EV_ABS, ABS_Y) => { dev.raw_y = if value < 0 { 0 } else { value as u32 }; dev.dirty = true; }
        (EV_KEY, BTN_LEFT) | (EV_KEY, BTN_TOUCH) => set_button(dev, 0, value != 0),
        (EV_KEY, BTN_RIGHT) => set_button(dev, 1, value != 0),
        (EV_KEY, BTN_MIDDLE) => set_button(dev, 2, value != 0),
        _ => {}
    }
}

#[inline] fn set_button(dev: &mut Input, bit: u8, down: bool) {
    let mask = 1u8 << bit;
    if down { dev.buttons |= mask; } else { dev.buttons &= !mask; }
    crate::mouse::set_buttons(
        dev.buttons & 1 != 0,
        dev.buttons & 2 != 0,
        dev.buttons & 4 != 0,
    );
}

#[inline] fn publish(dev: &Input) {
    let (sw, sh) = crate::mouse::screen();
    if sw <= 0 || sh <= 0 { return; }
    let max_x = dev.abs_max_x.max(1);
    let max_y = dev.abs_max_y.max(1);
    let rx = dev.raw_x.min(max_x);
    let ry = dev.raw_y.min(max_y);
    let x = ((rx as u64 * sw as u64) / (max_x as u64 + 1)).min((sw - 1) as u64) as i32;
    let y = ((ry as u64 * sh as u64) / (max_y as u64 + 1)).min((sh - 1) as u64) as i32;
    crate::mouse::set_absolute(x, y);
}

/// Poll the event queue. Called once per render frame; cheap when idle.
pub fn poll() {
    let present = unsafe { DEV.present };
    if !present { return; }
    unsafe {
        let dev = &mut *core::ptr::addr_of_mut!(DEV);
        let used_idx = rd16(dev.used + 2);
        fence(Ordering::Acquire);
        while dev.last_used != used_idx {
            let slot = (dev.last_used % dev.qlen as u16) as u32;
            let id = rd32(dev.used + 4 + 8 * slot) as usize;
            let len = rd32(dev.used + 8 + 8 * slot);
            if id < dev.qlen && len >= 8 {
                let buf = dev.buffers + (id * BUF_SIZE) as u32;
                let count = (len as usize / 8).min(BUF_SIZE / 8);
                for n in 0..count {
                    let off = buf + (n * 8) as u32;
                    let typ = rd16(off);
                    let code = rd16(off + 2);
                    let value = rd32(off + 4) as i32;
                    event(dev, typ, code, value);
                    dev.saw_event = true;
                }
            }
            // Re-offer the same descriptor/buffer.
            let a = (dev.avail_idx % dev.qlen as u16) as u32;
            wr16(dev.avail + 4 + 2 * a, id as u16);
            dev.avail_idx = dev.avail_idx.wrapping_add(1);
            fence(Ordering::SeqCst);
            wr16(dev.avail + 2, dev.avail_idx);
            wr16(dev.qnotify, 0);
            dev.last_used = dev.last_used.wrapping_add(1);
        }
        if dev.dirty {
            dev.dirty = false;
            publish(dev);
        }
    }
}

pub fn is_present() -> bool { unsafe { DEV.present } }
pub fn has_seen_event() -> bool { unsafe { DEV.saw_event } }
pub fn describe() -> &'static str {
    if is_present() { "virtio-tablet (absolute pointer)" } else { "PS/2 mouse (no virtio-tablet)" }
}
