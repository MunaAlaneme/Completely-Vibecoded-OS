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

The UI is the same 37-app Windows-11-style shell used by the native build:
taskbar + Start, rounded windows, min/max/close, drag/resize/snap, clock/date,
scrollbars, bitmap Product Sans text and the Blue Bliss wallpaper.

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
| `surface.rs` | clipped software surface, rounded rects, glass, blend |
| `font.rs` + `font_generated.rs` | transferred Product Sans AA bitmap atlas (11/14/18/26) |
| `wallpaper.rs` + `wallpaper_data.rs` | transferred Blue Bliss 256×144, bilinear scaled |
| `ui.rs` / `ui_draw.rs` | window manager, taskbar, start menu, z-order, drag/resize |
| `app_*.rs` | 37 app surfaces + shared layout/hit-testing |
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

Open every one of the 37 catalog apps (cascaded) to verify the full set:

```sh
cargo run --release -- --width 1920 --height 1080 --all-apps \
    --ppm /tmp/goose-all.ppm --frames 2
```

## What is real vs. staged

**Real / working now**

* One combined build entry point; real kernel source fetch + validation.
* Out-of-tree LLVM kernel build for x86_64 and i386, module staging.
* The Windows-11-style shell compiles and renders headless (verified
  1920×1080 PPM: blue-bliss wallpaper, taskbar, windows, cursor).
* Framebuffer + evdev paths on Linux; systemd/BusyBox autostart units staged.
* QEMU/VirtualBox runners and a UI kernel-config fragment (`linux_ui.config`)
  that guarantees `/dev/fb0` + evdev on QEMU/VBox/VMware virtual displays.

**Still to add for a full distro**

* Buildroot/Yocto rootfs with a real init, Mesa/Wayland or X11, audio.
* `.exe` via **Wine** (add the package; the kernel does not run PE binaries).
* Ladybird/LibreOffice (4 GB+ image).
* GRUB UEFI+BIOS installer and hybrid ISO.

**Not claimed**

* This is not an NT kernel; Win32/UWP parity is out of scope. `.exe` support
  means Wine on Linux.
* ARM64 is not part of the Option B path; it is x86_64 + x86 only.
