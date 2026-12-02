#!/bin/sh
# Build a bootable *disk image* (installable to USB/hard disk, not just live ISO).
# BIOS (legacy) boot via GRUB. Write with: sudo dd if=build/goose-os-install.img of=/dev/sdX bs=4M conv=fsync
set -e
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
mkdir -p build

python3 tools/build.py >/dev/null 2>&1 || true

IMGDIR="build/install-root"
rm -rf "$IMGDIR"; mkdir -p "$IMGDIR/boot/grub"
cp build/kernel-x86.elf "$IMGDIR/boot/kernel.elf"
cat > "$IMGDIR/boot/grub/grub.cfg" << 'CFG'
set timeout=0
set default=0
insmod part_msdos
insmod fat
menuentry "Goose OS (installed)" {
    multiboot /boot/kernel.elf
    boot
}
CFG

GRUB=$(command -v i686-elf-grub-mkrescue || command -v grub-mkrescue || command -v grub2-mkrescue)
[ -n "$GRUB" ] || { echo "grub-mkrescue not found"; exit 1; }
"$GRUB" -o "$ROOT/build/goose-os-install.img" "$IMGDIR"
echo "[+] build/goose-os-install.img"
echo "    Test: qemu-system-x86_64 -drive format=raw,file=build/goose-os-install.img -m 100M -vga std"
echo "    Write to disk/USB: sudo dd if=build/goose-os-install.img of=/dev/sdX bs=4M conv=fsync status=progress"
