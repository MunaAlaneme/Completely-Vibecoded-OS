//! Goose audio API over `sound` backends.

#![allow(dead_code)]

use crate::sound;

pub enum AudioBackend {
    None,
    PcSpeaker,
    Ac97(sound::Ac97),
}

pub struct Audio {
    pub backend: AudioBackend,
    pub master_volume: u8, // 0..=255
}

static mut AUDIO: Audio = Audio { backend: AudioBackend::None, master_volume: 200 };

/// Probe hardware and initialize the best available audio backend.
pub fn init() -> &'static str {
    unsafe {
        let a = &mut *core::ptr::addr_of_mut!(AUDIO);
        if let Some(ac) = sound::find() {
            ac.init();
            a.backend = AudioBackend::Ac97(ac);
            return "AC97";
        }
        a.backend = AudioBackend::PcSpeaker;
        "PC-speaker"
    }
}

pub fn backend_name() -> &'static str {
    unsafe {
        match (&*core::ptr::addr_of!(AUDIO)).backend {
            AudioBackend::None => "none",
            AudioBackend::PcSpeaker => "PC-speaker",
            AudioBackend::Ac97(_) => "AC97",
        }
    }
}

/// Play a tone. Uses AC97 if available, else PC speaker.
pub fn tone(freq_hz: u32, ms: u64) {
    unsafe {
        let a = &*core::ptr::addr_of!(AUDIO);
        match a.backend {
            AudioBackend::Ac97(ref ac) => { ac.play_tone(freq_hz, 12000); }
            AudioBackend::PcSpeaker => sound::pc_speaker_beep(freq_hz, ms),
            AudioBackend::None => {}
        }
    }
}

pub fn pc_speaker_beep(freq_hz: u32, ms: u64) { sound::pc_speaker_beep(freq_hz, ms); }

/// **Startup sound** — macOS-style chime + Windows + Ubuntu flavor.
pub fn startup_sound() {
    tone(523, 70);   // C5
    tone(659, 70);   // E5
    tone(784, 120);  // G5  (macOS-ish arpeggio)
}

/// **Shutdown sound** — descending + soft off.
pub fn shutdown_sound() {
    tone(784, 80); tone(659, 80); tone(523, 130); // down
    tone(392, 160);                                // low
}
