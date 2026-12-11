//! Headless document harness (#185) — a host feeds keys and calls, then
//! reads state and the document tree, with no window. One `Harness` per
//! base, behind that base's feature flag.

use crate::check;
use forge_spec::catalog::Catalog;
use forge_spec::diagnostic::Diagnostic;
use forge_spec::{Document, Node};

/// Parses and validates `yaml` — `Err` carries the `forge check`
/// diagnostics when the document does not load.
fn mount(yaml: &str, catalogs: &[Catalog]) -> Result<Document, Vec<Diagnostic>> {
    let (doc, diagnostics) = check::check(yaml, crate::base::BASE_ID, catalogs);
    match doc {
        Some(doc) => Ok(doc),
        None => Err(diagnostics),
    }
}

/// Indented element tree — an assertion-friendly dump for tests.
fn tree_lines(doc: &Document) -> String {
    fn walk(node: &Node, depth: usize, out: &mut String) {
        out.push_str(&"  ".repeat(depth));
        match &node.element.namespace {
            Some(ns) => out.push_str(&format!("{}.{}\n", ns, node.element.name)),
            None => out.push_str(&format!("{}\n", node.element.name)),
        }
        for child in &node.children {
            walk(child, depth + 1, out);
        }
    }
    let mut out = String::new();
    walk(&doc.root, 0, &mut out);
    out
}

#[cfg(feature = "base-iced")]
pub mod iced {
    use super::{mount, tree_lines};
    use crate::check;
    use crate::render::{ForgeView, Message};
    use forge_spec::diagnostic::Diagnostic;
    use serde_json::Value as Json;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// An iced `ForgeView` driven headlessly — `send` delivers messages
    /// and `state`/`tree` read the view back.
    pub struct Harness {
        /// The view under test — public so tests reach past the helpers.
        pub view: ForgeView,
    }

    impl Harness {
        /// Parses `yaml` and mounts the document — `Err` carries the
        /// `forge check` diagnostics.
        pub fn from_yaml(yaml: &str) -> Result<Self, Vec<Diagnostic>> {
            let catalogs = check::catalogs();
            let doc = mount(yaml, &catalogs)?;
            let mut view = ForgeView::new(catalogs);
            view.set_document(doc);
            Ok(Self { view })
        }

        /// Replaces the view state that bindings read from.
        pub fn set_state(&mut self, state: Json) {
            self.view.set_state(state);
        }

        /// Delivers a message the way an element produces it.
        pub fn send(&mut self, msg: Message) {
            self.view.update(msg);
        }

        /// Types into a two-way binding — `Message::Input(path, text)`.
        pub fn input(&mut self, path: &str, text: &str) {
            self.send(Message::Input(path.to_owned(), text.to_owned()));
        }

        /// Toggles a bound checkbox — `Message::Toggle(path, on)`.
        pub fn toggle(&mut self, path: &str, on: bool) {
            self.send(Message::Toggle(path.to_owned(), on));
        }

        /// Moves a bound slider — `Message::Slide(path, value)`.
        pub fn slide(&mut self, path: &str, value: f32) {
            self.send(Message::Slide(path.to_owned(), value));
        }

        /// Fires an `on <event>:` call by name — a click, a submit.
        pub fn fire(&mut self, name: &str, args: &[&str]) {
            self.view
                .fire_call(name, args.iter().map(|s| s.to_string()).collect());
        }

        /// Pushes a host error into the document — the `on error:`
        /// bindings of the `token:`-matched node, else the root's (#180).
        pub fn push_error(&mut self, token: &str, message: &str) {
            self.view.push_error(token, message);
        }

        /// Wires a sink that records every unhandled hook call — the log
        /// reads back `name(args)` strings.
        pub fn hook_log(&mut self) -> Rc<RefCell<Vec<String>>> {
            let log = Rc::new(RefCell::new(Vec::new()));
            let sink = {
                let log = log.clone();
                Rc::new(move |call: &str, _view: &mut ForgeView| {
                    log.borrow_mut().push(call.to_owned());
                })
            };
            self.view
                .set_sinks(sink, Rc::new(|_: &Json, _: &mut ForgeView| {}));
            log
        }

        /// The state bindings read from and write to.
        pub fn state(&self) -> &Json {
            self.view.state()
        }

        /// Indented element tree of the mounted document.
        pub fn tree(&self) -> String {
            self.view.document().map(tree_lines).unwrap_or_default()
        }
    }
}

#[cfg(feature = "base-ratatui")]
pub mod ratatui {
    use super::{mount, tree_lines};
    use crate::check;
    use crate::render::ratatui::ForgeView;
    use forge_spec::diagnostic::Diagnostic;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use serde_json::Value as Json;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A ratatui `ForgeView` driven headlessly — `key`/`mouse` feed
    /// events and `text` paints the frame into a test backend.
    pub struct Harness {
        /// The view under test — public so tests reach past the helpers.
        pub view: ForgeView,
        /// Terminal size in cells.
        pub size: (u16, u16),
    }

    impl Harness {
        /// Parses `yaml` and mounts the document — `Err` carries the
        /// `forge check` diagnostics.
        pub fn from_yaml(yaml: &str, width: u16, height: u16) -> Result<Self, Vec<Diagnostic>> {
            let catalogs = check::catalogs();
            let doc = mount(yaml, &catalogs)?;
            let mut view = ForgeView::new(catalogs);
            view.set_document(doc);
            Ok(Self {
                view,
                size: (width, height),
            })
        }

        /// Replaces the view state that bindings read from.
        pub fn set_state(&mut self, state: Json) {
            self.view.set_state(state);
        }

        /// Sends a logical key — `"Tab"`, `"Enter"`, `"a"`.
        pub fn key(&mut self, key: &str) {
            self.view.on_key(key);
        }

        /// Sends a mouse event — `kind` is `down`, `up`, `scroll-up` or
        /// `scroll-down`, and cells are zero-based.
        pub fn mouse(&mut self, kind: &str, col: u16, row: u16) {
            self.view.on_mouse(kind, col, row);
        }

        /// Fires an `on <event>:` call by name.
        pub fn fire(&mut self, name: &str, args: &[&str]) {
            self.view
                .fire_call(name, args.iter().map(|s| s.to_string()).collect());
        }

        /// Pushes a host error into the document — the `on error:`
        /// bindings of the `token:`-matched node, else the root's (#180).
        pub fn push_error(&mut self, token: &str, message: &str) {
            self.view.push_error(token, message);
        }

        /// Wires a sink that records every unhandled hook call — the log
        /// reads back `name(args)` strings.
        pub fn hook_log(&mut self) -> Rc<RefCell<Vec<String>>> {
            let log = Rc::new(RefCell::new(Vec::new()));
            let sink = {
                let log = log.clone();
                Rc::new(move |call: &str, _view: &mut ForgeView| {
                    log.borrow_mut().push(call.to_owned());
                })
            };
            self.view
                .set_sinks(sink, Rc::new(|_: &Json, _: &mut ForgeView| {}));
            log
        }

        /// The state bindings read from and write to.
        pub fn state(&self) -> &Json {
            self.view.state()
        }

        /// The current frame as plain text, one line per row.
        pub fn text(&mut self) -> String {
            let mut term =
                Terminal::new(TestBackend::new(self.size.0, self.size.1)).expect("test backend");
            term.draw(|f| self.view.render(f)).expect("draw");
            let buf = term.backend().buffer();
            let mut out = String::new();
            for y in 0..buf.area.height {
                for x in 0..buf.area.width {
                    out.push_str(buf[(x, y)].symbol());
                }
                out.push('\n');
            }
            out
        }

        /// Indented element tree of the mounted document.
        pub fn tree(&self) -> String {
            self.view.document().map(tree_lines).unwrap_or_default()
        }
    }
}
