#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/bin" "$tmp/artifacts"

cat > "$tmp/bin/gh" <<'EOF'
#!/usr/bin/env bash
printf 'sha256:%s\n' "$(sha256sum "$FAKE_INSTALLER" | cut -d' ' -f1)"
EOF

cat > "$tmp/bin/curl" <<'EOF'
#!/usr/bin/env bash
out=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        -o) out="$2"; shift 2 ;;
        *) shift ;;
    esac
done
[ -n "$out" ] || exit 2
printf 'fake 7z installer' > "$out"
EOF

cat > "$tmp/bin/7zz" <<'EOF'
#!/usr/bin/env bash
out=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        -o*) out="${1#-o}"; shift ;;
        *) shift ;;
    esac
done
[ -n "$out" ] || exit 2
mkdir -p "$out"
printf 'exe' > "$out/7z.exe"
printf 'dll' > "$out/7z.dll"
EOF

cat > "$tmp/bin/docker" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$FAKE_SMOKE_OUTPUT"
exit "${FAKE_SMOKE_EXIT:-0}"
EOF
chmod +x "$tmp/bin"/*

printf 'windows artifact' > "$tmp/artifacts/app.exe"
expected='smoke ok: add, list, extract, test'
fail=0

check_case() {
    name="$1"
    want="$2"
    output="$3"
    code="$4"
    work="$tmp/work-$name"
    mkdir -p "$work"
    installer="$work/7z2606-x64.exe"
    if FAKE_INSTALLER="$installer" FAKE_SMOKE_OUTPUT="$output" FAKE_SMOKE_EXIT="$code" \
        PATH="$tmp/bin:$PATH" WINE_RUNTIME=docker \
        bash "$root/tools/wine-smoke.sh" "$work" "$tmp/artifacts/app.exe" \
        > "$work/case.out" 2> "$work/case.err"; then
        got=0
    else
        got=$?
    fi
    if [ "$want" = pass ] && [ "$got" -eq 0 ]; then
        printf 'ok: %s\n' "$name"
    elif [ "$want" = fail ] && [ "$got" -ne 0 ]; then
        printf 'ok: %s (exit %s)\n' "$name" "$got"
    else
        printf 'FAIL: %s: expected %s, got exit %s\n' "$name" "$want" "$got" >&2
        cat "$work/case.out" "$work/case.err" >&2
        fail=1
    fi
}

check_case exact-output pass "$expected" 0
check_case wrong-output fail 'smoke failed: nope' 0
check_case extra-output fail "$expected"$'\n'"extra" 0
check_case crash fail '' 1
check_case timeout fail '' 124

exit "$fail"
