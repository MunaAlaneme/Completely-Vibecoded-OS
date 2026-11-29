#!/usr/bin/env python3
"""Build Completely Vibecoded OS.

Rust i386 (`no_std`) kernel + **Goose Engine**, Multiboot1, 100 MB RAM target.

Pure Rust: `core::arch::global_asm!` pulls in the tiny boot stub, so `cargo`
produces the final kernel ELF directly. Uses nightly `-Z build-std` (core+alloc).
Optionally packages a GRUB ISO when `i686-elf-grub-mkrescue`/`grub-mkrescue`
and `xorriso` are available.

Set ENGINE env var (default "Goose"). Target RAM: 100 MB.
"""

import os
import shutil
import subprocess
import sys

ENGINE = os.environ.get("ENGINE", "Goose")
TARGET = "i686-unknown-none"
TARGET_RAM = os.environ.get("TARGET_RAM", "100M")
CRATE = "vibecoded_os_rust"

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def run(cmd, env=None, check=True):
    print("[*]", " ".join(str(c) for c in cmd))
    return subprocess.run([str(c) for c in cmd], cwd=ROOT, env=env, check=check)


def which(*names):
    for n in names:
        p = shutil.which(n)
        if p:
            return p
    return None


def rustup_nightly_rustc():
    out = subprocess.check_output(["rustup", "which", "--toolchain", "nightly", "rustc"])
    return out.decode().strip()


def ensure_nightly_and_rustsrc(env):
    # Toolchain should already exist; only add rust-src if missing. Never force
    # a full reinstall (fragile on disk-constrained systems).
    toolchains = subprocess.check_output(["rustup", "toolchain", "list"]).decode()
    if "nightly" not in toolchains:
        run(["rustup", "toolchain", "install", "nightly", "--component", "rust-src"], env=env)
    else:
        rust_src = os.path.join(
            os.path.dirname(rustup_nightly_rustc()), "..", "lib", "rustlib", "src", "rust", "library"
        )
        if not os.path.isdir(os.path.normpath(rust_src)):
            run(["rustup", "component", "add", "rust-src", "--toolchain", "nightly"], env=env, check=False)


def main():
    print(f"[*] Building Completely Vibecoded OS  |  engine={ENGINE}  |  Rust i386 no_std")
    print(f"[*] Target RAM: {TARGET_RAM}")

    env = os.environ.copy()
    env["ENGINE"] = ENGINE

    nightly_rustc = rustup_nightly_rustc()
    env["RUSTC"] = nightly_rustc  # ensure cargo uses nightly rustc, not a system stable
    ensure_nightly_and_rustsrc(env)

    build_dir = os.path.join(ROOT, "build")
    os.makedirs(build_dir, exist_ok=True)

    # ---- cargo build (nightly build-std) ----
    run([
        "rustup", "run", "nightly", "cargo", "build",
        "--release", "--target", TARGET,
        "-Z", "build-std=core,alloc",
    ], env=env)

    elf = os.path.join(ROOT, "target", TARGET, "release", CRATE)
    kernel_elf = os.path.join(build_dir, "kernel.elf")
    shutil.copy2(elf, kernel_elf)
    print(f"[+] Kernel ELF: {kernel_elf} ({os.path.getsize(kernel_elf)} bytes)")

    # ---- optional GRUB ISO ----
    iso_path = None
    grub = which("i686-elf-grub-mkrescue", "grub-mkrescue", "grub2-mkrescue")
    if grub and which("xorriso"):
        iso_dir = os.path.join(ROOT, "iso")
        os.makedirs(os.path.join(iso_dir, "boot", "grub"), exist_ok=True)
        shutil.copy2(kernel_elf, os.path.join(iso_dir, "boot", "kernel.elf"))
        iso_path = os.path.join(ROOT, "vibecoded-os-rust-i386.iso")
        run([grub, "-o", iso_path, iso_dir], env=env, check=False)
        if os.path.exists(iso_path):
            print(f"[+] ISO: {iso_path}")
        else:
            iso_path = None
    else:
        print("[!] grub-mkrescue/xorriso not found; skipping ISO (kernel ELF still produced)")

    print("\n[+] Build complete!")
    print(f"    engine = {ENGINE}; language = Rust; target RAM = {TARGET_RAM}")
    print("[*] Run raw kernel:")
    print(f"    qemu-system-i386 -kernel {kernel_elf} -m {TARGET_RAM} -vga std -serial stdio")
    print("[*] Run sound + network:")
    print(f"    qemu-system-i386 -kernel {kernel_elf} -m {TARGET_RAM} -vga std -serial stdio \\")
    print("        -audiodev pa,id=a0 -device AC97,audiodev=a0 -machine pcspk-audiodev=a0 \\")
    print("        -netdev user,id=n0 -device e1000,netdev=n0")
    if iso_path:
        print("[*] Run ISO (recommended, real 1280x720 framebuffer):")
        print(f"    qemu-system-i386 -cdrom {iso_path} -m {TARGET_RAM} -vga std -serial stdio")


if __name__ == "__main__":
    sys.exit(main())
