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
ZOOM="zoom-to-fit=on"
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
TABLET="${TABLET:-virtio}"
case "$TABLET" in
  virtio) TABLET_DEV="-device virtio-tablet-pci" ;;
  usb)    TABLET_DEV="-usb -device usb-tablet" ;;
  none|"") TABLET_DEV="" ;;
  *)      TABLET_DEV="-device $TABLET" ;;
esac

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
RES="${RES:-1280x720}"
[ -n "$RES" ] && APPEND="$APPEND res=$RES"

# ISO vs raw kernel
case "$IMG" in
  *.iso) BOOT="-cdrom $IMG" ;;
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
  [ -f "$TMP_ISO" ] && BOOT="-cdrom $TMP_ISO"
fi

MEM="${MEM:-${RAM:-100M}}"

exec qemu-system-i386 $BOOT \
  -m "$MEM" \
  -vga "$VGA_DEV" \
  -display "$DISPLAY_OPTS" -k en-us -machine usb=on ${ACCEL} \
  -serial stdio \
  -audiodev "${AUDIODEV:-none},id=a0" -device AC97,audiodev=a0 -machine pcspk-audiodev=a0 \
  -netdev user,id=n0 -device e1000,netdev=n0 $TABLET_DEV \
  -no-reboot "$@"
