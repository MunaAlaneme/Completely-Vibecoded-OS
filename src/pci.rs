//! PCI configuration-space access (i386 mechanism #1) + device enumeration.

#![allow(dead_code)]

use crate::io::{inl, outl};

pub const CONFIG_ADDR: u16 = 0xCF8;
pub const CONFIG_DATA: u16 = 0xCFC;

#[derive(Clone, Copy)]
pub struct PciDevice {
    pub bus: u8,
    pub device: u8,
    pub function: u8,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class_code: u8,
    pub subclass: u8,
    pub prog_if: u8,
    pub revision: u8,
    pub header_type: u8,
    pub interrupt_line: u8,
    pub interrupt_pin: u8,
}

impl PciDevice {
    /// Read a 32-bit config register at `offset` (dword-aligned).
    pub fn read_u32(&self, offset: u8) -> u32 {
        read_config_u32(self.bus, self.device, self.function, offset)
    }
    pub fn read_u16(&self, offset: u8) -> u16 {
        let v = self.read_u32(offset & !3);
        ((v >> ((offset & 3) * 8)) & 0xFFFF) as u16
    }
    pub fn read_u8(&self, offset: u8) -> u8 {
        let v = self.read_u32(offset & !3);
        ((v >> ((offset & 3) * 8)) & 0xFF) as u8
    }
    pub fn write_u32(&self, offset: u8, value: u32) {
        write_config_u32(self.bus, self.device, self.function, offset, value);
    }
    /// Base address register `n` (0..5).
    pub fn bar(&self, n: u8) -> u32 { self.read_u32(0x10 + n * 4) }
    /// True if BAR `n` is an I/O-port BAR.
    pub fn bar_is_io(&self, n: u8) -> bool { self.bar(n) & 1 != 0 }
    /// I/O port base for an I/O BAR `n`.
    pub fn bar_io_base(&self, n: u8) -> u16 { (self.bar(n) & !3) as u16 }
    /// Memory base for a memory BAR `n`.
    pub fn bar_mem_base(&self, n: u8) -> u32 { self.bar(n) & !0xF }
}

fn config_address(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    0x8000_0000
        | ((bus as u32) << 16)
        | (((device as u32) & 0x1F) << 11)
        | (((function as u32) & 0x07) << 8)
        | ((offset as u32) & 0xFC)
}

pub fn read_config_u32(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    unsafe {
        outl(CONFIG_ADDR, config_address(bus, device, function, offset));
        inl(CONFIG_DATA)
    }
}

pub fn write_config_u32(bus: u8, device: u8, function: u8, offset: u8, value: u32) {
    unsafe {
        outl(CONFIG_ADDR, config_address(bus, device, function, offset));
        outl(CONFIG_DATA, value);
    }
}

/// Enumerate all PCI devices and call `f` for each.
pub fn enumerate(mut f: impl FnMut(PciDevice)) {
    for bus in 0..=255u8 {
        for device in 0..32u8 {
            let vendor = (read_config_u32(bus, device, 0, 0x00) & 0xFFFF) as u16;
            if vendor == 0xFFFF { continue; }
            // Multi-function bit is bit 7 of the header-type byte at config 0x0C.
            // The config-space read lands the byte at position 0 or 2 (observed
            // on QEMU); accept either.
            let hc_raw = read_config_u32(bus, device, 0, 0x0C).to_le_bytes();
            let htype = hc_raw[0] | hc_raw[2];
            let multifn = htype & 0x80 != 0;
            let max_fn = if multifn { 8 } else { 1 };
            for function in 0..max_fn {
                let v = read_config_u32(bus, device, function, 0x00);
                let vendor_id = (v & 0xFFFF) as u16;
                if vendor_id == 0xFFFF { continue; }
                let device_id = (v >> 16) as u16;
                let class_reg = read_config_u32(bus, device, function, 0x08);
                let prog_if = ((class_reg >> 8) & 0xFF) as u8;
                let subclass = ((class_reg >> 16) & 0xFF) as u8;
                let class_code = ((class_reg >> 24) & 0xFF) as u8;
                let revision = (class_reg & 0xFF) as u8;
                let hb = read_config_u32(bus, device, function, 0x0C).to_le_bytes();
                let header_type = hb[0] | hb[2];
                let irq = read_config_u32(bus, device, function, 0x3C);
                f(PciDevice {
                    bus, device, function, vendor_id, device_id,
                    class_code, subclass, prog_if, revision,
                    header_type: header_type & 0x7F,
                    interrupt_line: (irq & 0xFF) as u8,
                    interrupt_pin: ((irq >> 8) & 0xFF) as u8,
                });
            }
        }
    }
}

/// Find first device matching class+subclass.
pub fn find_by_class(class_code: u8, subclass: u8) -> Option<PciDevice> {
    let mut found = None;
    enumerate(|d| {
        if found.is_none() && d.class_code == class_code && d.subclass == subclass {
            found = Some(d);
        }
    });
    found
}

/// Find first device matching vendor+device id.
pub fn find_by_id(vendor_id: u16, device_id: u16) -> Option<PciDevice> {
    let mut found = None;
    enumerate(|d| {
        if found.is_none() && d.vendor_id == vendor_id && d.device_id == device_id {
            found = Some(d);
        }
    });
    found
}

/// Find first device matching class+subclass+prog_if.
pub fn find_by_class_prog(class_code: u8, subclass: u8, prog_if: u8) -> Option<PciDevice> {
    let mut found = None;
    enumerate(|d| {
        if found.is_none() && d.class_code == class_code && d.subclass == subclass && d.prog_if == prog_if {
            found = Some(d);
        }
    });
    found
}
