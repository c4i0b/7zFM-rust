#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^ARG SEVENZ_VERSION=//p' "$root/Containerfile")
sha=$(sed -n 's/^ARG SEVENZ_SHA256=//p' "$root/Containerfile")
asset="7z$(echo "$version" | tr -d .)-linux-x64.tar.xz"
tmp=$(mktemp -d)
url="https://github.com/ip7z/7zip/releases/download/$version/$asset"

attempts=3
delay=2

retry() {
    n=1
    while [ "$n" -le "$attempts" ]; do
        if "$@"; then
            return 0
        fi
        echo "7zz download attempt $n of $attempts failed" >&2
        n=$((n + 1))
        if [ "$n" -le "$attempts" ]; then
            sleep "$delay"
        fi
    done
    return 1
}

from_api() {
    GH_TOKEN="$GITHUB_TOKEN" gh release download "$version" \
        --repo ip7z/7zip --pattern "$asset" --dir "$tmp" --clobber
    [ -f "$tmp/$asset" ]
}

from_url() {
    curl -fsSL -o "$tmp/$asset" "$url"
}

if [ -n "${GITHUB_TOKEN:-}" ] && command -v gh >/dev/null 2>&1; then
    if ! retry from_api; then
        echo "authenticated 7zz download failed; retrying the direct URL" >&2
        retry from_url
    fi
else
    retry from_url
fi

echo "$sha  $tmp/$asset" | sha256sum -c -
tar -xJf "$tmp/$asset" -C "$tmp"
install -m 755 "$tmp/7zz" /usr/local/bin/7zz
rm -rf "$tmp"
7zz | head -2
