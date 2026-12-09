#!/bin/sh
set -eu
if ! command -v just >/dev/null 2>&1; then
    mkdir -p "$HOME/.local/bin"
    installer=$(mktemp)
    attempts=3
    n=1
    while [ "$n" -le "$attempts" ]; do
        if curl -fsSL -o "$installer" https://just.systems/install.sh; then
            break
        fi
        echo "just installer download attempt $n of $attempts failed" >&2
        n=$((n + 1))
        if [ "$n" -le "$attempts" ]; then
            sleep 2
        fi
    done
    if [ "$n" -gt "$attempts" ]; then
        echo "just installer download failed after $attempts attempts" >&2
        exit 1
    fi
    GITHUB_TOKEN="${GITHUB_TOKEN:-${GH_TOKEN:-}}" \
        bash "$installer" --to "$HOME/.local/bin"
    rm -f "$installer"
fi
if [ -n "${GITHUB_PATH:-}" ]; then
    echo "$HOME/.local/bin" >> "$GITHUB_PATH"
fi
bash "$(dirname "$0")/install-7zz.sh"
just --version
