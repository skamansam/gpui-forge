---
okf_version: '0.3'
title: gpui-forge repository knowledge
description: Conventions, gates and architecture facts for the gpui-forge repo. Read it before
  changing code in this repository.
---

# Start here

* [The prose gate](guides/prose-gate.md) - Every touched `.md` file must pass the STE lint.
* [The owner's voice](guides/voice.md) - Match the owner's blog voice when you write prose.
* [Verification commands](guides/verification.md) - The gates a change must pass before push.
* [The catalog contract](preferences/catalog-contract.md) - The schema allows only declared props, and `component:` must resolve upstream.

# Subdirectories

* [Guides](guides/index.md) - How the docs tree, releases and gates work.
* [Preferences](preferences/index.md) - Authoring rules for `.forge.yaml` documents and catalogs.
* [References](references/index.md) - Architecture facts about bases and adapters.
* [Project notes](project-notes/index.md) - Internal trackers that live under `docs/notes/`.

# Repository

* [gpui-forge](about.md) - Rust GPUI project with an STE100 prose gate and tagged releases.
