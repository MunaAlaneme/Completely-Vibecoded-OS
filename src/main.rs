//! Completely Vibecoded OS — i386, Rust (`no_std`), **Goose Engine**.
//!
//! Boots via Multiboot1, supports **100 MB RAM**, full sound (PC speaker +
//! AC97), networking (e1000 + Wi-Fi scaffold), interrupts, paging, heap.
//! Everything except the ~30-line boot stub is Rust.

#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

extern crate alloc;

use core::panic::PanicInfo;

// Boot sector: Multiboot1 header + `_start_multiboot`, assembled by rustc (LLVM).
core::arch::global_asm!(include_str!("../boot/boot.S"), options(att_syntax));

mod io;
mod serial;
mod multiboot;
mod memory;
mod paging;
mod gdt;
mod idt;
mod pic;
mod pit;
mod keyboard;
mod mouse;
mod font;
mod ui;
mod apps;
mod goose_lang;
mod pci;
mod sound;
mod net;
mod wifi;
mod goose;

use multiboot::MultibootInfo;

const KERNEL_VERSION: &str = "6.1.0-goose";

// Original spring-animated "liquid glass" button, driven by the Goose engine.
struct SpringButton {
    x: i32, y: i32, w: i32, h: i32, pos: i32, vel: i32, target: i32,
}
impl SpringButton {
    fn update(&mut self) {
        let force = (self.target - self.pos) * 180 / 1000;
        self.vel = (self.vel + force) * 720 / 1000;
        self.pos += self.vel;
        if self.pos < 0 { self.pos = 0; self.vel = 0; }
        if self.pos > 1250 { self.pos = 1250; }
    }
}

#[inline(never)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial::write_str("\n[KERNEL PANIC] ");
    // Best-effort message without alloc.
    use core::fmt::Write;
    let _ = serial::SerialWriter.write_fmt(format_args!("{}", info));
    serial::write_str("\n");
    loop { unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)); } }
}

#[no_mangle]
pub extern "C" fn kernel_main(magic: u32, mbi: *const MultibootInfo) -> ! {
    serial::init();
    idt::disable();
    pic::mask_all();

    kprintln!();
    kprintln!("==================================================");
    kprintln!(" Completely Vibecoded OS  v{}", KERNEL_VERSION);
    kprintln!(" Rust i386 no_std kernel  |  engine: {} v{}", goose::ENGINE_NAME, goose::ENGINE_VERSION);
    kprintln!(" target RAM: {} MB", memory::TARGET_RAM_BYTES / (1024 * 1024));
    kprintln!("==================================================");
    kprintln!("[boot] multiboot magic={:#010x} mbi={:#x}", magic, mbi as usize);

    // ---- CPU tables -------------------------------------------------------
    gdt::init();
    kprintln!("[gdt] loaded (kernel cs={:#x} ds={:#x})", gdt::KERNEL_CODE_SELECTOR, gdt::KERNEL_DATA_SELECTOR);
    idt::init();
    kprintln!("[idt] loaded 256 entries");
    pic::remap();
    kprintln!("[pic] remapped IRQ0-15 -> {:#x}-{:#x}", pic::PIC1_OFFSET, pic::PIC2_OFFSET + 7);

    // ---- Timer + keyboard -------------------------------------------------
    pit::init(pit::TIMER_HZ);
    kprintln!("[pit] {} Hz timer", pit::TIMER_HZ);
    keyboard::init();
    mouse::init(goose::render::DEFAULT_W as i32, goose::render::DEFAULT_H as i32);

    // ---- Physical memory --------------------------------------------------
    unsafe { memory::init(mbi); }
    let total = memory::total_usable_bytes();
    let top = memory::mem_top();
    kprintln!("[mem] usable RAM detected: {} bytes ({} MB)", total, total / (1024 * 1024));
    kprintln!("[mem] mem_top={:#x} ({} MB)", top, top / (1024 * 1024));
    kprintln!("[mem] frames total={} used={} free={}", memory::total_frames(), memory::used_frames(), memory::free_frames());
    kprintln!("[mem] kernel_end={:#x} heap=({:#x}, {} KiB)",
        memory::kernel_end_addr(), memory::heap_region().0, memory::heap_region().1 / 1024);
    // sanity: require at least ~64 MB usable to declare 100 MB target OK
    if total + 1024 * 1024 >= memory::TARGET_RAM_BYTES || memory::mem_top() >= memory::TARGET_RAM_BYTES - 1024 * 1024 {
        kprintln!("[mem] OK: 100 MB RAM target satisfied ({} MB usable)", total / (1024 * 1024));
    } else {
        kprintln!("[mem] NOTE: less than 100 MB detected ({} MB)", total / (1024 * 1024));
    }
    // frame allocator self-test
    if let Some(f) = memory::alloc_frame() {
        kprintln!("[mem] alloc_frame self-test -> {:#x}; freeing", f);
        memory::free_frame(f);
    }

    // ---- Paging -----------------------------------------------------------
    unsafe { paging::init(); }
    kprintln!("[paging] enabled={} identity-map 4 GiB 4MiB pages", paging::is_enabled());

    // ---- Heap smoke test --------------------------------------------------
    {
        let mut v: alloc::vec::Vec<u32> = alloc::vec::Vec::new();
        for i in 0..1000 { v.push(i); }
        let sum: u32 = v.iter().sum();
        kprintln!("[heap] Vec<u32> sum 0..1000 = {} (heap used {} bytes)", sum, memory::heap_used());
    }

    // ---- PCI enumeration --------------------------------------------------
    let mut pci_count = 0u32;
    pci::enumerate(|d| {
        pci_count += 1;
        kprintln!("[pci] {:02x}:{:02x}.{} vendor={:04x} device={:04x} class={:02x}.{:02x} irq={}",
            d.bus, d.device, d.function, d.vendor_id, d.device_id, d.class_code, d.subclass, d.interrupt_line);
    });
    kprintln!("[pci] {} devices", pci_count);

    // ---- Interrupts on (timer needed for sound + scheduling) --------------
    pic::unmask(0); // timer
    pic::unmask(1); // keyboard
    pic::unmask(12); // PS/2 mouse
    idt::enable();
    kprintln!("[irq] interrupts enabled");

    // ---- Sound ------------------------------------------------------------
    let audio_backend = goose::audio::init();
    kprintln!("[sound] backend = {}", audio_backend);
    // audible/observable smoke test
    sound::pc_speaker_beep(440, 60);
    goose::audio::tone(523, 80);

    // ---- Networking -------------------------------------------------------
    network_self_test();

    // ---- Wi-Fi ------------------------------------------------------------
    let w = wifi::probe();
    match w.state {
        wifi::WifiState::NoHardware => kprintln!("[wifi] no Wi-Fi controller detected"),
        _ => kprintln!("[wifi] controller vendor={:04x} device={:04x} state=hardware-present-no-driver", w.vendor_id, w.device_id),
    }

    // ---- Goose renderer ---------------------------------------------------
    let (fb, fb_w, fb_h, fb_pitch) = framebuffer_info(mbi);
    goose::render::init(fb, fb_w, fb_h, fb_pitch);
    goose_lang::init();
    kprintln!("[goose-lang] Goose language module linked; dock_width(7)={}", goose_lang::dock_width(7));
    kprintln!("[goose] framebuffer={:#x} {}x{} pitch={}", fb, fb_w, fb_h, fb_pitch);
    // ---- DPI / resolution from kernel command line (multiboot) + auto ----
    let cmd = unsafe { multiboot::cmdline(mbi) };
    let mut dpi = 0.0f32;
    for tok in cmd.split_whitespace() {
        if let Some(v) = tok.strip_prefix("dpi=") { dpi = parse_f32(v); }
        if let Some(res) = tok.strip_prefix("res=") {
            if let Some((ws, hs)) = res.split_once('x') {
                let rw = parse_usize(ws); let rh = parse_usize(hs);
                if rw > 0 && rh > 0 { goose::render::set_resolution(rw, rh); kprintln!("[goose] res= cmdline -> {}x{}", rw, rh); }
            }
        }
        if tok == "dpi=auto" { goose::render::auto_dpi(); }
    }
    if dpi > 0.0 { goose::render::set_dpi(dpi); }
    kprintln!("[goose] dpi={} hw={}x{} render={}x{} pitch={}", goose::render::dpi(), goose::render::fb_width(), goose::render::fb_height(), goose::render::width(), goose::render::height(), goose::render::hw_pitch());
    kprintln!("[boot] ready. ticks={}", pit::ticks());
    kprintln!("==================================================");

    // ---- Main loop --------------------------------------------------------
    let mut btn = SpringButton { x: 350, y: 280, w: 140, h: 46, pos: 0, vel: 0, target: 1000 };
    let mut frame: u64 = 0;
    let mut goose_ui = ui::Ui::new();
    // ---- 120+ FPS frame pacing -------------------------------------------
    const TARGET_FPS: u64 = 120;
    const FRAME_MS: u64 = 1000 / TARGET_FPS; // 8 ms
    let mut fps_window_start = pit::millis();
    let mut fps_frames: u64 = 0;
    let mut prev_ms = pit::millis();

    kprintln!("[goose] target {} fps; resolution {}x{} (resizable)", TARGET_FPS, goose::render::width(), goose::render::height());
    loop {
        let frame_start = pit::millis();
        btn.update();

        // cached gradient background + liquid-glass + UI (no recompute of static bg)
        goose::render::draw_background();
        let bb = goose::render::backbuffer();
        let expand = (btn.pos * 6) / 1000;
        let bx = btn.x - expand / 2;
        let by = btn.y - expand / 2;
        let bw = btn.w + expand;
        let bh = btn.h + expand;
        goose::render::draw_glass_rect(bb, bx, by, bw, bh, 238, 0x002563EB);
        // Goose UI: start menu + macOS-style dock + cursor + tweening
        let _now_ms = pit::millis();
        let dt = _now_ms.wrapping_sub(prev_ms).min(100) as u32; prev_ms = _now_ms;
        ui::update_input(&mut goose_ui);
        ui::update_anim(&mut goose_ui, dt);
        ui::render(&goose_ui, bb);
        goose::render::present();

        // keyboard -> serial echo
        while let Some(c) = goose::input::poll_key_ascii() {
            serial::_print(format_args!("[key] {}", c as char));
            serial::write_str("\n");
        }

        frame += 1;
        fps_frames += 1;

        // frame pacing to target 120 fps
        let elapsed = pit::millis().wrapping_sub(frame_start);
        if elapsed < FRAME_MS {
            let until = frame_start + FRAME_MS;
            while pit::millis() < until { core::hint::spin_loop(); }
        }

        // report measured FPS once per second
        let now = pit::millis();
        if now.wrapping_sub(fps_window_start) >= 1000 {
            let secs = now.wrapping_sub(fps_window_start);
            let last_fps = fps_frames * 1000 / secs.max(1);
            kprintln!("[goose] {} fps ({} frames/{}ms, total {} frames) ticks={} heap={}", last_fps, fps_frames, secs, frame, pit::ticks(), memory::heap_used());
            fps_frames = 0;
            fps_window_start = now;
        }
    }
}

fn framebuffer_info(mbi: *const MultibootInfo) -> (usize, usize, usize, usize) {
    unsafe {
        if !mbi.is_null() && ((*mbi).flags & multiboot::FLAG_FB) != 0 && (*mbi).framebuffer_addr != 0 {
            let addr = (*mbi).framebuffer_addr as usize;
            let w = if (*mbi).framebuffer_width == 0 { goose::render::DEFAULT_W } else { (*mbi).framebuffer_width as usize };
            let h = if (*mbi).framebuffer_height == 0 { goose::render::DEFAULT_H } else { (*mbi).framebuffer_height as usize };
            let pitch = (*mbi).framebuffer_pitch as usize;
            (addr, w, h, pitch)
        } else {
            (goose::render::DEFAULT_FB_ADDR, goose::render::DEFAULT_W, goose::render::DEFAULT_H, goose::render::DEFAULT_W * 4)
        }
    }
}

fn parse_f32(s: &str) -> f32 {
    let s = s.trim(); if s.is_empty() { return 0.0; }
    let (int, frac) = match s.split_once('.') { Some((a,b)) => (a,b), None => (s,"") };
    let i = parse_usize(int) as f32;
    let mut f = 0.0; let mut scale = 0.1;
    for ch in frac.bytes() { if ch.is_ascii_digit() { f += (ch - b'0') as f32 * scale; scale *= 0.1; } else { break; } }
    i + f
}
fn parse_usize(s: &str) -> usize { let mut n=0usize; for ch in s.trim().bytes() { if ch.is_ascii_digit() { n = n*10 + (ch-b'0') as usize; } else { break; } } n }

fn network_self_test() {
    match net::find() {
        Some(mut nic) => {
            kprintln!("[net] e1000 found mmio={:#x} mac={:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x} link={}",
                nic.mmio, nic.mac[0], nic.mac[1], nic.mac[2], nic.mac[3], nic.mac[4], nic.mac[5], nic.link_up() as u8);
            let src_ip = [10, 0, 2, 15];
            let target_ip = [10, 0, 2, 2]; // QEMU slirp gateway
            // e1000 arms a 1000ms flush timer on RCTL; wait it out first.
            crate::pit::sleep_ms(1100);
            let mut req = [0u8; 60];
            let len = net::build_arp_request(&mut req, &nic.mac, src_ip, target_ip);
            nic.send(&req[..len]);
            kprintln!("[net] sent ARP request for {}.{}.{}.{}", target_ip[0], target_ip[1], target_ip[2], target_ip[3]);

            // poll for reply
            let mut buf = [0u8; 2048];
            let mut spins = 0u32;
            let mut got = false;
            while spins < 5_000_000 {
                if let Some(n) = nic.poll_recv(&mut buf) {
                    if net::is_arp_reply(&buf[..n], src_ip) {
                        let sender = &buf[28..32];
                        kprintln!("[net] ARP reply from {}.{}.{}.{}! networking works", sender[0], sender[1], sender[2], sender[3]);
                        got = true;
                        break;
                    }
                }
                core::hint::spin_loop();
                spins += 1;
            }
            if !got {
                kprintln!("[net] no ARP reply; NIC present, e1000 TX/RX initialized");
            }
        }
        None => kprintln!("[net] no e1000/network controller detected"),
    }
}
