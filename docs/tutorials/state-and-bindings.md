# Drive the app with several state variables

The Inkpad document from the [previous tutorial](markdown-app.md) has two
state variables. Two isn't a state model though — so let's give it a real
one: a draft name, a view mode, and a preferences group. Widgets will own
those variables through bindings.

By the end you'll know every `state:` type, the difference between `$`
and `bind $`, and how bindings reach `style:` entries.

![Inkpad with bound controls — draft name, font size, autosave and view tabs](../assets/tutorials/state-and-bindings.png)

## What you'll need

- The Inkpad project from [build a markdown app](markdown-app.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: Declare the variables

Extend the `state:` block:

```yaml
state:
  file: string          # path of the selected note
  doc: multiline        # markdown source of the note
  draft: string         # file name for a new note
  view: number          # 0 write, 1 preview, 2 split
  prefs.font_size: enum(sm | base | lg)
  prefs.autosave: bool
```

A dotted path declares a nested variable. `prefs.font_size` creates the
`prefs` object with a `font_size` key. The type sets both the seed value
and the editor `forge.Vars` picks for it:

| Type | Seeds to | Widget in `forge.Vars` |
|---|---|---|
| `string` | `""` | `Input` |
| `multiline` | `""` | `Textarea` |
| `number` | `0` | `NumberInput` |
| `bool` | `false` | `Checkbox` |
| `list` | `[]` | JSON `Textarea` |
| `object` | `{}` | JSON `Textarea` |
| `enum(a | b | c)` | first variant | `Select` |
| `color` | `"#000000"` | hex `Input` |

Seeding only fills absent or null paths. Live values survive a reload.

## Step 2: Two-way bind a name field

Add a draft-name `Input` to the title bar. Put it after the `Label`:

```yaml
            - Label: Inkpad
              style: {weight: semibold}
            - Input#draft-name:
              value: bind $draft
              placeholder: untitled.md
              style: {width: 180px}
```

`bind $draft` makes the `Input` read and write the variable. Run
`forge preview` and type a name. Then show it in the status bar:

```yaml
    - StatusBar:
      children:
        - Text: "{$draft} — {$file}"
```

`{$draft}` reads the variable into text. Typing in the `Input` updates
the status bar live. `bind` is the write path. `{$path}` and `$path` are
the read paths.

## Step 3: Bind an enum to a Select

Add a font-size picker and an autosave switch to the title bar:

```yaml
            - Select#font-size:
              options: [sm, base, lg]
              value: bind $prefs.font_size
            - Switch#autosave:
              checked: bind $prefs.autosave
              tooltip: autosave
```

`Select` shows the enum variants. `Switch` binds the bool. Neither needs
a hook — the widgets just own the variables.

## Step 4: Bind a style entry

Read `prefs.font_size` in the editor's `style:`:

```yaml
            - Editor#editor:
              language: markdown
              value: bind $doc
              placeholder: "# title\n\nwrite markdown…"
              style:
                grow: true
                min-height: 0
                size: $prefs.font_size
```

`size: $prefs.font_size` is a one-way binding inside `style:`. Pick `lg`
in the `Select` and the editor's text grows. Two-way `bind` is forbidden
in `style:` — styles never write back, and that's deliberate.

## Step 5: Add the view-mode variable

Add a segmented `Tabs` control to the title bar. It selects the middle
pane's mode:

```yaml
            - Tabs#view-mode:
              variant: Segmented
              selected: bind $view
              children:
                - Tab: Write
                - Tab: Preview
                - Tab: Split
```

`selected: bind $view` stores the tab index in `$view`. Clicking the tabs
already works — the variable flips between 0, 1, and 2. The panes don't
react yet. Showing and hiding them is the job of `if:`/`match:`, covered
in the [conditionals tutorial](conditionals.md).

## Step 6: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

Type a draft name, flip the font size, switch tabs. Every control writes
its variable. The status bar proves it.

## What you built

The app now carries seven declared variables of five different types:

- `$`/`{$path}` reads a variable. `bind $path` makes a widget read and
  write it.
- `enum(a | b)` types a `Select`. `bool` types a `Switch`. `number` types
  a tab index.
- `style:` entries accept one-way bindings. `bind` stays prop-only.

Next: [import libraries](library-imports.md) — pull elements from two
component libraries beside the base catalog.

Reference: [`state:` and `forge.Vars`](../reference/state-inspector.md),
[values and bindings](../reference/forge-yaml.md#values).
