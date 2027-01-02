# ACPilot TUI widget tracker

ACPilot renders its terminal shell from `acpilot.tui.forge.yaml` on the Forge
ratatui base. The pin is `v1.10.0`. This note records two things. It lists the
widgets that ACPilot still creates as custom `acpilot.*` elements. It also lists
what each Forge ratatui widget needs before ACPilot can use it in place of a
custom element.

ACPilot paths below live in the ACPilot repository. Forge paths below live in
this repository.

## What ACPilot uses today

The TUI document uses these native Forge elements:

- `VStack`, `HStack`, `Spacer`, `Text`, `Block`, `Clear` and `Diff`
- the menu bar, open menu, status line, stats bar and tab strip use `Text` runs
  in `HStack` rows
- 17 overlay cards use `Clear`, `Block` and `Text`
- the changed-file diff uses `Diff`

The 17 native overlay cards are About, TransportLog, AgentPin, AgentPicker,
SkillPicker, LspPin, LspPicker, TerminalPicker, KeyHints, Palette, Snippets,
Grep, Held, Permission, Review, FirstRun and Toast.

`crates/acpilot-tui/Cargo.toml` enables only `base-ratatui` and
`ratatui-diff`. ACPilot keeps AGPL and source-available widget features off, per
gpui-forge#209.

## Custom elements that remain

The custom names live in `crates/acpilot-tui/catalogs/acpilot-tui.catalog.yaml`.
The host projects state in `crates/acpilot-tui/src/forge.rs`. The host draws each
element through `ui::draw_forge_element` in `crates/acpilot-tui/src/ui.rs`.

| Element | What ACPilot draws | Forge candidate |
|---|---|---|
| `acpilot.Files` | File tree, find results, git status letters | `Tree`, `TreeItem` |
| `acpilot.SourceControl` | Changed files in flat or nested view | `List`, `Button`, `Tree` |
| `acpilot.Outline` | Definitions in the open buffer | `List` |
| `acpilot.References` | Code uses of the name under the caret | `List` |
| `acpilot.ProjectMap` | Agent areas with wrapped summaries | `WidgetList` or `Log` |
| `acpilot.Agents` | Sessions, transcript and prompt | `List`, `Text`, `TextArea`, `Popup` |
| `acpilot.Editor` | Editor buffer, tabs and empty state | `Buffer` |
| `acpilot.DiffToolbar` | Diff mode button and path hint | `Button`, `Text` |
| `acpilot.Terminal` | Live terminal grid and copy mode | `TermGrid` |
| `acpilot.CommitComposer` | Commit message modal | `Clear`, `Block`, `TextArea`, `Text` |
| `acpilot.Lab` | Model lab panels and skill editor | `Block`, `List`, `Text`, `Gauge`, `TextArea` |

## Widget needs

Each section below lists the gaps in the current Forge ratatui widget. The
Kinds of gaps repeat across several widgets. The shared gaps section after the
list covers those.

### Files

`ui::draw_files` draws a bordered list of tree rows. Each row carries a
selection marker, an indent, an expand glyph, a file or folder label and a git
status letter. A row can be selected, ignored or normal. The pane shows the
find query in its title when a search is active. It scrolls to keep the
selection visible.

Forge candidate: `Tree` with `TreeItem` children. This needs the
`tui-tree-widget` feature.

What Forge needs:

- `TreeItem` takes a plain string. It has no styled spans, icon control or row
  colour. The files tree needs an expand glyph, an indent and a status letter
  with its own colour.
- `Tree` keeps expansion state in its own `TreeState`. ACPilot keeps
  `node.expanded` in `App`. Forge needs a bound open-node list or an `on toggle`
  event plus an `open` prop. The current `expanded` bool only seeds the state at
  first render.
- `selected` is a slash-joined identifier path. ACPilot selects by row index.
  ACPilot must emit unique ids for each node and map the path back to a row.
- `Tree` hardcodes the `"> "` highlight symbol and the cyan bold highlight
  style. It has no `selected-style` or highlight-symbol prop.
- `Tree` has no `offset` prop. The app cannot bind its own scroll window.
- `Tree` fires `select` on a mouse down. It has no double-click, right-click,
  hover or drag event. Files uses a single click for select and a double click
  for open.

### Source control

`ui::draw_source_control` draws a bordered panel with a branch title, a mode
button, a list of changed files and a footer hint. Rows show index and worktree
status letters in their own colours. A click opens a preview, a double click
opens a diff tab and `t` switches flat and tree views.

Forge candidates: `List` with span rows, `Button` for the mode switch and `Tree`
for the nested view.

What Forge needs:

- `List` already accepts span rows, `selected-style`, bound `selected` and bound
  `offset`. Its mouse click maps `row - rect.y - 1` to an index. The click does
  not add the list's scroll offset. A scrolled list therefore selects the wrong
  row.
- `List` fires `select` on a mouse down. It has no double-click event and does
  not pass click modifiers.
- `List` draws its own bordered block and has no `border-color` prop. It cannot
  take the focused border colour that ACPilot panes use.
- `Button` always joins the Tab focus cycle and has no opt-out.
- The nested tree has the same gaps as the `Tree` section.

### Outline and References

`ui::draw_outline` draws an indented list of symbol names with a muted kind
beside each name. `ui::draw_references` draws one row per use. A row shows
`path:line` and the source text with the name highlighted. Both panes follow
the selection with their own scroll window. Both panes show a tailored empty
message.

Forge candidate: `List` with span rows.

What Forge needs:

- Fix the click index to include the bound `offset`.
- Add double-click and modifier data to mouse events.
- Add a `border-color` prop or focused-border style for the list block.

### Project map

`ui::draw_map` draws one row per area with a marker, a name and a path. The
chosen area and the area of the open file also show a wrapped summary and a
dependency line. Row heights therefore differ. The pane wraps each summary
line itself and keeps the selection in view.

Forge candidate: `WidgetList` for mixed-height rows, or `Log` with app-built
lines.

What Forge needs:

- `WidgetList` needs a click hit test that maps a cell to its item index. Its
  child rows must accept styled text and a selected-row style.
- The `Log` path needs the app to flatten each area into one or more lines and
  to map the selected area to a line range. `Text` and `Log` do not report a
  clicked row. ACPilot must keep its own hit test from the pane viewport.

### Agents

`ui::draw_agents` splits the pane into three regions. The sessions list shows a
selection marker, a status and a title. The transcript shows styled rows from
`crate::markdown`, wrapped lines, fold markers, a copy cursor and a scroll
offset. The prompt is a growing multi-line box with a caret, an `@path`
completion popup and `Alt-Enter` for a new line.

Forge candidates: `List` for sessions, `Text` or `Log` for the transcript,
`TextArea` for the prompt and `Popup` with `List` for completion.

What Forge needs:

- Sessions list: the `List` gaps above.
- Transcript: ACPilot builds the styled rows itself from its markdown renderer
  and theme tokens. The native `Markdown` widget uses its own styles and has no
  fold rows. `Text` and `Log` take span runs and a bound `offset`, which paints
  them. They do not report a clicked row or a drag selection. The copy cursor
  needs a styled cell viewport. Give `Text`/`Log` a row-click event or keep the
  viewport hit test in ACPilot.
- Prompt: `Input` is single-line only. `TextArea` is the closest widget, but it
  has blockers. It always draws its own border block. When focused it replaces
  the title with `▸ edit` and forces a cyan border. Its key map clears `ctrl`,
  `alt` and `shift`, so `Alt-Enter` and `Ctrl` shortcuts cannot reach it. It
  takes every key while focused. It fires `change` on each key but has no
  submit or cancel event. ACPilot needs a borderless or titled embed, modifier
  key support, configurable submit keys, a cursor style prop and an event that
  names the key.
- Completion popup: `Popup` centers its children. It has no `x`, `y` or anchor
  prop. ACPilot places the `@path` list directly above the composer instead.

### Editor

`ui::draw_editor_body` draws a bordered buffer with a path and mode title. It
draws line numbers, a git or diagnostic gutter mark, syntax-highlighted runs,
search match styles, a bracket match, a selection and a full-width current-line
background. `acpilot-text` computes the horizontal window around the cursor.
The pane sets the terminal cursor cell and hit-tests editor clicks itself.

Forge candidate: `Buffer`. It is a paint-only widget in the ratatui core. The
app supplies rows, cursor, selection, markers, numbers, offset and tab width.

What Forge needs:

- Add a horizontal offset prop. ACPilot scrolls long lines sideways. `Buffer`
  has only the vertical `offset`.
- A line can carry one marker glyph. ACPilot gives a diagnostic problem
  precedence over the git mark, which fits one mark per line. Confirm that the
  marker, number-column width and gutter style match the current pane.
- The current-line background needs span padding to the pane width, because
  `Buffer` has no line-highlight prop. Add a current-line or row-highlight prop
  to avoid app-side padding when the line scrolls sideways.
- `Buffer` is not focusable and takes no keys. ACPilot keeps editing keys and
  mouse handling. The widget does not need to own focus for this pane.

### Diff toolbar

`ui::draw_diff_toolbar` draws one styled `[ Split ]` or `[ Unified ]` button and
a muted path hint. A mouse click or `m` toggles the diff mode.

Forge candidates: `Button` and `Text` in an `HStack`.

What Forge needs:

- `Button` needs a way to stay out of the Tab focus cycle. ACPilot owns focus
  and uses `Tab` for other actions.
- `Button` needs the host input routing from the shared gaps section.

### Terminal

`ui::draw_terminal` draws a bordered live terminal. It parses PTY bytes with
`vt100::Parser` and keeps scrollback. Copy mode adds a selection, a copy cursor
and underlined find matches. The pane sets its own title hint from the mode.
It hit-tests mouse clicks and drags for copy mode.

Forge candidate: `TermGrid`. It paints a `forge-term::Emulator` grid and needs
the `forge-term` feature. The host feeds bytes through
`ForgeView::feed_term_frame` and can read the emulator through
`ForgeView::term_pane`.

What Forge needs:

- ACPilot's copy, find and selection logic reads the `vt100` screen. `TermGrid`
  reads a `forge-term` emulator. ACPilot must move that logic to `forge-term`,
  or Forge must accept an external screen model.
- `TermGrid` has one `selection` range and the emulator cursor. Copy mode needs
  a style for each find match and a copy caret cell that differs from the
  program cursor.
- `feed_term_frame` replaces the emulator when the grid size changes. ACPilot
  resizes the pane and expects scrollback to survive. Add a resize path that
  keeps history.
- A bound `offset` makes `TermGrid` focusable. The focused widget then claims
  arrow keys for scrolling. ACPilot needs the scroll binding without focus
  capture, or the focus opt-out from the shared gaps section.
- `TermGrid` paints cells directly into the frame. ACPilot cannot overlay a
  library-drawn highlight over those cells.

### Commit composer

`ui::draw_commit_composer` draws a centered `Clear` and `Block` card at 84x64.
The card shows the staged count and a state word. It shows the message with a
block caret and a footer line for errors, drafting, committing, confirm or help. The pane
owns the message keys and the confirm keys.

Forge candidates: `Clear`, `Block`, `TextArea` and `Text`.

What Forge needs:

- `TextArea` needs the shared text widget fixes from the Agents section.
- The card needs a multiline editor without its own outer border. The border
  and title belong to the card `Block`.
- ACPilot needs `Enter` and `y`/`n` handling for the confirm step. It also needs
  `Ctrl-G` and `Ctrl-S` shortcuts. The current `TextArea` key map drops all
  modifiers.

### Lab

`lab::draw` draws a full-screen `Clear` and `Block`. It lays out four panels:
recipe, corpus, skills and output. The recipe panel groups headings and has
editable fields. The output panel has gauge bars, an answer, run history and a
prompt line. The lab also opens an inspector and a skill editor popup with
name, description and instruction fields. It owns pane focus and modal keys.

Forge candidates: `Block`, `List`, `Text`, `Gauge`, `TextArea` and `Clear`.
The document can compose the panels once the app projects the lab state.

What Forge needs:

- The `List` gaps for the recipe, corpus, skills and history panes.
- The `TextArea` and `Input` gaps for the prompt and the skill editor fields.
- `Gauge` only draws a filled bar. ACPilot draws its own bracket bar with a
  percentage label. `Gauge` needs a matching glyph set or ACPilot keeps the
  styled text bar.
- The inspector and skill editor popup need positioned overlays. `Popup`
  centers its card, which does not fit the skill editor's 70x60 percent layout.

## Shared gaps in the Forge ratatui host

These gaps affect every interactive widget above.

- **`set_state` resets widget caches.** `ForgeView::set_state` calls
  `reset_widget_caches`. That clears cached `TreeState`, `TextArea` and `Diff`
  state. `ForgeHost::sync_state` calls `set_state` every frame. A native tree or
  text area would lose its edit and expansion state on each draw. Forge needs a
  state patch path that keeps caches, or ACPilot must move to
  `update_state_batch`. Even then, a full projection replaces the state object.
  Document which API keeps widget state alive.
- **No host-driven focus.** `ForgeView` moves focus only through `Tab`,
  `Shift-Tab` and a mouse down inside a focusable rect. There is no public
  `set_focus(path)`, no focus-change callback and no `tabbable: false` prop.
  ACPilot keeps a `Focus` enum and its own pane focus rules. Native widgets need
  a bound focus prop or a host call to set and clear focus.
- **No consumed-input result.** `ForgeView::on_key` and `on_mouse` return `()`.
  The host cannot tell whether a widget handled a key or a click. ACPilot would
  run its own handler on the same event. Return a bool or expose an event sink.
  `claims_key` only reads document `keymap:` and `menus:` entries. It does not
  report widget focus claims.
- **Two-way binding bridge.** A bound widget writes to Forge state and calls
  the state sink from `set_sinks`. ACPilot builds state from `App` on every
  frame. The host must copy each widget write into `App` before the next
  projection, or it overwrites the edit. Forge needs a clear write list or a
  documented delta API for hosts with their own state machine.
- **No stacking container on the ratatui base.** `VStack` splits its area into
  non-overlapping chunks. ACPilot makes each overlay a separate root through a
  root control block and repeats position stacks for each `Clear` and `Block`.
  A native layer or `ZStack` container with child rects would remove this.
  `Popup` needs position props for the composer completion list.
- **Modifier keys for text widgets.** Key strings such as `Shift-<arrow>` exist,
  but `TextArea` and `Input` do not parse `Ctrl` or `Alt` prefixes. ACPilot uses
  `Alt-Enter`, `Ctrl-G`, `Ctrl-S`, `Ctrl-D` and `Esc` inside text surfaces.
- **Cargo feature flags.** ACPilot must add each feature it adopts to
  `crates/acpilot-tui/Cargo.toml`: `tui-tree-widget` for `Tree`,
  `tui-widget-list` for `WidgetList`, `tui-input` for `Input`,
  `ratatui-textarea` for `TextArea`, `tui-popup` for `Popup` and `forge-term`
  for `TermGrid`. None of these sit in the restricted widget feature list.

## Suggested order

1. `acpilot.DiffToolbar` to `Button` and `Text`. It needs the focus opt-out and
   input routing.
2. `acpilot.Outline` and `acpilot.References` to `List`. Fix the click offset
   and add the border colour.
3. `acpilot.SourceControl` to `List` and `Button`, then the nested view to
   `Tree`.
4. `acpilot.ProjectMap` to flattened `Log` lines or `WidgetList`.
5. `acpilot.CommitComposer` and `acpilot.Lab` to composed native panels. They
   need the `TextArea` and positioned-overlay fixes.
6. `acpilot.Agents` to `List`, transcript rows, `TextArea` and a positioned
   completion list.
7. `acpilot.Editor` to `Buffer`. It needs the horizontal offset and row
   highlight.
8. `acpilot.Terminal` to `TermGrid`. It needs match styles, a copy caret and a
   resize path that keeps history.
9. `acpilot.Files` to `Tree`. It needs styled rows, a bound open-node set and
   row events.

## Test a replacement

`crates/acpilot-tui/tests/forge_document.rs` renders the seeded world through
`ForgeHost` and through the hand-drawn `ui::draw` path. It compares the buffers
cell for cell, styles included. It also opens each native overlay card and runs
the test at several window sizes. It covers the native diff view too. A replacement keeps that
parity until the hand-drawn path retires.
