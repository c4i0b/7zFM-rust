#!/bin/sh
set -eu

unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_COMMON_DIR GIT_CONFIG

root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

gate_script="$tmp/gate"
printf '%s\n' \
    '#!/bin/sh' \
    'count=0' \
    'if [ -f "$GATE_STATE/count" ]; then count=$(cat "$GATE_STATE/count"); fi' \
    'count=$((count + 1))' \
    'printf "%s\n" "$count" > "$GATE_STATE/count"' \
    'if [ -f "$GATE_STATE/fail" ]; then exit 1; fi' \
    'exit 0' > "$gate_script"
chmod +x "$gate_script"
export SEVENZ_FM_GATE_CMD="$gate_script"

failures=0
ok() { printf 'ok - %s\n' "$1"; }
not_ok() { printf 'not ok - %s\n' "$1"; failures=$((failures + 1)); }
assert_eq() {
    if [ "$1" = "$2" ]; then ok "$3"; else not_ok "$3 (expected $2, got $1)"; fi
}
assert_file() { if [ -f "$1" ]; then ok "$2"; else not_ok "$2"; fi; }
assert_no_file() { if [ ! -e "$1" ]; then ok "$2"; else not_ok "$2"; fi; }

start() {
    name=$1
    case_dir="$tmp/$name"
    GATE_STATE="$case_dir/gate"
    export GATE_STATE
    mkdir -p "$GATE_STATE"
    repo="$case_dir/repo"
    mkdir -p "$repo"
    git -C "$repo" init -q
    git -C "$repo" config user.email gate@example.com
    git -C "$repo" config user.name gate-test
    git -C "$repo" config commit.gpgsign false
    git -C "$repo" config core.hooksPath "$root/.githooks"
    printf 'a\n' > "$repo/a.txt"
    git -C "$repo" add a.txt
}

count() {
    if [ -f "$GATE_STATE/count" ]; then cat "$GATE_STATE/count"; else printf 0; fi
}

marker() {
    printf '%s/sevenz-fm-gate-fresh' "$(git -C "$repo" rev-parse --absolute-git-dir)"
}

start first_run
git -C "$repo" commit -q -m one
assert_eq "$(count)" 1 "first commit runs the gate"
assert_file "$(marker)" "first green run writes the marker"

start identical_state
git -C "$repo" commit -q -m one
out=$(git -C "$repo" commit --allow-empty -m two 2>&1)
assert_eq "$(count)" 1 "identical state skips the gate"
case "$out" in
    *"gate fresh for this exact tree; skipping"*)
        ok "skip reports the freshness on one line" ;;
    *)
        not_ok "skip reports the freshness on one line ($out)" ;;
esac

start tracked_modification
git -C "$repo" commit -q -m one
printf 'b\n' > "$repo/a.txt"
git -C "$repo" commit -qam two
assert_eq "$(count)" 2 "a tracked modification re-runs the gate"

start untracked_file
git -C "$repo" commit -q -m one
printf 'u\n' > "$repo/untracked.txt"
git -C "$repo" commit -q --allow-empty -m two
assert_eq "$(count)" 2 "a new untracked file re-runs the gate"
printf 'v\n' > "$repo/untracked.txt"
git -C "$repo" commit -q --allow-empty -m three
assert_eq "$(count)" 3 "changed untracked content re-runs the gate"

start staged_not_worktree
git -C "$repo" commit -q -m one
printf 'b\n' > "$repo/a.txt"
git -C "$repo" add a.txt
printf 'a\n' > "$repo/a.txt"
git -C "$repo" commit -q -m two
assert_eq "$(count)" 2 "a staged difference from the tested worktree re-runs the gate"

start failing_gate
touch "$GATE_STATE/fail"
if git -C "$repo" commit -q -m one 2>/dev/null; then
    not_ok "a failing gate refuses the commit"
else
    ok "a failing gate refuses the commit"
fi
assert_eq "$(count)" 1 "the failing gate ran once"
assert_no_file "$(marker)" "a failing gate never writes the marker"
rm -f "$GATE_STATE/fail"
git -C "$repo" commit -q -m one
assert_file "$(marker)" "a later green run writes the marker"

start marker_is_not_content
git -C "$repo" commit -q -m one
marker_path=$(marker)
printf 'b\n' > "$repo/a.txt"
printf '%s\n' "$(cat "$marker_path")" > "$marker_path"
git -C "$repo" commit -qam two
assert_eq "$(count)" 2 "a stale marker cannot hide a changed tree"
case "$marker_path" in
    "$repo"/.git/*) ok "the marker lives inside the git directory" ;;
    *) not_ok "the marker lives inside the git directory ($marker_path)" ;;
esac

start unreadable_marker
git -C "$repo" commit -q -m one
printf 'not a digest\n' > "$(marker)"
git -C "$repo" commit -q --allow-empty -m two
assert_eq "$(count)" 2 "a garbled marker re-runs the gate"

if [ "$failures" -ne 0 ]; then
    printf '%s failure(s)\n' "$failures"
    exit 1
fi
printf 'all gate freshness tests passed\n'
