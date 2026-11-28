//! Sound support.
//!
//! Two backends:
//!  * **PC speaker** (PIT channel 2) — always available on i386 PC hardware.
//!  * **Intel AC97** (PCI 8086:2415, class 04/01) — 16-bit stereo DMA output,
//!    used on QEMU `-device AC97` and many real southbridges.
//!
//! A unified `goose` audio API sits on top (see `goose::audio`).

#![allow(dead_code)]

use crate::io::{inw, outb, outl, outw};
use crate::pci;
use crate::pit;

// ------------------------- PC speaker --------------------------------------

pub fn pc_speaker_beep(freq_hz: u32, ms: u64) { pit::beep(freq_hz, ms); }
pub fn pc_speaker_on(freq_hz: u32) { pit::speaker_set_frequency(freq_hz); }
pub fn pc_speaker_off() { pit::speaker_off(); }

// ------------------------- Intel AC97 --------------------------------------

pub const AC97_VENDOR_INTEL: u16 = 0x8086;
pub const AC97_DEVICE_2415: u16 = 0x2415; // QEMU AC97
pub const AC97_CLASS: u8 = 0x04; // multimedia
pub const AC97_SUBCLASS_AUDIO: u8 = 0x01; // audio

// NAM (mixer) registers
const NAM_RESET: u16 = 0x00;
const NAM_MASTER_VOL: u16 = 0x02;
const NAM_PCM_VOL: u16 = 0x18;

// NABM registers (offsets from NABM base)
const NABM_PO_BDBAR: u16 = 0x10; // PCM-out buffer descriptor base
const NABM_PO_LVI: u16 = 0x14;   // PCM-out last valid index
const NABM_PO_SR: u16 = 0x16;    // PCM-out status
const NABM_PO_CONTROL: u16 = 0x1B; // PCM-out control
const NABM_GLOB_CTRL: u16 = 0x30; // global control
const NABM_GLOB_STATUS: u16 = 0x34; // global status

const PO_RUN: u8 = 0x01;
const PO_RESET: u8 = 0x02;

pub const AC97_SAMPLE_RATE: u32 = 48000; // native QEMU AC97 rate
pub const BDL_ENTRIES: usize = 32;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct BdlEntry {
    addr: u32,
    samples: u16, // number of 16-bit samples (both channels) in buffer
    flags: u16,   // bit15 IOC, bit14 BUP
}

#[repr(C, align(4096))]
struct Bdl([BdlEntry; BDL_ENTRIES]);

// Tone buffer: 0.1 s of stereo 16-bit @48kHz = 4800 frames * 2 = 9600 samples.
const TONE_FRAMES: usize = 4800;
const TONE_SAMPLES: usize = TONE_FRAMES * 2;

#[repr(C, align(16))]
struct ToneBuf([i16; TONE_SAMPLES]);

static mut BDL: Bdl = Bdl([BdlEntry { addr: 0, samples: 0, flags: 0 }; BDL_ENTRIES]);
static mut TONE: ToneBuf = ToneBuf([0; TONE_SAMPLES]);

pub struct Ac97 {
    pub nam: u16,
    pub nabm: u16,
}

pub fn find() -> Option<Ac97> {
    let dev = pci::find_by_id(AC97_VENDOR_INTEL, AC97_DEVICE_2415)
        .or_else(|| pci::find_by_class(AC97_CLASS, AC97_SUBCLASS_AUDIO))?;
    // Enable I/O space + bus master.
    let cmd = dev.read_u32(0x04);
    dev.write_u32(0x04, cmd | 0x01 | 0x04);
    let nam = dev.bar_io_base(0);
    let nabm = dev.bar_io_base(1);
    Some(Ac97 { nam, nabm })
}

impl Ac97 {
    pub fn init(&self) {
        unsafe {
            // Cold reset link + global control.
            outl(self.nabm + NABM_GLOB_CTRL, 0x02);
            // Reset mixer.
            outw(self.nam + NAM_RESET, 0x0000);
            for _ in 0..1000 { core::hint::spin_loop(); }
            // Unmute, 0 dB volumes.
            outw(self.nam + NAM_MASTER_VOL, 0x0000);
            outw(self.nam + NAM_PCM_VOL, 0x0000);
            // Reset PCM-out channel.
            outb(self.nabm + NABM_PO_CONTROL, PO_RESET);
            for _ in 0..1000 { core::hint::spin_loop(); }
            outb(self.nabm + NABM_PO_CONTROL, 0x00);
        }
    }

    pub fn global_status(&self) -> u32 { unsafe { crate::io::inl(self.nabm + NABM_GLOB_STATUS) } }

    /// Queue `samples` (interleaved stereo i16) and start DMA playback.
    /// `samples` must live in identity-mapped physical memory.
    pub fn play_buffer(&self, phys_addr: u32, num_16bit_samples: u16) {
        unsafe {
            let bdl = core::ptr::addr_of_mut!(BDL);
            // Point every descriptor at the buffer for seamless looping.
            for i in 0..BDL_ENTRIES {
                let e = &mut (*bdl).0[i];
                e.addr = phys_addr;
                e.samples = num_16bit_samples;
                e.flags = 0x8000; // IOC
            }
            outl(self.nabm + NABM_PO_BDBAR, bdl as u32);
            outb(self.nabm + NABM_PO_LVI, (BDL_ENTRIES - 1) as u8);
            // start
            outb(self.nabm + NABM_PO_CONTROL, PO_RUN);
        }
    }

    /// Generate a square-wave tone into the internal buffer and play it.
    pub fn play_tone(&self, freq_hz: u32, amplitude: i16) {
        unsafe {
            let tone = core::ptr::addr_of_mut!(TONE);
            let period = if freq_hz == 0 { TONE_FRAMES } else { (AC97_SAMPLE_RATE / freq_hz).max(1) as usize };
            let mut frame = 0usize;
            while frame < TONE_FRAMES {
                let hi = (frame % period) < period / 2;
                let v = if hi { amplitude } else { -amplitude };
                (*tone).0[frame * 2] = v;     // left
                (*tone).0[frame * 2 + 1] = v; // right
                frame += 1;
            }
            let addr = tone as *const _ as u32;
            self.play_buffer(addr, TONE_SAMPLES as u16);
        }
    }

    pub fn stop(&self) { unsafe { outb(self.nabm + NABM_PO_CONTROL, 0x00); } }
    pub fn is_playing(&self) -> bool { unsafe { inw(self.nabm + NABM_PO_SR) & 0x01 != 0 } }
}
