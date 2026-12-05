#!/bin/sh
# Compatibility wrapper (option B).
#
# Delegates to the single unified entry point:
#
#   LINUX_DIR=/path/to/kernel-source sh tools/build_linux_combined.sh
#   LINUX_DIR=... ARCHS="x86_64" sh tools/build_linux_combined.sh
#   sh tools/build_linux.sh                 # fetch + both arches + shell
#
# Fetch a real kernel tree first (or let the unified script do it):
#   sh tools/get_linux_source.sh cachyos ./linux-src-cachyos
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ARCHS="${ARCHS:-x86_64 x86}"

exec sh "$HERE/build_linux.sh" --archs "$ARCHS" "$@"
