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

- **Implemented: 92 elements** (+ 3 name aliases, + 25 item child elements)
- **Declared, not implemented: 0**
- **Vendored but not yet cataloged: ~50 modules** — see the last section.

## Implemented

Layout and display helpers plus the interactive set the demo exercises.
Bound `Entity` widgets accept literal and bound values. Literal values
push into the state on each render when they differ.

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
| Avatar | `components::avatar::Avatar` | name, src, fallback |
| Dialog | `overlays::dialog::Dialog` | `open` binding toggles the overlay |
| Separator | `components::separator::Separator` | `orientation`, `label`, `decorative` |
| Skeleton | `components::skeleton::Skeleton` | `variant` (Text, Circle, Rect), `secondary` |
| Spinner | `components::spinner::Spinner` | `size`, `variant`, `label` |
| KBD | `components::kbd::KBD` | `keys` prop or text content, `size` |
| Accordion | `display::accordion::Accordion` | `AccordionItem` children, `multiple`, `bordered`, `on change:` |
| AvatarGroup | `components::avatar_group::AvatarGroup` | `Avatar` children, `limit` sets the `+N` cap |
| Breadcrumbs | `navigation::breadcrumbs::Breadcrumbs` | `BreadcrumbItem` children, `on click:` |
| ExpandableCard | `components::expandable_card::ExpandableCard` | `#expanded` children form the expanded part, `expanded` binding |
| FloatingActionButton | `components::floating_action_button::FloatingActionButton` | `FABAction#id` children carry `icon` and `on click:` |
| CopyButton | `components::copy_button::CopyButton` | `Entity<CopyButtonState>` + `text` prop |
| Radio | `components::radio::Radio` | `label`, `selected`/`checked`, `on change:` |
| RadioGroup | `components::radio::RadioGroup` | `Radio` children, `selected` index binding, `layout` |
| Slider | `components::slider::Slider` | `Entity<SliderState>`, `value` binding + `min`/`max`/`step`/`vertical` |
| Rating | `components::rating::Rating` | `Entity<RatingState>`, `value` binding + `max`/`half`/`size` |
| Stepper | `components::stepper::Stepper` | `StepperItem` children, `selected` binding, `layout`, `clickable` |
| Tabs | `navigation::tabs::Tabs` | `Tab` children, `selected` binding, `variant` |
| Pagination | `components::pagination::Pagination` | `page` binding, `total`, `visible`, `compact` |
| Gauge | `charts::gauge::Gauge` | `value` 0–1, `label`, `size` |
| Textarea | `components::textarea::Textarea` | `RenderOnce`, `value` binding + `on change:`/`on blur:` |
| NumberInputField | `components::number_input::NumberInput` | `Entity<NumberInputState>` — min/max/step/precision ride the entity signature |
| InlineEdit | `components::inline_edit::InlineEdit` | `Entity<InlineEditState>`, `value` writes on `on save:` |
| TagInput | `components::tag_input::TagInput` | `Entity<TagInputState>`, `tags` list binding |
| RangeSlider | `components::range_slider::RangeSlider` | `Entity<RangeSliderState>`, `value` `[lo, hi]` list binding |
| SegmentedNav | `components::segmented_nav::SegmentedNav` | `SegmentedItem` children, `selected` index binding |
| Dropdown | `components::dropdown::Dropdown` | `DropdownItem` children, `label` trigger or `#trigger` child |
| Combobox | `components::combobox::Combobox` | widget `Entity` cached for focus, `value` binding, `options` list |
| SearchInput | `components::search_input::SearchInput` | widget `Entity` cached for focus, `value` written on `on search:` |
| HotkeyInput | `components::hotkey_input::HotkeyInput` | `Entity<HotkeyInputState>`, `hotkey` string binding (`ctrl+shift+k`) |
| Calendar | `components::calendar::Calendar` | `RenderOnce`, `value` writes ISO `yyyy-mm-dd`, `month` prop |
| DatePicker | `components::date_picker::DatePicker` | `Entity<DatePickerState>`, `value` ISO binding, `format`/`min`/`max`/`mode` |
| ColorPicker | `components::color_picker::ColorPicker` | `Entity<ColorPickerState>`, `value` writes `#rrggbb` hex, `colors` swatches |
| AlertDialog | `overlays::alert_dialog::AlertDialog` | `Entity`, `open` gates mount, `cancel`/`action` dismiss writes `open:false` + calls |
| Sheet | `overlays::sheet::Sheet` | `Entity`, `open` gates mount, `side`/`size`, `#footer` slot, `on_close` dismiss |
| BottomSheet | `overlays::bottom_sheet::BottomSheet` | `RenderOnce`, `open` gates mount, `size`, `#actions` slot, `on_close` dismiss |
| HoverCard | `overlays::hover_card::HoverCard` | `RenderOnce`, `#trigger` + content children, `position`/`align`/`open_delay`/`close_delay` (ms) |
| Popover | `overlays::popover::Popover` | `RenderOnce`, `#trigger` or `label`, content children via proxy views, `anchor`, `mouse_button` |
| ContextMenu | `overlays::context_menu::ContextMenu` | `RenderOnce`, `open` + `x`/`y` mount, `ContextMenuItem` children, `on close:` |
| PopoverMenu | `overlays::popover_menu::PopoverMenu` | `RenderOnce`, `open` + `x`/`y` mount, `PopoverMenuItem` children, `on close:` |
| CommandPalette | `overlays::command_palette::CommandPalette` | `Entity` (window ctor), `open` gate, `CommandItem` children, `on select:`/`on close:` |
| Toast | `overlays::toast::ToastManager` | `Entity` queue manager, `ToastItem` children reconcile once-only, `position`/`max` |
| Table | `display::table::Table` | `TableColumn`/`TableRow`(`TableCell`) children, `selected` rows |
| StatusBarWidget | `navigation::status_bar::StatusBar` | `Entity`, `StatusItem` children split by `slot`, `height` |
| Form | `components::form::Form` | `Entity<FormState>`, children via proxies, `on submit:` |
| Drawer, DrawerNavigation | `components::drawer_navigation::DrawerNavigation` | `Entity<DrawerState>`, `open` binding sync, `side`/`width`/`show_backdrop`, `on close:` |
| Sidebar | `navigation::sidebar::Sidebar` | `SidebarItem` children, `selected`/`expanded` bindings, `variant`/`position`/widths |
| LineChartAda | `charts::line_chart::LineChart` | `Series` children (`values` indexed), `smooth`, `y_min`/`y_max`, axis/legend toggles |
| AreaChart | `charts::area_chart::AreaChart` | `Series` children, `size`, `mode`, `width`/`height` custom, `fill_opacity` |
| BarChart | `charts::bar_chart::BarChart` | `Bar` children or `labels`+`values` lists, `orientation`, `mode` |
| DonutChart | `charts::donut_chart::DonutChart` | `Segment` children, `inner_radius`, `center_label`/`center_value`, `size`/`size_px` |
| RadarChartAda | `charts::radar_chart::RadarChart` | `axes` list + `Series` children, `grid_levels`, `fill_opacity` |
| Marquee | `components::marquee::Marquee` | `render_content` closure over child proxies, `speed`/`direction`/`gap` |
| AnimatedCounter | `components::animated_counter::AnimatedCounter` | `Entity`, `value` binding, `duration`/`decimal_places`/`prefix`/`suffix` |
| GlassMorphism | `components::glass_morphism::GlassMorphism` | `RenderOnce`, children, `opacity`/`tint`/`intensity`/`noise` |
| TiltCard | `components::tilt_card::TiltCard` | `Entity`, children, `intensity`/`shadow_color` |
| MagneticButton | `components::magnetic_button::MagneticButton` | `Entity`, children, `strength`/`range` |
| TypeWriter | `components::type_writer::TypeWriter` | `Entity`, `text`/`speed` in sig, `cursor`, `on complete:` |
| TextReveal | `components::text_reveal::TextReveal` | `RenderOnce`, `mode`, `stagger`/`duration`, `text_size`, `weight`, `color` |
| AnimatedText | `components::animated_text::AnimatedText` | `RenderOnce`, `animation` enum, `stagger`/`duration`/`text_size`/`color` |
| Spotlight | `components::spotlight::Spotlight` | `Entity`, children, `color`/`size`/`intensity` |
| Meteors | `components::meteors::Meteors` | `Entity`, children, `count`/`speed`/`angle`/`color`/`trail_length` |
| Confetti | `components::confetti::Confetti` | `Entity`, `auto` bursts once at init, `count`/`colors`/`gravity` in sig |
| AnimatedList | `components::animated_list::AnimatedList` | `Entity`, keyed child proxies, `enter_duration`/`exit_duration` in sig |
| AnimatedPresence | `components::animated_presence::AnimatedPresence` | `Entity`, `visible` gate, `enter_duration`/`exit_duration` |
| ResizablePanelGroup, ResizablePanel | `components::resizable` | `Entity<ResizableState>` via `entity_new`, `h_`/`v_resizable` ctors, panel `size`/`min_size`/`max_size`/`visible` |
| Dock | `components::dock::Dock` | `Entity<DockState>`, children are the items, `max_scale`/`item_size`/`gap` |
| ViewRouter | `components::view_router::ViewRouter` | `Entity<ViewRouterState>`, `Route` children, `route` prop drives `replace`, `transition` |
| NavigationMenuWidget | `components::navigation_menu::NavigationMenu` | recursive `NavigationMenuItem` children, `selected`/`expanded`/`orientation`, `on select:`/`on toggle:` |
| FileTree | `navigation::file_tree::FileTree` | recursive `FileNode` children, `selected`/`expanded` paths, `on select:`/`on open:`/`on toggle:` |
| TreeList | `navigation::tree::TreeList` | recursive `TreeNode` children, `selected`/`expanded`/`filter`, `on select:`/`on toggle:`/`on right_click:` |
| DataTable | `display::data_table::DataTable` | `Entity`, `DataColumn`/`DataRow` children — row cells index-match columns |
| SortableList | `components::sortable_list::SortableList` | `Entity`, `items` list renders rows, `direction`, `gap`, `on reorder:` writes `items` back |
| InfiniteScroll | `components::infinite_scroll::InfiniteScroll` | `Entity`, `threshold`, `on load:`, `#loading`/`#end` slot children |
| CropArea | `components::crop_area::CropArea` | `Entity`, `aspect_ratio`, `min_size`, content children |
| DropZone | `components::drag_drop::DropZone` | `variant` Dashed/Solid/Filled, `active`, `min_height`, `on drop:` gets data + label |
| Editor | `components::editor::Editor` | `Entity<EditorState>`, `value`, `language` (file ext), `line_numbers`, `min_lines`/`max_lines`, `show_border`. Plain text on wasm: the tree-sitter stub parses nothing, so no highlighting or folds |

### Item child elements

These exist so composite children pass the schema. Their props
feed the parent widget. Rendered alone, they stack their children.

| Element | Parent | Props |
|---|---|---|
| Tab | Tabs | `label`, `disabled` + children as panel |
| AccordionItem | Accordion | `title`, `open`, `icon` + children as panel |
| StepperItem | Stepper | `label`, `icon`, `description`, `status` |
| BreadcrumbItem | Breadcrumbs | `label`, `icon` |
| FABAction | FloatingActionButton | `label`, `icon`, `on click:` + `#id` |
| SegmentedItem | SegmentedNav | `label`, `id` |
| DropdownItem | Dropdown | `label`, `icon`, `disabled`, `destructive`, `separator`, `on click:` |
| ContextMenuItem | ContextMenu | `label`, `id`, `icon`, `disabled`, `separator`, `divider`, `on click:` |
| PopoverMenuItem | PopoverMenu | `label`, `id`, `icon`, `disabled`, `on click:` |
| CommandItem | CommandPalette | `label`, `id`, `description`, `icon`, `category`, `shortcut`, `on select:` |
| ToastItem | Toast | `title`, `id`, `description`, `variant`, `duration`, `persistent` |
| TableColumn | Table | `label`, `width` |
| TableRow | Table | `cells` list or `TableCell` children, `selected` |
| TableCell | TableRow | `label` |
| StatusItem | StatusBarWidget | `label`, `icon`, `badge`, `tooltip`, `slot` (Left/Center/Right), `variant`, `on click:` |
| SidebarItem | Sidebar | `label`, `value`, `icon`, `badge`, `disabled`, `separator` |
| Series | LineChartAda, AreaChart, RadarChartAda | `label`, `values` list, `color`, `show_points`, `fill_area` |
| Bar | BarChart | `label`, `value`, `color` |
| Segment | DonutChart | `label`, `value`, `color` |
| NavigationMenuItem | NavigationMenuWidget | `label`, `value`, `icon`, `disabled`, nested children |
| Route | ViewRouter | `id` or `#id`, children are the view |
| FileNode | FileTree | `path`, `label`, `directory`, `size`, `hidden`, `lazy` + nested children |
| TreeNode | TreeList | `label`, `value`, `icon`, `disabled` + nested children |
| DataColumn | DataTable | `label`, `id`, `width`, `sortable`, `resizable` |
| DataRow | DataTable | `cells` list |

### Icon loading

adabraka ships no icon files. `Icon::new("name")` resolves through the
app `AssetSource`. The adapter calls `set_icon_base_path("icons")` so
named icons hit the staged `icons/*.svg` set on both targets.

## Declared, not implemented

Grouped by what the port needs.

### Overlays — done

All nine overlay arms landed. Their `inset_0` layers span the parent
container — put overlay elements at doc root so they cover the window.
`ContextMenu`/`PopoverMenu` mount declaratively (`open` + `x`/`y`) —
right-click position wiring stays upstream-side for now.

### Navigation and composite containers

Larger widgets. Port them per part when a demo needs them.

| Element | Blocker |
|---|---|

### Charts — done

All five chart arms landed. `Series` item children feed `LineChartAda`,
`AreaChart` and `RadarChartAda`. `Bar` and `Segment` items feed `BarChart`
and `DonutChart`. `BarChart` also accepts `labels` + `values` lists.


### Animation and effect primitives

These drive their own update loops. They need a canvas-frame tick or an
`Entity` timer, then verification that the effect animates on wasm.

| Element | Blocker |
|---|---|
| Confetti | particle driver |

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

1. Confirm the catalog entry exists. Declare the props the arm reads —
   the schema only allows declared props, `children`, `style`, `tooltip`
   and `on <event>` keys. Mirror the gpui-kit `canvas:` analogue's prop
   names where the upstream builder maps cleanly.
2. Add the match arm in `crates/forge-lib-adabraka/src/lib.rs`. Stateful
   widgets copy the `Input`/`Select` pattern: cached `Entity`, live
   binding cell, subscription that writes state and fires hooks. Item
   children get their own catalog element and a stack arm.
3. Extend the demo doc or add one, then confirm it on the canvas with a
   screenshot. Named children (`Text#expanded`) select the slot a
   composite reads them into.
4. If the widget is wasm-limited, note it here and in the catalog
   `summary`.
