#!/bin/sh
# =============================================================================
# Build Option B (Linux kernel + Windows-11 UI ISO) in an x86_64 Linux container.
# =============================================================================
#
# macOS cannot build the Linux kernel directly: the host tools need glibc's
# elf.h and GNU ld.lld, and macOS provides ld64.lld instead (errors like
# "fatal error: 'elf.h' file not found" / "ld64.lld: unknown argument").
# This wrapper runs the real build inside Ubuntu 24.04 under Docker.
#
# Usage:
#   sh tools/build_linux_docker.sh
#   sh tools/build_linux_docker.sh --archs x86_64 --iso
#   sh tools/build_linux_docker.sh --archs "x86_64 x86" --iso
#   CLEAN=1 sh tools/build_linux_docker.sh          # wipe kbuild first
#   RUN=1   sh tools/build_linux_docker.sh          # start QEMU after build
#
# Environment:
#   IMAGE=ubuntu:24.04  ARCHS=x86_64  JOBS=N  CLEAN=auto|0|1  RUN=0|1
#   PLATFORM=linux/amd64 (auto on Apple Silicon)
# =============================================================================
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)

say() { echo "[build-linux-docker] $*"; }
warn() { echo "[build-linux-docker] warning: $*" >&2; }
die() { echo "[build-linux-docker] ERROR: $*" >&2; exit 1; }

IMAGE="${IMAGE:-ubuntu:24.04}"
ARCHS="${ARCHS:-x86_64}"
JOBS="${JOBS:-}"
CLEAN="${CLEAN:-auto}"
RUN="${RUN:-0}"
REISO="${REISO:-0}"
PLATFORM="${PLATFORM:-}"

BUILD_ARGS=""
while [ $# -gt 0 ]; do
    case "$1" in
        -h|--help)
            sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        --reiso) REISO=1 ;;   # rebuild the shell and repackage existing ISOs
        *) BUILD_ARGS="$BUILD_ARGS $1" ;;
    esac
    shift
done
if [ -z "$BUILD_ARGS" ]; then
    BUILD_ARGS=" --archs $ARCHS --iso"
fi

command -v docker >/dev/null 2>&1 \
    || die "docker not found. Install Docker Desktop/OrbStack, or build on a Linux host."

# The kernel source (~1.5 GB) plus out-of-tree build output needs several GB.
# A shell-only repack (--reiso) writes far less.
if [ "$REISO" = 1 ]; then
    need_gb="${NEED_GB:-2}"
else
    need_gb="${NEED_GB:-8}"
fi
avail_kb=$(df -Pk "$ROOT" 2>/dev/null | awk 'NR==2 {print $4}')
if [ -n "$avail_kb" ] && [ "$avail_kb" -lt $((need_gb * 1024 * 1024)) ]; then
    die "not enough disk space in $ROOT: $(($avail_kb / 1024 / 1024)) GB free, ~${need_gb} GB needed.
  Free space, or point the build at another disk:
    LINUX_DIR=/big/disk/linux-src sh tools/build_linux.sh --docker ...
  (Docker container storage is separate, but the kernel source and build
   output live in the repo checkout.)"
fi

if ! docker info >/dev/null 2>&1; then
    die "Docker is not running. Start Docker Desktop (or OrbStack), then retry."
fi

host_arch=$(uname -m 2>/dev/null || echo unknown)
if [ -z "$PLATFORM" ]; then
    case "$host_arch" in
        arm64|aarch64) PLATFORM="linux/amd64" ;;
        *)             PLATFORM="" ;;
    esac
fi

# Remove out-of-tree artifacts produced by a failed macOS build. They contain
# Mach-O host objects that poison the Linux build. Source trees are untouched.
if [ "$CLEAN" = auto ] && [ "$(uname -s 2>/dev/null || echo unknown)" = Darwin ]; then
    for a in $ARCHS; do
        if [ -d "$ROOT/out-linux-$a/kbuild" ]; then
            say "removing macOS build artifacts: out-linux-$a/kbuild"
            rm -rf "$ROOT/out-linux-$a/kbuild"
        fi
    done
elif [ "$CLEAN" = 1 ]; then
    for a in $ARCHS; do
        say "removing build artifacts: out-linux-$a"
        rm -rf "$ROOT/out-linux-$a"
    done
fi

HOST_UID=$(id -u)
HOST_GID=$(id -g)

say "image:    $IMAGE"
say "platform: ${PLATFORM:-native}"
say "args:     $BUILD_ARGS"
say "note:     first run downloads toolchain + kernel source; x86 emulation is slow."

PLATFORM_ARG=""
[ -n "$PLATFORM" ] && PLATFORM_ARG="--platform $PLATFORM"

# shellcheck disable=SC2086
docker run --rm -i \
    $PLATFORM_ARG \
    -e HOST_UID="$HOST_UID" \
    -e HOST_GID="$HOST_GID" \
    -e BUILD_ARGS="$BUILD_ARGS" \
    -e REISO="$REISO" \
    -e WIFI="${WIFI:-0}" \
    -e DEFCONFIG="${DEFCONFIG:-defconfig}" \
    -e WPA_SSID="${WPA_SSID:-${WIFI_SSID:-}}" \
    -e WPA_PSK="${WPA_PSK:-${WIFI_PSK:-${WIFI_PASSWORD:-}}}" \
    -e ARCHS="$ARCHS" \
    -e JOBS="$JOBS" \
    -v "$ROOT":/src \
    -v goose-linux-work:/work \
    -v goose-linux-cargo:/root/.cargo \
    -v goose-linux-rustup:/root/.rustup \
    -w /src \
    "$IMAGE" bash -s <<'CONTAINER'
set -eu
export DEBIAN_FRONTEND=noninteractive

# 32-bit support so the i386 ISO can be built in the same run.
dpkg --add-architecture i386
apt-get update
if [ "$REISO" = 1 ]; then
    # Repacking only rebuilds the shell and the ISO: no kernel toolchain.
    apt-get install -y --no-install-recommends \
        build-essential gcc-multilib libc6-dev-i386 \
        cpio gzip busybox-static grub-pc-bin grub-efi-amd64-bin grub-efi-ia32-bin \
        mtools xorriso curl ca-certificates
else
    apt-get install -y --no-install-recommends \
        build-essential clang lld llvm flex bison bc \
        libelf-dev libssl-dev dwarves \
        cpio gzip xz-utils zstd unzip rsync kmod \
        busybox-static grub-pc-bin grub-efi-amd64-bin grub-efi-ia32-bin mtools xorriso \
        gcc-multilib libc6-dev-i386 \
        curl ca-certificates git
fi
if [ "${WIFI:-0}" = 1 ]; then
    apt-get install -y --no-install-recommends wpa-supplicant iw wireless-tools linux-firmware || true
fi

if [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
. "$HOME/.cargo/env"
rustup target add i686-unknown-linux-gnu 2>/dev/null || true

# The amd64 busybox-static cannot live in a 32-bit initramfs; fetch the i386 one.
if apt-get download busybox-static:i386 >/dev/null 2>&1; then
    mkdir -p /opt/busybox32
    dpkg-deb -x busybox-static_*.deb /opt/busybox32
    rm -f busybox-static_*.deb
    BUSYBOX_X86="$(find /opt/busybox32 -name busybox -type f | head -1)"
    export BUSYBOX_X86
    echo "[container] 32-bit busybox: $BUSYBOX_X86"
fi

# macOS APFS is case-insensitive by default and the kernel tree contains
# files that differ only by case (e.g. xt_TCPMSS.c vs xt_tcpmss.c), which
# collide when extracted on the shared checkout. Keep the source and the
# out-of-tree build inside the container's case-sensitive ext4 volume, and
# copy only the resulting images/ISOs back to /src.
export WORK=/work
mkdir -p "$WORK"

case "$BUILD_ARGS" in
    *--dir*) : ;;   # caller supplied an explicit kernel tree
    *)
        if [ ! -f "$WORK/linux-src-cachyos/Makefile" ] \
            || [ ! -f "$WORK/linux-src-cachyos/Kconfig" ] \
            || [ ! -f "$WORK/linux-src-cachyos/arch/x86/Makefile" ]; then
            sh tools/get_linux_source.sh cachyos "$WORK/linux-src-cachyos"
        fi
        export LINUX_DIR="$WORK/linux-src-cachyos"
        ;;
esac
export OUT_ROOT="$WORK"

if [ "$REISO" = 1 ]; then
    # Rebuild the userspace shell for every arch and repackage the ISOs from
    # the existing kernel build (kernel is untouched).
    # shellcheck disable=SC2086
    sh tools/build_linux.sh --shell-only --archs $ARCHS
    # shellcheck disable=SC2086
    sh tools/build_linux.sh --iso-only --archs $ARCHS
else
    # shellcheck disable=SC2086
    sh tools/build_linux.sh $BUILD_ARGS
fi

for d in "$WORK"/out-linux-*; do
    [ -d "$d" ] || continue
    a=${d##*/out-linux-}
    mkdir -p "/src/out-linux-$a"
    for f in "$d"/bzImage-* "$d"/*.iso; do
        [ -f "$f" ] && cp "$f" "/src/out-linux-$a/"
    done
    if [ -f "$d/rootfs/usr/bin/goose-shell" ]; then
        mkdir -p "/src/out-linux-$a/rootfs/usr/bin"
        cp "$d/rootfs/usr/bin/goose-shell" "/src/out-linux-$a/rootfs/usr/bin/"
    fi
done

# Give the bind-mounted artifacts back to the host user.
chown -R "$HOST_UID:$HOST_GID" \
    /src/out-linux-* \
    /src/linux/goose-shell/target 2>/dev/null || true
CONTAINER

say "build finished."

if [ "$RUN" = 1 ]; then
    exec sh "$HERE/run_linux_qemu.sh" --arch x86_64
fi

cat <<EOF

Artifacts:
  out-linux-x86_64/goose-linux-x86_64.iso   (when --iso was used)
  out-linux-x86_64/bzImage-x86_64
  out-linux-x86_64/rootfs/usr/bin/goose-shell

Run with:
  sh tools/run_linux_qemu.sh
  sh tools/run_linux_vbox.sh
EOF
