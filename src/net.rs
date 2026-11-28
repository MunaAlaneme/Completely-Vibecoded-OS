//! Minimal wired networking: Intel e1000 (82540EM) driver + Ethernet + ARP.
//! QEMU `-device e1000 -netdev user`. Used to prove a NIC works on 100 MB RAM.
//! Wi-Fi scaffolding lives in `wifi.rs`.

#![allow(dead_code)]

use crate::pci;

pub const E1000_VENDOR: u16 = 0x8086;
pub const E1000_82540EM: u16 = 0x100E; // QEMU e1000

// registers
const CTRL: u32 = 0x0000;
const STATUS: u32 = 0x0008;
const IMS: u32 = 0x00D0;
const IMC: u32 = 0x00D8;
const RCTL: u32 = 0x0100;
const TCTL: u32 = 0x0400;
const TIPG: u32 = 0x0410;
const RDBAL: u32 = 0x2800;
const RDBAH: u32 = 0x2804;
const RDLEN: u32 = 0x2808;
const RDH: u32 = 0x2810;
const RDT: u32 = 0x2818;
const TDBAL: u32 = 0x3800;
const TDBAH: u32 = 0x3804;
const TDLEN: u32 = 0x3808;
const TDH: u32 = 0x3810;
const TDT: u32 = 0x3818;
const RAL0: u32 = 0x5400;
const RAH0: u32 = 0x5404;

const CTRL_RST: u32 = 1 << 30;
const RCTL_EN: u32 = 1 << 1;
const RCTL_BAM: u32 = 1 << 15;
const RCTL_UPE: u32 = 1 << 3;
const RCTL_MPE: u32 = 1 << 4;
const RCTL_SBP: u32 = 1 << 2;
const RCTL_SECRC: u32 = 1 << 26;
const TCTL_EN: u32 = 1 << 1;
const TCTL_PSP: u32 = 1 << 3;

pub const ETHERTYPE_IPV4: u16 = 0x0800;
pub const ETHERTYPE_ARP: u16 = 0x0806;

const RX_DESCS: usize = 16;
const TX_DESCS: usize = 16;
const BUF_SIZE: usize = 2048;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct RxDesc {
    addr: u64,
    len: u16,
    csum: u16,
    status: u8,
    err: u8,
    special: u16,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct TxDesc {
    addr: u64,
    len: u16,
    cso: u8,
    cmd: u8,
    status: u8,
    css: u8,
    special: u16,
}

#[repr(C, align(4096))] struct RxRing([RxDesc; RX_DESCS]);
#[repr(C, align(4096))] struct TxRing([TxDesc; TX_DESCS]);
#[repr(C, align(16))] struct RxBufs([[u8; BUF_SIZE]; RX_DESCS]);
#[repr(C, align(16))] struct TxBuf([u8; BUF_SIZE]);

static mut RX_RING: RxRing = RxRing([RxDesc { addr: 0, len: 0, csum: 0, status: 0, err: 0, special: 0 }; RX_DESCS]);
static mut TX_RING: TxRing = TxRing([TxDesc { addr: 0, len: 0, cso: 0, cmd: 0, status: 0, css: 0, special: 0 }; TX_DESCS]);
static mut RX_BUFS: RxBufs = RxBufs([[0; BUF_SIZE]; RX_DESCS]);
static mut TX_BUF: TxBuf = TxBuf([0; BUF_SIZE]);

#[inline(always)]
unsafe fn reg_read(mmio: usize, off: u32) -> u32 { core::ptr::read_volatile((mmio + off as usize) as *const u32) }
#[inline(always)]
unsafe fn reg_write(mmio: usize, off: u32, val: u32) { core::ptr::write_volatile((mmio + off as usize) as *mut u32, val); }

pub struct E1000 {
    pub mmio: usize,
    pub mac: [u8; 6],
    rx_index: usize,
    tx_index: usize,
}

pub fn find() -> Option<E1000> {
    let dev = pci::find_by_id(E1000_VENDOR, E1000_82540EM)
        .or_else(|| pci::find_by_class(0x02, 0x00))?; // any ethernet controller
    let cmd = dev.read_u32(0x04);
    dev.write_u32(0x04, cmd | 0x01 | 0x04 | 0x02); // io + mem + bus master
    let mmio = dev.bar_mem_base(0) as usize;
    unsafe { E1000::init(mmio) }
}

impl E1000 {
    unsafe fn init(mmio: usize) -> Option<E1000> {
        // Reset.
        let mut c = reg_read(mmio, CTRL);
        reg_write(mmio, CTRL, c | CTRL_RST);
        for _ in 0..1_000_000 { core::hint::spin_loop(); }
        c = reg_read(mmio, CTRL);
        reg_write(mmio, CTRL, (c & !CTRL_RST) | (1 << 6)); // CTRL_SLU set link up
        // Mask all interrupts; we poll.
        reg_write(mmio, IMC, 0xFFFF_FFFF);
        reg_write(mmio, IMS, 0);

        // Read MAC from RAL0/RAH0.
        let ral = reg_read(mmio, RAL0);
        let rah = reg_read(mmio, RAH0);
        let mac = [
            (ral & 0xFF) as u8, ((ral >> 8) & 0xFF) as u8, ((ral >> 16) & 0xFF) as u8, ((ral >> 24) & 0xFF) as u8,
            (rah & 0xFF) as u8, ((rah >> 8) & 0xFF) as u8,
        ];

        // RX ring.
        let rx_ring = core::ptr::addr_of_mut!(RX_RING);
        let rx_bufs = core::ptr::addr_of_mut!(RX_BUFS);
        for i in 0..RX_DESCS {
            let buf = core::ptr::addr_of!((*rx_bufs).0[i]) as usize as u64;
            let d = &mut (*rx_ring).0[i];
            d.addr = buf; d.len = 0; d.csum = 0; d.status = 0; d.err = 0; d.special = 0;
        }
        let rx_phys = rx_ring as u32;
        reg_write(mmio, RDBAL, rx_phys);
        reg_write(mmio, RDBAH, 0);
        reg_write(mmio, RDLEN, (RX_DESCS * 16) as u32);
        reg_write(mmio, RDH, 0);
        reg_write(mmio, RDT, (RX_DESCS - 1) as u32);
        reg_write(mmio, RCTL, RCTL_EN | RCTL_BAM | RCTL_SECRC | RCTL_UPE | RCTL_MPE | RCTL_SBP);
        crate::kprintln!("[e1000] RDBAL={:#x} RDLEN={} RCTL={:#x} RX0addr={:#x}", reg_read(mmio,RDBAL), reg_read(mmio,RDLEN), reg_read(mmio,RCTL), (*rx_ring).0[0].addr as u32);

        // TX ring.
        let tx_ring = core::ptr::addr_of_mut!(TX_RING);
        for i in 0..TX_DESCS {
            let d = &mut (*tx_ring).0[i];
            d.addr = 0; d.len = 0; d.cso = 0; d.cmd = 0; d.status = 1; d.css = 0; d.special = 0;
        }
        let tx_phys = tx_ring as u32;
        reg_write(mmio, TDBAL, tx_phys);
        reg_write(mmio, TDBAH, 0);
        reg_write(mmio, TDLEN, (TX_DESCS * 16) as u32);
        reg_write(mmio, TDH, 0);
        reg_write(mmio, TDT, 0);
        reg_write(mmio, TCTL, TCTL_EN | TCTL_PSP | (0x0F << 4) | (0x40 << 12));
        reg_write(mmio, TIPG, 10 | (8 << 10) | (6 << 20));

        Some(E1000 { mmio, mac, rx_index: 0, tx_index: 0 })
    }

    pub fn link_up(&self) -> bool { unsafe { reg_read(self.mmio, STATUS) & 0x02 != 0 } }

    /// Send a raw Ethernet frame. `frame` must be <= 2048 bytes.
    pub fn send(&mut self, frame: &[u8]) {
        if frame.len() > BUF_SIZE { return; }
        unsafe {
            let tx_buf = core::ptr::addr_of_mut!(TX_BUF);
            let dst = core::ptr::addr_of_mut!((*tx_buf).0) as *mut u8;
            core::ptr::copy_nonoverlapping(frame.as_ptr(), dst, frame.len());
            let buf_phys = dst as usize as u64;

            let tx_ring = core::ptr::addr_of_mut!(TX_RING);
            let i = self.tx_index;
            let d = &mut (*tx_ring).0[i];
            d.addr = buf_phys;
            d.len = frame.len() as u16;
            d.cso = 0;
            d.cmd = 1 | 2 | 4; // EOP | IFCS | RS
            d.status = 0;
            d.css = 0; d.special = 0;
            self.tx_index = (i + 1) % TX_DESCS;
            reg_write(self.mmio, TDT, self.tx_index as u32);
            // Wait for descriptor done.
            let mut spin = 0u32;
            while (*tx_ring).0[i].status & 1 == 0 && spin < 1_000_000 { core::hint::spin_loop(); spin += 1; }
            let txdone = (*tx_ring).0[i].status;
            let _ = txdone;
        }
    }

    pub fn dump_rx0(&self) {
        unsafe {
            let r = core::ptr::addr_of!(RX_RING);
            let base = core::ptr::addr_of!(*r) as *const u8;
            let mut bytes = [0u8; 16];
            core::ptr::copy_nonoverlapping(base, bytes.as_mut_ptr(), 16);
            crate::kprintln!("[e1000] RX0 raw={:02x?}", &bytes[..]);
            let buf = (*r).0[0].addr as *const u8;
            let mut b2 = [0u8; 16];
            core::ptr::copy_nonoverlapping(buf, b2.as_mut_ptr(), 16);
            crate::kprintln!("[e1000] RX0 buf={:02x?}", &b2[..]);
        }
    }
    pub fn rx0_status(&self) -> u8 { unsafe { let r = core::ptr::addr_of!(RX_RING); (*r).0[0].status } }
    pub fn rx0_len(&self) -> u16 { unsafe { let r = core::ptr::addr_of!(RX_RING); (*r).0[0].len } }

    /// Poll for a received frame; copies into `out`, returns length.
    pub fn poll_recv(&mut self, out: &mut [u8]) -> Option<usize> {
        unsafe {
            let rx_ring = core::ptr::addr_of_mut!(RX_RING);
            let i = self.rx_index;
            let status = (*rx_ring).0[i].status;
            if status & 1 == 0 { return None; }
            let len = (*rx_ring).0[i].len as usize;
            let copy = len.min(out.len());
            let rx_bufs = core::ptr::addr_of!(RX_BUFS);
            let src = core::ptr::addr_of!((*rx_bufs).0[i]) as *const u8;
            core::ptr::copy_nonoverlapping(src, out.as_mut_ptr(), copy);
            // recycle
            (*rx_ring).0[i].status = 0;
            self.rx_index = (i + 1) % RX_DESCS;
            reg_write(self.mmio, RDT, ((i + RX_DESCS - 1) % RX_DESCS) as u32);
            Some(copy)
        }
    }
}

// ------------------------- Ethernet + ARP ----------------------------------

pub fn build_arp_request(out: &mut [u8; 60], src_mac: &[u8; 6], src_ip: [u8; 4], target_ip: [u8; 4]) -> usize {
    // Ethernet header
    for i in 0..6 { out[i] = 0xFF; } // broadcast dst
    out[6..12].copy_from_slice(src_mac);
    out[12] = (ETHERTYPE_ARP >> 8) as u8; out[13] = ETHERTYPE_ARP as u8;
    // ARP
    let a = &mut out[14..];
    a[0] = 0; a[1] = 1; // htype ethernet
    a[2] = (ETHERTYPE_IPV4 >> 8) as u8; a[3] = ETHERTYPE_IPV4 as u8; // ptype IPv4
    a[4] = 6; a[5] = 4; // hlen, plen
    a[6] = 0; a[7] = 1; // oper = request
    a[8..14].copy_from_slice(src_mac); // sha
    a[14..18].copy_from_slice(&src_ip); // spa
    for i in 18..24 { a[i] = 0; } // tha
    a[24..28].copy_from_slice(&target_ip); // tpa
    60
}

/// Returns true if `frame` is an ARP reply addressed to `our_ip`.
pub fn is_arp_reply(frame: &[u8], our_ip: [u8; 4]) -> bool {
    if frame.len() < 42 { return false; }
    let ethertype = ((frame[12] as u16) << 8) | frame[13] as u16;
    if ethertype != ETHERTYPE_ARP { return false; }
    let a = &frame[14..];
    let oper = ((a[6] as u16) << 8) | a[7] as u16;
    if oper != 2 { return false; }
    a[24..28] == our_ip[..]
}
