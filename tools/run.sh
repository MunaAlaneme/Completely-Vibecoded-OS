#!/bin/sh
# Run Completely Vibecoded OS in a **resizable QEMU window**, DPI-clean.
#   ./tools/run.sh [kernel.elf|iso] [qemu-args...]
# Env: DPI=1.5  RES=1920x1080  DISPLAY_BACKEND=cocoa|gtk|sdl
set -e
cd "$(dirname "$0")/.."
IMG="${1:-build/kernel.elf}"; shift 2>/dev/null || true

if [ ! -f "$IMG" ]; then python3 tools/build.py; fi

# resizable window; pick backend
case "$(uname)" in
  Darwin) BACKEND="${DISPLAY_BACKEND:-cocoa}" ;;
  *)      BACKEND="${DISPLAY_BACKEND:-gtk}" ;;
esac

# DPI + resolution via kernel command line (multiboot `dpi=`, `res=`)
APPEND=""
[ -n "$DPI" ] && APPEND="$APPEND dpi=$DPI"
[ -n "$RES" ] && APPEND="$APPEND res=$RES"

# ISO vs raw kernel
case "$IMG" in
  *.iso) BOOT="-cdrom $IMG" ;;
  *)     BOOT="-kernel $IMG" ;;
esac

if [ -n "$APPEND" ] && [ "$BOOT" = "-kernel $IMG" ]; then
  BOOT="$BOOT -append \"$APPEND\""
elif [ -n "$APPEND" ]; then
  echo "note: GRUB ISO; pass dpi/res in grub.cfg 'multiboot ... $APPEND'" >&2
fi

exec qemu-system-i386 $BOOT \
  -m 100M \
  -vga std \
  -display "$BACKEND,window-close=on" \
  -serial stdio \
  -audiodev "${AUDIODEV:-none},id=a0" -device AC97,audiodev=a0 -machine pcspk-audiodev=a0 \
  -netdev user,id=n0 -device e1000,netdev=n0 \
  -no-reboot "$@"
