//! Adapter for adabraka-ui (`use: adabraka` → `adabraka.*` elements).

use gpui_forge_runtime::base::kit::*;
use gpui_forge_runtime::forge_spec::catalog::{self, Catalog};
use gpui_forge_runtime::forge_spec::{Node, Path, Value};
use gpui_forge_runtime::render::{ForgeLibrary, ForgeView, get_path};
use serde_json::Value as Json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use adabraka_ui::components::alert::{Alert, AlertVariant};
use adabraka_ui::components::avatar::Avatar;
use adabraka_ui::components::button::{Button, ButtonSize, ButtonVariant};
use adabraka_ui::components::checkbox::Checkbox;
use adabraka_ui::components::input::Input;
use adabraka_ui::components::input_state::{InputEvent, InputState};
use adabraka_ui::components::progress::ProgressBar;
use adabraka_ui::components::select::{Select, SelectOption};
use adabraka_ui::components::toggle::Toggle;
use adabraka_ui::display::badge::{Badge, BadgeVariant};
use adabraka_ui::display::card::Card;

/// `adabraka.*` adapter — register with `view.register_library(Adabraka)`.
///
/// The vendored adabraka-ui build runs on gpui-pre, so its widgets compose
/// inside the gpui-kit base on native and on the wasm canvas. First render
/// installs the global theme and registers the bundled fonts plus the
/// component inits `adabraka_ui::init` runs.
pub struct Adabraka {
    inited: Cell<bool>,
    /// `Entity<InputState>` per `Input` key — the input keeps its text in the
    /// entity, so it must persist across renders. The `Rc` cell carries the
    /// current binding/handlers — a doc swap reusing a key must not keep
    /// firing the first document's hooks.
    inputs: RefCell<InputCache>,
    /// `Entity<Select<String>>` per `Select` key.
    selects: RefCell<SelectCache>,
    /// Lazy child-content proxies keyed `{key}/{i}` — children render in the
    /// proxy's own pass, not inside ForgeView's (which would double-borrow).
    views: RefCell<HashMap<String, Entity<LibProxy>>>,
}

/// The binding a subscription reads at event time — refreshed every render
/// so a reused key tracks the current document, not the first one.
type Live = (
    Option<Path>,
    Vec<(String, Vec<String>)>,
    Vec<(String, Vec<String>)>,
);

/// A cached `Select` entity plus the shape signature it was built from —
/// a rebuild only happens when the signature changes.
type SelectCache = HashMap<String, (Entity<Select<String>>, String)>;

/// A cached `InputState` plus its live binding cell.
type InputCache = HashMap<String, (Entity<InputState>, Rc<RefCell<Live>>)>;

/// Renders one Forge child in its own entity update. Container slots hand
/// the proxy to the widget, which draws it in a later pass.
struct LibProxy {
    view: WeakEntity<ForgeView>,
    node: Node,
    key: String,
}

impl Render for LibProxy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.view
            .update(cx, |view, cx| {
                view.render_node(&self.node, &self.key, window, cx)
            })
            .unwrap_or_else(|_| div().into_any_element())
    }
}

impl Adabraka {
    pub fn new() -> Self {
        Self {
            inited: Cell::new(false),
            inputs: RefCell::new(HashMap::new()),
            selects: RefCell::new(HashMap::new()),
            views: RefCell::new(HashMap::new()),
        }
    }

    /// A proxy view rendering `child` in a later pass.
    fn child_view(&self, child: &Node, key: &str, cx: &mut Context<ForgeView>) -> AnyView {
        let mut views = self.views.borrow_mut();
        if let Some(v) = views.get(key) {
            // Refresh the node — the doc may have swapped under a reused key.
            v.update(cx, |p, _| p.node = child.clone());
            return v.clone().into();
        }
        let node = child.clone();
        let weak = cx.entity().downgrade();
        let v = cx.new(|_| LibProxy {
            view: weak,
            node,
            key: key.to_owned(),
        });
        views.insert(key.to_owned(), v.clone());
        v.into()
    }

    /// Render every child of `node` as proxies, keyed `{key}/{i}`.
    fn child_views(&self, node: &Node, key: &str, cx: &mut Context<ForgeView>) -> Vec<AnyView> {
        node.children
            .iter()
            .enumerate()
            .map(|(i, c)| self.child_view(c, &format!("{key}/{i}"), cx))
            .collect()
    }

    /// A column or row of child proxies.
    fn stack(&self, node: &Node, key: &str, cx: &mut Context<ForgeView>, row: bool) -> AnyElement {
        let mut d = div().flex();
        d = if row { d.flex_row() } else { d.flex_col() };
        for v in self.child_views(node, key, cx) {
            d = d.child(v);
        }
        d.into_any_element()
    }

    /// The `Entity<InputState>` behind an `Input` key, seeded once and wired
    /// to `{{value}}` / `on change:` / `on enter:`. A `value` binding also
    /// pushes state into the widget on each render, matching the host.
    fn input(
        &self,
        node: &Node,
        key: &str,
        view: &ForgeView,
        window: &mut Window,
        cx: &mut Context<ForgeView>,
    ) -> Entity<InputState> {
        let path = binding_of(node, "value");
        let changes = calls_for(view, node, "change");
        let enters = calls_for(view, node, "enter");
        let fresh = !self.inputs.borrow().contains_key(key);
        let (state, live) = {
            let mut inputs = self.inputs.borrow_mut();
            let entry = inputs.entry(key.to_owned()).or_insert_with(|| {
                (
                    cx.new(InputState::new),
                    Rc::new(RefCell::new((None, Vec::new(), Vec::new()))),
                )
            });
            *entry.1.borrow_mut() = (path.clone(), changes, enters);
            (entry.0.clone(), entry.1.clone())
        };
        if let Some(Value::Binding { .. }) = prop(node, "value") {
            let text = view
                .resolve(prop(node, "value").unwrap())
                .as_str()
                .map(str::to_owned)
                .unwrap_or_default();
            if text != state.read(cx).content() {
                state.update(cx, |s, cx| s.set_value(text, window, cx));
            }
        }
        if fresh {
            let placeholder = prop_str_opt(node, "placeholder");
            let text = prop_str(node, "value");
            let disabled = prop_bool(node, "disabled");
            state.update(cx, |s, _cx| {
                if let Some(p) = placeholder {
                    s.placeholder = p.into();
                }
                if !text.is_empty() {
                    s.content = text.into();
                }
                if disabled {
                    s.disabled = true;
                }
            });
            if path.is_some() || !live.borrow().1.is_empty() || !live.borrow().2.is_empty() {
                cx.subscribe(&state, move |view, entity, event: &InputEvent, cx| {
                    let (path, changes, enters) = live.borrow().clone();
                    match event {
                        InputEvent::Change => {
                            let text = entity.read(cx).content().to_string();
                            // The bound-value push also emits Change —
                            // an echo carries nothing new when the bound
                            // state already matches. Skipping it keeps
                            // `on change:` user-only and breaks a write-
                            // back loop.
                            let echo = path
                                .as_ref()
                                .and_then(|p| get_path(view.state(), p))
                                .and_then(|j| j.as_str().map(str::to_owned))
                                .is_some_and(|v| v == text);
                            if echo {
                                return;
                            }
                            if let Some(path) = &path {
                                view.update_state(path, Json::String(text.clone()), cx);
                            }
                            for (name, args) in &changes {
                                let mut a = args.clone();
                                a.push(text.clone());
                                view.fire_call(name, a, cx);
                            }
                        }
                        InputEvent::Enter => {
                            let text = entity.read(cx).content().to_string();
                            for (name, args) in &enters {
                                let mut a = args.clone();
                                a.push(text.clone());
                                view.fire_call(name, a, cx);
                            }
                        }
                        _ => {}
                    }
                })
                .detach();
            }
        }
        state
    }

    /// The `Entity<Select<String>>` behind a `Select` key. Options come from
    /// the `options` prop (one label per line) or child nodes. The widget is
    /// rebuilt each render — the host does the same — so `value` bindings
    /// and option edits reach the open widget.
    fn select(
        &self,
        node: &Node,
        key: &str,
        view: &ForgeView,
        cx: &mut Context<ForgeView>,
    ) -> Entity<Select<String>> {
        let labels: Vec<String> = {
            let listed = prop_str(node, "options");
            if !listed.is_empty() {
                listed.lines().map(str::to_owned).collect()
            } else {
                node.children.iter().map(node_text).collect()
            }
        };
        let placeholder = prop_str(node, "placeholder");
        let path = binding_of(node, "value");
        let changes = calls_for(view, node, "change");
        let weak = cx.entity().downgrade();
        let selected = prop(node, "value")
            .map(|v| view.resolve(v))
            .and_then(|j| j.as_str().map(str::to_owned))
            .and_then(|v| labels.iter().position(|l| l == &v));
        // Rebuild only when the widget's shape changed — a full `*s = build`
        // every render re-runs the entity's notify and resets any open
        // dropdown even when nothing moved.
        let sig = format!(
            "{}\u{1}{:?}\u{1}{}",
            labels.join("\u{1}"),
            selected,
            placeholder
        );
        let build = move |cx: &mut Context<Select<String>>| {
            let options: Vec<SelectOption<String>> = labels
                .iter()
                .map(|l| SelectOption::new(l.clone(), l.clone()))
                .collect();
            let mut s = Select::<String>::new(cx).options(options);
            if !placeholder.is_empty() {
                s = s.placeholder(placeholder.clone());
            }
            if let Some(i) = selected {
                s = s.selected_index(Some(i));
            }
            if path.is_some() || !changes.is_empty() {
                let weak = weak.clone();
                let path = path.clone();
                let changes = changes.clone();
                s = s.on_change(move |v: &String, _w: &mut Window, cx: &mut App| {
                    if let Some(path) = &path {
                        let json = Json::String(v.clone());
                        let path = path.clone();
                        try_update(&weak, cx, |view, cx| view.update_state(&path, json, cx));
                    }
                    for (name, args) in &changes {
                        let (name, args) = (name.clone(), args.clone());
                        let mut a = args;
                        a.push(v.clone());
                        try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                    }
                });
            }
            s
        };
        let build: SelectBuild = Rc::new(build);
        let state = {
            let mut selects = self.selects.borrow_mut();
            match selects.get_mut(key) {
                Some((entity, old)) if *old == sig => return entity.clone(),
                Some((entity, old)) => {
                    *old = sig;
                    entity.clone()
                }
                None => {
                    let b = build.clone();
                    let entity = cx.new(move |cx| b(cx));
                    selects.insert(key.to_owned(), (entity.clone(), sig));
                    return entity;
                }
            }
        };
        state.update(cx, |s, cx| *s = build(cx));
        state
    }
}

impl Default for Adabraka {
    fn default() -> Self {
        Self::new()
    }
}

impl ForgeLibrary for Adabraka {
    fn alias(&self) -> &'static str {
        "adabraka"
    }

    fn catalog(&self) -> Option<&Catalog> {
        static CAT: OnceLock<Catalog> = OnceLock::new();
        Some(CAT.get_or_init(|| {
            catalog::from_yaml(include_str!("../../../catalogs/adabraka.catalog.yaml"))
                .expect("adabraka catalog parses")
        }))
    }

    fn render(
        &self,
        node: &Node,
        key: &str,
        view: &ForgeView,
        _window: &mut Window,
        cx: &mut Context<ForgeView>,
    ) -> Option<AnyElement> {
        if !self.inited.replace(true) {
            adabraka_ui::theme::install_theme(cx, adabraka_ui::theme::Theme::dark());
            adabraka_ui::init(cx);
        }
        match node.element.name.as_str() {
            "VStack" => Some(self.stack(node, key, cx, false)),
            "HStack" => Some(self.stack(node, key, cx, true)),
            "Center" => {
                let mut d = div().flex().size_full().items_center().justify_center();
                for v in self.child_views(node, key, cx) {
                    d = d.child(v);
                }
                Some(d.into_any_element())
            }
            "Container" => {
                let mut d = div().flex().flex_col().mx_auto().w_full().max_w(px(640.0));
                for v in self.child_views(node, key, cx) {
                    d = d.child(v);
                }
                Some(d.into_any_element())
            }
            "Space" => {
                let px_v = match prop_str(node, "size").as_str() {
                    "Xs" => 4.0,
                    "Sm" => 8.0,
                    "Lg" => 16.0,
                    "Xl" => 24.0,
                    _ => 12.0,
                };
                Some(div().h(px(px_v)).into_any_element())
            }
            "Divider" => {
                let mut row = div().flex().flex_row().items_center().gap_2();
                row = row.child(div().flex_1().h(px(1.0)).bg(rgb(BORDER)));
                let label = prop_str(node, "label");
                if !label.is_empty() {
                    row = row
                        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
                        .child(div().flex_1().h(px(1.0)).bg(rgb(BORDER)));
                }
                Some(row.into_any_element())
            }
            "Text" => Some(div().child(node_text(node)).into_any_element()),
            "Button" => {
                let mut btn = Button::new(SharedString::from(key.to_owned()), node_text(node));
                btn = btn.variant(match prop_str_opt(node, "variant").as_deref() {
                    Some("Secondary") => ButtonVariant::Secondary,
                    Some("Destructive") => ButtonVariant::Destructive,
                    Some("Outline") => ButtonVariant::Outline,
                    Some("Ghost") => ButtonVariant::Ghost,
                    Some("Link") => ButtonVariant::Link,
                    _ => ButtonVariant::Default,
                });
                btn = btn.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => ButtonSize::Sm,
                    Some("Lg") | Some("Xl") => ButtonSize::Lg,
                    Some("Icon") => ButtonSize::Icon,
                    _ => ButtonSize::Md,
                });
                if prop_bool(node, "disabled") {
                    btn = btn.disabled(true);
                }
                if let Some(h) = handler(view, node, "click", cx) {
                    btn = btn.on_click(move |_, w, cx| h(w, cx));
                }
                Some(btn.into_any_element())
            }
            "Checkbox" => {
                let checked = resolve_bool(view, node, "checked");
                let mut cb = Checkbox::new(SharedString::from(key.to_owned())).checked(checked);
                let label = node_text(node);
                if !label.is_empty() {
                    cb = cb.label(label);
                }
                if prop_bool(node, "disabled") {
                    cb = cb.disabled(true);
                }
                if let Some(f) = change(view, node, cx, "checked") {
                    cb = cb.on_click(move |checked, w, cx| f(Json::Bool(*checked), w, cx));
                }
                Some(cb.into_any_element())
            }
            "Switch" | "Toggle" => {
                let checked = resolve_bool(view, node, "checked");
                let mut t = Toggle::new(SharedString::from(key.to_owned())).checked(checked);
                let label = node_text(node);
                if !label.is_empty() {
                    t = t.label(label);
                }
                if prop_bool(node, "disabled") {
                    t = t.disabled(true);
                }
                if let Some(f) = change(view, node, cx, "checked") {
                    t = t.on_click(move |checked, w, cx| f(Json::Bool(*checked), w, cx));
                }
                Some(t.into_any_element())
            }
            "Alert" => {
                let variant = match prop_str_opt(node, "variant").as_deref() {
                    Some("Success") => AlertVariant::Success,
                    Some("Warning") => AlertVariant::Warning,
                    Some("Danger") | Some("Error") | Some("Destructive") => AlertVariant::Error,
                    _ => AlertVariant::Info,
                };
                let mut alert = Alert::new().variant(variant);
                let title = prop_str(node, "title");
                let desc = prop_str(node, "text");
                if !title.is_empty() {
                    alert = alert.title(title);
                }
                if !desc.is_empty() {
                    alert = alert.description(desc);
                }
                Some(alert.into_any_element())
            }
            "Badge" => {
                let mut b = Badge::new(node_text(node));
                b = b.variant(match prop_str_opt(node, "variant").as_deref() {
                    Some("Secondary") => BadgeVariant::Secondary,
                    Some("Destructive") => BadgeVariant::Destructive,
                    Some("Outline") => BadgeVariant::Outline,
                    Some("Warning") => BadgeVariant::Warning,
                    _ => BadgeVariant::Default,
                });
                Some(b.into_any_element())
            }
            "Progress" => {
                let value = prop_num(node, "value").unwrap_or(0.0) as f32;
                Some(ProgressBar::new(value).into_any_element())
            }
            "Input" | "TextInput" => {
                let state = self.input(node, key, view, _window, cx);
                Some(Input::new(&state).into_any_element())
            }
            "Select" => {
                let state = self.select(node, key, view, cx);
                Some(state.into_any_element())
            }
            "Card" => {
                let mut card = Card::new();
                let title = prop_str(node, "title");
                if !title.is_empty() {
                    card = card.header(div().child(title).into_any_element());
                }
                let text = node_text(node);
                if !text.is_empty() {
                    card = card.content(div().child(text).into_any_element());
                }
                for v in self.child_views(node, key, cx) {
                    card = card.content(div().child(v).into_any_element());
                }
                Some(card.into_any_element())
            }
            "Avatar" => {
                let mut av = Avatar::new();
                let src = prop_str(node, "src");
                let name = prop_str(node, "name");
                let fallback = prop_str(node, "fallback");
                if !src.is_empty() {
                    av = av.src(src);
                }
                if !name.is_empty() {
                    av = av.name(name);
                }
                if !fallback.is_empty() {
                    av = av.fallback_text(fallback);
                }
                Some(av.into_any_element())
            }
            "Dialog" => {
                let title = prop_str(node, "title");
                let mut d = div()
                    .flex()
                    .flex_col()
                    .p_4()
                    .gap_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(BG));
                if !title.is_empty() {
                    d = d.child(div().font_weight(FontWeight::BOLD).child(title));
                }
                for v in self.child_views(node, key, cx) {
                    d = d.child(v);
                }
                Some(d.into_any_element())
            }
            _ => None,
        }
    }
}

// A fixed dark palette matching the host's scheme — primitive divs need
// literal colors. adabraka widgets read the installed theme.
const BG: u32 = 0x18181b;
const BORDER: u32 = 0x3f3f46;
const MUTED: u32 = 0xa1a1aa;

fn prop<'a>(node: &'a Node, name: &str) -> Option<&'a Value> {
    node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn prop_str_opt(node: &Node, name: &str) -> Option<String> {
    match prop(node, name)? {
        Value::String(s) | Value::Enum(s) => Some(s.clone()),
        _ => None,
    }
}

fn prop_str(node: &Node, name: &str) -> String {
    prop_str_opt(node, name).unwrap_or_default()
}

fn prop_bool(node: &Node, name: &str) -> bool {
    matches!(prop(node, name), Some(Value::Bool(true)))
}

fn prop_num(node: &Node, name: &str) -> Option<f64> {
    match prop(node, name)? {
        Value::Number { value, .. } => Some(*value),
        _ => None,
    }
}

/// The node's display text — content first, then `text`/`label` props.
fn node_text(node: &Node) -> String {
    if let Some(v) = &node.content
        && let Value::String(s) | Value::Enum(s) = v
        && !s.is_empty()
    {
        return s.clone();
    }
    let text = prop_str(node, "text");
    if !text.is_empty() {
        return text;
    }
    prop_str(node, "label")
}

/// A bool prop resolved through the view — plain `true` or a `{{binding}}`
/// pointing at truthy state.
fn resolve_bool(view: &ForgeView, node: &Node, name: &str) -> bool {
    prop(node, name)
        .map(|v| view.resolve(v).as_bool().unwrap_or(false))
        .unwrap_or(false)
}

/// The state path a `{{…}}`-bound prop points at.
fn binding_of(node: &Node, name: &str) -> Option<Path> {
    match prop(node, name) {
        Some(Value::Binding { path, .. }) => Some(path.clone()),
        _ => None,
    }
}

/// Update the view entity through a weak handle without panicking if a
/// render pass holds a borrow — mirrors the base's `try_update`.
fn try_update(
    weak: &WeakEntity<ForgeView>,
    cx: &mut App,
    f: impl FnOnce(&mut ForgeView, &mut Context<ForgeView>),
) {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let weak = weak.clone();
    let _ = catch_unwind(AssertUnwindSafe(|| {
        weak.update(cx, |v, cx| f(v, cx)).ok();
    }));
}

/// `on <event>:` calls on a node, resolved to `(handler, args)` pairs.
fn calls_for(view: &ForgeView, node: &Node, event: &str) -> Vec<(String, Vec<String>)> {
    node.events
        .iter()
        .filter(|e| e.event == event)
        .map(|e| {
            (
                e.handler.name.clone(),
                e.handler
                    .args
                    .iter()
                    .map(|a| {
                        view.resolve(a)
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_default()
                    })
                    .collect(),
            )
        })
        .collect()
}

/// `on <event>:` calls as a `Fn(&mut Window, &mut App)` closure for handlers
/// that take no payload (like `on click:`).
fn handler(
    view: &ForgeView,
    node: &Node,
    event: &str,
    cx: &mut Context<ForgeView>,
) -> Option<impl Fn(&mut Window, &mut App) + 'static> {
    let calls = calls_for(view, node, event);
    if calls.is_empty() {
        return None;
    }
    let weak = cx.entity().downgrade();
    Some(move |_: &mut Window, cx: &mut App| {
        for (name, args) in &calls {
            let weak = weak.clone();
            let name = name.clone();
            let args = args.clone();
            weak.update(cx, |view, cx| view.fire_call(&name, args, cx))
                .ok();
        }
    })
}

type ChangeFn = Rc<dyn Fn(Json, &mut Window, &mut App)>;

/// Rebuilds a Select inside its entity — the widget carries no setters for
/// options or the selected row, so each render re-makes it.
type SelectBuild = Rc<dyn Fn(&mut Context<Select<String>>) -> Select<String>>;

/// A `{{binding}}` on `prop` plus `on change:` calls → a callback taking the
/// new `Json` value (for checked/toggled controls).
fn change(
    view: &ForgeView,
    node: &Node,
    cx: &mut Context<ForgeView>,
    prop_name: &str,
) -> Option<ChangeFn> {
    let path = binding_of(node, prop_name);
    let calls = calls_for(view, node, "change");
    if path.is_none() && calls.is_empty() {
        return None;
    }
    let weak = cx.entity().downgrade();
    Some(Rc::new(move |v: Json, _w: &mut Window, cx: &mut App| {
        if let Some(path) = path.clone() {
            let v = v.clone();
            try_update(&weak, cx, |view, cx| view.update_state(&path, v, cx));
        }
        for (name, args) in &calls {
            let (name, args) = (name.clone(), args.clone());
            try_update(&weak, cx, |view, cx| view.fire_call(&name, args, cx));
        }
    }))
}
