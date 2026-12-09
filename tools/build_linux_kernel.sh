#!/bin/sh
# Low-level Linux kernel build worker (option B).
#
# Builds one architecture out-of-tree and stages modules. Normally invoked by
# tools/build_linux.sh; kept separate so the unified script and the legacy
# tools/build_linux_appliance.sh wrapper share one implementation.
#
#   LINUX_DIR=/path/to/kernel-source ARCH=x86_64 sh tools/build_linux_appliance.sh
#   LINUX_DIR=/path/to/kernel-source ARCH=x86    sh tools/build_linux_appliance.sh
#
# IMPORTANT: LINUX_DIR must be an actual Linux *source tree* (contains Makefile,
# Kconfig, arch/x86). The CachyOS/linux-cachyos repo is only PKGBUILD packaging
# scripts and cannot be built directly; use tools/get_linux_source.sh to fetch
# a real tree:
#
#   sh tools/get_linux_source.sh cachyos ./linux-src-cachyos
#   LINUX_DIR=$PWD/linux-src-cachyos ARCH=x86_64 sh tools/build_linux_appliance.sh
#
# Requires: GNU make >= 3.82 (kernel), clang/LLVM (LLVM=1), flex, bison, bc,
#           elfutils (libelf), openssl headers, cpio, gzip; Buildroot/Yocto +
#           GRUB for the final ISO (not automated here).
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

die() { echo "ERROR: $*" >&2; exit 1; }
say() { echo "[linux-appliance] $*"; }

ARCH="${ARCH:-x86_64}"
LINUX_DIR="${LINUX_DIR:-}"
if [ -z "${GMAKE:-}" ] && command -v gmake >/dev/null 2>&1; then
    GMAKE=gmake
fi
GMAKE="${GMAKE:-make}"
TOOLCHAIN="${TOOLCHAIN:-llvm}"
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc 2>/dev/null || echo 4)}"
OUT="${OUT:-$PWD/out-linux-$ARCH}"

[ -n "$LINUX_DIR" ] || die "set LINUX_DIR to a real Linux kernel source tree (not the PKGBUILD repo)"
case "$LINUX_DIR" in /*) ;; *) LINUX_DIR="$PWD/$LINUX_DIR" ;; esac
[ -d "$LINUX_DIR" ] || die "LINUX_DIR does not exist: $LINUX_DIR"

# ---- validate that this really is a kernel source tree --------------------
if [ ! -f "$LINUX_DIR/Makefile" ] || [ ! -f "$LINUX_DIR/Kconfig" ] || [ ! -f "$LINUX_DIR/arch/x86/Makefile" ]; then
    echo "" >&2
    echo "Not a Linux kernel source tree: $LINUX_DIR" >&2
    echo "  missing: Makefile / Kconfig / arch/x86/Makefile" >&2
    if [ -f "$LINUX_DIR/PKGBUILD" ] || [ -n "$(find "$LINUX_DIR" -maxdepth 2 -name PKGBUILD -print -quit 2>/dev/null)" ]; then
        echo "" >&2
        echo "This looks like the CachyOS *packaging* repo (PKGBUILD only)." >&2
        echo "It has no kernel sources, which is why you saw:" >&2
        echo "  make: *** No rule to make target 'defconfig'.  Stop." >&2
        echo "" >&2
        echo "Fetch the real kernel source, then build:" >&2
        echo "  sh tools/get_linux_source.sh cachyos ./linux-src-cachyos" >&2
        echo "  LINUX_DIR=\$PWD/linux-src-cachyos ARCH=$ARCH sh tools/build_linux_appliance.sh" >&2
        echo "" >&2
        echo "or torvalds/linux:" >&2
        echo "  sh tools/get_linux_source.sh torvalds ./linux-src-torvalds" >&2
        echo "  LINUX_DIR=\$PWD/linux-src-torvalds ARCH=$ARCH sh tools/build_linux_appliance.sh" >&2
    else
        echo "Point LINUX_DIR at a torvalds/linux or CachyOS/linux source checkout." >&2
        echo "  sh tools/get_linux_source.sh cachyos ./linux-src-cachyos" >&2
    fi
    exit 2
fi

case "$ARCH" in
    x86_64|amd64) KARCH=x86_64; IMG=bzImage ;;
    x86|i386)     KARCH=i386;   IMG=bzImage ;;
    *) die "ARCH must be x86_64 or x86 (got '$ARCH')" ;;
esac

# ---- tool checks ----------------------------------------------------------
if ! "$GMAKE" --version 2>/dev/null | head -1 | grep -qi 'gnu make'; then
    die "'$GMAKE' is not GNU make. Linux needs GNU make >= 3.82 (e.g. GMAKE=/path/to/gmake)."
fi
if ! "$GMAKE" --version 2>/dev/null | head -1 | awk '
        $1=="GNU" && $2=="Make" { split($3,a,"."); exit !(a[1]>3 || (a[1]==3 && a[2]>=82)) }
        { exit 1 }'; then
    die "GNU make >= 3.82 required (found '$("$GMAKE" --version 2>/dev/null | head -1)'). macOS: brew install make and use GMAKE=gmake."
fi

MAKE_ARGS="ARCH=$KARCH"
if [ "$TOOLCHAIN" = "llvm" ]; then
    missing=""
    for t in clang ld.lld llvm-ar llvm-nm llvm-objcopy llvm-strip; do
        command -v "$t" >/dev/null 2>&1 || missing="$missing $t"
    done
    [ -z "$missing" ] || die "missing LLVM tools:$missing (install clang/LLVM, or TOOLCHAIN=gcc CROSS_COMPILE=...)"
    MAKE_ARGS="$MAKE_ARGS LLVM=1"
else
    [ "$TOOLCHAIN" = "gcc" ] || die "TOOLCHAIN must be 'llvm' or 'gcc'"
    [ -n "${CROSS_COMPILE:-}" ] && MAKE_ARGS="$MAKE_ARGS CROSS_COMPILE=$CROSS_COMPILE"
fi

for t in flex bison bc cpio gzip; do
    command -v "$t" >/dev/null 2>&1 || say "warning: '$t' not found (kernel build may fail)"
done

# ---- build (out-of-tree, never pollutes the source) ----------------------
KBUILD_OUT="${KBUILD_OUT:-$OUT/kbuild}"
ROOTFS="$OUT/rootfs"
mkdir -p "$KBUILD_OUT" "$ROOTFS"

say "kernel: $LINUX_DIR"
say "arch:   $KARCH (toolchain: $TOOLCHAIN), output: $KBUILD_OUT, jobs: $JOBS"

# shellcheck disable=SC2086
DEFCONFIG="${DEFCONFIG:-defconfig}"   # e.g. cachyos_defconfig when the CachyOS tree ships it
"$GMAKE" -C "$LINUX_DIR" O="$KBUILD_OUT" $MAKE_ARGS "$DEFCONFIG" || {
    echo "" >&2
    echo "defconfig failed. Common causes:" >&2
    echo "  - LINUX_DIR is not a kernel source tree (needs Makefile/Kconfig/arch/x86)" >&2
    echo "  - GNU make < 3.82 (macOS: brew install make; GMAKE=gmake)" >&2
    echo "  - missing host deps: flex bison bc libelf-dev libssl-dev" >&2
    exit 1
}
# Merge the UI fragment: guarantees a framebuffer (/dev/fb0) and evdev input
# for the Windows-11-style shell on QEMU, VirtualBox and VMware displays.
UI_FRAGMENT="${UI_CONFIG:-$HERE/linux_ui.config}"
if [ -f "$UI_FRAGMENT" ]; then
    say "merging UI config fragment: $UI_FRAGMENT"
    printf '\n' >> "$KBUILD_OUT/.config"
    cat "$UI_FRAGMENT" >> "$KBUILD_OUT/.config"
    # Wi-Fi is optional (large): merge only when WIFI=1.
    if [ "${WIFI:-0}" = 1 ] && [ -f "$HERE/linux_wifi.config" ]; then
        say "merging Wi-Fi config fragment (WIFI=1)"
        cat "$HERE/linux_wifi.config" >> "$KBUILD_OUT/.config"
    fi
    # olddefconfig resolves duplicate symbols and drops unavailable ones.
    # shellcheck disable=SC2086
    "$GMAKE" -C "$LINUX_DIR" O="$KBUILD_OUT" $MAKE_ARGS olddefconfig || {
        echo "warning: olddefconfig failed; continuing with the merged .config" >&2
    }
else
    say "warning: UI config fragment not found: $UI_FRAGMENT"
fi

# shellcheck disable=SC2086
"$GMAKE" -C "$LINUX_DIR" O="$KBUILD_OUT" $MAKE_ARGS -j"$JOBS" "$IMG" modules || {
    echo "" >&2
    echo "kernel build failed. Check the compiler output above (clang/LLVM, flex, bison, bc, libelf)." >&2
    exit 1
}
# shellcheck disable=SC2086
"$GMAKE" -C "$LINUX_DIR" O="$KBUILD_OUT" $MAKE_ARGS modules_install INSTALL_MOD_PATH="$ROOTFS"

KIMG="$KBUILD_OUT/arch/x86/boot/bzImage"
[ -f "$KIMG" ] || die "expected kernel image not found: $KIMG"
cp "$KIMG" "$OUT/bzImage-$ARCH"

say "kernel image: $OUT/bzImage-$ARCH"
say "modules:      $ROOTFS"
echo ""
echo "Kernel build complete for $ARCH."
echo "The unified entry point (tools/build_linux.sh) also builds and stages the"
echo "Windows-11-style userspace shell (linux/goose-shell) into the rootfs."
echo "Run: sh tools/build_linux.sh            # both arches + shell"
echo "     sh tools/build_linux.sh --iso      # also attempt an ISO if tools exist"
