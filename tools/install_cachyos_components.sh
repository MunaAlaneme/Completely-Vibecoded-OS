#!/bin/sh
# Install FULL CachyOS pacman apps + desktop + session components on a
# CachyOS/Arch Linux host, then add Goose OS session + tools.
# Does NOT turn Goose's minimal x86/x64 initramfs ISO into a full distro.
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
COMPONENTS="${CACHYOS_COMPONENTS:-all}"   # minimal|apps|desktop|session|all
DESKTOP="${DESKTOP:-hyprland}"            # hyprland|plasma|gnome|xfce|i3|niri
PREFIX="${PREFIX:-/usr/local}"
CACHYOS_REPO="${CACHYOS_REPO:-auto}"      # auto|0|1

say() { echo "[cachyos-mix] $*"; }
die() { echo "[cachyos-mix] ERROR: $*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || die "run as root (sudo sh tools/install_cachyos_components.sh)"
command -v pacman >/dev/null 2>&1 || die "pacman not found; run on CachyOS/Arch Linux or inside CachyOS Docker"
command -v cargo >/dev/null 2>&1 || die "cargo/rustup needed to build Goose shell"
command -v rustc >/dev/null 2>&1 || die "rustc needed"

arch=$(uname -m)
case "$arch" in x86_64|amd64|x64|i386|i686|x86) ;; *) say "warning: CachyOS full target expects x86_64/i686; host is $arch";; esac

# CachyOS repo setup is intentionally conservative. CachyOS itself already has
# repos. On vanilla Arch, add official CachyOS repo keys/mirrors only when asked.
if [ "$CACHYOS_REPO" = 1 ]; then
    say "CACHYOS_REPO=1 requested; see https://wiki.cachyos.org/installation/add-repo/"
    say "Adding repo keys/repos automatically is intentionally not guessed here."
fi

install_pkgs() {
    say "pacman -Syu + install: $*"
    pacman -Syu --needed --noconfirm "$@"
}

CORE="base base-devel linux-cachyos linux-cachyos-headers linux-firmware mkinitcpio
    grub efibootmgr os-prober
    networkmanager wpa_supplicant iwd bluez bluez-utils
    pipewire pipewire-pulse pipewire-alsa pipewire-jack wireplumber sof-firmware rtkit
    polkit accountsservice udisks2 upower gvfs xdg-user-dirs xdg-utils
    xdg-desktop-portal xdg-desktop-portal-gtk
    pacman pacman-contrib pacman-mirrorlist reflector
    cachyos-keyring cachyos-mirrorlist cachyos-settings cachyos-hooks cachyos-rate-mirrors
    cachyos-hello cachyos-packageinstaller cachyos-kernel-manager
    paru flatpak"
APPS="firefox chromium libreoffice-fresh thunderbird
    kitty alacritty foot
    dolphin nautilus thunar pcmanfm
    ark file-roller
    code neovim vim emacs keepassxc
    mpv vlc imv
    imagemagick gimp inkscape
    gparted btop htop fastfetch
    zsh fish starship
    git rsync wget curl openssh"
HYPRLAND="hyprland xdg-desktop-portal-hyprland hyprpaper hyprlock hypridle hyprpicker
    waybar wofi rofi mako dunst swww kitty dolphin
    hyprland-qtutils hyprland-qt-support hyprutils hyprlang hyprcursor"
PLASMA="plasma-meta plasma-workspace sddm konsole dolphin ark spectacle gwenview okular kate kdeconnect"
GNOME="gnome gnome-extra gdm gnome-tweaks gnome-shell-extensions"
XFCE="xfce4 xfce4-goodies lightdm lightdm-gtk-greeter xfce4-terminal"
I3="i3-wm i3status i3lock dmenu feh picom xorg-server xorg-xinit lightdm alacritty"

# CachyOS package names vary by repo/version. Fail loudly if a package is
# unavailable; filter only explicitly optional extras when CACHYOS_SKIP_MISSING=1.
run_list() {
    if [ "${CACHYOS_SKIP_MISSING:-0}" = 1 ]; then
        _available=""
        for _p in "$@"; do
            if pacman -Si "$_p" >/dev/null 2>&1; then
                _available="$_available $_p"
            else
                say "skipping unavailable package: $_p"
            fi
        done
        # shellcheck disable=SC2086
        set -- $_available
        [ "$#" -gt 0 ] || return 0
    fi
    install_pkgs "$@"
}

say "components=$COMPONENTS desktop=$DESKTOP"
pacman -Syu --noconfirm

case "$COMPONENTS" in
    minimal)
        install_pkgs base base-devel linux-cachyos linux-firmware networkmanager pipewire pipewire-pulse wireplumber pacman-contrib ;;
    apps)
        run_list $APPS ;;
    desktop)
        run_list $CORE
        case "$DESKTOP" in
            hyprland) run_list $HYPRLAND ;;
            plasma|kde) run_list $PLASMA ;;
            gnome) run_list $GNOME ;;
            xfce) run_list $XFCE ;;
            i3) run_list $I3 ;;
            *) die "DESKTOP must be hyprland|plasma|gnome|xfce|i3" ;;
        esac ;;
    session)
        install_pkgs xdg-desktop-portal xdg-user-dirs xdg-utils pipewire wireplumber networkmanager ;;
    all)
        run_list $CORE
        run_list $APPS
        case "$DESKTOP" in
            hyprland) run_list $HYPRLAND ;;
            plasma|kde) run_list $PLASMA ;;
            gnome) run_list $GNOME ;;
            xfce) run_list $XFCE ;;
            i3) run_list $I3 ;;
            *) die "DESKTOP must be hyprland|plasma|gnome|xfce|i3" ;;
        esac ;;
    *) die "CACHYOS_COMPONENTS must be minimal|apps|desktop|session|all" ;;
esac

# Enable services when systemd is available.
if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    systemctl enable NetworkManager.service bluetooth.service rtkit-daemon.service udisks2.service 2>/dev/null || true
    case "$DESKTOP" in
        hyprland|i3|xfce) systemctl enable sddm.service 2>/dev/null || systemctl enable lightdm.service 2>/dev/null || true ;;
        plasma|kde) systemctl enable sddm.service 2>/dev/null || true ;;
        gnome) systemctl enable gdm.service 2>/dev/null || true ;;
    esac
fi

# Build + install Goose Shell + a separate Goose session; don't replace existing desktops.
say "building Goose Shell $ROOT"
cargo build --release --manifest-path "$ROOT/linux/goose-shell/Cargo.toml"
install -Dm0755 "$ROOT/linux/goose-shell/target/release/goose-shell" "$PREFIX/bin/goose-shell"
_tmp_session=$(mktemp)
sed "s|@PREFIX@|$PREFIX|g" "$HERE/goose-session" > "$_tmp_session"
install -Dm0755 "$_tmp_session" "$PREFIX/bin/goose-session"
rm -f "$_tmp_session"
mkdir -p /usr/share/xsessions
sed "s|@PREFIX@|$PREFIX|g" "$ROOT/packaging/cachyos/goose.desktop" > /usr/share/xsessions/goose.desktop

say "done. Choose 'Goose OS' at login, or your existing CachyOS session."
