---
type: Guide
title: Verification commands
description: The gates a change must pass. The pre-push hook runs the same checks CI does, so a
  green push means green CI.
tags:
- gpui-forge
- verification
- guide
sources:
- id: precommit
  resource: https://github.com/skamansam/gpui-forge/blob/main/.pre-commit-config.yaml
  title: .pre-commit-config.yaml
- id: script
  resource: https://github.com/skamansam/gpui-forge/blob/main/scripts/ci-local.sh
  title: scripts/ci-local.sh
- id: agents
  resource: https://github.com/skamansam/gpui-forge/blob/main/AGENTS.md
  title: AGENTS.md
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

`prek install` sets up the hooks. `pre-commit` stays fast (the [prose
gate](prose-gate.md) only). `pre-push` runs `scripts/ci-local.sh`, which mirrors
CI. Expect it to take several minutes on a cold build.[^precommit][^script]

# What the parity gate runs

- `cargo xtask ci` — rustfmt, clippy with `-D warnings`, the STE lint and the
  workspace test suite.
- `cargo xtask schemas --check` — the published JSON schemas in
  `site/static/schema/` must match the catalogs.
- Feature guards — `forge-spec` stays GPUI-free and each base builds alone.
- wasm canvas checks — all four wasm-capable bases compile for
  `wasm32-unknown-unknown`. See [bases](../references/bases.md).
- `npm ci` in `site/` — the lockfile must stay in sync.
- `cargo xtask components --check` runs separately in the `drift` workflow. It
  catches catalog `component:` paths that no longer resolve upstream.

# Narrower checks while iterating

- `cargo check -p <crate>` and `cargo test -p <crate>` for fast loops.
- `forge check <doc.forge.yaml>` checks one document against the catalog.
- `cargo xtask ste [base]` for just the prose lint.
- `site/scripts/build-canvas.sh` rebuilds the checked-in wasm canvas bundles.

[^precommit]: `.pre-commit-config.yaml`
[^script]: `scripts/ci-local.sh`
