# Themes and preferences

Studio ships 21 vendored theme JSONs (`themes/`) plus the built-in
light/dark pair. Its own UI is a Forge document — so pick a theme once
and it applies to the workbench *and* the document you're previewing.

## Picking a theme

The title-bar **Select** lists every registered theme, grouped under
`--- Light Themes ---` / `--- Dark Themes ---` separators. Choosing one calls
`apply_theme_name` and repaints everything live — no restart.

The Preferences dialog (**Edit → Preferences…**) has a Theme page with the
same picker, which is also where theme choice gets persisted.

## The Oxide tab

A live theme workbench:

- **Select** — pick a theme to edit.
- **JSON editor** — the theme's color/token config, editable. **Apply**
  pushes it through `Theme.apply_config` and the whole app repaints.
- **Reset** (the `rotate-ccw` button) — back to the default theme.
- **Showcase** — a preview of the theme across bases, split off the editor by
  a draggable `Resizable` divider. The base `Select` picks which widget set
  renders. The arrow button beside it cycles every base for a fast sanity
  pass.

## Theme fidelity per base

Not every base can honor a full theme. Rather than silently degrade, the
showcase says so under each foreign card:

- **native** — gpui-kit and the same-process libraries paint the theme
  directly.
- **approximate** — guise and iced map the resolved palette onto their own
  semantic slots (guise `with_*` overrides, iced `Theme::custom`).
- **dark/light only** — bezel and adabraka accept no custom colors. Their
  cards carry a small `follow studio / dark / light` selector — a per-pane
  pin, sent as `{"cmd":"theme","dark":…}` to that pane only.
- **unmapped** — ratatui's card shows the raw terminal stream. ANSI colors
  come from the app, not the theme.

## The Files page

**Preferences → Files** holds the tree's icon and hidden-file switches
plus the **File associations** list. Each row is a glob, a color, a bold
checkbox, an action dropdown and a remove button:

- **Glob** — the file pattern the row matches (`*.rs`, `docs/*.md`).
- **Color / bold** — how matching rows paint in the file trees.
- **Action** — what a double-click does: *Open in Source View*,
  *Open in Doc Editor*, *Open in Image Viewer* or *Open With…*. The last
  opens the app chooser, and the picked app's name sticks in the
  dropdown. An empty action means highlight only.
- **×** removes the row. **+ add association** appends one. **reset to
  defaults** restores the shipped set.

Rows persist in `~/.gpui-forge/settings.toml` under `files_highlights` —
the shorthand `"*.rs = #f76707 bold source"` carries the action as a
trailing token. Older `open_with.<ext>` keys fold into `*.ext` rows and
migrate on the next save. Open routing checks associations first, then
`open_with.<ext>`, then the built-in per-type routes.

## Persisted preferences

`~/.gpui-forge/settings.toml` holds per-user settings — the theme `name`, the
`dark` flag, `theme_preview` (the last previewed base), the Files page
options, and `native_decorations`. Studio loads them at startup and applies
the saved theme over the OS light/dark default.

### Window decorations

**Preferences → Window → Decorations** switches between the OS window frame
and Forge's own titlebar. On, the window manager draws the frame
(`WindowDecorations::Server` and an opaque titlebar). Off, Forge draws the
transparent titlebar its menu row drags. The default matches each
platform's existing look — native frames on Linux and Windows, the custom
titlebar on macOS. The switch applies at once on Linux. macOS applies it on
restart.

The preference lands in document state as `studio.native_decorations`
(bool). A document can hide an in-app title row or move its menus with an
`if:` on that path when the OS draws the frame itself.

### Window title

A document's `meta.title` names its window. The skeleton app bakes it into
the titlebar, and a remote preview host applies it with
`set_window_title` when the document loads.

## Where themes come from

1. `default-theme.json` — baked in, light + dark.
2. `themes/*.json` — the vendored catalog, loaded at startup and watched.
3. The OS appearance — the fallback before a preference exists.

Theme *documents* use `$theme.<token>` in `style:` values — see the
[style & layout model](../reference/style-layout.md).
