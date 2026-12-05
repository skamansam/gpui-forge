---
type: Guide
title: The prose gate
description: All new or changed prose follows ASD-STE100 rules. A mechanical lint enforces them on
  every touched Markdown file.
tags:
- gpui-forge
- prose
- ste100
- guide
sources:
- id: agents
  resource: https://github.com/skamansam/gpui-forge/blob/main/AGENTS.md
  title: AGENTS.md
- id: linter
  resource: https://github.com/skamansam/gpui-forge/blob/main/scripts/ste-lint.py
  title: scripts/ste-lint.py
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

Every new or changed piece of prose follows the `asd-ste100` skill. This covers
code comments, documentation, commit messages, PR descriptions, manuals and
docs.[^agents]

# The rules

- Use STE-flavored mode for explanatory prose. Keep sentences at or below 25
  words. Use active voice and simple tenses. Do not use semicolons.
- Use Strict mode for error messages, tool descriptions and instructions another
  agent must parse.
- Preserve facts, conditions, hedges and technical terms. Do not add a claim the
  source did not make.
- Apply the rule when you touch text. Do not rewrite existing prose only to
  apply the rule.[^agents]

# The gate

The linter is `scripts/ste-lint.py` and needs `python3` on PATH.[^linter] It
enforces the rule on `.md` and `.mdx` files a change touches, outside `vendor/`,
nested `*/vendor/` trees, `target/` and `node_modules/`.

- `cargo xtask check` runs it against `origin/main...HEAD` plus untracked prose
  files. `cargo xtask ste [base]` runs it alone.
- CI runs it as the `prose` job on pull requests and pushes to `main`.
- `prek install` installs the commit hook, which lints the staged files.
- The gate lints each touched file in full. A dirty file stays green until you
  touch it, then it must come out clean.
- Code comments and catalog `summary:` fields follow the same rule. The gate
  does not lint them mechanically.[^agents]

[^agents]: `AGENTS.md`
[^linter]: `scripts/ste-lint.py`
