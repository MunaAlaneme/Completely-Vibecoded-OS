#!/bin/sh
# Run Completely Vibecoded OS in a **resizable QEMU window**, DPI-clean.
#   ./tools/run.sh [iso|kernel.elf] [qemu-args...]
# Env: DPI=1.5  RES=1920x1080  MEM=2G  DISPLAY_BACKEND=cocoa|gtk|sdl
# Any RAM size works; larger MEM gives the OS a bigger dynamic heap and a
# shadow framebuffer cache (fewer MMIO writes => faster under TCG).
set -e
cd "$(dirname "$0")/.."
# Avoid SDL/X11 direct mouse grabs that can make the host/guest cursor jump.
export SDL_VIDEO_X11_DGAMOUSE=0
IMG="${1:-vibecoded-os-rust-i386.iso}"; shift 2>/dev/null || true

# Optional base OS: default is this Rust/Goose OS; BASE=tinycore boots Tiny Core Linux.
BASE="${BASE:-goose}"
if [ "$BASE" = "tinycore" ]; then
    TC_ISO="${TINYCORE_ISO:-tinycore.iso}"
    if [ ! -f "$TC_ISO" ]; then
        echo "Tiny Core ISO not found: $TC_ISO"
        echo "Run ./tools/fetch_tinycore.sh or set TINYCORE_ISO=/path/to/tinycore.iso"
        exit 1
    fi
    IMG="$TC_ISO"
fi
DPI="${DPI:-1}"   # starting window + resolution 1280x720 (override DPI=...)
# default to ISO (GRUB sets VBE 1280x720); raw kernel cannot
[ "$IMG" = "build/kernel.elf" ] && IMG="vibecoded-os-rust-i386.iso"

if [ ! -f "$IMG" ]; then python3 tools/build.py; IMG="vibecoded-os-rust-i386.iso"; fi

# resizable window; pick backend
case "$(uname)" in
  Darwin) BACKEND="${DISPLAY_BACKEND:-cocoa}" ;;
  *)      BACKEND="${DISPLAY_BACKEND:-gtk}" ;;
esac

# window-close only valid for GTK/SDL; show-cursor only some; build opts safely
case "$BACKEND" in
  gtk|sdl) WC="window-close=on" ;;
  *)       WC="" ;;
esac
# GTK zoom-to-fit can desync absolute tablet coords from window pixels on
# fractional host scaling. Turn it OFF for GTK; keep it for sdl/cocoa.
ZOOM="zoom-to-fit=on"
[ "$BACKEND" = "gtk" ] && ZOOM="zoom-to-fit=off"
SHOW="show-cursor=off"
DISPLAY_OPTS="$BACKEND"
[ -n "$WC" ]   && DISPLAY_OPTS="$DISPLAY_OPTS,$WC"
DISPLAY_OPTS="$DISPLAY_OPTS,$ZOOM,$SHOW"
# GTK uses its own scaling; sdl/cocoa fine
VGA_DEV="${VGA:-std}"

# Absolute pointer. GitLab QEMU#1301: relative/ADB mice warp; use an absolute
# tablet. Our guest has a virtio-input driver, so virtio-tablet is the default.
TABLET="${TABLET:-${VIRTIO_TABLET:+virtio}}"
TABLET="${TABLET:-${USB_TABLET:+usb}}"
TABLET="${TABLET:-none}"
# case-insensitive + 'tablet=' alias + tablet==none disables tablets (PS/2 mouse)
TABLET=$(printf '%s' "$TABLET" | sed 's/^tablet=*//; s/^tablet==//')
TABLET_LC=$(printf '%s' "$TABLET" | tr '[:upper:]' '[:lower:]')
case "$TABLET_LC" in
  virtio) TABLET_DEV="-device virtio-tablet-pci" ;;
  usb)    TABLET_DEV="-usb -device usb-tablet" ;;
  xhci)   TABLET_DEV="-device qemu-xhci -device usb-tablet" ;;
  none|"") TABLET_DEV="" ;;
  *)      TABLET_DEV="-device $TABLET" ;;
esac
# Fixed tablet offset calibration (render pixels): TABLET_DX=8 TABLET_DY=-4
if [ -n "$TABLET_DX" ]; then
  if [ "${TABLET_DX#-}" != "$TABLET_DX" ]; then APPEND_TABLET="$APPEND_TABLET tsx=- tsx=${TABLET_DX#-}";
  else APPEND_TABLET="$APPEND_TABLET tsx=$TABLET_DX"; fi
fi
if [ -n "$TABLET_DY" ]; then
  if [ "${TABLET_DY#-}" != "$TABLET_DY" ]; then APPEND_TABLET="$APPEND_TABLET tsy=- tsy=${TABLET_DY#-}";
  else APPEND_TABLET="$APPEND_TABLET tsy=$TABLET_DY"; fi
fi

# accelerator: **KVM is Linux-only**; macOS -> HVF; else TCG software
ACCEL=""
if [ "${KVM:-0}" = "1" ] || [ -n "$ENABLE_KVM" ]; then
  # KVM is Linux-only; macOS uses HVF **if this QEMU build has it**; else TCG software.
  if qemu-system-i386 -accel help 2>/dev/null | grep -qx hvf && [ "$(uname)" = Darwin ]; then ACCEL="-accel hvf";
  elif [ "$(uname)" = Linux ] && qemu-system-i386 -accel help 2>/dev/null | grep -qx kvm; then ACCEL="-enable-kvm";
  else ACCEL="-accel tcg"; fi
fi

# DPI + resolution via kernel command line (multiboot `dpi=`, `res=`)
APPEND=""
[ -n "$DPI" ] && APPEND="$APPEND dpi=$DPI"
RES="${RES:-1920x1080}"
[ -n "$RES" ] && APPEND="$APPEND res=$RES"
[ -n "$APPEND_TABLET" ] && APPEND="$APPEND$APPEND_TABLET"

# ISO vs raw kernel
case "$IMG" in
  *.iso) BOOT="-drive file=$IMG,format=raw,if=none,id=cd0 -device ide-cd,drive=cd0,bus=ide.0" ;;
  *)     BOOT="-kernel $IMG" ;;
esac

if [ -n "$APPEND" ] && [ "$BOOT" = "-kernel $IMG" ]; then
  BOOT="$BOOT -append \"$APPEND\""
elif [ -n "$APPEND" ]; then
  # GRUB ISO can't use -append; inject kernel cmdline into grub.cfg
  TMP_ISO_DIR=$(mktemp -d); cp -R iso/* "$TMP_ISO_DIR/"
  printf 'set timeout=0\nset default=0\nmenuentry "Completely Vibecoded OS" {\n    multiboot /boot/kernel.elf%s\n    boot\n}\n' "$APPEND" > "$TMP_ISO_DIR/boot/grub/grub.cfg"
  TMP_ISO="$(mktemp -u).iso"
  if command -v i686-elf-grub-mkrescue >/dev/null; then GRUB=i686-elf-grub-mkrescue; else GRUB=grub-mkrescue; fi
  $GRUB -o "$TMP_ISO" "$TMP_ISO_DIR" >/dev/null 2>&1 || true
  [ -f "$TMP_ISO" ] && BOOT="-drive file=$TMP_ISO,format=raw,if=none,id=cd1 -device ide-cd,drive=cd1,bus=ide.1"
fi

MEM="${MEM:-${RAM:-100M}}"

QEMU_BIN="${QEMU_BIN:-qemu-system-i386}"
QEMU_COMMON="-m $MEM -vga $VGA_DEV -display $DISPLAY_OPTS -k en-us -machine usb=on ${ACCEL} -serial stdio -audiodev ${AUDIODEV:-none},id=a0 -device AC97,audiodev=a0 -machine pcspk-audiodev=a0 -netdev user,id=n0 -device e1000,netdev=n0 -no-reboot"

if [ "${TABLET_LC}" = "none" ] || [ -z "$TABLET_DEV" ]; then
    # pure PS/2: no virtio/usb tablet (avoids QEMU virtio quirks)
    exec $QEMU_BIN $BOOT $QEMU_COMMON "$@"
fi

ERRFILE=$(mktemp); trap 'rm -f "$ERRFILE"' EXIT
$QEMU_BIN $BOOT $QEMU_COMMON $TABLET_DEV "$@" 2>"$ERRFILE"
rc=$?
[ -s "$ERRFILE" ] && cat "$ERRFILE" >&2
if [ $rc -ne 0 ] && [ -n "$TABLET_DEV" ]; then
    if grep -qiE "indirect buffer table|virtio|failed to get.*lock" "$ERRFILE" 2>/dev/null; then
        echo "[run.sh] QEMU virtio error; retrying without tablet (TABLET=none)..." >&2
        exec $QEMU_BIN $BOOT $QEMU_COMMON "$@"
    fi
    exit $rc
fi
exit $rc