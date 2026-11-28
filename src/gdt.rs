//! Global Descriptor Table for flat 32-bit segmentation.

#![allow(dead_code)]

pub const KERNEL_CODE_SELECTOR: u16 = 0x08;
pub const KERNEL_DATA_SELECTOR: u16 = 0x10;
pub const USER_CODE_SELECTOR: u16 = 0x1B; // 0x18 | RPL3
pub const USER_DATA_SELECTOR: u16 = 0x23; // 0x20 | RPL3

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct GdtEntry(u64);

#[repr(C, packed)]
struct GdtPointer {
    limit: u16,
    base: u32,
}

static mut GDT: [GdtEntry; 5] = [GdtEntry(0); 5];
static mut GDT_POINTER: GdtPointer = GdtPointer { limit: 0, base: 0 };

const fn segment(base: u32, limit: u32, access: u8, granularity: u8) -> u64 {
    let mut e: u64 = 0;
    // limit low 16
    e |= (limit & 0xFFFF) as u64;
    // base low 16
    e |= ((base & 0xFFFF) as u64) << 16;
    // base mid 8
    e |= (((base >> 16) & 0xFF) as u64) << 32;
    // access
    e |= (access as u64) << 40;
    // limit high 4 + granularity
    e |= ((((limit >> 16) & 0x0F) as u64) | ((granularity as u64 & 0xF0))) << 48;
    // base high 8
    e |= (((base >> 24) & 0xFF) as u64) << 56;
    e
}

pub fn init() {
    unsafe {
        let gdt = core::ptr::addr_of_mut!(GDT);
        (*gdt)[0] = GdtEntry(0); // null
        (*gdt)[1] = GdtEntry(segment(0, 0xFFFFF, 0x9A, 0xCF)); // kernel code, exec/read
        (*gdt)[2] = GdtEntry(segment(0, 0xFFFFF, 0x92, 0xCF)); // kernel data, read/write
        (*gdt)[3] = GdtEntry(segment(0, 0xFFFFF, 0xFA, 0xCF)); // user code
        (*gdt)[4] = GdtEntry(segment(0, 0xFFFFF, 0xF2, 0xCF)); // user data

        let ptr = core::ptr::addr_of_mut!(GDT_POINTER);
        (*ptr).limit = (core::mem::size_of::<[GdtEntry; 5]>() - 1) as u16;
        (*ptr).base = gdt as *const _ as u32;

        load(ptr);
    }
}

unsafe fn load(ptr: *const GdtPointer) {
    core::arch::asm!(
        "lgdt [{ptr}]",
        // Reload data segment registers with the kernel data selector.
        "mov ds, ax",
        "mov es, ax",
        "mov fs, ax",
        "mov gs, ax",
        "mov ss, ax",
        // Far-return to reload CS with the kernel code selector.
        "push {code}",
        "lea ecx, [2f]",
        "push ecx",
        "retf",
        "2:",
        ptr = in(reg) ptr,
        in("ax") KERNEL_DATA_SELECTOR,
        code = const KERNEL_CODE_SELECTOR,
        out("ecx") _,
        options(preserves_flags),
    );
}
