#!/bin/sh
set -eu

unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_COMMON_DIR GIT_CONFIG

root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

failures=0
ok() { printf 'ok - %s\n' "$1"; }
not_ok() { printf 'not ok - %s\n' "$1"; failures=$((failures + 1)); }

config_value() {
    git config --file "$1/config" --get "$2" || printf '<unset>'
}

snapshot() {
    config_value "$1" core.bare
    config_value "$1" core.hooksPath
    config_value "$1" user.name
    config_value "$1" user.email
}

make_repo() {
    git -C "$1" init -q
    git -C "$1" config core.bare false
    git -C "$1" config core.hooksPath .githooks
    git -C "$1" config user.name "Host Keeper"
    git -C "$1" config user.email host@example.com
}

check_target() {
    label=$1
    gitdir=$2
    worktree=$3
    before=$(snapshot "$gitdir")
    if env GIT_DIR="$gitdir" \
        GIT_WORK_TREE="$worktree" \
        GIT_INDEX_FILE="$gitdir/index" \
        GIT_OBJECT_DIRECTORY="$gitdir/objects" \
        GIT_ALTERNATE_OBJECT_DIRECTORIES="$gitdir/objects" \
        GIT_COMMON_DIR="$gitdir" \
        GIT_CONFIG="$gitdir/config" \
        sh "$root/tools/test_gate_freshness.sh" >"$tmp/$label.log" 2>&1; then
        rc=0
    else
        rc=$?
    fi
    if [ "$rc" -eq 0 ]; then
        ok "$label: freshness tests pass under inherited Git env"
    else
        not_ok "$label: freshness tests pass under inherited Git env ($(tail -1 "$tmp/$label.log"))"
    fi
    after=$(snapshot "$gitdir")
    if [ "$before" = "$after" ]; then
        ok "$label: config unchanged under inherited Git env"
    else
        not_ok "$label: config unchanged under inherited Git env (before: $before / after: $after)"
    fi
}

surrogate="$tmp/surrogate"
mkdir -p "$surrogate"
make_repo "$surrogate"
check_target surrogate "$surrogate/.git" "$surrogate"

host_gitdir=${SEVENZ_FM_T19_HOST_GITDIR:-$(cd "$root" && git rev-parse --path-format=absolute --git-common-dir)}
host_worktree=${SEVENZ_FM_T19_HOST_WORKTREE:-$(dirname "$host_gitdir")}
check_target host "$host_gitdir" "$host_worktree"

if [ "$failures" -ne 0 ]; then
    printf '%s failure(s)\n' "$failures"
    exit 1
fi
printf 'all gate-freshness Git env tests passed\n'
