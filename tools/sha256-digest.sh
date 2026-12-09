#!/bin/sh
set -eu
file="${1:?usage: sha256-digest.sh <sha256.txt> <asset name>}"
name="${2:?missing asset name}"
digest="$(awk -v name="$name" '
    { sub(/\r$/, "") }
    ($2 == name || $2 == "*" name) { print $1; exit }
' "$file")"
[ -n "$digest" ] || { echo "no digest for $name in $file" >&2; exit 1; }
printf '%s\n' "$digest"
