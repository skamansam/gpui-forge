---
type: Guide
title: Documentation layout
description: Docs follow the Diataxis quadrants. Directory names are sidebar categories, file names
  are page slugs, and internal notes stay unpublished.
tags:
- gpui-forge
- docs
- guide
sources:
- id: readme
  resource: https://github.com/skamansam/gpui-forge/blob/main/docs/README.md
  title: docs/README.md
- id: docs-ts
  resource: https://github.com/skamansam/gpui-forge/blob/main/site/src/lib/docs.ts
  title: site/src/lib/docs.ts
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

The `docs/` tree follows the [Diataxis](https://diataxis.fr/) framework.[^readme]

# Rules

- **Directory is category.** `tutorials/`, `how-to/`, `reference/` and
  `explanation/` are the four published quadrants. The directory name is the
  sidebar category on the docs site.[^readme]
- **File name is slug.** Page URLs stay `/docs/<slug>` when a page moves between
  quadrants, so slugs must be unique across the whole tree.[^readme]
- **`design/` and `notes/` are internal.** Only category directories publish.
  `site/src/lib/docs.ts` holds the `CATEGORY_ORDER` and `PAGE_ORDER` lists that
  drive the sidebar.[^docs-ts]
- **Images live in `docs/assets/`.** `site/scripts/sync-assets.mjs` copies them
  to `static/docs-assets/` at build time.[^readme]
- **Register pages in `docs/README.md`.** Each quadrant table lists every page
  in that directory. Add the slug to `PAGE_ORDER` in `docs.ts` too.
- **Generated pages stay generated.** `reference/components.md` and
  `ALL-COMPONENTS.md` come from `site/scripts/`. Do not edit them.

# Where to put a page

Tutorials teach a newcomer a task end to end. How-to guides answer a focused
question. Reference documents the syntax and schema. Explanation covers design
decisions and internals. Working trackers and design notes go in `docs/notes/`
or `docs/design/` and stay unpublished.[^readme]

# Per-library docs

Each widget set gets `docs/reference/<library>-widgets.md` for the published
element reference and `docs/notes/<library>-coverage.md` for the internal
tracker. The `-coverage` suffix keeps the tracker slug clear of the reference
slug. The reference page follows `ratatui-widgets.md`: intro, style keys,
interaction model, element tables by catalog group.[^readme]

[^readme]: `docs/README.md`
[^docs-ts]: `site/src/lib/docs.ts`
