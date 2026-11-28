//! Intel 8259 PIC remapping and EOI.

use crate::io::{inb, io_wait, outb};

pub const PIC1_CMD: u16 = 0x20;
pub const PIC1_DATA: u16 = 0x21;
pub const PIC2_CMD: u16 = 0xA0;
pub const PIC2_DATA: u16 = 0xA1;

pub const PIC1_OFFSET: u8 = 0x20;
pub const PIC2_OFFSET: u8 = 0x28;
pub const IRQ0_VECTOR: usize = PIC1_OFFSET as usize;

pub const EOI: u8 = 0x20;

/// Remap master PIC to 0x20-0x27 and slave to 0x28-0x2F, then unmask.
pub fn remap() {
    unsafe {
        let mask1 = inb(PIC1_DATA);
        let mask2 = inb(PIC2_DATA);

        outb(PIC1_CMD, 0x11); io_wait(); // ICW1: init + ICW4
        outb(PIC2_CMD, 0x11); io_wait();
        outb(PIC1_DATA, PIC1_OFFSET); io_wait(); // ICW2: vector offset
        outb(PIC2_DATA, PIC2_OFFSET); io_wait();
        outb(PIC1_DATA, 0x04); io_wait(); // ICW3: slave on IRQ2
        outb(PIC2_DATA, 0x02); io_wait(); // ICW3: cascade identity
        outb(PIC1_DATA, 0x01); io_wait(); // ICW4: 8086 mode
        outb(PIC2_DATA, 0x01); io_wait();

        outb(PIC1_DATA, mask1); // restore masks
        outb(PIC2_DATA, mask2);
    }
}

/// Unmask an IRQ line (0..15).
pub fn unmask(irq: u8) {
    unsafe {
        if irq < 8 {
            let mask = inb(PIC1_DATA) & !(1u8 << irq);
            outb(PIC1_DATA, mask);
        } else {
            let mask = inb(PIC2_DATA) & !(1u8 << (irq - 8));
            outb(PIC2_DATA, mask);
            // Ensure cascade IRQ2 on master is unmasked.
            let m1 = inb(PIC1_DATA) & !(1u8 << 2);
            outb(PIC1_DATA, m1);
        }
    }
}

pub fn mask_all() {
    unsafe {
        outb(PIC1_DATA, 0xFF);
        outb(PIC2_DATA, 0xFF);
    }
}

/// Send end-of-interrupt for a given IRQ number (0..15).
pub fn send_eoi(irq: u8) {
    unsafe {
        if irq >= 8 {
            outb(PIC2_CMD, EOI);
        }
        outb(PIC1_CMD, EOI);
    }
}
