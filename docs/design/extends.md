# `extends:` — document-level settings inheritance

A project is a container for multiple apps, shared resources, and settings
that cross apps. The app file wins every key it declares. The project file,
or a shared settings file, supplies the rest.

`extends:` is the explicit link. A doc names the file it inherits from.
Today the link is positional: `[[apps]]` claims docs, `[forge] catalogs`
applies to docs under `project_dir`. Positional links break when a doc
moves. They also cannot express a doc that belongs to one project but
inherits a team's shared settings.

## Shape

```yaml
forge: "1.0"
base: gpui-kit
extends: ../forge.toml
```

One `extends:` per doc. The path is relative to the doc's file. The target
is `forge.toml` or any `.yaml`/`.yml` settings file.

A yaml target may declare its own `extends:` and chain further. `forge.toml`
is terminal — projects do not extend. The resolver keeps a visited set of
canonical paths. A cycle stops the walk and reports on the doc's `extends:`
line as an info diagnostic. The layers walked before the loop still merge —
each file contributes its keys once.

A project file can never complete a loop. `[[apps]]` and `[forge] documents`
claim docs positionally — they are not `extends:` hops, and a `forge.toml`
target ends the walk. Every doc in a project extending that project's
manifest is the standard shape, not a cycle.

## What a doc inherits

| Doc key | From `forge.toml` | From settings yaml | Merge |
|---|---|---|---|
| `use:` | `libraries` | `use:` | deep merge — per alias, doc wins |
| `catalogs:` | `[forge] catalogs` | `catalogs:` | union — doc paths first |
| `meta.*` | — | `meta.*` | deep merge — leaf level, doc wins |
| `state:` | — | `state:` | deep merge — leaf level, doc wins |
| `menus:` / `keymap:` | — | same keys | deep merge — leaf level, doc wins |
| `base:` | — | `base:` | doc wins when present |

Deep merge means path-level override. A doc `optionA.optionB.optionC` and a
parent `optionA.optionB.optionD` produce both leaves. Overriding `optionB`
does not remove `optionD`.

## What never inherits

Identity and structure stay with the doc: `root:`, `windows:`, `meta.window`,
`Dialog#*` bodies and fragment slots. An app cannot borrow another app's
UI. Borrowed structure is what makes two files one app.

forge.toml sections that describe the project do not inherit either:
`[[apps]]`, `package.*`, `[forge] docs`, `[forge] base`. Resource dirs
(`[assets] dir`, `[themes] dir`, `[icons] set`) keep their positional
fallback. `extends:` makes that fallback explicit, not new.

## Membership is not required

A doc's `extends:` resolves whatever it names, regardless of `[[apps]]`.
A project may claim a doc that extends a different manifest. The doc still
resolves its own chain. Team-level sharing follows from this: several
projects' docs can all `extends: ../team/settings.yaml`.

`extends:` is also the check context. `forge check` resolves the doc's
declared chain rather than the ambient cwd manifest. A doc moved out of
its project tree still checks identically.

## Validator output

The diagnostics:

- **Error** — the `extends:` target cannot be read. Reports on the doc's
  `extends:` entry.
- **Info** — a cycle in the `extends:` chain. Reports on the `extends:`
  entry and names the loop. Advisory — the walked layers still merge, so
  the doc resolves with each file's keys counted once.
- **Info** — `extends:` provides nothing. Every inherited leaf is already
  declared or overridden by the doc, so the merged result equals the
  doc-only result. Studio shows info diagnostics in the same panel as
  errors. They are a separate severity, not a build failure.

The info case is also the removal signal. When a doc overrides everything
it once needed, `extends:` is dead weight.

## Decisions

- **One `extends:` per doc.** A yaml target can still fan in more
  settings by extending onward.
- **The declared chain replaces positional resolution.** When a doc
  declares `extends:`, the ambient manifest fallback does not apply.
  Positional resolution still covers docs that declare no `extends:`.
- **`forge new` does not scaffold `extends:`.** The key exists under one
  condition only: the project defines something a child doc needs to
  build. A doc that needs nothing declares nothing.
- **The validator drives the lifecycle.** The info diagnostic flags an
  `extends:` that stops providing anything — the removal signal. The
  mirror case flags too. When a doc's `use:` resolves only through a
  manifest's sections, the hint names `extends:` as the durable fix.
