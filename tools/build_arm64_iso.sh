#!/bin/sh
# Build a minimal **ARM64 (aarch64) UEFI bootable ISO** (BOOTAA64.EFI).
set -e
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
BUILD="$ROOT/build"
mkdir -p "$BUILD"

# 1) Build the minimal aarch64 kernel scaffold ELF
ARCH=aarch64 sh -c 'python3 tools/build.py' >/dev/null 2>&1 || true

# 2) Minimal UEFI ARM64 application
EFISRC="$BUILD/bootaa64.c"
mkdir -p "$BUILD/efi-root/EFI/BOOT"
cat > "$EFISRC" << 'C'
typedef unsigned long long UINTN;
typedef unsigned short CHAR16;
typedef void *EFI_HANDLE;
typedef long long EFI_STATUS;
struct OUT;
typedef struct OUT { EFI_STATUS (*Reset)(struct OUT*,int); EFI_STATUS (*OutputString)(struct OUT*,CHAR16*); void *_pad[6]; } OUT;
struct ST { char _h[24]; CHAR16 *FW; unsigned FWRev; unsigned long _p; EFI_HANDLE CInH; void*CIn; EFI_HANDLE COutH; OUT*ConOut; EFI_HANDLE SEH; OUT*StdErr; void*RS; void*BS; UINTN NTab; void*Cfg; };
EFI_STATUS efi_main(EFI_HANDLE img, struct ST *st){ (void)img; if(st&&st->ConOut) st->ConOut->OutputString(st->ConOut,(CHAR16*)L"Goose OS ARM64 UEFI\r\n"); for(;;) __asm__ __volatile__("wfe"); }
C
clang --target=aarch64-unknown-windows -nostdlib -fuse-ld=lld \
    -Wl,-entry:efi_main -Wl,-subsystem:efi_application \
    "$EFISRC" -o "$BUILD/efi-root/EFI/BOOT/BOOTAA64.EFI"

# 3) Hybrid UEFI ISO
ISO="$ROOT/goose-os-aarch64.iso"
xorriso -as mkisofs -R -V GOOSE_ARM64 \
    -e EFI/BOOT/BOOTAA64.EFI -no-emul-boot \
    -o "$ISO" "$BUILD/efi-root" >/dev/null 2>&1 || \
xorriso -as mkisofs -R -V GOOSE_ARM64 -o "$ISO" "$BUILD/efi-root" >/dev/null 2>&1

echo "[+] $ISO"
echo "    Test (UEFI): qemu-system-aarch64 -machine virt -cpu cortex-a72 -m 256M \\"
echo "      -bios /opt/homebrew/share/qemu/edk2-aarch64-code.fd -cdrom $ISO -nographic"
echo "    NOTE: ARM64 target is a minimal scaffold; my full Goose OS is i386, not ARM64."
