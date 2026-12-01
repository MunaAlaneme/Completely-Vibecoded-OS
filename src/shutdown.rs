//! **Shutdown** / power-off. Real machine + QEMU support.

#![allow(dead_code)]

use crate::io::{inb, outb, outw};

/// Disable interrupts + halt. Safe fallback.
pub fn halt() -> ! {
    crate::idt::disable();
    loop { unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); } }
}

/// QEMU shutdown port `0x604` (i440fx/PIIX). `outw(0x604, 0x2000)`.
pub fn qemu_shutdown() -> ! {
    unsafe { outw(0x604, 0x2000); }
    halt();
}

/// QEMU `isa-debug-exit` (add `-device isa-debug-exit,iobase=0xf4,iosize=0x04`).
pub fn qemu_debug_exit(code: u8) -> ! {
    unsafe { outb(0xF4, code); }
    halt();
}

/// ACPI **S5** soft-off. `pm1a_cnt` = ACPI PM1a_CNT block (from FADT; commonly
/// QEMU `0x604` or `0xB004`). `outw(pm1a_cnt, (5<<10)|(1<<13))`.
pub fn acpi_shutdown(pm1a_cnt: u16) -> ! {
    const SLP_TYP_S5: u16 = 5; // 0b101
    const SLP_EN: u16 = 1 << 13;
    unsafe { outw(pm1a_cnt, (SLP_TYP_S5 << 10) | SLP_EN); }
    halt();
}

/// Magic BIOS shutdown port `0xB004` (some emulators), then `0x604`, then halt.
pub fn shutdown() -> ! {
    crate::goose::audio::shutdown_sound();
    unsafe {
        outw(0xB004, 0x2000); // Bochs/QEMU-style
        outw(0x604, 0x2000);  // QEMU i440fx
        // ACPI S5 on common QEMU ports
        outw(0x604, (5u16 << 10) | (1u16 << 13));
        outw(0xB004, (5u16 << 10) | (1u16 << 13));
    }
    // reboot fallback on keyboard controller
    unsafe { outb(0x64, 0xFE); }
    halt();
}

/// Reboot via 8042 keyboard controller reset line + triple-fault fallback.
pub fn reboot() -> ! {
    crate::idt::disable();
    unsafe {
        outb(0x64, 0xFE);
        // triple fault
        core::arch::asm!("mov eax, 0; lidt [eax]; int3", out("eax") _, options(nostack));
    }
    loop { core::hint::spin_loop(); }
}

/// `qemu -device isa-debug-exit` helper unused flag suppression.
pub fn _read_status() -> u8 { unsafe { inb(0x80) } }
