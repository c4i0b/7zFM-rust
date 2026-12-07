#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^ARG SEVENZ_VERSION=//p' "$root/Containerfile")
sha=$(sed -n 's/^ARG SEVENZ_SHA256=//p' "$root/Containerfile")
asset="7z$(echo "$version" | tr -d .)-linux-x64.tar.xz"
tmp=$(mktemp -d)
curl -fsSL -o "$tmp/7z.tar.xz" \
  "https://github.com/ip7z/7zip/releases/download/$version/$asset"
echo "$sha  $tmp/7z.tar.xz" | sha256sum -c -
tar -xJf "$tmp/7z.tar.xz" -C "$tmp"
install -m 755 "$tmp/7zz" /usr/local/bin/7zz
rm -rf "$tmp"
7zz | head -2
