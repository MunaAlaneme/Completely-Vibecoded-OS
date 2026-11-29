//! Interrupt Descriptor Table + exception/IRQ handlers.

#![allow(dead_code)]

use crate::gdt::KERNEL_CODE_SELECTOR;
use crate::pic;
// x86-interrupt frame layout (core no longer re-exports this type).
#[repr(C)]
pub struct InterruptStackFrame {
    pub instruction_pointer: u32,
    pub code_segment: u32,
    pub cpu_flags: u32,
    pub stack_pointer: u32,
    pub stack_segment: u32,
}

const IDT_ENTRIES: usize = 256;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    zero: u8,
    type_attr: u8, // 0x8E = present, ring0, 32-bit interrupt gate
    offset_high: u16,
}

#[repr(C, packed)]
struct IdtPointer {
    limit: u16,
    base: u32,
}

static mut IDT: [IdtEntry; IDT_ENTRIES] = [IdtEntry {
    offset_low: 0,
    selector: 0,
    zero: 0,
    type_attr: 0,
    offset_high: 0,
}; IDT_ENTRIES];

fn set_entry(index: usize, handler: usize) {
    unsafe {
        let idt = core::ptr::addr_of_mut!(IDT);
        let e = &mut (*idt)[index];
        e.offset_low = (handler & 0xFFFF) as u16;
        e.selector = KERNEL_CODE_SELECTOR;
        e.zero = 0;
        e.type_attr = 0x8E;
        e.offset_high = ((handler >> 16) & 0xFFFF) as u16;
    }
}

pub fn init() {
    unsafe {
        // CPU exceptions 0..31
        set_entry(0, exception_0 as *const () as usize);
        set_entry(1, exception_1 as *const () as usize);
        set_entry(2, exception_2 as *const () as usize);
        set_entry(3, exception_3 as *const () as usize);
        set_entry(4, exception_4 as *const () as usize);
        set_entry(5, exception_5 as *const () as usize);
        set_entry(6, exception_6 as *const () as usize);
        set_entry(7, exception_7 as *const () as usize);
        set_entry(8, exception_8 as *const () as usize);
        set_entry(9, exception_9 as *const () as usize);
        set_entry(10, exception_10 as *const () as usize);
        set_entry(11, exception_11 as *const () as usize);
        set_entry(12, exception_12 as *const () as usize);
        set_entry(13, exception_13 as *const () as usize);
        set_entry(14, exception_14 as *const () as usize);
        set_entry(15, exception_15 as *const () as usize);
        set_entry(16, exception_16 as *const () as usize);
        set_entry(17, exception_17 as *const () as usize);
        set_entry(18, exception_18 as *const () as usize);
        set_entry(19, exception_19 as *const () as usize);

        // Hardware IRQs (remapped by PIC to vectors 0x20..0x2F)
        set_entry(pic::IRQ0_VECTOR + 0, irq_timer as *const () as usize); // PIT
        set_entry(pic::IRQ0_VECTOR + 1, irq_keyboard as *const () as usize); // PS/2 keyboard
        set_entry(pic::IRQ0_VECTOR + 8, irq_rtc as *const () as usize); // RTC (on slave)
        set_entry(pic::IRQ0_VECTOR + 12, irq_mouse as *const () as usize); // PS/2 mouse

        let ptr = IdtPointer {
            limit: (IDT_ENTRIES * core::mem::size_of::<IdtEntry>() - 1) as u16,
            base: core::ptr::addr_of!(IDT) as u32,
        };
        core::arch::asm!("lidt [{}]", in(reg) &ptr, options(nostack, preserves_flags));
    }
}

pub fn enable() {
    unsafe { core::arch::asm!("sti", options(nomem, nostack)); }
}

pub fn disable() {
    unsafe { core::arch::asm!("cli", options(nomem, nostack)); }
}

// ---- CPU exceptions -------------------------------------------------------

macro_rules! exception_handler {
    ($name:ident, $msg:expr) => {
        extern "x86-interrupt" fn $name(_frame: InterruptStackFrame) {
            crate::kprintln!("[CPU EXCEPTION] {}", $msg);
            // For a teaching OS, halt on exceptions rather than silently continuing.
            loop { unsafe { core::arch::asm!("hlt"); } }
        }
    };
}

exception_handler!(exception_0, "divide error (#DE)");
exception_handler!(exception_1, "debug (#DB)");
exception_handler!(exception_2, "non-maskable interrupt (NMI)");
exception_handler!(exception_3, "breakpoint (#BP)");
exception_handler!(exception_4, "overflow (#OF)");
exception_handler!(exception_5, "bound range exceeded (#BR)");
exception_handler!(exception_6, "invalid opcode (#UD)");
exception_handler!(exception_7, "device not available (#NM)");
exception_handler!(exception_9, "coprocessor segment overrun");
exception_handler!(exception_15, "reserved");
exception_handler!(exception_16, "x87 floating point (#MF)");
exception_handler!(exception_18, "machine check (#MC)");
exception_handler!(exception_19, "SIMD floating point (#XM)");

extern "x86-interrupt" fn exception_8(_frame: InterruptStackFrame, _error_code: u32) {
    crate::kprintln!("[CPU EXCEPTION] double fault (#DF)");
    loop { unsafe { core::arch::asm!("hlt"); } }
}
extern "x86-interrupt" fn exception_10(_frame: InterruptStackFrame, _error_code: u32) {
    crate::kprintln!("[CPU EXCEPTION] invalid TSS (#TS)");
    loop { unsafe { core::arch::asm!("hlt"); } }
}
extern "x86-interrupt" fn exception_11(_frame: InterruptStackFrame, _error_code: u32) {
    crate::kprintln!("[CPU EXCEPTION] segment not present (#NP)");
    loop { unsafe { core::arch::asm!("hlt"); } }
}
extern "x86-interrupt" fn exception_12(_frame: InterruptStackFrame, _error_code: u32) {
    crate::kprintln!("[CPU EXCEPTION] stack segment fault (#SS)");
    loop { unsafe { core::arch::asm!("hlt"); } }
}
extern "x86-interrupt" fn exception_13(_frame: InterruptStackFrame, _error_code: u32) {
    crate::kprintln!("[CPU EXCEPTION] general protection fault (#GP)");
    loop { unsafe { core::arch::asm!("hlt"); } }
}
extern "x86-interrupt" fn exception_14(frame: InterruptStackFrame, error_code: u32) {
    let cr2: u32;
    unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack)); }
    crate::kprintln!("[CPU EXCEPTION] page fault (#PF) error={:#x} addr={:#x} rip={:#x}", error_code, cr2, frame.instruction_pointer);
    loop { unsafe { core::arch::asm!("hlt"); } }
}
extern "x86-interrupt" fn exception_17(_frame: InterruptStackFrame, _error_code: u32) {
    crate::kprintln!("[CPU EXCEPTION] alignment check (#AC)");
    loop { unsafe { core::arch::asm!("hlt"); } }
}

// ---- Hardware IRQs --------------------------------------------------------

extern "x86-interrupt" fn irq_timer(_frame: InterruptStackFrame) {
    crate::pit::on_tick();
    pic::send_eoi(0);
}

extern "x86-interrupt" fn irq_keyboard(_frame: InterruptStackFrame) {
    crate::keyboard::on_interrupt();
    pic::send_eoi(1);
}

extern "x86-interrupt" fn irq_rtc(_frame: InterruptStackFrame) {
    pic::send_eoi(8);
}

extern "x86-interrupt" fn irq_mouse(_frame: InterruptStackFrame) {
    crate::mouse::on_interrupt();
    pic::send_eoi(12);
}
