# Imports — `use:` grammar, catalogs and versions

Status: **draft** (spec version `1.0`).

One key declares every element import: `use:`. Each entry names its
target — a library id or a catalog file — and optionally an alias for the
`alias.Element` namespace. The old `use:` mapping form still parses. New
files should write the list form.

## The grammar

`use:` is a list of imports. Each item is either a scalar target or a
single-pair `alias: target` map:

```yaml
use:
  - my-widgets@^0.8           # lib-id@version — alias defaults to the lib-id
  - ./local.catalog.yaml      # catalog file — alias defaults to its library: id
  - foo: ./local.catalog.yaml # alias foo, even if the file says library: other
  - forge: forge              # explicit alias for a bundled library
```

Targets:

- **`<lib-id>[@<version-req>]`** — resolved through the catalog search set:
  the doc's `use:` paths, the project's `[forge] catalogs`, then the
  bundled catalogs. `@` separates the version requirement — the npm/Cargo
  convention (`^0.8`, `~1.2`, `>=1 <2`). The space-separated
  `"lib-id version"` spelling still parses.
- **`<path>`** — a catalog manifest file relative to the document.
  Anything starting with `.`, containing `/` or `\`, or ending in
  `.yaml`/`.yml` is a path. The file loads into the search set and its
  `library:` key supplies the identity.

The alias is the namespace in element refs — `foo.Badge` resolves through
the import whose alias is `foo`, whatever the catalog's `library:` says.
An entry without an alias takes one from its target: the lib-id for
library targets, the loaded file's `library:` for path targets. Aliases keep the
`[a-z][a-z0-9_-]*` rule — all lower case.

The mapping form stays readable for documents already written:

```yaml
use:
  foo: my-widgets ^0.8
```

It parses to the same model — prefer the list form in new files.

## What happens to `catalogs:`

A path under `use:` both locates and imports the catalog, so `catalogs:`
loses its everyday job. It stays readable — the escape hatch for a
catalog the doc must load without an import entry — but nothing new
should need it. `forge check` does not warn on it yet.

## Resolution

`check_dir` builds the search set in order:

1. Catalog files from `catalogs:` and from `use:` path targets, relative
   to the document — first match wins.
2. The project's `[forge] catalogs`.
3. The catalogs bundled with the build.

A `use:` entry then binds: a lib-id target finds the first catalog whose
`library:` matches. A path target binds the catalog loaded from that
file. Version requirements carry as metadata — nothing compares them
against the catalog's `version:` today. `[libraries]` in the project
manifest fills `version` onto unpinned *library* imports through
`extends:` resolution. Path imports take no requirement.

## Conflict diagnostics

All advisory — severity `info`, never a failure:

- **Alias shadowing a library id** — `foo: my-widgets` while a catalog
  with `library: foo` exists in the search set. `foo.X` binds to
  `my-widgets`, which can surprise. Rename the alias.
- **Duplicate alias** — two imports with the same effective alias
  (explicit or inferred). This one stays an `error`: the namespace is
  ambiguous.
- **Unreadable path target** — `error`, same as a bad `catalogs:` entry.

## What never changes

- `alias.Element` is the only namespaced reference form.
- The base's own catalog joins automatically — `base: gpui-kit` needs no
  `use:` line for unqualified elements.
- `[libraries]` remains the pin layer: docs float requirements, projects
  pin versions, `extends:` fills.
