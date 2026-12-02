#!/bin/sh
# REAL Linux kernel (torvalds or CachyOS) + appliance scaffold, AMD64 + ARM64.
# Separate kernel from Goose OS. Requires network + checkout + GNU make>=4 + clang/LLVM.
set -e
LINUX_DIR="${LINUX_DIR:-/tmp/linux-src}"
GMAKE="${GMAKE:-/tmp/gmake/bin/make}"
J="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc 2>/dev/null || echo 4)}"
OUT="$PWD/out-linux"; mkdir -p "$OUT"

echo "== AMD64 (x86_64) kernel =="
"$GMAKE" -C "$LINUX_DIR" ARCH=x86_64 LLVM=1 defconfig
"$GMAKE" -C "$LINUX_DIR" ARCH=x86_64 LLVM=1 -j"$J" bzImage modules
cp "$LINUX_DIR/arch/x86/boot/bzImage" "$OUT/bzImage-amd64"

echo "== ARM64 kernel =="
"$GMAKE" -C "$LINUX_DIR" mrproper
"$GMAKE" -C "$LINUX_DIR" ARCH=arm64 LLVM=1 defconfig
"$GMAKE" -C "$LINUX_DIR" ARCH=arm64 LLVM=1 -j"$J" Image modules
cp "$LINUX_DIR/arch/arm64/boot/Image" "$OUT/Image-arm64"

echo "[+] $OUT/bzImage-amd64 + $OUT/Image-arm64"
echo "Then Buildroot/Yocto rootfs + GRUB UEFI+BIOS + installer + Wine + Ladybird + LibreOffice + my shell. 4GB+."
