//! 32-bit x86 paging. Identity-map the full 4 GiB address space with 4 MiB
//! pages (PSE) so RAM (100 MiB), framebuffer, and MMIO all keep physical
//! == virtual addresses. Simple, robust, and sufficient for a 100 MB target.

#![allow(dead_code)]

pub const PAGE_PRESENT: u32 = 1 << 0;
pub const PAGE_WRITABLE: u32 = 1 << 1;
pub const PAGE_USER: u32 = 1 << 2;
pub const PAGE_SIZE_BIT: u32 = 1 << 7; // 4 MiB pages

pub const PAGE_TABLES_LARGE: usize = 4 * 1024 * 1024; // 4 MiB pages

#[repr(C, align(4096))]
struct PageDirectory([u32; 1024]);

static mut PAGE_DIR: PageDirectory = PageDirectory([0; 1024]);

/// Identity-map [0, 4 GiB) with 4 MiB pages and enable paging + PSE.
pub unsafe fn init() {
    let pd = core::ptr::addr_of_mut!(PAGE_DIR);
    let mut i = 0usize;
    while i < 1024 {
        let phys = (i as u32) * (PAGE_TABLES_LARGE as u32);
        (*pd).0[i] = phys | PAGE_PRESENT | PAGE_WRITABLE | PAGE_USER | PAGE_SIZE_BIT;
        i += 1;
    }

    // CR3 = page directory physical address.
    let pd_phys = pd as *const _ as u32;
    core::arch::asm!("mov cr3, {}", in(reg) pd_phys, options(nostack, preserves_flags));

    // CR4.PSE (bit 4) to enable 4 MiB pages.
    let mut cr4: u32;
    core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nostack, preserves_flags));
    cr4 |= 0x10;
    core::arch::asm!("mov cr4, {}", in(reg) cr4, options(nostack, preserves_flags));

    // CR0.PG (bit 31) to enable paging.
    let mut cr0: u32;
    core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nostack, preserves_flags));
    cr0 |= 0x8000_0000;
    core::arch::asm!("mov cr0, {}", in(reg) cr0, options(nostack, preserves_flags));
}

pub fn is_enabled() -> bool {
    let cr0: u32;
    unsafe { core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nostack, preserves_flags)); }
    cr0 & 0x8000_0000 != 0
}
