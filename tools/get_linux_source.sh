#!/bin/sh
# Fetch a REAL Linux kernel source tree (option B).
#
# The CachyOS/linux-cachyos GitHub repo is only Arch PKGBUILD packaging scripts.
# It has no Makefile/Kconfig, so `make defconfig` inside it fails with:
#   make: *** No rule to make target 'defconfig'.  Stop.
# This helper downloads an actual kernel tree (full Makefile + Kconfig + arch/).
#
# Usage:
#   sh tools/get_linux_source.sh [cachyos|torvalds] [dest]
#
# Examples:
#   sh tools/get_linux_source.sh cachyos  ./linux-src-cachyos
#   sh tools/get_linux_source.sh torvalds ./linux-src-torvalds
#
# Env:
#   LINUX_TARBALL=/path/to/kernel.tar.gz   offline: unpack a local tarball
#   LINUX_VERSION=master                   torvalds branch or tag (default master)
#   CACHYOS_TAG=cachyos-7.3.7-2            pin a CachyOS release (skips API query)
#   FORCE=1                                replace an existing dest
set -eu

KIND="${1:-cachyos}"
DEST="${2:-$PWD/linux-src-$KIND}"
FORCE="${FORCE:-0}"

die() { echo "ERROR: $*" >&2; exit 1; }
say() { echo "[linux-source] $*"; }

case "$DEST" in /*) ;; *) DEST="$PWD/$DEST" ;; esac

if [ -e "$DEST" ] && [ "$FORCE" != 1 ]; then
    die "$DEST already exists (set FORCE=1 to replace)"
fi

TMP="$DEST.tmp.$$"
mkdir -p "$TMP"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

verify_tree() {
    d="$1"
    [ -f "$d/Makefile" ] || return 1
    [ -f "$d/Kconfig" ] || return 1
    [ -f "$d/arch/x86/Makefile" ] || return 1
    [ -f "$d/init/main.c" ] || return 1
    return 0
}

unpack() {
    tarball="$1"
    say "extracting $(basename "$tarball")"
    case "$tarball" in
        *.tar.gz|*.tgz) tar xzf "$tarball" -C "$TMP" ;;
        *.tar.xz)       tar xJf "$tarball" -C "$TMP" ;;
        *.tar.bz2)      tar xjf "$tarball" -C "$TMP" ;;
        *.tar)          tar xf  "$tarball" -C "$TMP" ;;
        *.zip)          unzip -q "$tarball" -d "$TMP" ;;
        *) die "unknown archive type: $tarball" ;;
    esac
    src=$(find "$TMP" -mindepth 1 -maxdepth 1 -type d | head -1)
    [ -n "$src" ] || die "archive had no top-level directory"
    verify_tree "$src" || die "archive is not a Linux kernel tree (no Makefile/Kconfig/arch/x86)"
    # Only replace the old tree after a complete extraction + validation.
    if [ -e "$DEST" ]; then
        say "replacing existing tree: $DEST"
        rm -rf "$DEST"
    fi
    mv "$src" "$DEST"
    rmdir "$TMP" 2>/dev/null || true
    trap - EXIT HUP INT TERM
    say "kernel source: $DEST"
    echo "export LINUX_DIR=\"$DEST\""
}

if [ -n "${LINUX_TARBALL:-}" ]; then
    [ -f "$LINUX_TARBALL" ] || die "LINUX_TARBALL not found: $LINUX_TARBALL"
    unpack "$LINUX_TARBALL"
    exit 0
fi

command -v curl >/dev/null 2>&1 || die "curl is required (or set LINUX_TARBALL)"
FETCH_FLAGS="${CURL_FLAGS:--fL --retry 3 --retry-delay 2}"

download() {
    url="$1"
    out="$2"
    say "downloading $url"
    # shellcheck disable=SC2086
    curl $FETCH_FLAGS "$url" -o "$out" || return 1
    [ -s "$out" ] || return 1
}

TB="$TMP/kernel.tar.gz"

case "$KIND" in
    cachyos)
        # Real source: CachyOS/linux GitHub *releases* (full tree + patches),
        # NOT the linux-cachyos PKGBUILD repo.
        url=""
        if [ -n "${CACHYOS_TAG:-}" ]; then
            url="https://github.com/CachyOS/linux/releases/download/$CACHYOS_TAG/$CACHYOS_TAG.tar.gz"
        fi
        if [ -z "$url" ] && command -v curl >/dev/null 2>&1; then
            say "querying latest CachyOS/linux release"
            if [ -n "${GITHUB_TOKEN:-}" ]; then
                json=$(curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
                        https://api.github.com/repos/CachyOS/linux/releases/latest 2>/dev/null || true)
            else
                json=$(curl -fsSL \
                        https://api.github.com/repos/CachyOS/linux/releases/latest 2>/dev/null || true)
            fi
            url=$(printf '%s\n' "$json" \
                  | grep -o '"browser_download_url"[[:space:]]*:[[:space:]]*"[^"]*\.tar\.gz"' \
                  | head -1 | sed 's/.*"\(https[^"]*\)"/\1/')
        fi
        [ -n "$url" ] || url="https://github.com/CachyOS/linux/archive/refs/heads/master.tar.gz"
        download "$url" "$TB" || die "download failed; set LINUX_TARBALL to an offline kernel tarball"
        ;;
    torvalds)
        v="${LINUX_VERSION:-master}"
        case "$v" in
            v*|master|linux-*) ref="$v" ;;
            *) ref="v$v" ;;
        esac
        download "https://github.com/torvalds/linux/archive/refs/heads/$ref.tar.gz" "$TB" \
            || download "https://github.com/torvalds/linux/archive/refs/tags/$ref.tar.gz" "$TB" \
            || die "download failed for torvalds/linux:$ref"
        ;;
    *)
        die "kind must be 'cachyos' or 'torvalds' (got '$KIND')"
        ;;
esac

unpack "$TB"
