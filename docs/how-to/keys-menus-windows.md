# Keys, menus and windows

A document declares its keyboard layer with `keymap:`, its native menu bar
with `menus:` and its extra OS windows with `windows:`. All three are
top-level keys next to `root:`. Every base parses them, and the bases that
take keyboard input today — ratatui and gpui-kit — dispatch them.

## Bind keys with `keymap:`

A `keymap:` block binds logical key names to `call()`s, grouped by mode:

```yaml
keymap:
  mode: $mode          # state path holding the active mode — default: `mode`
  normal:              # a mode group: applies when $mode == "normal"
    j: move_down()
    "Ctrl-d": page_down()
  insert:
    Esc: normal()
  "*":                 # the wildcard group: applies in every mode
    "Ctrl-s": save()
```

- `mode:` names the binding that selects the group and defaults to the
  `mode` state var. A document changes modes by writing to it.
- Key names are `Esc`, `Enter`, `Tab`, `Backspace`, `Space`, `Left`,
  `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `F1`–`F12`
  and single characters, with `Ctrl-`, `Alt-`, `Shift-`, `Super-`
  prefixes. `Shift-x` needs the letter.
- Resolution order is mode group → `*` → the focused widget. On ratatui a
  bound key shadows the widget's own handling — that is what makes
  vim-style modes work. On gpui-kit the keymap catches keys the focused
  widget left unconsumed.

Calls take single-quoted args (`save('buf')`) and run against the document
state like any event handler.

## Declare the menu bar with `menus:`

A `menus:` block maps a menu name to an item list. An item is `-` for a
separator, `{label, key?, call}` for a command or `{menu, items}` for a
submenu:

```yaml
menus:
  File:
    - label: New Tab
      key: Ctrl-t
      call: new_tab()
    - "-"
    - menu: Recent
      items:
        - label: Reopen
          call: reopen()
    - label: Quit
      key: Ctrl-q
      call: quit()
```

On gpui-kit the block becomes the platform menu bar. Each `key:` is a
native accelerator that also fires through the keyboard path in every
keymap mode. On ratatui the `key:` items bind as shortcuts — no menu bar
renders.

## Open extra windows with `windows:`

A `windows:` list declares one OS window per entry:

```yaml
windows:
  - name: inspector        # profile id — open_window('inspector') and the
                           # wire command address it
    title: Inspector
    width: 480
    height: 640
    state:                 # seed values on top of the doc's defaults
      profile: inspector
    root:                  # optional — its own subtree; default = document root
      VStack:
      children:
        - Text: $profile
```

Each window opens as its own view with its own state root, on gpui-kit
only. `open_window(name)` fires as a document hook — a `call` or
`open_window('inspector')` handler that shares the name wins over the
built-in. A remote preview host drives the same decl through the
`open-window` wire command.
