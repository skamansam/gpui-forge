# Switch the UI with `if:`, `else:`, `match:` and `with:`

The [state tutorial](state-and-bindings.md) added a `$view` variable and
three tabs. The tabs flip the variable but nothing reacts — a switch that
doesn't switch anything. Now you'll wire the panes to it, add an empty
state, and scope one value with `with:`.

By the end you'll know every conditional form: `if:`/`is:`/`not:`/
`else:` chains, `match:`/`case` switching, and `with:` aliasing.

![Inkpad's empty state — the `if:`/`else:` branch shows when no note is open](../assets/tutorials/conditionals.png)

## What you'll need

- The Inkpad project from [loops](loops.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: Show and hide panels with `if:`/`not:`

The view tabs mean: `0` write only, `1` preview only, `2` split. Make
each panel conditional on `$view`:

```yaml
        - ResizablePanel:
          min-size: 280
          if: $view
          not: 1
          children:
            - VStack:
              # …callout + Editor…
        - ResizablePanel:
          min-size: 280
          if: $view
          not: 0
          children:
            - VStack:
              # …preview + scratchpad…
```

`if: $view` carries the operand. `not: 1` hides the editor panel in
preview mode. `not: 0` hides the preview panel in write mode. `is: v`
compares for equality instead of `not:`. Run `forge preview` and switch
tabs — the middle of the window now follows `$view`.

`if:` also works on its own as a control block. This form renders a
whole subtree conditionally, with an `else:` branch:

```yaml
    - if: $file
      children:
        - Text: "Editing {$file}"
      else:
        - Text: "Pick a note"
```

## Step 2: Chain `else → if` for more cases

`else:` may hold another `if:` block. That's the `elsif` shape:

```yaml
    - if: $prefs.autosave
      is: true
      children:
        - Text: "autosave on"
      else:
        - if: $draft
          children:
            - Text: "draft: {$draft}"
          else:
            - Text: "no draft"
```

Only one control key fits a node. Nest blocks to combine conditions.

## Step 3: Switch with `match:`/`case:`

`if:` chains get ugly fast when one value has several cases. `match:`
switches on a binding with `case <value>:` arms. Replace the status bar's
mode tag:

```yaml
    - StatusBar:
      children:
        - Text: "{$draft} — {$file}"
        - match: $view
          case 0:
            - Tag: write
              outline: true
          case 1:
            - Tag: preview
              outline: true
          else:
            - Tag: split
              outline: true
```

`match:` takes `case:`/`else:` arms, not `children:`. Case operands are
value literals — `case 0:`, `case gpui:`, `case 'a b':` — compared for
value equality against the resolved source. `else:` covers no-match.
Unlike `if:`/`for:`, `match:` can't modify an element. It's always a
block.

## Step 4: Scope one value with `with:`

`with:` binds one value to a name for a subtree. Use it to show the most
recent note without repeating the path:

```yaml
                - Label: Recent
                  style: {size: sm, color: $theme.muted_foreground}
                - with: $app.recent[0]
                  as: last
                  children:
                    - Text: "Last opened: {$last}"
                      if: $last
```

`$last` is a scope var — it behaves like the `each:` variable in `for:`.
It shadows state paths and stays read-only. `[0]` indexes into the list.

## Step 5: Add an empty state for the editor

Show a placeholder while `$file` is empty. Wrap the editor panel's
content:

```yaml
            - VStack:
              style: {grow: true, min-height: 0}
              children:
                - if: $file
                  not: ''
                  children:
                    - Editor#editor:
                      # …as before…
                  else:
                    - Empty: "No note open"
                      description: "Pick a markdown file in the browser."
                      icon: file-text
```

`not: ''` tests the string is non-empty. The `Empty` branch covers the
greeting the `ely.Callout` banner handled before — remove the banner or
keep it above the `if:` block. `Empty` is the catalog's empty-state
element.

## Step 6: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

The tabs now switch panes. The status bar shows the mode. The editor
column greets you with an empty state until you pick a file.

## What you built

- `if:`/`is:`/`not:`/`else:` render conditionally — as a block or as an
  element modifier.
- `else → if` chains form `elsif`. `match:`/`case`/`else:` switches on
  one value.
- `with:`/`as:` scopes a single value under a name.
- Conditions take one-way `$path` bindings. `bind` has no meaning in a
  control key.

Next: [named areas](named-areas.md) — split the growing document into
named fragments and a dialog.

Reference: [control flow](../reference/forge-yaml.md#control-flow).
