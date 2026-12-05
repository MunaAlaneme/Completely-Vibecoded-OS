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
PLATFORM="${PLATFORM:-}"

BUILD_ARGS=""
while [ $# -gt 0 ]; do
    case "$1" in
        -h|--help)
            sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) BUILD_ARGS="$BUILD_ARGS $1" ;;
    esac
    shift
done
if [ -z "$BUILD_ARGS" ]; then
    BUILD_ARGS=" --archs $ARCHS --iso"
fi

command -v docker >/dev/null 2>&1 \
    || die "docker not found. Install Docker Desktop/OrbStack, or build on a Linux host."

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
    -e JOBS="$JOBS" \
    -v "$ROOT":/src \
    -v goose-linux-cargo:/root/.cargo \
    -v goose-linux-rustup:/root/.rustup \
    -w /src \
    "$IMAGE" bash -s <<'CONTAINER'
set -eu
export DEBIAN_FRONTEND=noninteractive

apt-get update
apt-get install -y --no-install-recommends \
    build-essential clang lld llvm flex bison bc \
    libelf-dev libssl-dev dwarves \
    cpio gzip xz-utils zstd unzip rsync kmod \
    busybox-static grub-pc-bin grub-efi-amd64-bin mtools xorriso \
    curl ca-certificates git

if [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
. "$HOME/.cargo/env"

# shellcheck disable=SC2086
sh tools/build_linux.sh $BUILD_ARGS

# Give the bind-mounted artifacts back to the host user.
chown -R "$HOST_UID:$HOST_GID" \
    /src/out-linux-* \
    /src/linux/goose-shell/target \
    /src/linux-src-* 2>/dev/null || true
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
