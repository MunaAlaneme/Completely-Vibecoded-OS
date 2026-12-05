#!/bin/sh
# Compatibility wrapper (option B).
#
# This used to be the kernel appliance scaffold. It now delegates to the single
# unified entry point so there is one build path:
#
#   LINUX_DIR=/path/to/kernel-source ARCH=x86_64 sh tools/build_linux_appliance.sh
#   LINUX_DIR=/path/to/kernel-source ARCH=x86    sh tools/build_linux_appliance.sh
#
# For the full build (fetch + both arches + userspace shell + optional ISO):
#
#   sh tools/build_linux.sh
#
# LINUX_DIR must be a real Linux source tree (Makefile/Kconfig/arch/x86). The
# CachyOS/linux-cachyos repo is PKGBUILD packaging only; fetch real sources with
# tools/get_linux_source.sh.
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ARCH="${ARCH:-x86_64}"

exec sh "$HERE/build_linux.sh" --kernel-only --archs "$ARCH" "$@"
