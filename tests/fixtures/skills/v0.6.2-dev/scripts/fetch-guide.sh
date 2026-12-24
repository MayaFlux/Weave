#!/usr/bin/env bash
# Install or refresh the MayaFlux autonomous guide as the `mayaflux` skill beside this skill.
#
# Usage: bash fetch-guide.sh [ref]
#   ref: a branch or tag of https://github.com/MayaFlux/autonomous-guide (default: main)
#
# Needs curl and tar. Prints one of: "installed <sha>", "updated <old> -> <sha>",
# "current <sha>", "kept: ..." or "failed: ...". Exits non-zero only on failure.
# A `mayaflux` folder with no .guide-revision file was put there by hand and is kept.

set -u
repository="MayaFlux/autonomous-guide"
ref="${1:-main}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
skills="$(cd "$here/../.." && pwd)"
target="$skills/mayaflux"
marker="$target/.guide-revision"

fail() {
    echo "failed: $1" >&2
    exit 1
}

command -v curl >/dev/null || fail "curl is not available"
command -v tar >/dev/null || fail "tar is not available"

sha="$(curl -fsSL --max-time 20 -H "Accept: application/vnd.github.sha" \
    "https://api.github.com/repos/$repository/commits/$ref")" || fail "could not reach GitHub for $ref"
[[ "$sha" =~ ^[0-9a-f]{40}$ ]] || fail "unexpected answer for $ref"

if [[ -d "$target" && ! -f "$marker" ]]; then
    echo "kept: $target was installed by hand"
    exit 0
fi
previous=""
[[ -f "$marker" ]] && previous="$(tr -d '[:space:]' < "$marker")"
if [[ "$previous" == "$sha" ]]; then
    echo "current $sha"
    exit 0
fi

work="$(mktemp -d "$skills/.mayaflux-guide.XXXXXX")" || fail "cannot write in $skills"
trap 'rm -rf "$work"' EXIT
curl -fsSL --max-time 120 "https://codeload.github.com/$repository/tar.gz/$sha" | tar -xz -C "$work" \
    || fail "download of $sha failed"
source_dir="$work/autonomous-guide-$sha/mayaflux"
[[ -f "$source_dir/SKILL.md" ]] || fail "the archive has no mayaflux/SKILL.md"
echo "$sha" > "$source_dir/.guide-revision"

if [[ -d "$target" ]]; then
    mv "$target" "$work/previous" || fail "cannot move the old guide aside"
fi
if ! mv "$source_dir" "$target"; then
    [[ -d "$work/previous" ]] && mv "$work/previous" "$target"
    fail "cannot put the guide in place"
fi

if [[ -n "$previous" ]]; then
    echo "updated $previous -> $sha"
else
    echo "installed $sha"
fi
