# Documentation index

The documentation follows the [Diataxis](https://diataxis.fr/) framework.
Each directory is one quadrant. The directory name is the sidebar category
on the docs site. The file name is the page slug, unique across the tree.
URLs stay `/docs/<slug>` when a page moves between quadrants — no broken
links, no redirect juggling.

- **Tutorials** (`tutorials/`) — learning-oriented. A newcomer builds a
  working example step by step.
- **How-to guides** (`how-to/`) — task-oriented. A reader who knows the
  basics reaches a specific goal.
- **Reference** (`reference/`) — information-oriented. The complete and
  accurate technical description.
- **Cheat sheets** (`cheatsheet/`) — one complete, working file per
  format, every key commented in place.
- **Explanation** (`explanation/`) — understanding-oriented. Why the
  design works the way it does.

`design/` and `notes/` hold internal documents. The docs site does not
publish them. `design/` collects RFCs and decision records (explanation
material for maintainers). `notes/` collects trackers.

## Tutorials

| Page | What you build |
|---|---|
| [getting-started.md](tutorials/getting-started.md) | Install, open the tools, check your first document |
| [markdown-app.md](tutorials/markdown-app.md) | A markdown notes app with a file browser |
| [state-and-bindings.md](tutorials/state-and-bindings.md) | The app plus view modes, driven by several `state:` variables |
| [library-imports.md](tutorials/library-imports.md) | The app plus elements from two imported libraries |
| [loops.md](tutorials/loops.md) | The app plus a `for:` loop over a state list |
| [conditionals.md](tutorials/conditionals.md) | The app plus `if:`/`else:`/`match:` UI states |
| [named-areas.md](tutorials/named-areas.md) | The app refactored into `&name` ref blocks and a `Dialog#` |
| [custom-elements.md](tutorials/custom-elements.md) | The app plus `forge.*` widgets with bound outputs and templates |
| [loose-ends.md](tutorials/loose-ends.md) | The app plus a `menus:` bar and `keymap:` shortcuts |
| [programming.md](tutorials/programming.md) | The app plus the Rust hooks that make it work |
| [capstone.md](tutorials/capstone.md) | The full app — every feature, built and hooked in Rust |
| [github.md](tutorials/github.md) | Special: local hooks, CI and release pipelines on GitHub |
| [ai-agent.md](tutorials/ai-agent.md) | Special: hand the programming and GitHub bits to an agent |

## How-to guides

| Page | Task |
|---|---|
| [yaml-validation.md](how-to/yaml-validation.md) | Check `.forge.yaml` in Studio or a schema-aware editor |
| [adapters.md](how-to/adapters.md) | Write a `ForgeLibrary` adapter for a component crate |
| [studio-editing.md](how-to/studio-editing.md) | Edit documents with the palette, outline and inspector |
| [studio-projects.md](how-to/studio-projects.md) | Work with files, projects and recent documents in Studio |
| [studio-themes.md](how-to/studio-themes.md) | Pick, edit and persist Studio themes |
| [playground.md](how-to/playground.md) | Build documents in the browser playground |
| [keys-menus-windows.md](how-to/keys-menus-windows.md) | Bind keys per mode, declare menus and open extra windows |

## Reference

| Page | Covers |
|---|---|
| [forge-yaml.md](reference/forge-yaml.md) | The `.forge.yaml` syntax — nodes, values, control flow, anchors |
| [document-model.md](reference/document-model.md) | The canonical AST every encoding maps to |
| [style-layout.md](reference/style-layout.md) | Every `style:` key and value type |
| [state-inspector.md](reference/state-inspector.md) | `state:` declarations and `forge.Vars` |
| [forge-elements.md](reference/forge-elements.md) | The `forge.*` built-in elements and the custom-widget contract |
| [catalog-manifest.md](reference/catalog-manifest.md) | The manifest format behind element validation |
| [components.md](reference/components.md) | Generated list of all supported elements (do not edit by hand) |
| [ratatui-widgets.md](reference/ratatui-widgets.md) | The ratatui base's element set |
| [adabraka-widgets.md](reference/adabraka-widgets.md) | The adabraka adapter's element set on gpui-kit |
| [forge-cli.md](reference/forge-cli.md) | Every `forge` command |
| [forge-toml.md](reference/forge-toml.md) | The `forge.toml` project manifest |

## Cheat sheets

| Page | Format |
|---|---|
| [myApp.forge.yaml.md](cheatsheet/myApp.forge.yaml.md) | `.forge.yaml` — every key and feature, commented, `forge check`-green |
| [my.project.toml.md](cheatsheet/my.project.toml.md) | `forge.toml` — every manifest key, commented |
| [myWidgets.catalog.yaml.md](cheatsheet/myWidgets.catalog.yaml.md) | `*.catalog.yaml` — every catalog-manifest key, commented |
| [glossary.md](cheatsheet/glossary.md) | Every Forge term in one line — plus the terminology-moves table |

## Explanation

| Page | Explains |
|---|---|
| [studio.md](explanation/studio.md) | What Forge Studio is and how it renders its own document |
| [studio-preview.md](explanation/studio-preview.md) | Embedded canvas, compat canvas and out-of-process hosts |
| [studio-tui.md](explanation/studio-tui.md) | How Studio edits terminal UIs on a live cell canvas |
| [preview.md](explanation/preview.md) | The WASM web canvas and what renders per base |
| [web-examples.md](explanation/web-examples.md) | What the examples page shows and how each demo renders |

## Internal documents

| Page | Type |
|---|---|
| [design/project-manifest.md](design/project-manifest.md) | Decision record — why `forge.toml` stays optional |
| [design/multi-app-projects.md](design/multi-app-projects.md) | Design — projects as groups of applications |
| [design/multi-base.md](design/multi-base.md) | RFC — the base + adapter architecture |
| [design/hooks.md](design/hooks.md) | Design — the hook bridge between documents and Rust |
| [design/canvas-embedding.md](design/canvas-embedding.md) | RFC — embedding foreign previews in the canvas |
| [design/imports.md](design/imports.md) | Design — the `use:` grammar, catalog paths and conflict notices |
| [notes/upstream-ports.md](notes/upstream-ports.md) | Tracker — library ports to registered bases |
| [notes/adabraka-coverage.md](notes/adabraka-coverage.md) | Tracker — adabraka-ui widget coverage on the gpui-kit canvas |
| [notes/acpilot-tui-widgets.md](notes/acpilot-tui-widgets.md) | Tracker — ACPilot TUI custom widgets and the Forge widget gaps |

## Writing documentation

Pick the directory by reader intent:

- Teach a newcomer step by step — `tutorials/`
- Help a reader finish a task — `how-to/`
- Describe a surface completely and accurately — `reference/`
- Explain a design decision or mechanism — `explanation/`
- Record a decision or RFC for maintainers — `design/`
- Track work in progress — `notes/`

Rules:

- Keep file slugs unique across the whole tree. Moving a page between
  quadrants keeps its `/docs/<slug>` URL.
- Register every new page in its quadrant table above and in the
  `PAGE_ORDER` list in `site/src/lib/docs.ts`.
- Do not edit `reference/components.md` — `site/scripts/` generates it.
- `design/` and `notes/` stay internal. The site does not publish them.
  Links from published pages into `notes/` work on GitHub only.
- The STE prose gate lints every `.md` a change touches. Keep sentences
  at or below 25 words and use active voice.

## Per-library docs

Each widget set gets one published reference page and one internal
tracker while coverage is incomplete:

- `docs/reference/<library>-widgets.md` — the published element
  reference. Follow `ratatui-widgets.md`: intro, style keys,
  interaction model, element tables by catalog group.
- `docs/notes/<library>-coverage.md` — the implementation tracker.
  Mark it complete or retire it when the set finishes.
- `catalogs/<library>.catalog.yaml` is the machine-readable contract.
  The reference page summarizes it and `components.md` enumerates it.

The `-coverage` suffix keeps the tracker slug clear of the reference
page's `-widgets` slug.
