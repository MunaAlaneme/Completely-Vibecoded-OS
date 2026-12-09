#![no_std]
#![no_main]
use core::panic::PanicInfo;
fn serial_puts(s: &str) {
    for b in s.bytes() { unsafe { let mut lsr: u8; loop { core::arch::asm!("in al, dx", out("al") lsr, in("dx") 0x3FDu16, options(nomem,nostack)); if lsr&0x20!=0 {break;} } core::arch::asm!("out dx, al", in("dx") 0x3F8u16, in("al") b, options(nomem,nostack)); } }
}
#[no_mangle] pub extern "C" fn _start() -> ! { serial_puts("Goose OS x86_64 (Windows-11 style)\r\n"); loop { unsafe { core::arch::asm!("hlt", options(nomem,nostack)); } } }
#[panic_handler] fn panic(_i:&PanicInfo)->! { loop { unsafe { core::arch::asm!("hlt", options(nomem,nostack)); } } }
