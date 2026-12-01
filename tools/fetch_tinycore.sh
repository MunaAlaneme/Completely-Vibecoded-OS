#!/bin/sh
# Fetch a Tiny Core Linux ISO for the optional BASE=tinycore mode.
set -e
cd "$(dirname "$0")/.."
OUT="${1:-tinycore.iso}"
URL="${TINYCORE_URL:-http://www.tinycorelinux.net/15.x/x86/release/TinyCore-current.iso}"
echo "[*] Downloading Tiny Core Linux from $URL"
if command -v curl >/dev/null 2>&1; then
  curl -L -o "$OUT" "$URL"
elif command -v wget >/dev/null 2>&1; then
  wget -O "$OUT" "$URL"
else
  echo "Need curl or wget" >&2
  exit 1
fi
echo "[+] Tiny Core ISO: $OUT"