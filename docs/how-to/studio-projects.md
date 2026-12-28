# Projects and files

A Forge project is basically one YAML file. Studio's file model follows
that — you can keep a document in memory for as long as you like. A folder
is only needed once you do something that requires one.

## The File menu

| Item | What it does |
|---|---|
| **New** | An empty gpui-kit document, unsaved. |
| **Open…** | A `.forge.yaml` document. |
| *recents* | Recently opened documents. The list persists at `~/.local/share/gpui-forge/recent.txt`. |
| **Save** | Writes in place. On an unsaved document it becomes Save As and asks for a location. |
| **Quit** | Stops proof hosts and exits. |

## The Project menu

| Item | What it does |
|---|---|
| **New Project…** | A four-step wizard: base, name and location, template, optional libraries. It runs `forge new` into the folder you pick — the project lands on disk at once. |
| **Open Project…** | A `forge.toml` — its [`forge.document`](../reference/forge-toml.md) resolves the doc, and the manifest dir becomes the project dir for `src:` and `base_dir` resolution. |
| *recents* | Recently opened projects. The list persists at `~/.local/share/gpui-forge/recent-projects.txt`. |
| **Save Project** | Writes the open project's `forge.toml` in place. |
| **Blank** | Generates a skeleton app into the project. |
| **Demo App** | Generates the demo app into the project. |
| **Proof in Host…** | Spawn the [native preview host](../explanation/studio-preview.md) for the document's base. |

## The project sidebar

The left rail is a file viewer rooted at the open document's folder — the
last-opened project root, or Studio's launch directory before anything
loads. It filters out VCS and build noise (`target`, `node_modules`,
dot-files), and caps the scan's depth and entry count so a huge tree can't
stall the UI. The panel is resizable. A double-click opens the file on
the tab that fits its type. Markdown lands on **Ledger**, a theme JSON on
**Oxide**, a `*.forge.yaml` on **Mold**, a `*.catalog.yaml` on
**Rack**, code on **Anvil**. A
matching [file association](studio-themes.md) wins over the built-in
routes. An unknown type asks through the app chooser.

With a project open the rail shows the project hierarchy, not a raw
filesystem scan. `forge.toml` sits first — a double-click opens the
**Workbench** tab. One folder per application follows: `files` holds the
documents the app claims (`meta.window` members, `meta.include` pulls,
`forge.documents` entries), and `assets` shows its asset directory when
one exists. This is the same grouping `forge skeleton` applies — a
`*.forge.yaml` nothing claims is simply not in the view.

Rows carry a tooltip of the form `path - linked by declarer`. The
declarer is the file that pulls the row into the project. Manifest
entries and app folders link by `forge.toml`. A `meta.window` member
links by its window document. A `meta.include` pull links by the
including document. Hover a row to learn why the file is in the project.

Each application row shows an icon for its base: `app-window` for
gpui-kit, `terminal` for ratatui, `snowflake` for iced, `venetian-mask`
for guise, `frame` for bezel, `monitor-play` for adabraka. A spec icon
overrides the default: `meta.icon` on the window document, or
`package.icon` for the primary application. The file must live under
the project root to resolve.

The **project** button flips the rail into **files** mode — a plain
filesystem listing of the same folder, strays and all. Right-clicking a
`*.forge.yaml` row there offers **Add to project**, which appends it to
`[forge] documents` (the primary app's member list) and reloads.

Both modes browse lazily. Folders open collapsed, and expanding one scans
just that level, so a deep tree never stalls the listing. Forge files
get their own glyphs — `forge.toml` shows a package, `*.forge.yaml` an
app window, `*.catalog.yaml` a library, `*.base.yaml` layers. Other yaml
files get sniffed for a signature (`catalog:`, `base:`, `extends:`) and
a settings icon. A file open in any surface marks its rows bold with a
trailing accent dot. A doc open on Ledger and a source open on Anvil
can both show at once.

The box above the tree searches file *contents* — type text and the rail
lists `file:line` match rows across the project instead of the tree.
Clearing the box puts the tree back. The tree's own filter box narrows by
name.

Right-clicking a row offers file actions. **New document here** creates the
first free `untitled{,-N}.forge.yaml` in that folder, seeded with the open
document's base, and opens it. **Reveal in file manager** opens the OS file
browser at the row's folder. **Rename…** prompts for a new name —
`*.forge.yaml` files keep their suffix. Renaming the open document re-points
saves at the new path.

## Saving

Save writes the *preserving* writer's output — your anchors, comments, and
formatting stay put wherever the writer can prove they're unchanged. The
status bar shows the open `file` path and `project` dir.

## The Workbench tab

With a `forge.toml` open, a **Workbench** tab appears next to the document
tabs (`if: $studio.project`). It edits the manifest itself in two views:

- **Editor** — a form over the manifest keys. Package identity
  (`name`/`version`/`id`/`title`/`icon`/`binary`), the build group
  (`base`, entry `document`, `watch`, member `documents` one per line),
  extra applications (`name = doc` per line, the name optional), and the
  `assets`/`themes`/`icons` directories.
- **Source** — the raw TOML in a code editor.

**Apply** writes `forge.toml` back to disk and re-loads the project, so
`document`/`icons`/`assets`/`themes` changes take effect without
reopening. The Editor patches the file's named keys — comments and
untouched sections survive, and an emptied field removes its key.

## The Rack editor

A `*.catalog.yaml` that parses as a catalog manifest opens the **Rack**
tab. The tab is a form over the file instead of its text. A sidebar
lists **Catalog Info** and one page per element, sorted by name. Catalog
Info edits the `library`/`name`/`version`/`license`/`bases` fields. Each
element page edits its `summary`/`icon`/`group`/`component`/`content`/
`children`/`canvas`/`feature` fields, plus props (name, type, enum
values, default, `required`/`bindable`, summary) and events. **+ Add**
in the sidebar adds an element. List buttons add and remove prop and
event rows. **Save** writes the manifest back — it checks before writing
and reports a broken model in the status bar instead of saving it.
Saving rewrites the file in canonical form: comments and custom
formatting do not survive.

## Watching for external changes

Watching is opt-in, not automatic. `meta: {watch: "true"}` on a document
(or `[forge] watch = true` in the project manifest, which also watches
`forge.toml` itself) tells Studio to poll the file. A change re-checks and
re-renders it. No manual refresh. A broken edit keeps the last-good
copy while the parse error lands in the status bar and diagnostics markers.
Studio's own shell (`studio.forge.yaml`) opts in the same way.

## Dialogs

`Dialog#name:` declarations open as real windows via `open_dialog("name")` —
Studio's own New Project and Preferences dialogs are Forge dialogs, with their
own bound state. Your documents get the same treatment: a doc that declares a
dialog can open it from a menu or button.

## From document to app

When a document is ready to ship, the CLI takes over:
[`forge build`](../reference/forge-cli.md) scaffolds a native app crate around
it and [`forge package`](../reference/forge-cli.md) produces an OS bundle.
That's the whole pipeline — document to installer. The
[forge.toml reference](../reference/forge-toml.md) covers what a project
manifest adds.
