//! `ForgeView` for the bezel base — bezel-gpui (Zed f16f96) + bezel-ui (#94).
//!
//! Same public contract as the gpui-kit twin: hosts drive `set_document`,
//! `update_state`, `fire_call`, `preview`, pick/place/dnd flags and sinks
//! identically. Element rendering maps the guise catalog onto guise widgets
//! where their API is stable and gpui primitives elsewhere — `forge.*`
//! intrinsics and two-way input widgets are stubs until the adapter port.

use crate::render::{
    KeyedCache, bind_salt, doc_meta, get_path, lookup_path, set_path, style_edit_value,
};
use ::bezel::gpui;
use ::bezel::gpui::prelude::*;
use ::bezel::gpui::*;
use forge_spec::catalog::Catalog;
use forge_spec::{Document, Entries, Node, Path, Segment, Unit, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// Called with `hook(args)` when an event fires and no hook is registered for its name.
pub type HookSink = Rc<dyn Fn(&str, &mut ForgeView, &mut Context<ForgeView>)>;
/// Called with the whole view state after a two-way binding writes to it.
pub type StateSink = Rc<dyn Fn(&Json, &mut ForgeView, &mut Context<ForgeView>)>;
/// Rust logic behind `on <event>: name(args)` — the hook registry.
pub type HookHandler = Rc<dyn Fn(&[String], &mut ForgeView, &mut Context<ForgeView>)>;

use serde_json::Value as Json;

gpui::actions!(gpui_forge_runtime, [CancelPick]);

/// A drag payload: `Component` comes from palette items (`insert_component`
/// handlers), `Node` from existing document nodes (reparent drags).
pub enum ForgeDrag {
    Component(String),
    Node(String),
}

/// Panics caught inside `update` calls where the view itself is unreachable — a
/// double-leased entity can't be updated to report its own error. Drained by
/// `take_errors` on the next paint.
static PENDING_ERRORS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// `weak.update` wrapped in `catch_unwind` — a reentrant entity update panics
/// inside gpui, and this converts it into a reported error instead of a crash.
fn try_update<F, R>(weak: &WeakEntity<ForgeView>, cx: &mut App, what: &str, f: F) -> Result<R, ()>
where
    F: FnOnce(&mut ForgeView, &mut Context<ForgeView>) -> R,
{
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        weak.update(cx, f).map_err(|_| ())
    }));
    match result {
        Ok(result) => result,
        Err(payload) => {
            let detail = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "unknown panic".to_owned());
            let weak = weak.clone();
            let what = what.to_owned();
            cx.defer(move |cx| {
                weak.update(cx, |view, cx| {
                    view.report(format!("{what} failed: {detail}"));
                    cx.notify();
                })
                .ok();
            });
            Err(())
        }
    }
}

/// An external element library plugged into the runtime — alias + catalog + a
/// render shim for `alias.Name` elements (the adapter contract).
pub trait ForgeLibrary {
    /// The `use:` alias this library handles (e.g. "ely" for `ely.VideoPlayer`).
    fn alias(&self) -> &'static str;
    /// The library's catalog manifest, merged into the view's catalogs on
    /// registration so validation/props resolve.
    fn catalog(&self) -> Option<&Catalog> {
        None
    }
    /// Renders `alias.<element>`. `None` falls through to the unknown-element
    /// placeholder.
    fn render(
        &self,
        node: &Node,
        key: &str,
        view: &ForgeView,
        window: &mut Window,
        cx: &mut Context<ForgeView>,
    ) -> Option<AnyElement>;
    /// `view` (`ForgeView::id`) starts a render pass — sweep keyed caches,
    /// dropping entities whose nodes left the tree. Stateless libraries
    /// ignore it.
    fn end_frame(&self, _view: u64, _window: &mut Window, _cx: &mut Context<ForgeView>) {}
    /// `view`'s document or state was replaced — drop every cached entity
    /// for it. Stateless libraries ignore it.
    fn reset_view(&self, _view: u64) {}
}

// A fixed dark palette — guise's Theme installs a global, but primitive divs
// need literal colors. These match the zinc/blue scheme Studio uses.
const BG: u32 = 0x18181b;
const PANEL: u32 = 0x27272a;
const BORDER: u32 = 0x3f3f46;
const FG: u32 = 0xf4f4f5;
const MUTED: u32 = 0xa1a1aa;

pub struct ForgeView {
    doc: Option<Document>,
    /// The document's `meta:` map — `{$meta.k}` bindings resolve against it.
    meta: Json,
    pub catalogs: Vec<Catalog>,
    state: Json,
    previews: KeyedCache<Entity<ForgeView>>,
    pub libraries: Vec<Rc<dyn ForgeLibrary>>,
    hooks: HashMap<String, HookHandler>,
    on_hook: Option<HookSink>,
    on_state: Option<StateSink>,
    /// Render-time problems surfaced for the host — `take_errors` drains them.
    errors: Vec<String>,
    /// The directory of the document this view renders — `src` paths resolve
    /// relative to it.
    base_dir: Option<std::path::PathBuf>,
    /// Element-picker mode (staged — the overlay lands with the adapter port).
    pick: bool,
    /// Click-to-place mode.
    placing: bool,
    /// Drag & drop enabled on rendered nodes.
    dnd: bool,
    /// Shown while there is no document (e.g. inside `forge.Preview`).
    empty_text: Option<String>,
    /// Per-key `TextField` entities — the doc re-renders but input state
    /// persists between paints (the kit base's `inputs` contract).
    inputs: KeyedCache<Entity<::bezel::ui::input::TextField>>,
    /// Widget subscriptions under the entity's cache key — a rebuild
    /// replaces them, a `set_state` clears them (the L1 leak fix).
    subscriptions: HashMap<String, Vec<Subscription>>,
    /// This view's process-unique id — partitions `KeyedCache` entries.
    view_id: u64,
    /// guise requires `Theme::init` before any component paints — done lazily
    /// on first render, the first place a `&mut App` exists.
    theme_ready: bool,
}

impl ForgeView {
    pub fn new(catalogs: Vec<Catalog>) -> Self {
        Self {
            doc: None,
            catalogs,
            meta: Json::Object(Default::default()),
            state: Json::Object(Default::default()),
            previews: KeyedCache::default(),
            libraries: Vec::new(),
            hooks: HashMap::new(),
            on_hook: None,
            on_state: None,
            errors: Vec::new(),
            base_dir: None,
            pick: false,
            placing: false,
            dnd: false,
            empty_text: None,
            inputs: KeyedCache::default(),
            subscriptions: HashMap::new(),
            view_id: crate::render::next_view_id(),
            theme_ready: false,
        }
    }

    pub fn set_document(&mut self, doc: Document, cx: &mut Context<Self>) {
        self.meta = doc_meta(&doc);
        self.doc = Some(doc);
        self.reset_widget_caches();
        cx.notify();
    }

    pub fn set_state(&mut self, state: Json, cx: &mut Context<Self>) {
        self.state = state;
        self.reset_widget_caches();
        cx.notify();
    }

    /// This view's id — adapter caches partition by it.
    pub fn id(&self) -> u64 {
        self.view_id
    }

    /// Clears every keyed widget cache with its subscriptions — a reload
    /// must not keep entities bound to stale paths or `on:` handlers an
    /// edit removed.
    fn reset_widget_caches(&mut self) {
        self.inputs.reset(self.view_id);
        self.previews.reset(self.view_id);
        self.subscriptions.clear();
        for lib in &self.libraries {
            lib.reset_view(self.view_id);
        }
    }

    /// Pushes a widget subscription under its entity's cache key, so a
    /// rebuild replaces it instead of accumulating.
    fn push_sub(&mut self, key: &str, sub: Subscription) {
        self.subscriptions
            .entry(key.to_owned())
            .or_default()
            .push(sub);
    }

    /// Frame-start sweep — keyed caches (this view's and the libraries')
    /// drop entities whose nodes left the tree last pass, with the
    /// subscriptions that watched them.
    fn sweep_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A preview holding a document survives its node leaving the
        // tree — the host owns the reload. Empty views still evict.
        self.previews
            .sweep_keep(self.view_id, |p| p.read(cx).doc.is_some(), |_, _| {});
        self.inputs.sweep_with(self.view_id, |k, _| {
            self.subscriptions.remove(k);
        });
        for lib in &self.libraries {
            lib.end_frame(self.view_id, window, cx);
        }
    }

    /// The view state that bindings read from and write to.
    pub fn state(&self) -> &Json {
        &self.state
    }

    /// The parsed document this view renders, if any.
    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref()
    }

    /// Drops a cached input so the next render rebuilds it from bound state.
    /// Its subscriptions drop with it.
    pub fn reset_inputs(&mut self, key: &str) {
        self.inputs.remove(self.view_id, key);
        self.subscriptions.remove(key);
    }

    /// Writes `value` at `path` in the view state.
    pub fn update_state(&mut self, path: &Path, value: Json, cx: &mut Context<Self>) {
        self.write(path, value, cx);
    }

    /// Applies every write, then fires the sink and notifies once — a
    /// streaming host pays one render per batch instead of one per write.
    pub fn update_state_batch(&mut self, writes: &[(Path, Json)], cx: &mut Context<Self>) {
        if writes.is_empty() {
            return;
        }
        for (path, value) in writes {
            set_path(&mut self.state, path, value.clone());
        }
        if let Some(sink) = self.on_state.clone() {
            let state = self.state.clone();
            sink(&state, self, cx);
        }
        cx.notify();
    }

    /// Text displayed while the view has no document (used by `forge.Preview`).
    pub fn set_empty_text(&mut self, text: Option<String>) {
        self.empty_text = text;
    }

    /// Registers `handler` for `on <event>: name(args)` bindings. Handlers may
    /// edit this view freely. Unregistered names report to the hook sink.
    pub fn set_hook(&mut self, name: impl Into<String>, handler: HookHandler) {
        self.hooks.insert(name.into(), handler);
    }

    /// The `forge.Preview` host for `id`, creating the nested view on first use.
    /// The child shares the parent's registered libraries so `alias.Name`
    /// elements render inside previews too.
    pub fn preview(&mut self, id: &str, cx: &mut Context<Self>) -> Entity<ForgeView> {
        let catalogs = self.catalogs.clone();
        let libraries = self.libraries.clone();
        self.previews
            .get_or_insert(self.view_id, id, || {
                cx.new(|_| {
                    let mut view = ForgeView::new(catalogs);
                    view.libraries = libraries;
                    view
                })
            })
            .clone()
    }

    /// Sets the document a `forge.Preview` renders.
    pub fn set_preview_document(&mut self, id: &str, doc: Document, cx: &mut Context<Self>) {
        self.preview(id, cx)
            .update(cx, |view, cx| view.set_document(doc, cx));
    }

    pub fn set_sinks(&mut self, on_hook: HookSink, on_state: StateSink) {
        self.on_hook = Some(on_hook);
        self.on_state = Some(on_state);
    }

    /// Inspector prop write-through — `doc.set_prop`.
    pub fn set_node_prop(&mut self, path: &str, name: &str, json: &Json, cx: &mut Context<Self>) {
        let value = if json.is_null() {
            None
        } else {
            Some(Value::String(
                json.as_str().unwrap_or(&json.to_string()).to_owned(),
            ))
        };
        if let Some(doc) = self.doc.as_mut() {
            doc.set_prop(path, name, value);
            cx.notify();
        }
    }

    /// `Style` tab write-through — `doc.set_style`.
    pub fn set_node_style(&mut self, path: &str, name: &str, json: &Json, cx: &mut Context<Self>) {
        let value = style_edit_value(json);
        if let Some(doc) = self.doc.as_mut() {
            doc.set_style(path, name, value);
            cx.notify();
        }
    }

    /// Records a render-time problem — surfaced to the host next paint.
    pub fn report(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }

    /// Sets the directory the current document lives in — relative `src` paths
    /// resolve against it.
    pub fn set_base_dir(&mut self, dir: impl Into<std::path::PathBuf>) {
        self.base_dir = Some(dir.into());
    }

    /// Element-picker mode — rendered nodes report `document.selected` (staged).
    pub fn set_pick(&mut self, pick: bool, cx: &mut Context<Self>) {
        self.pick = pick;
        self.placing = false;
        cx.notify();
    }

    /// Click-to-place mode — the click reports `studio.drop_target` and fires
    /// `place_component` (staged).
    pub fn set_placing(&mut self, placing: bool, cx: &mut Context<Self>) {
        self.pick = placing;
        self.placing = placing;
        cx.notify();
    }

    /// Enables drag & drop on rendered nodes (staged).
    pub fn set_dnd(&mut self, dnd: bool, cx: &mut Context<Self>) {
        self.dnd = dnd;
        cx.notify();
    }

    /// Fires a registered hook by name, bubbling to the host's sink when this
    /// view doesn't handle it — the shared path for events and drops. Public
    /// so hosts can trigger doc events programmatically (tests, IPC).
    pub fn fire_call(&mut self, name: &str, args: Vec<String>, cx: &mut Context<Self>) {
        if let Some(handler) = self.hooks.get(name).cloned() {
            handler(&args, self, cx);
        } else if let Some(sink) = self.on_hook.clone() {
            sink(&format!("{}({})", name, args.join(", ")), self, cx);
        }
    }

    /// Host→doc error channel (#180) — fires `on error:` bindings on the
    /// node whose `token:` matches, then the root node's, passing
    /// `(token, message)` args. Unclaimed errors land in `take_errors`.
    pub fn push_error(&mut self, token: &str, message: &str, cx: &mut Context<Self>) {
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
            cx.notify();
            return;
        }
        for (name, args) in calls {
            self.fire_call(&name, args, cx);
        }
    }

    /// Registers a namespaced-element library: its catalog is merged for
    /// validation/props and `alias.<name>` elements render through it.
    pub fn register_library(&mut self, lib: impl ForgeLibrary + 'static) {
        if let Some(cat) = lib.catalog().cloned() {
            self.catalogs.push(cat);
        }
        self.libraries.push(Rc::new(lib));
    }

    /// Drains accumulated errors — the host captures them to display or handle.
    pub fn take_errors(&mut self) -> Vec<String> {
        let mut errors = std::mem::take(&mut self.errors);
        errors.append(&mut PENDING_ERRORS.lock().unwrap_or_else(|e| e.into_inner()));
        errors
    }

    // ── state + value helpers ────────────────────────────────────────────────

    fn write(&mut self, path: &Path, value: Json, cx: &mut Context<Self>) {
        // A write that lands the same value notifies nothing — the Input
        // seed echo used to spin a render loop otherwise.
        if get_path(&self.state, path) == Some(&value) {
            return;
        }
        set_path(&mut self.state, path, value);
        if let Some(sink) = self.on_state.clone() {
            let state = self.state.clone();
            sink(&state, self, cx);
        }
        cx.notify();
    }

    fn lookup(&self, path: &Path) -> Option<&Json> {
        lookup_path(&self.meta, &self.state, path)
    }

    /// `{{ path }}` / `$state.x` text — binding values render as JSON scalars.
    fn json_text(&self, path: &Path) -> String {
        self.lookup(path)
            .map(|j| match j {
                Json::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    }

    /// A spec `Value` as display text — bindings resolve through state.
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

    /// The state path a prop binds to, if it's a `{{...}}` binding — used by
    /// two-way input widgets.
    fn binding_of(node: &Node, name: &str) -> Option<Path> {
        node.props
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| match v {
                Value::Binding { path, .. } => Some(path.clone()),
                _ => None,
            })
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

    #[allow(dead_code)]
    fn num(&self, node: &Node, name: &str, fallback: f64) -> f64 {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::Number { value, .. }) => *value,
            Some(Value::Binding { path, .. }) => {
                self.lookup(path).and_then(Json::as_f64).unwrap_or(fallback)
            }
            _ => fallback,
        }
    }

    /// `on <event>` bindings for a node — `(handler, args)` per binding of
    /// `event`. A `token:` prop resolves now and leads the args so hosts
    /// can correlate the event with the value they handed out (#180).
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

    // ── style entries ────────────────────────────────────────────────────────

    fn pixels_of(value: &Value) -> Option<f32> {
        match value {
            Value::Number { value, .. } => Some(*value as f32),
            Value::String(s) => s.trim_end_matches("px").parse().ok(),
            _ => None,
        }
    }

    fn style_px(entries: &Entries, name: &str) -> Option<f32> {
        entries
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| Self::pixels_of(v))
    }

    /// Applies the style entries layout primitives understand: padding, gap,
    /// width/height, margin.
    fn apply_style<D: Styled>(d: D, entries: &Entries) -> D {
        let mut d = d;
        if let Some(v) = Self::style_px(entries, "padding") {
            d = d.p(px(v));
        }
        if let Some(v) = Self::style_px(entries, "gap") {
            d = d.gap(px(v));
        }
        if let Some(v) = Self::style_px(entries, "width") {
            d = d.w(px(v));
        }
        if let Some(v) = Self::style_px(entries, "height") {
            d = d.h(px(v));
        }
        d
    }

    // ── rendering ────────────────────────────────────────────────────────────

    /// Renders a document node — the pick-mode wrap lives here so every
    /// element reports `document.selected` on click, matching the kit base.
    fn render_node(
        &mut self,
        node: &Node,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let el = self.render_node_inner(node, key, window, cx);
        if !self.pick && !self.dnd {
            return el;
        }
        // Same contract as the kit base: a transparent overlay carries pick
        // clicks (select, or place → `studio.drop_target` + `place_component`)
        // and the drag/drop protocol (`studio.drop_target` → `drop_component` /
        // `move_node`).
        let path = key.to_owned();
        let cancel_weak = cx.entity().downgrade();
        let drop_weak = cx.entity().downgrade();
        let label = node.element.name.clone();
        let mut overlay = div()
            .id(SharedString::from(format!("pick-{key}")))
            .absolute()
            .inset_0()
            .cursor_pointer();
        if self.pick {
            let pick_path = path.clone();
            let weak = cx.entity().downgrade();
            overlay = overlay
                .hover(|s| {
                    s.bg(rgba(0x3b82f659))
                        .border_2()
                        .border_color(rgba(0x3b82f6ff))
                })
                .on_click(move |_, _, cx| {
                    try_update(&weak, cx, "pick", |p, cx| {
                        p.pick = false;
                        if p.placing {
                            p.placing = false;
                            p.write(
                                &forge_spec::value::parse_path("studio.drop_target").unwrap(),
                                Json::String(pick_path.clone()),
                                cx,
                            );
                            p.fire_call("place_component", vec![pick_path.clone()], cx);
                        } else {
                            p.write(
                                &forge_spec::value::parse_path("document.selected").unwrap(),
                                Json::String(pick_path.clone()),
                                cx,
                            );
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                    try_update(&cancel_weak, cx, "cancel-place", |p, cx| {
                        p.pick = false;
                        p.placing = false;
                        p.fire_call("cancel_place", vec![], cx);
                        cx.notify();
                    })
                    .ok();
                });
        }
        if self.dnd {
            let drag_id = path.clone();
            let drop_id = path.clone();
            overlay = overlay
                .on_drag(ForgeDrag::Node(drag_id), move |_, _, _, cx| {
                    cx.new(|_| DragGhost(SharedString::from(label.clone())))
                })
                .on_drop::<ForgeDrag>(move |drag, _, cx| {
                    try_update(&drop_weak, cx, "drop", |p, cx| {
                        p.write(
                            &forge_spec::value::parse_path("studio.drop_target").unwrap(),
                            Json::String(drop_id.clone()),
                            cx,
                        );
                        match drag {
                            ForgeDrag::Component(tag) => p.fire_call(
                                "drop_component",
                                vec![tag.clone(), drop_id.clone()],
                                cx,
                            ),
                            ForgeDrag::Node(src) => {
                                p.fire_call("move_node", vec![src.clone(), drop_id.clone()], cx)
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                });
        }
        div().relative().child(el).child(overlay).into_any_element()
    }

    /// Renders a document node — dispatch on `(namespace, element)`.
    fn render_node_inner(
        &mut self,
        node: &Node,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Salt the positional key with element name and bound paths. A
        // reused slot can never serve a widget of another kind bound to a
        // different path (the stale-key fix).
        let salted = format!("{key}|{}|{}", node.element.name, bind_salt(node));
        let key = salted.as_str();
        if let Some(ns) = node.element.namespace.as_deref() {
            if ns == "forge" {
                // `forge.Preview` hosts a nested document — `set_preview_document`
                // fills `previews`. The other intrinsics stay stubs until the
                // Studio-parity port lands.
                if node.element.name == "Preview" {
                    let id = self.prop_text(node, "id");
                    let id = if id.is_empty() { "preview" } else { &id };
                    let empty = self.prop_text(node, "placeholder");
                    let view = self.preview(id, cx);
                    if !empty.is_empty() {
                        view.update(cx, |v, _| v.set_empty_text(Some(empty)));
                    }
                    return div().size_full().child(view).into_any_element();
                }
                return placeholder(format!("forge.{} — bezel stub", node.element.name));
            }
            for lib in &self.libraries {
                if lib.alias() == ns
                    && let Some(el) = lib.render(node, key, self, window, cx)
                {
                    return el;
                }
            }
            return placeholder(format!(
                "{ns}.{} — no library registered",
                node.element.name
            ));
        }
        match node.element.name.as_str() {
            "VStack" => {
                let mut col = div().flex().flex_col();
                col = Self::apply_style(col, &node.style);
                for (i, child) in node.children.iter().enumerate() {
                    let k = format!("{key}/{i}");
                    col = col.child(self.render_node(child, &k, window, cx));
                }
                col.into_any_element()
            }
            "HStack" => {
                let mut row = div().flex().flex_row();
                row = Self::apply_style(row, &node.style);
                for (i, child) in node.children.iter().enumerate() {
                    let k = format!("{key}/{i}");
                    row = row.child(self.render_node(child, &k, window, cx));
                }
                row.into_any_element()
            }
            "Center" => {
                let mut d = div().flex().size_full().items_center().justify_center();
                d = Self::apply_style(d, &node.style);
                for (i, child) in node.children.iter().enumerate() {
                    let k = format!("{key}/{i}");
                    d = d.child(self.render_node(child, &k, window, cx));
                }
                d.into_any_element()
            }
            "Container" => {
                let mut d = div().flex().flex_col().mx_auto().w_full().max_w(px(640.0));
                d = Self::apply_style(d, &node.style);
                for (i, child) in node.children.iter().enumerate() {
                    let k = format!("{key}/{i}");
                    d = d.child(self.render_node(child, &k, window, cx));
                }
                d.into_any_element()
            }
            "Space" => {
                let px_v = match self.prop_text(node, "size").as_str() {
                    "Xs" => 4.0,
                    "Sm" => 8.0,
                    "Lg" => 16.0,
                    "Xl" => 24.0,
                    _ => 12.0,
                };
                div().h(px(px_v)).into_any_element()
            }
            "Divider" => {
                let mut row = div().flex().flex_row().items_center().gap_2();
                row = row.child(div().flex_1().h(px(1.0)).bg(rgb(BORDER)));
                let label = self.prop_text(node, "label");
                if !label.is_empty() {
                    row = row
                        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
                        .child(div().flex_1().h(px(1.0)).bg(rgb(BORDER)));
                }
                row.into_any_element()
            }
            "Text" => {
                let mut d = div().child(self.node_text(node));
                d = Self::apply_style(d, &node.style);
                d.into_any_element()
            }
            "Button" => {
                let label = self.node_text(node);
                let mut btn =
                    ::bezel::ui::widgets::Button::new(SharedString::from(key.to_owned()), label);
                if self.prop_bool(node, "disabled", false) {
                    btn = btn.enabled(false);
                }
                let weak = cx.entity().downgrade();
                for (name, args) in self.events_for(node, "click") {
                    let weak = weak.clone();
                    btn = btn.on_press(move |_, _, cx| {
                        try_update(&weak, cx, "click", |view, cx| {
                            view.fire_call(&name, args.clone(), cx)
                        })
                        .ok();
                    });
                }
                btn.into_any_element()
            }
            "Card" => {
                let mut d = div()
                    .flex()
                    .flex_col()
                    .p_4()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(PANEL));
                d = Self::apply_style(d, &node.style);
                for (i, child) in node.children.iter().enumerate() {
                    let k = format!("{key}/{i}");
                    d = d.child(self.render_node(child, &k, window, cx));
                }
                d.into_any_element()
            }
            "Input" => {
                let binding = Self::binding_of(node, "value");
                if let Some(field) = self.inputs.get(self.view_id, key).cloned() {
                    // A host write (state batch) changes the binding without
                    // a cache reset — reseed when it disagrees with the
                    // field. `Changed` echoes the value back, and `write`
                    // skips same-value updates, so the echo stops there.
                    if let Some(path) = binding {
                        let text = self.json_text(&path);
                        if field.read(cx).content().as_str() != text {
                            field.update(cx, |f, cx| f.set_content(text, cx));
                        }
                    }
                    return field.into_any_element();
                }
                let field = cx.new(::bezel::ui::input::TextField::new);
                if let Some(path) = binding {
                    let path_for_sub = path.clone();
                    let sub = cx.subscribe(&field, move |view, entity, event, cx| {
                        if let ::bezel::ui::input::FieldEvent::Changed(_) = event {
                            let value = entity.read(cx).content().to_string();
                            view.update_state(&path_for_sub, value.into(), cx);
                        }
                    });
                    self.push_sub(key, sub);
                    // First paint seeds the widget from state — later writes
                    // flow back through the sub. Seeding every render re-fired
                    // `Changed`, which wrote state and re-rendered forever.
                    let text = self.json_text(&path);
                    if !text.is_empty() {
                        field.update(cx, |f, cx| f.set_content(text, cx));
                    }
                }
                self.inputs.insert(self.view_id, key, field.clone());
                field.into_any_element()
            }
            _ => placeholder(format!("{} — no bezel renderer", node.element.name)),
        }
    }

    /// The node's display text — content prop first, then `text`/`label`.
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
}

/// A dashed-border box for elements without a renderer yet.
fn placeholder(message: String) -> AnyElement {
    div()
        .px_2()
        .py_1()
        .border_1()
        .border_color(rgb(BORDER))
        .border_dashed()
        .rounded_md()
        .text_xs()
        .text_color(rgb(MUTED))
        .child(message)
        .into_any_element()
}

/// The floating chip rendered while dragging — mirrors the kit base's ghost.
struct DragGhost(SharedString);

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(BG))
            .border_1()
            .border_color(rgb(BORDER))
            .text_xs()
            .child(self.0.clone())
    }
}

impl Drop for ForgeView {
    fn drop(&mut self) {
        // A swept preview view never renders again — release its adapter
        // state (players, viewers, editors) so nothing outlives it.
        for lib in &self.libraries {
            lib.reset_view(self.view_id);
        }
    }
}

impl Render for ForgeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sweep_frame(window, cx);
        if !self.theme_ready {
            ::bezel::theme::appearance::init(::bezel::theme::appearance::AppearanceMode::Dark, cx);
            self.theme_ready = true;
        }
        let mut root = div()
            .id(SharedString::from("forge-root"))
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(FG));
        if let Some(doc) = self.doc.clone() {
            root = root.child(self.render_node(&doc.root, "0", window, cx));
        } else if let Some(text) = self.empty_text.clone() {
            root = root.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().text_color(rgb(MUTED)).child(text)),
            );
        }
        root
    }
}
