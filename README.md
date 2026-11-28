# Completely Vibecoded OS (Rust i386 Liquid Glass Edition v6)

Uses explicit `rustup run nightly cargo` in build.py to guarantee nightly channel usage.

## Build & Run
```bash
python3 tools/build.py
qemu-system-i386 -kernel build/kernel.elf -m 100M -vga std
```

Program Use:

Gemini AI

OpenCode AI