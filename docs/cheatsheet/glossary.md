# Cheat sheet — glossary

One-line definitions for every name Forge uses, grouped by where you meet
them.

## The files

| Term | Meaning |
|---|---|
| Forge document | a `*.forge.yaml` file written in Forge YAML |
| Forge YAML | the language a Forge document uses. Standard YAML, and `forge check` can validate it against a Forge Catalog with `forge check`|
| Forge app document | the entry document of an app — the one a project's `[[apps]]` section or Forge doc's `meta.window` points to |
| project file | a `*.forge.toml` manifest — groups the docs and resources of one project (`forge.toml` is the conventional name) |
| catalog manifest | a `*.catalog.yaml` file — declares a component library's elements, props and events so `forge check` can validate documents using your app's custom widgets |
| base file | a `*.base.yaml` file — declares a base component system that your app's catalog can extend |

## Inside a document

| Term | Meaning |
|---|---|
| element | a widget type the base or an imported library provides — `Button`, `VStack`, `my-widgets.Badge` |
| widget | a synonym for element |
| node | one mapping under `root:` or `children:` — element key plus props and reserved keys |
| element key | the key that names a node's element — `Element`, `Element#id`, `Element .id` or `alias.Element` |
| prop | any non-reserved key on a node — the element's attributes |
| primary prop | the prop positional content sets — the catalog's `content:` names it |
| `style:` | the node's style & layout keys |
| `state:` | declared variables — path → type. Each seeds its type's zero value |
| state root | the top of a doc or window's state tree |
| binding | a state path — `$path` reads, `bind $path` writes, `{$path}` interpolates |
| token | `token:` — an id echoed in events so hooks know which node fired |
| `on <event>:` | an event → hook call binding — `on click: save()` |
| `on error:` | the universal event — fires when the host pushes an error for a token |
| hook | a Rust handler an `on <event>:` call reaches |
| hook crate | the crate `[hooks] krate` registers handlers from |
| control block | `if` / `for` / `with` / `match` on its own line — conditions, repeats or scopes `children:` |
| modifier | a control key beside an element key — repeats or conditions the element itself |
| fragment | a top-level mapping or sequence Forge doesn't know — never renders |
| named ref | `name: &name` — a bag of props, style, events and children that `<<: *name` splices into a node |
| merge key | `<<: *name` — splices a named ref into a node. The node's own keys win |
| keymap | modal key bindings — `mode:` names the state path holding the mode |
| menus | the native menu bar — `-` separator, `{label, key?, call}`, `{menu, items}` |
| `windows:` | extra OS windows — each opens as its own view with its own state root |
| dialog | a top-level `Dialog#name:` block — `open_dialog(name)` opens it |
| `meta` | a YAML object used to hold information and options on a document, like title, watch patterns, iconset etc.|

## Around a document

| Term | Meaning |
|---|---|
| `extends:` | the settings-inheritance link — doc wins every key it declares |
| `use:` | library imports — `target` or `alias: target` list entries. Targets are `lib-id[@version]` or a catalog file |
| import alias | the doc-chosen name an element prefix uses — `my-widgets.Badge` |
| library id | the `library:` field inside a catalog manifest |
| `catalogs:` | the catalog manifests a doc or project resolves `use:` from |
| library | a catalog plus the crate that renders its elements |
| base | the component system that renders a doc — `base: gpui-kit` |
| adapter | the crate that links a library into a host |
| `[libraries]` | version pins in the project file — fill unpinned `use:` imports |
| feature flags | `[forge] features` — runtime features a project enables |
| assets | static files under `[assets] dir` — `src:` props resolve there |
| theme | a gpui-kit theme JSON — `$theme.<field>` binds its tokens |
| iconset | an icon theme — lucide is the built-in default |

## Tooling

| Term | Meaning |
|---|---|
| `forge` | the CLI — `check`, `build`, `preview`, `skeleton`, `drive` |
| `forge check` | validates documents — exits 1 on errors, 0 on info-only |
| diagnostic | a Problem-panel entry — severity is `error` or `info` (advisory) |
| Forge Studio | the desktop app — project tree, canvas, docs, theme and file prefs |
| `forge skeleton` | emits a crate per `[[apps]]` document |
| `forge preview` | renders a document in a host window |
| `forge drive` | the automation socket — drives a running app over loopback |

