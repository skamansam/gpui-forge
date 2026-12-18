# Previewing in Studio

The Canvas tab hosts `forge.Preview#canvas` — it can paint the document
itself or act as a window into a separate preview process.

## Embedded canvas

By default the canvas is the in-process render twin — the same `ForgeView`
that powers the [web canvas](preview.md). Every edit repaints instantly.
`bind` props write through to the document's `view.state`, and `on <event>`
hooks log to the hook sink rather than running Rust.

### Compat canvas — one editor for every base

The canvas pane carries `compat: true`, so it keeps rendering the document
through gpui-kit even after you attach a remote host (#145). Elements from
a foreign base map to the gpui-kit analogue their catalog declares with
`canvas:` — `iced.Button` renders as `Button`, `ratatui.Block` as
`GroupBox`. Mapped nodes keep their document paths, so selection, the
outline, and drag-and-drop edits work on every base. Elements with no
analogue render as a dashed box that shows the element name.

The remote host still runs — it owns pixel fidelity. Its window floats
separately (`remote` mode) or embeds over the canvas slot (`embedded`).
The mapping lives in the catalogs, not in render code: a new base declares
`canvas:` on its elements and joins the canvas for free.

`canvas:` also takes a map form for analogues whose prop names differ —
`{element, props}` renames this element's props to the kit analogue's own
names before the node renders:

```yaml
canvas:
  element: Alert
  props: {text: message}
```

The base's map applies even when the foreign element shares a gpui-kit
name — `guise.Badge` still renders as `Tag`, not the kit `Badge` (a
numeric count badge).

The **State** tab (`forge.Vars`) lists every `{$path}` variable bound in the
document. Edit a scalar and watch the app react — it's the same state the
`state:` declaration seeds and `bind $path` writes. The **View state** group
in the inspector shows the raw JSON.

## Preview in Host — `forge-preview-<base>`

**File → Preview in Host…** spawns the out-of-process preview binary for the
document's base. Studio talks to it over a JSON channel on stdin/stdout:

- Studio sends `source` (the buffer — so *unsaved* documents preview too) or
  `load` (a path, for saved docs), plus commands like `raise` and the
  pick/place toggles.
- The host runs the document through its *native* event loop and reports
  `ready`, diagnostics, fired hooks, and view-state writes back to Studio.

This is how bases without an in-process twin preview from Studio.
`iced`/`guise`/`adabraka`/`bezel` open real native windows. Even
`gpui-kit` can run in-host when you want the genuine platform event loop.

`ratatui` no longer needs the host for Studio's canvas. The
`ratatui-embed` feature compiles `render::ratatui` into Studio. A
ratatui-base document renders in-process into a `TestBackend` buffer.
The buffer converts to `forge-term` `CellSnapshot` rows, and `GridView`
paints the styled cells in the card. Hit-testing, drops, and selection
frames resolve against the in-process view, so no host spawns. The
remote `forge-preview-ratatui` host still works. It draws through a real
`CrosstermBackend` into a byte sink and streams the ANSI output — the
same bytes a terminal would get — back as `preview.frame` chunks. A
`mode: stream` pane folds them through `forge-term`'s
`alacritty_terminal` emulator.

The status bar's `host` label shows host attachment state. Clicking the
preview raises the host window.

## Declared preview panes — `remote:` + `id:`

The canvas above is the *implicit* preview — one host, one document. A
document can also declare its own preview panes: any `forge.Preview` with a
non-empty `remote:` prop and an `id:` gets its own `forge-preview-{base}`
host, spawned automatically:

```yaml
- forge.Preview:
  id: pane-iced            # required — addresses the pane's host + slot
  remote: iced             # non-empty → out-of-process host
  base: iced               # which forge-preview-{base} binary
  doc: ./login.forge.yaml  # doc-relative path, named ref, or parent doc
  mode: embedded           # host window floats over this pane's slot
```

- `base:` empty → the document's own `base:`. Each unique `(doc, base)`
  pane spawns one host. Change either prop and the pane respawns.
- `doc:` one of three things — a doc-relative `.forge.yaml` path (sent
  as `load`, re-loaded on change), a named ref's head-less body
  (`name: &name`, streamed as `source`), or nothing. With nothing, the
  pane previews the edited document itself.
- `mode: embedded` floats the host window over the pane's tracked slot.
  Without it the pane renders the framed "click to focus" card.

Show, hide, and selection are ordinary control flow — gate the pane with
`if:` or pick it from a `Select` + `match:`/`case:`. The host spawns when
the pane enters the document and dies when the pane leaves it. Panes with
`remote:` but no `id:` log a status note and spawn nothing. See
`examples/demos/previews-demo.forge.yaml` for a working selector.

Studio's own Theme tab uses the same mechanism — `studio.forge.yaml`'s
`previewSelector` binds a `Select` to `$studio.theme_preview` and each
`case` picks one of three presentations:

- **inline** — `forge.Preview` nests inside the preview area for
  same-generation documents: gpui-kit itself and its sibling demos. No host
  process runs at all.
- **message card** — foreign-base windowed hosts (guise, bezel,
  adabraka, iced) get a plain `remote:` pane. The card says the preview
  lives in a separate window — a different GPUI generation can't
  composite into Studio's scene graph.
- **streamed terminal** — `mode: stream` routes a ratatui host's
  `frame` events into `preview.panes.<id>.frame`. The events carry
  `{seq, cols, rows, data}` — raw ANSI bytes from the real
  `CrosstermBackend`. The card feeds new chunks into a `forge-term`
  `Emulator` (alacritty's `vte` parser → styled cell grid). It paints
  the grid with `TermView`: per-row background quads plus shaped text
  runs, in the theme's mono font.
  Colors, bold, dim, inverse — whatever the TUI emits is what shows.
  The slot's `frame_rect` sizes the grid.

The pane below runs in this page. No host process — the browser
replays recorded ANSI frames through the same `Emulator` + `TermView`
path. It demos the renderer, not the wire.

![a streamed terminal pane replaying a build session](../assets/tutorials/term-stream.png)

The Rust side only maintains state and plumbing. The document decides
which bases exist and which preview is live. Panes are also gated behind
the Theme tab (`if: $studio.tab / is: 4`), so no host spawns before its
preview is on screen.

## Theme propagation

Every `theme` command carries three things: the theme `name`, the `dark`
flag, and `colors` — Studio's resolved `ThemeColor` palette serialized
to `{field: "#rrggbbaa"}` hex. Hosts that can't resolve a Forge theme
name can still paint with its actual values. Each base maps what its
theme API accepts:

- **gpui-kit** resolves the name in its own `ThemeRegistry` (keeping
  token gradients). When the name misses, it deserializes `colors` back
  into the same `ThemeColor` type — byte-identical values.
- **guise** maps semantic overrides onto guise: `accent→primary`,
  `background→body`, `popover→surface`, `muted→surface_hover`,
  `foreground→text`, `muted_foreground→dimmed`, `border`, and
  `success`/`warning`/`danger`/`info` to their named slots.
- **iced** builds `Theme::custom` from `background`/`text`/`primary`/
  `success`/`danger` over a dark- or light-base palette.
- **bezel** and **adabraka** toggle dark/light only — their theme APIs
  accept no custom colors.
- **ratatui** ignores the command — its base renderer hardcodes ANSI
  colors per widget. That's honest: a real terminal shows the TUI's
  own palette, and the emulated stream shows exactly that.

A pane can pin its own appearance instead of following Studio. The
`preview.panes.<id>.mode` state is `follow` (default), `dark`, or
`light`. A pinned pane receives a bare `{"cmd":"theme","dark":…}` — no
name or palette, which would paint the wrong mode's colors anyway. The
Theme tab's bezel and adabraka cards bind a small selector to that
state. The per-pane pin is plain document markup —
`preview.panes.preview_bezel.mode` (pane ids sanitize `-` to `_` in
state paths). The fidelity
notes under each foreign card state what that base can honor —
`approximate`, `dark/light only`, or `unmapped` — before you rely on it.

## Pane lifecycle

Hosts spawn when a rendered `remote:` pane enters the document, and
Studio kills them when it leaves. That includes every pane host on
Studio's own exit, so nothing orphans across runs. Studio respawns a
host that exits. Two consecutive deaths mark it unusable, and the
status bar reports the give-up. Switching to a different pane and back
resets the count. Studio catches a host that stays alive but never
maps a window the same way. Three seconds after spawn, Studio probes
X11 for a top-level window carrying the child's `_NET_WM_PID`. When
none exists, it kills the zombie with an "opened no window" status.
(Old-gpui's event loop keeps running even when window creation fails,
so an alive process alone doesn't prove a window opened. Fun.)

## `base_dir`

Studio forwards the open document's directory to the host so `src:` props and
other relative asset paths resolve. One more reason Open Project (a
`forge.toml`) is the most faithful way to preview.
