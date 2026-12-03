#!/usr/bin/env bash
# Cut the next release from HEAD with a semver tag: v0.9.6, v0.10.0 and
# so on. Usage:
#
#   scripts/release.sh [patch|minor|major]   # default: patch
#   scripts/release.sh --preview             # preview tag for this branch
#   scripts/release.sh --rebuild v0.9.6      # rebuild, re-upload, no bump
#
# The tag carries the release version and pushing it runs the Release
# workflow. The workspace `version` in Cargo.toml tracks the same number
# so `--version` and the update check agree. `--preview` tags HEAD with
# `v<base>-preview.<branch>.<n>` and pushes — the release lands marked
# prerelease. `--rebuild` dispatches Release in `update` mode instead.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

kind="${1:-patch}"
branch=$(git branch --show-current)

latest=$(git tag -l 'v[0-9]*' --sort=-v:refname | grep -v -- - | head -1 || true)
base=${latest#v}
[ -n "$base" ] || base=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

if [ "$kind" = "--rebuild" ]; then
  ver="${2:?usage: release.sh --rebuild vX.Y.Z}"
  ver=${ver#v}
  gh workflow run release.yml --ref "$branch" -f version="$ver" -f mode=update
  echo "release: rebuild of v$ver dispatched — Release uploads onto it"
  exit 0
fi

if [ "$kind" = "--preview" ]; then
  slug=$(echo "$branch" | tr '[:upper:]' '[:lower:]' | \
    tr -c 'a-z0-9.-' '-' | sed 's/^-*//; s/-*$//')
  n=$(git tag -l "v*-preview.${slug}.*" | wc -l)
  n=$((n + 1))
  next=$(echo "$base" | awk -F. '{printf "%d.%d.%d", $1, $2, $3 + 1}')
  tag="v${next}-preview.${slug}.${n}"
  git tag -a "$tag" -m "Preview $tag"
  git push origin "$branch" "$tag"
  echo "release: tagged $tag — the tag push runs the Release workflow"
  exit 0
fi

case "$kind" in
  patch|minor|major) ;;
  *) echo "release: unknown kind '$kind' — patch|minor|major" >&2; exit 2 ;;
esac
semver=$(echo "$base" | awk -F. -v k="$kind" \
  '{if(k=="major"){printf "%d.0.0",$1+1}
    else if(k=="minor"){printf "%d.%d.0",$1,$2+1}
    else{printf "%d.%d.%d",$1,$2,$3+1}}')

# The first bare `version =` line is [workspace.package]'s. `sed 0,/re/`
# is GNU-only — perl keeps this portable to macOS dev machines.
perl -pi -e 'unless ($done) { $done = s/^version = "[^"]*"/version = "'"$semver"'"/ }' Cargo.toml
# The lockfile tracks the workspace version — regenerate it before the
# commit or the push gate's compile dirties it and the push fails.
cargo metadata --format-version 1 --quiet > /dev/null
git add Cargo.toml Cargo.lock
git commit -m "Bump the release version to $semver (v$semver)"
git tag -a "v$semver" -m "Release v$semver"
git push origin "$branch" "v$semver"
echo "release: tagged v$semver — the tag push runs the Release workflow"
