//! **GPU driver** — **virtio-gpu** (QEMU `-device virtio-vga` / `-vga virtio`,
//! vendor `0x1AF4`, device `0x1050`), virtio-PCI modern, **2D scanout**.
//! Fallback to `-vga std` linear framebuffer (still VGA GPU emulation).
//! Honest scope: 2D `RESOURCE_CREATE_2D` + `TRANSFER_TO_HOST_2D` + `FLUSH` +
//! `SET_SCANOUT`; no 3D/Virgl, no fences interrupts (poll).

#![allow(dead_code)]

use crate::pci;

pub const VIRTIO_VENDOR: u16 = 0x1AF4;
pub const VIRTIO_GPU_DEVICE: u16 = 0x1050; // virtio-gpu
pub const VIRTIO_GPU_DEVICE_ALT: u16 = 0x1010;

// virtio PCI capability
const VIRTIO_PCI_CAP_COMMON_CFG: u8 = 1;
const VIRTIO_PCI_CAP_NOTIFY_CFG: u8 = 2;
const VIRTIO_PCI_CAP_ISR_CFG: u8 = 3;
const VIRTIO_PCI_CAP_DEVICE_CFG: u8 = 4;
const PCI_CAP_ID_VNDR: u8 = 0x09;

// virtio-gpu formats
pub const VIRTIO_GPU_FORMAT_B8G8R8A8_UNORM: u32 = 1;
pub const VIRTIO_GPU_FORMAT_B8G8R8X8_UNORM: u32 = 2;

// virtio-gpu commands
pub const VIRTIO_GPU_CMD_RESOURCE_CREATE_2D: u32 = 0x101;
pub const VIRTIO_GPU_CMD_RESOURCE_UNREF: u32 = 0x102;
pub const VIRTIO_GPU_CMD_SET_SCANOUT: u32 = 0x103;
pub const VIRTIO_GPU_CMD_RESOURCE_FLUSH: u32 = 0x104;
pub const VIRTIO_GPU_CMD_TRANSFER_TO_HOST_2D: u32 = 0x105;
pub const VIRTIO_GPU_CMD_RESOURCE_ATTACH_BACKING: u32 = 0x106;
pub const VIRTIO_GPU_CMD_RESOURCE_DETACH_BACKING: u32 = 0x107;
pub const VIRTIO_GPU_CMD_GET_DISPLAY_INFO: u32 = 0x100;

#[derive(Clone, Copy, Default)]
pub struct GpuInfo {
    pub present: bool,
    pub virtio: bool,
    pub vendor_id: u16,
    pub device_id: u16,
    pub pmio_base: u32,
    pub mmio_base: u32,
    pub common_cfg: u32,   // virtio common-config MMIO/IO addr
    pub notify_cfg: u32,
    pub isr_cfg: u32,
    pub device_cfg: u32,
    pub num_scanouts: u32,
    pub width: u32,
    pub height: u32,
}

/// Detect a GPU on PCI: virtio-gpu first, else any VGA (class 0x03).
pub fn probe() -> GpuInfo {
    let mut g = GpuInfo::default();
    // virtio-gpu
    if let Some(d) = pci::find_by_id(VIRTIO_VENDOR, VIRTIO_GPU_DEVICE).or_else(|| pci::find_by_id(VIRTIO_VENDOR, VIRTIO_GPU_DEVICE_ALT)) {
        g.present = true; g.virtio = true; g.vendor_id = d.vendor_id; g.device_id = d.device_id;
        let cmd = d.read_u32(0x04); d.write_u32(0x04, cmd | 0x01 | 0x02 | 0x04); // io+mem+bus master
        g.mmio_base = d.bar_mem_base(0);
        g.pmio_base = d.bar_io_base(0) as u32;
        parse_virtio_caps(&d, &mut g);
        return g;
    }
    // any VGA controller (class 0x03) — QEMU `-vga std`/`qxl`/`virtio`
    if let Some(d) = pci::find_by_class(0x03, 0x00) {
        g.present = true; g.virtio = false; g.vendor_id = d.vendor_id; g.device_id = d.device_id;
        g.mmio_base = d.bar_mem_base(0);
        return g;
    }
    g
}

fn parse_virtio_caps(d: &pci::PciDevice, g: &mut GpuInfo) {
    // walk PCI capability list
    let mut cap = d.read_u8(0x34) & 0xFC; // cap ptr
    let mut guard = 0u32;
    while cap != 0 && guard < 64 {
        let id = d.read_u8(cap);
        let next = d.read_u8(cap + 1);
        if id == PCI_CAP_ID_VNDR {
            let cfg_type = d.read_u8(cap + 3);
            let bar = d.read_u8(cap + 4);
            let offset = d.read_u32(cap + 8);
            let bar_base = d.bar_mem_base(bar);
            let addr = bar_base.wrapping_add(offset);
            match cfg_type {
                VIRTIO_PCI_CAP_COMMON_CFG => g.common_cfg = addr,
                VIRTIO_PCI_CAP_NOTIFY_CFG => g.notify_cfg = addr,
                VIRTIO_PCI_CAP_ISR_CFG => g.isr_cfg = addr,
                VIRTIO_PCI_CAP_DEVICE_CFG => g.device_cfg = addr,
                _ => {}
            }
        }
        cap = next & 0xFC; guard += 1;
    }
}

/// Human-readable GPU summary.
pub fn describe(g: &GpuInfo) -> alloc::string::String {
    extern crate alloc;
    if !g.present { return alloc::string::String::from("no GPU"); }
    alloc::format!("GPU vendor={:04x} device={:04x} virtio={} mmio={:#x} common={:#x} scanouts={} {}x{}",
        g.vendor_id, g.device_id, g.virtio as u8, g.mmio_base, g.common_cfg, g.num_scanouts, g.width, g.height)
}

// ---- virtio-gpu 2D (minimal; polling) -------------------------------------

#[repr(C, packed)] struct VirtioGpuCtrlHdr { cmd_type: u32, flags: u32, fence_id: u64, ctx_id: u32, _pad: u32 }
#[repr(C, packed)] struct Rect { x: u32, y: u32, width: u32, height: u32 }

// NOTE: full virtqueue transport is provided by `virtio::Queue` in production;
// here we expose command builders + a `Gpu` handle for the software renderer to
// flush to a virtio-gpu scanout when `g.virtio && g.common_cfg != 0`.

pub struct Gpu { pub info: GpuInfo }

impl Gpu {
    pub fn init() -> Gpu { Gpu { info: probe() } }
    pub fn is_virtio(&self) -> bool { self.info.virtio }
    pub fn name(&self) -> &'static str { if self.info.virtio { "virtio-gpu" } else if self.info.present { "VGA" } else { "none" } }

    /// Build a `RESOURCE_CREATE_2D` command (caller submits on the control queue).
    pub fn cmd_resource_create_2d(resource_id: u32, format: u32, width: u32, height: u32, out: &mut [u8]) -> usize {
        let hdr = VirtioGpuCtrlHdr { cmd_type: VIRTIO_GPU_CMD_RESOURCE_CREATE_2D, flags: 0, fence_id: 0, ctx_id: 0, _pad: 0 };
        let n = core::mem::size_of::<VirtioGpuCtrlHdr>();
        unsafe { core::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, out.as_mut_ptr(), n); }
        // resource_id, format, width, height
        write_u32(out, n, resource_id); write_u32(out, n + 4, format); write_u32(out, n + 8, width); write_u32(out, n + 12, height);
        n + 16
    }
    pub fn cmd_transfer_to_host_2d(resource_id: u32, x: u32, y: u32, w: u32, h: u32, offset: u64, out: &mut [u8]) -> usize {
        let hdr = VirtioGpuCtrlHdr { cmd_type: VIRTIO_GPU_CMD_TRANSFER_TO_HOST_2D, flags: 0, fence_id: 0, ctx_id: 0, _pad: 0 };
        let n = core::mem::size_of::<VirtioGpuCtrlHdr>();
        unsafe { core::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, out.as_mut_ptr(), n); }
        write_rect(out, n, x, y, w, h); write_u64(out, n + 16, offset); write_u32(out, n + 24, resource_id); write_u32(out, n + 28, 0);
        n + 32
    }
    pub fn cmd_resource_flush(resource_id: u32, x: u32, y: u32, w: u32, h: u32, out: &mut [u8]) -> usize {
        let hdr = VirtioGpuCtrlHdr { cmd_type: VIRTIO_GPU_CMD_RESOURCE_FLUSH, flags: 0, fence_id: 0, ctx_id: 0, _pad: 0 };
        let n = core::mem::size_of::<VirtioGpuCtrlHdr>();
        unsafe { core::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, out.as_mut_ptr(), n); }
        write_rect(out, n, x, y, w, h); write_u32(out, n + 16, resource_id); write_u32(out, n + 20, 0);
        n + 24
    }
    pub fn cmd_set_scanout(scanout_id: u32, resource_id: u32, x: u32, y: u32, w: u32, h: u32, out: &mut [u8]) -> usize {
        let hdr = VirtioGpuCtrlHdr { cmd_type: VIRTIO_GPU_CMD_SET_SCANOUT, flags: 0, fence_id: 0, ctx_id: 0, _pad: 0 };
        let n = core::mem::size_of::<VirtioGpuCtrlHdr>();
        unsafe { core::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, out.as_mut_ptr(), n); }
        write_rect(out, n, x, y, w, h); write_u32(out, n + 16, scanout_id); write_u32(out, n + 20, resource_id);
        n + 24
    }
}

fn write_u32(out: &mut [u8], off: usize, v: u32) { out[off..off+4].copy_from_slice(&v.to_le_bytes()); }
fn write_u64(out: &mut [u8], off: usize, v: u64) { out[off..off+8].copy_from_slice(&v.to_le_bytes()); }
fn write_rect(out: &mut [u8], off: usize, x: u32, y: u32, w: u32, h: u32) { write_u32(out,off,x); write_u32(out,off+4,y); write_u32(out,off+8,w); write_u32(out,off+12,h); }
