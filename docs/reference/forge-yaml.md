# Forge YAML

Status: **draft** (spec version `1.0`).

Forge documents are **plain YAML 1.2** with a JSON Schema. Any YAML parser, YAML↔JSON converter,
linter or schema-aware editor works on them. The same tree encoded as JSON is the Forge JSON format.
Both encode the
[document model](document-model.md).

File extension: `.forge.yaml` (`.forge.json` for JSON).

## At a glance

```yaml
# yaml-language-server: $schema=https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
forge: "1.0"
base: gpui-kit
use:
  ely: ely-core ^0.2
meta:
  title: Login

root:
  VStack#root:
  style:
    gap: 12px
    padding: 24px
    align: center
  children:
    - Text: "Welcome back, {$user.name}"
      style:
        size: lg
    - Input#email:
      value: bind $form.email
      placeholder: Email
    - Button: Sign in
      variant: Primary
      disabled: $form.invalid
      on click: sign_in()
    - ely.Badge: beta   # libraries are addressed by their import alias
```

## Top-level keys

| Key | Required | Meaning |
|---|---|---|
| `$schema` | no | Schema URL (also accepted as a `# yaml-language-server: $schema=…` comment) |
| `forge` | yes | Spec version, as a string (`"1.0"`) — see Versioning below |
| `base` | no | Base component system (`gpui-kit`, `ratatui`, `bezel`, `adabraka`, `gpui-0.2`, and the scaffolded `iced`). Defaults to the project's `forge.toml` |
| `extends` | no | A `forge.toml` or settings yaml this document inherits from, relative to the document's directory. The doc wins every key it declares — see [extends](../design/extends.md) |
| `use` | no | Element imports — a list of `target` or `alias: target` entries (see Imports below). The `alias → "<library-id> [<version-req>]"` mapping form still parses |
| `catalogs` | no | Catalog manifest paths this document resolves `use:` from. Paths are relative to the document's directory. They load ahead of the project's `forge.catalogs` and the bundled catalogs. A `use:` path entry covers this for most documents |
| `meta` | no | Map of string → string (title, description, …). `meta: {watch: "true"}` opts the document into Studio hot reload. Edits on disk re-validate and re-render it, and a parse failure keeps the last-good copy (diagnostics land in the status bar + markers). `meta.title` names the app. The skeleton bakes it into the window title. A remote preview host sets its window title to it when the document loads. Build-level keys: `meta.assets` names the app's asset directory, `meta.include` lists sibling documents the build pulls in, and `meta.window` points a member document at its application's entry document. |
| `state` | no | Declared state vars — `path: type` seeds the type's zero value (`slider: number` → `0`). A non-type value is a literal seed (`ready: true`, `width: 28`, a YAML list or mapping). See [State Inspector](state-inspector.md) |
| `root` | yes | The root node |
| `keymap` | no | Modal key bindings — `mode: $var` picks the state path holding the active mode (default: `mode`), and each other key is a mode group mapping `key: call()`. `*` binds in every mode |
| `menus` | no | Native menu bar — `MenuName: [items]`. An item is `-` (separator), `{label, key?, call}` or `{menu, items}` for a submenu |
| `windows` | no | Extra OS windows — `{name, title?, width?, height?, state?, root?}`. Each opens as its own view with its own state root |

### Base and library prerequisites

A `base:` picks which renderer runs the document. Most bases are pure Rust
and need nothing extra. A few libraries and bases require system packages at
build or run time:

| Base / `use:` library | Requirement |
|---|---|
| `gpui-video-player` | GStreamer 1.14+ and its plugins — [install guide](https://github.com/GStreamer/gstreamer-rs#installation) (Debian: `libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev`. macOS: `brew install gstreamer`. Windows: the MSVC runtime+devel MSIs) |
| `iced` | A GPU the app can open a surface on — wgpu needs Vulkan/Metal/DX12 (the web canvas targets WebGL2) |
| `gpui-kit`, `bezel`, `adabraka`, `guise`, `ratatui` | No system deps — pure Rust |

Everything else (`ely-core`, `gpui-kit`, `gpui-flow`, `base-gpui`,
`gpui-apple-hig`, `gpui-pdf`, `gpui-whiteboard`, `ratex-gpui`) is pure Rust
and builds anywhere the base does.

[ratatui-widgets.md](ratatui-widgets.md) documents the ratatui base's
element set: core `ratatui::widgets` arms,
Forge primitives, and the extension crates each widget wraps.

## Imports — `use:`

Each `use:` item is a scalar target or a single-pair `alias: target` map:

```yaml
forge: "1.0"
use:
  - ely-core@^0.2            # lib-id@version — alias defaults to the lib-id
  - ./widgets.catalog.yaml   # catalog file — alias defaults to its `library:`
  - foo: ./widgets.catalog.yaml
  - kit: gpui-kit
root:
  ely-core.Badge: hi
```

Library ids resolve through the search set — the doc's `use:` paths and
`catalogs:` first, the project's `forge.catalogs`, then the bundled
catalogs. Anything starting with `.`, containing a path separator, or
ending `.yaml`/`.yml` reads as a catalog file: it loads into the set and
its `library:` supplies the identity. `@` separates the version
requirement (`^0.8`, `~1.2`, `>=1 <2`). The space-separated
`"lib-id version"` spelling parses too. Requirements carry as metadata —
nothing enforces them yet. Aliases start lower-case (`fooWidgets` is
fine) and win the namespace. An alias that also names another library in
the set surfaces an `info` diagnostic. Two imports with the same
effective alias are an error.

[imports](../design/imports.md) covers the search order, alias rules and
conflict notices. The mapping form from earlier drafts still parses:

```yaml
forge: "1.0"
use:
  ely: ely-core ^0.2
root:
  ely.Badge: hi
```

## Fragments, anchors and merge keys

Forge supports standard YAML anchors, aliases and merge keys, so documents can share
repeated structure through top-level fragment slots. Any unknown top-level key with
a mapping or sequence value acts as a fragment slot. Forge neither renders nor
validates it as part of the document. A scalar fragment goes inside a container:

```yaml
forge: "1.0"

appMenu: &appMenu              # fragment slot — only referenced via *appMenu
  icon: hamburger
  children:
    - MenuItem: New
      on click: new_document()

fragments:                     # scalar anchors live inside a container
  label: &label "Save"

root:
  VStack:
  children:
    - DropdownMenu#file-menu:
      <<: *appMenu             # merge key — splices icon + children in
    - Button: *label           # alias — copies the anchored scalar
```

- `&name` anchors attach to scalars, sequences or mappings. `*name` aliases resolve to
  a clone of the anchored value and may appear anywhere — including as a whole node.
- `<<` merges a mapping (or a list of mappings, earlier winning) into the current one.
  Explicit keys always override merged ones.
- Aliases must reference anchors defined earlier in the document — saphyr rejects
  unresolved aliases, so the canonical writer always emits `name: &name` blocks
  before `root:` and dialogs.
- Anchored top-level maps become **named refs** (`Document.refs`): a `name: &name`
  block parses as a head-less node body — an entry-bag of props, `style:`, events
  and `children:`. Every `<<: *name` node records `refname`. Ref names must be
  unique. A second `&name` is a `duplicate ref` diagnostic (YAML permits shadowing,
  but a name addresses each ref).
- **Edits land in the ref, not the site.** When a merge-derived facet changes
  (an Inspector edit on a `<<: *appMenu` node), `Document::sync_refs` pushes the
  new facet into `refs.appMenu` and every other `*appMenu` site. The preserving
  writer then splices the change into the `appMenu:` block and leaves `<<: *appMenu`
  lines alone. Assigning a node's `refname` to a fresh name creates the block
  (`sync_refs` fills it from the node's own facets). Clearing it flattens the
  merged entries back into the node.
- `yaml::to_string_preserving` writes the original source back wherever the model
  did not change — anchors, aliases, merge keys, comments and formatting all
  survive a save. `yaml::to_string` remains the canonical formatter and emits the
  ref blocks followed by `<<` merge keys (never flattened).
- YAML tags (`!tag`) remain unsupported.

## Nodes

A node is a YAML mapping with exactly one **element key** plus optional reserved keys.

### Element key

```text
[alias.]Element[#id]      e.g.  Button   ely.Badge   Input#email
[alias.]Element[ .id]     e.g.  Input .email
```

- `Element` is PascalCase. `alias.` selects an imported library. Base-library elements have no
  prefix (the base's own alias, e.g. `kit.`, may be written explicitly).
- The id may be written `#id` (no space: YAML only treats `#` as a comment after whitespace) or
  ` .id` (space, dot). Both parse to the same document. The formatter writes `#id` unless the
  project sets `id-style = "dot"` in `forge.toml`.
- The element key's **value** is the node's content (mapped by the catalog to the element's
  primary prop), or empty/null when there is none: `Button: Sign in`, `VStack#root:`.

### Reserved keys

| Key | Value |
|---|---|
| `style` | map of style & layout properties |
| `children` | list of nodes (order is significant, duplicates allowed) |
| `on <event>` | handler call: `sign_in`, `sign_in()`, `go_to($wizard.id, 2)` |
| `if`, `for`, `with`, `match` | control-flow heads — see [Control flow](#control-flow) |
| `else`, `is`, `not`, `each`, `index`, `as`, `case <v>` | control-flow sub-keys |
| anything else | a prop of the element (lower-case identifier) |

Forge classifies keys by shape: the element key matches `^([a-z][\w-]*\.)?[A-Z]\w*(#[\w-]+| \.[\w-]+)?$`,
`on <event>` keys start with `on `, and everything else is a prop. Exactly one element key per node.

Canonical key order written by the formatter: element key, props, `style`, events, `children`.

### Universal props

`tooltip` may appear on **any** element — it is not declared per-element and the validator does
not flag it as unknown. The runtime attaches the text as a hover tooltip around the rendered
element.

`token` may appear on any element. The runtime echoes it unchanged as the first argument of every
event the element emits, so hosts correlate replies with the value they handed out. `panel` may
appear on any child of a `Dock` — it names the pane the child fills.

One universal event exists too: `on error:` may appear on any element. A host pushes errors into
the document and the binding fires on the `token:`-matched node, else the root.

Binding paths also accept `-` in each segment, so style props can bind state by their catalog
names — e.g. `document.edits.style.text-align`.

### Keys, menus and windows

A `keymap:` block binds keys per mode. `mode:` names the binding that holds the active mode and
defaults to the `mode` state var. Every other key is a mode group mapping a logical key name to a
`call()`, and `*` binds in every mode. On ratatui the keymap resolves before the focused widget,
so a mode group shadows the widget's own keys. On gpui the keymap catches keys the focused widget
left unconsumed, so modal documents gate by moving focus.

```yaml
forge: "1.0"
keymap:
  mode: $mode
  normal:
    j: down()
  insert:
    Esc: normal()
  "*":
    "Ctrl-s": save()
root:
  Text: "modal editor"
```

A `menus:` block declares the app's native menu bar. Item `key:` values use the same vocabulary
and bind in every keymap mode.

```yaml
forge: "1.0"
menus:
  File:
    - label: Save
      key: Ctrl-s
      call: save('buf')
    - "-"
    - menu: Recent
      items:
        - label: Reopen
          call: reopen()
root:
  Text: "menu-driven app"
```

A `windows:` list declares extra OS windows. Each opens as its own view with its own state root —
the doc's declared defaults plus the decl's `state:` seed. A decl's `root:` replaces the document
root. `open_window(name)` fires as a document hook, and hosts can drive it over the wire.

```yaml
forge: "1.0"
windows:
  - name: inspector
    title: Inspector
    width: 480
    state:
      profile: inspector
root:
  Text: "main window"
```

### Control flow

Four lower-case control keys — `if`, `for`, `with`, `match` — condition, repeat or scope
nodes. Forge reserves them — they are never element names (elements are PascalCase) and never
props. As a node's only key they form a **control block**. Alongside an element key they
become a **modifier** on that element (the element repeats or conditionally renders).

```yaml
forge: "1.0"
root:
  VStack:
  children:
    # if — children render when the condition holds; else when it fails.
    # `is:`/`not:` compare the resolved value for equality; `else → if` chains
    # give the elsif shape.
    - if: $studio.preview
      is: gpui
      children:
        - Text: "GPUI Preview"
      else:
        - if: $user.admin
          children:
            - Text: Admin tools
          else:
            - Text: "No preview"

    # match — switches on one binding with `case <value>:` arms.
    - match: $studio.preview
      case gpui:
        - Text: "GPUI Preview"
      case web:
        - Text: "Web Preview"
      else:
        - Text: "No preview"

    # for — repeats children per item; `each:` names the scoped var ($item),
    # `index:` optionally names the index, `key:` identifies each item by a
    # member path ($item.id → stable render state across reorders), `else:`
    # renders when the list is empty. A single (non-list) value repeats once.
    - for: $studio.renderer_names
      each: item
      key: item.id
      children:
        - Text: "{$item}"
      else:
        - Text: "No renderers"

    # with — scopes one value under `as:` (the single-value template case).
    - with: $studio.selected_tab
      as: tab
      children:
        - Text: "Selected: {$tab.name}"

    # modifiers — the element itself repeats or conditionally renders.
    - Tab: "{$tab.name}"
      for: $studio.tabs
      each: tab
    - Text: "Signed in"
      if: $user.signed_in
```

- The control key carries the operand: `if:` a condition (truthy, or compared by `is:`/`not:`),
  `for:` a list binding (also a plain `[a, b]` list), `with:`/`match:` a binding. Use one-way
  `$path` bindings — `bind` is a write target and has no meaning here.
- `each`/`index`/`as` names create **scope vars**: `$item`, `$tab`, `$i` bind the scoped
  value anywhere inside the block (innermost scope wins. They shadow state paths and stay
  read-only — `bind $item` cannot write back to the list).
- `case` operands are value literals — `case gpui:`, `case 2:`, `case 'a b':` — compared by
  value equality against the resolved `match` source. A binding also works (`case $mode:`).
- `else:` is valid on `if`, `for` (empty list) and `match` (no arm matched).
- Only one control key per node — nest blocks for combined conditions (`for` + `if` inside).
- `match` uses `case`/`else` instead of `children`, and cannot be an element modifier.
- A `List`/`VirtualList` whose *single* child is a `for:` block renders one
  virtualized row per item instead of one row holding the whole expansion.
  `each:`/`index:`/`key:` scope the row template exactly as they do inline.
  `else:` is the row shown for an empty list:

  ```yaml
  forge: "1.0"
  root:
    List:
    selected: bind $picked
    children:
      - for: $items
        each: item
        key: item.id
        children:
          - Text: "{$item.name}"
        else:
          - Text: "Nothing here"
  ```

### File paths in `src`

`Image`'s `src` resolves **relative to the document file**, not the process cwd. A `.forge.yaml`
in `examples/demos/` writes `src: ../../shared/logo.svg` to reach the workspace root. `Image` renders
raster formats (PNG, JPEG, WebP, GIF, BMP, TIFF, ICO) and multicolor SVGs at full color via
gpui's `img()`. URLs and asset keys pass through to the app's `HttpClient`/`AssetSource`. Theme
icons come from `Icon` (Lucide names, tinted by `text_color`), not `Image`.

`DropdownMenu`/`MenuItem` render a button that opens a popover menu — `MenuItem` children fire
`on click:` hooks.

## Values

Forge reads every scalar as **text** and types it with the micro-syntax below. Forge ignores
YAML's own typing, so `1.0`, `on`, `no` or `1e3` never become floats or booleans behind your
back. The scalar's quoting selects the rules:

- **plain** scalars are fully typed (table below).
- **double-quoted** scalars are text with `{$path}` interpolation, or a color.
- **single-quoted** scalars are always literal text (no interpolation, no typing).

| Syntax | Model value |
|---|---|
| `Sign in`, `"Sign in"`, `'true'` | String |
| `Primary`, `center`, `Email` | Enum: a bare word. The catalog decides whether it is an enum value or text, so `placeholder: Email` is fine |
| `"Hi {$user.name}"` | Interpolated string (`{{` for a literal brace) |
| `12`, `1.5`, `-4px`, `1.5rem`, `50%`, `1fr` | Number with optional unit |
| `true`, `false` | Bool |
| `"#3b82f6"`, `"#fff"`, `"#00000080"` | Color, **must be quoted** (an unquoted `#` starts a YAML comment) |
| `$form.email`, `$items[0].name` | One-way binding |
| `$theme.colors.primary` | Theme token (bindings rooted at `theme`) |
| `bind $form.email` | Two-way binding (props only) |
| YAML sequence `[8px, 16px]` or a block list | List |

Event handlers are `name`, `name()` or `name(arg, ...)`, where arguments use the same value syntax
(`go_to($wizard.id, 2, 'next step')`). The formatter writes `name()`.

The formatter writes canonical output: key order element key, props, `style`, events,
`children`. Colors write as `#rrggbb[aa]`. Strings that a generic YAML 1.1 tool could
mis-type (`yes`, `on`, `1.0`, ...) write single-quoted. The formatter does not preserve
comments yet.

YAML gotchas the validator reports with a fix hint:

- `color: #fff` parses as an empty value plus a comment → *"expected a color. Quote it: `\"#fff\"`"*.
- A value starting with `{` is a YAML flow mapping → quote interpolated strings that start with `{`.
- Values cannot start with `@` or `` ` `` in YAML. Forge does not use them.

## Schema and editor support

- `forge schema` emits the JSON Schema for the document model — generated from
  the serde types via schemars, so it cannot drift from `forge-spec`.
- `forge schema --yaml [--base <id>]` emits the JSON Schema for the YAML
  *syntax* — generated from the catalog manifests, so elements, props, events
  and `use:` libraries validate in editors. `cargo xtask schemas` regenerates
  the set published at `site/static/schema/1.0/` (`<base>.json` per base plus
  `generic.json`).
- `forge convert` turns a `.forge.yaml` document into the JSON form (and back),
  and `site/static/schema/forge-doc.schema.json` ships the generated model schema
  alongside generated TypeScript declarations for the playground.
- Editor association: the `$schema` key, the `yaml-language-server` comment, or a
  `*.forge.yaml` file-name mapping — see the [validation guide](../how-to/yaml-validation.md).
- Schema validation is a convenience. `forge-spec` validation is authoritative (unique ids,
  binding rules, base compatibility).

## Errors

The reader keeps source positions and reports `file:line:col` with a hint, e.g.

```text
login.forge.yaml:14:7: node has two element keys (`Text`, `Button`); split them into separate list items
login.forge.yaml:9:9: duplicate id `email` (first defined at 6:9)
```

## Worked examples

### Settings form with a library import

```yaml
forge: "1.0"
use:
  ely: ely-core ^0.2

root:
  VStack .settings:
  style:
    gap: 16px
    padding: 24px
  children:
    - Label: Notifications
      style:
        weight: semibold
    - HStack:
      style:
        justify: between
      children:
        - Text: Email me about updates
        - Switch#email_updates:
          checked: bind $settings.email_updates
          on change: save_settings
    - Select#theme:
      options: [light, dark, system]
      value: bind $settings.theme
    - ely.Stepper#step:
      value: $wizard.step
      on change: go_to_step($wizard.id)
```

### Minimal file

```yaml
forge: "1.0"
root:
  Text: Hello, world
```

### The same node in JSON

```json
{ "Button": "Sign in", "variant": "Primary", "disabled": "$form.invalid", "on click": "sign_in()" }
```
