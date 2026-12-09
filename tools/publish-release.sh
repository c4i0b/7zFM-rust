#!/usr/bin/env bash
# Publish a GitHub Release asset, creating the release if absent and
# UPDATING it in place if present. Called by the release job of
# .github/workflows/release.yml so the create/update/verify logic
# exists only once. Exit code is not the end: the release must end up
# published, with exactly the supplied assets, and each must be these
# bytes.
#
# usage: tools/publish-release.sh <tag> <title> <notes-file> <asset-file> [asset-file ...]
# env (optional):
#   REPO    owner/repo (default: git origin, or GITHUB_REPOSITORY in CI)
#   TARGET  git ref for a new or moved release (default: main)
set -euo pipefail

die() { echo "publish-release: $*" >&2; exit 1; }

tag="${1:?usage: publish-release.sh <tag> <title> <notes> <asset>...}"
title="${2:?missing title}"
notes="${3:?missing notes file}"
shift 3
[ "$#" -gt 0 ] || die "no assets supplied"
assets=("$@")

[ -f "$notes" ] || die "no such notes file: $notes"

names=()
sums=()
for asset in "${assets[@]}"; do
    [ -f "$asset" ] || die "no such asset: $asset"
    names+=("$(basename "$asset")")
    sums+=("$(sha256sum "$asset" | cut -d' ' -f1)")
done

if [ -n "${REPO:-}" ]; then
    repo="$REPO"
elif [ -n "${GITHUB_REPOSITORY:-}" ]; then
    repo="$GITHUB_REPOSITORY"
else
    repo="$(git remote get-url origin \
        | sed -E 's#^git@github.com:##; s#^https://github.com/##; s#\.git$##')"
fi
target="${TARGET:-main}"

if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
    echo "== updating release $tag ($repo) =="
    gh release upload "$tag" "${assets[@]}" --repo "$repo" --clobber
    stale="$(gh release view "$tag" --repo "$repo" \
        --json assets --jq '.assets[].name')"
    while IFS= read -r old; do
        [ -n "$old" ] || continue
        keep=false
        for name in "${names[@]}"; do
            [ "$old" = "$name" ] && keep=true
        done
        [ "$keep" = true ] && continue
        echo "removing stale asset: $old"
        gh release delete-asset "$tag" "$old" --repo "$repo" --yes
    done <<< "$stale"
    gh release edit "$tag" --repo "$repo" --title "$title" \
        --notes-file "$notes" --draft=false --prerelease=false \
        --latest=true
    tag_sha="$(gh api "repos/$repo/commits/$target" --jq .sha)"
    gh api -X PATCH "repos/$repo/git/refs/tags/$tag" \
        -f sha="$tag_sha" -F force=true >/dev/null
    echo "tag $tag moved to $target ($tag_sha)"
else
    echo "== creating release $tag ($repo) =="
    gh release create "$tag" \
        --repo "$repo" \
        --target "$target" \
        --title "$title" \
        --notes-file "$notes" \
        --latest=true \
        "${assets[@]}"
fi

verify="$(gh release view "$tag" --repo "$repo" \
    --json isDraft,assets \
    --jq '.isDraft, (.assets | length), (.assets[] | .name + " " + .digest)')"
mapfile -t v <<< "$verify"
[ "${v[0]}" = false ] || die "release $tag is not published"
[ "${v[1]}" = "${#assets[@]}" ] \
    || die "expected ${#assets[@]} assets on $tag, got ${v[1]}"
for i in "${!names[@]}"; do
    found=false
    for line in "${v[@]:2}"; do
        [ "$line" = "${names[$i]} sha256:${sums[$i]}" ] && found=true
    done
    [ "$found" = true ] \
        || die "asset ${names[$i]} missing or digest mismatch on $tag"
done
echo "release verified: $tag, ${#assets[@]} assets: ${names[*]}"
