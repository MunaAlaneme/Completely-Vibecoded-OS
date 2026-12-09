#!/bin/sh
# =============================================================================
# Option B: one combined Linux build path
# =============================================================================
#
# Builds the real CachyOS/torvalds Linux kernel (x86_64 + x86), out of tree,
# with clang/LLVM, then builds and stages the Windows-11-style userspace shell
# (linux/goose-shell) into each rootfs. This is the single entry point; the old
# tools/build_linux_appliance.sh and tools/build_linux_combined.sh delegate here.
#
# Quick start (on Linux, or on macOS with GNU make + LLVM installed):
#
#   sh tools/build_linux.sh                 # fetch + both arches + shell
#   sh tools/build_linux.sh --fetch-only    # just download kernel sources
#   sh tools/build_linux.sh --check         # report missing prerequisites
#   sh tools/build_linux.sh --archs x86_64  # one architecture
#   sh tools/build_linux.sh --shell-only    # build/verify the shell only
#   sh tools/build_linux.sh --iso           # best-effort bootable UI ISO
#   sh tools/build_linux.sh --iso-only      # repackage an existing build
#   sh tools/build_linux.sh --docker        # build in an x86_64 Linux container
#
# The ISO boots straight into the Windows-11-style shell. Run it with:
#   sh tools/run_linux_qemu.sh              # QEMU window
#   sh tools/run_linux_vbox.sh              # VirtualBox window
#
# With an existing real kernel tree:
#
#   LINUX_DIR=$PWD/linux-src-cachyos sh tools/build_linux.sh
#
# Requirements: GNU make >= 3.82, clang/LLVM (LLVM=1), flex, bison, bc, cpio,
# gzip, elfutils/libelf, openssl headers, Rust + Cargo. A full distro rootfs
# (Buildroot/Yocto) and GRUB are still required for the final 4 GB+ installer.
#
# Outputs:
#   out-linux-x86_64/{bzImage-x86_64, kbuild/, rootfs/, goose-linux-x86_64.iso}
#   out-linux-x86/{bzImage-x86, kbuild/, rootfs/, goose-linux-x86.iso}
# =============================================================================
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
SHELL_DIR="$ROOT/linux/goose-shell"
# Where kernel source + build output live. macOS APFS is case-insensitive by
# default, which corrupts kernel trees (files differing only by case), so the
# Docker path points this at a case-sensitive ext4 volume inside the VM.
OUT_ROOT="${OUT_ROOT:-$ROOT}"

say() { echo "[build-linux] $*"; }
warn() { echo "[build-linux] warning: $*" >&2; }
die() { echo "[build-linux] ERROR: $*" >&2; exit 1; }

# ------------------------------------------------------------------ defaults
ARCHS="${ARCHS:-x86_64 x86}"
KIND="${KIND:-cachyos}"
LINUX_DIR="${LINUX_DIR:-}"
DO_FETCH=auto
DO_KERNEL=1
DO_SHELL=1
DO_ISO=0
ISO_ONLY=0
CHECK=0
FETCH_ONLY=0
JOBS="${JOBS:-$( (sysctl -n hw.ncpu 2>/dev/null) || nproc 2>/dev/null || echo 4)}"

usage() {
    sed -n '2,36p' "$0" | sed 's/^# \{0,1\}//'
    exit 0
}

# ------------------------------------------------------------- arg parsing
while [ $# -gt 0 ]; do
    case "$1" in
        --fetch)       DO_FETCH=1 ;;
        --no-fetch)    DO_FETCH=0 ;;
        --fetch-only)  FETCH_ONLY=1; DO_FETCH=1; DO_KERNEL=0; DO_SHELL=0 ;;
        --kernel-only) DO_KERNEL=1; DO_SHELL=0; DO_ISO=0 ;;
        --shell-only)  DO_KERNEL=0; DO_SHELL=1; DO_FETCH=0 ;;
        --no-shell)    DO_SHELL=0 ;;
        --iso)         DO_ISO=1 ;;
        --iso-only)    ISO_ONLY=1; DO_KERNEL=0; DO_SHELL=0; DO_FETCH=0; DO_ISO=1 ;;
        --docker)      shift; exec sh "$HERE/build_linux_docker.sh" "$@" ;;
        --all)         DO_KERNEL=1; DO_SHELL=1 ;;
        --check)       CHECK=1 ;;
        --kind)        shift; KIND="${1:-}"; [ -n "$KIND" ] || die "--kind needs a value" ;;
        --dir)         shift; LINUX_DIR="${1:-}"; [ -n "$LINUX_DIR" ] || die "--dir needs a value" ;;
        --archs)
            # Accept one or more architectures: --archs "x86_64 x86"
            ARCHS=""
            while [ $# -gt 1 ] && [ "${2#-}" = "$2" ]; do
                ARCHS="$ARCHS $2"
                shift
            done
            ARCHS="${ARCHS# }"
            [ -n "$ARCHS" ] || die "--archs needs a value"
            ;;
        --jobs)        shift; JOBS="${1:-}"; [ -n "$JOBS" ] || die "--jobs needs a value" ;;
        -h|--help)     usage ;;
        *)             die "unknown option: $1 (try --help)" ;;
    esac
    shift
done

# `all` = every supported appliance architecture (x86 + x64). ARM is not part
# of Option B. Accept common aliases while keeping output names canonical.
if [ "$ARCHS" = "all" ]; then ARCHS="x86_64 x86"; fi
_normalized_archs=""
for _a in $ARCHS; do
    case "$_a" in
        x64|amd64) _a=x86_64 ;;
        x32|i386)  _a=x86 ;;
        arm64|aarch64|arm32|arm|armhf) die "ARM architecture '$_a' is not supported; use ARCHS=all for x86 + x64" ;;
    esac
    case " $_normalized_archs " in *" $_a "*) ;; *) _normalized_archs="$_normalized_archs $_a" ;; esac
done
ARCHS="${_normalized_archs# }"
[ -n "$ARCHS" ] || ARCHS="x86_64 x86"

case "$KIND" in cachyos|torvalds) ;; *) die "kind must be cachyos or torvalds (got '$KIND')" ;; esac

abspath() {
    case "$1" in
        /*) printf '%s\n' "$1" ;;
        *)  printf '%s\n' "$PWD/$1" ;;
    esac
}
[ -n "$LINUX_DIR" ] && LINUX_DIR=$(abspath "$LINUX_DIR")

# macOS ships ld64.lld and no glibc elf.h, so the kernel's host tools cannot
# build there. Fail fast with the working path instead of a 200-line error.
HOST_OS=$(uname -s 2>/dev/null || echo unknown)
if [ "$HOST_OS" = Darwin ] && [ "$DO_KERNEL" = 1 ] && [ "$CHECK" = 0 ] \
    && [ "${ALLOW_UNSUPPORTED_HOST:-0}" != 1 ]; then
    die "the Linux kernel cannot be built with the macOS host toolchain
  (errors: 'elf.h' file not found / ld64.lld: unknown argument '--fatal-warnings').

Build it in an x86_64 Linux container instead:
  sh tools/build_linux.sh --docker --archs x86_64 --iso
  # or directly:
  sh tools/build_linux_docker.sh --archs x86_64 --iso

Then run the ISO on macOS with:
  sh tools/run_linux_qemu.sh

(Set ALLOW_UNSUPPORTED_HOST=1 only if you have a working Linux cross toolchain.)"
fi

valid_tree() {
    [ -f "$1/Makefile" ] && [ -f "$1/Kconfig" ] && [ -f "$1/arch/x86/Makefile" ]
}

find_make() {
    if [ -n "${GMAKE:-}" ]; then
        printf '%s\n' "$GMAKE"
    elif command -v gmake >/dev/null 2>&1; then
        echo gmake
    else
        echo make
    fi
}

make_ok() {
    m="$1"
    "$m" --version 2>/dev/null | head -1 | grep -qi 'gnu make' || return 1
    "$m" --version 2>/dev/null | head -1 | awk '
        $1=="GNU" && $2=="Make" { split($3,a,"."); exit !(a[1]>3 || (a[1]==3 && a[2]>=82)) }
        { exit 1 }'
}

host_triple() {
    rustc -vV 2>/dev/null | sed -n 's/^host: //p'
}

target_for_arch() {
    case "$1" in
        x86_64|amd64) echo x86_64-unknown-linux-gnu ;;
        x86|i386)     echo i686-unknown-linux-gnu ;;
        *)            return 1 ;;
    esac
}

# ------------------------------------------------------------------- checks
run_check() {
    status=0
    echo "Option B prerequisite check"
    echo "  repo:        $ROOT"
    echo "  kernel kind: $KIND"
    echo "  archs:       $ARCHS"

    if [ -n "$LINUX_DIR" ] && valid_tree "$LINUX_DIR"; then
        echo "  kernel src:  $LINUX_DIR  [ok]"
    else
        echo "  kernel src:  ${LINUX_DIR:-<not set>}  [missing]"
        echo "               fetch with: sh tools/get_linux_source.sh $KIND ./linux-src-$KIND"
        [ "$DO_KERNEL" = 1 ] && status=1
    fi

    m=$(find_make)
    if make_ok "$m"; then
        echo "  make:        $m  $("$m" --version 2>/dev/null | head -1)  [ok]"
    else
        echo "  make:        $m  $("$m" --version 2>/dev/null | head -1)  [need GNU make >= 3.82]"
        echo "               macOS: brew install make; then GMAKE=gmake"
        [ "$DO_KERNEL" = 1 ] && status=1
    fi

    missing=""
    for t in clang ld.lld llvm-ar llvm-nm llvm-objcopy llvm-strip; do
        command -v "$t" >/dev/null 2>&1 || missing="$missing $t"
    done
    if [ -z "$missing" ]; then
        echo "  llvm:        clang + LLVM tools  [ok]"
    else
        echo "  llvm:        missing:$missing"
        [ "$DO_KERNEL" = 1 ] && status=1
    fi

    tmissing=""
    for t in flex bison bc cpio gzip; do
        command -v "$t" >/dev/null 2>&1 || tmissing="$tmissing $t"
    done
    [ -z "$tmissing" ] && echo "  host tools:  flex bison bc cpio gzip  [ok]" \
                        || echo "  host tools:  missing:$tmissing"

    if command -v cargo >/dev/null 2>&1 && command -v rustc >/dev/null 2>&1; then
        echo "  rust:        $(rustc --version 2>/dev/null)  host $(host_triple)"
    else
        echo "  rust:        cargo/rustc not found  [needed for the shell]"
        [ "$DO_SHELL" = 1 ] && status=1
    fi

    if [ "$DO_ISO" = 1 ]; then
        imiss=""
        for t in grub-mkrescue xorriso cpio gzip; do
            command -v "$t" >/dev/null 2>&1 || imiss="$imiss $t"
        done
        [ -z "$imiss" ] && echo "  iso tools:   grub-mkrescue xorriso cpio gzip  [ok]" \
                         || echo "  iso tools:   missing:$imiss (ISO step will be skipped)"
    fi

    echo ""
    if [ "$status" = 0 ]; then
        echo "All critical checks passed."
    else
        echo "Some prerequisites are missing (see above)."
    fi
    return "$status"
}

# -------------------------------------------------------------------- fetch
fetch_kernel() {
    if [ -z "$LINUX_DIR" ]; then
        LINUX_DIR="$OUT_ROOT/linux-src-$KIND"
    fi
    if valid_tree "$LINUX_DIR"; then
        return 0
    fi
    [ "$DO_FETCH" = 0 ] && die "no kernel source at $LINUX_DIR and --no-fetch was given"
    say "fetching $KIND kernel source into $LINUX_DIR"
    if [ -e "$LINUX_DIR" ]; then
        FORCE=1 sh "$HERE/get_linux_source.sh" "$KIND" "$LINUX_DIR" \
            || die "could not fetch kernel source"
    else
        sh "$HERE/get_linux_source.sh" "$KIND" "$LINUX_DIR" \
            || die "could not fetch kernel source"
    fi
    valid_tree "$LINUX_DIR" || die "fetched tree is not a kernel source tree: $LINUX_DIR"
}

# -------------------------------------------------------------------- shell
# Build linux/goose-shell and stage it into a rootfs. On a non-Linux host the
# shell is built natively (for headless PPM verification) and not staged.
build_shell() {
    arch="$1"
    rootfs="$2"
    [ "$DO_SHELL" = 1 ] || return 0

    command -v cargo >/dev/null 2>&1 || { warn "cargo not found; skipping shell"; return 0; }

    host_os=$(uname -s 2>/dev/null || echo unknown)
    host=$(host_triple)
    target=$(target_for_arch "$arch" || echo "")

    if [ "$host_os" != "Linux" ]; then
        say "non-Linux host: building shell natively for verification (not staged)"
        ( cd "$ROOT" && cargo build --release --manifest-path linux/goose-shell/Cargo.toml )
        return 0
    fi

    targarg=""
    bindir="$SHELL_DIR/target/release"
    if [ -n "$target" ] && [ "$target" != "$host" ]; then
        if command -v rustup >/dev/null 2>&1 \
            && rustup target list --installed 2>/dev/null | grep -qx "$target"; then
            targarg="--target $target"
            bindir="$SHELL_DIR/target/$target/release"
        else
            warn "Rust target $target not installed; shell for $arch not staged"
            warn "  rustup target add $target"
            return 0
        fi
    fi

    say "building goose-shell for $arch${target:+ ($target)}"
    # Static link so the binary also works in a minimal initramfs/rootfs.
    ( cd "$ROOT" && RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static" \
        cargo build --release --manifest-path linux/goose-shell/Cargo.toml $targarg )

    bin="$bindir/goose-shell"
    [ -f "$bin" ] || { warn "shell binary not found: $bin"; return 0; }

    mkdir -p "$rootfs/usr/bin" "$rootfs/etc/systemd/system" "$rootfs/etc/init.d"
    cp "$bin" "$rootfs/usr/bin/goose-shell"
    chmod 0755 "$rootfs/usr/bin/goose-shell"

    cat > "$rootfs/usr/bin/goose-session" <<'EOF'
#!/bin/sh
# Launch the Windows-11-style Goose Shell on the Linux framebuffer.
exec /usr/bin/goose-shell --fb "$@"
EOF
    chmod 0755 "$rootfs/usr/bin/goose-session"

    cat > "$rootfs/etc/systemd/system/goose-shell.service" <<'EOF'
[Unit]
Description=Goose Shell (Windows-11-style userspace shell)
After=systemd-user-sessions.service

[Service]
ExecStart=/usr/bin/goose-shell --fb
Restart=always
RestartSec=1
TTYPath=/dev/tty1
StandardInput=tty
StandardOutput=journal

[Install]
WantedBy=graphical.target
EOF

    cat > "$rootfs/etc/init.d/S99goose" <<'EOF'
#!/bin/sh
# BusyBox/SysV init hook: start Goose Shell on tty1.
case "$1" in
  start)
    echo "Starting Goose Shell"
    setsid /usr/bin/goose-shell --fb </dev/tty1 >/dev/tty1 2>&1 &
    ;;
  stop)
    killall goose-shell 2>/dev/null || true
    ;;
esac
EOF
    chmod 0755 "$rootfs/etc/init.d/S99goose"

    say "staged shell -> $rootfs/usr/bin/goose-shell"
}

# ---------------------------------------------------------------- optional ISO
# Copy a dynamically linked binary + its shared libraries into an initramfs rootfs.
copy_bin_with_libs() {
    src="$1"; root="$2"; name="${3:-$(basename "$src")}"
    [ -x "$src" ] || return 1
    mkdir -p "$root/bin" "$root/lib" "$root/lib64"
    cp "$src" "$root/bin/$name" 2>/dev/null || return 1
    chmod 0755 "$root/bin/$name" 2>/dev/null || true
    if command -v ldd >/dev/null 2>&1; then
        ldd "$src" 2>/dev/null | while IFS= read -r line; do
            lib=$(printf '%s
' "$line" | sed -n 's/.*=> \([^ ]*\).*/\1/p')
            [ -n "$lib" ] || lib=$(printf '%s
' "$line" | sed -n 's/^[[:space:]]*\(\/[^ ]*\).*/\1/p')
            [ -n "$lib" ] && [ -f "$lib" ] || continue
            dest="$root$lib"
            mkdir -p "$(dirname "$dest")"
            cp "$lib" "$dest" 2>/dev/null || true
        done
    fi
    return 0
}

# Best effort: needs a busybox binary, a static goose-shell, and grub/xorriso.
build_iso() {
    arch="$1"
    out="$OUT_ROOT/out-linux-$arch"
    rootfs="$out/rootfs"
    iso="$out/goose-linux-$arch.iso"

    imiss=""
    for t in grub-mkrescue xorriso cpio gzip; do
        command -v "$t" >/dev/null 2>&1 || imiss="$imiss $t"
    done
    # A 32-bit initramfs needs a 32-bit busybox. Allow per-arch overrides:
    #   BUSYBOX_X86_64=/path/to/busybox BUSYBOX_X86=/path/to/busybox32 ...
    case "$arch" in
        x86_64) busybox="${BUSYBOX_X86_64:-${BUSYBOX:-}}" ;;
        x86)    busybox="${BUSYBOX_X86:-${BUSYBOX:-}}" ;;
        *)      busybox="${BUSYBOX:-}" ;;
    esac
    if [ -z "$busybox" ]; then
        busybox="$(command -v busybox 2>/dev/null || true)"
    fi
    if [ -z "$busybox" ] && [ -x "$rootfs/bin/busybox" ]; then
        busybox="$rootfs/bin/busybox"
    fi
    if [ -n "$imiss" ]; then
        warn "ISO skipped for $arch: missing$imiss"
        return 0
    fi
    if [ -z "$busybox" ]; then
        warn "ISO skipped for $arch: no busybox (install busybox-static)"
        return 0
    fi
    [ -f "$out/bzImage-$arch" ] || { warn "ISO skipped: $out/bzImage-$arch missing"; return 0; }
    [ -f "$rootfs/usr/bin/goose-shell" ] || { warn "ISO skipped: staged shell missing"; return 0; }

    ir="$out/iso-root-$arch"
    rm -rf "$ir"
    mkdir -p "$ir/boot/grub" "$out/initramfs-$arch/bin" "$out/initramfs-$arch/usr/bin" \
             "$out/initramfs-$arch/dev" "$out/initramfs-$arch/proc" "$out/initramfs-$arch/sys" \
             "$out/initramfs-$arch/tmp" "$out/initramfs-$arch/mnt" "$out/initramfs-$arch/mnt/disk"

    cp "$rootfs/usr/bin/goose-shell" "$out/initramfs-$arch/usr/bin/goose-shell"
    cp "$busybox" "$out/initramfs-$arch/bin/busybox"
    chmod 0755 "$out/initramfs-$arch/bin/busybox" "$out/initramfs-$arch/usr/bin/goose-shell"

    # Built-in Browser HTTPS needs a TLS-capable fetcher. Bundle curl/wget when available.
    mkdir -p "$out/initramfs-$arch/etc/ssl/certs"
    if [ -f /etc/ssl/certs/ca-certificates.crt ]; then
        cp /etc/ssl/certs/ca-certificates.crt "$out/initramfs-$arch/etc/ssl/certs/ca-certificates.crt" 2>/dev/null || true
    elif [ -f /etc/ssl/certs/ca-bundle.crt ]; then
        cp /etc/ssl/certs/ca-bundle.crt "$out/initramfs-$arch/etc/ssl/certs/ca-certificates.crt" 2>/dev/null || true
    fi
    if command -v curl >/dev/null 2>&1; then
        curl_src=$(command -v curl)
        copy_bin_with_libs "$curl_src" "$out/initramfs-$arch" curl || true
        mkdir -p "$out/initramfs-$arch/usr/bin"
        cp "$out/initramfs-$arch/bin/curl" "$out/initramfs-$arch/usr/bin/curl" 2>/dev/null || true
    fi
    if command -v wget >/dev/null 2>&1; then
        wget_src=$(command -v wget)
        copy_bin_with_libs "$wget_src" "$out/initramfs-$arch" wget || true
        mkdir -p "$out/initramfs-$arch/usr/bin"
        cp "$out/initramfs-$arch/bin/wget" "$out/initramfs-$arch/usr/bin/wget" 2>/dev/null || true
    fi

    cat > "$out/initramfs-$arch/init" <<'EOF'
#!/bin/busybox sh
/bin/busybox --install -s
mount -t proc proc /proc 2>/dev/null || true
mount -t sysfs sys /sys 2>/dev/null || true
mount -t devtmpfs dev /dev 2>/dev/null || true
mount -t tmpfs tmp /tmp 2>/dev/null || true

# Persistent storage: mount first formatted disk/USB/virtio volume read-write at /mnt/disk.
mkdir -p /mnt/disk
for dev in /dev/vda1 /dev/vda /dev/sda1 /dev/sda /dev/hda1 /dev/hda /dev/mmcblk0p1 /dev/mmcblk0 /dev/sdb1 /dev/sdb; do
    [ -b "$dev" ] || continue
    if mount -o rw "$dev" /mnt/disk 2>/dev/null; then
        echo "mounted $dev at /mnt/disk" >/dev/tty 2>/dev/null || true
        break
    fi
done

# Optional Wi-Fi / networking. Build with WIFI=1. Real adapters need driver +
# firmware + optional WPA_SSID/WPA_PSK. QEMU/VirtualBox usually have no Wi-Fi.
mkdir -p /run/wpa_supplicant
if command -v wpa_supplicant >/dev/null 2>&1; then
    for w in /sys/class/net/*; do
        [ -d "$w/wireless" ] || continue
        iface=${w##*/}
        ip link set "$iface" up 2>/dev/null || true
        wpa_supplicant -B -i "$iface" -c /etc/wpa_supplicant.conf -C /run/wpa_supplicant 2>/dev/null || true
        if command -v udhcpc >/dev/null 2>&1; then
            (udhcpc -i "$iface" -n -q -t 8 -T 3 2>/dev/null || true) &
        fi
    done
fi

# .exe support: hand PE binaries to Wine when it is installed in the rootfs.
mount -t binfmt_misc binfmt_misc /proc/sys/fs/binfmt_misc 2>/dev/null || true
if [ -x /usr/bin/wine ] && [ -d /proc/sys/fs/binfmt_misc ]; then
    echo ':wine:M::MZ::/usr/bin/wine:' > /proc/sys/fs/binfmt_misc/register 2>/dev/null || true
fi
exec /usr/bin/goose-shell --fb
EOF
    chmod 0755 "$out/initramfs-$arch/init"

    if [ "${WIFI:-0}" = 1 ]; then
        mkdir -p "$out/initramfs-$arch/etc" "$out/initramfs-$arch/lib/firmware" "$out/initramfs-$arch/run/wpa_supplicant"
        for cmd in wpa_supplicant wpa_cli iw; do
            cmd_src=""
            for d in /sbin /usr/sbin /bin /usr/bin; do [ -x "$d/$cmd" ] && { cmd_src="$d/$cmd"; break; }; done
            if [ -n "$cmd_src" ]; then copy_bin_with_libs "$cmd_src" "$out/initramfs-$arch" "$cmd" || true; fi
        done
        if [ -d /lib/firmware ]; then
            cp -R /lib/firmware/. "$out/initramfs-$arch/lib/firmware/" 2>/dev/null || true
        elif [ -d /usr/lib/firmware ]; then
            cp -R /usr/lib/firmware/. "$out/initramfs-$arch/lib/firmware/" 2>/dev/null || true
        fi
        if [ -f /etc/wpa_supplicant.conf ]; then
            cp /etc/wpa_supplicant.conf "$out/initramfs-$arch/etc/wpa_supplicant.conf" 2>/dev/null || true
        else
            {
                echo "ctrl_interface=DIR=/run/wpa_supplicant"
                echo "update_config=1"
                wifi_ssid="${WPA_SSID:-${WIFI_SSID:-}}"
                wifi_psk="${WPA_PSK:-${WIFI_PSK:-${WIFI_PASSWORD:-}}}"
                if [ -n "$wifi_ssid" ]; then
                    esc_ssid=$(printf '%s' "$wifi_ssid" | sed 's/\\/\\\\/g; s/"/\\"/g')
                    echo "network={"
                    printf '  ssid="%s"\n' "$esc_ssid"
                    if [ -n "$wifi_psk" ]; then
                        esc_psk=$(printf '%s' "$wifi_psk" | sed 's/\\/\\\\/g; s/"/\\"/g')
                        printf '  psk="%s"\n' "$esc_psk"
                    else
                        echo "  key_mgmt=NONE"
                    fi
                    echo "}"
                fi
            } > "$out/initramfs-$arch/etc/wpa_supplicant.conf"
        fi
    fi

    ( cd "$out/initramfs-$arch" && find . -print | cpio -o -H newc 2>/dev/null | gzip -9 ) \
        > "$ir/boot/initrd.img"
    cp "$out/bzImage-$arch" "$ir/boot/vmlinuz"

    # timeout=0 + quiet: no menu flash and no kernel log lines on screen;
    # the shell paints immediately. The verbose entry is for debugging.
    cat > "$ir/boot/grub/grub.cfg" <<EOF
set default=0
set timeout=0
set gfxpayload=keep
insmod all_video
menuentry "Goose OS (Linux $arch) - Windows 11 + macOS liquid glass shell" {
    linux /boot/vmlinuz console=tty0 rdinit=/init quiet loglevel=0 vt.global_cursor_default=0
    initrd /boot/initrd.img
}
menuentry "Goose OS (verbose boot / serial console)" {
    linux /boot/vmlinuz console=tty0 console=ttyS0,115200 rdinit=/init loglevel=7
    initrd /boot/initrd.img
}
EOF

    say "building ISO for $arch -> $iso"
    if grub-mkrescue -o "$iso" -volid GOOSE_UI "$ir" >/dev/null 2>&1; then
        say "ISO: $iso"
    else
        warn "grub-mkrescue failed for $arch (BIOS/UEFI modules may be missing)"
    fi
}

# ----------------------------------------------------------------------- main
if [ "$CHECK" = 1 ]; then
    run_check
    exit $?
fi

if [ "$FETCH_ONLY" = 1 ]; then
    fetch_kernel
    say "kernel source ready: $LINUX_DIR"
    echo "export LINUX_DIR=\"$LINUX_DIR\""
    exit 0
fi

if [ "$ISO_ONLY" = 1 ]; then
    for arch in $ARCHS; do
        case "$arch" in
            x86_64|amd64|x86|i386) ;;
            *) die "unsupported arch '$arch' (use x86_64 or x86)" ;;
        esac
        build_iso "$arch"
    done
    exit 0
fi

if [ "$DO_KERNEL" = 1 ]; then
    fetch_kernel
    valid_tree "$LINUX_DIR" || die "not a kernel source tree: $LINUX_DIR"
    say "kernel source: $LINUX_DIR"
fi

for arch in $ARCHS; do
    case "$arch" in
        x86_64|amd64|x86|i386) ;;
        *) die "unsupported arch '$arch' (use x86_64 or x86)" ;;
    esac

    out="$OUT_ROOT/out-linux-$arch"
    rootfs="$out/rootfs"

    if [ "$DO_KERNEL" = 1 ]; then
        echo "=================================================================="
        echo "== Linux kernel + rootfs staging: ARCH=$arch"
        echo "=================================================================="
        LINUX_DIR="$LINUX_DIR" ARCH="$arch" OUT="$out" JOBS="$JOBS" \
            sh "$HERE/build_linux_kernel.sh"
    else
        mkdir -p "$rootfs"
    fi

    if [ "$DO_SHELL" = 1 ]; then
        build_shell "$arch" "$rootfs"
    fi

    if [ "$DO_ISO" = 1 ]; then
        build_iso "$arch"
    fi
done

if [ "$DO_SHELL" = 1 ]; then
    echo ""
    say "goose-shell build output:"
    say "  native verify: (cd linux/goose-shell && cargo run --release -- \\"
    say "                   --width 1920 --height 1080 --demo --ppm /tmp/goose.ppm --frames 3)"
fi

echo ""
say "done."
echo "  kernels/rootfs: out-linux-x86_64/ , out-linux-x86/"
echo "  shell:          linux/goose-shell (Rust, std, headless + fbdev)"
echo "  .exe support:   add Wine to the rootfs (e.g. pacman -S wine / apt install wine)"
echo "  full installer: Buildroot/Yocto rootfs + GRUB UEFI+BIOS -> 4 GB+ hybrid ISO"
echo ""
if [ "$DO_ISO" = 1 ]; then
    echo "Run the UI in QEMU:"
    echo "  sh tools/run_linux_qemu.sh            # x86_64 ISO"
    echo "  ARCH=x86 sh tools/run_linux_qemu.sh   # i386 ISO"
    echo ""
    echo "Run the UI in VirtualBox (Intel/AMD host, not Apple Silicon):"
    echo "  sh tools/run_linux_vbox.sh"
fi
