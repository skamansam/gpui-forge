#!/usr/bin/env bash
# Cut the next release tag from HEAD: v0.9.001, v0.9.002, and so on.
# The tag carries the release version. The workspace `version` in
# Cargo.toml tracks the nearest semver so `--version` and the update
# check agree. Usage: scripts/release.sh
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

latest=$(git tag -l 'v[0-9]*' --sort=-v:refname | head -1)
[ -n "$latest" ] || { echo "release: no v* tags found" >&2; exit 1; }

counter=$(echo "${latest#v}" | awk -F. '{printf "%s.%s.%03d", $1, $2, $3 + 1}')
semver=$(echo "$counter" | awk -F. '{printf "%d.%d.%d", $1, $2, $3}')

# The first bare `version =` line is [workspace.package]'s.
sed -i "0,/^version = \"[^\"]*\"/s//version = \"$semver\"/" Cargo.toml
# The lockfile tracks the workspace version — regenerate it before the
# commit or the push gate's compile dirties it and the push fails.
cargo metadata --format-version 1 --quiet > /dev/null
git add Cargo.toml Cargo.lock
git commit -m "Bump the release version to $semver (v$counter)"
git tag -a "v$counter" -m "Release v$counter"
branch=$(git branch --show-current)
git push origin "$branch" "v$counter"
echo "release: tagged v$counter — the tag push runs the Release workflow"
