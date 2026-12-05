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
#   SERIAL=stdio|none  UEFI=1  QEMU=/path/to/qemu-system-*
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
TABLET="${TABLET:-usb}"
ACCEL="${ACCEL:-auto}"
DISPLAY_BACKEND="${DISPLAY_BACKEND:-default}"
SERIAL="${SERIAL:-stdio}"
UEFI="${UEFI:-0}"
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

if [ "$HEADLESS" = 1 ] || [ "$DISPLAY_BACKEND" = none ]; then
    DISPLAY_ARGS="-display none"
else
    DISPLAY_ARGS="-display $DISPLAY_BACKEND"
fi

case "$SERIAL" in
    stdio) SERIAL_ARGS="-serial stdio" ;;
    none)  SERIAL_ARGS="-serial none" ;;
    *)     die "SERIAL must be stdio or none (got '$SERIAL')" ;;
esac

case "$TABLET" in
    usb|xhci) TABLET_ARGS="-device qemu-xhci -device usb-tablet" ;;
    ps2|none|"") TABLET_ARGS="" ;;
    *) die "TABLET must be usb, ps2 or none (got '$TABLET')" ;;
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

# shellcheck disable=SC2086
exec "$QEMU" \
    -name "Goose OS (Linux $QARCH)" \
    -m "$MEM" \
    -vga "$VGA" \
    -boot d \
    -rtc base=localtime \
    -no-reboot \
    $ACCEL_ARGS \
    $DISPLAY_ARGS \
    $SERIAL_ARGS \
    $TABLET_ARGS \
    $UEFI_ARGS \
    -cdrom "$ISO"
