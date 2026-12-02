#!/bin/sh
# Build + run custom standalone bootloader image.
set -e
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
mkdir -p build

# kernel flat binary
i686-elf-objcopy -O binary build/kernel-x86.elf build/kernel.bin 2>/dev/null \
  || objcopy -O binary build/kernel-x86.elf build/kernel.bin

nasm -fbin boot/bootloader.asm -o build/boot.bin

# MBR boot sector + kernel.bin (padded to sector boundary)
cp build/boot.bin build/boot.img
# kernel.bin starts at sector 1; pad to 512-byte boundary
python3 - <<'PY2'
import os
k = open('build/kernel.bin','rb').read()
pad = (-len(k)) % 512
open('build/kernel.bin.padded','wb').write(k + b'\x00'*pad)
PY2
# kernel.bin starts at LBA 1 right after the MBR sector
cat build/kernel.bin.padded >> build/boot.img

echo "[+] build/boot.img"
exec qemu-system-i386 -drive format=raw,file="$ROOT/build/boot.img" -m 100M -vga std -serial stdio -no-reboot "$@"
