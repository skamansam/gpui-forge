//! `ForgeView` for the iced base — the Elm-architecture twin (#113).
//!
//! Same host contract as the other bases (document/state/hooks/sinks, JSON
//! state paths, `fire_call`) with iced's split render model: `view()` produces
//! `iced::Element<Message>` and widget events come back through `update()`
//! as `Message`s — `on click:` bindings become `Message::Hooks`, two-way
//! inputs become `Message::Input`/`Toggle`/`Slide` writes.

use crate::render::{doc_meta, lookup_path, set_path, style_edit_value};
use forge_spec::catalog::Catalog;
use forge_spec::{Document, Node, Path, Segment, Unit, Value};
use iced::widget::{
    Stack as IcedStack, button, canvas, checkbox, column, combo_box, container, image, markdown,
    mouse_area, pane_grid, pick_list, progress_bar, radio, row, rule, scrollable, slider, space,
    svg, text, text_editor, text_input, toggler, tooltip, vertical_slider,
};
use iced::{Element, Length, Pixels, Point, Renderer, Theme};
use serde_json::Value as Json;
use std::collections::HashMap;
use std::rc::Rc;

/// Byte cap for `src:` file reads — `asset_bytes` buffers the whole file.
const ASSET_FILE_MAX: u64 = 4 * 1024 * 1024;

/// Widget events routed back through `update` — built per-node in `view`.
#[derive(Clone, Debug)]
pub enum Message {
    /// `on <event>:` calls — each `(handler, args)` fires through `fire_call`.
    Hooks(Vec<(String, Vec<String>)>),
    /// Two-way input: the binding's state path + new text.
    Input(String, String),
    /// `checked: {{path}}` toggles.
    Toggle(String, bool),
    /// `value: {{path}}` slider moves.
    Slide(String, f32),
    /// `forge.Preview` — routes a nested view's messages to the right
    /// preview host by id.
    Preview { id: String, msg: Box<Message> },
    /// `combo_box` — the user picked an option: `(node key, value, bound path)`.
    Combo(String, String, Option<String>),
    /// `text_editor` — an edit action: `(node key, action, bound path)`.
    Edit(String, text_editor::Action, Option<String>),
    /// `pane_grid` — the user dropped a pane on a target.
    PaneDrop(String, pane_grid::Pane, pane_grid::Target),
    /// `pane_grid` — the user dragged a split to a ratio.
    PaneResize(String, pane_grid::Split, f32),
    /// A placeholder for events a scaffold arm can't express yet.
    Noop,
}

/// Live widget state that iced keeps outside the view tree. Seeded from the
/// document in `set_document`, keyed by node path, mutated through `update`.
enum IcedWidget {
    Combo {
        state: combo_box::State<String>,
        selection: Option<String>,
    },
    Editor(text_editor::Content),
    Panes(pane_grid::State<usize>),
    /// Parsed once per document — `markdown::view` borrows the items.
    Markdown(Vec<markdown::Item>),
}

/// What `seed_widgets` will build — plain data read off the node.
enum Seed {
    Combo {
        options: Vec<String>,
        selection: Option<String>,
    },
    Editor(String),
    Panes(usize),
    Markdown(String),
}

/// Empty string → `None`.
fn optional(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}

/// Called with `hook(args)` when an event fires without a registered hook.
pub type HookSink = Rc<dyn Fn(&str, &mut ForgeView)>;
/// Called with the whole view state after a two-way binding writes to it.
pub type StateSink = Rc<dyn Fn(&Json, &mut ForgeView)>;
/// Rust logic behind `on <event>: name(args)` — the hook registry.
pub type HookHandler = Rc<dyn Fn(&[String], &mut ForgeView)>;

/// An external element library plugged into the runtime (the adapter contract).
pub trait ForgeLibrary {
    fn alias(&self) -> &'static str;
    fn catalog(&self) -> Option<&Catalog> {
        None
    }
}

pub struct ForgeView {
    doc: Option<Document>,
    /// The canvas theme the host picked — markdown styles read it.
    pub theme: Theme,
    /// The document's `meta:` map — `{$meta.k}` bindings resolve against it.
    meta: Json,
    pub catalogs: Vec<Catalog>,
    state: Json,
    pub libraries: Vec<Rc<dyn ForgeLibrary>>,
    hooks: HashMap<String, HookHandler>,
    on_hook: Option<HookSink>,
    on_state: Option<StateSink>,
    errors: Vec<String>,
    base_dir: Option<std::path::PathBuf>,
    /// Flags staged for protocol parity — Elm has no pick/place/dnd overlays.
    #[allow(dead_code)]
    pick: bool,
    #[allow(dead_code)]
    placing: bool,
    #[allow(dead_code)]
    dnd: bool,
    /// `forge.Preview` hosts — a nested `ForgeView` per id (the Elm model
    /// has no `Entity`. The map holds views directly and `update` routes
    /// `Message::Preview` to them).
    previews: HashMap<String, ForgeView>,
    /// Stateful widgets (combo_box, text_editor, pane_grid, markdown) —
    /// iced borrows their state in `view`, so it lives here, not in the tree.
    widgets: HashMap<String, IcedWidget>,
    /// Whether the document may use capabilities that run host code or touch
    /// paths outside `base_dir` — `forge.Preview` children never inherit it.
    trusted: bool,
    /// `src → (mtime, bytes)` — `view()` runs every frame, so file reads
    /// cache on the file's mtime. iced borrows `self` in `view`, hence
    /// `RefCell`.
    asset_cache: std::cell::RefCell<HashMap<String, (std::time::SystemTime, std::rc::Rc<Vec<u8>>)>>,
    empty_text: Option<String>,
}

impl ForgeView {
    pub fn new(catalogs: Vec<Catalog>) -> Self {
        Self {
            previews: HashMap::new(),
            doc: None,
            theme: Theme::Dark,
            catalogs,
            meta: Json::Object(Default::default()),
            state: Json::Object(Default::default()),
            libraries: Vec::new(),
            hooks: HashMap::new(),
            on_hook: None,
            on_state: None,
            errors: Vec::new(),
            widgets: HashMap::new(),
            base_dir: None,
            trusted: false,
            asset_cache: std::cell::RefCell::new(HashMap::new()),
            pick: false,
            placing: false,
            dnd: false,
            empty_text: None,
        }
    }

    pub fn set_document(&mut self, doc: Document) {
        self.meta = doc_meta(&doc);
        self.doc = Some(doc);
        self.seed_widgets();
        self.previews.clear();
        self.asset_cache.borrow_mut().clear();
    }

    /// Recurses the tree recording which nodes need live widget state.
    fn collect_widget_seeds(&self, node: &Node, path: &str, out: &mut Vec<(String, Seed)>) {
        let seed = match node.element.name.as_str() {
            "ComboBox" => Some(Seed::Combo {
                options: self.prop_list(node, "options"),
                selection: optional(self.prop_text(node, "value")),
            }),
            "TextEditor" => Some(Seed::Editor(self.node_text(node))),
            "PaneGrid" => Some(Seed::Panes(node.children.len().max(1))),
            "Markdown" => Some(Seed::Markdown(self.node_text(node))),
            _ => None,
        };
        if let Some(seed) = seed {
            out.push((path.to_owned(), seed));
        }
        for (i, child) in node.children.iter().enumerate() {
            self.collect_widget_seeds(child, &format!("{path}.{i}"), out);
        }
    }

    /// A list prop (`options: [a, b]`) → strings.
    fn prop_list(&self, node: &Node, name: &str) -> Vec<String> {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::List(items)) => items.iter().map(|v| self.text_of(v)).collect(),
            Some(v) => {
                let one = self.text_of(v);
                if one.is_empty() {
                    Vec::new()
                } else {
                    vec![one]
                }
            }
            None => Vec::new(),
        }
    }

    /// Walks the document once and creates the widget state `view` will
    /// borrow — combo boxes, editors, pane grids, parsed markdown.
    fn seed_widgets(&mut self) {
        let mut seeds = Vec::new();
        if let Some(doc) = &self.doc {
            self.collect_widget_seeds(&doc.root, "0", &mut seeds);
        }
        self.widgets.clear();
        for (key, seed) in seeds {
            let widget = match seed {
                Seed::Combo { options, selection } => IcedWidget::Combo {
                    state: combo_box::State::with_selection(options, selection.as_ref()),
                    selection,
                },
                Seed::Editor(text) => IcedWidget::Editor(text_editor::Content::with_text(&text)),
                Seed::Panes(count) => {
                    let (mut state, first) = pane_grid::State::new(0_usize);
                    for i in 1..count {
                        let _ = state.split(pane_grid::Axis::Horizontal, first, i);
                    }
                    IcedWidget::Panes(state)
                }
                Seed::Markdown(src) => IcedWidget::Markdown(markdown::parse(&src).collect()),
            };
            self.widgets.insert(key, widget);
        }
    }

    pub fn set_state(&mut self, state: Json) {
        self.state = state;
        // Widgets keep values seeded from the old state — rebuild them.
        self.seed_widgets();
    }

    pub fn state(&self) -> &Json {
        &self.state
    }

    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref()
    }

    pub fn update_state(&mut self, path: &Path, value: Json) {
        self.write(path, value);
    }

    /// Applies every write, then fires the state sink once — a streaming
    /// host pays one sink call per batch instead of one per write.
    pub fn update_state_batch(&mut self, writes: &[(Path, Json)]) {
        if writes.is_empty() {
            return;
        }
        for (path, value) in writes {
            set_path(&mut self.state, path, value.clone());
        }
        if let Some(sink) = self.on_state.clone() {
            let state = self.state.clone();
            sink(&state, self);
        }
    }

    pub fn set_empty_text(&mut self, text: Option<String>) {
        self.empty_text = text;
    }

    pub fn set_hook(&mut self, name: impl Into<String>, handler: HookHandler) {
        self.hooks.insert(name.into(), handler);
    }

    pub fn set_sinks(&mut self, on_hook: HookSink, on_state: StateSink) {
        self.on_hook = Some(on_hook);
        self.on_state = Some(on_state);
    }

    /// Inspector prop write-through — `doc.set_prop`.
    pub fn set_node_prop(&mut self, path: &str, name: &str, json: &Json) {
        let value = if json.is_null() {
            None
        } else {
            Some(Value::String(
                json.as_str().unwrap_or(&json.to_string()).to_owned(),
            ))
        };
        if let Some(doc) = self.doc.as_mut() {
            doc.set_prop(path, name, value);
        }
    }

    /// `Style` tab write-through — `doc.set_style`.
    pub fn set_node_style(&mut self, path: &str, name: &str, json: &Json) {
        let value = style_edit_value(json);
        if let Some(doc) = self.doc.as_mut() {
            doc.set_style(path, name, value);
        }
    }

    pub fn report(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }

    pub fn set_base_dir(&mut self, dir: impl Into<std::path::PathBuf>) {
        self.base_dir = Some(dir.into());
    }

    /// Resolves `src` against `base_dir` when relative.
    fn resolve_path(&self, src: &str) -> std::path::PathBuf {
        let path = std::path::Path::new(src);
        if path.is_relative()
            && let Some(base) = &self.base_dir
        {
            return base.join(path);
        }
        path.to_path_buf()
    }

    /// `resolve_path` plus containment for document-driven loads. An
    /// untrusted document's `src` must be relative and must canonicalize to
    /// a regular file under `base_dir` — absolute paths, `..` escapes,
    /// FIFOs and device nodes are rejected. A trusted document
    /// (`set_trusted`) may pass absolute paths and escape `base_dir`.
    /// `None` when `base_dir` is unset on an untrusted view.
    pub fn resolve_contained(&self, src: &str) -> Option<std::path::PathBuf> {
        if std::path::Path::new(src).is_absolute() && !self.trusted {
            return None;
        }
        let path = self.resolve_path(src).canonicalize().ok()?;
        if !self.trusted {
            let base = self.base_dir.as_ref()?.canonicalize().ok()?;
            if !path.starts_with(base) {
                return None;
            }
        }
        path.is_file().then_some(path)
    }

    /// `resolve_contained` plus a size cap — for loaders that buffer the
    /// whole file, so a huge file in the project dir cannot exhaust memory.
    pub fn resolve_contained_sized(
        &self,
        src: &str,
        max_bytes: u64,
    ) -> Option<std::path::PathBuf> {
        let path = self.resolve_contained(src)?;
        let len = path.metadata().ok()?.len();
        (len <= max_bytes).then_some(path)
    }

    /// Marks this view's document as host-trusted. Trusted documents may
    /// pass absolute paths and escape `base_dir` in `resolve_contained`.
    /// `forge.Preview` children stay untrusted.
    pub fn set_trusted(&mut self, trusted: bool) {
        self.trusted = trusted;
    }

    /// Whether this view's document may use capabilities that run host code.
    pub fn is_trusted(&self) -> bool {
        self.trusted
    }

    /// Protocol-parity no-ops.
    pub fn set_pick(&mut self, pick: bool) {
        self.pick = pick;
        self.placing = false;
    }
    pub fn set_placing(&mut self, placing: bool) {
        self.pick = placing;
        self.placing = placing;
    }
    pub fn set_dnd(&mut self, dnd: bool) {
        self.dnd = dnd;
    }

    /// Fires a registered hook by name, bubbling to the host's sink when this
    /// view doesn't handle it.
    pub fn fire_call(&mut self, name: &str, args: Vec<String>) {
        if let Some(handler) = self.hooks.get(name).cloned() {
            handler(&args, self);
        } else if let Some(sink) = self.on_hook.clone() {
            sink(&format!("{}({})", name, args.join(", ")), self);
        }
    }

    pub fn register_library(&mut self, lib: impl ForgeLibrary + 'static) {
        if let Some(cat) = lib.catalog().cloned() {
            self.catalogs.push(cat);
        }
        self.libraries.push(Rc::new(lib));
    }

    pub fn take_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.errors)
    }

    // ── state + value helpers (same semantics as the other twins) ───────────

    fn write(&mut self, path: &Path, value: Json) {
        set_path(&mut self.state, path, value);
        if let Some(sink) = self.on_state.clone() {
            let state = self.state.clone();
            sink(&state, self);
        }
    }

    fn lookup(&self, path: &Path) -> Option<&Json> {
        lookup_path(&self.meta, &self.state, path)
    }

    fn json_text(&self, path: &Path) -> String {
        self.lookup(path)
            .map(|j| match j {
                Json::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    }

    fn text_of(&self, value: &Value) -> String {
        match value {
            Value::String(s) => s.clone(),
            Value::Number { value, unit } => match unit {
                Some(Unit::Px) => format!("{value}px"),
                Some(Unit::Percent) => format!("{value}%"),
                Some(Unit::Fr) => format!("{value}fr"),
                Some(Unit::Rem) => format!("{value}rem"),
                None => format!("{value}"),
            },
            Value::Bool(b) => b.to_string(),
            Value::Binding { path, .. } => self.json_text(path),
            Value::Interpolated(segments) => segments
                .iter()
                .map(|seg| match seg {
                    Segment::Text(t) => t.clone(),
                    Segment::Binding(p) => self.json_text(p),
                })
                .collect(),
            _ => String::new(),
        }
    }

    fn prop_text(&self, node: &Node, name: &str) -> String {
        node.props
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| self.text_of(v))
            .unwrap_or_default()
    }

    fn prop_bool(&self, node: &Node, name: &str, fallback: bool) -> bool {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::Bool(b)) => *b,
            Some(Value::Binding { path, .. }) => self
                .lookup(path)
                .and_then(Json::as_bool)
                .unwrap_or(fallback),
            _ => fallback,
        }
    }

    fn num(&self, node: &Node, name: &str, fallback: f64) -> f64 {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::Number { value, .. }) => *value,
            Some(Value::Binding { path, .. }) => {
                self.lookup(path).and_then(Json::as_f64).unwrap_or(fallback)
            }
            _ => fallback,
        }
    }

    fn binding_of(node: &Node, name: &str) -> Option<Path> {
        node.props
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| match v {
                Value::Binding { path, .. } => Some(path.clone()),
                _ => None,
            })
    }

    fn node_text(&self, node: &Node) -> String {
        if let Some(v) = &node.content {
            let text = self.text_of(v);
            if !text.is_empty() {
                return text;
            }
        }
        let label = self.prop_text(node, "label");
        if !label.is_empty() {
            return label;
        }
        self.prop_text(node, "text")
    }

    /// `on <event>` bindings for a node — `(handler, args)` per binding.
    /// A `token:` prop resolves now and leads the args so hosts can
    /// correlate the event with the value they handed out (#180).
    fn events_for(&self, node: &Node, event: &str) -> Vec<(String, Vec<String>)> {
        let token = self.prop_text(node, "token");
        node.events
            .iter()
            .filter(|e| e.event == event)
            .map(|e| {
                let mut args: Vec<String> =
                    e.handler.args.iter().map(|a| self.text_of(a)).collect();
                if !token.is_empty() {
                    args.insert(0, token.clone());
                }
                (e.handler.name.clone(), args)
            })
            .collect()
    }

    /// Host→doc error channel (#180) — fires `on error:` bindings on the
    /// node whose `token:` matches, then the root node's, passing
    /// `(token, message)` args. Unclaimed errors land in `take_errors`.
    pub fn push_error(&mut self, token: &str, message: &str) {
        let Some(doc) = &self.doc else { return };
        let mut targets = Vec::new();
        let mut stack = vec![&doc.root];
        while let Some(node) = stack.pop() {
            if !token.is_empty() && self.prop_text(node, "token") == token {
                targets.push(node);
            }
            stack.extend(node.children.iter());
        }
        if !targets.iter().any(|n| std::ptr::eq(*n, &doc.root)) {
            targets.push(&doc.root);
        }
        let calls: Vec<(String, Vec<String>)> = targets
            .into_iter()
            .flat_map(|node| {
                node.events
                    .iter()
                    .filter(|e| e.event == "error")
                    .map(|e| {
                        (
                            e.handler.name.clone(),
                            vec![token.to_owned(), message.to_owned()],
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        if calls.is_empty() {
            self.report(format!("error[{token}]: {message}"));
            return;
        }
        for (name, args) in calls {
            self.fire_call(&name, args);
        }
    }

    // ── Elm render ───────────────────────────────────────────────────────────

    /// iced `update` — a widget message routes into hooks or a state write.
    /// The `forge.Preview` host for `id`, creating the nested view on first use.
    /// The child shares the parent's registered libraries so `alias.Name`
    /// elements render inside previews too.
    pub fn preview(&mut self, id: &str) -> &mut ForgeView {
        let catalogs = self.catalogs.clone();
        let libraries = self.libraries.clone();
        self.previews.entry(id.to_owned()).or_insert_with(|| {
            let mut view = ForgeView::new(catalogs);
            view.libraries = libraries;
            view
        })
    }

    /// Sets the document a `forge.Preview` renders.
    pub fn set_preview_document(&mut self, id: &str, doc: Document) {
        self.preview(id).set_document(doc);
    }

    pub fn update(&mut self, msg: Message) {
        if let Message::Preview { id, msg } = msg {
            if let Some(view) = self.previews.get_mut(&id) {
                view.update(*msg);
            }
            return;
        }
        match msg {
            Message::Preview { .. } => unreachable!("routed above"),
            Message::Hooks(calls) => {
                for (name, args) in calls {
                    self.fire_call(&name, args);
                }
            }
            Message::Input(path, value) => {
                if let Ok(path) = forge_spec::value::parse_path(&path) {
                    self.write(&path, Json::String(value));
                }
            }
            Message::Toggle(path, checked) => {
                if let Ok(path) = forge_spec::value::parse_path(&path) {
                    self.write(&path, Json::Bool(checked));
                }
            }
            Message::Slide(path, value) => {
                if let Ok(path) = forge_spec::value::parse_path(&path) {
                    self.write(&path, Json::from(value));
                }
            }
            Message::Combo(key, value, bound) => {
                if let Some(IcedWidget::Combo { selection, .. }) = self.widgets.get_mut(&key) {
                    *selection = Some(value.clone());
                }
                if let Some(bound) = bound {
                    if let Ok(path) = forge_spec::value::parse_path(&bound) {
                        self.write(&path, Json::String(value));
                    }
                }
            }
            Message::Edit(key, action, bound) => {
                let edited = if let Some(IcedWidget::Editor(content)) = self.widgets.get_mut(&key) {
                    content.perform(action);
                    Some(content.text())
                } else {
                    None
                };
                if let (Some(text), Some(bound)) = (edited, bound) {
                    if let Ok(path) = forge_spec::value::parse_path(&bound) {
                        self.write(&path, Json::String(text));
                    }
                }
            }
            Message::PaneDrop(key, pane, target) => {
                if let Some(IcedWidget::Panes(state)) = self.widgets.get_mut(&key) {
                    state.drop(pane, target);
                }
            }
            Message::PaneResize(key, split, ratio) => {
                if let Some(IcedWidget::Panes(state)) = self.widgets.get_mut(&key) {
                    state.resize(split, ratio);
                }
            }
            Message::Noop => {}
        }
    }

    /// iced `view` — the document as an `Element<Message>` tree.
    pub fn view(&self) -> Element<'_, Message> {
        if let Some(doc) = &self.doc {
            self.render_node(&doc.root, "0")
        } else if let Some(label) = &self.empty_text {
            container(text(label.clone()))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        } else {
            column![].into()
        }
    }

    fn render_node<'a>(&'a self, node: &'a Node, path: &str) -> Element<'a, Message> {
        if node.element.namespace.as_deref() == Some("forge") {
            if node.element.name == "Preview" {
                let id = self.prop_text(node, "id");
                let id = if id.is_empty() {
                    "preview".to_owned()
                } else {
                    id
                };
                if let Some(view) = self.previews.get(&id) {
                    if let Some(doc) = view.doc.as_ref() {
                        let nested = view.render_node(&doc.root, "0");
                        return nested.map(move |m| Message::Preview {
                            id: id.clone(),
                            msg: Box::new(m),
                        });
                    }
                }
            }
            return iced::widget::container(iced::widget::text(format!(
                "forge.{} — unsupported",
                node.element.name
            )))
            .into();
        }
        if node.element.namespace.is_some() {
            // `use:`/`forge` non-Preview elements — ForgeLibrary is GPUI-typed.
            // Iced shows a placeholder rather than silently rendering the
            // base's equivalent.
            return iced::widget::container(iced::widget::text(format!(
                "{}.{} — namespaced elements need a GPUI host",
                node.element.namespace.as_deref().unwrap_or("?"),
                node.element.name
            )))
            .into();
        }
        match node.element.name.as_str() {
            "VStack" => {
                let children = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")));
                column(children).spacing(8).padding(10).into()
            }
            "HStack" => {
                let children = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")));
                row(children).spacing(8).padding(10).into()
            }
            "Container" => {
                let children = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")));
                container(column(children).spacing(8)).padding(10).into()
            }
            "Scrollable" => {
                let children = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")));
                scrollable(column(children).spacing(8)).into()
            }
            "Text" | "Title" => {
                let mut t = text(self.node_text(node));
                if node.element.name == "Title" {
                    t = t.size(24);
                }
                t.into()
            }
            "Button" => {
                let calls = self.events_for(node, "click");
                let mut btn = button(text(self.node_text(node)));
                if !calls.is_empty() {
                    btn = btn.on_press(Message::Hooks(calls));
                }
                btn.into()
            }
            "Input" | "TextInput" => {
                let placeholder = self.prop_text(node, "placeholder");
                let value = self.prop_text(node, "value");
                let binding = Self::binding_of(node, "value");
                let mut input = text_input(&placeholder, &value);
                if let Some(path) = binding {
                    input = input.on_input(move |v| Message::Input(path_to_string(&path), v));
                }
                input.into()
            }
            "Checkbox" | "Switch" => {
                let checked = self.prop_bool(node, "checked", false);
                let label = self.node_text(node);
                let binding = Self::binding_of(node, "checked");
                if node.element.name == "Checkbox" {
                    let mut cb = checkbox(checked).label(label);
                    if let Some(path) = binding {
                        cb = cb.on_toggle(move |v| Message::Toggle(path_to_string(&path), v));
                    }
                    cb.into()
                } else {
                    let mut t = toggler(checked).label(label);
                    if let Some(path) = binding {
                        t = t.on_toggle(move |v| Message::Toggle(path_to_string(&path), v));
                    }
                    t.into()
                }
            }
            "Slider" => {
                let value = self.num(node, "value", 0.0) as f32;
                let binding = Self::binding_of(node, "value");
                let mut s = slider(0.0..=100.0, value, move |v| {
                    Message::Slide(binding.as_ref().map(path_to_string).unwrap_or_default(), v)
                });
                let label = self.prop_text(node, "label");
                if !label.is_empty() {
                    return column![text(label), s].into();
                }
                let _ = &mut s;
                s.into()
            }
            "Progress" => {
                let value = self.num(node, "value", 0.0) as f32;
                progress_bar(0.0..=100.0, value).into()
            }
            "KeyedColumn" => {
                let children = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")));
                column(children).spacing(8).padding(10).into()
            }
            "Stack" => {
                let children = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")))
                    .collect::<Vec<_>>();
                IcedStack::from_vec(children).into()
            }
            "Space" => space::vertical().height(12.0).into(),
            "Rule" => rule::horizontal(1).into(),
            "VerticalSlider" => {
                let value = self.num(node, "value", 0.0) as f32;
                let binding = Self::binding_of(node, "value");
                vertical_slider(0.0..=100.0, value, move |v| {
                    Message::Slide(binding.as_ref().map(path_to_string).unwrap_or_default(), v)
                })
                .into()
            }
            "Radio" => {
                let items = node
                    .children
                    .iter()
                    .map(|c| self.node_text(c))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                let items = if items.is_empty() {
                    vec![self.node_text(node)]
                } else {
                    items
                };
                column(
                    items
                        .into_iter()
                        .enumerate()
                        .map(|(i, label)| {
                            radio(label, i, Some(0), move |_| Message::Hooks(Vec::new())).into()
                        })
                        .collect::<Vec<Element<'_, Message>>>(),
                )
                .spacing(4)
                .into()
            }
            "PickList" => {
                let options = node
                    .children
                    .iter()
                    .map(|c| self.node_text(c))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                let options = if options.is_empty() {
                    vec![self.node_text(node)]
                } else {
                    options
                };
                pick_list(options, None::<String>, |v| {
                    Message::Input("pick".to_string(), v)
                })
                .into()
            }
            "Table" => {
                // Each child renders as a row of its own children — the iced
                // widget set has no table, so compose one out of rows.
                let rows =
                    node.children
                        .iter()
                        .enumerate()
                        .map(|(ri, r)| {
                            if r.children.is_empty() {
                                row![self.render_node(r, &format!("{path}.{ri}"))]
                                    .spacing(12)
                                    .into()
                            } else {
                                row(r.children.iter().enumerate().map(|(ci, c)| {
                                    self.render_node(c, &format!("{path}.{ri}.{ci}"))
                                }))
                                .spacing(12)
                                .into()
                            }
                        })
                        .collect::<Vec<Element<'_, Message>>>();
                column(rows).spacing(6).into()
            }
            "MouseArea" => {
                let calls = self.events_for(node, "click");
                let content = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")))
                    .collect::<Vec<_>>()
                    .pop()
                    .unwrap_or_else(|| text("").into());
                let mut m = mouse_area(content);
                if !calls.is_empty() {
                    m = m.on_press(Message::Hooks(calls));
                }
                m.into()
            }
            "Tooltip" => {
                let tip = self.prop_text(node, "tip");
                let position = match self.prop_text(node, "position").as_str() {
                    "bottom" => iced::widget::tooltip::Position::Bottom,
                    "left" => iced::widget::tooltip::Position::Left,
                    "right" => iced::widget::tooltip::Position::Right,
                    _ => iced::widget::tooltip::Position::Top,
                };
                let content = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.render_node(c, &format!("{path}.{i}")))
                    .collect::<Vec<_>>()
                    .pop()
                    .unwrap_or_else(|| text("").into());
                tooltip(content, text(tip), position).into()
            }
            "ComboBox" => {
                let Some(IcedWidget::Combo { state, selection }) = self.widgets.get(path) else {
                    return text(format!("ComboBox — missing widget state at {path}")).into();
                };
                let key = path.to_owned();
                let bind = Self::binding_of(node, "value").map(|p| path_to_string(&p));
                combo_box(
                    state,
                    &self.prop_text(node, "placeholder"),
                    selection.as_ref(),
                    move |v| Message::Combo(key.clone(), v, bind.clone()),
                )
                .into()
            }
            "TextEditor" => {
                let Some(IcedWidget::Editor(content)) = self.widgets.get(path) else {
                    return text(format!("TextEditor — missing widget state at {path}")).into();
                };
                let key = path.to_owned();
                let bind = Self::binding_of(node, "value").map(|p| path_to_string(&p));
                let mut editor = text_editor(content)
                    .on_action(move |a| Message::Edit(key.clone(), a, bind.clone()));
                editor = editor.min_height(60.0);
                let h = self.num(node, "height", 0.0);
                if h > 0.0 {
                    editor = editor.height(Length::Fixed(h as f32));
                }
                editor.into()
            }
            "PaneGrid" => {
                let Some(IcedWidget::Panes(state)) = self.widgets.get(path) else {
                    return text(format!("PaneGrid — missing widget state at {path}")).into();
                };
                let key = path.to_owned();
                let view_key = key.clone();
                let drag_key = key.clone();
                let resize_key = key;
                let grid = pane_grid::PaneGrid::new(state, move |_pane, &i, _max| {
                    let content = node
                        .children
                        .get(i)
                        .map(|c| self.render_node(c, &format!("{view_key}.{i}")))
                        .unwrap_or_else(|| text("").into());
                    pane_grid::Content::new(content)
                })
                .spacing(6)
                .on_drag(move |event| {
                    if let pane_grid::DragEvent::Dropped { pane, target } = event {
                        Message::PaneDrop(drag_key.clone(), pane, target)
                    } else {
                        Message::Noop
                    }
                })
                .on_resize(4, move |event| {
                    Message::PaneResize(resize_key.clone(), event.split, event.ratio)
                });
                container(grid)
                    .padding(4)
                    .height(Length::FillPortion(1))
                    .into()
            }
            "Markdown" => {
                let Some(IcedWidget::Markdown(items)) = self.widgets.get(path) else {
                    return text(format!("Markdown — missing widget state at {path}")).into();
                };
                markdown::view(items.iter(), self.theme.clone())
                    .map(|_uri| Message::Noop)
                    .into()
            }
            "Canvas" => canvas(LabelCanvas {
                label: self.node_text(node),
            })
            .width(Length::Fill)
            .height(Length::Fixed(self.num(node, "height", 120.0) as f32))
            .into(),
            "Image" => {
                let src = self.prop_text(node, "src");
                match self.asset_bytes(&src) {
                    Some(bytes) => iced::widget::image(image::Handle::from_bytes((*bytes).clone()))
                        .content_fit(match self.prop_text(node, "fit").as_str() {
                            "cover" => iced::ContentFit::Cover,
                            "fill" => iced::ContentFit::Fill,
                            "none" => iced::ContentFit::None,
                            "scale-down" => iced::ContentFit::ScaleDown,
                            _ => iced::ContentFit::Contain,
                        })
                        .into(),
                    None => self.asset_placeholder(node, "Image", &src),
                }
            }
            "Svg" => {
                let src = self.prop_text(node, "src");
                match self.asset_bytes(&src) {
                    Some(bytes) => svg(svg::Handle::from_memory((*bytes).clone())).into(),
                    None => self.asset_placeholder(node, "Svg", &src),
                }
            }
            _ => {
                let msg = format!("{} — no iced renderer", node.element.name);
                text(msg).into()
            }
        }
    }

    /// `src:` → bytes — `data:` URIs inline, or a contained file under
    /// `base_dir` (native preview). Remote URLs are not fetched by this
    /// renderer. File reads cache on `(src, mtime)` — `view()` runs every
    /// frame, so the disk read happens only when the file changes.
    fn asset_bytes(&self, src: &str) -> Option<Rc<Vec<u8>>> {
        if let Some(rest) = src.strip_prefix("data:") {
            let (meta, data) = rest.split_once(',')?;
            if meta.ends_with(";base64") {
                return decode_base64(data).map(Rc::new);
            }
            return Some(Rc::new(data.as_bytes().to_vec()));
        }
        if src.starts_with("http://") || src.starts_with("https://") {
            return None;
        }
        let path = self.resolve_contained_sized(src, ASSET_FILE_MAX)?;
        let mtime = path.metadata().ok()?.modified().ok()?;
        if let Some((seen, bytes)) = self.asset_cache.borrow().get(src)
            && *seen == mtime
        {
            return Some(bytes.clone());
        }
        let bytes = Rc::new(std::fs::read(&path).ok()?);
        self.asset_cache
            .borrow_mut()
            .insert(src.to_owned(), (mtime, bytes.clone()));
        Some(bytes)
    }

    fn asset_placeholder<'a>(
        &'a self,
        node: &'a Node,
        kind: &str,
        src: &str,
    ) -> Element<'a, Message> {
        let why = if src.is_empty() {
            format!("{kind} — set src: to a file or data: URI")
        } else {
            format!("{kind} — cannot load {src} (remote URLs need the GPUI canvas)")
        };
        let label = self.node_text(node);
        container(column![
            text(why),
            if label.is_empty() {
                text("")
            } else {
                text(label)
            }
        ])
        .padding(10)
        .into()
    }
}

/// `Path` → the `a.b` string a `Message` carries — `parse_path` reads it back.
fn path_to_string(path: &Path) -> String {
    path.0
        .iter()
        .map(|s| match s {
            forge_spec::PathSegment::Field(f) => f.clone(),
            forge_spec::PathSegment::Index(i) => i.to_string(),
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// Decodes a `data:` URI payload. No dep — only this crate's `Image`/`Svg`
/// arms call it.
fn decode_base64(data: &str) -> Option<Vec<u8>> {
    let table = |b: u8| -> u8 {
        match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => 255,
        }
    };
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let mut quad = [0u8; 4];
    let mut qlen = 0;
    for &b in data.as_bytes() {
        if b == b'=' || b == b'\n' || b == b'\r' || b == b' ' {
            continue;
        }
        let v = table(b);
        if v == 255 {
            return None;
        }
        quad[qlen] = v;
        qlen += 1;
        if qlen == 4 {
            out.push((quad[0] << 2) | (quad[1] >> 4));
            out.push((quad[1] << 4) | (quad[2] >> 2));
            out.push((quad[2] << 6) | quad[3]);
            qlen = 0;
        }
    }
    match qlen {
        3 => {
            out.push((quad[0] << 2) | (quad[1] >> 4));
            out.push((quad[1] << 4) | (quad[2] >> 2));
        }
        2 => out.push((quad[0] << 2) | (quad[1] >> 4)),
        _ => {}
    }
    Some(out)
}

/// `Canvas` — draws the node's label inside a bordered region.
struct LabelCanvas {
    label: String,
}

impl canvas::Program<Message> for LabelCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.stroke_rectangle(
            Point::ORIGIN,
            bounds.size(),
            canvas::Stroke::default()
                .with_color(theme.extended_palette().background.weak.color)
                .with_width(1.0),
        );
        if !self.label.is_empty() {
            frame.fill_text(canvas::Text {
                content: self.label.clone(),
                position: frame.center(),
                color: theme.extended_palette().background.base.text,
                size: Pixels(14.0),
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_of(yaml: &str) -> ForgeView {
        let (doc, diags) = crate::check::check(yaml, "iced", &crate::check::catalogs());
        assert!(doc.is_some(), "parse failed: {diags:?}");
        let mut v = ForgeView::new(crate::check::catalogs());
        v.set_document(doc.unwrap());
        v
    }

    #[test]
    fn minimal_text_renders() {
        let v = view_of(
            "forge: \"1.0\"\nbase: iced\nroot:\n  VStack:\n  children:\n    - Text: \"hello\"\n",
        );
        let _el = v.view();
    }

    #[test]
    fn editor_svg_panes_render() {
        let v = view_of(
            r#"forge: "1.0"
base: iced
state:
  notes: string
root:
  VStack:
  children:
    - TextEditor:
      value: bind $notes
      height: 80
    - Svg:
      src: "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><circle cx='16' cy='16' r='14' fill='#0a84ff'/></svg>"
    - PaneGrid:
      children:
        - Text: "left"
        - Text: "right"
    - Text: "tail"
"#,
        );
        let _el = v.view();
    }

    #[test]
    fn showcase_renders() {
        let v = view_of(include_str!(
            "../../../../examples/showcases/iced-showcase.forge.yaml"
        ));
        let _el = v.view();
    }
}
