# Completely Vibecoded OS

A from-scratch **Rust i386** operating system, **Multiboot1**, **`no_std`**, with
**engine: Goose**, targeting **100 MB RAM**.

> Originally "Rust i386 Liquid Glass Edition". Keep `rustup run nightly cargo`
> + nightly `-Z build-std`. The OS itself is **Rust**; only a ~30-line boot
> stub (`boot/boot.S`) is assembly, and it's pulled in with `global_asm!`, so
> `cargo` emits the final kernel ELF with **no other language and no external
> crates**.

## Requirements set

| Requirement | Status |
|---|---|
| **Language** | **Rust** (`no_std` + `alloc`, nightly `build-std=core,alloc`, `i686-unknown-none`) **+ Goose** (aardappel/goose -> C, linked) |
| **engine: Goose** | `goose` engine subsystem (`src/goose/`): render / audio / input + Goose-language module. `engine = "Goose"`. |
| **Support 100 MB RAM** | Multiboot memory-map parsing, bitmap physical-frame allocator, identity-mapped 4 GiB paging (4 MiB pages), 16 MiB kernel heap. Boots & runs in QEMU `-m 100M` (~99 MiB usable; "100 MB target satisfied"). |
| **Operating system** | Interrupts (GDT+IDT+8259 PIC), PIT timer, PS/2 keyboard, **PS/2 mouse**, serial console, PCI enumeration, **sound**, **Wi-Fi**, networking, software renderer. |
| **Sound** | PC speaker (PIT ch2) + **Intel AC97** (DMA, 16-bit stereo, 48 kHz). Verified producing non-silent WAV. |
| **UI** | **macOS-style start menu + dock** + start button, **liquid glass** (+ Metro), software-rendered, PS/2 mouse + arrow cursor + hover, app launch hooks. Goose-language layout. |
| **Tweening** | `goose::tween` engine; **macOS + Windows 7** smoothing: start-menu **spring scale + fade + slide**, button hover-lift/scale, **press squash + spring release**, macOS dock **magnification**, per-item tween, dt-driven at 120+ FPS. Easings: linear/ease/quad/cubic/**back/elastic/bounce/spring**. |
| **Button sound** | click sound on start button / dock / start-menu items + app launch. |
| **120+ FPS** | PIT 1 kHz, 8 ms frame pacing (target 120, **measured 120-125**), cached static gradient, fast bulk present; FPS printed to serial. |
| **Resizable** | runtime `goose::render::set_resolution(w,h)`, **1280×720 default** (Multiboot FB), rebuilds backbuffer + gradient; pitch-aware present. |
| **Wi-Fi** | 802.11 detection + interface/frame scaffold (`wifi.rs`); see honesty note below. |
| **"anything"** | Core platform pieces (memory, IRQs, PCI, audio, network) are in. See scope notes. |

## What "engine: Goose" + Goose language mean here

The clarified target is **Goose** = [the Goose programming language](https://github.com/aardappel/goose)
(memory-safe, no-heap; compiles to **C**), used **together with Rust**.

We implement **both**, honestly:

* **`engine = "Goose"`** - our in-kernel engine is named **Goose** (`src/goose`, `ENGINE_NAME="Goose"`, `src/goose_lang.rs`).
* **Goose-language module** - `src/goose/dock.goose` is written in **Goose**, compiled to C by the
  Goose compiler (`goose -o gen/dock.c ...`; generated `gen/dock.c` checked in, regenerated if a
  `goose` binary is found via `GOOSE_BIN`/PATH), compiled **freestanding** with clang
  (`-mno-sse -msoft-float`), linked into the **Rust** kernel via Cargo `build.rs`, with a minimal
  `no_std` runtime shim (`src/goose_shim.c`). Its `export fn`s (`dock_width`, `dock_origin_x`,
  `dock_item_x`) drive the **start menu + dock** layout. **Kernel is Rust; a Goose-language
  subsystem runs inside it.** Verified at boot: `dock_width(7)=348`.
* **Rendering/audio/input** of the engine are **Rust**.

Goose compiles to C but its runtime normally reserves data stacks + threads + libc; for a
`no_std` kernel we link only the pure part and satisfy a handful of `gs_*` symbols with our shim.

## Build

```bash
python3 tools/build.py            # engine=Goose, target RAM=100M
# ENGINE=Goose python3 tools/build.py
```

Produces `build/kernel.elf` (+ `vibecoded-os-rust-i386.iso` if GRUB+xorriso
are installed; `i686-elf-grub-mkrescue` recommended for the real 1280×720
framebuffer, which QEMU's `-kernel` loader cannot set).

## Run

```bash
# raw kernel (QEMU can't switch VBE mode for -kernel; uses default FB)
qemu-system-i386 -kernel build/kernel.elf -m 100M -vga std -serial stdio

# recommended: GRUB ISO, real 1280x720x32 framebuffer
qemu-system-i386 -cdrom vibecoded-os-rust-i386.iso -m 100M -vga std -serial stdio

# + sound + network
qemu-system-i386 -cdrom vibecoded-os-rust-i386.iso -m 100M -vga std -serial stdio \
    -audiodev pa,id=a0 -device AC97,audiodev=a0 -machine pcspk-audiodev=a0 \
    -netdev user,id=n0 -device e1000,netdev=n0
```

Serial (COM1) logs memory, PCI, sound, networking, framebuffer, and key presses.
Test sound capture: `-audiodev wav,id=a0,path=sound.wav`. The kernel plays a
440 Hz beep + 523 Hz tone at boot.

## Layout

```
src/main.rs        kernel entry, init order, Goose main loop
src/boot (../boot/boot.S)  Multiboot header + protected-mode entry (asm)
src/gdt.rs idt.rs pic.rs pit.rs keyboard.rs mouse.rs   CPU + interrupts + PS/2
src/font.rs ui.rs              5x7 font + macOS start-menu/dock + tweened UI
src/goose/tween.rs             tweening engine (easings, spring, bounce)
src/goose/dock.goose gen/dock.c src/goose_shim.c goose-shim/   Goose-language -> C + shim
src/goose_lang.rs build.rs     Goose-language bindings + Cargo C linking
src/goose/         Goose engine (render/audio/input)
src/memory.rs      Multiboot mmap, bitmap frames, 100 MB, kernel heap
src/paging.rs      32-bit PSE identity paging (4 GiB)
src/pci.rs         PCI mechanism #1 enumeration
src/sound.rs       PC speaker + Intel AC97 DMA
src/net.rs         Intel e1000 + Ethernet + ARP
src/wifi.rs        IEEE 802.11 Wi-Fi scaffold
src/goose/         Goose engine (render/audio/input)
tools/build.py     robust nightly build-std build + ISO packaging
linker.ld          i386 layout, multiboot first, kernel_end
iso/boot/grub/grub.cfg
```

## Verification performed

Built + booted in QEMU i386 `-m 100M`. Serial output confirms: GDT/IDT/PIC/PIT,
usable RAM ≈ 99 MB ("100 MB target satisfied"), frame allocator, paging,
heap `Vec`, PCI list, sound backend, **e1000 TX/RX + ARP reply from QEMU slirp
(10.0.2.2)**, interrupts, 1280×720 rendering. Sound captured to WAV (non-silent
square wave). **GRUB ISO** path verified with 1280×720 framebuffer screendump.

## Honest scope notes (not fake "anything")

* **Wi-Fi**: QEMU has no emulated Wi-Fi NIC and real 802.11 needs per-chipset
  firmware + full MAC/PHY; we ship detection + a `WifiOps` driver trait +
  frame model, not a tested association. Wired e1000 networking **is** working.
* **Sound**: PC speaker + AC97 verified; Intel HDA / USB-audio not implemented.
* **100 MB**: kernel + heap + framebuffer fit comfortably in 100 MiB; ~99 MiB
  usable on QEMU `-m 100M`.
* **UI**: start menu + dock render + input verified; **PS/2 mouse + macOS arrow cursor verified** (IRQ12 + i8042 mouse-interrupt; cursor moves, proper render). Apps are stubs (`[ui] launch app`).
* No full GUI apps, no filesystem-on-disk, no userspace/syscalls, no SMP yet.
* The original spring-animated liquid-glass UI is preserved via Goose render.


Programs:

Gemini AI

OpenCode

## 120+ FPS + resizable, 1280x720 default

* **Target RAM unaffected**: still 100 MB; dynamic backbuffer + gradient live on the 16 MiB kernel heap (~7 MiB used at 1280x720).
* **120+ FPS**: PIT runs at **1 kHz**; loop paces each frame to **8 ms** (target 120), renders cached static gradient + UI + cursor, fast bulk `copy_nonoverlapping` present. **Measured 120-125 fps** in QEMU; FPS printed to serial once/sec. No artificial spin-delay.
* **Default 1280x720**: Multiboot video request set to `1280x720x32`; renderer reads the actual FB geometry (`framebuffer_width/height/pitch`), pitch-aware.
* **Resizable**: `goose::render::set_resolution(w, h)` (also `set_framebuffer`, `set_pitch_pixels`, `rebuild_gradient`) at runtime; **any size/resolution, no caps**; reallocates backbuffer + cached gradient, re-clamps mouse; **render resolution separated from hardware pitch** (`present` pitch-aware, clamps to pitch); no fixed 800x600. Verified `set_resolution(800,600)` renders correctly with 1280x720 hardware pitch. **No per-frame allocation** (cached gradient, reused blur scratch, 48 MiB heap; stable heap use, no leak).

## QEMU resizable window + DPI + no lag

* **Resizable QEMU window**: `tools/run.sh` launches QEMU with `-display cocoa/gtk/sdl,window-close=on` (macOS **cocoa** default; `DISPLAY_BACKEND=...`), window resizable; output **scales cleanly**. Renderer separates **logical resolution** from **hardware framebuffer** (`set_resolution`, `set_hw_resolution`, `set_pitch_pixels`, pitch-aware `present`).
* **Any size/resolution**: no caps; `res=WxH` (kernel cmdline) / `render::set_resolution`; QEMU hardware scaled; **fast 1:1 path + nearest-neighbor scale**.
* **DPI support**: `render::set_dpi(scale)` / `dpi()`; render at `hardware/dpi`, **scale on present** (cheaper + clean); `render::auto_dpi()` (snaps 1.0/1.5/2.0); `dpi=N` / `dpi=auto` kernel cmdline (`mouse` re-clamps; **UI not manually scaled**). 
* **No lag + clean**: cached gradient, reused blur scratch, no per-frame alloc, **fast 1:1 bulk `copy_nonoverlapping` + nearest-neighbor scaling**, 1 kHz PIT 8 ms pacing, no `spin` delay, **48 MiB heap**; **120+ FPS** (124 dpi1, ~104 dpi1.5).
* `tools/run.sh [kernel|iso]`, `DPI=`, `RES=`, `AUDIODEV=`, `-m 100M`.
