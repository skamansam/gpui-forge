# Tie up the loose ends — keybindings and menus

The app now owns a title bar, a sidebar, panes, dialogs and custom
chrome. A few pieces are still rough, though. The File dropdown in the
title bar appeared without ceremony, there are no keyboard shortcuts,
and the app declares no native menu bar. This page ties up those ends:
widget menus, the `menus:` block and the `keymap:` block.

## What you'll need

- The Inkpad project from [custom elements](custom-elements.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: Meet the dropdown menu

The title bar's File menu is a `DropdownMenu` — a widget, not a platform
menu. Its children are `MenuItem` elements whose `on click:` handlers
fire calls, and `MenuSeparator` elements for the gaps:

```yaml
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
```

Each `MenuItem` content maps to its label. `icon:` picks an icon from
the same set `Icon` uses. `on click:` is the event that fires the call.
No state, no template — the menu renders where the children sit.

## Step 2: Declare the native menu bar

A widget menu lives inside the window. The OS menu bar lives outside it,
and the `menus:` top-level block declares it. Add this next to `state:`:

```yaml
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
```

Each top key is a menu on the bar. Its items are `-` separators,
`{label, key?, call}` commands or `{menu, items}` submenus. On gpui-kit
this becomes the platform menu bar, and every `key:` binds as a native
accelerator. The `call:` entries name hooks — `new_doc` and `save_doc`
already exist, and `set_view` arrives in step 4.

## Step 3: Bind keys with `keymap:`

Menus cover the chrome, but the app's own shortcuts belong in `keymap:`.
Add it beside `menus:`:

```yaml
keymap:
  "*":
    "Ctrl-n": new_doc()
    "Ctrl-s": save_doc()
    "Ctrl-1": set_view('0')
    "Ctrl-2": set_view('1')
    "Ctrl-3": set_view('2')
```

The `*` group binds in every mode — the right shape for an app with one
mode. A modal document would set `mode: $mode` and group keys per mode,
so `j` moves down in `normal` but types a letter in `insert`. This app
has no modes, so `*` is all it needs.

Key names are `Esc`, `Enter`, `Tab`, `Backspace`, `Space`, arrows,
`PageUp`, `PageDown`, `Home`, `End`, `F1`–`F12` and single characters,
with `Ctrl-`, `Alt-`, `Shift-`, `Super-` prefixes.

## Step 4: Add the `set_view` hook

`save_doc`, `new_doc` and `open_dialog` already exist. `set_view` writes
the `$view` number the `Tabs` binds — add it to `main.rs` beside the
other hooks:

```rust
// set_view(n) — switch the view-mode number the Tabs binds.
view.set_hook("set_view", Rc::new(|args, view, cx| {
    let Some(n) = args.first().cloned() else { return };
    let Ok(n) = n.parse::<f64>() else { return };
    view.update_state(
        &parse_path("view").unwrap(),
        Json::Number(n.into()),
        cx,
    );
}));
```

Menu accelerators and keymap bindings both reach this hook — one handler
serves the whole keyboard layer.

## Step 5: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

Press `Ctrl-1`, `Ctrl-2`, `Ctrl-3` — the segmented tabs move with the
view. Open the app on gpui-kit and the File menu sits on the OS menu bar.
The title-bar dropdown still works too — the two menus share the calls.

## What you built

- A **`DropdownMenu`** — a widget menu inside the window, built from
  `MenuItem`/`MenuSeparator` children with `on click:` calls.
- A **`menus:` block** — the platform menu bar, with `key:` accelerators
  that bind in every keymap mode.
- A **`keymap:` block** — app shortcuts in the `*` group, ready for mode
  groups if the app grows modes later.
- A **`set_view` hook** — one handler behind the menu and the keymap.

## Where next

The [programming page](programming.md) adds the Rust layer, then the
[capstone](capstone.md) pulls every feature into the finished document.
For modal keymaps, submenu details and per-window declarations, see
[keys, menus and windows](../how-to/keys-menus-windows.md).
