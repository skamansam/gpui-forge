# Validating `.forge.yaml` documents

Forge validates documents two ways — live inside Forge Studio's editor,
and in any YAML-capable editor via the JSON Schema.

## In Forge Studio

Studio runs `forge check` on every edit:

- **Squiggles** — the Source editor underlines every problem the checker
  reports. Each diagnostic carries a `line:col`, and the marker runs to end-of-line
  and hovering a squiggle shows the message plus its hint. The markers
  live in `studio.markers` as `{line, col, message, hint?}` maps, fed to
  `Editor#source`'s `diagnostics:` prop.
- **Problems panel** — below the editor, `Problems` lists every
  diagnostic `check::check` finds (unknown elements, missing props,
  `forge.*` intrinsic errors, base-namespace mismatches). It updates
  live as you type. Diagnostics carry a severity — errors and warnings
  flag real problems, while `info:` lines advise (a dead `extends:`
  line, a stale hint) and never count as failures. When a document
  previews in an out-of-process host, the host's own diagnostics
  (validated against *its* base's catalogs) replace Studio's.
- **Problem count** — the status bar shows `ok` / `n problems`.

No setup — it's built in.

### The `Editor` `diagnostics:` prop in your own documents

Any Forge document can show squiggles — bind or inline a list of
`{line, col, end_col?, severity?, message, hint?}` maps (1-based
line/col, `severity` is `error` (default) | `warning` | `info` | `hint`.
no `end_col` underlines to end-of-line):

```yaml
- Editor:
  language: yaml
  value: bind $doc.source
  diagnostics: $doc.markers
```

`gpui_forge_runtime::check::diagnostics_json` produces this shape from a
`check` result — it's also what the preview hosts and the web canvas use.

## In other editors — the JSON Schemas

Forge ships a JSON Schema **per base**, generated from the catalog manifests.
It validates element names, per-element props, events, content types, `use:`
libraries and `style:` keys. They're published with the docs site under
`schema/1.0/`:

```text
https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
https://gpui-forge.rudeboy.dev/schema/1.0/guise.json
https://gpui-forge.rudeboy.dev/schema/1.0/adabraka.json
https://gpui-forge.rudeboy.dev/schema/1.0/bezel.json
https://gpui-forge.rudeboy.dev/schema/1.0/ratatui.json
https://gpui-forge.rudeboy.dev/schema/1.0/iced.json
https://gpui-forge.rudeboy.dev/schema/1.0/generic.json   ← every catalog, any base
```

`generic` accepts all registered elements — pick it when a document declares
no `base:` or when mapping a glob for an editor.

### Per-document `$schema` field — the shipped docs use this

Forge documents accept an optional top-level `$schema` field that
yaml-language-server (VS Code, Zed, Neovim) picks up without any editor
config:

```yaml
$schema: https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
forge: "1.0"
base: gpui-kit
root: ...
```

### Modeline alternative

```yaml
# yaml-language-server: $schema=https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
forge: "1.0"
...
```

### VS Code (`redhat.vscode-yaml`) — workspace glob

In `settings.json`:

```json
"yaml.schemas": {
  "https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json": "**/*.forge.yaml"
}
```

### JetBrains IDEs

`Settings → Languages & Frameworks → Schemas and DTDs → JSON Schema Mappings` —
add the schema URL + the `*.forge.yaml` mapping. JetBrains also honors the
`# $schema: <url>` first-line comment.

### Regenerating the schemas

Forge generates the schemas from `catalogs/*.catalog.yaml`,
`bases/*.base.yaml` and `style::KEYS` — run `cargo xtask schemas` after
editing any of them (CI fails on drift). `forge schema --yaml [--base <id>]`
prints one to stdout. Plain `forge schema` still emits the schema for the
document *model* (the `.forge.json` form).

## What the schema covers

- **Structure** — `forge`/`$schema`/`base`/`use`/`meta`/`state`/`root`/`Dialog#name:`.
- **Elements** — base elements unqualified (`Button#save`), libraries via the
  import alias (`ely.Button`). The validator flags unknown names.
- **Props & events** — per-element names (`Button.variant`), value types,
  enum values, `required` props, `children` restrictions, `on click`-style
  handler keys.
- **`use:`** — alias shape plus the library ids registered for the base.
- **`style:`** — all `style::KEYS` entries with their value shapes.
- **Hover docs** — catalog `summary` fields surface as property descriptions.

`forge-spec` validation stays authoritative. At runtime it validates
unique ids, binding rules (`bind` on non-bindable props, two-way inside
lists), and required props via positional content. Base compatibility
too. The schema only approximates all of it.
