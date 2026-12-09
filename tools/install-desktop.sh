#!/bin/sh
set -eu

die() {
    printf 'install-desktop: %s\n' "$*" >&2
    exit 1
}

root=$(cd "$(dirname "$0")/.." && pwd)
[ "$#" -le 2 ] || die "usage: install-desktop.sh [distrobox-name] [binary-path]"
box="${1:-7zfm-rust}"
binary="${2:-$root/target/release/7zfm-rust}"
asset="$root/crates/sevenz-fm/src/assets/fm48.rgba"
icon="$HOME/.local/share/icons/7zfm-rust.png"
desktop_dir="$HOME/.local/share/applications"
desktop="$desktop_dir/7zfm-rust.desktop"
host_entry="$desktop_dir/${box}-7zfm-rust.desktop"

for command in distrobox distrobox-enter python3; do
    command -v "$command" >/dev/null 2>&1 || die "$command not found on PATH"
done

if ! distrobox list | awk -F'|' -v want="$box" '
    { gsub(/^[ \t]+|[ \t]+$/, "", $2); if ($2 == want) found = 1 }
    END { exit !found }
'; then
    die "distrobox '$box' not found; create it first (this script never creates or removes boxes)"
fi

[ -f "$asset" ] || die "icon source not found: $asset"
[ -f "$binary" ] || die "binary not found: $binary (build a release binary or pass a downloaded asset path)"
if [ -n "${SEVENZ_FM_7ZZ:-}" ]; then
    sevenzz="$SEVENZ_FM_7ZZ"
else
    sevenzz=$(command -v 7zz 2>/dev/null || true)
fi
[ -n "$sevenzz" ] && [ -f "$sevenzz" ] \
    || die "7zz not found; install the verified 7zz or set SEVENZ_FM_7ZZ to its path"

distrobox-enter -T -n "$box" -- sudo install -m 755 /dev/stdin /usr/local/bin/7zfm-rust < "$binary"
distrobox-enter -T -n "$box" -- sudo install -m 755 /dev/stdin /usr/local/bin/7zz < "$sevenzz"

mkdir -p "$(dirname "$icon")"
python3 - "$asset" "$icon" <<'PY'
import struct
import sys
import zlib

source, target = sys.argv[1:]
width = height = 48
stride = width * 4
raw = open(source, "rb").read()
if len(raw) != stride * height:
    raise SystemExit("icon source is not 48x48 RGBA")


def chunk(kind, payload):
    return (struct.pack(">I", len(payload)) + kind + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF))


scanlines = b"".join(b"\x00" + raw[y * stride:(y + 1) * stride] for y in range(height))
png = b"\x89PNG\r\n\x1a\n"
png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(scanlines, 9))
png += chunk(b"IEND", b"")
open(target, "wb").write(png)
PY

mkdir -p "$desktop_dir"
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
cat > "$tmp" <<EOF
[Desktop Entry]
Name=7zFM-rust
GenericName=Archive Manager
Comment=7-Zip File Manager clone (X11/XWayland for file drag-and-drop)
Exec=env -u WAYLAND_DISPLAY DISPLAY=:0 /usr/local/bin/7zfm-rust
Icon=$icon
Terminal=false
Type=Application
Categories=Utility;Archiving;FileManager;
StartupWMClass=7zFM-rust
EOF
distrobox-enter -T -n "$box" -- tee "$desktop" < "$tmp"
distrobox-enter -T -n "$box" -- distrobox-export --app "$desktop"
printf 'desktop entry exported: %s\n' "$host_entry"
