//! Goose OS — rewritten i386 kernel.
//!
//! Core: Rust `no_std` + `alloc`.
//! Language/runtime blend: Goose modules, C shim, C++ modules, x86 assembly.
//! Features: Multiboot boot, GDT/IDT/PIC/PIT, paging + heap, VFS/RAMFS,
//! PE32 `.exe` loader, virtio-tablet/PS/2 input, PCI/GPU/net/sound,
//! liquid-glass desktop UI with in-kernel apps.

#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

extern crate alloc;

use core::panic::PanicInfo;

// Boot entry `_start_multiboot` + Multiboot1 header live in kernel.asm
// (NASM), assembled in build.rs. The x86 assembly cursor (src/asm/cursor.s)
// and UI primitives (src/asm/ui.s) are also linked there.

mod io;
mod rtc;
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
mod bitmap_font;
mod bitmap_font_generated;
mod early_font;
mod vector_font;
mod fonts_generated;
mod wallpaper_generated;
mod ui;
mod apps;
mod fs;
mod pe;
mod python;
mod browser;
mod shutdown;
mod gpu;
mod virtio_input;
mod usb_hid;
mod goose_lang;
mod pci;
mod sound;
mod net;
mod wifi;
mod goose;

use multiboot::MultibootInfo;

const KERNEL_VERSION: &str = "7.0.0-goose";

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
    kprintln!(" Goose OS v{}", KERNEL_VERSION);
    kprintln!(" Rust + Goose + C + C++ + ASM | engine: {} v{}", goose::ENGINE_NAME, goose::ENGINE_VERSION);
    kprintln!(" RAM target: {} MB minimum, any size supported", memory::TARGET_RAM_BYTES / (1024 * 1024));
    kprintln!(" Features: PE32 .exe loader | Liquid Glass UI | 240 FPS target");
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
    let (dyn_base, dyn_len) = memory::dynamic_heap_region();
    kprintln!("[mem] static heap={} KiB @ {:#x}; dynamic heap={} MiB @ {:#x}; capacity={} MiB",
        memory::heap_region().1 / 1024, memory::heap_region().0,
        dyn_len / (1024 * 1024), dyn_base, memory::heap_capacity() / (1024 * 1024));
    if total + 1024 * 1024 >= memory::TARGET_RAM_BYTES {
        kprintln!("[mem] >=100 MB target satisfied ({} MB usable); extra RAM speeds up render caches", total / (1024 * 1024));
    } else {
        kprintln!("[mem] compact mode: {} MB usable (below the 100 MB design target)", total / (1024 * 1024));
    }
    // More RAM => larger caches / fewer MMIO framebuffer writes.
    goose::render::set_cache_policy(total);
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
    let gpu = gpu::Gpu::init();
    kprintln!("[gpu] {} present={} virtio={} vendor={:04x} device={:04x}", gpu.name(), gpu.info.present as u8, gpu.info.virtio as u8, gpu.info.vendor_id, gpu.info.device_id);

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
    // Allocate render buffers at the right size the FIRST time. Vec::clear on
    // the bump heap cannot release the initial full-screen allocation.
    let lowram = total < 48 * 1024 * 1024;
    let (lw, lh) = (fb_w.max(goose::render::MIN_W), fb_h.max(goose::render::MIN_H));
    goose::render::init_logical(fb, fb_w, fb_h, fb_pitch, lw, lh);
    if lowram {
        kprintln!("[goose] low-RAM mode: {} MB -> render {}x{} (min 1280x720 enforced)", total / (1024 * 1024), lw, lh);
    }
    goose_lang::init();
    kprintln!("[goose-lang] Goose language module linked; dock_width(7)={}", goose_lang::dock_width(7));
    c_self_test();
    kprintln!("[python] running Python app...");
    python::run_app();
    cpp_self_test();
    fs::init();
    kprintln!("[fs] {}", fs::selftest());
    exe_self_test();
    kprintln!("[goose] framebuffer={:#x} {}x{} pitch={}", fb, fb_w, fb_h, fb_pitch);
    // ---- DPI / resolution from kernel command line (multiboot) + auto ----
    // Skipped in low-RAM mode so we never try to allocate a full-size scene.
    if !lowram {
        let cmd = unsafe { multiboot::cmdline(mbi) };
        let mut dpi = 0.0f32;
        let mut off_x = 0i32; let mut off_y = 0i32; let mut neg_x = false; let mut neg_y = false;
        for tok in cmd.split_whitespace() {
            if let Some(v) = tok.strip_prefix("dpi=") { dpi = parse_f32(v); }
            if let Some(res) = tok.strip_prefix("res=") {
                if let Some((ws, hs)) = res.split_once('x') {
                    let rw = parse_usize(ws); let rh = parse_usize(hs);
                    if rw > 0 && rh > 0 { goose::render::set_resolution(rw, rh); kprintln!("[goose] res= cmdline -> {}x{}", rw, rh); }
                }
            }
            if tok == "dpi=auto" { goose::render::auto_dpi(); }
            // tablet coordinate calibration (fixed offset, render pixels)
            if tok == "tsx=-" { neg_x = true; }
            if tok == "tsy=-" { neg_y = true; }
            if let Some(v) = tok.strip_prefix("tsx=") { if v != "-" { off_x = parse_usize(v) as i32; } }
            if let Some(v) = tok.strip_prefix("tsy=") { if v != "-" { off_y = parse_usize(v) as i32; } }
        }
        if off_x != 0 || off_y != 0 {
            mouse::set_absolute_offset(if neg_x { -off_x } else { off_x }, if neg_y { -off_y } else { off_y });
            kprintln!("[input] tablet calibration dx={} dy={}", if neg_x { -off_x } else { off_x }, if neg_y { -off_y } else { off_y });
        }
        if dpi > 0.0 { goose::render::set_dpi(dpi); }
    }

    kprintln!("[goose] dpi={} hw={}x{} render={}x{} pitch={}", goose::render::dpi(), goose::render::fb_width(), goose::render::fb_height(), goose::render::width(), goose::render::height(), goose::render::hw_pitch());
    let tablet_ok = virtio_input::init();
    let usb_tablet_ok = usb_hid::init();
    let _abs_ok = tablet_ok || usb_tablet_ok;
    // Start on PS/2 so the mouse always works. Switch permanently to absolute
    // on the first real tablet event (no mixing after that = no drift).
    mouse::set_absolute_mode(false);
    kprintln!("[input] {} {}", virtio_input::describe(), if tablet_ok { "ready" } else { "fallback" });
    if usb_tablet_ok { kprintln!("[input] usb-hid tablet ready"); }
    kprintln!("[boot] ready. ticks={}", pit::ticks());
    { let dt = rtc::read(); kprintln!("[rtc] {:04}-{:02}-{:02} {:02}:{:02}:{:02} {}", dt.year, dt.month, dt.day, dt.hour24, dt.minute, dt.second, rtc::weekday_name(&dt)); }
    goose::audio::startup_sound();
    kprintln!("==================================================");

    // ---- Main loop --------------------------------------------------------
    let mut btn = SpringButton { x: 350, y: 280, w: 140, h: 46, pos: 0, vel: 0, target: 1000 };
    let mut frame: u64 = 0;
    let mut goose_ui = ui::Ui::new();
    // ---- 240 FPS target frame pacing (4 ms budget) -----------------------
    // Static frames are NOT redrawn: only the cursor is composited live into
    // the hardware framebuffer. Full scene redraw happens only on a scene
    // state change (hover/tween/window/DPI/resolution/spring button).
    const TARGET_FPS: u64 = 240;
    const FRAME_MS: u64 = 1000 / TARGET_FPS; // 4 ms
    let mut fps_window_start = pit::millis();
    let mut fps_frames: u64 = 0;
    let mut prev_ms = pit::millis();
    let mut scene_key = u64::MAX; // force first full render
    let mut redraws: u64 = 0;
    let mut abs_fallback_done = false;
    let mut abs_locked = false;
    let _boot_ms = pit::millis();
    let mut last_scene_redraw = 0u64;

    kprintln!("[goose] target {} fps; resolution {}x{} (resizable); cache level {}",
        TARGET_FPS, goose::render::width(), goose::render::height(), goose::render::cache_level());

    loop {
        let frame_start = pit::millis();
        btn.update();

        let _now_ms = pit::millis();
        let dt = _now_ms.wrapping_sub(prev_ms).min(100) as u32; prev_ms = _now_ms;
        virtio_input::poll();
        usb_hid::poll();
        mouse::poll();
        let any_abs_event = virtio_input::has_seen_event() || usb_hid::has_seen_event();
        if any_abs_event && !abs_locked {
            mouse::set_absolute_mode(true);
            abs_locked = true;
            kprintln!("[input] absolute tablet active; PS/2 disabled");
        }
        let _ = &abs_fallback_done;
        ui::update_input(&mut goose_ui);
        ui::update_anim(&mut goose_ui, dt);

        // Everything except raw pointer position: moving the arrow must not
        // invalidate the cached scene.
        let key = ui::scene_state(&goose_ui)
            ^ (btn.pos as u64).wrapping_mul(0x517C_C1B7_2722_0A95);
        if key != scene_key {
            let nowr = pit::millis();
            // Throttle heavy scene redraws to ~60fps; cursor still updates live.
            
            if nowr.wrapping_sub(last_scene_redraw) >= 16 || scene_key == u64::MAX {
                
                goose::render::draw_background();
                let bb = goose::render::backbuffer();
                let expand = (btn.pos * 6) / 1000;
                let bx = btn.x - expand / 2;
                let by = btn.y - expand / 2;
                let bw = btn.w + expand;
                let bh = btn.h + expand;
                goose::render::draw_glass_rect(bb, bx, by, bw, bh, 238, 0x002563EB);
                let t0 = pit::millis();
                ui::render_scene(&goose_ui, bb);
                let t1 = pit::millis();
                goose::render::present_smart();
                goose::cursor::clear_live(); // full present just overwrote the arrow
                scene_key = key;
                last_scene_redraw = nowr;
                redraws += 1;
            }
        }

        // Cursor lives directly in the framebuffer: no full redraw on move.
        let ms = mouse::state();
        goose::cursor::draw_cursor_live(ms.x, ms.y, ms.left, ui::cursor_at(&goose_ui, ms.x, ms.y));

        // keyboard -> focused app (editor/terminal/search) + serial echo
        while let Some(c) = goose::input::poll_key_ascii() {
            serial::_print(format_args!("[key] {}", c as char));
            serial::write_str("\n");
            goose_ui.term_last = c;
            ui::on_key(&mut goose_ui, c);
        }

        frame += 1;
        fps_frames += 1;

        // frame pacing to target 240 fps (4 ms)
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
            kprintln!("[goose] {} fps ({} frames/{}ms, total {} frames, {} scene redraws) ticks={} heap={}/{} KiB",
                last_fps, fps_frames, secs, frame, redraws, pit::ticks(),
                memory::heap_used() / 1024, memory::heap_capacity() / 1024);
            fps_frames = 0;
            redraws = 0;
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

// C++ `operator new`/`delete` backend -> kernel heap.
#[no_mangle] pub extern "C" fn goose_cxx_alloc(n: usize) -> *mut u8 {
    unsafe { alloc::alloc::alloc(alloc::alloc::Layout::from_size_align_unchecked(n.max(1), 8)) }
}
#[no_mangle] pub extern "C" fn goose_cxx_free(_p: *mut u8) { /* bump heap: no-op */ }

extern "C" { fn goose_cpp_hello() -> *const u8; fn goose_cpp_selftest() -> u32; fn goose_cpp_version() -> u32; }
extern "C" { fn goose_c_hello() -> *const u8; fn goose_c_version() -> u32; }

fn c_self_test() {
    unsafe { kprintln!("[c] {}", cstr(goose_c_hello())); kprintln!("[c] version={}", goose_c_version()); }
}

fn cpp_self_test() {
    unsafe {
        let msg = cstr(goose_cpp_hello());
        let ok = goose_cpp_selftest();
        kprintln!("[cxx] {}", msg);
        kprintln!("[cxx] version={} selftest={:#06x} (bitmask 0x1f = all pass)", goose_cpp_version(), ok);
    }
}
unsafe fn cstr(p: *const u8) -> &'static str { if p.is_null() { return ""; } let mut n=0; while *p.add(n)!=0 {n+=1;} core::str::from_utf8(core::slice::from_raw_parts(p,n)).unwrap_or("") }

// ---- `.exe` (PE32) support smoke test -------------------------------------
#[repr(C, align(4096))] struct ExeScratch([u8; pe::MAX_LOAD_SIZE]);
static mut EXE_SCRATCH: ExeScratch = ExeScratch([0; pe::MAX_LOAD_SIZE]);
static APP_EXE: &[u8] = include_bytes!("../apps/app.exe");

fn exe_self_test() {
    // also store in the filesystem
    fs::vfs_mut().write_file("/apps/app.exe", APP_EXE).ok();
    kprintln!("[exe] /apps/app.exe stored in RAMFS ({} bytes)", APP_EXE.len());
    match pe::parse(APP_EXE) {
        Ok(img) => kprintln!("[exe] PE32 parsed: machine={:#x} sections={} image_base={:#x} entry={:#x} size={}", img.machine, img.num_sections, img.image_base, img.entry_rva, img.size_of_image),
        Err(e) => { kprintln!("[exe] parse error {:?}", e); return; }
    }
    unsafe {
        let scratch = &mut *core::ptr::addr_of_mut!(EXE_SCRATCH);
        let base = core::ptr::addr_of!(*scratch) as u32;
        match pe::run_exe(APP_EXE, &mut scratch.0, base) {
            Ok(code) => kprintln!("[exe] RAN native .exe goose_app_main -> exit {}", code),
            Err(e) => kprintln!("[exe] run error {:?}", e),
        }
    }
}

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
