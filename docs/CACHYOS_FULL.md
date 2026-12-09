# Full CachyOS + Goose OS mixing

The `ARCHS=all WIFI=1 KIND=cachyos sh tools/build_linux_docker.sh` Option B ISO is a **minimal Goose appliance**. It uses CachyOS-patched Linux source but not CachyOS’s full pacman apps/desktop/session image.

## On an existing CachyOS/Arch Linux system
Run on **CachyOS** (preferred), not inside Goose OS. On vanilla Arch, first add official CachyOS repositories + keys; this script does not guess repo key/mirror setup.

```sh
# Choose existing components; nothing replaces your current desktop.
sudo CACHYOS_COMPONENTS=all DESKTOP=hyprland sh tools/install_cachyos_components.sh
sudo CACHYOS_COMPONENTS=all DESKTOP=plasma sh tools/install_cachyos_components.sh
sudo CACHYOS_COMPONENTS=apps sh tools/install_cachyos_components.sh
sudo CACHYOS_COMPONENTS=minimal sh tools/install_cachyos_components.sh
```

`DESKTOP=hyprland|plasma|gnome|xfce|i3`.

Included component groups (subject to CachyOS repo availability; failed pacman package names stop installation):
- **Core:** base, base-devel, `linux-cachyos`, headers, firmware, mkinitcpio, GRUB, EFI boot, networking, Bluetooth, PipeWire/WirePlumber, RTKit, Polkit, accounts, disks, UDisks, UPower, GVFS, XDG portals/user dirs/utils, pacman helpers, CachyOS helpers, paru, Flatpak.
- **Apps:** Firefox, Chromium, LibreOffice, Thunderbird, Kitty, Alacritty, Foot, Dolphin, Nautilus, Thunar, PCManFM, Ark, File Roller, VS Code, Neovim/Vim/Emacs, KeePassXC, MPV/VLC/imv, ImageMagick, GIMP, Inkscape, GParted, btop/htop/fastfetch, Zsh/Fish/Starship, Git/Rsync/Wget/cURL/OpenSSH.
- **Desktop/session:** Hyprland + portal + panel/launcher/notifications + lock/idle + terminal + files, **or** KDE Plasma + SDDM, **or** GNOME + GDM, **or** XFCE + LightDM, **or** i3 + X + LightDM.
- **CachyOS:** `cachyos-*`, `cachyos-hello`, package installer, kernel manager, keyring/mirrorlist/settings/hooks, rate mirrors when shipped.

## Goose session
Builds + installs `goose-shell`, `goose-session`, `/usr/share/xsessions/goose.desktop` as **Goose OS**, leaving existing CachyOS sessions installed. Choose it at SDDM/GDM/LightDM or your session picker. `PREFIX=/usr/local` supported.

Packaging template: `packaging/cachyos/PKGBUILD`, `packaging/cachyos/goose.desktop`, `tools/goose-session`. Session rendering uses `@PREFIX@`.

## Honest limits
- Goose shell itself renders to `/dev/fb0`, not Wayland/X11. The added XSession is a framebuffer session, not a native Wayland Goose session. On a full CachyOS session, run Goose as an app instead.
- Full CachyOS **ISO construction** with archiso + every repo package + proprietary/firmware/full-firmware extras is not automated. This script mixes Goose into an existing/full CachyOS install or a separately created full CachyOS image.
- `CACHYOS_REPO=1` prints where repo keys/repo mirrors are documented; it does not rewrite `/etc/pacman.conf` keys/repos.
- Package lists track upstream CachyOS/Arch names but may need trimming/renames per release. `CACHYOS_SKIP_MISSING` currently prints a notice, it cannot make pacman skip individual missing packages automatically.
- No ARM32/ARM64 output; x86 + x64 only.
