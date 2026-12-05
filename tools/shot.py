#!/usr/bin/env python3
"""Goose OS screenshot + mouse automation via the QEMU monitor.

Adapted from xdos-main's tools/shot.py. Uses the QEMU HMP `mouse_move` /
`mouse_button` commands, which inject **PS/2 relative** mouse deltas. Goose OS
therefore boots with TABLET=none (no virtio/usb tablet) so the guest uses PS/2.

Usage:
    python3 tools/shot.py out/          # writes 1-desktop.png, 2-start-menu.png, 3-notes.png
    OS_IMG=goose-os-x86.iso python3 tools/shot.py out/
    QEMU=/path/to/qemu-system-i386 PORT=4455 python3 tools/shot.py out/
"""

import os
import shutil
import socket
import subprocess
import sys
import time

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
IMG = os.environ.get("OS_IMG", os.path.join(ROOT, "goose-os-x86.iso"))
QEMU = os.environ.get("QEMU") or shutil.which("qemu-system-i386") or "qemu-system-i386"
PORT = int(os.environ.get("PORT", "4455"))


class Machine:
    def __init__(self):
        # -display none + no tablet => HMP mouse_move drives the PS/2 mouse.
        cmd = [
            QEMU,
            "-drive", f"file={IMG},format=raw,if=none,id=cd0", "-device", "ide-cd,drive=cd0",
            "-m", os.environ.get("MEM", "100M"),
            "-vga", "std",
            "-display", "none",
            "-rtc", "base=localtime",
            "-nic", "user,model=e1000",
            "-monitor", f"tcp:127.0.0.1:{PORT},server,nowait",
            "-serial", "stdio",
            "-no-reboot",
        ]
        if IMG.endswith(".elf") or IMG.endswith(".bin"):
            i = cmd.index("-drive"); cmd[i] = "-kernel"; cmd[i+1] = IMG; cmd[i+2] = ""; cmd[i+3] = ""; cmd[i+4] = ""; cmd[i+5] = ""
            cmd = [c for c in cmd if c != ""]
        self.p = subprocess.Popen(
            cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE
        )
        self.s = None
        for _ in range(60):
            try:
                self.s = socket.create_connection(("127.0.0.1", PORT), timeout=2)
                break
            except OSError:
                time.sleep(0.1)
        if self.s is None:
            raise RuntimeError("could not connect to QEMU monitor")
        self.s.settimeout(0.3)
        # HMP mouse_move uses PS/2 *relative* deltas; track a logical position.
        self.x, self.y = 640, 360
        self.read()

    def read(self):
        try:
            while self.s.recv(4096):
                pass
        except OSError:
            pass

    def cmd(self, c):
        self.s.sendall(c.encode() + b"\n")
        self.read()

    def move(self, dx, dy):
        while dx or dy:
            sx = max(-100, min(100, dx))
            sy = max(-100, min(100, dy))
            self.cmd(f"mouse_move {sx} {sy}")
            dx -= sx
            dy -= sy

    def goto(self, x, y):
        self.move(x - self.x, y - self.y)
        self.x, self.y = x, y

    def click(self):
        self.cmd("mouse_button 1")
        self.cmd("mouse_button 0")

    def shot(self, out):
        ppm = out + ".ppm"
        self.cmd(f'screendump {ppm.replace(os.sep, "/")}')
        time.sleep(0.4)
        Image.open(ppm).save(out)
        os.remove(ppm)

    def close(self):
        try:
            self.p.kill()
        except OSError:
            pass


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "shots"
    os.makedirs(out, exist_ok=True)
    m = Machine()
    time.sleep(5)
    m.shot(os.path.join(out, "1-desktop.png"))
    # Start button is bottom-left in Goose OS.
    m.goto(20, 700)
    m.click()
    time.sleep(0.6)
    m.shot(os.path.join(out, "2-start-menu.png"))
    # Click first pinned app in the start menu.
    m.goto(150, 290)
    m.click()
    time.sleep(0.5)
    m.shot(os.path.join(out, "3-app.png"))
    m.close()
