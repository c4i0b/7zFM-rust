#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work_dir="${1:?usage: wine-smoke.sh <work-dir> <windows-exe>}"
exe="${2:?usage: wine-smoke.sh <work-dir> <windows-exe>}"
image="${WINE_IMAGE:-docker.io/scottyhardy/docker-wine@sha256:c61cfc490aaee10b96782b88733a0f3d0e7b425d93b4e96617d9ab9a2b6bcfd2}"
runtime="${WINE_RUNTIME:-}"
log="${WINE_SMOKE_LOG:-$work_dir/smoke.log}"
error_log="$work_dir/smoke.err"
timeout_seconds="${WINE_SMOKE_TIMEOUT:-300}"

die() {
    printf '%s\n' "$*" >&2
    exit 1
}

mkdir -p "$work_dir"
version="$(awk -F= '/^ARG SEVENZ_VERSION=/{gsub(/"/, "", $2); print $2; exit}' "$root/Containerfile")"
[ -n "$version" ] || die "SEVENZ_VERSION not found in Containerfile"
asset="7z${version//./}-x64.exe"
installer="$work_dir/$asset"

if [ ! -f "$installer" ]; then
    curl -fsSL -o "$installer" \
        "https://github.com/ip7z/7zip/releases/download/$version/$asset" \
        || die "failed to download $asset"
fi
expected="$(gh api "repos/ip7z/7zip/releases/tags/$version" \
    --jq ".assets[] | select(.name == \"$asset\") | .digest" | tr -d '\n')"
[[ "$expected" =~ ^sha256:[0-9a-fA-F]{64}$ ]] || die "no valid digest published for $asset"
printf '%s  %s\n' "${expected#sha256:}" "$installer" | sha256sum -c - >/dev/null \
    || die "digest mismatch for $asset"

command -v 7zz >/dev/null 2>&1 || die "7zz not found on PATH"
7zz x -y -o"$work_dir" "$installer" 7z.exe 7z.dll >/dev/null \
    || die "cannot extract 7z.exe from $asset"
[ -f "$work_dir/7z.exe" ] && [ -f "$work_dir/7z.dll" ] \
    || die "7z.exe or 7z.dll missing after extraction"

[ -f "$exe" ] || die "windows executable not found: $exe"
if ! cmp -s "$exe" "$work_dir/7zfm-rust.exe"; then
    cp "$exe" "$work_dir/7zfm-rust.exe"
fi

if [ -z "$runtime" ]; then
    if command -v docker >/dev/null 2>&1; then
        runtime=docker
    elif command -v podman >/dev/null 2>&1; then
        runtime=podman
    else
        die "no container runtime found (docker or podman)"
    fi
fi

mkdir -p "$work_dir/.runtime"

if ! timeout "${timeout_seconds}s" "$runtime" run --rm \
    -v "$work_dir:/work" -w /work \
    -e USER_UID=1000 -e USER_GID=1000 -e USER_HOME=/work \
    -e FORCED_OWNERSHIP=yes \
    -e WINEPREFIX=/work/.wine -e WINEDEBUG=-all -e WINEPATH='Z:\work' \
    -e XDG_RUNTIME_DIR=/work/.runtime \
    "$image" \
    bash -c 'timeout 90s wine 7zfm-rust.exe --smoke' > "$log" 2> "$error_log"; then
    printf 'wine smoke crashed, timed out or exited non-zero\n' >&2
    cat "$log" "$error_log" >&2
    exit 1
fi

if ! diff -u <(printf '%s\n' 'smoke ok: add, list, extract, test') "$log"; then
    printf 'wine smoke output mismatch\n' >&2
    cat "$error_log" >&2
    exit 1
fi

printf 'wine smoke ok: %s\n' "$image"
