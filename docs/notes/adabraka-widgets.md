# adabraka-ui widget coverage

Tracks which `adabraka.*` elements the `forge-lib-adabraka` adapter renders
on the gpui-kit base, and why the rest are pending.

The catalog (`catalogs/adabraka.catalog.yaml`) declares the full upstream
surface: 92 elements, every one backed by real code in
`vendor/adabraka-ui`. The adapter implements a smaller set — parity with
the native `base: adabraka` host's widget arms plus the layout helpers.
Unimplemented elements render the adapter's placeholder.

Update this file when an arm lands or a widget's blocker changes.

## Status

- **Implemented: 18 arms covering 15 elements** (+ 3 name aliases)
- **Declared, not implemented: 77**
- **Vendored but not yet cataloged: ~50 modules** — see the last section.

## Implemented

Layout and display helpers plus the interactive set the demo exercises.

| Element | Upstream component | Notes |
|---|---|---|
| VStack, HStack | `layout::VStack`/`HStack` | child slots via `LibProxy` |
| Center, Container, Space, Divider | `layout` | Center/Container/Space/Divider are arms, not catalog names |
| Text | `components::text::Text` | plain text run |
| Button | `components::button::Button` | variants + sizes, `on click:` hook |
| Checkbox | `components::checkbox::Checkbox` | `checked` binding two-way |
| Switch, Toggle | `components::toggle::Toggle` | one arm covers both names |
| Alert | `components::alert::Alert` | title, text, severity variants |
| Badge | `display::badge::Badge` | variants |
| Progress | `components::progress::ProgressBar` | `value` 0–1 |
| Input, TextInput | `components::input::Input` | `Entity<InputState>` cached. Bound push stays silent |
| Select | `components::select::Select` | rebuilt only when its shape signature changes |
| Card | `display::card::Card` | children via proxy |
| Avatar | `components::avatar::Avatar` | src, fallback, size |
| Dialog | `overlays::dialog::Dialog` | `open` binding toggles the overlay |

## Declared, not implemented

Grouped by what the port needs. "Stateful" means the widget keeps a
`Entity<…State>` — the `Input`/`Select` pattern in `lib.rs` — plus event
subscriptions for `on *:` hooks and binding write-back.

### Simple — prop mapping only

These are stateless or near-stateless. Most need one match arm and a
demo-doc row.

| Element | Blocker |
|---|---|
| Accordion | child slots via `LibProxy` — same as Card |
| AvatarGroup | child slots |
| Breadcrumbs | child slots |
| ExpandableCard | open-state binding |
| FloatingActionButton | Button arm variant |
| KBD | text + style props |
| Separator | trivial — like Divider |
| Skeleton | style props |
| Spinner | trivial |

### Stateful — Entity cache + subscriptions

Each needs the cached-entity pattern and hook plumbing.

| Element | Blocker |
|---|---|
| Calendar | `Entity` + date bindings |
| ColorPicker | `Entity` + color write-back |
| Combobox | `Entity` + options + selection |
| DatePicker | `Entity` + date bindings |
| Dropdown | `Entity` + item list |
| HotkeyInput | `Entity` + key capture |
| InlineEdit | `Entity` + text binding |
| NumberInputField | `Entity` + numeric binding |
| Pagination | `Entity` + page binding |
| Radio, RadioGroup | `Entity` + group selection |
| RangeSlider | `Entity` + range binding |
| Rating | `Entity` + value binding |
| SearchInput | `Entity` + text binding |
| SegmentedNav | `Entity` + selection |
| Slider | `Entity` + value binding |
| Stepper | `Entity` + step binding |
| TagInput | `Entity` + tag list binding |
| Textarea | `Entity` + multi-line text binding |

### Overlays — focus + dismissal plumbing

The Dialog arm is the pattern. These add positioning, focus traps or
imperative open/close.

| Element | Blocker |
|---|---|
| AlertDialog | Dialog variant — close on confirm/cancel |
| BottomSheet | edge-anchored overlay |
| CommandPalette | overlay + filter input + item list |
| ContextMenu | positioned overlay |
| HoverCard | hover-triggered overlay |
| Popover | anchored overlay |
| PopoverMenu | anchored menu overlay |
| Sheet | side overlay |
| Toast | notification queue — needs a view-level store |

### Navigation and composite containers

Larger widgets. Port them per part when a demo needs them.

| Element | Blocker |
|---|---|
| DataTable | rows/columns data + sort state — large |
| Dock | child slots + item magnification — medium |
| Drawer, DrawerNavigation | slide-in container — medium |
| FileTree | tree data + expand state — large |
| Form | field wiring across children — medium |
| NavigationMenuWidget | menu model — medium |
| ResizablePanel, ResizablePanelGroup | drag-to-resize layout — medium |
| Sidebar | nav item model — medium |
| StatusBarWidget | segments — small |
| Table | column/row props — medium |
| Tabs | `Entity` + tab selection — medium |
| TreeList | tree data — medium |
| ViewRouter | route state + view switching — medium |

### Charts

The vendored `charts/` module compiles on both targets. Each chart needs
prop mapping (series, labels, colors) and a demo.

| Element | Blocker |
|---|---|
| AreaChart | data-series props |
| BarChart | data-series props |
| DonutChart | data-series props |
| Gauge | value + range props |
| LineChartAda | data-series props |
| RadarChartAda | data-series props |

### Animation and effect primitives

These drive their own update loops. They need a canvas-frame tick or an
`Entity` timer, then verification that the effect animates on wasm.

| Element | Blocker |
|---|---|
| AnimatedCounter | tick driver |
| AnimatedList | tick driver |
| AnimatedPresence | mount/unmount animation |
| AnimatedText | tick driver |
| Confetti | particle driver |
| GlassMorphism | backdrop effect — confirm wasm blending |
| MagneticButton | pointer-tracking transform |
| Marquee | scroll tick |
| Meteors | particle driver |
| Spotlight | pointer-tracking gradient |
| TextReveal | staged text animation |
| TiltCard | pointer-tracking transform |
| TypeWriter | timed text reveal |

### Special cases

| Element | Blocker |
|---|---|
| Editor | the wasm tree-sitter stub means no highlighting. Decide whether a highlighting-free Editor is useful before wiring |
| DropZone | file drag into a wasm page — needs DOM drop plumbing, not just a widget arm |
| InfiniteScroll | needs scroll-event plumbing to a hook |
| CropArea | image crop UI — needs an image surface |
| SortableList | drag reorder + list binding |

## Vendored but not cataloged

These modules exist upstream but have no catalog entry. A catalog entry
(props, summary, canvas mapping) comes first, then an adapter arm.
Biggest groups: `code_block`, `collapsible`, `countdown`, `empty_state`,
`file_upload`, `icon`/`icon_button`, `image_viewer`, `mention_input`,
`notification_center`, `otp_input`, `qr_code`, `scrollable`/`scrollbar`,
`sparkline`, `split_pane`, `text_field`, `time_picker`, `timeline`,
`toggle_group`, `tooltip`, `video_player`, `waveform`, plus the remaining
charts (`heatmap`, `pie_chart`, `treemap`) and animation primitives
(`aurora`, `dot_pattern`, `noise`, `particle_emitter`, `ripple`,
`shimmer`, `shared_element_transition`, `layout_transition`, `countdown`,
`number_ticker`, `pulse_indicator`).

## How to add a widget

1. Confirm the catalog entry exists and its props match the upstream
   component's builder.
2. Add the match arm in `crates/forge-lib-adabraka/src/lib.rs`. Stateful
   widgets copy the `Input`/`Select` pattern: cached `Entity`, live
   binding cell, subscription that writes state and fires hooks.
3. Extend the demo doc or add one, then confirm it on the canvas with a screenshot.
4. If the widget is wasm-limited, note it here and in the catalog
   `summary`.
