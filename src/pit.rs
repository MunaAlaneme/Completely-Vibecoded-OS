//! Programmable Interval Timer (PIT 8253/8254) + PC speaker support.

use crate::io::{inb, outb};
use core::sync::atomic::{AtomicUsize, Ordering};

pub const PIT_CH0: u16 = 0x40;
#[allow(dead_code)] pub const PIT_CH1: u16 = 0x41;
pub const PIT_CH2: u16 = 0x42;
pub const PIT_CMD: u16 = 0x43;
pub const SPEAKER_PORT: u16 = 0x61;
pub const PIT_BASE_FREQ: u32 = 1_193_182;

pub const TIMER_HZ: u32 = 1000; // 1 kHz timer for sub-ms frame pacing (120+ fps)

static TICKS: AtomicUsize = AtomicUsize::new(0);

pub fn init(hz: u32) {
    let hz = if hz == 0 { 100 } else { hz };
    let divisor = (PIT_BASE_FREQ / hz).clamp(1, 0xFFFF) as u16;
    unsafe {
        outb(PIT_CMD, 0x36); // channel 0, lobyte+hibyte, square wave
        outb(PIT_CH0, (divisor & 0xFF) as u8);
        outb(PIT_CH0, (divisor >> 8) as u8);
    }
}

pub fn on_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed) as u64
}

/// Monotonic milliseconds since timer init (approx, based on TIMER_HZ).
pub fn millis() -> u64 {
    ticks() * 1000 / TIMER_HZ as u64
}

/// Busy-wait `ms` milliseconds using the PIT tick counter.
pub fn sleep_ms(ms: u64) {
    let start = millis();
    while millis().wrapping_sub(start) < ms {
        core::hint::spin_loop();
    }
}

// ---- PC speaker -----------------------------------------------------------

/// Set PC speaker frequency (Hz) via PIT channel 2. `freq == 0` stops output.
pub fn speaker_set_frequency(freq: u32) {
    unsafe {
        if freq == 0 {
            let v = inb(SPEAKER_PORT) & 0xFC;
            outb(SPEAKER_PORT, v);
            return;
        }
        let divisor = (PIT_BASE_FREQ / freq).clamp(1, 0xFFFF) as u16;
        outb(PIT_CMD, 0xB6); // channel 2, lobyte+hibyte, square wave
        outb(PIT_CH2, (divisor & 0xFF) as u8);
        outb(PIT_CH2, (divisor >> 8) as u8);
        // Enable speaker: bit0 gate, bit1 data.
        let v = inb(SPEAKER_PORT) | 0x03;
        outb(SPEAKER_PORT, v);
    }
}

pub fn speaker_off() {
    unsafe {
        let v = inb(SPEAKER_PORT) & 0xFC;
        outb(SPEAKER_PORT, v);
    }
}

/// Beep at `freq` Hz for `ms` milliseconds.
pub fn beep(freq: u32, ms: u64) {
    speaker_set_frequency(freq);
    sleep_ms(ms);
    speaker_off();
}
