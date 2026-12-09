#!/bin/sh
# =============================================================================
# Boot the Option B ISO in QEMU (headless) and capture the UI as a screenshot.
# =============================================================================
#
# Useful for CI or a terminal-only session: no window is opened, the guest
# still renders to its VGA framebuffer, and QMP's screendump saves a PPM.
#
#   sh tools/qemu_shot.sh
#   ARCH=x86 sh tools/qemu_shot.sh
#   WAIT=180 KEY=ret OUT=/tmp/ui.ppm sh tools/qemu_shot.sh
#
# Env:
#   ARCH=x86_64|x86  ISO=...  WAIT=seconds before the click
#   KEY=qemu key (ret, space, ...)  OUT=/path/shot.ppm  LOG=/path/serial.log
# =============================================================================
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)

ARCH="${ARCH:-x86_64}"
ISO="${ISO:-$ROOT/out-linux-$ARCH/goose-linux-$ARCH.iso}"
WAIT="${WAIT:-480}"
KEY="${KEY:-ret}"
OUT="${OUT:-/tmp/goose-qemu-$ARCH.ppm}"
LOG="${LOG:-/tmp/goose-qemu-$ARCH-serial.log}"
MEM="${MEM:-2048}"

case "$ARCH" in
    x86_64|amd64|x64) QEMU="${QEMU:-qemu-system-x86_64}" ;;
    x86|i386|x32)     QEMU="${QEMU:-qemu-system-i386}" ;;
    *) echo "ARCH must be x86_64 or x86" >&2; exit 1 ;;
esac

[ -f "$ISO" ] || { echo "ISO not found: $ISO" >&2; exit 1; }
command -v "$QEMU" >/dev/null 2>&1 || { echo "$QEMU not found" >&2; exit 1; }

QMP="${QMP:-/tmp/goose-qmp-$ARCH.sock}"
rm -f "$QMP"

echo "[qemu_shot] booting $ISO (headless, ${WAIT}s)"
"$QEMU" \
    -m "$MEM" -vga std -boot d -no-reboot \
    -display none \
    -serial "file:$LOG" \
    -qmp "unix:$QMP,server=on,wait=off" \
    -cdrom "$ISO" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; rm -f "$QMP"' EXIT

# Wait for the shell to start (serial marker), up to WAIT seconds.
i=0
while [ "$i" -lt "$WAIT" ]; do
    if grep -q "goose-shell" "$LOG" 2>/dev/null; then
        break
    fi
    sleep 2
    i=$((i + 2))
done
# Give the boot animation time to reach the lock screen.
sleep 4

python3 - "$QMP" "$KEY" "$OUT" <<'PY'
import json, socket, sys, time

sock_path, key, out = sys.argv[1], sys.argv[2], sys.argv[3]
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(30)
s.connect(sock_path)
f = s.makefile("rwb")

def recv():
    line = f.readline()
    if not line:
        raise SystemExit("QMP closed the connection")
    return json.loads(line)

def hmp(cmd):
    f.write(json.dumps({"execute": "human-monitor-command",
                        "arguments": {"command-line": cmd}}).encode() + b"\n")
    f.flush(); recv()

recv()  # greeting
f.write(b'{"execute":"qmp_capabilities"}\n'); f.flush(); recv()

# The shell may be on the boot screen, the lock screen, or the desktop.
# Two presses walk boot -> lock -> desktop; extra presses are ignored.
hmp(f"sendkey {key}")
time.sleep(2.0)
hmp(f"sendkey {key}")
time.sleep(1.5)
hmp(f"screendump {out}")
print(f"[qemu_shot] screenshot: {out}")
PY

echo "[qemu_shot] serial log: $LOG (last lines:)"
tail -5 "$LOG" 2>/dev/null || true
