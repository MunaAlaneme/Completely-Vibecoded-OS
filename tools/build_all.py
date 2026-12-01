#!/usr/bin/env python3
"""Build Goose OS for all supported architectures."""
import os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ARCHES = ["x86", "x86_64", "arm", "aarch64"]

def main():
    failed = []
    for arch in ARCHES:
        print(f"\n========== BUILD {arch} ==========")
        env = os.environ.copy()
        env["ARCH"] = arch
        r = subprocess.run([sys.executable, os.path.join(ROOT, "tools", "build.py")], cwd=ROOT, env=env)
        if r.returncode != 0:
            failed.append(arch)
    print("\n========== SUMMARY ==========")
    for arch in ARCHES:
        print(f"{arch}: {'FAIL' if arch in failed else 'OK'}")
    return 1 if failed else 0

if __name__ == "__main__":
    raise SystemExit(main())
