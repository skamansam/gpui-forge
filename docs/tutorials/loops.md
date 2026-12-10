# Loop over lists with `for:`

Inkpad's sidebar shows files, but the app has no memory of what you
opened. Let's fix that. You'll add a **Recent** section that repeats one
row per item in a state list, plus a tag strip that loops over a literal
list.

By the end you'll know `for:` in both its forms — a control block and
an element modifier — and its sub-keys `each:`, `index:`, `key:` and
`else:`.

![Inkpad's Recent list — one row per item in $app.recent, plus a tag strip](../assets/tutorials/loops.png)

## What you'll need

- The Inkpad project from [library imports](library-imports.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: Declare the list

```yaml
state:
  # …the earlier declarations…
  app.recent: list      # paths of recently opened notes
```

A `list` variable seeds to `[]`. The host app or a hook pushes entries —
the [capstone](capstone.md) records each opened file here.

## Step 2: Loop a block per item

Add a **Recent** section under the file browser, inside the sidebar
panel:

```yaml
        - ResizablePanel:
          size: 240
          min-size: 160
          children:
            - VStack:
              style: {grow: true, min-height: 0, padding: 8px, gap: 8px}
              children:
                - forge.Files#notes:
                  root: .
                  filter: ["*.md"]
                  search: true
                  selected: bind $file
                  style: {grow: true, min-height: 0}
                - Separator:
                - Label: Recent
                  style: {size: sm, color: $theme.muted_foreground}
                - for: $app.recent
                  each: f
                  key: f
                  children:
                    - Button: "{$f}"
                      variant: Ghost
                      size: Small
                      on click: open_recent($f)
                  else:
                    - Text: "No recent files yet"
                      style: {size: sm, color: $theme.muted_foreground}
```

This is the **control-block** form. `for:` is the node's own key. Its
`children:` template renders once per item in `$app.recent`:

- `each: f` names the item variable. `$f` binds the item inside the
  block.
- `key: f` identifies each row by the item itself. Forge keeps render
  state stable when the list reorders.
- `else:` renders when the list is empty — which is the state you see in
  `forge preview`, since nothing writes `app.recent` yet.
- `index: i` (not shown) names a second variable for the row number.

`on click: open_recent($f)` bakes the scoped variable into the hook's
argument. Each row calls the hook with its own item.

## Step 3: Loop an element directly

An element can carry `for:` as a **modifier**. The element itself
repeats. Add a tag strip to the title bar:

```yaml
            - Tag: "{$t}"
              for: [draft, review, done]
              each: t
              outline: true
```

`for:` also accepts a literal list — this renders three `Tag`s without
any state variable. Reach for the modifier form when the template is a
single element — it's the shorter spelling.

## Step 4: Virtualize long lists

A `List` whose *single* child is a `for:` block renders one virtualized
row per item instead of one row holding the whole expansion. Use it when
the list can grow:

```yaml
                - List#recent-list:
                  selected: bind $app.recent_sel
                  style: {grow: true, min-height: 0}
                  children:
                    - for: $app.recent
                      each: f
                      key: f
                      children:
                        - Text: "{$f}"
                      else:
                        - Text: "No recent files yet"
```

Declare `app.recent_sel: number` alongside `app.recent`. `List` owns
scrolling and virtualization. The `for:` block owns the row template.
`each:`/`index:`/`key:`/`else:` work exactly as they do inline.

## Step 5: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

The Recent section shows its `else:` branch, the tag strip shows three
tags. Nothing writes `app.recent` yet, so to see real rows open the
document in [Studio](../explanation/studio.md) or the playground and edit
`app.recent` in the state inspector. The capstone appends each opened
file through a hook.

## What you built

- `for:` repeats a template per list item, as a block or an element
  modifier.
- `each:`/`index:` name the scoped variables. `key:` stabilizes rows.
  `else:` covers the empty list.
- Scope vars (`$f`, `$i`) shadow state paths inside their block and stay
  read-only. `bind $f` cannot write back to the list.
- `List` + `for:` virtualizes. One control key per node — nest blocks for
  `for` inside `if`.

Next: [conditionals](conditionals.md) — show, hide and switch UI with
`if:`, `else:`, `match:` and `with:`.

Reference: [control flow](../reference/forge-yaml.md#control-flow),
[document model `Control`](../reference/document-model.md#types).
