#!/bin/sh
# Run Completely Vibecoded OS in a **resizable QEMU window**, DPI-clean.
#   ./tools/run.sh [iso|kernel.elf] [qemu-args...]
# Env: DPI=1.5  RES=1920x1080  DISPLAY_BACKEND=cocoa|gtk|sdl
set -e
cd "$(dirname "$0")/.."
IMG="${1:-vibecoded-os-rust-i386.iso}"; shift 2>/dev/null || true
DPI="${DPI:-2}"   # 2 DPI (macOS Retina); starting window 1280x720
# default to ISO (GRUB sets VBE 1280x720); raw kernel cannot
[ "$IMG" = "build/kernel.elf" ] && IMG="vibecoded-os-rust-i386.iso"

if [ ! -f "$IMG" ]; then python3 tools/build.py; IMG="vibecoded-os-rust-i386.iso"; fi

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
  # GRUB ISO can't use -append; inject kernel cmdline into grub.cfg
  TMP_ISO_DIR=$(mktemp -d); cp -R iso/* "$TMP_ISO_DIR/"
  printf 'set timeout=0\nset default=0\nmenuentry "Completely Vibecoded OS" {\n    multiboot /boot/kernel.elf%s\n    boot\n}\n' "$APPEND" > "$TMP_ISO_DIR/boot/grub/grub.cfg"
  TMP_ISO="$(mktemp -u).iso"
  if command -v i686-elf-grub-mkrescue >/dev/null; then GRUB=i686-elf-grub-mkrescue; else GRUB=grub-mkrescue; fi
  $GRUB -o "$TMP_ISO" "$TMP_ISO_DIR" >/dev/null 2>&1 || true
  [ -f "$TMP_ISO" ] && BOOT="-cdrom $TMP_ISO"
fi

exec qemu-system-i386 $BOOT \
  -m 100M \
  -vga std \
  -display "$BACKEND,window-close=on,zoom-to-fit=on" \
  -serial stdio \
  -audiodev "${AUDIODEV:-none},id=a0" -device AC97,audiodev=a0 -machine pcspk-audiodev=a0 \
  -netdev user,id=n0 -device e1000,netdev=n0 \
  -no-reboot "$@"
