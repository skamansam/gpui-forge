# The `forge` CLI

`forge` is the toolchain every document flows through: validate it, reformat
it, scaffold a project around it, compile it to a native app. Run it from the
workspace with `cargo run -p forge-cli -- <cmd>`, or install it with
`cargo install --path crates/forge-cli`.

## Documents

| Command | What it does |
|---|---|
| `forge check <doc>` | Parse and validate a `.forge.yaml` against its base catalog. Prints diagnostics with line/column and hints. Exit 1 on errors, 0 on info-only — `info:` lines advise (a dead `extends:`, a stale hint) but never fail the build. `validate` is an alias. |
| `forge fmt <doc>` | Canonical reformat to stdout. `-w` writes in place. Keeps comments and YAML anchors where the preserving writer can. |
| `forge convert <file>` | Convert between `.forge.yaml` and the JSON document model. `--from yaml\|json`, `--to yaml\|json` (default: the other), `-o <path>` (default stdout. `-` reads stdin). |
| `forge schema` | Print the JSON Schema for the document *model* (the JSON form). |
| `forge schema --yaml [--base <id>]` | Print the JSON Schema for `.forge.yaml` surface syntax, generated from the catalogs — generic, or scoped to one base. These are the schemas editors download and [yaml-language-server](../how-to/yaml-validation.md) consumes. |

## Projects

Commands that need a document resolve it like this: an explicit
`<doc.forge.yaml>` argument wins. Otherwise the nearest `forge.toml` (searched
up from the doc path, or from the current directory) supplies
[`forge.document`](forge-toml.md). Passing a project *directory* or the
`forge.toml` itself also works.

| Command | What it does |
|---|---|
| `forge new <name> [--base <id>]` | Scaffold `./<name>` — a `forge.toml` and a minimal `app.forge.yaml` pointing at the right `$schema` URL. `--base` defaults to `gpui-kit`, and Forge validates it against the shipped registry. |
| `forge build [doc] [opts]` | Scaffold a minimal app crate under `<doc>/.forge-build/<name>` and compile it. `-o <path>` output binary (default `./<name>`), `--release`, `--codegen` (compile the document to Rust instead of embedding YAML), `--dir <path>` scaffold dir. |
| `forge skeleton [--dir <path>] [--force]` | Emit a *kept* multi-doc app crate (default `<project>/app`) without compiling it — the launching pad for a real app. Every `*.forge.yaml` under the project becomes a `docs::DOCS` entry (`docs::load(name)` parses + validates at startup), every `state:` declaration across them merges into `store::seed()`/`store::VARS`, and `use:` imports wire adapter deps. Refuses to overwrite an existing `src/main.rs` without `--force`. |
| `forge preview <doc>` | `forge build` then launch the binary — a real preview of the document as an app. |
| `forge package` | `build --release` plus an OS bundle: an AppDir/AppImage on Linux, a `.app` on macOS, NSIS scaffolding on Windows. With `[package] binary = "<crate>"` in `forge.toml` it packages an existing workspace binary instead. |

## Inspecting

| Command | What it does |
|---|---|
| `forge bases` | The registered bases as JSON — id, GPUI crate+version, toolchain, platforms, wasm support, theme, catalog, license, compatible libraries. |
| `forge hooks <doc>` | The hook manifest a document requires — every `on <event>: name()` the app must implement, as JSON. |
| `forge license <doc>` | License report for the document's base and imported libraries. |

## Automation

`forge drive` talks to a running app's automation socket. Agents, scripts
and test harnesses use it to inspect and drive a Forge UI without a human
at the keyboard. A host opts in with `FORGE_DRIVE=1`
(read/write) or `FORGE_DRIVE=ro` (reads only). Studio and the preview
hosts honor it.

The socket binds loopback TCP and publishes a discovery file under
`$XDG_RUNTIME_DIR/forge-drive/` (`$FORGE_DRIVE_DIR` overrides). The file
carries a 0600-scoped auth token, so a guessed port is not enough.

| Command | What it does |
|---|---|
| `forge drive list` | The driven apps — name, pid, mode, discovery file. |
| `forge drive ping` | Liveness plus the document's `meta.title`. |
| `forge drive tree` | The document tree as JSON — element, `id`, event names and drawn bounds per node. Paths follow the `0.2.1` convention. |
| `forge drive query <path>` | The resolved value at a state path. |
| `forge drive set <path> <json>` | One state write — bindings repaint. |
| `forge drive key <name>` | A logical key (`Ctrl-s`, `Tab`) through the document's `keymap:`/`menus:`. |
| `forge drive fire <id> <event>` | Fire a node's `on <event>:` binding — `id:` or positional path. |
| `forge drive call <name> [args…]` | Call a hook or built-in by name. |
| `forge drive open-window [name]` | Open `windows:` profiles — all or one. |
| `forge drive screenshot [path]` | A capture. ratatui answers with the grid as text. gpui reports that live windows cannot be captured through gpui. |
| `forge drive quit` | Quit the app. |

`--pid <n>` or `--app <name>` picks a target when several run. The reply
prints as JSON — every command returns `ok: true|false` plus payload.

## Maintenance

| Command | What it does |
|---|---|
| `forge migrate --base <id> <doc>` | Re-point a document at another base. It rewrites `base:` (preserving the file when the writer can). It then reports elements missing from the target catalog and imports the base doesn't list as compatible. |
| `forge studio` (alias `run`) | Launch [Forge Studio](../explanation/studio.md) — equivalent to `cargo xtask studio`. |

## Exit codes

`0` success, `1` a command ran and found problems (validation diagnostics,
build failure), `2` bad usage — which prints the full `forge` usage text.
