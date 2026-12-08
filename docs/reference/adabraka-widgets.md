# adabraka widget reference

The `adabraka.*` element set the `forge-lib-adabraka` adapter renders on
the gpui-kit base. A document pulls the set in through `use:` and keeps
`base: gpui-kit`:

```yaml
use:
  adabraka: adabraka
```

The catalog (`catalogs/adabraka.catalog.yaml`) declares 92 elements. The
adapter implements 87 of them plus twenty-five item child elements. The rest
render a placeholder — honest, not silently broken. The
[coverage tracker](../notes/adabraka-coverage.md) records what lands next.
The generated [components.md](components.md) page lists the full declared
surface.

The native `base: adabraka` host renders the same widgets out of process
through the Studio host bridge.

## Interaction model

Bound props make a widget two-way. The widget writes user edits into the
bound `state:` variable. A literal value or a changed bound value pushes
into the widget on the next render when it differs.

| Prop pattern | Input contract |
| --- | --- |
| `value: $x` | `Input`, `Textarea`, `InlineEdit`, `Combobox`, `SearchInput` write strings. `Slider`/`RangeSlider` write numbers or a two-element list. `Rating` writes a number. `Select` writes the picked label |
| `checked: $b` | `Checkbox`, `Switch`, `Toggle` write booleans |
| `selected: $i` | `Radio`, `RadioGroup`, `Tabs`, `SegmentedNav`, `Stepper` write a zero-based index |
| `tags: $t` | `TagInput` writes the string list |
| `hotkey: $s` | `HotkeyInput` writes a `ctrl+shift+k` style string |
| `value: $s` on pickers | `Calendar`/`DatePicker` write ISO `yyyy-mm-dd` strings. `ColorPicker` writes `#rrggbb` hex |
| `page: $i` | `Pagination` writes the one-based page |
| `expanded: $b` | `Accordion`/`ExpandableCard` expansion state, per item or per card |
| `open: $b` | `AlertDialog`, `Sheet`, `BottomSheet`, `ContextMenu`, `PopoverMenu`, `CommandPalette` mount while truthy. Dismiss writes `false` back |
| `on change:` / `on select:` / `on click:` / `on blur:` | Fires the named `call:` handler. `on change:` does not fire for programmatic `value:` pushes |
| `on click:` on `DropdownItem` / `FABAction` | Fires per item |
| `on close:` / `on cancel:` / `on action:` | Overlay dismissal hooks — fire after the `open:` write-back |

## Composite children

Two child shapes build composite widgets.

Item elements act as typed children with their own props:

| Item | Parent | Key props |
| --- | --- | --- |
| `Tab` | `Tabs` | `label`, `icon` |
| `SegmentedItem` | `SegmentedNav` | `label`, `id` |
| `AccordionItem` | `Accordion` | `label`, children |
| `StepperItem` | `Stepper` | `label` |
| `BreadcrumbItem` | `Breadcrumbs` | `label`, `href` |
| `DropdownItem` | `Dropdown` | `label`, `icon`, `disabled`, `destructive`, `separator`, `on click:` |
| `FABAction` | `FloatingActionButton` | `icon`, `label`, `on click:` |
| `ContextMenuItem` | `ContextMenu` | `label`, `icon`, `disabled`, `separator`, `on click:` |
| `PopoverMenuItem` | `PopoverMenu` | `label`, `icon`, `disabled`, `on click:` |
| `CommandItem` | `CommandPalette` | `label`, `description`, `icon`, `category`, `shortcut`, `on select:` |
| `ToastItem` | `Toast` | `title`, `description`, `variant`, `duration` (ms), `persistent` |
| `TableColumn` | `Table` | `label`, `width` |
| `TableRow` | `Table` | `cells` list or `TableCell` children, `selected` |
| `TableCell` | `TableRow` | `label` |
| `StatusItem` | `StatusBarWidget` | `label`, `icon`, `badge`, `tooltip`, `slot` (Left/Center/Right), `variant`, `on click:` |
| `SidebarItem` | `Sidebar` | `label`, `value`, `icon`, `badge`, `disabled`, `separator` |
| `Series` | `LineChartAda`, `AreaChart`, `RadarChartAda` | `label`, `values`, `color`, `show_points`, `fill_area` |
| `Bar` | `BarChart` | `label`, `value`, `color` |
| `Segment` | `DonutChart` | `label`, `value`, `color` |
| `NavigationMenuItem` | `NavigationMenuWidget` | `label`, `value`, `icon`, `disabled` + nested items |
| `Route` | `ViewRouter` | `id` or `#id` + children as the view |
| `FileNode` | `FileTree` | `path`, `label`, `directory`, `size`, `hidden`, `lazy` + nested nodes |
| `TreeNode` | `TreeList` | `label`, `value`, `icon`, `disabled` + nested nodes |
| `DataColumn` | `DataTable` | `label`, `id`, `width`, `sortable`, `resizable` |
| `DataRow` | `DataTable` | `cells` list |

Named slots (`#name`) carry content the parent places itself. A child
element named `#trigger` becomes the `Dropdown` trigger instead of the
`label` prop. `#expanded` and `#id` name slot content on containers.

## Layout

| Element | Key props |
| --- | --- |
| `VStack`, `HStack` | children |
| `Card` | children |
| `Separator` | `label`, `orientation`, `decorative` |

`Center`, `Container`, `Space` and `Divider` are adapter arms that cover
layout helpers the catalog does not name.

## Display

| Element | Key props |
| --- | --- |
| `Text` | `text` |
| `Badge` | `text`, `variant` |
| `Avatar` | `name`, `src`, `fallback` |
| `AvatarGroup` | `limit` |
| `KBD` | `keys`, `size` |
| `CopyButton` | `text` |
| `Skeleton` | `variant`, `secondary` |

## Input

| Element | Key props |
| --- | --- |
| `Button` | `label`, `variant`, `size`, `disabled` |
| `Checkbox` | `label`, `checked` |
| `Select` | `options`, `value`, `placeholder` |
| `Radio` | `label`, `selected`, `disabled` |
| `Slider` | `value`, `min`, `max`, `step`, `size`, `vertical`, `show_value`, `disabled` |
| `RangeSlider` | `value`, `min`, `max`, `step`, `size`, `vertical`, `show_values`, `disabled` |
| `NumberInputField` | `value`, `min`, `max`, `step`, `precision`, `placeholder`, `size`, `appearance`, `disabled` |
| `SearchInput` | `value`, `placeholder` |
| `HotkeyInput` | `hotkey`, `placeholder`, `disabled` |
| `TagInput` | `tags`, `placeholder`, `max_tags`, `disabled` |
| `Switch`, `Toggle` | `checked`, `disabled`, label text |
| `DropZone` | `variant`, `active`, `min_height` + children, `on drop:` |
| `CropArea` | `aspect_ratio`, `min_size` + children |

## Components

| Element | Key props |
| --- | --- |
| `Accordion` | `multiple`, `bordered`, `disabled` + `AccordionItem` children |
| `Breadcrumbs` | `BreadcrumbItem` children |
| `Calendar` | `value` ISO date, `month` selects the visible month |
| `ColorPicker` | `value` hex, `alpha`, `colors` swatch list, `disabled` |
| `Combobox` | `options`, `value`, `placeholder`, `multiple`, `clearable`, `disabled` |
| `DatePicker` | `value` ISO date, `placeholder`, `format`, `min`, `max`, `mode`, `disabled`, `clearable`, `today` |
| `Drawer` | `open`, `side`, `width`, `show_backdrop`, `duration` + children, `on close:` |
| `Dropdown` | `label` or a `#trigger` child, `align`, `min_width` + `DropdownItem` children |
| `ExpandableCard` | `expanded` |
| `Form` | children + `on submit:` |
| `InfiniteScroll` | `threshold` + children, `#loading`/`#end` slots, `on load:` |
| `Editor` | `value`, `language` (file ext), `line_numbers`, `min_lines`, `max_lines`, `show_border`. Plain text on wasm |
| `FloatingActionButton` | `icon`, `size` + `FABAction` children |
| `Gauge` | `label`, `value`, `size` |
| `InlineEdit` | `value`, `placeholder`, `disabled`, `trigger` |
| `Pagination` | `page`, `total`, `visible`, `compact` |
| `RadioGroup` | `selected`, `layout`, `disabled` |
| `Rating` | `value`, `max`, `size`, `half`, `readonly`, `disabled` |
| `SegmentedNav` | `selected`, `size`, `duration` + `SegmentedItem` children |
| `Sidebar` | `selected`, `expanded`, `variant`, `position`, `expanded_width`, `collapsed_width`, `show_toggle` + `SidebarItem` children |
| `Stepper` | `selected`, `layout`, `linear`, `clickable` + `StepperItem` children |
| `Table` | `TableColumn` + `TableRow` children |
| `DataTable` | `DataColumn` + `DataRow` children — column order binds cells |
| `SortableList` | `items`, `direction`, `gap` + `on reorder:` |
| `FileTree` | `selected`, `expanded`, `show_hidden`, `show_sizes` + `FileNode` children |
| `TreeList` | `selected`, `expanded`, `filter`, `auto_expand`, `highlight` + `TreeNode` children |
| `ResizablePanelGroup` | `axis` + `ResizablePanel` children |
| `ResizablePanel` | `size`, `min_size`, `max_size`, `visible` + children |
| `Tabs` | `selected`, `variant` + `Tab` children |
| `Textarea` | `value`, `placeholder`, `variant`, `rows`, `min_rows`, `max_rows`, `auto_grow`, `resizable`, `disabled`, `error` |

## Navigation

| Element | Key props |
| --- | --- |
| `DrawerNavigation` | `open`, `side`, `width`, `show_backdrop`, `duration` + children, `on close:` |
| `StatusBarWidget` | `height` + `StatusItem` children |
| `Dock` | `max_scale`, `item_size`, `gap` + children as dock items |
| `NavigationMenuWidget` | `selected`, `expanded`, `orientation` + `NavigationMenuItem` children |
| `ViewRouter` | `route`, `transition` + `Route` children |

## Charts

| Element | Key props |
| --- | --- |
| `LineChartAda` | `smooth`, `show_grid`, `show_x_axis`, `show_y_axis`, `show_legend`, `y_min`, `y_max`, `x_labels` + `Series` children |
| `AreaChart` | `size`, `width`, `height`, `mode`, `fill_opacity`, `y_label_count` + `Series` children |
| `BarChart` | `orientation`, `mode`, `show_values`, `show_grid`, `show_legend` + `Bar` children or `labels` + `values` lists |
| `DonutChart` | `inner_radius`, `center_label`, `center_value`, `size`, `size_px`, `show_legend`, `show_percentages` + `Segment` children |
| `RadarChartAda` | `axes` list, `size`, `show_grid`, `show_legend`, `grid_levels`, `fill_opacity` + `Series` children |

## Motion

| Element | Key props |
| --- | --- |
| `AnimatedCounter` | `value`, `duration` (ms), `decimal_places`, `prefix`, `suffix` |
| `Marquee` | `speed`, `direction`, `pause_on_hover`, `gap`, `content_width` + children |
| `TiltCard` | `intensity`, `shadow_color` + children |
| `MagneticButton` | `strength`, `range` + children (a `Button` inside carries `on click:`) |
| `GlassMorphism` | `opacity`, `tint`, `border`, `intensity`, `noise` + children |
| `TypeWriter` | `text`, `speed` (ms), `cursor`, `cursor_char` + `on complete:` |
| `TextReveal` | `text`, `mode`, `stagger`, `duration`, `text_size`, `weight`, `color` |
| `AnimatedText` | `text`, `animation`, `stagger`, `duration`, `text_size`, `weight`, `color` |
| `Spotlight` | `color`, `size`, `intensity` + children |
| `Meteors` | `count`, `speed`, `angle`, `color`, `trail_length` + children |
| `Confetti` | `auto`, `count`, `colors`, `gravity` |
| `AnimatedList` | `enter_duration`, `exit_duration` + children |
| `AnimatedPresence` | `visible`, `enter_duration`, `exit_duration` + children |

## Feedback and windows

| Element | Key props |
| --- | --- |
| `Progress` | `value` |
| `Alert` | `text`, `title`, `variant` |
| `Spinner` | `label`, `size`, `variant` |
| `Dialog` | `title` |
| `AlertDialog` | `open`, `title`, `description`, `cancel`, `action`, `destructive` + `on cancel:`/`on action:` |
| `Sheet` | `open`, `title`, `side`, `size`, `close_on_backdrop`, `hide_close` + children, `#footer` child |
| `BottomSheet` | `open`, `title`, `size`, `close_on_backdrop` + children, `#actions` child |
| `HoverCard` | `#trigger` child + content children, `position`, `align`, `open_delay`, `close_delay` (ms) |
| `Popover` | `label` or `#trigger` child + content children, `anchor`, `mouse_button` |
| `ContextMenu` | `open`, `x`, `y` + `ContextMenuItem` children, `on close:` |
| `PopoverMenu` | `open`, `x`, `y` + `PopoverMenuItem` children, `on close:` |
| `CommandPalette` | `open` + `CommandItem` children, `on select:`/`on close:` |
| `Toast` | `position`, `max` + `ToastItem` children — each fires once when it appears |

Overlay elements mount an `absolute inset-0` layer inside their parent.
Put them at doc root so the backdrop covers the window.

## Named icons

`icon:` props take names from the app's staged `icons/` set. The adapter
points its icon base path at that directory on both targets.
