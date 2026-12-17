---
type: Guide
title: Releases
description: Semver tags cut releases through three workflows. A tag never re-points at a new
  commit.
tags:
- gpui-forge
- releases
- guide
sources:
- id: agents
  resource: https://github.com/skamansam/gpui-forge/blob/main/AGENTS.md
  title: AGENTS.md
- id: script
  resource: https://github.com/skamansam/gpui-forge/blob/main/scripts/release.sh
  title: scripts/release.sh
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

Releases are semver tags (`v0.9.6`). `scripts/release.sh` cuts one from a
checkout: `patch` (default), `minor`, `major`, `--preview` for a branch-scoped
build, `--rebuild vX.Y.Z` to re-upload a version's assets.[^script]

# The three workflows

- `release.yml` builds the 5-OS matrix and publishes. A `v*` tag push or a
  dispatch with `mode: create` makes the release. `mode: update` re-uploads an
  existing one. A `-` in the version marks it prerelease.
- `release-preview.yml` runs when a PR leaves draft, or on manual
  dispatch, and cuts `v<base>-preview.<branch>.<n>` releases through
  `mode: create`. Doc-only PRs do not trigger it.
- `bump-version.yml` bumps Cargo.toml on a merged PR: label `bug` → patch
  (default), `enhancement`/`feature` → minor, `breaking` → major. Then it
  dispatches `mode: create`.[^agents]

# The tag rule

A `GITHUB_TOKEN` tag push never starts a workflow. The bot paths dispatch
`release.yml` instead. Its publish step creates the tag at the built ref.

Do not re-point an existing tag at a new commit. Each fix ships under a new
release number so users and package managers can tell builds apart.[^agents]

[^agents]: `AGENTS.md`
[^script]: `scripts/release.sh`
