//! Multiboot 1 information structure (subset) + memory-map parsing.

#![allow(dead_code)]

pub const MULTIBOOT_MAGIC: u32 = 0x1BADB002;

// Flag bits in MultibootInfo.flags
pub const FLAG_MEM: u32 = 1 << 0; // mem_lower/mem_upper valid
pub const FLAG_MMAP: u32 = 1 << 6; // mmap_* valid
pub const FLAG_FB: u32 = 1 << 12; // framebuffer_* valid

#[repr(C)]
pub struct MultibootInfo {
    pub flags: u32,
    pub mem_lower: u32, // KB of lower memory (<1MB)
    pub mem_upper: u32, // KB of upper memory (above 1MB)
    pub boot_device: u32,
    pub cmdline: u32,
    pub mods_count: u32,
    pub mods_addr: u32,
    pub syms: [u32; 4],
    pub mmap_length: u32,
    pub mmap_addr: u32,
    pub drives_length: u32,
    pub drives_addr: u32,
    pub config_table: u32,
    pub boot_loader_name: u32,
    pub apm_table: u32,
    pub vbe_control_info: u32,
    pub vbe_mode_info: u32,
    pub vbe_mode: u16,
    pub vbe_interface_seg: u16,
    pub vbe_interface_off: u16,
    pub vbe_interface_len: u16,
    pub framebuffer_addr: u64,
    pub framebuffer_pitch: u32,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer_bpp: u8,
    pub framebuffer_type: u8,
}

// Memory-map entry type values
pub const MMAP_AVAILABLE: u32 = 1;
pub const MMAP_RESERVED: u32 = 2;
pub const MMAP_ACPI_RECLAIM: u32 = 3;
pub const MMAP_ACPI_NVS: u32 = 4;
pub const MMAP_BAD: u32 = 5;

#[repr(C, packed)]
pub struct MmapEntry {
    pub size: u32, // size of this entry excluding `size` field itself
    pub base_addr: u64,
    pub length: u64,
    pub entry_type: u32,
}

pub struct MemoryRegion {
    pub base: u64,
    pub length: u64,
    pub kind: u32,
}

/// Iterate Multiboot memory-map entries and call `f` for each.
pub unsafe fn for_each_region(mbi: *const MultibootInfo, mut f: impl FnMut(MemoryRegion)) {
    if mbi.is_null() {
        return;
    }
    let info = &*mbi;
    if info.flags & FLAG_MMAP != 0 && info.mmap_length >= 16 {
        let mut ptr = info.mmap_addr as usize;
        let end = ptr + info.mmap_length as usize;
        while ptr + 4 < end {
            let e = &*(ptr as *const MmapEntry);
            let size = core::ptr::read_unaligned(core::ptr::addr_of!(e.size));
            let base = core::ptr::read_unaligned(core::ptr::addr_of!(e.base_addr));
            let length = core::ptr::read_unaligned(core::ptr::addr_of!(e.length));
            let kind = core::ptr::read_unaligned(core::ptr::addr_of!(e.entry_type));
            f(MemoryRegion { base, length, kind });
            // Advance by `size + 4`; guard against malformed entries.
            let step = (size as usize).saturating_add(4).max(16);
            if step == 0 { break; }
            ptr = ptr.saturating_add(step);
            if ptr <= info.mmap_addr as usize { break; }
        }
    }
}

/// Kernel command line (null-terminated), e.g. "dpi=2 res=1920x1080".
pub unsafe fn cmdline<'a>(mbi: *const MultibootInfo) -> &'a str {
    if mbi.is_null() { return ""; }
    let p = (*mbi).cmdline as *const u8;
    if p.is_null() { return ""; }
    let mut len = 0usize;
    while *p.add(len) != 0 && len < 4096 { len += 1; }
    core::str::from_utf8(core::slice::from_raw_parts(p, len)).unwrap_or("")
}

/// Best-effort total usable RAM in bytes.
pub unsafe fn total_usable_bytes(mbi: *const MultibootInfo) -> u64 {
    let mut total: u64 = 0;
    let mut saw_mmap = false;
    if !mbi.is_null() && ((*mbi).flags & FLAG_MMAP) != 0 {
        saw_mmap = true;
    }
    if saw_mmap {
        for_each_region(mbi, |r| {
            if r.kind == MMAP_AVAILABLE {
                total += r.length;
            }
        });
    }
    if total == 0 && !mbi.is_null() && ((*mbi).flags & FLAG_MEM) != 0 {
        // mem_upper is KB above 1MB.
        total = 1024 * 1024 + (*mbi).mem_upper as u64 * 1024;
    }
    total
}
