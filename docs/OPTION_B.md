# Option B: Linux + the Goose Windows-11-style shell

Option B is the **combined Linux path**. Instead of moving the Rust kernel to a
new boot stack, it keeps the Windows-11 UI, fonts, wallpaper, and app set as a
Linux **userspace** shell, running on a real CachyOS/torvalds x86_64 + x86
kernel. There is now a single entry point for the whole thing.

```
tools/build_linux.sh   ← one combined build path
  ├── tools/get_linux_source.sh      fetch a real kernel tree
  ├── tools/build_linux_kernel.sh    out-of-tree kernel + modules (per arch)
  └── linux/goose-shell/             Windows-11-style shell (Rust, std)
```

The old scripts are compatibility wrappers around this entry point:

| Old script | Now |
|---|---|
| `tools/build_linux_appliance.sh` | `build_linux.sh --kernel-only --archs $ARCH` |
| `tools/build_linux_combined.sh`  | `build_linux.sh --archs "$ARCHS"` |

## Why the old build failed

`CachyOS/linux-cachyos` is only a **PKGBUILD packaging repo**. It has no
`Makefile`, `Kconfig`, or `arch/x86`, so:

```
make: *** No rule to make target 'defconfig'.  Stop.
```

Use a **real kernel tree** instead. `tools/get_linux_source.sh` downloads:

* `cachyos` — `CachyOS/linux` GitHub **releases** (full tree + patches), or
* `torvalds` — `torvalds/linux` `master`/tag.

## Quick start

```sh
# 0. See what is missing first
sh tools/build_linux.sh --check

# 1. One command: fetch + x86_64 + x86 + shell + rootfs staging
sh tools/build_linux.sh

# Or with an existing kernel tree
LINUX_DIR=$PWD/linux-src-cachyos sh tools/build_linux.sh

# macOS: build the kernel + ISO in an x86_64 Linux container
sh tools/build_linux.sh --docker --archs x86_64 --iso

# Just fetch kernel source
sh tools/build_linux.sh --fetch-only

# One architecture
sh tools/build_linux.sh --archs x86_64

# Shell only (builds natively on macOS for headless verification)
sh tools/build_linux.sh --shell-only

# Also attempt a bootable ISO (needs busybox-static, grub, xorriso)
sh tools/build_linux.sh --iso

# Repackage the ISO from an existing kernel + staged shell (no rebuild)
sh tools/build_linux.sh --iso-only --archs x86_64
```

Make targets:

```sh
make b            # both arches + shell
make b-check      # prerequisites
make b-fetch      # CachyOS kernel source
make b-shell      # linux/goose-shell
make b-x86_64     # x86_64 only
make b-x86        # i386 only
make b-iso        # best-effort ISO (both arches unless ARCHS=... is set)
make b-run        # boot the x86_64 ISO in QEMU
make b-run-x86    # boot the i386 ISO in QEMU
make b-vbox       # boot the x86_64 ISO in VirtualBox
make b-vbox-x86   # boot the i386 ISO in VirtualBox
```

## Build a bootable UI image

This is the image QEMU and VirtualBox boot. It contains the kernel, a BusyBox
initramfs, and `goose-shell` as `/init`, so the Windows-11 UI is the first thing
that appears.

```sh
# On a Linux x86_64 host/container:
sh tools/build_linux.sh --check
sh tools/build_linux.sh --archs x86_64 --iso

# result:
out-linux-x86_64/goose-linux-x86_64.iso
```

Both ISOs (64-bit and 32-bit) in one run:

```sh
sh tools/build_linux.sh --archs "x86_64 x86" --iso
# or on macOS via the container:
sh tools/build_linux_docker.sh --archs "x86_64 x86" --iso
```

> **Disk space:** the kernel source is ~1.5 GB and an out-of-tree build plus
> modules and ISO needs several GB more. Allow **~10 GB free** for both
> arches. The Docker wrapper refuses to start below 8 GB free
> (`NEED_GB=N` overrides) so a half-finished build cannot destroy a fetched
> source tree.

The appliance kernel is **module-free** (`CONFIG_MODULES` off): everything the
shell needs is built in, the initramfs loads no modules, and the i386 link
avoids third-party module helper symbols. The 32-bit ISO uses a 32-bit
BusyBox and a statically linked `i686` shell; the Docker wrapper installs the
`i686-unknown-linux-gnu` Rust target and 32-bit libc automatically.

For 32-bit:

```sh
rustup target add i686-unknown-linux-gnu
sudo apt install gcc-multilib libc6-dev-i386     # 32-bit static link
BUSYBOX_X86=/usr/bin/busybox32 sh tools/build_linux.sh --archs x86 --iso
```

> **The ISO step must run on Linux.** It needs a *Linux* static `busybox`
> (`busybox-static` on Debian/Ubuntu) and `grub-mkrescue` + `xorriso`.
> A Homebrew `busybox` on macOS is a macOS binary and cannot be used in a Linux
> initramfs. On Apple Silicon, build the ISO in a Linux VM/container and copy it
> out, then run it with QEMU.

Debian/Ubuntu packages:

```sh
sudo apt install build-essential clang lld llvm flex bison bc libelf-dev \
    libssl-dev cpio gzip busybox-static grub-pc-bin grub-efi-amd64-bin \
    xorriso qemu-system-x86 virtualbox
```

### Building on macOS via Docker

macOS **cannot build this kernel directly**. The kernel's host tools need
glibc's `elf.h` and GNU `ld.lld`; the macOS toolchain provides `ld64.lld`, so
the build eventually fails with:

```text
fatal error: 'elf.h' file not found
ld64.lld: error: unknown argument '--fatal-warnings'
```

Use the container wrapper (Docker Desktop or OrbStack), then run the ISO with
the native macOS QEMU:

```sh
sh tools/build_linux_docker.sh --archs x86_64 --iso
# equivalent:
sh tools/build_linux.sh --docker --archs x86_64 --iso
# or:
make b-docker
```

It runs `ubuntu:24.04` as `linux/amd64`, installs clang/LLVM/GNU make/GRUB/
BusyBox/Rust, and builds into the same `out-linux-x86_64/` paths. On Apple
Silicon the kernel build runs under x86 emulation, so the first build is slow
(often 30–90 minutes); later builds reuse the Cargo/rustup volumes.

> **Why the source lives in a Docker volume:** macOS APFS is case-insensitive
> by default, and the kernel tree contains files that differ only by case
> (`xt_TCPMSS.c` vs `xt_tcpmss.c`, ...). Extracted on APFS they overwrite each
> other and the build dies with `No rule to make target
> 'net/netfilter/xt_TCPMSS.o'`. The wrapper keeps the kernel source and build
> output in the `goose-linux-work` volume (ext4, case-sensitive) and copies
> only `bzImage-*`, `*.iso` and the shell binary back to the checkout. On a
> Linux host with a case-sensitive filesystem this is not needed.

`CLEAN=1` wipes `out-linux-*` first; the wrapper already removes stale `kbuild`
directories created by a failed macOS build. Artifacts are chowned back to your
host user after the container exits.

## Run in QEMU (UI window)

```sh
# x86_64, graphical window, USB tablet mouse, serial log in the terminal
sh tools/run_linux_qemu.sh

# i386
ARCH=x86 sh tools/run_linux_qemu.sh

# 1920x1080-friendly defaults; override anything:
MEM=4096 VGA=std TABLET=usb sh tools/run_linux_qemu.sh
sh tools/run_linux_qemu.sh --headless          # no window, serial only
sh tools/run_linux_qemu.sh out-linux-x86_64/goose-linux-x86_64.iso
```

Manual equivalent:

```sh
qemu-system-x86_64 \
    -m 2048 -vga std -boot d -no-reboot \
    -device qemu-xhci -device usb-tablet \
    -serial stdio \
    -cdrom out-linux-x86_64/goose-linux-x86_64.iso
```

* Linux + KVM: `ACCEL=kvm` (autodetected).
* Intel macOS: `ACCEL=hvf` (autodetected).
* Apple Silicon: x86 guests run under TCG (works, slower); the script warns.
* `UEFI=1` uses OVMF instead of BIOS when available.

## Run in VirtualBox (UI window)

```sh
# x86_64: creates the VM if needed, attaches the ISO, starts the GUI
sh tools/run_linux_vbox.sh

# i386
ARCH=x86 sh tools/run_linux_vbox.sh

# rebuild the VM from scratch after changing kernel/ISO
RECREATE=1 sh tools/run_linux_vbox.sh
```

The script sets **VMSVGA / 128 MB VRAM / USB tablet**, which is the combination
that gives a clean 1920×1080 framebuffer and pointer. Manual equivalent:

```sh
VBoxManage createvm --name GooseOS --ostype Linux26_64 --register
VBoxManage modifyvm GooseOS --memory 2048 --vram 128 \
    --graphicscontroller vmsvga --mouse usbtablet \
    --usb on --usbxhci on --boot1 dvd
VBoxManage storagectl GooseOS --name SATA --add sata \
    --controller IntelAhci --bootable on
VBoxManage storageattach GooseOS --storagectl SATA --port 0 --device 0 \
    --type dvddrive --medium out-linux-x86_64/goose-linux-x86_64.iso
VBoxManage startvm GooseOS --type gui
```

> **Apple Silicon + VirtualBox:** VirtualBox cannot virtualize x86/x86_64
> guests on ARM Macs. Use QEMU there (`tools/run_linux_qemu.sh`) or run
> VirtualBox on an Intel/AMD host. The script stops with this message unless
> `FORCE=1` is set.

## How the UI is added to the image

Three pieces work together:

1. **Kernel config fragment** — `tools/linux_ui.config` is merged into
   `defconfig` by `tools/build_linux_kernel.sh`. It guarantees:
   * a framebuffer at `/dev/fb0` (`DRM_BOCHS`, `DRM_VBOXVIDEO`, `DRM_VMWGFX`,
     `DRM_SIMPLEDRM`, `FB_VESA`, `FB_EFI`),
   * evdev keyboard/mouse (`INPUT_EVDEV`, `KEYBOARD_ATKBD`, `MOUSE_PS2`,
     USB HID + XHCI/EHCI),
   * initramfs + devtmpfs (`DEVTMPFS_MOUNT`).
2. **Userspace shell staging** — `tools/build_linux.sh` builds
   `linux/goose-shell` and copies it to `rootfs/usr/bin/goose-shell`, plus
   systemd and BusyBox/SysV autostart units.
3. **ISO init** — the generated `/init` mounts `proc`, `sysfs`, `devtmpfs` and
   then `exec`s `goose-shell --fb`. The shell probes the framebuffer size,
   draws the Blue Bliss desktop, taskbar, Start menu and windows, and reads
   `/dev/input/event*` for the mouse and keyboard.

The UI is the Windows-11-style shell used by the native build (37 apps) plus
eighteen Linux-only apps (Snake, Mines, Mail, Camera, Music, 2048, Pong,
Memory, Gallery, World Clock, Stocks, Tetris, Breakout, Whack, Typing, Puzzle 15, Simon, Metronome) for 55 total.
It has a glass taskbar and Start menu, rounded windows with min/max/close,
drag/resize/snap, clock/date, scrollbars, bitmap Product Sans text and the
Blue Bliss wallpaper, plus startup, lock, shutdown and restart screens.

Presentation is incremental: the shell only redraws when something changes
(idle frames cost nothing), pointer motion repaints just the affected regions
(old/new cursor, hovered taskbar/menu/window), and the framebuffer presenter
compares each row with the previous frame and writes only changed rows to
`/dev/fb0`. The glass blur uses running sums (O(area) instead of
O(area × radius)). The loop targets **120 FPS** and stays responsive in VMs
where full-frame writes are slow.

The QEMU window is freely resizable: the display uses `zoom-to-fit` (cocoa on
macOS, GTK on Linux), and the shell re-probes the framebuffer size at runtime,
resizing its surfaces if the guest resolution changes (e.g. VirtualBox
autofit). Boot is silent (`quiet loglevel=0`, no GRUB menu delay), so no
kernel log lines flicker before the shell appears; a verbose GRUB entry is
kept for debugging.

Sound, Wi-Fi and `.exe` support:

| Feature | How |
|---|---|
| **Sound** | Kernel `SND_PCM_OSS` + Intel HDA/AC'97; the shell writes 16-bit stereo PCM to `/dev/dsp` on a background thread (Piano notes, unlock chime). |
| **Wi-Fi** | Optional kernel fragment `tools/linux_wifi.config` (`WIFI=1`); Network app lists interfaces with MAC, operstate, Wi-Fi detection and signal (`/proc/net/wireless`). QEMU/VBox don't emulate Wi-Fi; real adapters need firmware in the rootfs. |
| **`.exe`** | Terminal runs real commands in `/bin/sh`; `.exe` targets go through Wine when installed. Kernel has `BINFMT_MISC` (+ `/init` registers Wine if present). |

### If a VM shows a black screen

1. Run QEMU with the serial log (`sh tools/run_linux_qemu.sh`, default) and
   look for `[goose-shell] framebuffer WxH Bbpp`. If you see
   `no framebuffer: ...`, the kernel config fragment was not applied — rebuild
   the kernel (`sh tools/build_linux.sh --archs x86_64 --iso`).
2. Make sure the VM uses a VGA-compatible adapter: QEMU `-vga std`,
   VirtualBox `--graphicscontroller vmsvga` (or `vboxsvga`).
3. For 32-bit, the initramfs needs a 32-bit busybox and the shell must be built
   for `i686-unknown-linux-gnu`; check `file out-linux-x86/rootfs/usr/bin/goose-shell`.

## Requirements

* **A Linux x86_64 host/container** for the kernel + ISO (QEMU itself can then
  run the resulting ISO on macOS). macOS can build and verify the shell
  headlessly, but a macOS `busybox` cannot be used in a Linux initramfs.
* **GNU make >= 3.82** (macOS ships 3.81 — `brew install make`, then
  `GMAKE=gmake`; the script auto-detects `gmake`).
* **clang/LLVM** (`LLVM=1`): `clang ld.lld llvm-ar llvm-nm llvm-objcopy
  llvm-strip`.
* `flex bison bc cpio gzip`, `elfutils/libelf`, OpenSSL headers.
* **Rust + Cargo** for the shell.
* For the final installer: Buildroot/Yocto rootfs, GRUB UEFI+BIOS, xorriso.

## Outputs

```
out-linux-x86_64/
  bzImage-x86_64
  goose-linux-x86_64.iso      bootable UI image (with --iso)
  kbuild/                     out-of-tree kernel build
  rootfs/
    usr/bin/goose-shell       Windows-11-style shell
    usr/bin/goose-session
    etc/systemd/system/goose-shell.service
    etc/init.d/S99goose       BusyBox/SysV hook
out-linux-x86/
  ... same, 32-bit ...
```

The kernel build never pollutes the source tree (`O=out-linux-<arch>/kbuild`).

## The userspace shell

`linux/goose-shell/` is a dependency-free Rust `std` program:

| Module | Role |
|---|---|
| `surface.rs` | clipped software surface, rounded rects, backdrop blur, liquid glass, shadows |
| `font.rs` + `font_generated.rs` | transferred Product Sans AA bitmap atlas (11/14/18/26) |
| `wallpaper.rs` + `wallpaper_data.rs` | transferred Blue Bliss 256×144, bilinear scaled |
| `ui.rs` / `ui_draw.rs` | window manager, boot/lock/power phases, glass taskbar + Start, z-order, drag/resize |
| `app_*.rs` | 55 app surfaces + shared layout/hit-testing |
| `fb.rs` | `/dev/fb0` presenter (16/32 bpp) + headless PPM |
| `input.rs` | evdev keyboard/mouse/wheel → shell events |
| `main.rs` | CLI, ~240 FPS loop, demo mode |

It renders at native framebuffer size (1920×1080 or 1280×720) or writes a PPM
headlessly:

```sh
cd linux/goose-shell
cargo run --release -- --width 1920 --height 1080 --demo \
    --ppm /tmp/goose.ppm --frames 3
```

Open every one of the 42 catalog apps (cascaded) to verify the full set:

```sh
cargo run --release -- --width 1920 --height 1080 --all-apps \
    --ppm /tmp/goose-all.ppm --frames 2
```

Render the startup, lock, desktop and power screens headlessly:

```sh
for s in boot lock desktop shutdown restart; do
  cargo run --release -- --width 1920 --height 1080 --frames 2 \
      --screen "$s" --ppm "/tmp/goose-$s.ppm"
done
```

Open one app by title prefix, or advance a screen's animation:

```sh
cargo run --release -- --app snake --frames 2 --ppm /tmp/snake.ppm
cargo run --release -- --app mail  --frames 2 --ppm /tmp/mail.ppm
cargo run --release -- --screen boot --phase-t 1.5 --frames 2 --ppm /tmp/boot.ppm
```

CLI summary: `--width --height --ppm --fb --no-fb --frames --bench --demo
--all-apps --menu --app NAME --screen S --phase-t SECS`.

The desktop and Start menu use real backdrop blur (`Surface::liquid_glass`),
a floating dock-style taskbar, a 42-app Start menu, and Windows-11 caption
buttons. The lock screen shows a scaled clock; the startup screen has a spinner
and progress bar; Restart/Shut down animate a spinner card before returning to
the boot screen.

## What is real vs. staged

**Real / working now**

* One combined build entry point; real kernel source fetch + validation.
* Out-of-tree LLVM kernel build for x86_64 and i386, module staging.
* The Windows-11-style shell compiles and renders headless (verified
  1920×1080 PPM: blue-bliss wallpaper, taskbar, windows, cursor).
* Startup, lock, shutdown and restart screens (spinner, progress bar, scaled
  lock clock, glass power card) plus a liquid-glass taskbar and Start menu. All
  five screens render headless at 1920×1080 and 1280×720.
* Framebuffer + evdev paths on Linux; systemd/BusyBox autostart units staged.
* QEMU/VirtualBox runners and a UI kernel-config fragment (`linux_ui.config`)
  that guarantees `/dev/fb0` + evdev on QEMU/VBox/VMware virtual displays.
* Both bootable ISOs built and verified booting in QEMU on macOS
  (`goose-linux-x86_64.iso`, `goose-linux-x86.iso`): the Windows-11-style
  shell comes up on the framebuffer with the glass Start menu and 55 apps.
  `tools/qemu_shot.sh` captures the running VM screen headlessly via QMP.
* Runs with as little as **96 MB RAM** (verified in QEMU: desktop and Start
  menu fully usable). The native Goose OS path keeps its ~100 MB target:
  `MEM=96 sh tools/run_linux_qemu.sh`.
* Responsive presentation: the shell skips draw/present when nothing changed,
  and the framebuffer presenter writes only changed rows to `/dev/fb0`.

**Still to add for a full distro**

* Buildroot/Yocto rootfs with a real init, Mesa/Wayland or X11, audio.
* `.exe` via **Wine** (add the package; the kernel does not run PE binaries).
* Ladybird/LibreOffice (4 GB+ image).
* GRUB UEFI+BIOS installer and hybrid ISO.

**Not claimed**

* This is not an NT kernel; Win32/UWP parity is out of scope. `.exe` support
  means Wine on Linux.
* ARM64 is not part of the Option B path; it is x86_64 + x86 only.
