# Notes for coding agents

## Knowledge bundle

`okf/` is an OKF v0.3 bundle of repo conventions and facts. Read `okf/index.md`
for the prose gate, release flow, verification gates and `.forge.yaml` rules.
The site serves it verbatim at `/okf/`.

## Prose style

Use the `asd-ste100` skill for every new or changed piece of prose. This rule
covers code comments, documentation, commit messages, PR descriptions, manuals
and docs.

- Use STE-flavored mode for explanatory prose. Keep sentences at or below 25
  words. Use active voice and simple tenses. Do not use semicolons.
- Use Strict mode for error messages, tool descriptions and instructions another
  agent must parse.
- Preserve facts, conditions, hedges and technical terms. Do not add a claim the
  source did not make.
- Apply this rule when you touch text. Do not rewrite existing prose only to
  apply this rule.
- Match the owner's voice per `okf/guides/voice.md`. The gate wins every
  conflict between the two.

## The prose gate

The gate enforces the rule on `.md` and `.mdx` files a change touches, outside
`vendor/`, nested `*/vendor/` trees, `target/` and `node_modules/`. The linter
is `scripts/ste-lint.py` and needs `python3` on PATH.

- `cargo xtask check` runs it against `origin/main...HEAD` plus untracked
  prose files. `cargo xtask ste [base]` runs it alone.
- CI runs it as the `prose` job on pull requests and pushes to `main`.
- `prek install` installs the commit hook, which lints the staged files.
- The gate lints each touched file in full. A dirty file stays green until
  you touch it, then it must come out clean.
- Code comments and catalog `summary:` fields follow the same rule but the
  gate does not lint them mechanically. They stay advisory.
- `.vale.ini` mirrors the gate for editor integration. It enables the
  `Vale`, `STE` and `Voice` styles on `.md` and `.mdx` files. `STE`
  matches this linter. `Voice` carries the owner's style. Run
  `vale FILE` on one file. The gate above stays authoritative.

## Releasing

Releases are semver tags (`v0.9.6`). `scripts/release.sh` cuts one
from a checkout: `patch` (default), `minor`, `major`, `--preview` for a
branch-scoped build, `--rebuild vX.Y.Z` to re-upload a version's assets.

Three workflows own the pipeline:

- `release.yml` builds the 5-OS matrix and publishes. A `v*` tag push or
  a dispatch with `mode: create` makes the release. `mode: update`
  re-uploads an existing one. A `-` in the version marks it prerelease.
- `release-preview.yml` runs when a PR leaves draft, or on manual
  dispatch, and cuts `v<base>-preview.<branch>.<n>` releases through
  `mode: create`. Doc-only PRs do not trigger it.
- `bump-version.yml` bumps Cargo.toml on a merged PR: label `bug` →
  patch (default), `enhancement`/`feature` → minor, `breaking` → major.
  Then it dispatches `mode: create`.

A `GITHUB_TOKEN` tag push never starts a workflow. The bot paths
dispatch `release.yml` instead. Its publish step creates the tag at
the built ref.

Do not re-point an existing tag at a new commit. Each fix ships under
a new release number so users and package managers can tell builds
apart.

## Devin Review

The user has turned off automatic Devin Reviews. Upon request, re-trigger it with a PR comment
reading `/devin review` — a space, not a dash.
