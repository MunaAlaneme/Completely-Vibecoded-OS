import os
import shutil
import subprocess
import sys

def main():
    print("[*] Ensuring nightly toolchain and rust-src are installed...")
    subprocess.run(["rustup", "toolchain", "install", "nightly", "--component", "rust-src"], check=True)

    print("[*] Building Rust Liquid Glass i386 Kernel via rustup run nightly...")
    subprocess.run([
        "rustup", "run", "nightly", "cargo", "build", "--release", 
        "--target", "i686-unknown-none-elf.json", 
        "-Z", "build-std=core",
        "-Z", "json-target-spec"
    ], check=True)
    
    os.makedirs("build", exist_ok=True)
    os.makedirs(os.path.join("iso", "boot", "grub"), exist_ok=True)
    
    subprocess.run(["clang", "--target=i686-unknown-none-elf", "-c", "boot/boot.S", "-o", "build/boot.S.o"], check=True)
    
    rust_lib = "target/i686-unknown-none-elf/release/libvibecoded_os_rust.a"
    kernel_elf = "build/kernel.elf"
    
    print("[*] Linking Rust kernel with boot sector...")
    subprocess.run([
        "rust-lld", "-flavor", "gnu",
        "-T", "linker.ld",
        "-nostdlib",
        "-o", kernel_elf,
        "build/boot.S.o",
        rust_lib
    ], check=True)
    
    shutil.copy2(kernel_elf, os.path.join("iso", "boot", "kernel.elf"))
    
    iso_path = "vibecoded-os-rust-i386.iso"
    if shutil.which("hdiutil"):
        print("[*] Packaging ISO with macOS hdiutil...")
        subprocess.run([
            "hdiutil", "makehybrid", "-iso", "-joliet",
            "-default-volume-name", "VIBECODEDRUST",
            "-o", iso_path, "iso"
        ], check=True)
        
    print(f"[+] Build complete! Kernel: {kernel_elf} | ISO: {iso_path}")
    print("[*] Run with: qemu-system-i386 -kernel build/kernel.elf -m 100M -vga std")

if __name__ == "__main__":
    main()
