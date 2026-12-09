#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
bin="$tmp/bin"
mkdir -p "$bin"

failures=0
ok() { printf 'ok - %s\n' "$1"; }
not_ok() { printf 'not ok - %s\n' "$1"; failures=$((failures + 1)); }
assert_eq() {
    if [ "$1" = "$2" ]; then ok "$3"; else not_ok "$3 (expected $2, got $1)"; fi
}
assert_file() { if [ -f "$1" ]; then ok "$2"; else not_ok "$2"; fi; }
assert_no_file() { if [ ! -e "$1" ]; then ok "$2"; else not_ok "$2"; fi; }
assert_contains() {
    case "$1" in
        *"$2"*) ok "$3" ;;
        *) not_ok "$3 (missing $2)" ;;
    esac
}
assert_not_contains() {
    case "$1" in
        *"$2"*) not_ok "$3 (unexpected $2)" ;;
        *) ok "$3" ;;
    esac
}
field_count() {
    [ -f "$2" ] || { printf 0; return; }
    awk -v key="$1" 'index($0, key) == 1 { n++ } END { print n + 0 }' "$2"
}

cat > "$bin/distrobox" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
if [ "$1" = list ]; then
    printf 'ID | NAME | STATUS\nid | %s | Up time\n' "$FAKE_BOX"
    exit 0
fi
exit 2
EOF

cat > "$bin/distrobox-enter" <<'EOF'
#!/bin/sh
name=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        -n|--name) name=${2:-}; shift 2 ;;
        -n*) name=${1#-n}; shift ;;
        -T|--no-tty) shift ;;
        --) shift; break ;;
        *) shift ;;
    esac
done
[ "$name" = "$FAKE_BOX" ] || { printf 'wrong box: %s\n' "$name" >&2; exit 3; }
[ "$#" -gt 0 ] || exit 3
case "$1" in
    sudo|tee|distrobox-export) PATH="$FAKE_BIN:$PATH" exec "$@" ;;
    *) printf 'unexpected in-box command: %s\n' "$*" >&2; exit 3 ;;
esac
EOF

cat > "$bin/sudo" <<'EOF'
#!/bin/sh
[ "${1:-}" = install ] || exit 4
shift
[ "${1:-}" = -m ] || exit 4
shift 2
[ "${1:-}" = /dev/stdin ] || exit 4
dest="${2:-}"
[ -n "$dest" ] || exit 4
mkdir -p "$FAKE_ROOT$(dirname "$dest")"
cat > "$FAKE_ROOT$dest"
chmod 755 "$FAKE_ROOT$dest"
EOF

cat > "$bin/python3" <<'EOF'
#!/bin/sh
[ "${1:-}" = - ] || exit 5
src="${2:-}"
out="${3:-}"
case "$src" in */fm48.rgba) ;; *) printf 'unexpected icon source: %s\n' "$src" >&2; exit 5 ;; esac
[ -f "$src" ] || exit 5
mkdir -p "$(dirname "$out")"
printf 'PNG fake\n' > "$out"
EOF

cat > "$bin/distrobox-export" <<'EOF'
#!/bin/sh
[ "${1:-}" = --app ] || exit 6
src="${2:-}"
case "$src" in /*) ;; *) printf 'desktop path is not absolute: %s\n' "$src" >&2; exit 6 ;; esac
[ -f "$src" ] || exit 6
printf '%s\n' "$src" >> "$FAKE_EXPORT_LOG"
out="$HOME/.local/share/applications/${FAKE_BOX}-$(basename "$src")"
sed -e "s|^Exec=|Exec=/usr/bin/distrobox-enter -n $FAKE_BOX -- |" \
    -e "s|^Name=\(.*\)|Name=\1 (on $FAKE_BOX)|" "$src" > "$out"
EOF

printf 'fake 7zz binary\n' > "$bin/7zz"
printf 'fake gui binary\n' > "$tmp/7zfm-rust"
chmod +x "$bin"/*

FAKE_BOX=7zfm-rust
FAKE_BIN="$bin"
FAKE_ROOT="$tmp/box"
FAKE_LOG="$tmp/commands.log"
FAKE_EXPORT_LOG="$tmp/exports.log"
export FAKE_BOX FAKE_BIN FAKE_ROOT FAKE_LOG FAKE_EXPORT_LOG
export HOME="$tmp/home"
export PATH="$bin:$PATH"
mkdir -p "$HOME" "$FAKE_ROOT"

script="$root/tools/install-desktop.sh"
desktop="$HOME/.local/share/applications/7zfm-rust.desktop"
icon="$HOME/.local/share/icons/7zfm-rust.png"
host="$HOME/.local/share/applications/7zfm-rust-7zfm-rust.desktop"

if "$script" "$FAKE_BOX" "$tmp/7zfm-rust" > "$tmp/out" 2> "$tmp/err"; then
    ok "install succeeds with all sources present"
else
    not_ok "install succeeds with all sources present"
    cat "$tmp/out" "$tmp/err" >&2
fi

assert_file "$FAKE_ROOT/usr/local/bin/7zfm-rust" "the binary is installed in the box"
assert_eq "$(cat "$FAKE_ROOT/usr/local/bin/7zfm-rust")" "$(cat "$tmp/7zfm-rust")" "the installed binary matches the source"
assert_file "$FAKE_ROOT/usr/local/bin/7zz" "7zz is installed in the box"
assert_eq "$(cat "$FAKE_ROOT/usr/local/bin/7zz")" "$(cat "$bin/7zz")" "the installed 7zz matches the source"
assert_file "$icon" "the PNG icon is generated at the user icon path"

entry=$(cat "$desktop" 2>/dev/null || true)
assert_contains "$entry" 'Exec=env -u WAYLAND_DISPLAY DISPLAY=:0 /usr/local/bin/7zfm-rust' "Exec selects X11/XWayland for file drops"
assert_contains "$entry" "Icon=$icon" "Icon points at the generated PNG"
assert_contains "$entry" 'Terminal=false' "Terminal is false"
assert_contains "$entry" 'Type=Application' "Type is Application"
assert_contains "$entry" 'StartupWMClass=7zFM-rust' "StartupWMClass matches the window"
assert_contains "$entry" 'Name=7zFM-rust' "Name matches the application"
assert_eq "$(field_count 'Exec=' "$desktop")" 1 "the entry has one Exec field"
assert_eq "$(field_count 'Name=' "$desktop")" 1 "the entry has one Name field"

assert_file "$host" "the host entry is exported"
assert_eq "$(cat "$FAKE_EXPORT_LOG")" "$desktop" "export receives the absolute desktop path"
assert_contains "$(cat "$host")" "Exec=/usr/bin/distrobox-enter -n $FAKE_BOX -- env -u WAYLAND_DISPLAY DISPLAY=:0 /usr/local/bin/7zfm-rust" "the host Exec enters the box with X11"
assert_contains "$(cat "$host")" "Icon=$icon" "the host entry keeps the generated icon"
assert_contains "$(cat "$tmp/out")" "$host" "the script reports the host entry path"
assert_not_contains "$(cat "$FAKE_LOG")" create "no box is created implicitly"

before_box=$(cat "$desktop")
before_host=$(cat "$host")
if "$script" "$FAKE_BOX" "$tmp/7zfm-rust" > "$tmp/out2" 2> "$tmp/err2"; then
    ok "a second install succeeds"
else
    not_ok "a second install succeeds"
    cat "$tmp/out2" "$tmp/err2" >&2
fi
assert_eq "$(cat "$desktop")" "$before_box" "re-running leaves the box entry unchanged"
assert_eq "$(cat "$host")" "$before_host" "re-running leaves the host entry unchanged"
assert_eq "$(field_count 'Name=' "$host")" 1 "re-running does not duplicate the host entry"
assert_eq "$(find "$HOME/.local/share/applications" -name '*.desktop' | wc -l | tr -d ' ')" 2 "re-running creates no extra entries"

if HOME="$tmp/no-binary/home" FAKE_ROOT="$tmp/no-binary/box" \
    "$script" "$FAKE_BOX" "$tmp/missing-binary" > "$tmp/nb.out" 2> "$tmp/nb.err"; then
    not_ok "a missing binary fails the install"
else
    ok "a missing binary fails the install"
fi
assert_contains "$(cat "$tmp/nb.err")" "binary not found" "the missing binary is named in the error"

if HOME="$tmp/no-7zz/home" SEVENZ_FM_7ZZ="$tmp/missing-7zz" \
    "$script" "$FAKE_BOX" "$tmp/7zfm-rust" > "$tmp/n7.out" 2> "$tmp/n7.err"; then
    not_ok "a missing 7zz fails the install"
else
    ok "a missing 7zz fails the install"
fi
assert_contains "$(cat "$tmp/n7.err")" "7zz not found" "the missing 7zz is named in the error"

if HOME="$tmp/no-box/home" FAKE_BOX=other-box FAKE_ROOT="$tmp/no-box/box" \
    "$script" 7zfm-rust "$tmp/7zfm-rust" > "$tmp/nb2.out" 2> "$tmp/nb2.err"; then
    not_ok "a missing distrobox fails the install"
else
    ok "a missing distrobox fails the install"
fi
assert_contains "$(cat "$tmp/nb2.err")" "not found" "the missing box is named in the error"
assert_no_file "$tmp/no-box/home/.local/share/icons/7zfm-rust.png" "a missing box writes no icon"

if [ "$failures" -ne 0 ]; then
    printf '%s failure(s)\n' "$failures" >&2
    exit 1
fi
printf 'all desktop integration tests passed\n'
