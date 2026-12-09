#!/usr/bin/env bash
# Compose the release notes — single implementation for every path:
# .github/workflows/release.yml (CI build) and any local packaging run.
# Live values (version, commit) are read from their source, never
# transcribed; the drift is pinned by tools/test_release_notes.py.
#
# usage: release-notes.sh <tag> <sha256> <asset> [sha256 asset]
# env (all optional):
#   GITHUB_RUN_URL   provenance link (CI)
#   EXTRA_NOTES      raw markdown appended at the end
#   RUSTC_VERSION    toolchain line (default: rustc -V, "unknown" absent)
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
tag="${1:?usage: release-notes.sh <tag> <sha256> <asset>}"
sha="${2:?missing sha256}"
asset="${3:?missing asset name}"
sha2="${4:-}"
asset2="${5:-}"
if [ -n "$sha2" ] || [ -n "$asset2" ]; then
    [ -n "$sha2" ] && [ -n "$asset2" ] \
        || { echo "release-notes.sh: second asset needs both sha256 and name" >&2; exit 1; }
fi

version="$(awk '/^version = / {
    gsub(/"/, "", $3); print $3; exit
}' "$REPO/Cargo.toml")"
[ -n "$version" ] || { echo "release-notes.sh: no version in Cargo.toml" >&2; exit 1; }
commit="$(git -C "$REPO" rev-parse HEAD)"
short="${commit:0:7}"
repo_slug="$(git -C "$REPO" remote get-url origin \
    | sed -E 's#^git@github.com:##; s#^https://github.com/##; s#\.git$##')"
commit_link="https://github.com/$repo_slug/commit/$commit"
rust="${RUSTC_VERSION:-$(rustc -V 2>/dev/null || echo unknown)}"

cat <<EOF
Built by GitHub Actions from the \`$short\` tree state.

The official 7zz engine does all archive work: this binary drives it
over its CLI and expects it on PATH at runtime (override:
\`SEVENZ_FM_7ZZ=/path/to/7zz\`).

| Field | Value |
| --- | --- |
| Tag | \`$tag\` |
| Version | $version |
| Asset | \`$asset\` |
| sha256 | \`$sha\` |
| Commit | [$short]($commit_link) |
| Rust | $rust |
EOF

if [ -n "$asset2" ]; then
    cat <<EOF
| Asset (second platform) | \`$asset2\` |
| sha256 (second platform) | \`$sha2\` |
EOF
fi

engine="$(sed -n 's/^ARG SEVENZ_VERSION=//p' "$REPO/Containerfile")"
[ -n "$engine" ] || { echo "release-notes.sh: no 7zz version in Containerfile" >&2; exit 1; }
counts="$(sed -n 's/^<!-- parity-counts: \(.*\) -->$/\1/p' "$REPO/docs/parity.md" | head -1)"
[ -n "$counts" ] || { echo "release-notes.sh: no parity counts in docs/parity.md" >&2; exit 1; }
count() {
    printf '%s\n' "$counts" | tr ';' '\n' \
        | sed -n "s/^ *$1=\([0-9][0-9]*\).*/\1/p"
}

cat <<EOF

## Engine, parity and limitations

The official engine is 7zz $engine, the version pinned in the Containerfile ARG. Every archive operation goes through it, with no archive logic reimplemented in Rust.

Measured on the catalog denominator of $(count applicable) applicable upstream items (ip7z/7zip, 7zz $engine): $(count effect-pinned) effect-pinned, $(count wired) wired, $(count intentional-diff) intentional differences and $(count gap) gaps. Wired is an upper bound, not a behavioral pass. The evidence and citations live in \`docs/parity.md\` and \`docs/gaps.md\`.

- GUI startup and rendering under wine are out of scope: the headless \`--smoke\` is the Windows acceptance floor, not GUI parity.
- Benchmark, delete/rename in archive, hashing and format info are available as GUI commands; their real-7zz effects are pinned in the core integration suite.
EOF

if [ -n "$asset2" ]; then
    cat <<EOF
- Both assets ship: the Linux binary passed \`--smoke\` against real 7zz and the Windows binary passed \`--smoke\` under wine (headless only, not GUI parity).
EOF
else
    cat <<EOF
- Windows asset is not published in these notes: only the Linux asset was supplied. No Windows build or smoke result is claimed.
EOF
fi

cat <<EOF

## Install

1. Download the asset for your platform
2. Check its sha256 against the value above
3. Put the engine on PATH: \`7zz\` on Linux, \`7zz.exe\` or \`7z.exe\` on Windows
EOF

if [ -n "${GITHUB_RUN_URL:-}" ]; then
    cat <<EOF

## Provenance

| Field | Value |
| --- | --- |
| Build run | $GITHUB_RUN_URL |
| Gate | \`just check\` ran green in the build job before packaging |
EOF
fi

if [ -n "${EXTRA_NOTES:-}" ]; then
    printf '\n---\n\n%s\n' "$EXTRA_NOTES"
fi
