# CachyOS source + Goose OS

This project **already uses real CachyOS Linux source releases**, not the `linux-cachyos` PKGBUILD-only repository. Option B uses `KIND=cachyos`, which calls `tools/get_linux_source.sh cachyos`; it downloads full kernel source + CachyOS patches, then applies `tools/linux_ui.config`, optional `tools/linux_wifi.config`, and this project’s renderer/apps. `KIND=torvalds` remains available for upstream Linux.

```sh
ARCHS=all KIND=cachyos WIFI=1 sh tools/build_linux_docker.sh
```

## What is included
- CachyOS-patched Linux kernel source, x86 + x64 ISOs.
- Goose Windows-11 + liquid-glass userspace shell + apps.
- LLVM (`LLVM=1` internally), out-of-tree kernel builds, GNU make ≥3.82.
- Storage, networking, Wi-Fi optional, sound, framebuffer, evdev, serial, Wine `.exe`, `.goose`.
- CachyOS tag/source controls: `CACHYOS_TAG`, `LINUX_TARBALL`, `FORCE`, `CURL_FLAGS`, `GITHUB_TOKEN`.
- `DEFCONFIG` can select `cachyos_defconfig` **if the fetched CachyOS tree ships it**; default is `defconfig` + Goose fragments.

```sh
DEFCONFIG=cachyos_defconfig sh tools/build_linux_docker.sh ...
```

## Not “everything from CachyOS”
This is a **minimal Goose appliance**, not a full CachyOS desktop distro. It does not inherit CachyOS’s pacman repo apps, Hyprland/GNOME/KDE, installer, dotfiles, `scx` schedulers, AUR packages, shell customizations, audio/desktop session stack, package management, themes, or full distribution system services. Nor can `ARCHS=all` include ARM; supported outputs are **x86 + x64**.

To mix more CachyOS components, add packages/services/firmware/dotfiles explicitly to `tools/build_linux.sh`, or boot a full CachyOS installation and run Goose as a userspace app. Kernel-specific CachyOS patches in the fetched source remain available, but `defconfig` + Goose minimal config does not equal CachyOS’s full distribution kernel config; use `DEFCONFIG=cachyos_defconfig` when shipped or merge CachyOS Kconfig fragments yourself.
