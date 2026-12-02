#!/bin/sh
# Combined build: all Goose OS variants + (optional) Linux-kernel variants.
# Honest: my Goose OS kernel and a Linux kernel are SEPARATE kernels; this
# builds one artifact set, not a single merged kernel.
set -e
cd "$(dirname "$0")/.."
ROOT="$(pwd)"

echo "=== [1/4] Goose OS full x86/i386 (100MB, PE32 .exe, Windows-style, BIOS hybrid ISO) ==="
python3 tools/build.py
cp goose-os-x86.iso "$ROOT/build/goose-os-x86.iso" 2>/dev/null || true

echo "=== [2/4] Goose OS installable disk image (x86, BIOS) ==="
sh tools/make_install_img.sh

echo "=== [3/4] Goose OS x86_64 scaffold ISO ==="
ARCH=x86_64 python3 tools/build.py

echo "=== [4/4] Goose OS ARM64 UEFI scaffold ISO ==="
sh tools/build_arm64_iso.sh

echo
echo "[+] Combined outputs in $ROOT and $ROOT/build"
echo "    goose-os-x86.iso | build/goose-os-install.img | goose-os-x86_64.iso | goose-os-aarch64.iso"
echo
echo "Optional REAL Linux kernel + appliance (separate kernel, NOT merged; needs checkout+toolchain):"
echo "  see tools/build_linux_combined.sh"
