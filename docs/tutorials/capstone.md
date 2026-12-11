# Capstone: the complete Inkpad app

Here's the payoff. This final tutorial pulls every feature from the
series into one app. `state:` variables, two imported libraries, all
four control-flow heads, a native menu bar and app keybindings are in.
`&name` ref areas, a `Dialog#` and a `forge.*` custom element round out
the document. Then you'll scaffold a
real Rust app around it and wire the hooks, so file open and save
actually work.

![The finished Inkpad — every feature from the series in one document](../assets/tutorials/capstone.png)

## What you'll need

- The Inkpad project from [loose ends](loose-ends.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.
- Rust, for the generated app crate.

## Step 1: The full document

Replace `app.forge.yaml` with the complete document. Every piece comes
from an earlier tutorial — the structure is what's new.

```yaml
$schema: https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
forge: "1.0"
base: gpui-kit
use:
  forge: forge
  ely: ely-core ^0.2
  math: ratex-gpui

meta:
  title: Inkpad

state:
  file: string          # path of the selected note
  doc: multiline        # markdown source of the note
  draft: string         # file name for a new note
  view: number          # 0 write, 1 preview, 2 split
  prefs.font_size: enum(sm | base | lg)
  prefs.autosave: bool
  formula: string       # LaTeX source for the scratchpad
  app.recent: list      # paths of recently opened notes
  icon: string          # picked icon name
  icon_q: string        # icon search text
  icon_meta: object     # published icon-set info

menus:
  File:
    - label: New Note
      key: Ctrl-n
      call: new_doc()
    - label: Save
      key: Ctrl-s
      call: save_doc()
    - "-"
    - label: About
      call: open_dialog('about')
  View:
    - label: Write
      key: Ctrl-1
      call: set_view('0')
    - label: Preview
      key: Ctrl-2
      call: set_view('1')
    - label: Split
      key: Ctrl-3
      call: set_view('2')

keymap:
  "*":
    "Ctrl-n": new_doc()
    "Ctrl-s": save_doc()
    "Ctrl-1": set_view('0')
    "Ctrl-2": set_view('1')
    "Ctrl-3": set_view('2')

# ---- named areas -------------------------------------------------------

titlebar: &titlebar
  children:
    - HStack:
      style: {gap: 8px, align: center, padding: 6px}
      children:
        - Icon: notebook-pen
        - Label: Inkpad
          style: {weight: semibold}
        - ely.Badge: notes
        - DropdownMenu:
          label: File
          icon: file
          size: Small
          variant: Ghost
          children:
            - MenuItem: New Note
              icon: file-plus
              on click: new_doc()
            - MenuItem: Save
              icon: save
              on click: save_doc()
            - MenuSeparator:
            - MenuItem: About
              icon: info
              on click: open_dialog("about")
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

sidebar: &sidebar
  size: 240
  min-size: 160
  children:
    - VStack:
      style: {grow: true, min-height: 0, padding: 8px, gap: 8px}
      children:
        - forge.Files#notes:
          root: .
          filter: ["*.md"]
          search: true
          selected: bind $file
          on select: open_doc($file)
          style: {grow: true, min-height: 0}
        - Separator:
        - Label: Recent
          style: {size: sm, color: $theme.muted_foreground}
        - List#recent-list:
          selected: bind $app.recent_sel
          style: {grow: true, min-height: 0}
          children:
            - for: $app.recent
              each: f
              key: f
              children:
                - Text: "{$f}"
              else:
                - Text: "No recent files yet"
        - Separator:
        - Label: Note icon
          style: {size: sm, color: $theme.muted_foreground}
        - Input#icon-search:
          value: bind $icon_q
          placeholder: "search icons…"
        - forge.Icons#icon-picker:
          bare: true
          query: bind $icon_q
          selected: bind $icon
          meta: bind $icon_meta
          on select: pick_icon($item.name)
          style: {height: 220px}
          children:
            - Icon: $item.name
              set: $item.set
            - Text: "{$item.name}"
              style: {size: xs}
        - Text: "{$icon_meta.line1}"
          if: $icon_meta.line1
          style: {size: xs, color: $theme.muted_foreground}

editor_pane: &editor_pane
  children:
    - VStack:
      style: {grow: true, min-height: 0}
      children:
        - if: $file
          not: ''
          children:
            - Editor#editor:
              language: markdown
              value: bind $doc
              placeholder: "# title\n\nwrite markdown…"
              style:
                grow: true
                min-height: 0
                size: $prefs.font_size
          else:
            - Empty: "No note open"
              description: "Pick a markdown file in the browser."
              icon: file-text

preview_pane: &preview_pane
  children:
    - VStack:
      style: {grow: true, min-height: 0, padding: 16px, gap: 12px}
      children:
        - Scrollable:
          style: {grow: true, min-height: 0}
          children:
            - TextView#preview:
              text: "{$doc}"
              format: markdown
        - Separator:
        - Label: Formula scratchpad
          style: {size: sm, color: $theme.muted_foreground}
        - Input#formula:
          value: bind $formula
          placeholder: "x^2 + y^2 = z^2"
        - math.Tex:
          src: $formula
          size: 20

statusbar: &statusbar
  children:
    - with: $app.recent[0]
      as: last
      children:
        - Text: "{$draft} — {$file} — last: {$last}"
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

# ---- windows -----------------------------------------------------------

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

root:
  VStack#app:
  style:
    width: full
    height: full
  children:
    - TitleBar:
      <<: *titlebar
    - Resizable:
      layout: Horizontal
      style: {grow: true, min-height: 0}
      children:
        - ResizablePanel:
          <<: *sidebar
        - ResizablePanel:
          min-size: 280
          if: $view
          not: 1
          <<: *editor_pane
        - ResizablePanel:
          min-size: 280
          if: $view
          not: 0
          <<: *preview_pane
    - StatusBar:
      <<: *statusbar
```

Two details to note. `<<:` merges cleanly with `if:`/`not:` — modifiers
stay on the node, the ref carries the body. And `forge.Files` now calls
`open_doc($file)` on select — one of the hooks you'll wire next.

```sh
forge check app.forge.yaml
```

## Step 2: Scaffold the app crate

```sh
forge skeleton --dir app
```

`forge skeleton` writes a kept Cargo crate: `app/src/main.rs` plus
`docs.rs` (every `*.forge.yaml` embedded) and `store.rs` (every `state:`
declaration merged and seeded). Open `main.rs`. It registers a fallback
sink that prints unhandled calls:

```rust
view.set_sinks(
    Rc::new(|call, _view, _cx| {
        eprintln!("unhandled doc call: {call}");
    }),
    Rc::new(|_state, _view, _cx| {}),
);
```

Replace the sink with real hooks registered through `view.set_hook`.

## Step 3: Wire the file hooks

Add the imports and the handlers in `app/src/main.rs`, before
`view.set_document(...)`:

```rust
use gpui_forge_runtime::forge_spec::value::parse_path;
use serde_json::{json, Value as Json};

// open_doc(path) — read the file into $doc, select it, record it recent.
let open_doc: gpui_forge_runtime::render::HookHandler =
    Rc::new(|args, view, cx| {
    let Some(path) = args.first().cloned() else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    view.update_state(&parse_path("doc").unwrap(), Json::String(text), cx);
    view.update_state(
        &parse_path("file").unwrap(),
        Json::String(path.clone()),
        cx,
    );
    let mut recent = view.state()["app"]["recent"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    recent.retain(|p| p.as_str() != Some(path.as_str()));
    recent.insert(0, Json::String(path));
    recent.truncate(8);
    view.update_state(
        &parse_path("app.recent").unwrap(),
        Json::Array(recent),
        cx,
    );
});
view.set_hook("open_doc", open_doc.clone());
view.set_hook("open_recent", open_doc);

// save_doc() — write $doc to $file, or to $draft for a new note.
view.set_hook("save_doc", Rc::new(|_args, view, cx| {
    let file = view.state()["file"].as_str().unwrap_or("").to_owned();
    let draft = view.state()["draft"].as_str().unwrap_or("").to_owned();
    let path = if file.is_empty() { draft } else { file };
    if path.is_empty() {
        return;
    }
    let text = view.state()["doc"].as_str().unwrap_or("").to_owned();
    if std::fs::write(&path, &text).is_ok() {
        view.update_state(
            &parse_path("file").unwrap(),
            Json::String(path),
            cx,
        );
    }
}));

// new_doc() — clear the buffers for a fresh note.
view.set_hook("new_doc", Rc::new(|_args, view, cx| {
    view.update_state(
        &parse_path("doc").unwrap(),
        Json::String(String::new()),
        cx,
    );
    view.update_state(
        &parse_path("file").unwrap(),
        Json::String(String::new()),
        cx,
    );
}));

// set_view(n) — the menu accelerators and keymap write the $view number
// the Tabs binds.
view.set_hook("set_view", Rc::new(|args, view, cx| {
    let Some(n) = args.first().cloned() else { return };
    let Ok(n) = n.parse::<f64>() else { return };
    view.update_state(
        &parse_path("view").unwrap(),
        Json::Number(n.into()),
        cx,
    );
}));

// pick_icon(name) — the bound `selected` already wrote $icon; this also
// shows it in the status bar's icon slot.
view.set_hook("pick_icon", Rc::new(|args, view, cx| {
    let Some(name) = args.first().cloned() else { return };
    view.update_state(
        &parse_path("icon").unwrap(),
        Json::String(name),
        cx,
    );
}));
```

`set_hook` installs a `Rc<dyn Fn(&[String], &mut ForgeView, &mut
Context<ForgeView>)>`. `args` are the call's arguments as strings.
`view.state()` reads the store. `view.update_state(path, json, cx)`
writes it — the same path `bind $` and `{$path}` resolve.

`open_dialog`/`close_dialog` stay on the host's window API — Forge Studio
registers them itself. Keep the fallback sink too, so unhandled calls
still log.

## Step 4: Build and run

```sh
cd app
cargo run
```

Or build straight from the document:

```sh
forge build --release
./inkpad
```

Open a note — its text lands in the editor and its path lands in Recent.
Edit, save, switch view modes, pick an icon. The document drives the UI.
Rust owns the filesystem.

## What you built

The finished Inkpad uses every feature in the series:

- **Multiple variables** — twelve `state:` declarations across `string`,
  `multiline`, `number`, `bool`, `enum`, `list` and `object` types.
- **Multiple libraries** — `forge.*`, `ely.*` and `math.*` beside the
  `gpui-kit` base.
- **Loops** — `for:` over `$app.recent` inside a virtualized `List`, and
  a literal-list `for:` for the tag strip.
- **Conditionals** — `if:`/`not:`/`else:` on panels and blocks, `match:`
  for the mode tag, `with:` for the last-opened path.
- **Named areas** — five `&name` ref blocks merged with `<<:`, plus a
  `Dialog#about` window.
- **Custom elements** — `forge.Files` and `forge.Icons` with bound
  outputs and a scoped cell template.
- **Hooks** — Rust closures registered with `view.set_hook` that read
  files, write files and push state.
- **Menus and keybindings** — a `menus:` block for the platform menu bar
  and a `keymap:` `*` group for the app shortcuts.

Where next: [the Forge YAML reference](../reference/forge-yaml.md) for
the full syntax, [the CLI](../reference/forge-cli.md) for `build`,
`package` and `schema`, and [writing an adapter](../how-to/adapters.md)
for your own `forge-lib-*` element libraries.
