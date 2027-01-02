---
type: Project Note
title: Internal trackers
description: docs/notes holds working trackers for port status and widget coverage. They stay
  unpublished. Update them as work lands.
tags:
- gpui-forge
- trackers
- project-note
sources:
- id: widgets
  resource: https://github.com/skamansam/gpui-forge/blob/main/docs/notes/adabraka-coverage.md
  title: docs/notes/adabraka-coverage.md
- id: ports
  resource: https://github.com/skamansam/gpui-forge/blob/main/docs/notes/upstream-ports.md
  title: docs/notes/upstream-ports.md
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

`docs/notes/` holds internal working documents. They do not publish to the
site — see [the docs layout](../guides/docs-layout.md).

# The trackers

- `docs/notes/adabraka-coverage.md` — which `adabraka.*` elements
  `forge-lib-adabraka` implements, which are pending, and what blocks each.
  Update it when an adapter arm lands.[^widgets]
- `docs/notes/upstream-ports.md` — status of every upstream widget-library port,
  landed and planned.[^ports]
- `docs/notes/acpilot-tui-widgets.md` — the widgets ACPilot still builds as
  custom elements and the Forge ratatui widget gaps that block the move.[^acpilot]

`docs/README.md`'s internal-documents table lists all three.

[^widgets]: `docs/notes/adabraka-coverage.md`
[^ports]: `docs/notes/upstream-ports.md`
[^acpilot]: `docs/notes/acpilot-tui-widgets.md`
