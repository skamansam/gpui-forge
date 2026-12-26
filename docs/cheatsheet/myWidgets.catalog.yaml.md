# Cheat sheet — `*.catalog.yaml`

This is a reference / cheat sheet for the `*.catalog.yaml` manifest format. A catalog describes a component library to Forge: its elements, props, events and allowed children. To use this file in your project, import its `library:` id under `use:` and list it in `catalogs:` of your [my.project.toml](my.project.toml.md) file or
[myApp.forge.yaml](myApp.forge.yaml.md) file.

Full rules: [catalog manifests](../reference/catalog-manifest.md)

```yaml
# yaml-language-server: $schema=../../schema/catalog-1.0.json
# ============================================================================
# HEADER — the manifest's identity. Forge documents import the library
# by `library`.
# ============================================================================

# required — the catalog format version
catalog: "1.0"

# required — the library id. `use:` imports the library by this name
library: my-widgets

# the display name palettes show
name: Cheat Widgets

# the library version this manifest describes
version: 0.1.0

# the SPDX license id
license: Apache-2.0

# the base widget systems this library works on, each with a semver
# requirement. A project can only import a library that lists its base.
# The requirements are recorded, not evaluated yet
bases:
  gpui-kit: "*"
  ratatui: "^0.3"

# ============================================================================
# ELEMENTS — PascalCase names; props and events stay lower-case.
# ============================================================================
elements:

  # --------------------------------------------------------------------------
  # A leaf element — shorthand and longhand props, payload and plain events.
  # --------------------------------------------------------------------------
  Badge:
    # the glyph palettes show (icon name)
    icon: badge
    # the palette grouping
    group: Feedback
    summary: A status badge — label plus severity level.
    # the library type that renders it. Documentation only — real libs get
    # checked against this by `cargo xtask components --check`
    component: mywidgets::Badge
    # the prop that positional content writes to — `my-widgets.Badge: beta`
    # sets `label: "beta"`. Must name one of `props`
    content: label
    props:
      # prop shorthand — `name: type` expands to `{ type: ... }`
      label: string
      # prop types: string | number | length | bool | color | icon | enum
      #             | list<T> | map
      count:
        type: number
        # must be set — directly or through `content`
        required: true
      level:
        type: enum
        # the library's Rust variant names — documents map 1:1 onto the API
        values: [Low, High]
        # written in Forge value syntax, checked against `type`
        default: Low
      muted:
        type: bool
        default: false
        # accepts `bind $path` — two-way
        bindable: true
        summary: Grey the badge out.
      # documents pass quoted colors like "#3b82f6"
      tint: color
      # a YAML list — every item is type T
      tags: list<string>
      # a YAML mapping — nested keys are the element's own contract
      config: map
    events:
      # shorthand — `{ payload: string }`. `on pick:` receives a string
      pick: string
      # empty — the event carries no payload
      close:
    # `children` defaults to `none` — a leaf takes no children.

  # --------------------------------------------------------------------------
  # A container element — `children` lists the allowed element names. A bare
  # name is one of this library's elements; `<lib-id>.Element` names another
  # library's element (import aliases are chosen per document, so catalogs
  # address each other by library id).
  # --------------------------------------------------------------------------
  Panel:
    icon: panel
    group: Layout
    summary: A titled container.
    component: mywidgets::Panel
    props:
      title:
        type: string
        required: true
      # the shorthand expands to { type: bool }
      collapsed: bool
    children: [my-widgets.Badge, gpui-kit.Button]
  Canvas:
    icon: canvas
    group: Layout
    summary: A free-form surface that takes any element.
    component: mywidgets::Canvas
    # `none` (default) | `any` | [element names]
    children: any
```
