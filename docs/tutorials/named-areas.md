# Split the document into named areas

Inkpad's `root:` tree is getting long — time to tidy up. You'll split it
into named areas: a `titlebar` block, a `sidebar` block, an `editor` block
and a `statusbar` block. Each block lives once at the top level, and
`root:` composes them by name. You'll also add a `Dialog#` block, the
other kind of named area.

By the end you'll know YAML anchors and merge keys in Forge. You'll also
know how `Document.refs` keeps shared blocks in sync, and when to reach
for a `Dialog#` instead.

![The About dialog — declared as a `Dialog#about` named area](../assets/tutorials/named-areas.png)

## What you'll need

- The Inkpad project from [conditionals](conditionals.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: Understand the two mechanisms

Forge uses plain YAML anchors. Two top-level shapes exist:

- A **fragment slot** — any unknown top-level key holding a mapping or
  sequence. `titlebar: &titlebar {…}` stores a reusable body. Forge
  ignores it as UI.
- A **named ref** — the same block, referenced by `<<: *titlebar` inside
  a node. Forge records the name as the node's `refname` and keeps the
  block and its sites in sync.

`Dialog#name:` is a third named area. It declares a window the app opens
on demand, like `root:` declares the main window.

## Step 2: Extract the title bar

Move the `TitleBar` node's body into a fragment above `root:`:

```yaml
titlebar: &titlebar
  children:
    - HStack:
      style: {gap: 8px, align: center, padding: 6px}
      children:
        - Icon: notebook-pen
        - Label: Inkpad
          style: {weight: semibold}
        - ely.Badge: notes
        - Input#draft-name:
          value: bind $draft
          placeholder: untitled.md
          style: {width: 180px}
        - Select#font-size:
          options: [sm, base, lg]
          value: bind $prefs.font_size
        - Switch#autosave:
          checked: bind $prefs.autosave
          tooltip: autosave
        - Tabs#view-mode:
          variant: Segmented
          selected: bind $view
          children:
            - Tab: Write
            - Tab: Preview
            - Tab: Split
        - Tag: "{$t}"
          for: [draft, review, done]
          each: t
          outline: true
```

An `&name` anchor holds a node body — the entries after the element key:
props, `style:`, events and `children:`. The `TitleBar:` element key
itself stays at the site.

## Step 3: Merge the ref into the node

Point the node at the block:

```yaml
root:
  VStack#app:
  style:
    width: full
    height: full
  children:
    - TitleBar:
      <<: *titlebar
    - Resizable:
      # …panels…
    - StatusBar:
      <<: *statusbar
```

`<<` splices the anchored mapping into the node. Explicit keys win over
merged keys, so a site can still override an entry.

## Step 4: Extract the other areas

Do the same for the sidebar, the pane stack, and the status bar:

```yaml
sidebar: &sidebar
  size: 240
  min-size: 160
  children:
    - VStack:
      style: {grow: true, min-height: 0, padding: 8px, gap: 8px}
      children:
        - forge.Files#notes:
          # …as before…
        - Separator:
        - Label: Recent
          style: {size: sm, color: $theme.muted_foreground}
        - for: $app.recent
          # …as before…
        - with: $app.recent[0]
          # …as before…

statusbar: &statusbar
  children:
    - Text: "{$draft} — {$file}"
    - match: $view
      case 0:
        - Tag: write
          outline: true
      case 1:
        - Tag: preview
          outline: true
      else:
        - Tag: split
          outline: true
```

The `Resizable` children then read:

```yaml
    - Resizable:
      layout: Horizontal
      style: {grow: true, min-height: 0}
      children:
        - ResizablePanel:
          <<: *sidebar
        - ResizablePanel:
          # …editor panel (if: $view not: 1)…
        - ResizablePanel:
          # …preview panel (if: $view not: 0)…
```

Each panel's `if:`/`not:` stays on the node — the ref only carries the
shared body. A team can now own `sidebar`, `titlebar` and `statusbar` as
separate, named units inside one document.

## Step 5: What sync means

An anchored top-level map parses into `Document.refs`. When a tool edits
a merged facet — say the Inspector changes a prop on the `<<: *titlebar`
node — `Document::sync_refs` writes the change into `refs.titlebar`.
Every `*titlebar` site picks it up. The preserving writer splices the
edit into the `titlebar:` block and leaves the `<<:` line alone.

Ref names must be unique. Aliases must point at anchors defined earlier
in the document, so declare blocks before `root:`.

## Step 6: Declare a dialog

A `Dialog#name:` block is a named area the app opens on demand:

```yaml
Dialog#about:
  title: About Inkpad
  style:
    width: 360px
    padding: 16px
    gap: 12px
  children:
    - Label: Inkpad
      style: {weight: semibold}
    - Text: "A markdown notes app written in Forge YAML."
    - Button: Close
      on click: close_dialog()
```

Add a menu item in the title bar to open it:

```yaml
        - Button: About
          variant: Ghost
          size: Small
          on click: open_dialog("about")
```

`open_dialog`/`close_dialog` are hooks the host implements. Forge Studio
already registers both — the dialog opens when you preview there. The
[capstone](capstone.md) wires them into the generated app.

## Step 7: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

The app renders exactly as before — same window, better organized
document: four named areas, one dialog, and a `root:` that composes them.

## What you built

- `name: &name` declares a named ref — a node body any site can merge.
- `<<: *name` splices it in. `Document::sync_refs` pushes edits back into
  the block so every site stays consistent.
- `Dialog#name:` declares a window opened by `open_dialog("name")`.
- Sibling documents are the other axis: `meta.include:` pulls more files
  into an application — see
  [`forge.toml`](../reference/forge-toml.md#apps-multiple-applications).

Next: [custom elements](custom-elements.md) — build your own chrome
around `forge.*` widgets with bound outputs and scoped templates.

Reference: [fragments, anchors and merge
keys](../reference/forge-yaml.md#fragments-anchors-and-merge-keys),
[`Node.refname` and
`Document.refs`](../reference/document-model.md#ordering-and-identity).
