#!/usr/bin/env python3
"""Build Goose OS for multiple architectures.

ARCH=x86    (i386, full OS, default)
ARCH=x86_64 (minimal kernel scaffold)
ARCH=arm    (armv7a, minimal kernel scaffold)
ARCH=aarch64(ARM64, minimal kernel scaffold)

TARGET_RAM is reported for x86 full OS; other arches are minimal boot scaffolds.
"""

import os
import shutil
import subprocess
import sys

ENGINE = os.environ.get("ENGINE", "Goose")
ARCH = os.environ.get("ARCH", "x86").lower()
TARGET_RAM = os.environ.get("TARGET_RAM", "100M")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUILD_DIR = os.path.join(ROOT, "build")

ARCHES = {
    "x86": {
        "target": "i686-unknown-none",
        "crate": "vibecoded_os_rust",
        "elf": "kernel-x86.elf",
        "iso": "goose-os-x86.iso",
        "qemu": "qemu-system-i386",
        "full": True,
    },
    "x86_64": {
        "target": "x86_64-unknown-none",
        "dir": "arch/x86_64",
        "crate": "goose_x86_64",
        "elf": "kernel-x86_64.elf",
        "iso": "goose-os-x86_64.iso",
        "qemu": "qemu-system-x86_64",
        "full": False,
    },
    "arm": {
        "target": "armv7a-none-eabi",
        "dir": "arch/arm",
        "crate": "goose_arm",
        "elf": "kernel-arm.elf",
        "iso": "goose-os-arm.iso",
        "qemu": "qemu-system-arm",
        "full": False,
    },
    "aarch64": {
        "target": "aarch64-unknown-none",
        "dir": "arch/aarch64",
        "crate": "goose_aarch64",
        "elf": "kernel-aarch64.elf",
        "iso": "goose-os-aarch64.iso",
        "qemu": "qemu-system-aarch64",
        "full": False,
    },
}


def run(cmd, env=None, check=True, cwd=None):
    print("[*]", " ".join(str(c) for c in cmd))
    return subprocess.run([str(c) for c in cmd], cwd=cwd or ROOT, env=env, check=check)


def which(*names):
    for n in names:
        p = shutil.which(n)
        if p:
            return p
    return None


def ensure_nightly_and_rustsrc(env):
    toolchains = subprocess.check_output(["rustup", "toolchain", "list"]).decode()
    if "nightly" not in toolchains:
        run(["rustup", "toolchain", "install", "nightly", "--component", "rust-src"], env=env)
    else:
        try:
            out = subprocess.check_output(["rustup", "which", "--toolchain", "nightly", "rustc"])
            rustc = out.decode().strip()
            rust_src = os.path.join(os.path.dirname(rustc), "..", "lib", "rustlib", "src", "rust", "library")
            if not os.path.isdir(os.path.normpath(rust_src)):
                run(["rustup", "component", "add", "rust-src", "--toolchain", "nightly"], env=env, check=False)
        except Exception:
            run(["rustup", "component", "add", "rust-src", "--toolchain", "nightly"], env=env, check=False)


def ensure_target(target, env):
    run(["rustup", "target", "add", target, "--toolchain", "nightly"], env=env, check=False)


def build_x86(cfg, env):
    print(f"[*] Building Goose OS full x86/i386 kernel | engine={ENGINE} | RAM={TARGET_RAM}")
    # regenerate fonts
    try:
        run([sys.executable, os.path.join(ROOT, "tools", "gen_vector_font.py")], env=env, check=False)
    except Exception as e:
        print(f"[!] font regen skipped: {e}")

    run([
        "rustup", "run", "nightly", "cargo", "build",
        "--release", "--target", cfg["target"],
        "-Z", "build-std=core,alloc",
    ], env=env)
    elf = os.path.join(ROOT, "target", cfg["target"], "release", cfg["crate"])
    out_elf = os.path.join(BUILD_DIR, cfg["elf"])
    shutil.copy2(elf, out_elf)
    # backward-compatible name
    shutil.copy2(elf, os.path.join(BUILD_DIR, "kernel.elf"))
    print(f"[+] ELF: {out_elf} ({os.path.getsize(out_elf)} bytes)")

    iso_path = None
    grub = which("i686-elf-grub-mkrescue", "grub-mkrescue", "grub2-mkrescue")
    if grub and which("xorriso"):
        iso_dir = os.path.join(ROOT, "iso")
        os.makedirs(os.path.join(iso_dir, "boot", "grub"), exist_ok=True)
        shutil.copy2(out_elf, os.path.join(iso_dir, "boot", "kernel.elf"))
        iso_path = os.path.join(ROOT, cfg["iso"])
        run([grub, "-o", iso_path, iso_dir], env=env, check=False)
        if not os.path.exists(iso_path):
            iso_path = None
        else:
            # keep legacy name
            shutil.copy2(iso_path, os.path.join(ROOT, "vibecoded-os-rust-i386.iso"))
            print(f"[+] ISO: {iso_path}")
    else:
        print("[!] grub-mkrescue/xorriso not found; skipping ISO")

    print("\n[*] Run x86:")
    if iso_path:
        print(f"    qemu-system-i386 -cdrom {iso_path} -m {TARGET_RAM} -vga std -serial stdio")
    print(f"    qemu-system-i386 -kernel {out_elf} -m {TARGET_RAM} -vga std -serial stdio")
    return 0


def build_minimal(cfg, env):
    d = os.path.join(ROOT, cfg["dir"])
    if not os.path.isdir(d):
        print(f"[!] Missing arch scaffold: {d}")
        print("    This arch is declared but not scaffolded yet.")
        return 1
    print(f"[*] Building Goose OS minimal {ARCH} scaffold | target={cfg['target']}")
    ensure_target(cfg["target"], env)
    run([
        "rustup", "run", "nightly", "cargo", "build",
        "--release", "--target", cfg["target"],
        "-Z", "build-std=core,alloc",
    ], env=env, cwd=d)
    elf = os.path.join(d, "target", cfg["target"], "release", cfg["crate"])
    out_elf = os.path.join(BUILD_DIR, cfg["elf"])
    shutil.copy2(elf, out_elf)
    print(f"[+] ELF: {out_elf} ({os.path.getsize(out_elf)} bytes)")

    iso_path = None
    # x86_64 can use grub-mkrescue with a simple grub.cfg if multiboot/elf is compatible.
    if ARCH == "x86_64":
        grub = which("grub-mkrescue", "grub2-mkrescue", "i686-elf-grub-mkrescue")
        if grub and which("xorriso"):
            iso_dir = os.path.join(BUILD_DIR, "iso-x86_64")
            os.makedirs(os.path.join(iso_dir, "boot", "grub"), exist_ok=True)
            shutil.copy2(out_elf, os.path.join(iso_dir, "boot", "kernel.elf"))
            with open(os.path.join(iso_dir, "boot", "grub", "grub.cfg"), "w") as f:
                f.write('set timeout=0\nset default=0\nmenuentry "Goose OS x86_64" {\n    multiboot2 /boot/kernel.elf\n    boot\n}\n')
            iso_path = os.path.join(ROOT, cfg["iso"])
            run([grub, "-o", iso_path, iso_dir], env=env, check=False)
            if os.path.exists(iso_path):
                print(f"[+] ISO: {iso_path}")
            else:
                iso_path = None
    else:
        print(f"[!] ISO packaging for {ARCH} is not automated yet; ELF produced.")

    print(f"\n[*] Run {ARCH}:")
    if ARCH == "aarch64":
        print(f"    qemu-system-aarch64 -machine virt -cpu cortex-a72 -m 256M -nographic -kernel {out_elf}")
    elif ARCH == "arm":
        print(f"    qemu-system-arm -machine virt -cpu cortex-a15 -m 256M -nographic -kernel {out_elf}")
    elif ARCH == "x86_64":
        if iso_path:
            print(f"    qemu-system-x86_64 -cdrom {iso_path} -m 256M -serial stdio")
        print(f"    qemu-system-x86_64 -kernel {out_elf} -m 256M -serial stdio")
    return 0


def main():
    if ARCH not in ARCHES:
        print(f"Unknown ARCH={ARCH}. Use one of: {', '.join(ARCHES)}")
        return 2
    cfg = ARCHES[ARCH]
    os.makedirs(BUILD_DIR, exist_ok=True)
    env = os.environ.copy()
    env["ENGINE"] = ENGINE
    ensure_nightly_and_rustsrc(env)
    try:
        env["RUSTC"] = subprocess.check_output(["rustup", "which", "--toolchain", "nightly", "rustc"]).decode().strip()
    except Exception:
        pass
    ensure_target(cfg["target"], env)
    if cfg.get("full"):
        return build_x86(cfg, env)
    return build_minimal(cfg, env)


if __name__ == "__main__":
    sys.exit(main())
