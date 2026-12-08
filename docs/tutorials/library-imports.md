# Import elements from component libraries

So far Inkpad only knows `gpui-kit` elements and the `forge.*` built-ins.
Now you'll import two adapter libraries: `ely` for feedback widgets and
`math` for rendered LaTeX. The notes app gains a welcome callout and a
formula scratchpad.

By the end you'll know how `use:` imports work, what an alias does, and
how Forge checks library compatibility.

![Inkpad with an ely callout, an ely badge and a rendered LaTeX formula](../assets/tutorials/library-imports.png)

## What you'll need

- The Inkpad project from [state and bindings](state-and-bindings.md).
- `forge` on your PATH, or `cargo run -p forge-cli --` in the checkout.

## Step 1: Declare the imports

Add two entries to the `use:` block:

```yaml
use:
  forge: forge
  ely: ely-core ^0.2
  math: ratex-gpui
```

Each entry maps an alias to a library id plus an optional version
requirement. `ely` is the namespace your elements use. `ely-core` is the
catalog's library id. `^0.2` is the semver requirement `forge build`
turns into a Cargo dependency line.

Import aliases must be unique. They must not shadow the base namespace
(`kit.`). A library only imports when its catalog lists your document's
`base:` under `bases:` — `ely-core` and `ratex-gpui` both support
`gpui-kit`.

## Step 2: Check the imports resolve

```sh
forge check app.forge.yaml
forge license app.forge.yaml
```

`forge check` now covers `ely.*` and `math.*` elements against the two
imported catalogs. `forge license` reports the licenses of the base and
every imported library — `ely-core` is MIT, `ratex-gpui` is MIT.

## Step 3: Add an ely callout

Put a welcome banner at the top of the editor panel. Replace the editor
panel's children:

```yaml
        - ResizablePanel:
          min-size: 280
          children:
            - VStack:
              style: {grow: true, min-height: 0}
              children:
                - ely.Callout: "Pick a note on the left, or start a new draft."
                  severity: Info
                - Editor#editor:
                  language: markdown
                  value: bind $doc
                  placeholder: "# title\n\nwrite markdown…"
                  style:
                    grow: true
                    min-height: 0
                    size: $prefs.font_size
```

`ely.Callout` is a `severity`-styled banner. The `ely.` prefix on the
element key routes the node through the import alias — drop the `use:`
line and the checker flags `ely.Callout` as an unknown element.

Add a small badge to the title bar too, after the `Label`:

```yaml
            - ely.Badge: notes
```

## Step 4: Add the formula scratchpad

Markdown notes often hold math — formulae, homework, whatever you're
working through. `math.Tex` renders LaTeX source to an image. Declare a
variable for it:

```yaml
state:
  # …the earlier declarations…
  formula: string       # LaTeX source for the scratchpad
```

Then add a scratchpad block at the bottom of the preview panel:

```yaml
        - ResizablePanel:
          min-size: 280
          children:
            - VStack:
              style: {grow: true, min-height: 0, padding: 16px, gap: 12px}
              children:
                - Scrollable:
                  style: {grow: true, min-height: 0}
                  children:
                    - TextView#preview:
                      text: "{$doc}"
                      format: markdown
                - Separator:
                - Label: Formula scratchpad
                  style: {size: sm, color: $theme.muted_foreground}
                - Input#formula:
                  value: bind $formula
                  placeholder: "x^2 + y^2 = z^2"
                - math.Tex:
                  src: $formula
                  size: 20
                  color: "#d8dee9"
```

`math.Tex` takes `src:` — a one-way binding to `$formula`. Type LaTeX in
the `Input` and the formula renders under it.

## Step 5: Check and preview

```sh
forge check app.forge.yaml
forge preview app.forge.yaml
```

The app now draws elements from three catalogs: `gpui-kit` base elements,
`forge.*` built-ins, and the two imported libraries.

## What you built

- `use: alias: library-id version-req` imports a catalog under a
  namespace. Elements address it as `alias.Element`.
- Validation covers imports. Unknown aliases, incompatible bases and bad
  props all fail `forge check`.
- `forge license` audits the base plus every imported library.
- `forge.toml`'s `[libraries]` section pins versions for the generated
  app's `Cargo.toml`. `use:` is what the document itself declares.

Next: [loops](loops.md) — repeat a block for every item in a list with
`for:`.

Reference: [Forge YAML imports](../reference/forge-yaml.md#top-level-keys),
[adapters](../how-to/adapters.md),
[supported components](../reference/components.md).
