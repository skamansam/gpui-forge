# ratatui widget reference

Every element in `catalogs/ratatui.catalog.yaml`, grouped by source.
Docs declare the base with `base: ratatui`. Each element draws into a
ratatui cell grid. In Studio the canvas card renders the grid in-process
through `TestBackend`. On the WASM canvas the same renderer runs, but
native-only widgets fall back to a placeholder.

The full machine-readable list lives in
[ALL-COMPONENTS.md](../../ALL-COMPONENTS.md) and the generated
[components.md](components.md) index. Each extension widget links its
backing crate there.

## Style keys

All elements read these `style:` entries. Forge ignores unknown keys.

| Key | Effect |
| --- | --- |
| `color` | Foreground. Named ANSI hue or `$theme.*` token |
| `background` | Background |
| `weight` | `bold` adds the bold modifier |
| `italic` | Italic modifier when truthy |
| `underline` | Underline modifier when truthy |
| `dim` | Dim modifier when truthy |
| `border-color` | Border foreground on `Block`, `Popup`, `Dialog` |
| `width`, `height`, `flex`, `min`, `max` | Layout constraints along the parent axis |

## Span maps

`Text`/`Title` `spans`, `Block` `title-spans` and `List` `items` rows
share one format. A list holds `{text, color, background, weight,
italic, underline, dim, reverse, blink, crossed}` maps — one styled run
each. `color`/`background` take the same values as `style:` colors.
Other values become a plain run. Newlines in `text` split lines. A
nested list is a whole line. A bound JSON array of the same shape works
the same.

## Interaction model

Widgets take input through bound props. A bound prop makes the element
focusable. `Tab`/`Shift-Tab` cycles focusables in document order.

| Prop pattern | Input contract |
| --- | --- |
| `value: $x` | `Input` types into `$x`. `Slider` steps or clicks `$x`. `Globe` rotates `$x` as `yaw`. `Prompt` writes the answer text. `TextDialog` writes the submitted draft. `VimEditor` writes the buffer |
| `selected: $i` | `Select`/`Tabs`/`Menu`/`WidgetList`/`WidgetTable`/`DataGrid` write the index. `Tree` writes the identifier path. `Picker` writes the item text. `MenuBar` writes the item `data`. `FileTree` writes the file path. `HexView` writes the byte address. `Hypertile` writes the pane index. `Flow` writes the node id |
| `query: $q` | `Picker`/`DataGrid` write the filter text |
| `checked: $b` | `Checkbox`/`Switch` toggles `$b` |
| `offset: $n`, `position: $n` | Scroll zones. Wheel, arrows and track clicks write the offset |
| `choice: $s` | `Dialog` writes `"yes"` or `"no"` on commit |
| `open: $b` | `Dialog` and `TextDialog` draw while `$b` is true |
| `page: $i` | `Paginator` writes the page index |
| `hunk: $i` | `Diff` writes the chosen hunk index on arrows |
| `cursor: $p` | Any element places the frame cursor. `$p` holds `{x, y, show}` in element-relative cells. `show: false` hides it |
| `yaw: $d` | `Wireframe` and `Viewport3D` rotate `$d` on arrows |
| `on click:` / `on select:` / `on change:` / `on choose:` | Fires the named `call:` handler |

## Core widgets

These map to `ratatui::widgets` or wrap them with Forge props.

| Element | Source | Key props |
| --- | --- | --- |
| `Block` | `ratatui::widgets::Block` | `title`, children or text. `borders: false` hides the frame. `border-type` picks the glyph set — `plain`/`square`, `rounded`, `thick`, `double`, `quadrant-inside`, `quadrant-outside`. `title-style` styles the title. `title-spans` gives styled runs |
| `Paper`, `Card` | `Block` aliases | same |
| `Gauge` | `ratatui::widgets::Gauge` | `value` percent, `label` |
| `Progress` | `Gauge` alias | same |
| `LineGauge` | `ratatui::widgets::LineGauge` | `value`, `label`, `symbol` |
| `List` | `ratatui::widgets::List` | `items` — text lines or a list of span maps for styled rows. `selected` and `offset` bind. `selected-style` styles the cursor row |
| `Table` | `ratatui::widgets::Table` | `columns`, `rows` |
| `Tabs` | `ratatui::widgets::Tabs` | `items`, `selected` |
| `Select`, `Menu` | `List` variants | `items`, `selected` |
| `Input`, `TextInput` | [tui-input](https://crates.io/crates/tui-input) | Readline keys — word jumps, kills, yanks. Bound `value`, `placeholder` |
| `Button` | styled `Paragraph` | `on click:` |
| `Checkbox`, `Switch` | styled `Paragraph` | bound `checked` |
| `BarChart` | `ratatui::widgets::BarChart` | `data`, `labels`, `bar_width`, `max` |
| `Chart` | `ratatui::widgets::Chart` | `data`, `name`, axis bounds |
| `Sparkline` | `ratatui::widgets::Sparkline` | `data`, `max` |
| `Calendar` | `Monthly` (widget-calendar) | `date` as `YYYY-MM[-DD]` |
| `Canvas` | `ratatui::widgets::canvas` | `map` draws the world map |
| `Buffer` | cell-level paint | App-owned text view — `lines`/`value` rows, `cursor`/`selection` maps, `markers` gutter (`kind`: added, modified, removed, error, warning, info, hint), `numbers`, bound `offset` scrolls, `tab-width` |
| `Scrollbar` | `ratatui::widgets::Scrollbar` | `orientation`, `content_length`, bound `position` |
| `Logo` | `RatatuiLogo` | `size` tiny or small |
| `Mascot` | `RatatuiMascot` | — |

## Forge primitives

Layout and text helpers the core set lacks.

| Element | Behavior |
| --- | --- |
| `VStack`, `HStack` | Split the area along an axis by child constraints |
| `Spacer` | Empty area. Style `size` feeds the parent constraint |
| `Text` | Styled paragraph. `wrap` reflows (default on), `trim: false` keeps indents. `spans` styles runs of text — maps of `{text, color, background, weight, italic, underline, dim, reverse, blink, crossed}` or a bound array. Bound `offset` scrolls |
| `Title` | Bold text — a `Text` variant. Same props |
| `Divider` | One-row horizontal rule |
| `Log` | Scrollable text. Bound `offset` scrolls |
| `Fill` | Tiles `symbol` over the whole rect |
| `Clear` | Clears its rect for overlays |

## Extension widgets — text and content

| Element | Crate | Notes |
| --- | --- | --- |
| `Markdown` | [tui-markdown](https://crates.io/crates/tui-markdown) | Bound `offset` scrolls. `width` caps rendered table width |
| `Code` | [tui-syntax-highlight](https://crates.io/crates/tui-syntax-highlight) | Syntect highlight. `language`, `theme`, `numbers`, `highlight` range. Bound `offset` scrolls |
| `Skeleton` | [tui-skeleton](https://crates.io/crates/tui-skeleton) | Loading placeholder. `kind` picks the shape, `mode` the shimmer. Bind `elapsed` ms to animate |
| `Link` | [hyperrat](https://crates.io/crates/hyperrat) | Styled link. `on click:` handles the action |
| `AnsiText` | [ansi-to-tui](https://crates.io/crates/ansi-to-tui) | ANSI escapes become styled spans |
| `Terminal` | ansi-to-tui + `TestBackend` | Paints an ANSI screen as a bordered cell grid. Bound `offset` reads scrollback |
| `TermGrid` | `forge-term` emulator | Live terminal grid (#194). The host feeds `feed_term_frame`, or a bound `frame` prop carries `{seq, cols, rows, data}` deduped by `seq`. `pane` names the emulator. `style` `color`/`background` default cell colors. Bound `offset` scrolls scrollback. `selection` marks a copy region, `selection-style` paints it. `cursor` shows the emulator's caret, `cursor-style` styles it |
| `CodeEditor` | [ratatui-code-editor](https://crates.io/crates/ratatui-code-editor) | Native-only. `language` picks the grammar. `original` shows a diff. `folding` and bound `offset`. A bound `text` makes it editable — cursor, `Shift-<arrow>` selection, `Ctrl-z`/`Ctrl-y` and `change` on every edit |
| `BigText` | [tui-big-text](https://crates.io/crates/tui-big-text) | Native-only. 8x8 pixel font. `size` picks the pixel density. `align` |
| `Image` | [image](https://crates.io/crates/image) | Decodes `src` (resolved on `base_dir`) into `▀` halfblock cells |
| `QrCode` | [qrcode](https://crates.io/crates/qrcode) | Unicode halfblocks from `data` |
| `Shimmer` | [tui-shimmer](https://crates.io/crates/tui-shimmer) | Sweep highlight. `phase` 0..1 pins a frame. Bind it to animate |
| `Globe` | [tui-globe](https://crates.io/crates/tui-globe) | Native-only. Embedded coastline mesh. `yaw`/`pitch`/`zoom` — a bound `yaw` rotates on arrows |
| `Wireframe` | [ratatui-wireframe](https://crates.io/crates/ratatui-wireframe) | Rotating wireframe mesh. `model` picks cube, tetrahedron or octahedron. `pitch`/`yaw`/`roll` — a bound `yaw` rotates on arrows |
| `Viewport3D` | [ratatui-3d](https://crates.io/crates/ratatui-3d) | Native-only. Shaded 3D scene. `shape` picks the mesh, `mode` the raster. A bound `yaw` orbits the camera |
| `PlayingCard` | [tui-cards](https://crates.io/crates/tui-cards) | Playing card face. `rank` and `suit` pick the card |
| `KeyHelp` | [ratatui-cheese](https://crates.io/crates/ratatui-cheese) | Native-only. Shortcut help bar. `bindings` lists `key: description` lines. `full` shows every group |
| `Diff` | [ratatui-diff](https://crates.io/crates/ratatui-diff) | Navigable unified or split diff. `patch` parses a unified or multi-file patch, `from`/`to` build one (`context` radius). `mode: split` draws side-by-side panes. `numbers`, `word-highlights`, `wrap`, `whitespace`, `tab-width`, `fold`, `sticky-headers`, `stats`, `theme`. A bound `hunk` scrolls to a hunk — arrows move it, fires `select`. A bound `offset` scrolls rows |

## Extension widgets — lists and data

| Element | Crate | Notes |
| --- | --- | --- |
| `Tree` | [tui-tree-widget](https://crates.io/crates/tui-tree-widget) | `items` indented text or `TreeItem` children. Bound `selected` is the identifier path. Arrows navigate and fold |
| `TreeItem` | child of `Tree` | `id` overrides the row text as identifier |
| `WidgetList` | [tui-widget-list](https://crates.io/crates/tui-widget-list) | Children are items of mixed height. Bound `selected`. `direction: horizontal` scrolls sideways |
| `Nodes` | [tui-nodes](https://crates.io/crates/tui-nodes) | `GraphNode` children auto-place. `edges: "0.0>1.0"` wires ports. `lines` picks the edge style |
| `GraphNode` | child of `Nodes` | One box. `width`/`height` in cells |
| `PieChart` | [tui-piechart](https://crates.io/crates/tui-piechart) | Native-only. `data`/`labels`. `hole` 0..0.9 makes a donut. `legend`/`legend-position` |
| `Picker` | [nucleo-matcher](https://crates.io/crates/nucleo-matcher) | Fuzzy pick list. `items` or item children. Bound `query` filters, bound `selected` reads the choice. Enter fires `choose` |
| `DataGrid` | [ratagrid](https://crates.io/crates/ratagrid) | Native-only. `columns`/`rows` in `a|b` text. Sortable headers, bound `query` filter, `page-size` paging. Bound `selected` |
| `WidgetTable` | [ratatui-widgettable](https://crates.io/crates/ratatui-widgettable) | `WidgetRow` children hold any element per cell. `widths` sizes columns. Bound `selected` |
| `WidgetRow` | child of `WidgetTable` | One row — children are its cells. `height` in cells |
| `Plot` | [malevich](https://crates.io/crates/malevich) | Text-cell plot. `kind` picks line, scatter, bars, stairs, hist, ecdf, heatmap or boxplot |
| `FileTree` | [ratatui-explorer](https://crates.io/crates/ratatui-explorer) | Native-only. File explorer rooted at `cwd`. `show-hidden` toggles dotfiles. Bound `selected` reads the path |
| `HexView` | [ratatui-binary-data-widget](https://crates.io/crates/ratatui-binary-data-widget) | Hex editor over `data` hex or a `src` file. Bound `selected` is the byte address |
| `Equalizer` | [tui-equalizer](https://crates.io/crates/tui-equalizer) | Vertical level bars. `data` lists band levels 0..1. `brightness` scales them |
| `Flow` | [rataflow](https://crates.io/crates/rataflow) | Interactive node graph. `edges` lists `a>b` links, `direction` the layout axis. Arrows move the highlight, Enter selects. Bound `selected` reads the node id |
| `Bracket` | [ratatui-tournament](https://crates.io/crates/ratatui-tournament) | Native-only. Elimination bracket. `matches` lists `stage\|label\|home\|away\|score\|winner` rows |

## Extension widgets — overlays and input

| Element | Crate | Notes |
| --- | --- | --- |
| `Popup` | [tui-popup](https://crates.io/crates/tui-popup) | Children float centered in a bordered surface. `width`/`height` size the body |
| `Toast` | [ratatui-comfy-toaster](https://crates.io/crates/ratatui-comfy-toaster) | Bordered card. `type` tints (info/success/warning/error). `progress` 0..100 draws a bar |
| `Overlay`, `Drawer`, `Modal` | [tui-overlay](https://crates.io/crates/tui-overlay) | Anchored layer over the area. `open` shows it. `anchor`/`slide`/`width`/`height` place it. `backdrop` dims. `Drawer` slides from the left, `Modal` centers |
| `MenuBar` | [tui-menu](https://crates.io/crates/tui-menu) | `MenuGroup`/`MenuItem` children build the bar. Bound `selected` reads the item `data` |
| `MenuGroup`, `MenuItem` | tui-menu items | `MenuGroup` nests. `MenuItem`'s `data` is the pick value |
| `Prompt` | [tui-prompts](https://crates.io/crates/tui-prompts) | Native-only. Inquirer-style prompt. `kind` picks text, password or select. `submit`/`abort`/`change` events |
| `Dialog` | [`tui_confirm_dialog`](https://crates.io/crates/tui_confirm_dialog) | `open` shows the centered box. `choice` binds the answer. `yes-label`/`no-label` take `"(Y)es"` markup |
| `Slider` | [tui-slider](https://crates.io/crates/tui-slider) | Native-only. Bound `value`. `min`/`max`/`step`. `orientation`, `label`, `show-value` |
| `Hypertile` | [ratatui-hypertile](https://crates.io/crates/ratatui-hypertile) | Tiling panes — each child fills one. Arrows move pane focus, `Ctrl-<arrow>` splits, `Ctrl-x` closes. Bound `selected` reads the pane index |
| `TextDialog` | [tui-dialog](https://crates.io/crates/tui-dialog) | Native-only. Text-entry box. `open` shows it. Enter submits `value` and fires `submit`. Esc fires `abort` |
| `VimEditor` | [edtui](https://crates.io/crates/edtui) | Native-only. Modal editor. `mode` picks vim or emacs keys. `numbers` draws a gutter. Bound `value` reads the buffer |
| `Paginator` | [ratatui-cheese](https://crates.io/crates/ratatui-cheese) | Native-only. Page control. `total`/`per-page` size it, `mode` picks dots or numerals. Bound `page` moves on arrows |
| `ScrollView` | [tui-scrollview](https://crates.io/crates/tui-scrollview) | Children render into a virtual `width`x`height` buffer. Bound `offset` scrolls. `scrollbars` |
| `Fx` | [tachyonfx](https://crates.io/crates/tachyonfx) | Post-processes children cells. `kind` picks the effect. `progress` 0..1 scrubs `duration` ms |

### `Fx` effect kinds

`dissolve`, `coalesce`, `dissolve-to`, `coalesce-from`, `sweep-in`,
`sweep-out`, `slide-in`, `slide-out`, `explode`, `expand`, `expand-v`,
`stretch`, `paint`, `fade-to`, `hsl-shift`. A fresh `Effect` builds each
render, so `progress` maps deterministically to a frame of the effect.

## Native-only widgets

A dozen crates pull `crossterm` or ratatui's default backend as a
required dep, which has no wasm32 build. `CodeEditor` compiles
tree-sitter C grammars. On the WASM canvas these arms fall through to
the placeholder text.

| Element | Reason |
| --- | --- |
| `Slider`, `PieChart`, `BigText`, `Globe` | required `crossterm` dep |
| `DataGrid`, `Prompt`, `TextDialog`, `VimEditor` | required `crossterm` dep — keys arrive as `KeyEvent`s |
| `FileTree` | `ratatui-explorer` requests ratatui's default `crossterm` feature |
| `Viewport3D`, `Bracket`, `Paginator`, `KeyHelp` | their crates request ratatui's default `crossterm` feature |
| `CodeEditor` | tree-sitter C sources |

## Feature flags

`base-ratatui` ships the pure-ratatui core: containers, `Text`,
`Block`, `List`, `Table`, the charts and gauges. Every element backed
by an external crate sits behind a Cargo feature named after that
crate (#196). The catalog marks it with `feature:`. A doc that names
an element whose feature is off renders the placeholder, not a
build error.

`forge skeleton` and `forge build` scan the app's documents for
element names and write the matching features into the app manifest.
`ratatui-full` turns everything on — Forge's own apps set it, since
preview, Studio and the web canvas render arbitrary docs.

Hand-picked example:

```toml
gpui-forge-runtime = { path = "…", default-features = false,
    features = ["base-ratatui", "nucleo-matcher", "tui-input"] }
```

## License-restricted widgets

Three widget crates carry licenses that permissive consumers reject.
Alias features group them by license (#209) — enable the set your
policy accepts, or the crate feature directly.

| Feature | Element | Crate | License |
| --- | --- | --- | --- |
| `widgets-agpl` | `TextDialog` | `tui-dialog` | AGPL-3.0 |
| `widgets-gpl` | `Globe` | `tui-globe` | GPL-3.0-or-later |
| `widgets-source-available` | `Toast` | `ratatui-comfy-toaster` | SA-PS:DA non-commercial |

## Skipped crates

Reviewed during the awesome-ratatui sweep and deliberately not wrapped.

| Crate | Reason |
| --- | --- |
| `tui-file-explorer`, `scm-record` | App-level components with their own event loops, not doc widgets |
| `boxmaid` | Targets ratatui 0.29 |
| `term-maths` | Pulls a LaTeX parser for a niche surface |
| `ratatui-image`, `ratatui-splash-screen` | Sixel/kitty stacks are dead code on a cell grid. Native `Image` covers it |
| `ratzilla` | A different web story than `forge-web-canvas` |
| `nucleo-picker` | Its session API needs `Instant::now()`, which panics on wasm32. `Picker` wraps the inner `nucleo-matcher` scorer instead |
| `tui-logger` | Consumes `log`-facade records, not document props — bad fit for docs |
| `tui-term` | A real PTY emulator. Overlaps `forge-term`, which Forge already owns |
| `rat-widget` | Native-only event model that would fight Forge's key dispatch. Worth its own experiment |
| `tui-qrcode`, `tui-scrollbar`, `tui-tabs`, `ratatui-comfy-tabs`, `tui-checkbox`, `tui-bar-graph`, `tui-box-text`, `tui-spinner` | Covered by `QrCode`, `Scrollbar`, `Tabs`, `Checkbox`, `BarChart`, `BigText` and `Spinner` |
| `opaline`, `ggsci` | Theme engines — Forge owns `$theme.*` tokens |
| `plotters-ratatui-backend`, `tui-rain`, `ratatui-fretboard`, `ratatui-stacked-bar`, `ratatui-form`, `ratatui-garnish` | Locked to ratatui 0.29 |
| `tui-candlestick-chart` | Not published on crates.io |
