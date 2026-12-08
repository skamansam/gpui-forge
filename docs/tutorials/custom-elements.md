# Build custom chrome around `forge.*` elements

Inkpad already uses one `forge.*` element: `forge.Files`. Those elements
are the runtime's built-in **custom widgets** — pieces that do what the
document language can't, and publish the rest as bound props. Now you'll
drive `forge.Icons` the way Forge Studio does: bare grid, bound outputs,
and your own `children:` cell template.

By the end you'll know the custom-widget contract and where real
custom elements come from.

![The icon drawer — a search box, a `forge.Icons` grid and a selected-icon readout](../assets/tutorials/custom-elements.png)

## What you'll need

- The Inkpad project from [named areas](named-areas.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: The contract

A `forge.*` element talks to a document three ways:

- **In-props parameterize** — `set:`, `query:`, `selected:` take static
  values or `bind` targets.
- **Out-props publish** — `categories:`, `meta:`, `status:` write derived
  data back into state.
- **`children:` template** — the element renders it once per item it
  owns, with the item pushed as `$item`.

**Rule #1 for the built-ins: bind, don't build.** The widget keeps only
the parts documents can't express — virtualization, file scanning, icon
probing. Your document owns the chrome around it and the template inside
it.

## Step 2: Add an icon picker panel

Notes need icons. Give Inkpad an icon drawer. Declare the variables:

```yaml
state:
  # …the earlier declarations…
  icon: string            # picked icon name
  icon_q: string          # icon search text
  icon_cats: list         # published category list
  icon_meta: object       # published set info
```

Then add the drawer as a fourth area inside the sidebar `VStack`:

```yaml
                - Separator:
                - Label: Note icon
                  style: {size: sm, color: $theme.muted_foreground}
                - forge.Icons#icon-picker:
                  bare: true
                  query: bind $icon_q
                  selected: bind $icon
                  categories: bind $icon_cats
                  meta: bind $icon_meta
                  on select: pick_icon($item.name)
                  style: {height: 220px}
```

`bare: true` drops the built-in chrome — your bound in-props own the
pickers now, and the out-props publish whatever the grid discovers.

## Step 3: Build your own chrome

The out-props feed ordinary elements. Show the search box and the set
info yourself:

```yaml
                - Input#icon-search:
                  value: bind $icon_q
                  placeholder: "search icons…"
                - Text: "{$icon_meta.line1}"
                  if: $icon_meta.line1
                  style: {size: xs, color: $theme.muted_foreground}
                - HStack:
                  style: {gap: 8px, align: center}
                  children:
                    - Text: "Selected:"
                      style: {size: xs}
                    - Icon: $icon
                      if: $icon
                    - Text: "{$icon}"
                      style: {size: xs}
```

`$icon_cats` is there for a `Select` — the
[loops tutorial](loops.md) pattern covers rendering it with `for:`.
`$icon_meta` carries `{set, title, license, line1, line2}`. `$icon_q` is
two-way — your `Input` and the grid share the same text.

## Step 4: Template the cells

`children:` on `forge.Icons` replaces what goes inside each grid cell.
The runtime keeps the frame — sizing, selection highlight, click. Your
template paints the contents, once per icon, with `$item` =
`{name, set, selected, downloaded}`:

```yaml
                - forge.Icons#icon-picker:
                  bare: true
                  query: bind $icon_q
                  selected: bind $icon
                  categories: bind $icon_cats
                  meta: bind $icon_meta
                  children:
                    - Icon: $item.name
                      set: $item.set
                    - Text: "{$item.name}"
                      style: {size: xs}
```

Scope vars resolve in props (`name: $item.name`), interpolate in text
(`"{$item.name}"`), and bake into event args
(`on click: my_hook($item.name)`).

## Step 5: The other built-ins

`forge.Files` in the sidebar follows the same contract — `root:` and
`filter:` parameterize, `selected:` publishes, `on select:` fires. Three
more exist for documents that host a `forge.Preview`:

- `forge.Vars` — the state inspector for a previewed document.
- `forge.Inspector` + `forge.InspectorField` — the property table. Studio
  builds its inspector UI from `items`/`styles` out-props plus `for:`.
- `forge.Outline` — the node tree of a previewed document.

They need `of: <preview-id>` pointing at a `forge.Preview` element, so
they belong in editor-style documents — not in Inkpad.

## Step 6: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

The sidebar gains a working icon browser with your chrome and your cell
template. `pick_icon` is still a hook — the capstone wires it.

## What you built

- `forge.*` elements are runtime custom widgets. In-props take bound
  inputs, out-props publish derived state, `children:` templates render
  inside the element's scope.
- The document owns chrome. The widget keeps what the language cannot
  express — virtualization, probing, scanning.
- A real new element is a Rust adapter: implement `ForgeLibrary`,
  register it, import it with `use:`. See
  [writing an adapter](../how-to/adapters.md).

Next: [capstone](capstone.md) — pull every feature into one app and wire
the hooks in Rust.

Reference: [`forge.*` elements](../reference/forge-elements.md).
