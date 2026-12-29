# Cheat sheet — `.forge.yaml`

This is a reference file that should be used as a cheat sheet for Forge App files. Forge App files end with `.forge.yaml` and are yaml-formatted using standard YAML syntax. Each one defines a single application's UI or part thereof. Each forge file must have one root window, as a dialog, window, etc. The app root windows are the entry points for the application and are called Forge App Files. You can `:include` other forge files in this file to compose larger applications with multiple windows or dialogs. To keep the files themeselves organized and readable, you can use the many features of standard YAML syntax such as anchors and aliases.

Full rules: [Forge YAML](../reference/forge-yaml.md) ·
[document model](../reference/document-model.md) ·
[style & layout](../reference/style-layout.md)

```yaml
# yaml-language-server: $schema=https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json
# ============================================================================
# This is an example Forge App file. It defines a single application's UI or 
# part thereof. It is written in standard YAML and can be validated against the 
# Forge App schema listed in the first comment in this file (the yaml-language-server 
# directive) or by using the standard top-level $schema key. This allows your editor 
# to provide autocomplete and validation.
# ============================================================================
$schema: https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json

# the version of the forge format we are using. always a quoted string
# to prevent interpretation as a float or other type
forge: "1.0"

# the base widget set that renders `root:`. Leave it out to inherit the
# project's [forge] base
base: gpui-kit

# inherit settings from a manifest or another settings yaml, resolved
# relative to this file. The doc wins every key it declares, and a yaml
# target can extends: onward (a toml manifest is terminal). Cycles warn as
# info diagnostics, and a project manifest can never complete one
extends: my.project.toml

# component libraries to import. the format is `<doc alias>: "<lib-id> [version]"`
use:
  # Forge has a bunch of builtin widget sets to choose from. 
  # This one allows us to use Forge's custom elements (forge.Preview, forge.Inspector, etc.)
  forge: forge
  # The version can be omitted if it is defined in the project manifest in the [libraries] section
  fooWidgets: my-widgets
  # specify a version for gpui-kit. uses standard node/rust/poetry/etc. version specifiers
  gpui: gpui-kit ^0.8

# catalog manifests that provide components for this document and allow validation of elements.
# The `library` key in each catalog file defines the library id that can be used in the `use` section.
catalogs:
  - myWidgets.catalog.yaml

# a free-form string → string map for app metadata
meta:
  # the app name — window title in built apps and hosts
  title: "Cheat Sheet"
  # opt this document into Forge Studio hot reload
  watch: "true"
  # the icon theme for this doc — wins over [icons] set
  iconset: lucide
  # build key — the app's asset directory
  # assets: "assets"
  # build key — sibling docs this doc pulls in
  # include: "more.forge.yaml"
  # on a member doc — its app's entry document
  # window: "main.forge.yaml"

# ----------------------------------------------------------------------------
# STATE — declared variables: path → type. Every path seeds its type's zero
# value on load: "" / false / 0 / [] / {} / "#000000" / first enum variant.
# ----------------------------------------------------------------------------
state:
  # just plain text
  user.name: string
  # a true / false flag
  user.admin: bool
  # longer text — forge.Vars edits it in a Textarea
  draft: multiline
  # a number, seeds 0
  volume: number
  # like number — forge.Vars shows a Slider for it
  balance: slider
  # a color, seeds "#000000"
  accent: color
  # a list, seeds []
  items: list
  # a map, seeds {} — `map` works too
  session: object
  picked: number
  # nested paths just nest in the JSON state
  ui.mode: enum(normal | insert)
  ui.preview: enum(gpui | web)
  ui.preview_names: list
  ui.signed_in: bool
  ui.tabs: list
  ui.show_custom: bool

# ----------------------------------------------------------------------------
# KEYMAP — modal key bindings. `mode:` names the state path that holds the
# active mode (default `mode`). Each other key is a mode group of
# `key: call()` lines. `*` binds in every mode.
# ----------------------------------------------------------------------------
keymap:
  mode: $ui.mode
  normal:
    j: down()
    "Ctrl-s": save()
  insert:
    Esc: normal_mode()
  "*":
    "Ctrl-q": quit()

# ----------------------------------------------------------------------------
# MENUS — the native menu bar. An item is `-` for a separator,
# {label, key?, call}, or {menu, items} for a submenu.
# ----------------------------------------------------------------------------
menus:
  File:
    - label: Save
      # the same key vocabulary as keymap. Binds in all modes
      key: Ctrl-s
      call: save('draft')
    - "-"
    - menu: Recent
      items:
        - label: Reopen
          call: reopen()
  Edit:
    - label: Undo
      key: Ctrl-z
      call: undo()

# ----------------------------------------------------------------------------
# WINDOWS — extra OS windows. Each opens as its own view with its own state
# root: the doc's defaults plus the `state:` seed here. `open_window(name)`
# fires as a document hook, and hosts can drive it over the wire.
# ----------------------------------------------------------------------------
windows:
  - name: inspector
    title: Inspector
    width: 480
    height: 640
    state:
      profile: inspector
    # replaces the document root inside that window
    # root: ...

# ----------------------------------------------------------------------------
# FRAGMENTS AND NAMED REFS — any top-level mapping or sequence Forge doesn't
# know is a fragment slot; it never renders. A `name: &name` map becomes a
# named ref: a bag of props, style:, events and children: that `<<: *name`
# splices into a node. Edits in Studio land in the ref and reach every site.
# ----------------------------------------------------------------------------
appMenu: &appMenu
  icon: hamburger
  children:
    - MenuItem: New
      on click: new_document()
    - MenuSeparator:
    - MenuItem: Quit
      on click: quit()

# scalar anchors live inside a container map
fragments:
  save_label: &saveLabel "Save"

# ----------------------------------------------------------------------------
# DIALOGS — a top-level `Dialog#name:` block. `open_dialog("prefs")` opens it,
# and the same hook name closes it from inside.
# ----------------------------------------------------------------------------
Dialog#prefs:
  title: Preferences
  resizable: true
  style:
    width: 640px
    height: 480px
  children:
    - Label: "Dialog content goes here."

# ----------------------------------------------------------------------------
# THE VIEW — root: is one node. A node is a mapping with exactly one element
# key plus reserved keys: style / children / on <event> / if / for / with /
# match (and their sub-keys else / is / not / each / index / as / case <v>).
# Every other key is a prop. Canonical order: element key, props, style,
# events, children.
# ----------------------------------------------------------------------------
root:
  VStack#app:
  # style & layout keys — see the style reference for all of them
  style:
    # lengths: px, rem, %, full, auto, fr
    width: full
    height: full
    # the edge shorthands take a list
    padding: [16px, 24px]
    gap: 12px
    # flex item props: grow / shrink / basis / align-self
    grow: true
    # every element already defaults to min 0 — declare a real minimum
    # only when you need one
    min-width: 0
    # flex container props: justify / align / direction / wrap
    justify: start
    # theme tokens bind to $theme.<field>
    color: $theme.foreground
    background: $theme.background
  children:

    # ELEMENT KEYS — four spellings, all equivalent:
    # `Element:` — empty content
    - VStack:
      children:
        # `Element: content` → the primary prop
        - Text: Cheat Sheet
        # `Element#id` — a unique id
        - Button#save: *saveLabel
        # `Element .id` — the dot id form
        - Button .ghost: Cancel
        # `alias.Element` — an element from an imported library
        - fooWidgets.Badge:
          label: beta
          # a `required` prop in the fooWidgets (my-widgets) catalog
          count: 3

    # VALUES — quoting picks the rules: plain types fully, double-quoted
    # interpolates, single-quoted stays literal.
    - HStack:
      style: {gap: 8px, align: center}
      children:
        - Button: Plain text
        # {$path} interpolation works in double quotes
        - Label: "Hi {$user.name}"
        # single quotes — '{$x}' stays literal
        - Label: 'literal text'
        # {{ escapes to a literal brace
        - Label: "{{user.name}}"
        - Button:
          label: Sign in
          # a bare word becomes an enum value
          variant: Primary
          # a bool
          disabled: false
          # a universal prop — works on any element
          tooltip: Primary action
          # a universal prop — echoed back in events
          token: save-btn
          on click: save()
        - Button:
          label: Wizard
          # event args are just plain values
          on click: go_to($wizard.id, 2, 'next step')
        # an icon glyph by name
        - Icon: check
        - Slider:
          # bind $path is two-way, props only
          value: bind $volume
          min: 0
          max: 100
          step: 5
        - Input#email:
          placeholder: you@example.com
          value: bind $user.name
        - Select:
          # a bound list fills the options
          options: $ui.preview_names
          value: bind $ui.preview
          placeholder: preview

    # BINDING PATHS — $path reads a value, bind $path writes it and
    # {$path} interpolates it into text.
    # index segments work
    - Text: "First item: {$items[0].name}"
    # `-` works as a path segment too
    - Label: "{$document.edits.style.text-align}"

    # UNIVERSAL EVENT — `on error:` works on any element. The host pushes
    # errors into the document and the binding fires on the node whose
    # token: matches.
    - Editor#source:
      language: yaml
      value: bind $draft
      token: source-editor
      on error: report($token)
      style:
        grow: true
        min-height: 120px
        border: 1px

    # CONTROL BLOCKS — a control key on its own forms a block that
    # conditions, repeats or scopes its children.
    # if — children render when the binding holds
    - if: $ui.signed_in
      children:
        - Text: "Welcome back, {$user.name}!"
      # else — renders when it fails. `else → if` chains
      else:
        - if: $user.admin
          children:
            - Text: Admin tools
          else:
            - Text: "Sign in to continue"

    # is: / not: compare the resolved value
    - if: $ui.preview
      is: gpui
      children:
        - Text: "GPUI Preview"
    - if: $ui.preview
      not: web
      children:
        - Text: "Not the web preview"

    # match — case arms compare by value equality
    - match: $ui.preview
      # case operands are literals, or $bindings
      case gpui:
        - Text: "GPUI Preview"
      case web:
        - Text: "Web Preview"
      else:
        - Text: "No preview"

    # for — children repeat once per item
    - for: $items
      # scope vars: $item and $i below
      each: item
      index: i
      # stable identity across reorders
      key: item.id
      children:
        - Text: "{$i}: {$item.name}"
      # renders when the list is empty
      else:
        - Text: "No items"

    # with — scopes one value under as:
    - with: $session
      as: s
      children:
        - Text: "Session: {$s}"

    # MODIFIERS — a control key beside an element key repeats or conditions
    # the element itself. One control key per node — nest blocks to combine.
    - Tag: "{$tab}"
      for: $ui.tabs
      each: tab
    - Text: "Signed in"
      if: $ui.signed_in

    # LIST VIRTUALIZATION — a List whose single child is a for: block
    # renders one virtualized row per item.
    - List:
      selected: bind $picked
      children:
        - for: $items
          each: item
          key: item.id
          children:
            - Text: "{$item.name}"
          else:
            - Text: "Nothing here"

    # TABS — each Tab holds its panel content; `selected` binds the
    # active index.
    - Tabs:
      selected: bind $picked
      children:
        - Tab: Editor
          children:
            - TextView: "**Markdown** — {$draft}"
        - Tab: Help
          # props take bindings too — this tab disables while admin is true
          disabled: $user.admin
          children:
            - Text: Help text

    # MERGE KEYS — <<: *name splices a named ref's entries into this node.
    # Keys you write here win over merged ones. A list merges several refs,
    # earlier winning.
    - DropdownMenu#file-menu:
      <<: *appMenu
      tooltip: File actions

    # ALIASED ELEMENTS — `alias.Element` resolves through `use:` + catalogs.
    - if: $ui.show_custom
      children:
        - fooWidgets.Badge:
          label: experimental
          level: High
          count: 3
          on pick: picked($token)
          token: custom-badge

    # IMAGES — `src` resolves relative to this document file, then under the
    # project's [assets] dir. Icon names come from Icon, not Image.
    - Image:
      src: logo.svg
      style:
        width: 32px
        height: 32px
```
