#!/bin/sh
# =============================================================================
# Run Goose OS Option B (Linux) in QEMU with the Windows-11-style UI.
# =============================================================================
#
# Build the bootable ISO first (on a Linux host, or a Linux container/VM):
#
#   sh tools/build_linux.sh --archs x86_64 --iso
#   # or: ARCHS=x86_64 make b-iso
#
# Then:
#
#   sh tools/run_linux_qemu.sh                 # x86_64 ISO, graphical window
#   ARCH=x86 sh tools/run_linux_qemu.sh        # i386 ISO
#   sh tools/run_linux_qemu.sh --headless      # no window, serial only
#   sh tools/run_linux_qemu.sh path/to.iso     # explicit ISO
#
# Environment:
#   ARCH=x86_64|x86  MEM=2048  VGA=std  TABLET=usb|ps2|none
#   ACCEL=auto|kvm|hvf|tcg  DISPLAY_BACKEND=default|none|cocoa|gtk|sdl
#   SERIAL=auto|stdio|none  UEFI=1  SOUND=auto|0  AUDIODEV=coreaudio|pa|alsa
#   GL=1 (GPU-assisted display via virtio-vga-gl)  DAEMON=1 (detach)
#   STORAGE=1|/path.img  STORAGE_SIZE=512M  persistent disk at /mnt/disk
#   QEMU=/path/to/qemu-system-*
# =============================================================================
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)

say() { echo "[run-linux-qemu] $*"; }
warn() { echo "[run-linux-qemu] warning: $*" >&2; }
die() { echo "[run-linux-qemu] ERROR: $*" >&2; exit 1; }

ARCH="${ARCH:-x86_64}"
MEM="${MEM:-2048}"
VGA="${VGA:-std}"
RES="${RES:-1280x720}"
TABLET="${TABLET:-usb}"
ACCEL="${ACCEL:-auto}"
DISPLAY_BACKEND="${DISPLAY_BACKEND:-default}"
SERIAL="${SERIAL:-auto}"
UEFI="${UEFI:-0}"
SOUND="${SOUND:-auto}"
AUDIODEV="${AUDIODEV:-}"
DAEMON="${DAEMON:-0}"
GL="${GL:-0}"
STORAGE="${STORAGE:-${DISK:-}}"       # disk image path; 1 = create ./goose-storage.img
STORAGE_SIZE="${STORAGE_SIZE:-512M}" # size for newly created images
HEADLESS=0
ISO="${ISO:-}"

usage() {
    sed -n '2,30p' "$0" | sed 's/^# \{0,1\}//'
    exit 0
}

while [ $# -gt 0 ]; do
    case "$1" in
        --arch)       shift; ARCH="${1:-}" ;;
        --iso)        shift; ISO="${1:-}" ;;
        --mem)        shift; MEM="${1:-}" ;;
        --vga)        shift; VGA="${1:-}" ;;
        --tablet)     shift; TABLET="${1:-}" ;;
        --accel)      shift; ACCEL="${1:-}" ;;
        --display)    shift; DISPLAY_BACKEND="${1:-}" ;;
        --serial)     shift; SERIAL="${1:-}" ;;
        --uefi)       UEFI=1 ;;
        --headless)   HEADLESS=1; DISPLAY_BACKEND=none; SERIAL=stdio ;;
        -h|--help)    usage ;;
        -*)           die "unknown option: $1 (try --help)" ;;
        *)            ISO="$1" ;;
    esac
    shift
done

case "$ARCH" in
    x86_64|amd64|x64) QEMU="${QEMU:-qemu-system-x86_64}"; QARCH=x86_64 ;;
    x86|i386|x32)     QEMU="${QEMU:-qemu-system-i386}";   QARCH=x86 ;;
    *) die "ARCH must be x86_64 or x86 (got '$ARCH')" ;;
esac

command -v "$QEMU" >/dev/null 2>&1 \
    || die "$QEMU not found. Install QEMU (brew install qemu / apt install qemu-system-x86)."

if [ -z "$ISO" ]; then
    ISO="$ROOT/out-linux-$ARCH/goose-linux-$ARCH.iso"
fi
case "$ISO" in /*) ;; *) ISO="$PWD/$ISO" ;; esac

[ -f "$ISO" ] || die "ISO not found: $ISO
Build it first on a Linux host:
  sh tools/build_linux.sh --archs $ARCH --iso
  (needs: grub-mkrescue xorriso cpio gzip + a static busybox)"

host_os=$(uname -s 2>/dev/null || echo unknown)
host_arch=$(uname -m 2>/dev/null || echo unknown)

case "$ACCEL" in
    auto)
        if [ "$host_os" = Linux ]; then
            if "$QEMU" -accel help 2>/dev/null | grep -qx kvm; then
                ACCEL=kvm
            else
                ACCEL=tcg
            fi
        elif [ "$host_os" = Darwin ] && [ "$host_arch" = x86_64 ]; then
            if "$QEMU" -accel help 2>/dev/null | grep -qx hvf; then
                ACCEL=hvf
            else
                ACCEL=tcg
            fi
        else
            ACCEL=tcg
        fi
        ;;
esac

case "$ACCEL" in
    kvm)  ACCEL_ARGS="-accel kvm -cpu host" ;;
    hvf)  ACCEL_ARGS="-accel hvf -cpu host" ;;
    tcg)  ACCEL_ARGS="-accel tcg,thread=multi" ;;
    none) ACCEL_ARGS="" ;;
    *) die "ACCEL must be auto|kvm|hvf|tcg|none (got '$ACCEL')" ;;
esac

if [ "$host_arch" = arm64 ] || [ "$host_arch" = aarch64 ]; then
    warn "Apple Silicon / ARM host: x86 guest uses TCG emulation (works, but slow)."
fi

# Resizable window: zoom-to-fit scales the guest framebuffer into whatever
# window size you drag it to (the guest keeps its native resolution).
case "$DISPLAY_BACKEND" in
    none)    DISPLAY_ARGS="-display none" ;;
    default)
        # Resolve to the host's native backend WITH zoom-to-fit, so dragging
        # the window to any size scales the guest UI instead of clipping it.
        if [ "$host_os" = Darwin ]; then
            DISPLAY_ARGS="-display cocoa,zoom-to-fit=on"
        elif [ "$host_os" = Linux ]; then
            DISPLAY_ARGS="-display gtk,zoom-to-fit=on"
        else
            DISPLAY_ARGS="-display default"
        fi
        ;;
    cocoa)   DISPLAY_ARGS="-display cocoa,zoom-to-fit=on" ;;
    gtk)     DISPLAY_ARGS="-display gtk,zoom-to-fit=on" ;;
    sdl)     DISPLAY_ARGS="-display sdl,zoom-to-fit=on" ;;
    *)       DISPLAY_ARGS="-display $DISPLAY_BACKEND" ;;
esac
if [ "$HEADLESS" = 1 ]; then
    DISPLAY_ARGS="-display none"
fi

case "$SERIAL" in
    auto)
        # -serial stdio exits immediately when stdin is not a terminal.
        if [ -t 0 ]; then SERIAL_ARGS="-serial stdio"; else SERIAL_ARGS="-serial none"; fi
        ;;
    stdio) SERIAL_ARGS="-serial stdio" ;;
    none)  SERIAL_ARGS="-serial none" ;;
    file:*) SERIAL_ARGS="-serial $SERIAL" ;;
    *)     die "SERIAL must be auto, stdio, none or file:PATH (got '$SERIAL')" ;;
esac

case "$TABLET" in
    usb|xhci) TABLET_ARGS="-device qemu-xhci -device usb-tablet" ;;
    ps2|none|"") TABLET_ARGS="" ;;
    *) die "TABLET must be usb, ps2 or none (got '$TABLET')" ;;
esac

SOUND_ARGS=""
case "$SOUND" in
    0|off|none) ;;
    *)
        if [ -z "$AUDIODEV" ]; then
            if [ "$host_os" = Darwin ]; then AUDIODEV=coreaudio; else AUDIODEV=pa; fi
        fi
        SOUND_ARGS="-audiodev $AUDIODEV,id=a0 -device intel-hda -device hda-output,audiodev=a0"
        ;;
esac

UEFI_ARGS=""
if [ "$UEFI" = 1 ]; then
    OVMF="${OVMF:-}"
    if [ -z "$OVMF" ]; then
        for f in \
            /usr/share/OVMF/OVMF_CODE.fd \
            /usr/share/OVMF/OVMF_CODE_4M.fd \
            /usr/share/edk2/ovmf/OVMF_CODE.fd \
            /usr/share/qemu/OVMF.fd \
            /opt/homebrew/share/qemu/edk2-x86_64-code.fd \
            /usr/local/share/qemu/edk2-x86_64-code.fd
        do
            [ -f "$f" ] && { OVMF="$f"; break; }
        done
    fi
    [ -n "$OVMF" ] && [ -f "$OVMF" ] || die "UEFI=1 but no OVMF firmware found (set OVMF=/path/to/OVMF_CODE.fd)"
    UEFI_ARGS="-drive if=pflash,format=raw,readonly=on,file=$OVMF"
fi

say "arch:     $QARCH"
say "iso:      $ISO"
say "accel:    $ACCEL"
say "display:  $DISPLAY_BACKEND"
say "memory:   ${MEM}M   vga: $VGA   tablet: $TABLET"

# GPU-assisted display: virtio-vga-gl hands scanout to the host GPU
# (the shell itself still rasterizes in software). Needs a QEMU build with
# virgl + a GL-capable display backend (sdl/gtk on Linux; often unavailable
# in Homebrew macOS builds), and a kernel with DRM_VIRTIO_GPU.
if [ "$GL" = 1 ]; then
    has_virgl=0
    has_sdl=0
    has_gtk=0
    "$QEMU" -device help 2>/dev/null | grep -q 'virtio-vga-gl' && has_virgl=1
    "$QEMU" -display help 2>/dev/null | grep -qx 'sdl' && has_sdl=1
    "$QEMU" -display help 2>/dev/null | grep -qx 'gtk' && has_gtk=1

    if [ "$has_virgl" = 0 ]; then
        warn "GL=1 requested but this QEMU build has no virtio-vga-gl device; falling back to software display."
        VGA_ARGS="-vga $VGA"
    elif [ "$has_sdl" = 1 ]; then
        VGA_ARGS="-device virtio-vga-gl"
        DISPLAY_ARGS="-display sdl,gl=on,zoom-to-fit=on"
    elif [ "$has_gtk" = 1 ]; then
        VGA_ARGS="-device virtio-vga-gl"
        DISPLAY_ARGS="-display gtk,gl=on,zoom-to-fit=on"
    else
        warn "GL=1 requested but no GL-capable display backend (sdl/gtk) is available in this QEMU build; falling back to software display."
        warn "On macOS Homebrew qemu lacks virgl/SDL GL; GPU-assisted scanout works on Linux hosts with SDL/GTK QEMU builds."
        VGA_ARGS="-vga $VGA"
    fi
else
    # std/virtio VGA with extra video memory for high resolutions.
    if [ "$VGA" = "std" ] || [ "$VGA" = "qxl" ]; then
        VGA_ARGS="-vga $VGA -global VGA.vgamem_mb=64"
    elif [ "$VGA" = "virtio" ]; then
        VGA_ARGS="-device virtio-vga,xres=${RES%x*},yres=${RES#*x} -global VGA.vgamem_mb=64"
    else
        VGA_ARGS="-vga $VGA"
    fi
fi

STORAGE_ARGS=""
if [ -n "$STORAGE" ]; then
    STORAGE_IMAGE="$STORAGE"
    if [ "$STORAGE" = "1" ] || [ "$STORAGE" = "on" ] || [ "$STORAGE" = "tmp" ]; then
        STORAGE_IMAGE="$ROOT/goose-storage.img"
    fi
    case "$STORAGE_IMAGE" in /*) ;; *) STORAGE_IMAGE="$PWD/$STORAGE_IMAGE" ;; esac
    if [ ! -f "$STORAGE_IMAGE" ]; then
        say "creating storage image: $STORAGE_IMAGE ($STORAGE_SIZE)"
        if command -v qemu-img >/dev/null 2>&1; then
            qemu-img create -f raw "$STORAGE_IMAGE" "$STORAGE_SIZE" >/dev/null
        else
            die "qemu-img not found; create $STORAGE_IMAGE yourself or install QEMU utilities"
        fi
        # Best-effort format ONLY because this file was just created.
        if command -v mkfs.ext4 >/dev/null 2>&1; then
            mkfs.ext4 -F "$STORAGE_IMAGE" >/dev/null 2>&1 || warn "mkfs.ext4 failed; image left blank"
        elif command -v mkfs.fat >/dev/null 2>&1; then
            mkfs.fat "$STORAGE_IMAGE" >/dev/null 2>&1 || warn "mkfs.fat failed; image left blank"
        elif command -v mkfs.vfat >/dev/null 2>&1; then
            mkfs.vfat "$STORAGE_IMAGE" >/dev/null 2>&1 || warn "mkfs.vfat failed; image left blank"
        elif command -v newfs_msdos >/dev/null 2>&1; then
            newfs_msdos "$STORAGE_IMAGE" >/dev/null 2>&1 || warn "newfs_msdos failed; image left blank"
        else
            warn "no mkfs.ext4/mkfs.fat/newfs_msdos found; image left blank (format it before use)"
        fi
    fi
    STORAGE_ARGS="-drive file=$STORAGE_IMAGE,format=raw,if=virtio"
fi

DAEMON_ARGS=""
if [ "$DAEMON" = 1 ]; then
    if [ "$DISPLAY_ARGS" = "-display none" ]; then
        DAEMON_ARGS="-daemonize"
    else
        warn "DAEMON=1 ignored with a GUI display (macOS cannot fork after Cocoa starts)"
    fi
fi

# shellcheck disable=SC2086
exec "$QEMU" \
    -name "Goose OS (Linux $QARCH)" \
    -m "$MEM" \
    $VGA_ARGS \
    $DAEMON_ARGS \
    -boot d \
    -rtc base=localtime \
    -no-reboot \
    $ACCEL_ARGS \
    $DISPLAY_ARGS \
    $SERIAL_ARGS \
    $TABLET_ARGS \
    $SOUND_ARGS \
    $UEFI_ARGS \
    $STORAGE_ARGS \
    -cdrom "$ISO"
