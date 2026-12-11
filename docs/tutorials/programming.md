# Program the app in Rust

*This page is for developers. The document is the app, so a designer can
skip it — go to the [capstone](capstone.md), or to the
[AI agent](ai-agent.md) page to delegate the work.*

A Forge document declares the UI, but the filesystem, the network and
every app-specific behavior live in Rust. `forge skeleton` generates the
crate, and hooks connect the document's `call()`s to code.

## What you'll need

- The Inkpad project from [loose ends](loose-ends.md).
- Rust, for the generated app crate.

## Step 1: Generate the crate

```sh
forge skeleton --dir app
```

The command writes a kept Cargo crate — yours to edit, Forge does not
regenerate it. `app/src/main.rs` is the entry point. `docs.rs` embeds
every `*.forge.yaml` it finds. `store.rs` merges every `state:` block
and seeds the defaults.

`main.rs` builds a `ForgeView`, loads the document and registers a
fallback sink:

```rust
view.set_sinks(
    Rc::new(|call, _view, _cx| {
        eprintln!("unhandled doc call: {call}");
    }),
    Rc::new(|_state, _view, _cx| {}),
);
```

Every `call()` the document fires reaches the first closure unless a
hook claims the name. The second closure sees each state write.

## Step 2: Register hooks

`view.set_hook` binds a call name to a `Rc<dyn Fn>`:

```rust
use gpui_forge_runtime::forge_spec::value::parse_path;
use serde_json::{json, Value as Json};

view.set_hook("save_doc", Rc::new(|_args, view, cx| {
    let file = view.state()["file"].as_str().unwrap_or("").to_owned();
    let text = view.state()["doc"].as_str().unwrap_or("").to_owned();
    if !file.is_empty() && std::fs::write(&file, &text).is_ok() {
        view.push_error("save", "saved", cx);
    }
}));
```

Inside a hook:

- `args` — the call's arguments as strings. `save_doc('a.md')` passes
  one arg. A `token:` prop on the source element arrives first.
- `view.state()` — the store as `serde_json` values.
- `view.update_state(path, json, cx)` — write one var.
  `view.update_state_batch` writes several with one notify.
- `view.push_error(token, msg, cx)` — fire `on error:` bindings on the
  `token:`-matched node, else the root.

## Step 3: Build and run

```sh
cd app
cargo run
```

Or skip the crate and build a binary straight from the document:

```sh
forge build --release
./inkpad
```

`forge build` produces a standalone binary — the document, the state
defaults and the gpui-kit runtime in one artifact.

## Step 4: Test headless

The `iced` and `ratatui` bases ship a document harness, so app logic
gets tested without a window:

```rust
use gpui_forge_runtime::harness::iced::Harness;

let mut h = Harness::from_yaml(yaml).unwrap();
h.key("Ctrl-s");
h.fire("save_doc", &["a.md"]);
assert_eq!(h.state()["file"], json!("a.md"));
```

The harness feeds keys and calls, reads the element tree and captures
the hook log — the same surface the canvas feeds over postMessage.

## What you built

- A **kept crate** — `main.rs`, embedded docs and a merged state store.
- **Hooks** — named `Rc` handlers that own args, state and errors.
- **A binary** — `forge build` output you can ship.

## Where next

The [capstone](capstone.md) wires every Inkpad hook end to end. Then
[GitHub](github.md) tests it and ships the binary.
