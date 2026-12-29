# Cheat sheet — `*.forge.toml`

This is a reference file that should be used as a cheat sheet for Forge project files. The file names end with `.project.toml` and are toml-formatted. They are opened automatically when opening a folder in Forge Studio if there is only one in a folder. The Forge project files are used as a way to group resources and configurations for a project. For consistency, a forge app document should `extends:` the project file so its options can be used there. Forge Studio will automatically insert this if necessary. You can use the `forge check` command to validate all your files.

Full rules: [`forge.toml` reference](../reference/forge-toml.md) ·
[`extends:`](../design/extends.md)

```toml
# ============================================================================
# my.project.toml — a Forge project manifest. The only required field is
# [forge]/document. The Forge Studio app will open this project file and 
# allow you to add resources and app files via the file manager. Note that
# you can use Forge Studio to open a single Forge App file (*.forge.yaml) 
# as well.
# ============================================================================

# ----------------------------------------------------------------------------
# [package] — app metadata for built and packaged apps.
# ----------------------------------------------------------------------------
[package]

# app name. `forge build` uses this as the default output binary name
name = "my-app"

# the version of the project file we are using
version = "1.0.0"

# bundle/application id. can be anything, but reverse dns notation is preferred
# (for apple app store or something like that)
id = "dev.forge.my-app"

# window title for built apps
title = "Cheat Sheet"

# icon path for packaged apps
icon = "assets/icon.png"

# package an EXISTING workspace crate instead of scaffolding a generated app —
# `forge package` release-builds it directly
binary = "my-crate"

# ----------------------------------------------------------------------------
# [forge] — the document set and project defaults.
# ----------------------------------------------------------------------------
[forge]

# the base widget set the apps are using.
base = "gpui-kit"

# entry document — what bare `forge build`/`check`/`preview` resolve
document = "myApp.forge.yaml"

# extra documents for `forge skeleton`. Basically, the single-app form of 
# [[apps]] grouping. Entries with no meta.window land on the entry document's application
documents = ["myApp.forge.yaml"]

# This is used to enable hot-reload of the built applications' UIs. When changed on disk,
# the application will automatically reload the UI.
watch = true

# gpui-forge-runtime feature flags to enable. This is basically for enabling widgets and 
# widget sets so we don't just include all of them.
features = ["ratatui-embed"]

# project catalog manifests. Resolves paths relative to this file. A catalog is a definition
# of widgets and widget sets that can be used in the project so the forge validator can check
# if the forge files are valid. Internal catalogs are enabled by default, and this is just to
# add additional app-level custom widgets.
catalogs = ["myWidgets.catalog.yaml"]

# You can keep a directory of markdown files that will be used as helpful docs for the app. 
# These can be used for anything, but show up in the project view and can be edited with
# Forge Studio's markdown editor. Each app has a shortcut for editing docs and they are placed
# in this folder when created.
docs = ["docs"]

# ----------------------------------------------------------------------------
# [[apps]] — multiple applications in one project. Each entry names a base
# window: the entry document that owns the app's meta: identity.
# `forge skeleton` emits one crate per app; `--app <name>` selects one.
# Apps in a project may target different bases so you can have a Cursive
# app, a ratatui app, and a gpui app in the same project. 
# ----------------------------------------------------------------------------
[[apps]]

# defaults to the document's meta.name field, but can be specified here if you
# want the project view to show a different name
name = "main"

# a Forge document that defines the app's UI. Must have a meta.window field. These
# are the entry points for the app and are called Forge Window files or Forge App files.
document = "myApp.forge.yaml"

[[apps]]
# another app in the project, possibly using a different base
document = "myApp-tui.forge.yaml"

# ----------------------------------------------------------------------------
# [hooks] — Rust glue (declared, not yet wired into `forge build`).
# ----------------------------------------------------------------------------
[hooks]

# crate that registers the document's `on <event>:` handlers. Today
# `forge hooks <doc>` emits the JSON manifest of calls it must implement
krate = "crates/hooks"

# ----------------------------------------------------------------------------
# Resources
# ----------------------------------------------------------------------------

# Where to look for static assets. These are bundled with the app and can be
# referenced in Forge files via certain props.
[assets]
dir = "assets"                   

# Where to look for themes. Some kits and widgets support full themes, some 
# only dark/light, and some support none.
[themes]
dir = "themes" 

# Where to look for iconsets. Some kits and widgets support icons, some don't.
# Lucide is the built-in default iconset.
[icons]
set = "myset"

# ----------------------------------------------------------------------------
# [libraries] — version pins for `use:` imports. `forge build` turns each
# into a Cargo dependency and links the matching adapter crate. A document
# that `extends:` this manifest inherits the pin on an unpinned import —
# versions live here once, docs stay unpinned.
# ----------------------------------------------------------------------------
[libraries]

# builds this dependency at this version when `use.my-widgets: my-widgets` is used in a Forge document
my-widgets = "0.1"
```
