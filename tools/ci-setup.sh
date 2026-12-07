#!/bin/sh
set -eu
if ! command -v just >/dev/null 2>&1; then
    mkdir -p "$HOME/.local/bin"
    curl -fsSL https://just.systems/install.sh | bash -s -- --to "$HOME/.local/bin"
fi
if [ -n "${GITHUB_PATH:-}" ]; then
    echo "$HOME/.local/bin" >> "$GITHUB_PATH"
fi
bash "$(dirname "$0")/install-7zz.sh"
just --version
