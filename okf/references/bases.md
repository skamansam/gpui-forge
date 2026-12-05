---
type: Reference
title: Bases and adapters
description: Four bases compile to WebAssembly for the site canvas. Each base's widgets come from a
  library adapter in a `forge-lib-*` crate.
tags:
- gpui-forge
- bases
- adapters
- reference
sources:
- id: design
  resource: https://github.com/skamansam/gpui-forge/blob/main/docs/design/multi-base.md
  title: docs/design/multi-base.md
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

A document picks a `base:` and each element resolves through that base's
catalog. `use:` imports extra libraries, so `base: gpui-kit` documents can also
use `adabraka.*` elements.[^design]

# The wasm-capable bases

`gpui-kit`, `bezel`, `iced` and `ratatui` all compile to WebAssembly and render
on the site canvas. `guise` is native-only.[^design]

# The adapter split

- `forge-lib-*` crates adapt a widget library to the Forge node tree. Each
  adapter is a registry of dispatch arms, one per catalog element.
- `gpui-forge-runtime` renders nodes on every base. `forge-web-canvas` compiles
  it to wasm for the site.
- `forge-lib-adabraka` renders `adabraka.*` elements through a gpui-pre fork of
  adabraka-ui vendored under `vendor/adabraka-ui`. Upstream adabraka-ui targets
  gpui-component. The fork retargets it.[^design]

# Coverage

Adapters implement a subset of their catalogs. Unimplemented elements render a
placeholder rather than failing. The trackers under `docs/notes/` list which
widgets each port covers — see [the tracker note](../project-notes/trackers.md).

[^design]: `docs/design/multi-base.md`
