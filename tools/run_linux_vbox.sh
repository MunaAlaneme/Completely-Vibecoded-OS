#!/bin/sh
# =============================================================================
# Run Goose OS Option B (Linux) in VirtualBox with the Windows-11-style UI.
# =============================================================================
#
# Build the bootable ISO first on a Linux host:
#
#   sh tools/build_linux.sh --archs x86_64 --iso
#
# Then create/start a VirtualBox VM that boots that ISO:
#
#   sh tools/run_linux_vbox.sh                 # x86_64, GUI
#   ARCH=x86 sh tools/run_linux_vbox.sh        # i386
#   VMUI=headless sh tools/run_linux_vbox.sh   # no window
#   RECREATE=1 sh tools/run_linux_vbox.sh      # delete + recreate the VM
#
# Environment:
#   ARCH=x86_64|x86  VM=Goose-OS-Linux-x86_64  MEM=2048  VRAM=128
#   VMUI=gui|headless  VBOXMANAGE=/path/to/VBoxManage
#
# NOTE: VirtualBox cannot run x86/x86_64 guests on Apple Silicon. Use QEMU
#       (tools/run_linux_qemu.sh) there, or run VirtualBox on an Intel/AMD host.
# =============================================================================
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)

say() { echo "[run-linux-vbox] $*"; }
warn() { echo "[run-linux-vbox] warning: $*" >&2; }
die() { echo "[run-linux-vbox] ERROR: $*" >&2; exit 1; }

ARCH="${ARCH:-x86_64}"
MEM="${MEM:-2048}"
VRAM="${VRAM:-128}"
VMUI="${VMUI:-gui}"
RECREATE="${RECREATE:-0}"
ISO="${ISO:-}"

usage() {
    sed -n '2,31p' "$0" | sed 's/^# \{0,1\}//'
    exit 0
}

while [ $# -gt 0 ]; do
    case "$1" in
        --arch)       shift; ARCH="${1:-}" ;;
        --iso)        shift; ISO="${1:-}" ;;
        --mem)        shift; MEM="${1:-}" ;;
        --vram)       shift; VRAM="${1:-}" ;;
        --headless)   VMUI=headless ;;
        --recreate)   RECREATE=1 ;;
        -h|--help)    usage ;;
        *)            die "unknown option: $1 (try --help)" ;;
    esac
    shift
done

case "$ARCH" in
    x86_64|amd64|x64) OSTYPE=Linux26_64; VMDEFAULT="Goose-OS-Linux-x86_64" ;;
    x86|i386|x32)     OSTYPE=Linux26;    VMDEFAULT="Goose-OS-Linux-x86" ;;
    *) die "ARCH must be x86_64 or x86 (got '$ARCH')" ;;
esac
VM="${VM:-$VMDEFAULT}"

host_os=$(uname -s 2>/dev/null || echo unknown)
host_arch=$(uname -m 2>/dev/null || echo unknown)
if [ "$host_os" = Darwin ] && [ "$host_arch" = arm64 ] && [ "${FORCE:-0}" != 1 ]; then
    die "VirtualBox cannot run x86 guests on Apple Silicon.
Use QEMU instead:
  sh tools/run_linux_qemu.sh
or run VirtualBox on an Intel/AMD host. (FORCE=1 overrides this check.)"
fi

VBOXMANAGE="${VBOXMANAGE:-}"
if [ -z "$VBOXMANAGE" ]; then
    if command -v VBoxManage >/dev/null 2>&1; then
        VBOXMANAGE=$(command -v VBoxManage)
    else
        for f in \
            /Applications/VirtualBox.app/Contents/MacOS/VBoxManage \
            /usr/local/bin/VBoxManage \
            /opt/homebrew/bin/VBoxManage \
            /usr/bin/VBoxManage
        do
            [ -x "$f" ] && { VBOXMANAGE="$f"; break; }
        done
    fi
fi
[ -n "$VBOXMANAGE" ] && [ -x "$VBOXMANAGE" ] \
    || die "VBoxManage not found. Install VirtualBox or set VBOXMANAGE=/path/to/VBoxManage."

if [ -z "$ISO" ]; then
    ISO="$ROOT/out-linux-$ARCH/goose-linux-$ARCH.iso"
fi
case "$ISO" in /*) ;; *) ISO="$PWD/$ISO" ;; esac
[ -f "$ISO" ] || die "ISO not found: $ISO
Build it first on a Linux host:
  sh tools/build_linux.sh --archs $ARCH --iso
  (needs: grub-mkrescue xorriso cpio gzip + a static busybox)"

VMFOLDER="$ROOT/out-linux-$ARCH/vbox"
mkdir -p "$VMFOLDER"

vm_exists() {
    "$VBOXMANAGE" showvminfo "$VM" >/dev/null 2>&1
}

if [ "$RECREATE" = 1 ] && vm_exists; then
    say "deleting existing VM: $VM"
    "$VBOXMANAGE" controlvm "$VM" poweroff >/dev/null 2>&1 || true
    sleep 1
    "$VBOXMANAGE" unregistervm "$VM" --delete || die "could not delete VM: $VM"
fi

if vm_exists; then
    say "using existing VM: $VM"
    "$VBOXMANAGE" modifyvm "$VM" \
        --memory "$MEM" \
        --vram "$VRAM" \
        --graphicscontroller vmsvga \
        --accelerate3d off \
        --mouse usbtablet \
        || die "could not update VM settings: $VM (try RECREATE=1)"
else
    say "creating VM: $VM ($OSTYPE) in $VMFOLDER"
    "$VBOXMANAGE" createvm \
        --name "$VM" \
        --ostype "$OSTYPE" \
        --basefolder "$VMFOLDER" \
        --register || die "could not create VM: $VM"

    "$VBOXMANAGE" modifyvm "$VM" \
        --memory "$MEM" \
        --vram "$VRAM" \
        --graphicscontroller vmsvga \
        --accelerate3d off \
        --firmware bios \
        --ioapic on \
        --pae on \
        --boot1 dvd \
        --boot2 none \
        --boot3 none \
        --boot4 none \
        --mouse usbtablet \
        --keyboard ps2 \
        --usb on \
        --usbxhci on \
        --nic1 nat \
        --rtcuseutc on \
        || die "could not configure VM: $VM"

    "$VBOXMANAGE" storagectl "$VM" \
        --name SATA \
        --add sata \
        --controller IntelAhci \
        --portcount 2 \
        --bootable on \
        || die "could not add SATA controller"
fi

# Attach (or replace) the live ISO. The ISO boots an initramfs that starts
# goose-shell --fb automatically, so the Windows-11 UI is the first thing up.
"$VBOXMANAGE" storageattach "$VM" \
    --storagectl SATA \
    --port 0 \
    --device 0 \
    --type dvddrive \
    --medium "$ISO" \
    || die "could not attach ISO: $ISO"

say "iso:     $ISO"
say "memory:  ${MEM}M   vram: ${VRAM}M   graphics: vmsvga"
say "start:   $VMUI"

"$VBOXMANAGE" startvm "$VM" --type "$VMUI"
