# Build a markdown app with a file browser

Time to build something real. You'll write **Inkpad**, a markdown notes
app. A file browser lists the notes, an editor edits the current note,
and a preview pane renders the markdown — all in one `.forge.yaml`
document. No Rust in sight.

By the end you'll know the document's structure and how bindings connect
elements to state.

![Inkpad — a file browser, a markdown editor and a live preview](../assets/tutorials/markdown-app.png)

## What you'll need

- The `forge` CLI. Run it from a checkout with
  `cargo run -p forge-cli -- <cmd>`, or install it with
  `cargo install --path crates/forge-cli`.
- A folder that holds a few `.md` files. Your home directory works.
- A way to render the document: `forge preview` for a native window, or the
  [web editor](https://gpui-forge.rudeboy.dev/editor).

## Step 1: Scaffold the project

```sh
forge new inkpad
cd inkpad
forge check app.forge.yaml
```

`forge new` writes two files. `forge.toml` names the app and points at the
entry document. `app.forge.yaml` is the document itself. `forge check`
parses the document and checks it against the base catalog — it prints
nothing when the document is clean. Silence is success.

## Step 2: Preview the scaffold

```sh
forge preview app.forge.yaml
```

A window opens and renders the scaffold document. That loop is the whole
series: edit the YAML, run `forge check`, run `forge preview`. Get used
to it — you'll be doing it a lot.

## Step 3: Declare the state

Open `app.forge.yaml`. Replace its contents with:

```yaml
$schema: https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
forge: "1.0"
base: gpui-kit
use:
  forge: forge

meta:
  title: Inkpad

state:
  file: string     # path of the selected note
  doc: multiline   # markdown source of the note

root:
  Text: "hello"
```

Three declarations matter here. `base: gpui-kit` picks the widget set.
`use: forge: forge` makes the `forge.*` built-in elements explicit.
`state:` declares the two variables the app needs. Each declaration seeds
its zero value when the document loads. `$file` starts as `""`, `$doc` too.

## Step 4: Lay out the window

Replace the `root:` block with a title bar, a split pane, and a status bar:

```yaml
root:
  VStack#app:
  style:
    width: full
    height: full
  children:
    - TitleBar:
      children:
        - HStack:
          style: {gap: 8px, align: center, padding: 6px}
          children:
            - Icon: notebook-pen
            - Label: Inkpad
              style: {weight: semibold}
    - Resizable:
      layout: Horizontal
      style: {grow: true, min-height: 0}
      children:
        - ResizablePanel:
          size: 240
          min-size: 160
          children:
            - Text: "files go here"
        - ResizablePanel:
          min-size: 280
          children:
            - Text: "editor goes here"
        - ResizablePanel:
          min-size: 280
          children:
            - Text: "preview goes here"
    - StatusBar:
      children:
        - Text: "{$file}"
```

`VStack` stacks children vertically. `Resizable` splits a row into
`ResizablePanel`s with drag handles. `{$file}` interpolates the state
variable into the status bar text. Run `forge preview` again to see the
skeleton.

## Step 5: Add the file browser

Replace the first panel's `Text` placeholder:

```yaml
        - ResizablePanel:
          size: 240
          min-size: 160
          children:
            - forge.Files#notes:
              root: .
              filter: ["*.md"]
              search: true
              selected: bind $file
              style: {grow: true, min-height: 0}
```

`forge.Files` scans `root:` itself. `filter:` keeps only markdown files.
`search: true` adds a filter box. `selected: bind $file` is a two-way
binding. A click on a file row writes its path into `$file`, and the
status bar shows it through `{$file}`.

That `grow` + `min-height: 0` style pair matters — the tree virtualizes,
so it needs a bounded slot. Give every scrollable element the same pair
and save yourself a debugging session later.

## Step 6: Add the editor and the preview

Replace the second and third panels:

```yaml
        - ResizablePanel:
          min-size: 280
          children:
            - Editor#editor:
              language: markdown
              value: bind $doc
              placeholder: "# title\n\nwrite markdown…"
              style: {grow: true, min-height: 0}
        - ResizablePanel:
          min-size: 280
          children:
            - Scrollable:
              style: {grow: true, min-height: 0, padding: 16px}
              children:
                - TextView#preview:
                  text: "{$doc}"
                  format: markdown
```

`Editor` is a code editor, and `value: bind $doc` two-way binds the
buffer. `TextView` renders `{$doc}` as markdown. Type in the editor and
the preview follows on every keystroke — `bind` on the editor writes to
the same `$doc` the preview reads.

## Step 7: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

The window now shows the note tree on the left, the editor in the middle
and the rendered markdown on the right. Click a file and the status bar
names it.

## What you built

A working markdown app in one document:

- `state:` declares the variables. `bind $path` writes them from widgets.
  `"{$path}"` reads them into text.
- `forge.Files` browses real files without any Rust code.
- `Resizable`, `Editor`, `TextView`, `StatusBar` come from the `gpui-kit`
  base catalog.

Two limits remain. Clicking a file only selects it — reading its contents
into `$doc` needs a Rust hook, which the [capstone](capstone.md) wires.
And the middle pane always shows the editor. The
[conditionals tutorial](conditionals.md) adds view modes.

Next: [state and bindings](state-and-bindings.md) — give the app more
variables and let widgets drive them.

Reference: [Forge YAML](../reference/forge-yaml.md),
[forge.* elements](../reference/forge-elements.md),
[style and layout](../reference/style-layout.md).
