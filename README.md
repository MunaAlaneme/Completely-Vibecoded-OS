# Goose OS (Completely Vibecoded OS)

A rewritten from-scratch **i386 operating system** with **Rust (`no_std` + `alloc`)** at the core, plus **Goose language modules**, **C**, **C++**, and **x86 assembly**. It boots via Multiboot1/GRUB, runs in QEMU, targets **100 MB minimum RAM** (any RAM size supported), and includes a **liquid-glass desktop UI**, in-kernel apps, and a **PE32 `.exe` loader**.

> Originally "Rust i386 Liquid Glass Edition". Keep `rustup run nightly cargo`
> + nightly `-Z build-std`. The OS itself is **Rust**; only a ~30-line boot
> stub (`boot/boot.S`) is assembly, and it's pulled in with `global_asm!`, so
> `cargo` emits the final kernel ELF with **no other language and no external
> crates**.

## Two build paths

| Path | What it is | Command |
|---|---|---|
| **A — native** | The from-scratch Rust `no_std` i386 OS in this repo. | `make a` / `python3 tools/build.py` |
| **B — Linux** | Real CachyOS/torvalds **x86_64 + x86** kernel + the Windows-11-style UI, fonts, wallpaper and app set as a **Linux userspace shell**. One combined entry point. | `make b` / `sh tools/build_linux.sh` |

Option B is first-class: `tools/build_linux.sh` fetches a real kernel tree,
builds it out-of-tree with clang/LLVM for both arches, then builds and stages
the Rust shell (`linux/goose-shell/`) into each rootfs. The old
`tools/build_linux_appliance.sh` and `tools/build_linux_combined.sh` now
delegate to it. Full details: [`docs/OPTION_B.md`](docs/OPTION_B.md).

> `.exe` on Option B means **Wine** on Linux; the Linux kernel does not run PE
> binaries. See [`docs/OPTION_B.md`](docs/OPTION_B.md) for scope.

### Option B: build + run the UI in a VM

Build the bootable UI image on a **Linux x86_64** host/container (on macOS use
the Docker wrapper — the macOS toolchain cannot build the kernel):

```sh
sh tools/build_linux.sh --archs x86_64 --iso       # Linux host
sh tools/build_linux_docker.sh --archs x86_64 --iso # macOS / Docker
sh tools/build_linux_docker.sh --archs "x86_64 x86" --iso  # both ISOs
```

> Needs ~10 GB free disk (kernel source + build output). The Docker wrapper
> stops early if there is not enough space.
>
> The Linux image runs in as little as **96 MB RAM**:
> `MEM=96 sh tools/run_linux_qemu.sh` (verified in QEMU).

Then boot it with the Windows-11 shell as the first thing on screen:

```sh
sh tools/run_linux_qemu.sh                  # QEMU, graphical window
sh tools/run_linux_vbox.sh                  # VirtualBox, graphical window
ARCH=x86 sh tools/run_linux_qemu.sh         # i386 ISO
```

The kernel config fragment `tools/linux_ui.config` guarantees `/dev/fb0` and
evdev input for QEMU (`-vga std`), VirtualBox (VMSVGA) and VMware; the ISO
`/init` execs `goose-shell --fb`, which draws the taskbar, Start menu, windows
and all 55 apps. VirtualBox cannot run x86 guests on Apple Silicon — use QEMU
there. Full walkthrough, manual commands and troubleshooting:
[`docs/OPTION_B.md`](docs/OPTION_B.md).

## Requirements set

| Requirement | Status |
|---|---|
| **Languages** | **Rust** kernel, **Goose** language modules (compiled to C), **C** shim/modules, **C++** modules, **32-bit x86 assembly** (boot/cursor), and **C#** app sources (`apps/csharp/`). |
| **engine: Goose** | `goose` engine subsystem (`src/goose/`): render / audio / input + Goose-language module. `engine = "Goose"`. |
| **Support any RAM size** | Multiboot memory-map parsing, bitmap physical-frame allocator, identity-mapped 4 GiB paging (4 MiB pages), 2 MiB static heap **plus a dynamic heap reserved from detected RAM**. Boots from small QEMU RAM sizes (24 MB+, verified) through `-m 2G+`; tiny RAM auto-scales the logical render size; extra RAM enables dirty-rect framebuffer present. |
| **Operating system** | Interrupts (GDT+IDT+8259 PIC), PIT timer, PS/2 keyboard, **PS/2 mouse + virtio absolute tablet**, serial console, PCI enumeration, **sound**, **Wi-Fi**, networking, software renderer. |
| **Sound** | PC speaker (PIT ch2) + **Intel AC97** (DMA, 16-bit stereo, 48 kHz). Verified producing non-silent WAV. |
| **UI** | **macOS-style start menu + dock** + start button, **liquid glass** (+ Metro), software-rendered; PS/2 mouse / virtio-tablet + **xdos-main 11×16 arrow cursor**, hover, app launch hooks. Goose-language layout. |
| **Tweening** | `goose::tween` engine; **macOS + Windows 7** smoothing: start-menu **spring scale + fade + slide**, button hover-lift/scale, **press squash + spring release**, macOS dock **magnification**, per-item tween, dt-driven at 240 FPS target. |
| **Button sound** | click sound on start button / dock / start-menu items + app launch. |
| **240 FPS target** | PIT 1 kHz, 4 ms pacing; cached scene (no redraw when idle), cached wallpaper blur, live hardware cursor, bulk present, optional shadow dirty-rect present. **Measured 250 FPS** in headless QEMU TCG at 1280×720; FPS + scene-redraw count printed to serial. |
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
python3 tools/build.py            # engine=Goose; boot RAM chosen at run time
# ENGINE=Goose TARGET_RAM=100M python3 tools/build.py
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

# recommended launcher (1280x720, resizable, absolute tablet, hidden host cursor)
./tools/run.sh
DPI=1.5 ./tools/run.sh
VGA=virtio ./tools/run.sh
MEM=2G ./tools/run.sh          # bigger RAM -> dirty-rect framebuffer cache

# macOS 27.2 / M3 Apple Silicon: qemu-system-i386 is TCG-only (no HVF).
# QEMU 11.1.3 is well past the QEMU#1301 fix; the absolute virtio-tablet avoids
# the relative/ADB mouse warp described there. `show-cursor=off` leaves only
# the guest's own C++ cursor visible.
TABLET=none ./tools/run.sh     # PS/2 relative fallback (not recommended)
TABLET=usb ./tools/run.sh      # UHCI usb-tablet (guest has a USB HID driver)
TABLET=xhci ./tools/run.sh     # qemu-xhci + usb-tablet

# Fixed tablet offset (guest never mixes relative/absolute deltas):
TABLET_DX=8 TABLET_DY=-4 ./tools/run.sh
```

VirtualBox (native path A, Intel/AMD host): create a 32-bit Linux VM and attach
`vibecoded-os-rust-i386.iso` as the DVD, then boot it:

```bash
VBoxManage createvm --name GooseOS-Native --ostype Linux26 --register
VBoxManage modifyvm GooseOS-Native --memory 512 --vram 64 \
    --graphicscontroller vmsvga --mouse usbtablet --usb on --boot1 dvd
VBoxManage storagectl GooseOS-Native --name SATA --add sata \
    --controller IntelAhci --bootable on
VBoxManage storageattach GooseOS-Native --storagectl SATA --port 0 --device 0 \
    --type dvddrive --medium vibecoded-os-rust-i386.iso
VBoxManage startvm GooseOS-Native --type gui
```

For the Option B Linux image in VirtualBox/QEMU, use `tools/run_linux_vbox.sh`
and `tools/run_linux_qemu.sh` (see [Two build paths](#two-build-paths)).

Serial (COM1) logs memory, PCI, sound, networking, framebuffer, and key presses.
Test sound capture: `-audiodev wav,id=a0,path=sound.wav`. The kernel plays a
440 Hz beep + 523 Hz tone at boot.

## Layout

```
src/main.rs        kernel entry, init order, Goose main loop
src/boot (../boot/boot.S)  Multiboot header + protected-mode entry (asm)
src/gdt.rs idt.rs pic.rs pit.rs keyboard.rs mouse.rs   CPU + interrupts + PS/2
src/font.rs fonts_generated.rs ui.rs apps.rs  Product Sans/Marlett atlas + macOS UI + apps
src/goose/tween.rs             tweening engine (easings, spring, bounce)
src/goose/dock.goose gen/dock.c src/goose_shim.c goose-shim/   Goose-language -> C + shim
src/goose_lang.rs build.rs     Goose-language bindings + Cargo C linking
src/goose/         Goose engine (render/audio/input)
src/memory.rs      Multiboot mmap, bitmap frames, any RAM size, static+dynamic heap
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

Built + booted in QEMU i386 at `-m 100M` and `-m 512M`. Serial output confirms:
GDT/IDT/PIC/PIT, usable RAM 99 MB / 511 MB with a matching dynamic heap,
frame allocator, paging, heap `Vec`, PCI list, sound backend, **e1000 TX/RX +
ARP reply from QEMU slirp (10.0.2.2)**, interrupts, 1280×720 rendering.
At 100 MB the idle loop measures **250 FPS with 0 scene redraws**; at 512 MB
the renderer selects cache level 2 (shadow dirty-rect present). Sound captured
to WAV (non-silent). Cursor verified by screendump: exact xdos 11×16 arrow at
DPI 1, nearest-neighbour scaled at DPI 1.5, and pointer moves leave no trail.

## Honest scope notes (not fake "anything")

* **Wi-Fi**: QEMU has no emulated Wi-Fi NIC and real 802.11 needs per-chipset
  firmware + full MAC/PHY; we ship detection + a `WifiOps` driver trait +
  frame model, not a tested association. Wired e1000 networking **is** working.
* **Sound**: PC speaker + AC97 verified; Intel HDA / USB-audio not implemented.
* **RAM**: kernel + heaps + framebuffer fit comfortably in 100 MiB (~99 MiB
  usable at `-m 100M`), but the OS is not capped there: 512 MiB was verified
  and the renderer automatically uses a bigger cache profile.
* **Cursor**: exact **xdos-main `arrow:` bitmap / `cursor:` renderer** ported to C++
  (`src/asm/cursor.s`, 11×16, `X` white / `o` black / `.` transparent), drawn
  live into the hardware framebuffer with scene restore. PS/2 fallback and
  virtio absolute tablet both feed it. No host cursor (`show-cursor=off`).
* **GUI apps** are in-kernel windows (not a userspace process model): Terminal, Files, local-only Browser, Sound, Network, Settings, Calculator, Notes, Paint, System Monitor, About, Shut Down. No filesystem-on-disk, no userspace/syscalls, no SMP yet.
* The original spring-animated liquid-glass UI is preserved via Goose render.


Programs:

Gemini AI

OpenCode


based-ish on:
https://github.com/eklavya-raj/xdos
https://github.com/torvalds/linux
CachyOS

## 240 FPS target + resizable, 1280x720 default

* **Any RAM size**: `-m 100M` (minimum design target) through `-m 2G+` work.
  `memory::init` reserves a dynamic bump heap from the largest detected RAM
  range. `render::set_cache_policy` picks a profile from detected RAM:
  `>=64 MB` = cached scene + live cursor; `>=192 MB` also keeps a shadow frame
  and writes only changed pixels/rows to the MMIO framebuffer. This is the
  concrete meaning of "bigger RAM = faster" here.
* **240 FPS pacing**: PIT runs at **1 kHz**; the loop paces to **4 ms**.
  Idle frames do **no UI redraw** at all — only the arrow is restored/drawn in
  the hardware framebuffer. Full scene redraws happen only when `ui::scene_state`
  changes (hover, tween, window, DPI, resolution, spring button).
* **Measured**: **250 FPS** at 1280×720 under QEMU TCG, with **0 scene redraws**
  once idle. The serial log prints FPS and redraw count every second.
* **Default 1280x720**: GRUB ISO requests `1280x720x32`; the renderer reads the
  actual framebuffer geometry (`width/height/pitch`) and separates logical
  render size from hardware pitch.
* **Resizable**: `goose::render::set_resolution(w,h)` at runtime; any size;
  pitch-aware `present` / `present_rect` with a fast bulk 1:1 path and
  nearest-neighbour scaling. No per-frame allocation (cached gradient/blur,
  reused scratch, stable heap use).

## QEMU resizable window + DPI + no lag

* **Tiny Core Linux base mode**: `BASE=tinycore ./tools/run.sh` boots a real Tiny Core Linux ISO (fetch with `./tools/fetch_tinycore.sh`); the default mode remains this Rust/Goose OS. The filesystem now includes a Tiny Core-style `/tce`, `/tce/optional`, and `/tce/ondemand` extension store.
* **Resizable QEMU window**: `tools/run.sh` launches QEMU with
  `-display cocoa,zoom-to-fit=on,show-cursor=off` on macOS (gtk/sdl add
  `window-close=on`). The guest draws the only visible cursor.
* **Absolute pointer (no drift)**: `-device virtio-tablet-pci` is the default;
  the guest has a minimal virtio-input driver (`src/virtio_input.rs`) that polls
  events and feeds `mouse::set_absolute()`. `TABLET=usb` (`-usb -device
  usb-tablet`, UHCI) and `TABLET=xhci` (`-device qemu-xhci -device usb-tablet`)
  are also available. The guest starts on PS/2 (so the mouse always works) and
  switches **permanently** to absolute mode on the first real tablet event —
  no mixing of relative deltas and absolute coordinates after that (mixing
  causes drift). `TABLET=none ./tools/run.sh` is the pure PS/2 fallback if a
  QEMU/virtio bug appears (e.g. `Invalid size for indirect buffer table`).
  See [QEMU#1301](https://gitlab.com/qemu-project/qemu/-/work_items/1301#note_1188690248).
* **Fixed offset**: GTK uses `zoom-to-fit=off` so host scaling can't desync
  tablet coords from window pixels; `TABLET_DX`/`TABLET_DY` pass `tsx=`/`tsy=`
  calibration offsets (render pixels) to the guest, applied in `set_absolute`.
* **DPI**: `render::set_dpi(scale)` / `dpi()`; render at `hardware/dpi`, scale
  on present; `render::auto_dpi()` snaps 1.0/1.5/2.0; `dpi=N` kernel cmdline.
  The xdos cursor is nearest-neighbour scaled to the hardware framebuffer.
* `tools/run.sh [iso]`, `DPI=`, `RES=`, `MEM=`, `VGA=`, `TABLET=`, `AUDIODEV=`.

## Fonts
- **Product Sans** (`product-sans/`: Regular/Bold/Italic/Bold Italic TTF) + **Marlett** (`marlett.ttf`, Windows symbol font).
- `no_std` can't parse TTF, so `tools/gen_fonts.py` (Pillow) **pre-rasterizes tightly cropped glyphs -> bitmap atlas** `src/fonts_generated.rs` at build. Four real pixel sizes (**11/14/18/24**), each glyph with ink box + bearings + advance; MSB-first byte packing fixes the old out-of-range-shift garbling. `src/font.rs` exposes `TextSize::{Small,Body,Title,Display}`, `FontFace::{ProductSans,ProductSansBold,ProductSansItalic,ProductSansBoldItalic,Marlett}`, `draw_str`, `draw_str_centered`, `draw_str_right`, `str_width`, `draw_marlett`. UI text is positioned by its **first visible pixel**, so sizes/baselines/alignment are consistent. **Marlett** is still used for the window-close glyph.

## Apps + icons
- The dock/start menu launches **37 in-kernel apps** (see `src/apps.rs::AppKind`). Interactive ones include **Calculator** (click keys), **Notes** (NEXT pages), **Paint** (drag + palette), **System Monitor** (heap/cache/render stats), **Piano**, **Dice/Coin Flip**, **Calendar**, **Stopwatch** and **Games**. The Option B Linux shell carries that catalog plus five Linux-only extras (**Snake**, **Mines**, **Mail**, **Camera**, **Music**, **2048**, **Pong**, **Memory**, **Gallery**, **World Clock**, **Stocks**, **Tetris**, **Breakout**, **Whack**, **Typing**, **Puzzle 15**, **Simon**, **Metronome**) for 55 apps (`linux/goose-shell`), verifiable with `--all-apps`.
- Dock/menu icons are **12×12 hand-authored pixel art** with per-app colors (`src/ui.rs: icon_art`), nearest-neighbour scaled so they stay crisp. Windows use **two soft translucent shadow passes**, a top sheen, a separator line and an app-colored accent dot instead of the old hard black box.

## Python + rewrite
- **Python support**: `src/python.rs` minimal `no_std` Python-subset interpreter (NOT CPython): print (multi-arg), int/str/bool, arithmetic+comparisons+and/or/not, assignment, if/elif/else, while, `for x in range(n)`, `def`/`return` recursion, `#` comments, `len()`. `.py`, `goose_python_run`. Bundled Python app verified. 
- Cursor/mouse/font/PE/FS/C++/C/asm rewritten. 
