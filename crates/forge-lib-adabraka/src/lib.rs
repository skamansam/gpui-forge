//! Adapter for adabraka-ui (`use: adabraka` → `adabraka.*` elements).

use gpui_forge_runtime::base::kit::*;
use gpui_forge_runtime::forge_spec::catalog::{self, Catalog};
use gpui_forge_runtime::forge_spec::{Node, Path, Value};
use gpui_forge_runtime::render::{ForgeLibrary, ForgeView, KeyedCache, get_path};
use serde_json::Value as Json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use adabraka_ui::charts::area_chart::{AreaChart, AreaChartMode, AreaChartSeries, AreaChartSize};
use adabraka_ui::charts::bar_chart::{BarChart, BarChartData, BarChartMode, BarChartOrientation};
use adabraka_ui::charts::donut_chart::{DonutChart, DonutChartSize};
use adabraka_ui::charts::gauge::{Gauge, GaugeSize};
use adabraka_ui::charts::line_chart::{LineChart, LineChartPoint, LineChartSeries};
use adabraka_ui::charts::pie_chart::PieChartSegment;
use adabraka_ui::charts::radar_chart::{RadarChart, RadarChartSize, RadarDataset};
use adabraka_ui::components::alert::{Alert, AlertVariant};
use adabraka_ui::components::animated_counter::{AnimatedCounter, AnimatedCounterState};
use adabraka_ui::components::animated_list::{AnimatedList, AnimatedListState};
use adabraka_ui::components::animated_presence::{AnimatedPresence, AnimatedPresenceState};
use adabraka_ui::components::animated_text::{AnimatedText, TextAnimation};
use adabraka_ui::components::avatar::Avatar;
use adabraka_ui::components::avatar_group::{AvatarGroup, AvatarItem};
use adabraka_ui::components::button::{Button, ButtonSize, ButtonVariant};
use adabraka_ui::components::calendar::{Calendar, DateValue};
use adabraka_ui::components::checkbox::Checkbox;
use adabraka_ui::components::color_picker::{ColorPicker, ColorPickerState};
use adabraka_ui::components::combobox::{Combobox, ComboboxState};
use adabraka_ui::components::confetti::{Confetti, ConfettiState};
use adabraka_ui::components::copy_button::{CopyButton, CopyButtonState};
use adabraka_ui::components::crop_area::{CropArea, CropAreaState};
use adabraka_ui::components::date_picker::{
    DateFormat, DatePicker, DatePickerState, DateSelectionMode,
};
use adabraka_ui::components::dock::{Dock, DockState};
use adabraka_ui::components::drag_drop::{DragData, DropZone, DropZoneStyle};
use adabraka_ui::components::drawer_navigation::{DrawerNavigation, DrawerSide, DrawerState};
use adabraka_ui::components::dropdown::{Dropdown, DropdownAlign, DropdownItem, DropdownState};
use adabraka_ui::components::editor::{Editor, EditorState, Language as EditorLanguage};
use adabraka_ui::components::expandable_card::{ExpandableCard, ExpandableCardState};
use adabraka_ui::components::floating_action_button::{FABSize, FABState, FloatingActionButton};
use adabraka_ui::components::form::{Form, FormState};
use adabraka_ui::components::glass_morphism::{GlassIntensity, GlassMorphism};
use adabraka_ui::components::hotkey_input::{HotkeyInput, HotkeyInputState, HotkeyValue};
use adabraka_ui::components::infinite_scroll::{InfiniteScroll, InfiniteScrollState};
use adabraka_ui::components::inline_edit::{InlineEdit, InlineEditState, InlineEditTrigger};
use adabraka_ui::components::input::{Input, InputVariant};
use adabraka_ui::components::input_state::{InputEvent, InputState};
use adabraka_ui::components::kbd::{KBD, KBDSize};
use adabraka_ui::components::magnetic_button::{MagneticButton, MagneticButtonState};
use adabraka_ui::components::marquee::{Marquee, MarqueeDirection};
use adabraka_ui::components::meteors::{MeteorState, Meteors};
use adabraka_ui::components::navigation_menu::{
    NavigationMenu, NavigationMenuItem, NavigationMenuOrientation,
};
use adabraka_ui::components::number_input::{NumberInput, NumberInputSize, NumberInputState};
use adabraka_ui::components::pagination::Pagination;
use adabraka_ui::components::progress::ProgressBar;
use adabraka_ui::components::radio::{Radio, RadioGroup, RadioLayout};
use adabraka_ui::components::range_slider::{RangeSlider, RangeSliderState};
use adabraka_ui::components::rating::{Rating, RatingSize, RatingState};
use adabraka_ui::components::resizable::{self, ResizableState};
use adabraka_ui::components::search_input::SearchInput;
use adabraka_ui::components::segmented_nav::{SegmentedNav, SegmentedNavSize, SegmentedNavState};
use adabraka_ui::components::select::{Select, SelectOption};
use adabraka_ui::components::separator::{Separator, SeparatorOrientation};
use adabraka_ui::components::skeleton::{Skeleton, SkeletonVariant};
use adabraka_ui::components::slider::{Slider, SliderSize, SliderState};
use adabraka_ui::components::sortable_list::{SortableList, SortableListState};
use adabraka_ui::components::spinner::{Spinner, SpinnerSize, SpinnerVariant};
use adabraka_ui::components::spotlight::{Spotlight, SpotlightState};
use adabraka_ui::components::stepper::{StepItem, StepStatus, Stepper, StepperState};
use adabraka_ui::components::tag_input::{TagInput, TagInputState};
use adabraka_ui::components::text_reveal::{RevealMode, TextReveal};
use adabraka_ui::components::textarea::Textarea;
use adabraka_ui::components::tilt_card::{TiltCard, TiltCardState};
use adabraka_ui::components::toggle::Toggle;
use adabraka_ui::components::type_writer::{TypeWriter, TypeWriterState};
use adabraka_ui::components::view_router::{PageTransition, ViewRouter, ViewRouterState};
use adabraka_ui::display::accordion::Accordion;
use adabraka_ui::display::badge::{Badge, BadgeVariant};
use adabraka_ui::display::card::Card;
use adabraka_ui::display::data_table::{ColumnDef, DataTable};
use adabraka_ui::display::table::{Table, TableColumn, TableRow};
use adabraka_ui::navigation::breadcrumbs::{BreadcrumbItem, Breadcrumbs};
use adabraka_ui::navigation::file_tree::{FileNode, FileTree};
use adabraka_ui::navigation::sidebar::{Sidebar, SidebarItem, SidebarPosition, SidebarVariant};
use adabraka_ui::navigation::status_bar::{StatusBar, StatusItem};
use adabraka_ui::navigation::tabs::{TabItem, TabPanel, TabVariant, Tabs};
use adabraka_ui::navigation::tree::{TreeList, TreeNode};
use adabraka_ui::overlays::alert_dialog::AlertDialog;
use adabraka_ui::overlays::bottom_sheet::{BottomSheet, BottomSheetSize};
use adabraka_ui::overlays::command_palette::{Command, CommandPalette};
use adabraka_ui::overlays::context_menu::{ContextMenu, ContextMenuItem};
use adabraka_ui::overlays::hover_card::{HoverCard, HoverCardAlignment, HoverCardPosition};
use adabraka_ui::overlays::popover::{Popover, PopoverContent};
use adabraka_ui::overlays::popover_menu::{PopoverMenu, PopoverMenuItem};
use adabraka_ui::overlays::sheet::{Sheet, SheetSide, SheetSize};
use adabraka_ui::overlays::toast::{ToastItem, ToastManager, ToastPosition, ToastVariant};

/// `adabraka.*` adapter — register with `view.register_library(Adabraka)`.
///
/// The vendored adabraka-ui build runs on gpui-pre, so its widgets compose
/// inside the gpui-kit base on native and on the wasm canvas. First render
/// installs the global theme and registers the bundled fonts plus the
/// component inits `adabraka_ui::init` runs.
pub struct Adabraka {
    inited: Cell<bool>,
    /// `ForgeView::id` of the view currently rendering — partition key.
    active: Cell<u64>,
    /// `Entity<InputState>` per `Input` key — the input keeps its text in the
    /// entity, so it must persist across renders. The `Rc` cell carries the
    /// current binding/handlers — a doc swap reusing a key must not keep
    /// firing the first document's hooks.
    inputs: RefCell<InputCache>,
    /// `Entity<Select<String>>` per `Select` key.
    selects: RefCell<SelectCache>,
    /// Lazy child-content proxies keyed `{key}/{i}` — children render in the
    /// proxy's own pass, not inside ForgeView's (which would double-borrow).
    views: RefCell<KeyedCache<Entity<LibProxy>>>,
    /// Type-erased `Entity<…State>` cache for the smaller stateful widgets —
    /// Slider, Rating, Stepper, ExpandableCard, FAB, CopyButton. The String
    /// is a shape signature. A changed signature drops and recreates the
    /// entity so a doc edit cannot leave stale widget state behind.
    states: RefCell<KeyedCache<(AnyEntity, String)>>,
    /// `Toast` reconcile — `(dedupe key, toast id)` per node key. A toast
    /// fires once when its `ToastItem` child appears and never re-fires.
    toasted: RefCell<KeyedCache<Vec<(String, u64)>>>,
    /// Widget subscriptions under `(view, key)` — dropped with the entity
    /// (the `.detach()` leak fix).
    subs: RefCell<HashMap<(u64, String), Vec<Subscription>>>,
    /// Toast id source — ids must not collide while a toast is live.
    toast_seq: Cell<u64>,
}

/// The binding a subscription reads at event time — refreshed every render
/// so a reused key tracks the current document, not the first one.
type Live = (
    Option<Path>,
    Vec<(String, Vec<String>)>,
    Vec<(String, Vec<String>)>,
);

/// A cached `Select` entity plus the shape signature from its creation —
/// a rebuild only happens when the signature changes.
type SelectCache = KeyedCache<(Entity<Select<String>>, String)>;

/// A cached `InputState` plus its live binding cell.
type InputCache = KeyedCache<(Entity<InputState>, Rc<RefCell<Live>>)>;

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
            active: Cell::new(0),
            inputs: RefCell::new(KeyedCache::default()),
            selects: RefCell::new(KeyedCache::default()),
            views: RefCell::new(KeyedCache::default()),
            states: RefCell::new(KeyedCache::default()),
            toasted: RefCell::new(KeyedCache::default()),
            subs: RefCell::new(HashMap::new()),
            toast_seq: Cell::new(0),
        }
    }

    /// The active view's `KeyedCache` partition — set at `render` entry.
    fn view_id(&self) -> u64 {
        self.active.get()
    }

    /// Holds `sub` under the entity's `(view, key)` — dropped together.
    fn push_sub(&self, key: &str, sub: Subscription) {
        self.subs
            .borrow_mut()
            .entry((self.view_id(), key.to_owned()))
            .or_default()
            .push(sub);
    }

    /// Drops the subscriptions of a swept entity key.
    fn drop_subs(&self, view: u64, key: &str) {
        self.subs.borrow_mut().remove(&(view, key.to_owned()));
    }

    /// Cached `Entity<T>` per key — `sig` describes the widget's static
    /// shape. A changed sig recreates the entity so stale state cannot
    /// survive a doc edit. Pass `""` for widgets whose state is purely
    /// interactive (expansion, text-to-copy).
    fn entity<T: 'static>(
        &self,
        key: &str,
        sig: &str,
        cx: &mut Context<ForgeView>,
        init: impl FnOnce(&mut Context<T>) -> T,
    ) -> Entity<T> {
        let mut states = self.states.borrow_mut();
        let vid = self.view_id();
        if let Some((e, old)) = states.get(vid, key)
            && *old == sig
            && let Ok(e) = e.clone().downcast()
        {
            return e;
        }
        let e = cx.new(init);
        states.insert(vid, key, (e.clone().into_any(), sig.to_owned()));
        e
    }

    /// `entity` for widgets whose constructor also needs the window —
    /// `CommandPalette::new(window, cx, …)` for example.
    fn entity_win<T: 'static>(
        &self,
        key: &str,
        sig: &str,
        window: &mut Window,
        cx: &mut Context<ForgeView>,
        init: impl FnOnce(&mut Window, &mut Context<T>) -> T,
    ) -> Entity<T> {
        let mut states = self.states.borrow_mut();
        let vid = self.view_id();
        if let Some((e, old)) = states.get(vid, key)
            && *old == sig
            && let Ok(e) = e.clone().downcast()
        {
            return e;
        }
        let e = cx.new(|cx| init(window, cx));
        states.insert(vid, key, (e.clone().into_any(), sig.to_owned()));
        e
    }

    /// `entity` for constructors that return an `Entity` rather than `T` —
    /// `FormState::new(cx)` for example. `init` only runs on a cache miss.
    fn entity_new<T: 'static>(
        &self,
        key: &str,
        sig: &str,
        cx: &mut Context<ForgeView>,
        init: impl FnOnce(&mut App) -> Entity<T>,
    ) -> Entity<T> {
        let mut states = self.states.borrow_mut();
        let vid = self.view_id();
        if let Some((e, old)) = states.get(vid, key)
            && *old == sig
            && let Ok(e) = e.clone().downcast()
        {
            return e;
        }
        let e = init(cx);
        states.insert(vid, key, (e.clone().into_any(), sig.to_owned()));
        e
    }

    /// A proxy view rendering `child` in a later pass.
    fn child_view(&self, child: &Node, key: &str, cx: &mut Context<ForgeView>) -> AnyView {
        let mut views = self.views.borrow_mut();
        let vid = self.view_id();
        if let Some(v) = views.get(vid, key) {
            // Refresh the node — the doc may have swapped under a reused key.
            let v = v.clone();
            v.update(cx, |p, _| p.node = child.clone());
            return v.into();
        }
        let node = child.clone();
        let weak = cx.entity().downgrade();
        let v = cx.new(|_| LibProxy {
            view: weak,
            node,
            key: key.to_owned(),
        });
        views.insert(vid, key, v.clone());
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
        let fresh = !self.inputs.borrow_mut().contains_key(self.view_id(), key);
        let (state, live) = {
            let mut inputs = self.inputs.borrow_mut();
            let entry = inputs.get_or_insert(self.view_id(), key, || {
                (
                    cx.new(InputState::new),
                    Rc::new(RefCell::new((None, Vec::new(), Vec::new()))),
                )
            });
            *entry.1.borrow_mut() = (path.clone(), changes, enters);
            (entry.0.clone(), entry.1.clone())
        };
        if prop(node, "value").is_some() {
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
                let sub = cx.subscribe(&state, move |view, entity, event: &InputEvent, cx| {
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
                });
                self.push_sub(key, sub);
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
            let vid = self.view_id();
            match selects.get_mut(vid, key) {
                Some((entity, old)) if *old == sig => return entity.clone(),
                Some((entity, old)) => {
                    *old = sig;
                    entity.clone()
                }
                None => {
                    let b = build.clone();
                    let entity = cx.new(move |cx| b(cx));
                    selects.insert(vid, key, (entity.clone(), sig));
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
        window: &mut Window,
        cx: &mut Context<ForgeView>,
    ) -> Option<AnyElement> {
        self.active.set(view.id());
        if !self.inited.replace(true) {
            adabraka_ui::theme::install_theme(cx, adabraka_ui::theme::Theme::dark());
            adabraka_ui::init(cx);
            // adabraka ships no icons — named icons resolve through the app's
            // AssetSource, which serves the staged `icons/*.svg` set.
            adabraka_ui::set_icon_base_path("icons");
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
                let state = self.input(node, key, view, window, cx);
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
            "AlertDialog" => {
                // Real overlay — mounts only while `open` resolves true. An
                // empty element (not `None`) keeps the canvas from falling
                // back to the `canvas:` analog for a closed overlay.
                if !resolve_bool(view, node, "open") {
                    return Some(div().into_any_element());
                }
                let title = prop_str(node, "title");
                let description = prop_str(node, "description");
                let cancel = prop_str(node, "cancel");
                let action = prop_str(node, "action");
                let destructive = prop_bool(node, "destructive");
                let sig = format!(
                    "{title}\u{1}{description}\u{1}{cancel}\u{1}{action}\u{1}{destructive}"
                );
                let on_cancel = dismiss(view, node, "cancel", cx);
                let on_action = dismiss(view, node, "action", cx);
                let state = self.entity(&format!("{key}/alert"), &sig, cx, move |cx| {
                    let mut d = AlertDialog::new(cx);
                    if !title.is_empty() {
                        d = d.title(title);
                    }
                    if !description.is_empty() {
                        d = d.description(description);
                    }
                    if !cancel.is_empty() {
                        d = d.cancel_text(cancel);
                    }
                    if !action.is_empty() {
                        d = d.action_text(action);
                    }
                    d.destructive(destructive)
                        .on_cancel(on_cancel)
                        .on_action(on_action)
                });
                let any: AnyView = state.into();
                Some(any.into_any_element())
            }
            "Sheet" => {
                if !resolve_bool(view, node, "open") {
                    return Some(div().into_any_element());
                }
                // Child proxy views refresh each render, so `AnyView` handles
                // baked into the entity stay live. The sig carries the child
                // names so structural edits recreate the sheet.
                let mut content = div().flex().flex_col().gap_2().p_4();
                let mut footer = div().flex().gap_2();
                let mut has_footer = false;
                for (i, c) in node.children.iter().enumerate() {
                    let v = self
                        .child_view(c, &format!("{key}/{i}"), cx)
                        .into_any_element();
                    if c.id.as_deref() == Some("footer") {
                        has_footer = true;
                        footer = footer.child(v);
                    } else {
                        content = content.child(v);
                    }
                }
                let title = prop_str(node, "title");
                let side = prop_str_opt(node, "side").unwrap_or_else(|| "Right".into());
                let size = prop_str_opt(node, "size").unwrap_or_else(|| "Md".into());
                let backdrop = !prop(node, "close_on_backdrop")
                    .map(|v| matches!(view.resolve(v), Json::Bool(false)))
                    .unwrap_or(false);
                let show_close = !prop_bool(node, "hide_close");
                let kids: String = node
                    .children
                    .iter()
                    .map(|c| c.element.name.as_str())
                    .collect::<Vec<_>>()
                    .join("\u{1}");
                let sig = format!(
                    "{title}\u{1}{side}\u{1}{size}\u{1}{backdrop}\u{1}{show_close}\u{1}{has_footer}\u{1}{kids}"
                );
                let on_close = dismiss(view, node, "close", cx);
                let state = self.entity(&format!("{key}/sheet"), &sig, cx, move |cx| {
                    let mut s = Sheet::new(cx)
                        .side(match side.as_str() {
                            "Left" | "left" => SheetSide::Left,
                            "Top" | "top" => SheetSide::Top,
                            "Bottom" | "bottom" => SheetSide::Bottom,
                            _ => SheetSide::Right,
                        })
                        .size(match size.as_str() {
                            "Sm" | "sm" => SheetSize::Sm,
                            "Lg" | "lg" => SheetSize::Lg,
                            "Xl" | "xl" => SheetSize::Xl,
                            _ => SheetSize::Md,
                        })
                        .close_on_backdrop_click(backdrop)
                        .show_close_button(show_close)
                        .content(content)
                        .on_close(on_close);
                    if !title.is_empty() {
                        s = s.title(title);
                    }
                    if has_footer {
                        s = s.footer(footer);
                    }
                    s
                });
                let any: AnyView = state.into();
                Some(any.into_any_element())
            }
            "BottomSheet" => {
                if !resolve_bool(view, node, "open") {
                    return Some(div().into_any_element());
                }
                let title = prop_str(node, "title");
                let size = prop_str_opt(node, "size").unwrap_or_else(|| "Md".into());
                let backdrop = !prop(node, "close_on_backdrop")
                    .map(|v| matches!(view.resolve(v), Json::Bool(false)))
                    .unwrap_or(false);
                let mut content = div().flex().flex_col().gap_2();
                let mut actions = div().flex().gap_2();
                let mut has_actions = false;
                for (i, c) in node.children.iter().enumerate() {
                    let v = self
                        .child_view(c, &format!("{key}/{i}"), cx)
                        .into_any_element();
                    if c.id.as_deref() == Some("actions") {
                        has_actions = true;
                        actions = actions.child(v);
                    } else {
                        content = content.child(v);
                    }
                }
                let mut s = BottomSheet::new()
                    .size(match size.as_str() {
                        "Sm" | "sm" => BottomSheetSize::Sm,
                        "Lg" | "lg" => BottomSheetSize::Lg,
                        "Xl" | "xl" => BottomSheetSize::Xl,
                        _ => BottomSheetSize::Md,
                    })
                    .close_on_backdrop_click(backdrop)
                    .content(content)
                    .on_close(dismiss(view, node, "close", cx));
                if !title.is_empty() {
                    s = s.title(title);
                }
                if has_actions {
                    s = s.actions(actions);
                }
                Some(s.into_any_element())
            }
            "HoverCard" => {
                // `id: trigger` child is the trigger. `id: content` (or the
                // remaining children) form the card body.
                let mut trigger: Option<AnyElement> = None;
                let mut body = div().flex().flex_col().gap_1();
                for (i, c) in node.children.iter().enumerate() {
                    let v = self
                        .child_view(c, &format!("{key}/{i}"), cx)
                        .into_any_element();
                    match c.id.as_deref() {
                        Some("trigger") => trigger = Some(v),
                        _ => body = body.child(v),
                    }
                }
                let trigger = trigger.unwrap_or_else(|| {
                    div()
                        .child(if node_text(node).is_empty() {
                            "?".into()
                        } else {
                            node_text(node)
                        })
                        .into_any_element()
                });
                let mut h = HoverCard::new()
                    .trigger(trigger)
                    .content(body)
                    .position(match prop_str_opt(node, "position").as_deref() {
                        Some("Top") | Some("top") => HoverCardPosition::Top,
                        Some("Left") | Some("left") => HoverCardPosition::Left,
                        Some("Right") | Some("right") => HoverCardPosition::Right,
                        _ => HoverCardPosition::Bottom,
                    })
                    .alignment(match prop_str_opt(node, "align").as_deref() {
                        Some("Start") | Some("start") => HoverCardAlignment::Start,
                        Some("End") | Some("end") => HoverCardAlignment::End,
                        _ => HoverCardAlignment::Center,
                    });
                if let Some(d) = prop_num(node, "open_delay") {
                    h = h.open_delay(std::time::Duration::from_secs_f64(d / 1000.0));
                }
                if let Some(d) = prop_num(node, "close_delay") {
                    h = h.close_delay(std::time::Duration::from_secs_f64(d / 1000.0));
                }
                Some(h.into_any_element())
            }
            "Popover" => {
                // `#trigger` child wins. The `label` prop is the fallback.
                // Other children form the content — proxy `AnyView`s stay
                // live inside the deferred anchored layer.
                let mut trigger: Option<AnyElement> = None;
                let mut bodies: Vec<AnyView> = Vec::new();
                for (i, c) in node.children.iter().enumerate() {
                    if c.id.as_deref() == Some("trigger") {
                        trigger = Some(
                            self.child_view(c, &format!("{key}/{i}"), cx)
                                .into_any_element(),
                        );
                    } else {
                        bodies.push(self.child_view(c, &format!("{key}/{i}"), cx));
                    }
                }
                let mut p = Popover::new(SharedString::from(key.to_owned())).anchor(
                    match prop_str_opt(node, "anchor").as_deref() {
                        Some("TopCenter") | Some("top-center") => Anchor::TopCenter,
                        Some("TopRight") | Some("top-right") => Anchor::TopRight,
                        Some("BottomLeft") | Some("bottom-left") => Anchor::BottomLeft,
                        Some("BottomCenter") | Some("bottom-center") => Anchor::BottomCenter,
                        Some("BottomRight") | Some("bottom-right") => Anchor::BottomRight,
                        _ => Anchor::TopLeft,
                    },
                );
                if prop_str_opt(node, "mouse_button").as_deref() == Some("right") {
                    p = p.mouse_button(MouseButton::Right);
                }
                p = p.trigger(trigger.unwrap_or_else(|| {
                    div()
                        .child(if prop_str(node, "label").is_empty() {
                            "Open".into()
                        } else {
                            prop_str(node, "label")
                        })
                        .into_any_element()
                }));
                p = p.content(move |window, cx| {
                    let bodies = bodies.clone();
                    cx.new(|cx| {
                        PopoverContent::new(window, cx, move |_, _| {
                            let mut d = div().flex().flex_col().gap_1().p_2();
                            for v in &bodies {
                                d = d.child(v.clone());
                            }
                            d.into_any_element()
                        })
                    })
                });
                Some(p.into_any_element())
            }
            "ContextMenu" => {
                // Declarative mount: `open` + `x`/`y` place the menu. Place
                // the element at doc root so the dismiss backdrop covers it.
                if !resolve_bool(view, node, "open") {
                    return Some(div().into_any_element());
                }
                let pos = point(
                    px(prop_num(node, "x").unwrap_or(0.0) as f32),
                    px(prop_num(node, "y").unwrap_or(0.0) as f32),
                );
                let items: Vec<ContextMenuItem> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "ContextMenuItem")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        if prop_bool(c, "separator") || prop_bool(c, "divider") {
                            return ContextMenuItem::separator();
                        }
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| label.clone());
                        let mut it = ContextMenuItem::new(id, label);
                        let icon = prop_str(c, "icon");
                        if !icon.is_empty() {
                            it = it.icon(icon);
                        }
                        if prop_bool(c, "disabled") {
                            it = it.disabled(true);
                        }
                        if let Some(h) = handler(view, c, "click", cx) {
                            it = it.on_click(h);
                        }
                        it
                    })
                    .collect();
                Some(
                    ContextMenu::new(pos)
                        .items(items)
                        .on_close(dismiss(view, node, "close", cx))
                        .into_any_element(),
                )
            }
            "PopoverMenu" => {
                if !resolve_bool(view, node, "open") {
                    return Some(div().into_any_element());
                }
                let pos = point(
                    px(prop_num(node, "x").unwrap_or(0.0) as f32),
                    px(prop_num(node, "y").unwrap_or(0.0) as f32),
                );
                let items: Vec<PopoverMenuItem> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "PopoverMenuItem")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| label.clone());
                        let mut it = PopoverMenuItem::new(id, label);
                        let icon = prop_str(c, "icon");
                        if !icon.is_empty() {
                            it = it.icon(icon);
                        }
                        if prop_bool(c, "disabled") {
                            it = it.disabled(true);
                        }
                        if let Some(h) = handler(view, c, "click", cx) {
                            it = it.on_click(h);
                        }
                        it
                    })
                    .collect();
                Some(
                    PopoverMenu::new(pos, items)
                        .on_close(dismiss(view, node, "close", cx))
                        .into_any_element(),
                )
            }
            "CommandPalette" => {
                if !resolve_bool(view, node, "open") {
                    return Some(div().into_any_element());
                }
                let commands: Vec<Command> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "CommandItem")
                    .map(|c| {
                        let name = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| name.clone());
                        let mut cmd = Command::new(id, name);
                        let d = prop_str(c, "description");
                        if !d.is_empty() {
                            cmd = cmd.description(d);
                        }
                        let icon = prop_str(c, "icon");
                        if !icon.is_empty() {
                            cmd = cmd.icon(icon);
                        }
                        let cat = prop_str(c, "category");
                        if !cat.is_empty() {
                            cmd = cmd.category(cat);
                        }
                        let sc = prop_str(c, "shortcut");
                        if !sc.is_empty() {
                            cmd = cmd.shortcut(sc);
                        }
                        if let Some(h) = handler(view, c, "select", cx) {
                            cmd = cmd.on_select(h);
                        }
                        cmd
                    })
                    .collect();
                let sig = commands
                    .iter()
                    .map(|c| c.id.to_string())
                    .collect::<Vec<_>>()
                    .join("\u{1}");
                let on_close = dismiss(view, node, "close", cx);
                let state = self.entity_win(
                    &format!("{key}/palette"),
                    &sig,
                    window,
                    cx,
                    move |window, cx| CommandPalette::new(window, cx, commands).on_close(on_close),
                );
                let any: AnyView = state.into();
                Some(any.into_any_element())
            }
            "Toast" => {
                // Manager mounts at `open` + `position`. `ToastItem` children
                // reconcile against the live queue — an item fires once when
                // it appears in the doc, never re-fires.
                let pos = prop_str_opt(node, "position").unwrap_or_else(|| "BottomRight".into());
                let max = prop_num(node, "max").unwrap_or(5.0) as usize;
                let sig = format!("{pos}|{max}");
                let tkey = format!("{key}/toasts");
                let fresh = !matches!(self.states.borrow_mut().get(self.view_id(), &tkey), Some((_, s)) if *s == sig);
                if fresh {
                    self.toasted.borrow_mut().remove(self.view_id(), key);
                }
                let mgr = self.entity(&tkey, &sig, cx, move |cx| {
                    ToastManager::new(cx)
                        .position(match pos.as_str() {
                            "TopLeft" | "top-left" => ToastPosition::TopLeft,
                            "TopCenter" | "top-center" => ToastPosition::TopCenter,
                            "TopRight" | "top-right" => ToastPosition::TopRight,
                            "BottomLeft" | "bottom-left" => ToastPosition::BottomLeft,
                            "BottomCenter" | "bottom-center" => ToastPosition::BottomCenter,
                            _ => ToastPosition::BottomRight,
                        })
                        .max_toasts(max)
                });
                let mut added = self.toasted.borrow_mut();
                let entry = added.get_or_insert(self.view_id(), key, Vec::new);
                let mut seen: Vec<String> = Vec::new();
                for (i, c) in node.children.iter().enumerate() {
                    if c.element.name != "ToastItem" {
                        continue;
                    }
                    let dedupe =
                        c.id.clone()
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| format!("{}:{i}", prop_str(c, "title")));
                    seen.push(dedupe.clone());
                    if entry.iter().any(|(k, _)| *k == dedupe) {
                        continue;
                    }
                    let tid = self.toast_seq.get() + 1;
                    self.toast_seq.set(tid);
                    let mut t = ToastItem::new(tid, prop_str(c, "title"));
                    let d = prop_str(c, "description");
                    if !d.is_empty() {
                        t = t.description(d);
                    }
                    t = t.variant(match prop_str_opt(c, "variant").as_deref() {
                        Some("Success") | Some("success") => ToastVariant::Success,
                        Some("Warning") | Some("warning") => ToastVariant::Warning,
                        Some("Error") | Some("error") => ToastVariant::Error,
                        _ => ToastVariant::Default,
                    });
                    if let Some(ms) = prop_num(c, "duration") {
                        t = t.duration(std::time::Duration::from_millis(ms as u64));
                    }
                    if prop_bool(c, "persistent") {
                        t = t.persistent();
                    }
                    mgr.update(cx, |m, cx| m.add_toast(t, window, cx));
                    entry.push((dedupe, tid));
                }
                let gone: Vec<u64> = entry
                    .iter()
                    .filter(|(k, _)| !seen.contains(k))
                    .map(|(_, tid)| *tid)
                    .collect();
                for tid in gone {
                    mgr.update(cx, |m, cx| m.dismiss_toast(tid, cx));
                }
                entry.retain(|(k, _)| seen.contains(k));
                let any: AnyView = mgr.into();
                Some(any.into_any_element())
            }
            "Table" => {
                let columns: Vec<TableColumn> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "TableColumn")
                    .map(|c| {
                        let header = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let mut col = TableColumn::new(header);
                        if let Some(w) = prop_num(c, "width") {
                            col = col.width(px(w as f32));
                        }
                        col
                    })
                    .collect();
                let rows: Vec<TableRow> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "TableRow")
                    .map(|c| {
                        let cells: Vec<SharedString> =
                            match prop(c, "cells").map(|v| view.resolve(v)) {
                                Some(Json::Array(a)) => a
                                    .iter()
                                    .filter_map(|v| v.as_str().map(SharedString::from))
                                    .collect(),
                                _ => c
                                    .children
                                    .iter()
                                    .filter(|t| t.element.name == "TableCell")
                                    .map(|t| {
                                        let s = {
                                            let x = prop_str(t, "label");
                                            if x.is_empty() { node_text(t) } else { x }
                                        };
                                        SharedString::from(s)
                                    })
                                    .collect(),
                            };
                        TableRow::new(cells).selected(resolve_bool(view, c, "selected"))
                    })
                    .collect();
                Some(Table::new().columns(columns).rows(rows).into_any_element())
            }
            "StatusBarWidget" => {
                // `StatusItem` children split into left/center/right by `slot`.
                let mut items: (Vec<StatusItem>, Vec<StatusItem>, Vec<StatusItem>) =
                    (vec![], vec![], vec![]);
                for c in node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "StatusItem")
                {
                    let text = {
                        let t = prop_str(c, "label");
                        if t.is_empty() { node_text(c) } else { t }
                    };
                    let icon = prop_str(c, "icon");
                    let badge = prop_str(c, "badge");
                    let tooltip = prop_str(c, "tooltip");
                    let mut it = if !icon.is_empty() && !badge.is_empty() {
                        StatusItem::icon_badge(icon, badge)
                    } else if !badge.is_empty() {
                        StatusItem::badge(badge, tooltip.clone())
                    } else if !icon.is_empty() && !text.is_empty() {
                        StatusItem::icon_text(icon, text)
                    } else if !icon.is_empty() {
                        StatusItem::icon(icon)
                    } else {
                        StatusItem::text(text)
                    };
                    it = it.badge_variant(match prop_str_opt(c, "variant").as_deref() {
                        Some("Secondary") => BadgeVariant::Secondary,
                        Some("Destructive") => BadgeVariant::Destructive,
                        Some("Outline") => BadgeVariant::Outline,
                        Some("Warning") => BadgeVariant::Warning,
                        _ => BadgeVariant::Default,
                    });
                    if prop_bool(c, "disabled") {
                        it = it.disabled(true);
                    }
                    if !tooltip.is_empty() {
                        it = it.tooltip(tooltip);
                    }
                    if let Some(h) = handler(view, c, "click", cx) {
                        it = it.on_click(h);
                    }
                    match prop_str_opt(c, "slot").as_deref() {
                        Some("Center") | Some("center") => items.1.push(it),
                        Some("Right") | Some("right") => items.2.push(it),
                        _ => items.0.push(it),
                    }
                }
                let height = prop_num(node, "height").map(|h| px(h as f32));
                let sig = format!(
                    "{}\u{1}{}\u{1}{}\u{1}{:?}",
                    items
                        .0
                        .iter()
                        .filter_map(|i| i.text.as_ref().map(SharedString::as_ref))
                        .collect::<Vec<_>>()
                        .join("\u{1}"),
                    items.1.len(),
                    items.2.len(),
                    height
                );
                let bar = self.entity(key, &sig, cx, move |_| {
                    let mut b = StatusBar::new()
                        .left(items.0)
                        .center(items.1)
                        .right(items.2);
                    if let Some(h) = height {
                        b = b.height(h);
                    }
                    b
                });
                let any: AnyView = bar.into();
                Some(any.into_any_element())
            }
            "Form" => {
                // The state entity survives renders so field wiring sticks.
                let state = self.entity_new(key, "", cx, FormState::new);
                let mut f = Form::new(state);
                for v in self.child_views(node, key, cx) {
                    f = f.child(v);
                }
                if let Some(h) = handler(view, node, "submit", cx) {
                    f = f.on_submit(h);
                }
                Some(f.into_any_element())
            }
            "Drawer" | "DrawerNavigation" => {
                // `open` binding drives the entity. Backdrop close writes back.
                let state = self.entity(key, "", cx, |_| DrawerState::new());
                if prop(node, "open").is_some() {
                    let open = resolve_bool(view, node, "open");
                    state.update(cx, |s, cx| {
                        if open && !s.is_open() {
                            s.open(cx);
                        } else if !open && s.is_open() {
                            s.close(cx);
                        }
                    });
                }
                let mut d = DrawerNavigation::new(SharedString::from(key.to_owned()), state);
                d = d.side(match prop_str_opt(node, "side").as_deref() {
                    Some("Right") | Some("right") => DrawerSide::Right,
                    _ => DrawerSide::Left,
                });
                if let Some(w) = prop_num(node, "width") {
                    d = d.width(px(w as f32));
                }
                if prop(node, "show_backdrop").is_some() {
                    d = d.show_backdrop(prop_bool(node, "show_backdrop"));
                }
                if let Some(dur) = prop_num(node, "duration") {
                    d = d.duration(std::time::Duration::from_millis(dur as u64));
                }
                if binding_of(node, "open").is_some() || !calls_for(view, node, "close").is_empty()
                {
                    d = d.on_close(dismiss(view, node, "close", cx));
                }
                for v in self.child_views(node, key, cx) {
                    d = d.child(v);
                }
                Some(d.into_any_element())
            }
            "Sidebar" => {
                // `SidebarItem` children carry (id, label, icon, badge).
                let items: Vec<SidebarItem<String>> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "SidebarItem")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let id = prop_str_opt(c, "value")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| label.clone());
                        let mut it = SidebarItem::new(id, label);
                        let icon = prop_str(c, "icon");
                        if !icon.is_empty() {
                            it = it.with_icon(icon);
                        }
                        let badge = prop_str(c, "badge");
                        if !badge.is_empty() {
                            it = it.with_badge(badge);
                        }
                        if prop_bool(c, "disabled") {
                            it = it.disabled(true);
                        }
                        if prop_bool(c, "separator") {
                            it = it.separator(true);
                        }
                        it
                    })
                    .collect();
                let selected = prop_str_opt(node, "selected")
                    .or_else(|| {
                        prop(node, "selected")
                            .map(|v| view.resolve(v))
                            .and_then(|j| j.as_str().map(str::to_owned))
                    })
                    .unwrap_or_default();
                let mut sb = Sidebar::new(cx).items(items);
                if !selected.is_empty() {
                    sb = sb.selected_id(selected);
                }
                sb = sb.variant(match prop_str_opt(node, "variant").as_deref() {
                    Some("Fixed") | Some("fixed") => SidebarVariant::Fixed,
                    Some("Overlay") | Some("overlay") => SidebarVariant::Overlay,
                    _ => SidebarVariant::Collapsible,
                });
                sb = sb.position(match prop_str_opt(node, "position").as_deref() {
                    Some("Right") | Some("right") => SidebarPosition::Right,
                    _ => SidebarPosition::Left,
                });
                if let Some(w) = prop_num(node, "expanded_width") {
                    sb = sb.expanded_width(px(w as f32));
                }
                if let Some(w) = prop_num(node, "collapsed_width") {
                    sb = sb.collapsed_width(px(w as f32));
                }
                if prop(node, "expanded").is_some() {
                    sb = sb.expanded(resolve_bool(view, node, "expanded"));
                }
                if prop(node, "show_toggle").is_some() {
                    sb = sb.show_toggle_button(prop_bool(node, "show_toggle"));
                }
                let calls = calls_for(view, node, "select");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    sb = sb.on_select(move |id: &String, _w, cx| {
                        let id = id.clone();
                        if let Some(path) = &path {
                            let (path, id) = (path.clone(), id.clone());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(id), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.clone());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let calls = calls_for(view, node, "toggle");
                let path = binding_of(node, "expanded");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    sb = sb.on_toggle(move |open: bool, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::Bool(open), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(open.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(sb.into_any_element())
            }
            "LineChartAda" => {
                let series: Vec<LineChartSeries> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "Series")
                    .map(|c| {
                        let name = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let points: Vec<LineChartPoint> = num_list(view, c, "values")
                            .iter()
                            .enumerate()
                            .map(|(i, y)| LineChartPoint::new(i as f64, *y))
                            .collect();
                        let mut s = LineChartSeries::new(name, points);
                        if let Some(col) = prop_str_opt(c, "color").and_then(|h| parse_color(&h)) {
                            s = s.color(col);
                        }
                        if prop(c, "show_points").is_some() {
                            s = s.show_points(prop_bool(c, "show_points"));
                        }
                        if prop(c, "fill_area").is_some() {
                            s = s.fill_area(prop_bool(c, "fill_area"));
                        }
                        s
                    })
                    .collect();
                let mut ch = LineChart::new(series);
                if prop(node, "show_grid").is_some() {
                    ch = ch.show_grid(prop_bool(node, "show_grid"));
                }
                if prop(node, "show_x_axis").is_some() {
                    ch = ch.show_x_axis(prop_bool(node, "show_x_axis"));
                }
                if prop(node, "show_y_axis").is_some() {
                    ch = ch.show_y_axis(prop_bool(node, "show_y_axis"));
                }
                if prop(node, "smooth").is_some() {
                    ch = ch.smooth(prop_bool(node, "smooth"));
                }
                if prop(node, "show_legend").is_some() {
                    ch = ch.show_legend(prop_bool(node, "show_legend"));
                }
                if let (Some(lo), Some(hi)) = (prop_num(node, "y_min"), prop_num(node, "y_max")) {
                    ch = ch.y_range(lo, hi);
                }
                let xl = str_list(view, node, "x_labels");
                if !xl.is_empty() {
                    ch = ch.x_labels(xl);
                }
                Some(ch.into_any_element())
            }
            "AreaChart" => {
                let mut ch = AreaChart::new();
                for c in node.children.iter().filter(|c| c.element.name == "Series") {
                    let label = {
                        let t = prop_str(c, "label");
                        if t.is_empty() { node_text(c) } else { t }
                    };
                    let pts: Vec<(f64, f64)> = num_list(view, c, "values")
                        .iter()
                        .enumerate()
                        .map(|(i, y)| (i as f64, *y))
                        .collect();
                    let mut s = AreaChartSeries::new(label, pts);
                    if let Some(col) = prop_str_opt(c, "color").and_then(|h| parse_color(&h)) {
                        s = s.color(col);
                    }
                    ch = ch.series(s);
                }
                ch = ch.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") => AreaChartSize::Sm,
                    Some("Lg") => AreaChartSize::Lg,
                    _ => AreaChartSize::Md,
                });
                if let (Some(w), Some(h)) = (prop_num(node, "width"), prop_num(node, "height")) {
                    ch = ch.size(AreaChartSize::Custom(w as u32, h as u32));
                }
                ch = ch.mode(match prop_str_opt(node, "mode").as_deref() {
                    Some("Stacked") | Some("stacked") => AreaChartMode::Stacked,
                    _ => AreaChartMode::Overlaid,
                });
                if prop(node, "show_grid").is_some() {
                    ch = ch.show_grid(prop_bool(node, "show_grid"));
                }
                if prop(node, "show_x_axis").is_some() {
                    ch = ch.show_x_axis(prop_bool(node, "show_x_axis"));
                }
                if prop(node, "show_y_axis").is_some() {
                    ch = ch.show_y_axis(prop_bool(node, "show_y_axis"));
                }
                if prop(node, "show_legend").is_some() {
                    ch = ch.show_legend(prop_bool(node, "show_legend"));
                }
                if let Some(o) = prop_num(node, "fill_opacity") {
                    ch = ch.fill_opacity(o as f32);
                }
                if let Some(n) = prop_num(node, "y_label_count") {
                    ch = ch.y_label_count(n as usize);
                }
                let xl = str_list(view, node, "x_labels");
                if !xl.is_empty() {
                    ch = ch.x_labels(xl);
                }
                Some(ch.into_any_element())
            }
            "BarChart" => {
                let mut data: Vec<BarChartData> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "Bar")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let mut d = BarChartData::new(label, prop_num(c, "value").unwrap_or(0.0));
                        if let Some(col) = prop_str_opt(c, "color").and_then(|h| parse_color(&h)) {
                            d = d.color(col);
                        }
                        d
                    })
                    .collect();
                if data.is_empty() {
                    let labels = str_list(view, node, "labels");
                    data = num_list(view, node, "values")
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            BarChartData::new(labels.get(i).cloned().unwrap_or_default(), *v)
                        })
                        .collect();
                }
                let mut ch = BarChart::new(data);
                ch = ch.orientation(match prop_str_opt(node, "orientation").as_deref() {
                    Some("Horizontal") | Some("horizontal") => BarChartOrientation::Horizontal,
                    _ => BarChartOrientation::Vertical,
                });
                ch = ch.mode(match prop_str_opt(node, "mode").as_deref() {
                    Some("Grouped") | Some("grouped") => BarChartMode::Grouped,
                    Some("Stacked") | Some("stacked") => BarChartMode::Stacked,
                    _ => BarChartMode::Single,
                });
                if prop(node, "show_values").is_some() {
                    ch = ch.show_values(prop_bool(node, "show_values"));
                }
                if prop(node, "show_grid").is_some() {
                    ch = ch.show_grid(prop_bool(node, "show_grid"));
                }
                if prop(node, "show_legend").is_some() {
                    ch = ch.show_legend(prop_bool(node, "show_legend"));
                }
                Some(ch.into_any_element())
            }
            "DonutChart" => {
                let segs: Vec<PieChartSegment> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "Segment")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let mut s =
                            PieChartSegment::new(label, prop_num(c, "value").unwrap_or(0.0));
                        if let Some(col) = prop_str_opt(c, "color").and_then(|h| parse_color(&h)) {
                            s = s.color(col);
                        }
                        s
                    })
                    .collect();
                let mut ch = DonutChart::new().segments(segs);
                if let Some(r) = prop_num(node, "inner_radius") {
                    ch = ch.inner_radius(r as f32);
                }
                let cl = prop_str(node, "center_label");
                if !cl.is_empty() {
                    ch = ch.center_label(cl);
                }
                let cv = prop_str(node, "center_value");
                if !cv.is_empty() {
                    ch = ch.center_value(cv);
                }
                ch = ch.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") => DonutChartSize::Sm,
                    Some("Lg") => DonutChartSize::Lg,
                    _ => DonutChartSize::Md,
                });
                if let Some(s) = prop_num(node, "size_px") {
                    ch = ch.size_px(s as u32);
                }
                if prop(node, "show_legend").is_some() {
                    ch = ch.show_legend(prop_bool(node, "show_legend"));
                }
                if prop(node, "show_percentages").is_some() {
                    ch = ch.show_percentages(prop_bool(node, "show_percentages"));
                }
                Some(ch.into_any_element())
            }
            "RadarChartAda" => {
                let mut ch = RadarChart::new();
                let axes = str_list(view, node, "axes");
                if !axes.is_empty() {
                    ch = ch.axes(axes);
                }
                for c in node.children.iter().filter(|c| c.element.name == "Series") {
                    let label = {
                        let t = prop_str(c, "label");
                        if t.is_empty() { node_text(c) } else { t }
                    };
                    let mut d = RadarDataset::new(label, num_list(view, c, "values"));
                    if let Some(col) = prop_str_opt(c, "color").and_then(|h| parse_color(&h)) {
                        d = d.color(col);
                    }
                    ch = ch.dataset(d);
                }
                ch = ch.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") => RadarChartSize::Sm,
                    Some("Lg") => RadarChartSize::Lg,
                    _ => RadarChartSize::Md,
                });
                if prop(node, "show_grid").is_some() {
                    ch = ch.show_grid(prop_bool(node, "show_grid"));
                }
                if prop(node, "show_legend").is_some() {
                    ch = ch.show_legend(prop_bool(node, "show_legend"));
                }
                if let Some(n) = prop_num(node, "grid_levels") {
                    ch = ch.grid_levels(n as usize);
                }
                if let Some(o) = prop_num(node, "fill_opacity") {
                    ch = ch.fill_opacity(o as f32);
                }
                Some(ch.into_any_element())
            }
            "Marquee" => {
                // One proxy row holds all children — the marquee duplicates it.
                let content = self.child_views(node, key, cx);
                let mut m = Marquee::new(SharedString::from(key.to_owned()), move || {
                    div().flex().children(content.clone()).into_any_element()
                });
                if let Some(v) = prop_num(node, "speed") {
                    m = m.speed(v as f32);
                }
                m = m.direction(match prop_str_opt(node, "direction").as_deref() {
                    Some("Right") | Some("right") => MarqueeDirection::Right,
                    _ => MarqueeDirection::Left,
                });
                if prop(node, "pause_on_hover").is_some() {
                    m = m.pause_on_hover(prop_bool(node, "pause_on_hover"));
                }
                if let Some(g) = prop_num(node, "gap") {
                    m = m.gap(px(g as f32));
                }
                if let Some(w) = prop_num(node, "content_width") {
                    m = m.content_width(px(w as f32));
                }
                Some(m.into_any_element())
            }
            "AnimatedCounter" => {
                let initial = prop_num(node, "value").unwrap_or(0.0);
                let duration = prop_num(node, "duration").unwrap_or(1000.0);
                let sig = format!("{initial}\u{1}{duration}");
                let state = self.entity(key, &sig, cx, move |_| {
                    AnimatedCounterState::new(initial)
                        .with_duration(std::time::Duration::from_millis(duration as u64))
                });
                if let Some(v) = prop(node, "value")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_f64())
                    && state.read(cx).target_value() != v
                {
                    state.update(cx, |s, cx| s.set_value(v, cx));
                }
                let mut c = AnimatedCounter::new(SharedString::from(key.to_owned()), state);
                if let Some(d) = prop_num(node, "decimal_places") {
                    c = c.decimal_places(d as usize);
                }
                let pre = prop_str(node, "prefix");
                if !pre.is_empty() {
                    c = c.prefix(pre);
                }
                let suf = prop_str(node, "suffix");
                if !suf.is_empty() {
                    c = c.suffix(suf);
                }
                Some(c.into_any_element())
            }
            "GlassMorphism" => {
                let mut g = GlassMorphism::new();
                if let Some(o) = prop_num(node, "opacity") {
                    g = g.opacity(o as f32);
                }
                if let Some(t) = prop_str_opt(node, "tint").and_then(|h| parse_color(&h)) {
                    g = g.tint(t);
                }
                if prop(node, "border").is_some() {
                    g = g.border(prop_bool(node, "border"));
                }
                g = g.intensity(match prop_str_opt(node, "intensity").as_deref() {
                    Some("Light") | Some("light") => GlassIntensity::Light,
                    Some("Heavy") | Some("heavy") => GlassIntensity::Heavy,
                    _ => GlassIntensity::Medium,
                });
                if prop(node, "noise").is_some() {
                    g = g.noise(prop_bool(node, "noise"));
                }
                for v in self.child_views(node, key, cx) {
                    g = g.child(v);
                }
                Some(g.into_any_element())
            }
            "TiltCard" => {
                let state = self.entity(key, "", cx, TiltCardState::new);
                let mut t = TiltCard::new(SharedString::from(key.to_owned()), state);
                if let Some(i) = prop_num(node, "intensity") {
                    t = t.intensity(i as f32);
                }
                if let Some(c) = prop_str_opt(node, "shadow_color").and_then(|h| parse_color(&h)) {
                    t = t.shadow_color(c);
                }
                for v in self.child_views(node, key, cx) {
                    t = t.child(v);
                }
                Some(t.into_any_element())
            }
            "MagneticButton" => {
                let state = self.entity(key, "", cx, MagneticButtonState::new);
                let mut b = MagneticButton::new(SharedString::from(key.to_owned()), state);
                if let Some(v) = prop_num(node, "strength") {
                    b = b.strength(v as f32);
                }
                if let Some(r) = prop_num(node, "range") {
                    b = b.range(px(r as f32));
                }
                for v in self.child_views(node, key, cx) {
                    b = b.child(v);
                }
                Some(b.into_any_element())
            }
            "TypeWriter" => {
                // Text + speed + the completion hook ride the entity sig.
                let text = {
                    let t = prop_str(node, "text");
                    if t.is_empty() { node_text(node) } else { t }
                };
                let speed = prop_num(node, "speed").unwrap_or(50.0);
                let sig = format!("{}\u{1}{}", text, speed);
                let calls = calls_for(view, node, "complete");
                let weak = cx.entity().downgrade();
                let state = self.entity(key, &sig, cx, move |_| {
                    let mut s = TypeWriterState::new(text)
                        .with_speed(std::time::Duration::from_millis(speed as u64));
                    if !calls.is_empty() {
                        s = s.on_complete(move |cx| {
                            for (name, args) in &calls {
                                let (name, args) = (name.clone(), args.clone());
                                try_update(&weak, cx, |view, cx| view.fire_call(&name, args, cx));
                            }
                        });
                    }
                    s
                });
                let mut w = TypeWriter::new(SharedString::from(key.to_owned()), state);
                if prop(node, "cursor").is_some() {
                    w = w.cursor(prop_bool(node, "cursor"));
                }
                if let Some(ch) = prop_str_opt(node, "cursor_char").and_then(|s| s.chars().next()) {
                    w = w.cursor_char(ch);
                }
                Some(w.into_any_element())
            }
            "TextReveal" => {
                let text = {
                    let t = prop_str(node, "text");
                    if t.is_empty() { node_text(node) } else { t }
                };
                let mut r = TextReveal::new(SharedString::from(key.to_owned()), text);
                r = r.mode(match prop_str_opt(node, "mode").as_deref() {
                    Some("ByLine") | Some("by_line") => RevealMode::ByLine,
                    Some("ByCharacter") | Some("by_character") => RevealMode::ByCharacter,
                    _ => RevealMode::ByWord,
                });
                if let Some(d) = prop_num(node, "stagger") {
                    r = r.stagger(std::time::Duration::from_millis(d as u64));
                }
                if let Some(d) = prop_num(node, "duration") {
                    r = r.duration(std::time::Duration::from_millis(d as u64));
                }
                if let Some(s) = prop_num(node, "text_size") {
                    r = r.text_size(px(s as f32));
                }
                if prop_str(node, "weight").eq_ignore_ascii_case("bold") {
                    r = r.font_weight(gpui::FontWeight::BOLD);
                }
                if let Some(c) = prop_str_opt(node, "color").and_then(|h| parse_color(&h)) {
                    r = r.text_color(c);
                }
                Some(r.into_any_element())
            }
            "AnimatedText" => {
                let text = {
                    let t = prop_str(node, "text");
                    if t.is_empty() { node_text(node) } else { t }
                };
                let mut a = AnimatedText::new(SharedString::from(key.to_owned()), text);
                a = a.animation(match prop_str_opt(node, "animation").as_deref() {
                    Some("FadeDown") | Some("fade_down") => TextAnimation::FadeDown,
                    Some("SlideUp") | Some("slide_up") => TextAnimation::SlideUp,
                    Some("SlideDown") | Some("slide_down") => TextAnimation::SlideDown,
                    Some("Scale") | Some("scale") => TextAnimation::Scale,
                    Some("Wave") | Some("wave") => TextAnimation::Wave,
                    _ => TextAnimation::FadeUp,
                });
                if let Some(d) = prop_num(node, "stagger") {
                    a = a.stagger(std::time::Duration::from_millis(d as u64));
                }
                if let Some(d) = prop_num(node, "duration") {
                    a = a.duration(std::time::Duration::from_millis(d as u64));
                }
                if let Some(s) = prop_num(node, "text_size") {
                    a = a.text_size(px(s as f32));
                }
                if prop_str(node, "weight").eq_ignore_ascii_case("bold") {
                    a = a.font_weight(gpui::FontWeight::BOLD);
                }
                if let Some(c) = prop_str_opt(node, "color").and_then(|h| parse_color(&h)) {
                    a = a.text_color(c);
                }
                Some(a.into_any_element())
            }
            "Spotlight" => {
                let state = self.entity(key, "", cx, |_| SpotlightState::new());
                let mut s = Spotlight::new(SharedString::from(key.to_owned()), state);
                if let Some(c) = prop_str_opt(node, "color").and_then(|h| parse_color(&h)) {
                    s = s.color(c);
                }
                if let Some(v) = prop_num(node, "size") {
                    s = s.size(px(v as f32));
                }
                if let Some(v) = prop_num(node, "intensity") {
                    s = s.intensity(v as f32);
                }
                for v in self.child_views(node, key, cx) {
                    s = s.child(v);
                }
                Some(s.into_any_element())
            }
            "Meteors" => {
                let state = self.entity(key, "", cx, MeteorState::new);
                let mut m = Meteors::new(SharedString::from(key.to_owned()), state);
                if let Some(v) = prop_num(node, "count") {
                    m = m.count(v as usize);
                }
                if let Some(v) = prop_num(node, "speed") {
                    m = m.speed(v as f32);
                }
                if let Some(v) = prop_num(node, "angle") {
                    m = m.angle(v as f32);
                }
                if let Some(c) = prop_str_opt(node, "color").and_then(|h| parse_color(&h)) {
                    m = m.color(c);
                }
                if let Some(v) = prop_num(node, "trail_length") {
                    m = m.trail_length(px(v as f32));
                }
                for v in self.child_views(node, key, cx) {
                    m = m.child(v);
                }
                Some(m.into_any_element())
            }
            "Confetti" => {
                // `auto` bursts on first mount — the entity persists so a
                // re-render never re-fires the burst.
                let auto = prop_bool(node, "auto");
                let count = prop_num(node, "count").unwrap_or(0.0) as usize;
                let colors: Vec<Hsla> = str_list(view, node, "colors")
                    .iter()
                    .filter_map(|h| parse_color(h))
                    .collect();
                let gravity = prop_num(node, "gravity");
                let sig = format!("{count}\u{1}{}\u{1}{gravity:?}", colors.len());
                let state = self.entity(key, &sig, cx, move |cx| {
                    let mut s = ConfettiState::new(cx);
                    if count > 0 {
                        s.set_particle_count(count);
                    }
                    if !colors.is_empty() {
                        s.set_colors(colors);
                    }
                    if let Some(g) = gravity {
                        s.set_gravity(g as f32);
                    }
                    if auto {
                        s.burst(cx);
                    }
                    s
                });
                Some(Confetti::new(SharedString::from(key.to_owned()), state).into_any_element())
            }
            "AnimatedList" => {
                let enter = prop_num(node, "enter_duration").unwrap_or(0.0);
                let exit = prop_num(node, "exit_duration").unwrap_or(0.0);
                let sig = format!("{enter}\u{1}{exit}");
                let state = self.entity(key, &sig, cx, move |cx| {
                    let mut s = AnimatedListState::new(cx);
                    if enter > 0.0 {
                        s = s.enter_duration(std::time::Duration::from_millis(enter as u64));
                    }
                    if exit > 0.0 {
                        s = s.exit_duration(std::time::Duration::from_millis(exit as u64));
                    }
                    s
                });
                let mut l = AnimatedList::new(SharedString::from(key.to_owned()), state);
                for (i, v) in self.child_views(node, key, cx).into_iter().enumerate() {
                    l = l.child_keyed(format!("{key}/{i}"), v);
                }
                Some(l.into_any_element())
            }
            "AnimatedPresence" => {
                let state = self.entity(key, "", cx, |_| AnimatedPresenceState::new());
                let mut a = AnimatedPresence::new(SharedString::from(key.to_owned()), state);
                if prop(node, "visible").is_some() {
                    a = a.show(resolve_bool(view, node, "visible"));
                }
                if let Some(d) = prop_num(node, "enter_duration") {
                    a = a.enter_duration(std::time::Duration::from_millis(d as u64));
                }
                if let Some(d) = prop_num(node, "exit_duration") {
                    a = a.exit_duration(std::time::Duration::from_millis(d as u64));
                }
                for v in self.child_views(node, key, cx) {
                    a = a.child(v);
                }
                Some(a.into_any_element())
            }
            "ResizablePanelGroup" => {
                let state = self.entity_new(key, "", cx, ResizableState::new);
                let horizontal = !matches!(
                    prop_str_opt(node, "axis").as_deref(),
                    Some("Vertical") | Some("vertical")
                );
                let mut g = if horizontal {
                    resizable::h_resizable(SharedString::from(key.to_owned()), state)
                } else {
                    resizable::v_resizable(SharedString::from(key.to_owned()), state)
                };
                for (i, c) in node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "ResizablePanel")
                    .enumerate()
                {
                    let mut p = resizable::resizable_panel();
                    if let Some(v) = prop_num(c, "size") {
                        p = p.size(px(v as f32));
                    }
                    if let Some(v) = prop_num(c, "min_size") {
                        p = p.min_size(px(v as f32));
                    }
                    if let Some(v) = prop_num(c, "max_size") {
                        p = p.max_size(px(v as f32));
                    }
                    if prop(c, "visible").is_some() {
                        p = p.visible(resolve_bool(view, c, "visible"));
                    }
                    let v = self.child_view(c, &format!("{key}/p{i}"), cx);
                    p = p.child(v);
                    g = g.child(p);
                }
                Some(g.into_any_element())
            }
            "Dock" => {
                let state = self.entity(key, "", cx, DockState::new);
                let mut d = Dock::new(SharedString::from(key.to_owned()), state);
                if let Some(v) = prop_num(node, "max_scale") {
                    d = d.max_scale(v as f32);
                }
                if let Some(v) = prop_num(node, "item_size") {
                    d = d.item_size(px(v as f32));
                }
                if let Some(v) = prop_num(node, "gap") {
                    d = d.gap(px(v as f32));
                }
                for v in self.child_views(node, key, cx) {
                    d = d.child(v);
                }
                Some(d.into_any_element())
            }
            "ViewRouter" => {
                // `Route` children pair an id with content. The `route`
                // prop picks the visible one and `replace` drives switches.
                let state = self.entity(key, "", cx, |_| ViewRouterState::new());
                let routes: Vec<(String, AnyView)> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "Route")
                    .enumerate()
                    .map(|(i, c)| {
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                let t = prop_str(c, "label");
                                if t.is_empty() { node_text(c) } else { t }
                            });
                        (id, self.child_view(c, &format!("{key}/r{i}"), cx))
                    })
                    .collect();
                let route = prop(node, "route")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned))
                    .or_else(|| routes.first().map(|(id, _)| id.clone()));
                if let Some(route) = route
                    && let Some((_, view)) = routes.iter().find(|(id, _)| *id == route)
                    && state.read(cx).current_id().as_deref() != Some(route.as_str())
                {
                    let v = view.clone();
                    state.update(cx, |s, cx| {
                        s.replace(
                            route,
                            move |_w: &mut Window, _cx: &mut App| v.clone().into_any_element(),
                            cx,
                        );
                    });
                }
                let mut r = ViewRouter::new(SharedString::from(key.to_owned()), state);
                r = r.transition(match prop_str_opt(node, "transition").as_deref() {
                    Some("SlideRight") | Some("slide_right") => PageTransition::SlideRight,
                    Some("SlideUp") | Some("slide_up") => PageTransition::SlideUp,
                    Some("SlideDown") | Some("slide_down") => PageTransition::SlideDown,
                    Some("Fade") | Some("fade") => PageTransition::Fade,
                    Some("None") | Some("none") => PageTransition::None,
                    _ => PageTransition::SlideLeft,
                });
                Some(r.into_any_element())
            }
            "NavigationMenuWidget" => {
                fn nav_items(children: &[Node]) -> Vec<NavigationMenuItem<String>> {
                    children
                        .iter()
                        .filter(|c| c.element.name == "NavigationMenuItem")
                        .map(|c| {
                            let label = {
                                let t = prop_str(c, "label");
                                if t.is_empty() { node_text(c) } else { t }
                            };
                            let id = prop_str_opt(c, "value")
                                .or_else(|| c.id.clone())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| label.clone());
                            let mut it = NavigationMenuItem::new(id, label);
                            let icon = prop_str(c, "icon");
                            if !icon.is_empty() {
                                it = it.with_icon(icon);
                            }
                            if prop_bool(c, "disabled") {
                                it = it.disabled(true);
                            }
                            let kids = nav_items(&c.children);
                            if !kids.is_empty() {
                                it = it.with_children(kids);
                            }
                            it
                        })
                        .collect()
                }
                let items = nav_items(&node.children);
                let mut m = NavigationMenu::new().items(items);
                m = m.orientation(match prop_str_opt(node, "orientation").as_deref() {
                    Some("Vertical") | Some("vertical") => NavigationMenuOrientation::Vertical,
                    _ => NavigationMenuOrientation::Horizontal,
                });
                let selected = prop(node, "selected")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned));
                if let Some(s) = selected {
                    m = m.selected_id(s);
                }
                let expanded = str_list(view, node, "expanded");
                if !expanded.is_empty() {
                    m = m.expanded_ids(expanded);
                }
                let calls = calls_for(view, node, "select");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    m = m.on_select(move |id: &String, _w, cx| {
                        let id = id.clone();
                        if let Some(path) = &path {
                            let (path, id) = (path.clone(), id.clone());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(id), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.clone());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let calls = calls_for(view, node, "toggle");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    m = m.on_toggle(move |id: &String, open: bool, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.to_string());
                            a.push(open.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(m.into_any_element())
            }
            "FileTree" => {
                // `FileNode` children map to FileNode::file/directory trees.
                fn file_nodes(children: &[Node]) -> Vec<FileNode> {
                    children
                        .iter()
                        .filter(|c| c.element.name == "FileNode")
                        .map(|c| {
                            let path = prop_str(c, "path");
                            let mut n = if prop_bool(c, "directory") {
                                FileNode::directory(&path)
                            } else {
                                FileNode::file(&path)
                            };
                            let name = {
                                let t = prop_str(c, "label");
                                if t.is_empty() { node_text(c) } else { t }
                            };
                            if !name.is_empty() {
                                n = n.with_name(name);
                            }
                            let kids = file_nodes(&c.children);
                            if !kids.is_empty() {
                                n = n.with_children(kids);
                            }
                            if let Some(v) = prop_num(c, "size") {
                                n = n.with_size(v as u64);
                            }
                            if prop_bool(c, "hidden") {
                                n = n.hidden(true);
                            }
                            if prop_bool(c, "lazy") {
                                n = n.with_unloaded_children(true);
                            }
                            n
                        })
                        .collect()
                }
                let mut t = FileTree::new().nodes(file_nodes(&node.children));
                let selected = prop(node, "selected")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned));
                if let Some(p) = selected {
                    t = t.selected_path(p);
                }
                let expanded = str_list(view, node, "expanded");
                if !expanded.is_empty() {
                    t = t.expanded_paths(expanded.iter().map(std::path::PathBuf::from).collect());
                }
                if prop(node, "show_hidden").is_some() {
                    t = t.show_hidden(prop_bool(node, "show_hidden"));
                }
                if prop(node, "show_sizes").is_some() {
                    t = t.show_file_size(prop_bool(node, "show_sizes"));
                }
                let calls = calls_for(view, node, "select");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_select(move |p: &std::path::PathBuf, _w, cx| {
                        let p = p.to_string_lossy().to_string();
                        if let Some(path) = &path {
                            let (path, p) = (path.clone(), p.clone());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(p), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(p.clone());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let calls = calls_for(view, node, "open");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_open(move |p: &std::path::PathBuf, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(p.to_string_lossy().to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let calls = calls_for(view, node, "toggle");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_toggle(move |p: &std::path::PathBuf, open: bool, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(p.to_string_lossy().to_string());
                            a.push(open.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(t.into_any_element())
            }
            "TreeList" => {
                fn tree_nodes(children: &[Node]) -> Vec<TreeNode<String>> {
                    children
                        .iter()
                        .filter(|c| c.element.name == "TreeNode")
                        .map(|c| {
                            let label = {
                                let t = prop_str(c, "label");
                                if t.is_empty() { node_text(c) } else { t }
                            };
                            let id = prop_str_opt(c, "value")
                                .or_else(|| c.id.clone())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| label.clone());
                            let mut n = TreeNode::new(id, label);
                            let icon = prop_str(c, "icon");
                            if !icon.is_empty() {
                                n = n.with_icon(icon);
                            }
                            if prop_bool(c, "disabled") {
                                n.disabled = true;
                            }
                            n.children = tree_nodes(&c.children);
                            n
                        })
                        .collect()
                }
                let mut l = TreeList::new().nodes(tree_nodes(&node.children));
                let selected = prop(node, "selected")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned));
                if let Some(s) = selected {
                    l = l.selected_id(s);
                }
                let expanded = str_list(view, node, "expanded");
                if !expanded.is_empty() {
                    l = l.expanded_ids(expanded);
                }
                let filter = prop_str(node, "filter");
                if !filter.is_empty() {
                    l = l.filter(filter);
                }
                if prop(node, "auto_expand").is_some() {
                    l = l.auto_expand_matches(prop_bool(node, "auto_expand"));
                }
                if prop(node, "highlight").is_some() {
                    l = l.highlight_matches(prop_bool(node, "highlight"));
                }
                let calls = calls_for(view, node, "select");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    l = l.on_select(move |id: &String, _w, cx| {
                        let id = id.clone();
                        if let Some(path) = &path {
                            let (path, id) = (path.clone(), id.clone());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(id), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.clone());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let calls = calls_for(view, node, "toggle");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    l = l.on_toggle(move |id: &String, open: bool, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.to_string());
                            a.push(open.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let calls = calls_for(view, node, "right_click");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    l = l.on_right_click(move |id: &String, _e, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(l.into_any_element())
            }
            "DataTable" => {
                // Rows are `DataRow` children (cells list). Columns are
                // `DataColumn` children whose accessor indexes the row vec.
                let mut col_ids: Vec<String> = Vec::new();
                let columns: Vec<ColumnDef<Vec<SharedString>>> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "DataColumn")
                    .enumerate()
                    .map(|(i, c)| {
                        let header = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| header.clone());
                        col_ids.push(format!("{id}\u{1}{header}"));
                        let mut col = ColumnDef::new(id, header, move |row: &Vec<SharedString>| {
                            row.get(i).cloned().unwrap_or_default()
                        });
                        if let Some(w) = prop_num(c, "width") {
                            col = col.width(px(w as f32));
                        }
                        if prop(c, "sortable").is_some() {
                            col.sortable = prop_bool(c, "sortable");
                        }
                        if prop(c, "resizable").is_some() {
                            col.resizable = prop_bool(c, "resizable");
                        }
                        col
                    })
                    .collect();
                let rows: Vec<Vec<SharedString>> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "DataRow")
                    .map(|c| match prop(c, "cells").map(|v| view.resolve(v)) {
                        Some(Json::Array(a)) => a
                            .iter()
                            .filter_map(|v| v.as_str().map(SharedString::from))
                            .collect(),
                        _ => str_list(view, c, "cells")
                            .iter()
                            .map(SharedString::from)
                            .collect(),
                    })
                    .collect();
                let sig = format!(
                    "{}\u{2}{}",
                    col_ids.join("\u{1}"),
                    rows.iter()
                        .map(|r| {
                            r.iter()
                                .map(SharedString::as_ref)
                                .collect::<Vec<_>>()
                                .join("\u{1}")
                        })
                        .collect::<Vec<_>>()
                        .join("\u{2}")
                );
                let table = self.entity(key, &sig, cx, move |cx| DataTable::new(rows, columns, cx));
                let any: AnyView = table.into();
                Some(any.into_any_element())
            }
            "SortableList" => {
                // `items` strings are the drag payload. Reorder writes back.
                let items = str_list(view, node, "items");
                let sig = items.join("\u{1}");
                let state = self.entity(key, &sig, cx, move |_| SortableListState::new(items));
                let mut l = SortableList::new(state, move |label: &String, _i, dragging| {
                    let mut d = div()
                        .flex()
                        .items_center()
                        .px_2()
                        .py_1()
                        .child(label.clone());
                    if dragging {
                        d = d.opacity(0.5);
                    }
                    d.into_any_element()
                });
                l = l.direction(match prop_str_opt(node, "direction").as_deref() {
                    Some("Horizontal") | Some("horizontal") => gpui::Axis::Horizontal,
                    _ => gpui::Axis::Vertical,
                });
                if let Some(g) = prop_num(node, "gap") {
                    l = l.gap(px(g as f32));
                }
                let calls = calls_for(view, node, "reorder");
                let path = binding_of(node, "items");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    l = l.on_reorder(move |items: Vec<String>, _w, cx| {
                        if let Some(path) = &path {
                            let (path, items) = (path.clone(), items.clone());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(
                                    &path,
                                    Json::Array(
                                        items.iter().map(|i| Json::String(i.clone())).collect(),
                                    ),
                                    cx,
                                )
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(items.len().to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(l.into_any_element())
            }
            "InfiniteScroll" => {
                let state = self.entity_new(key, "", cx, InfiniteScrollState::new);
                let mut l = InfiniteScroll::new(state);
                if let Some(v) = prop_num(node, "threshold") {
                    l = l.threshold(v as f32);
                }
                for (i, c) in node.children.iter().enumerate() {
                    match c.id.as_deref() {
                        Some("loading") => {
                            l = l.loading_indicator(self.child_view(
                                c,
                                &format!("{key}/loading"),
                                cx,
                            ));
                        }
                        Some("end") => {
                            l = l.end_indicator(self.child_view(c, &format!("{key}/end"), cx));
                        }
                        _ => {
                            l = l.child(self.child_view(c, &format!("{key}/{i}"), cx));
                        }
                    }
                }
                let calls = calls_for(view, node, "load");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    l = l.on_load_more(move |page: usize, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(page.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(l.into_any_element())
            }
            "CropArea" => {
                let state = self.entity(key, "", cx, CropAreaState::new);
                let mut c = CropArea::new(SharedString::from(key.to_owned()), state);
                if let Some(v) = prop_num(node, "aspect_ratio") {
                    c = c.aspect_ratio(v as f32);
                }
                if let Some(v) = prop_num(node, "min_size") {
                    c = c.min_size(v as f32);
                }
                for v in self.child_views(node, key, cx) {
                    c = c.child(v);
                }
                Some(c.into_any_element())
            }
            "DropZone" => {
                let mut z = DropZone::<String>::new(SharedString::from(key.to_owned()));
                z = z.drop_zone_style(match prop_str_opt(node, "variant").as_deref() {
                    Some("Solid") | Some("solid") => DropZoneStyle::Solid,
                    Some("Filled") | Some("filled") => DropZoneStyle::Filled,
                    _ => DropZoneStyle::Dashed,
                });
                if prop(node, "active").is_some() {
                    z = z.active(resolve_bool(view, node, "active"));
                }
                if let Some(v) = prop_num(node, "min_height") {
                    z = z.min_h(px(v as f32));
                }
                for v in self.child_views(node, key, cx) {
                    z = z.child(v);
                }
                let calls = calls_for(view, node, "drop");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    z = z.on_drop(move |data: &DragData<String>, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(data.data.clone());
                            if let Some(l) = &data.label {
                                a.push(l.to_string());
                            }
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(z.into_any_element())
            }
            "Editor" => {
                // The wasm tree-sitter stub parses nothing, so this edits plain text.
                let content = prop_str_opt(node, "value").unwrap_or_default();
                let language = prop_str_opt(node, "language");
                let line_numbers =
                    prop(node, "line_numbers").map(|_| prop_bool(node, "line_numbers"));
                let sig = format!("{content}\u{1}{language:?}\u{1}{line_numbers:?}");
                let state = self.entity_new(key, &sig, cx, move |cx| {
                    let state = cx.new(EditorState::new);
                    state.update(cx, |st, cx| {
                        st.set_content(&content, cx);
                        if let Some(l) = &language {
                            st.set_language(EditorLanguage::from_extension(l));
                        }
                        if let Some(b) = line_numbers {
                            st.show_line_numbers = b;
                            cx.notify();
                        }
                    });
                    state
                });
                let mut e = Editor::new(&state);
                if let Some(v) = prop_num(node, "min_lines") {
                    e = e.min_lines(v as usize);
                }
                if let Some(v) = prop_num(node, "max_lines") {
                    e = e.max_lines(v as usize);
                }
                if prop(node, "show_border").is_some() {
                    e = e.show_border(prop_bool(node, "show_border"));
                }
                Some(e.into_any_element())
            }
            "Separator" => {
                let mut s = Separator::new().orientation(
                    match prop_str_opt(node, "orientation").as_deref() {
                        Some("vertical") | Some("Vertical") => SeparatorOrientation::Vertical,
                        _ => SeparatorOrientation::Horizontal,
                    },
                );
                let label = prop_str(node, "label");
                if !label.is_empty() {
                    s = s.label(label);
                }
                if prop_bool(node, "decorative") {
                    s = s.decorative(true);
                }
                Some(s.into_any_element())
            }
            "Skeleton" => {
                let mut s =
                    Skeleton::new().variant(match prop_str_opt(node, "variant").as_deref() {
                        Some("Circle") | Some("circle") => SkeletonVariant::Circle,
                        Some("Rect") | Some("rect") => SkeletonVariant::Rect,
                        _ => SkeletonVariant::Text,
                    });
                if prop_bool(node, "secondary") {
                    s = s.secondary(true);
                }
                Some(s.into_any_element())
            }
            "Spinner" => {
                let mut s = Spinner::new()
                    .size(match prop_str_opt(node, "size").as_deref() {
                        Some("Xs") => SpinnerSize::Xs,
                        Some("Sm") => SpinnerSize::Sm,
                        Some("Lg") => SpinnerSize::Lg,
                        Some("Xl") => SpinnerSize::Xl,
                        _ => SpinnerSize::Md,
                    })
                    .variant(match prop_str_opt(node, "variant").as_deref() {
                        Some("Primary") => SpinnerVariant::Primary,
                        Some("Secondary") => SpinnerVariant::Secondary,
                        Some("Muted") => SpinnerVariant::Muted,
                        _ => SpinnerVariant::Default,
                    });
                let label = node_text(node);
                if !label.is_empty() {
                    s = s.label(label);
                }
                Some(s.into_any_element())
            }
            "KBD" => {
                let mut k = KBD::new({
                    let keys = prop_str(node, "keys");
                    if keys.is_empty() {
                        node_text(node)
                    } else {
                        keys
                    }
                });
                k = k.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => KBDSize::Sm,
                    Some("Lg") | Some("Xl") => KBDSize::Lg,
                    _ => KBDSize::Md,
                });
                Some(k.into_any_element())
            }
            "Accordion" => {
                let mut acc = Accordion::new(SharedString::from(key.to_owned()));
                if prop_bool(node, "multiple") {
                    acc = acc.multiple(true);
                }
                if matches!(prop(node, "bordered"), Some(Value::Bool(false))) {
                    acc = acc.bordered(false);
                }
                if prop_bool(node, "disabled") {
                    acc = acc.disabled(true);
                }
                for (i, child) in node.children.iter().enumerate() {
                    let title = {
                        let t = prop_str(child, "title");
                        if t.is_empty() { node_text(child) } else { t }
                    };
                    let open = prop_bool(child, "open") || resolve_bool(view, child, "open");
                    let content = self.child_view(child, &format!("{key}/{i}"), cx);
                    acc =
                        acc.item(move |item| item.title(title.clone()).content(content).open(open));
                }
                let calls = calls_for(view, node, "change");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    acc = acc.on_change(move |indices: &[usize], _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(format!("{indices:?}"));
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(acc.into_any_element())
            }
            "AvatarGroup" => {
                let items: Vec<AvatarItem> = node
                    .children
                    .iter()
                    .map(|c| {
                        let mut it = AvatarItem::new();
                        let name = prop_str(c, "name");
                        let src = prop_str(c, "src");
                        let fb = prop_str(c, "fallback");
                        if !name.is_empty() {
                            it = it.name(name);
                        }
                        if !src.is_empty() {
                            it = it.src(src);
                        }
                        if !fb.is_empty() {
                            it = it.fallback_text(fb);
                        }
                        it
                    })
                    .collect();
                let mut g = AvatarGroup::new(items);
                if let Some(max) = prop_num(node, "limit") {
                    g = g.max_visible(max as usize);
                }
                Some(g.into_any_element())
            }
            "Breadcrumbs" => {
                // `BreadcrumbItem` children carry `label` and `icon`.
                let items: Vec<BreadcrumbItem<usize>> = node
                    .children
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let label = {
                            let l = prop_str(c, "label");
                            if l.is_empty() { node_text(c) } else { l }
                        };
                        BreadcrumbItem {
                            id: i,
                            label: label.into(),
                            icon: prop_str_opt(c, "icon").map(Into::into),
                        }
                    })
                    .collect();
                let mut b = Breadcrumbs::<usize>::new(cx).items(items);
                let calls = calls_for(view, node, "click");
                if !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    b = b.on_click(move |id: &usize, _w, cx| {
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(b.into_any_element())
            }
            "ExpandableCard" => {
                let state = self.entity(key, "", cx, |_| ExpandableCardState::new());
                // `expanded` pushes the bound flag into the state.
                if prop(node, "expanded").is_some() {
                    let want = resolve_bool(view, node, "expanded");
                    state.update(cx, |s, cx| {
                        if want {
                            s.expand(cx);
                        } else {
                            s.collapse(cx);
                        }
                    });
                }
                let mut card = ExpandableCard::new(SharedString::from(key.to_owned()), state);
                // `#expanded` children hold the expanded content —
                // everything else renders in the collapsed slot.
                let mut collapsed: Vec<AnyView> = Vec::new();
                let mut expanded: Vec<AnyView> = Vec::new();
                for (i, c) in node.children.iter().enumerate() {
                    let v = self.child_view(c, &format!("{key}/{i}"), cx);
                    if c.id.as_deref() == Some("expanded") {
                        expanded.push(v);
                    } else {
                        collapsed.push(v);
                    }
                }
                let text = node_text(node);
                if collapsed.is_empty() && !text.is_empty() {
                    card = card.collapsed(div().child(text));
                }
                for v in collapsed {
                    card = card.collapsed(v);
                }
                for v in expanded {
                    card = card.expanded(v);
                }
                Some(card.into_any_element())
            }
            "FloatingActionButton" => {
                let state = self.entity(key, "", cx, |_| FABState::new());
                let mut fab = FloatingActionButton::new(SharedString::from(key.to_owned()), state);
                let icon = prop_str(node, "icon");
                if !icon.is_empty() {
                    fab = fab.icon(icon);
                }
                fab = fab.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => FABSize::Sm,
                    Some("Lg") | Some("Xl") => FABSize::Lg,
                    _ => FABSize::Md,
                });
                for (i, child) in node.children.iter().enumerate() {
                    let id = child.id.clone().unwrap_or_else(|| format!("{key}/{i}"));
                    let icon = {
                        let s = prop_str(child, "icon");
                        if s.is_empty() { node_text(child) } else { s }
                    };
                    if let Some(h) = handler(view, child, "click", cx) {
                        fab = fab.action(id, icon, move |w, cx| h(w, cx));
                    }
                }
                Some(fab.into_any_element())
            }
            "CopyButton" => {
                let text = prop_str(node, "text");
                let t = text.clone();
                let state =
                    self.entity(key, "", cx, |_| CopyButtonState::new(SharedString::from(t)));
                if !text.is_empty() {
                    state.update(cx, |s, _| s.set_text(SharedString::from(text)));
                }
                Some(CopyButton::new(SharedString::from(key.to_owned()), state).into_any_element())
            }
            "Radio" => {
                let mut r = Radio::new(SharedString::from(key.to_owned()));
                let label = node_text(node);
                if !label.is_empty() {
                    r = r.label(label);
                }
                r = r.checked(
                    resolve_bool(view, node, "selected") || resolve_bool(view, node, "checked"),
                );
                if prop_bool(node, "disabled") {
                    r = r.disabled(true);
                }
                if let Some(f) = change(view, node, cx, "checked") {
                    r = r.on_click(move |w, cx| f(Json::Bool(true), w, cx));
                }
                Some(r.into_any_element())
            }
            "RadioGroup" => {
                // `Radio` children carry `label`, `selected`, `disabled`.
                let options: Vec<String> = node
                    .children
                    .iter()
                    .map(|c| {
                        let l = prop_str(c, "label");
                        if l.is_empty() { node_text(c) } else { l }
                    })
                    .collect();
                let mut g = RadioGroup::new(SharedString::from(key.to_owned()));
                if prop_str(node, "layout") == "Horizontal" {
                    g = g.layout(RadioLayout::Horizontal);
                }
                if prop_bool(node, "disabled") {
                    g = g.disabled(true);
                }
                // `selected` binds the index — a child `selected` flag wins.
                let selected = node
                    .children
                    .iter()
                    .position(|c| prop_bool(c, "selected"))
                    .or_else(|| {
                        prop(node, "selected")
                            .map(|v| view.resolve(v))
                            .and_then(|j| j.as_u64())
                            .map(|n| n as usize)
                    });
                g = g.selected_index(selected);
                for (i, label) in options.iter().enumerate() {
                    g = g.child(
                        Radio::new(SharedString::from(format!("{key}/{i}"))).label(label.clone()),
                    );
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    let options = options.clone();
                    g = g.on_change(move |i: &usize, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            let i = *i;
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(i), cx)
                            });
                        }
                        let label = options.get(*i).cloned().unwrap_or_default();
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(label.clone());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(g.into_any_element())
            }
            "Slider" => {
                let state = self.entity(key, "", cx, SliderState::new);
                let (min, max, step) = (
                    prop_num(node, "min").unwrap_or(0.0) as f32,
                    prop_num(node, "max").unwrap_or(100.0) as f32,
                    prop_num(node, "step").unwrap_or(1.0) as f32,
                );
                state.update(cx, |s, cx| {
                    if s.min() != min {
                        s.set_min(min, cx);
                    }
                    if s.max() != max {
                        s.set_max(max, cx);
                    }
                    if s.step() != step {
                        s.set_step(step, cx);
                    }
                });
                if prop(node, "value").is_some() {
                    let v = prop(node, "value")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_f64())
                        .unwrap_or(0.0) as f32;
                    if v != state.read(cx).value() {
                        state.update(cx, |s, cx| s.set_value(v, cx));
                    }
                }
                let mut s = Slider::new(state);
                if prop_bool(node, "vertical") {
                    s = s.vertical();
                }
                s = s.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => SliderSize::Sm,
                    Some("Lg") | Some("Xl") => SliderSize::Lg,
                    _ => SliderSize::Md,
                });
                if prop_bool(node, "disabled") {
                    s = s.disabled(true);
                }
                if prop_bool(node, "show_value") {
                    s = s.show_value(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "value");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    s = s.on_change(move |v: f32, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(v as f64), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(format!("{v}"));
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(s.into_any_element())
            }
            "Rating" => {
                let state = self.entity(key, "", cx, RatingState::new);
                if let Some(max) = prop_num(node, "max") {
                    let max = max as u8;
                    if max != state.read(cx).max_rating() {
                        state.update(cx, |s, cx| s.set_max_rating(max, cx));
                    }
                }
                if prop_bool(node, "half") != state.read(cx).allows_half() {
                    state.update(cx, |s, cx| s.set_allows_half(true, cx));
                }
                if prop(node, "value").is_some() {
                    let v = prop(node, "value")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_f64())
                        .unwrap_or(0.0) as f32;
                    if v != state.read(cx).value() {
                        state.update(cx, |s, cx| s.set_value(v, cx));
                    }
                }
                let mut r = Rating::new(state);
                r = r.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => RatingSize::Sm,
                    Some("Lg") | Some("Xl") => RatingSize::Lg,
                    _ => RatingSize::Md,
                });
                if prop_bool(node, "disabled") || prop_bool(node, "readonly") {
                    r = r.read_only(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "value");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    r = r.on_change(move |v: f32, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(v as f64), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(format!("{v}"));
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(r.into_any_element())
            }
            "Stepper" => {
                // Steps live inside the entity — a changed step list or
                // direction recreates it via the signature.
                let items: Vec<StepItem> = node
                    .children
                    .iter()
                    .map(|c| {
                        let mut it = StepItem::new({
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        });
                        let desc = prop_str(c, "description");
                        if !desc.is_empty() {
                            it = it.description(desc);
                        }
                        if let Some(icon) = prop_str_opt(c, "icon") {
                            it = it.icon(icon);
                        }
                        it = it.status(match prop_str_opt(c, "status").as_deref() {
                            Some("Completed") => StepStatus::Completed,
                            Some("Current") => StepStatus::Current,
                            Some("Error") => StepStatus::Error,
                            _ => StepStatus::Pending,
                        });
                        it
                    })
                    .collect();
                let sig = format!(
                    "{}|{}|{}",
                    prop_bool(node, "linear"),
                    prop_str(node, "layout"),
                    items
                        .iter()
                        .map(|i| i.title.to_string())
                        .collect::<Vec<_>>()
                        .join("\u{1}")
                );
                let linear = prop_bool(node, "linear");
                let state = self.entity(key, &sig, cx, move |cx| {
                    StepperState::new(cx).with_steps(items).with_linear(linear)
                });
                if prop(node, "selected").is_some() {
                    let v = prop(node, "selected")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_u64())
                        .unwrap_or(0) as usize;
                    if v != state.read(cx).current_step() {
                        state.update(cx, |s, cx| s.set_current_step(v, cx));
                    }
                }
                let mut st = Stepper::new(state);
                if prop_str(node, "layout") == "Vertical" {
                    st = st.vertical();
                }
                if prop_bool(node, "clickable") {
                    st = st.clickable(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    st = st.on_step_change(move |i: usize, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(i), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(i.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(st.into_any_element())
            }
            "Tabs" => {
                // `Tab` children carry `label` — their rendered self is
                // the panel content.
                let mut tabs: Vec<TabItem<usize>> = Vec::new();
                let mut panels: Vec<TabPanel> = Vec::new();
                for (i, c) in node.children.iter().enumerate() {
                    let label = {
                        let t = prop_str(c, "label");
                        if t.is_empty() {
                            format!("Tab {}", i + 1)
                        } else {
                            t
                        }
                    };
                    let mut item = TabItem::new(i, label);
                    if prop_bool(c, "disabled") {
                        item = item.disabled(true);
                    }
                    tabs.push(item);
                    let v = self.child_view(c, &format!("{key}/{i}"), cx);
                    panels.push(TabPanel::new(move || v.clone()));
                }
                let mut t = Tabs::<usize>::new().tabs(tabs).panels(panels);
                t = t.variant(match prop_str_opt(node, "variant").as_deref() {
                    Some("Enclosed") | Some("Outline") | Some("Folder") => TabVariant::Enclosed,
                    Some("Pills") | Some("Pill") | Some("Segmented") => TabVariant::Pills,
                    _ => TabVariant::Underline,
                });
                if prop(node, "selected").is_some() {
                    let i = prop(node, "selected")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_u64())
                        .unwrap_or(0) as usize;
                    t = t.selected_index(i);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_change(move |i: &usize, _w, cx| {
                        let i = *i;
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(i), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(i.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(t.into_any_element())
            }
            "Pagination" => {
                let total = prop_num(node, "total").unwrap_or(1.0) as usize;
                let current = prop(node, "page")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_u64())
                    .map(|n| n as usize)
                    .unwrap_or(1);
                let mut p = Pagination::new()
                    .current_page(current)
                    .total_pages(total)
                    .siblings(prop_num(node, "visible").unwrap_or(1.0) as usize)
                    .show_edges(!prop_bool(node, "compact"));
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "page");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    p = p.on_page_change(move |page: usize, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(page), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(page.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(p.into_any_element())
            }
            "Gauge" => {
                let mut g = Gauge::new(SharedString::from(key.to_owned())).size(
                    match prop_str_opt(node, "size").as_deref() {
                        Some("Sm") | Some("Xs") => GaugeSize::Sm,
                        Some("Lg") | Some("Xl") => GaugeSize::Lg,
                        _ => GaugeSize::Md,
                    },
                );
                let v = prop(node, "value")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_f64())
                    .unwrap_or_else(|| prop_num(node, "value").unwrap_or(0.0));
                g = g.value(v as f32);
                let label = node_text(node);
                if !label.is_empty() {
                    g = g.label(label);
                }
                Some(g.into_any_element())
            }
            "Textarea" => {
                let mut t = Textarea::new(SharedString::from(key.to_owned()));
                if prop(node, "value").is_some() {
                    let text = prop(node, "value")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_str().map(str::to_owned))
                        .unwrap_or_default();
                    if !text.is_empty() {
                        t = t.value(text);
                    }
                }
                let ph = prop_str(node, "placeholder");
                if !ph.is_empty() {
                    t = t.placeholder(ph);
                }
                t = t.variant(match prop_str_opt(node, "variant").as_deref() {
                    Some("Outline") => InputVariant::Outline,
                    Some("Ghost") => InputVariant::Ghost,
                    _ => InputVariant::Default,
                });
                if let Some(r) = prop_num(node, "rows") {
                    t = t.rows(r as usize);
                }
                if let Some(r) = prop_num(node, "min_rows") {
                    t = t.min_rows(r as usize);
                }
                if let Some(r) = prop_num(node, "max_rows") {
                    t = t.max_rows(r as usize);
                }
                if prop_bool(node, "auto_grow") {
                    t = t.auto_grow(true);
                }
                if prop_bool(node, "resizable") {
                    t = t.resizable(true);
                }
                if prop_bool(node, "disabled") {
                    t = t.disabled(true);
                }
                if prop_bool(node, "error") {
                    t = t.error(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "value");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_change(move |v: SharedString, _w, cx| {
                        if let Some(path) = &path {
                            let (path, s) = (path.clone(), v.to_string());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(s), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(v.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                let blurs = calls_for(view, node, "blur");
                if !blurs.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_blur(move |v: SharedString, _w, cx| {
                        for (name, args) in &blurs {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(v.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(t.into_any_element())
            }
            "NumberInputField" => {
                // min/max/step/precision have no getters — they bake into
                // the entity signature and recreate the state when changed.
                let (min, max, step, prec) = (
                    prop_num(node, "min"),
                    prop_num(node, "max"),
                    prop_num(node, "step").unwrap_or(1.0),
                    prop_num(node, "precision").unwrap_or(0.0) as usize,
                );
                let sig = format!("{min:?}|{max:?}|{step}|{prec}");
                let state = self.entity(key, &sig, cx, move |cx| {
                    let mut s = NumberInputState::new(cx);
                    s.set_min(min, cx);
                    s.set_max(max, cx);
                    s.set_step(step);
                    s.set_precision(prec);
                    s
                });
                if prop(node, "value").is_some() {
                    let v = prop(node, "value")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_f64())
                        .unwrap_or(0.0);
                    if v != state.read(cx).value() {
                        state.update(cx, |s, cx| s.set_value(v, cx));
                    }
                }
                let mut n = NumberInput::new(state);
                n = n.size(match prop_str_opt(node, "size").as_deref() {
                    Some("XSmall") | Some("Small") => NumberInputSize::Sm,
                    Some("Large") | Some("XLarge") => NumberInputSize::Lg,
                    _ => NumberInputSize::Md,
                });
                let ph = prop_str(node, "placeholder");
                if !ph.is_empty() {
                    n = n.placeholder(ph);
                }
                if prop(node, "appearance").is_some() {
                    n = n.show_buttons(prop_bool(node, "appearance"));
                }
                if prop_bool(node, "disabled") {
                    n = n.disabled(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "value");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    n = n.on_change(move |v: f64, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(v), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(format!("{v}"));
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(n.into_any_element())
            }
            "InlineEdit" => {
                let state = self.entity(key, "", cx, InlineEditState::new);
                if prop(node, "value").is_some() {
                    let v = prop(node, "value")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_str().map(str::to_owned))
                        .unwrap_or_default();
                    if v != state.read(cx).value() {
                        state.update(cx, |s, cx| s.set_value(v, cx));
                    }
                }
                let mut e = InlineEdit::new(state);
                let ph = prop_str(node, "placeholder");
                if !ph.is_empty() {
                    e = e.placeholder(ph);
                }
                if prop_bool(node, "disabled") {
                    e = e.disabled(true);
                }
                e = e.trigger(match prop_str_opt(node, "trigger").as_deref() {
                    Some("DoubleClick") => InlineEditTrigger::DoubleClick,
                    _ => InlineEditTrigger::Click,
                });
                let saves = calls_for(view, node, "save");
                let path = binding_of(node, "value");
                if path.is_some() || !saves.is_empty() {
                    let weak = cx.entity().downgrade();
                    e = e.on_save(move |v: &str, _w, cx| {
                        if let Some(path) = &path {
                            let (path, s) = (path.clone(), v.to_owned());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(s), cx)
                            });
                        }
                        for (name, args) in &saves {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(v.to_owned());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                if let Some(h) = handler(view, node, "cancel", cx) {
                    e = e.on_cancel(h);
                }
                Some(e.into_any_element())
            }
            "TagInput" => {
                let state = self.entity(key, "", cx, TagInputState::new);
                if let Some(mt) = prop_num(node, "max_tags") {
                    let mt = Some(mt as usize);
                    if mt != state.read(cx).max_tags() {
                        state.update(cx, |s, cx| s.set_max_tags(mt, cx));
                    }
                }
                if prop(node, "tags").is_some() {
                    let tags: Vec<String> = match prop(node, "tags").map(|v| view.resolve(v)) {
                        Some(Json::Array(a)) => a
                            .iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect(),
                        Some(Json::String(s)) => s
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .map(str::to_owned)
                            .collect(),
                        _ => Vec::new(),
                    };
                    let cur: Vec<String> = state
                        .read(cx)
                        .tags()
                        .iter()
                        .map(|t| t.to_string())
                        .collect();
                    if tags != cur {
                        state.update(cx, |s, cx| s.set_tags(tags.clone(), cx));
                    }
                }
                let mut t = TagInput::new(state);
                let ph = prop_str(node, "placeholder");
                if !ph.is_empty() {
                    t = t.placeholder(ph);
                }
                if prop_bool(node, "disabled") {
                    t = t.disabled(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "tags");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    t = t.on_change(move |tags: &[SharedString], _w, cx| {
                        let json =
                            Json::Array(tags.iter().map(|t| Json::String(t.to_string())).collect());
                        if let Some(path) = &path {
                            let (path, json) = (path.clone(), json.clone());
                            try_update(&weak, cx, |view, cx| view.update_state(&path, json, cx));
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(
                                tags.iter()
                                    .map(|t| t.as_ref())
                                    .collect::<Vec<_>>()
                                    .join(","),
                            );
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(t.into_any_element())
            }
            "RangeSlider" => {
                let state = self.entity(key, "", cx, RangeSliderState::new);
                let (min, max, step) = (
                    prop_num(node, "min").unwrap_or(0.0) as f32,
                    prop_num(node, "max").unwrap_or(100.0) as f32,
                    prop_num(node, "step").unwrap_or(1.0) as f32,
                );
                state.update(cx, |s, cx| {
                    if s.min() != min {
                        s.set_min(min, cx);
                    }
                    if s.max() != max {
                        s.set_max(max, cx);
                    }
                    if s.step() != step {
                        s.set_step(step, cx);
                    }
                });
                if prop(node, "value").is_some() {
                    let pair = match prop(node, "value").map(|v| view.resolve(v)) {
                        Some(Json::Array(a)) if a.len() == 2 => Some((
                            a[0].as_f64().unwrap_or(0.0) as f32,
                            a[1].as_f64().unwrap_or(100.0) as f32,
                        )),
                        Some(Json::String(s)) => {
                            let mut it = s.split(',');
                            match (it.next(), it.next()) {
                                (Some(a), Some(b)) => Some((
                                    a.trim().parse().unwrap_or(0.0),
                                    b.trim().parse().unwrap_or(100.0),
                                )),
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    if let Some((lo, hi)) = pair
                        && (lo, hi) != state.read(cx).range()
                    {
                        state.update(cx, |s, cx| s.set_range(lo, hi, cx));
                    }
                }
                let mut r = RangeSlider::new(state);
                r = r.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => SliderSize::Sm,
                    Some("Lg") | Some("Xl") => SliderSize::Lg,
                    _ => SliderSize::Md,
                });
                if prop_bool(node, "vertical") {
                    r = r.vertical();
                }
                if prop_bool(node, "disabled") {
                    r = r.disabled(true);
                }
                if prop_bool(node, "show_values") {
                    r = r.show_values(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "value");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    r = r.on_change(move |lo: f32, hi: f32, _w, cx| {
                        if let Some(path) = &path {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(
                                    &path,
                                    Json::Array(vec![Json::from(lo as f64), Json::from(hi as f64)]),
                                    cx,
                                )
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(format!("{lo},{hi}"));
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(r.into_any_element())
            }
            "SegmentedNav" => {
                // Items are (id, label) pairs from SegmentedItem children,
                // `selected` binds a zero-based index like Tabs.
                let items: Vec<(String, String)> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "SegmentedItem")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| label.clone());
                        (id, label)
                    })
                    .collect();
                let selected = prop(node, "selected")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_u64())
                    .map(|i| i as usize);
                let initial = selected
                    .and_then(|i| items.get(i))
                    .map(|(id, _)| id.clone())
                    .unwrap_or_default();
                let sig = format!(
                    "{}\u{1}{}",
                    items
                        .iter()
                        .map(|(id, _)| id.as_str())
                        .collect::<Vec<_>>()
                        .join("\u{1}"),
                    initial
                );
                let state = self.entity(key, &sig, cx, move |_| SegmentedNavState::new(initial));
                if let Some(i) = selected
                    && let Some((id, _)) = items.get(i)
                    && state.read(cx).active().as_str() != id.as_str()
                {
                    let id = id.clone();
                    state.update(cx, |s, cx| s.set_active(id, cx));
                }
                let mut nav = SegmentedNav::new(SharedString::from(key.to_owned()), state);
                for (id, label) in &items {
                    nav = nav.item(id.clone(), label.clone());
                }
                nav = nav.size(match prop_str_opt(node, "size").as_deref() {
                    Some("Sm") | Some("Xs") => SegmentedNavSize::Sm,
                    Some("Lg") | Some("Xl") => SegmentedNavSize::Lg,
                    _ => SegmentedNavSize::Md,
                });
                if let Some(d) = prop_num(node, "duration") {
                    nav = nav.duration(std::time::Duration::from_secs_f64(d));
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "selected");
                if path.is_some() || !calls.is_empty() {
                    let ids: Vec<String> = items.iter().map(|(id, _)| id.clone()).collect();
                    let weak = cx.entity().downgrade();
                    nav = nav.on_change(move |id: SharedString, _w, cx| {
                        let idx = ids.iter().position(|i| i == id.as_ref());
                        if let (Some(path), Some(idx)) = (&path, idx) {
                            let path = path.clone();
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::from(idx as u64), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(id.to_string());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(nav.into_any_element())
            }
            "Dropdown" => {
                let state = self.entity(key, "", cx, DropdownState::new);
                // `#trigger` child wins as the trigger. Otherwise a plain
                // button row from the `label` prop.
                let trigger: AnyElement = match node
                    .children
                    .iter()
                    .position(|c| c.id.as_deref() == Some("trigger"))
                {
                    Some(i) => self
                        .child_view(&node.children[i], &format!("{key}/trigger"), cx)
                        .into_any_element(),
                    None => div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(prop_str(node, "label"))
                        .child("▾")
                        .into_any_element(),
                };
                let items: Vec<DropdownItem> = node
                    .children
                    .iter()
                    .filter(|c| c.element.name == "DropdownItem")
                    .map(|c| {
                        let label = {
                            let t = prop_str(c, "label");
                            if t.is_empty() { node_text(c) } else { t }
                        };
                        if prop_bool(c, "separator") {
                            return DropdownItem::separator();
                        }
                        let id = prop_str_opt(c, "id")
                            .or_else(|| c.id.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| label.clone());
                        let mut it = DropdownItem::new(id, label);
                        let icon = prop_str(c, "icon");
                        if !icon.is_empty() {
                            it = it.icon(icon);
                        }
                        if prop_bool(c, "disabled") {
                            it = it.disabled(true);
                        }
                        if prop_bool(c, "destructive") {
                            it = it.destructive(true);
                        }
                        if let Some(h) = handler(view, c, "click", cx) {
                            it = it.on_click(h);
                        }
                        it
                    })
                    .collect();
                let mut d = Dropdown::new(state, trigger).items(items);
                d = d.align(match prop_str_opt(node, "align").as_deref() {
                    Some("End") => DropdownAlign::End,
                    _ => DropdownAlign::Start,
                });
                if let Some(w) = prop_num(node, "min_width") {
                    d = d.min_width(px(w as f32));
                }
                Some(d.into_any_element())
            }
            "Combobox" => {
                // Cache the widget entity (it owns the focus handle).
                // Selection/search state lives in a separate stable entity.
                let options: Vec<String> = match prop(node, "options").map(|v| view.resolve(v)) {
                    Some(Json::Array(a)) => a
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect(),
                    Some(Json::String(s)) => s
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    _ => Vec::new(),
                };
                let cstate = self.entity(&format!("{key}/state"), "", cx, |_| {
                    ComboboxState::<String>::new()
                });
                if prop(node, "value").is_some() {
                    let v = prop(node, "value")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_str().map(str::to_owned))
                        .unwrap_or_default();
                    let want: Vec<String> = if v.is_empty() { vec![] } else { vec![v] };
                    if cstate.read(cx).selected != want {
                        cstate.update(cx, |s, _| s.selected = want);
                    }
                }
                let ph = prop_str(node, "placeholder");
                let (multi, disabled, clearable) = (
                    prop_bool(node, "multiple"),
                    prop_bool(node, "disabled"),
                    prop_bool(node, "clearable"),
                );
                let sig = format!(
                    "{}\u{1}{ph}\u{1}{multi}\u{1}{disabled}\u{1}{clearable}",
                    options.join("\u{1}")
                );
                let calls = calls_for(view, node, "change");
                let searches = calls_for(view, node, "search");
                let path = binding_of(node, "value");
                let weak = cx.entity().downgrade();
                let widget = self.entity(key, &sig, cx, move |cx| {
                    let mut c = Combobox::<String>::new(options.clone(), &cstate, cx);
                    if !ph.is_empty() {
                        c = c.placeholder(ph.clone());
                    }
                    c = c
                        .multi_select(multi)
                        .disabled(disabled)
                        .clearable(clearable)
                        .filter_fn(|item, q| item.to_lowercase().contains(&q.to_lowercase()))
                        .render_item(|item| SharedString::from(item.clone()));
                    if path.is_some() || !calls.is_empty() {
                        let weak = weak.clone();
                        let path = path.clone();
                        let calls = calls.clone();
                        c = c.on_select(move |item: &String, _w, cx| {
                            if let Some(path) = &path {
                                let (path, v) = (path.clone(), item.clone());
                                try_update(&weak, cx, |view, cx| {
                                    view.update_state(&path, Json::String(v), cx)
                                });
                            }
                            for (name, args) in &calls {
                                let (name, mut a) = (name.clone(), args.clone());
                                a.push(item.clone());
                                try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                            }
                        });
                    }
                    if !searches.is_empty() {
                        let weak = weak.clone();
                        c = c.on_search(move |q: &str, cx| {
                            for (name, args) in &searches {
                                let (name, mut a) = (name.clone(), args.clone());
                                a.push(q.to_owned());
                                try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                            }
                        });
                    }
                    c
                });
                let any: AnyView = widget.into();
                Some(any.into_any_element())
            }
            "SearchInput" => {
                // Cached widget entity — rebuilding would drop focus mid-
                // typing. The widget owns its SearchInputState internally.
                let ph = prop_str(node, "placeholder");
                let calls: Vec<(String, Vec<String>)> = calls_for(view, node, "search")
                    .into_iter()
                    .chain(calls_for(view, node, "change"))
                    .collect();
                let path = binding_of(node, "value");
                let weak = cx.entity().downgrade();
                let widget = self.entity(key, &ph.clone(), cx, move |cx| {
                    let mut w = SearchInput::new(cx);
                    if !ph.is_empty() {
                        w = w.placeholder(ph.clone(), window, cx);
                    }
                    if path.is_some() || !calls.is_empty() {
                        let weak = weak.clone();
                        w = w.on_search(
                            move |q: &str, cx| {
                                if let Some(path) = &path {
                                    let (path, s) = (path.clone(), q.to_owned());
                                    try_update(&weak, cx, |view, cx| {
                                        view.update_state(&path, Json::String(s), cx)
                                    });
                                }
                                for (name, args) in &calls {
                                    let (name, mut a) = (name.clone(), args.clone());
                                    a.push(q.to_owned());
                                    try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                                }
                            },
                            cx,
                        );
                    }
                    w
                });
                let any: AnyView = widget.into();
                Some(any.into_any_element())
            }
            "HotkeyInput" => {
                let state = self.entity(key, "", cx, HotkeyInputState::new);
                if prop(node, "hotkey").is_some() {
                    let want = prop(node, "hotkey")
                        .map(|v| view.resolve(v))
                        .and_then(|j| j.as_str().map(str::to_owned))
                        .and_then(|s| parse_hotkey(&s));
                    let cur = state
                        .read(cx)
                        .hotkey()
                        .map(|h| (h.key.clone(), h.modifiers));
                    let want = want.map(|h| (h.key.clone(), h.modifiers));
                    if cur != want {
                        let hv = want.map(|(k, m)| HotkeyValue::new(k, m));
                        state.update(cx, |s, cx| s.set_hotkey(hv, cx));
                    }
                }
                let mut h = HotkeyInput::new(state);
                let ph = prop_str(node, "placeholder");
                if !ph.is_empty() {
                    h = h.placeholder(ph);
                }
                if prop_bool(node, "disabled") {
                    h = h.disabled(true);
                }
                let calls = calls_for(view, node, "change");
                let path = binding_of(node, "hotkey");
                if path.is_some() || !calls.is_empty() {
                    let weak = cx.entity().downgrade();
                    h = h.on_change(move |hv: Option<&HotkeyValue>, _w, cx| {
                        let s = hv.map(format_hotkey).unwrap_or_default();
                        if let Some(path) = &path {
                            let (path, s) = (path.clone(), s.clone());
                            try_update(&weak, cx, |view, cx| {
                                view.update_state(&path, Json::String(s), cx)
                            });
                        }
                        for (name, args) in &calls {
                            let (name, mut a) = (name.clone(), args.clone());
                            a.push(s.clone());
                            try_update(&weak, cx, |view, cx| view.fire_call(&name, a, cx));
                        }
                    });
                }
                Some(h.into_any_element())
            }
            "Calendar" => {
                let selected = prop(node, "value")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned))
                    .and_then(|s| parse_date(&s));
                let month = prop_str_opt(node, "month")
                    .and_then(|s| parse_date(&s))
                    .or(selected);
                let mut c = Calendar::new();
                if let Some(d) = month {
                    c = c.current_month(d);
                }
                if let Some(d) = selected {
                    c = c.selected_date(d);
                }
                if let Some(f) = change(view, node, cx, "value") {
                    c = c.on_date_select(move |d, w, cx| f(Json::String(format_date(d)), w, cx));
                }
                Some(c.into_any_element())
            }
            "DatePicker" => {
                let mode = prop_str_opt(node, "mode").unwrap_or_default();
                let initial = prop(node, "value")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned))
                    .and_then(|s| parse_date(&s));
                let sig = match initial {
                    Some(d) => format!("date:{}|mode:{mode}", format_date(&d)),
                    None => format!("date:-|mode:{mode}"),
                };
                let state = self.entity(&format!("{key}/state"), &sig, cx, |cx| {
                    if mode.eq_ignore_ascii_case("range") {
                        DatePickerState::new_with_mode(DateSelectionMode::Range, cx)
                    } else if let Some(d) = initial {
                        DatePickerState::new_with_date(d, cx)
                    } else {
                        DatePickerState::new(cx)
                    }
                });
                if let Some(d) = initial
                    && state.read(cx).selected_date != Some(d)
                {
                    state.update(cx, |s, cx| s.select_date(d, cx));
                }
                let mut p = DatePicker::new(state.clone());
                let ph = prop_str(node, "placeholder");
                if !ph.is_empty() {
                    p = p.placeholder(ph);
                }
                if let Some(f) = prop_str_opt(node, "format") {
                    p = p.format(match f.as_str() {
                        "UsDate" | "us" => DateFormat::UsDate,
                        "EuDate" | "eu" => DateFormat::EuDate,
                        "LongDate" | "long" => DateFormat::LongDate,
                        _ => DateFormat::IsoDate,
                    });
                }
                if let Some(d) = prop_str_opt(node, "min").and_then(|s| parse_date(&s)) {
                    p = p.min_date(d);
                }
                if let Some(d) = prop_str_opt(node, "max").and_then(|s| parse_date(&s)) {
                    p = p.max_date(d);
                }
                if prop_bool(node, "disabled") {
                    p = p.disabled(true);
                }
                if resolve_bool(view, node, "clearable") {
                    p = p.clearable(true);
                }
                if prop(node, "today").is_some() {
                    p = p.show_today_button(resolve_bool(view, node, "today"));
                }
                if let Some(f) = change(view, node, cx, "value") {
                    p = p.on_select(move |d, w, cx| f(Json::String(format_date(d)), w, cx));
                }
                Some(p.into_any_element())
            }
            "ColorPicker" => {
                let initial = prop(node, "value")
                    .map(|v| view.resolve(v))
                    .and_then(|j| j.as_str().map(str::to_owned))
                    .and_then(|s| parse_color(&s));
                let sig = format!("color:{initial:?}");
                let state = self.entity(&format!("{key}/state"), &sig, cx, |_cx| {
                    ColorPickerState::new(initial.unwrap_or_else(|| hsla(0.6, 0.7, 0.5, 1.0)))
                });
                if let Some(c) = initial
                    && state.read(cx).selected_color() != c
                {
                    state.update(cx, |s, _cx| s.set_color(c));
                }
                let mut p = ColorPicker::new(SharedString::from(key.to_owned()), state.clone());
                if prop(node, "alpha").is_some() {
                    p = p.show_alpha(resolve_bool(view, node, "alpha"));
                }
                let swatches: Vec<Hsla> = match prop(node, "colors").map(|v| view.resolve(v)) {
                    Some(Json::Array(a)) => a
                        .iter()
                        .filter_map(|v| v.as_str())
                        .filter_map(parse_color)
                        .collect(),
                    Some(Json::String(s)) => {
                        s.lines().filter_map(|l| parse_color(l.trim())).collect()
                    }
                    _ => Vec::new(),
                };
                if !swatches.is_empty() {
                    p = p.swatches(swatches);
                }
                if prop_bool(node, "disabled") {
                    p = p.disabled(true);
                }
                if let Some(f) = change(view, node, cx, "value") {
                    p = p.on_change(move |c, w, cx| f(Json::String(format_color(c)), w, cx));
                }
                Some(p.into_any_element())
            }
            // Item elements render standalone as a stack of their
            // children — parents read their props for the widget parts.
            "Tab" | "AccordionItem" | "StepperItem" | "BreadcrumbItem" | "FABAction"
            | "SegmentedItem" | "DropdownItem" => Some(self.stack(node, key, cx, false)),
            _ => None,
        }
    }

    /// Entities of nodes that left the tree drop on the sweep, with the
    /// subscriptions that watched them.
    fn end_frame(&self, view: u64, _window: &mut Window, _cx: &mut Context<ForgeView>) {
        self.inputs
            .borrow_mut()
            .sweep_with(view, |k, _| self.drop_subs(view, k));
        self.selects.borrow_mut().sweep(view);
        self.views.borrow_mut().sweep(view);
        self.states.borrow_mut().sweep(view);
        self.toasted.borrow_mut().sweep(view);
    }

    fn reset_view(&self, view: u64) {
        self.inputs.borrow_mut().reset(view);
        self.selects.borrow_mut().reset(view);
        self.views.borrow_mut().reset(view);
        self.states.borrow_mut().reset(view);
        self.toasted.borrow_mut().reset(view);
        self.subs.borrow_mut().retain(|(v, _), _| *v != view);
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

/// Resolved `list<number>` prop → `Vec<f64>`.
fn num_list(view: &ForgeView, node: &Node, name: &str) -> Vec<f64> {
    match prop(node, name).map(|v| view.resolve(v)) {
        Some(Json::Array(a)) => a.iter().filter_map(|v| v.as_f64()).collect(),
        _ => vec![],
    }
}

/// Resolved `list<string>` prop → `Vec<String>`.
fn str_list(view: &ForgeView, node: &Node, name: &str) -> Vec<String> {
    match prop(node, name).map(|v| view.resolve(v)) {
        Some(Json::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => vec![],
    }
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
            let (name, args) = (name.clone(), args.clone());
            try_update(&weak, cx, |view, cx| view.fire_call(&name, args, cx));
        }
    })
}

/// Overlay dismiss path — writes `false` to the `open:` binding (if bound)
/// and fires `on <event>:` calls. Used by AlertDialog/Sheet/BottomSheet.
fn dismiss(
    view: &ForgeView,
    node: &Node,
    event: &str,
    cx: &mut Context<ForgeView>,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let calls = calls_for(view, node, event);
    let path = binding_of(node, "open");
    let weak = cx.entity().downgrade();
    move |_: &mut Window, cx: &mut App| {
        if let Some(path) = &path {
            let path = path.clone();
            try_update(&weak, cx, |view, cx| {
                view.update_state(&path, Json::Bool(false), cx)
            });
        }
        for (name, args) in &calls {
            let (name, args) = (name.clone(), args.clone());
            try_update(&weak, cx, |view, cx| view.fire_call(&name, args, cx));
        }
    }
}

/// `ctrl+alt+shift+cmd+key` → `HotkeyValue` for the `hotkey` prop.
fn parse_hotkey(s: &str) -> Option<HotkeyValue> {
    let mut mods = Modifiers::default();
    let mut parts = s
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .peekable();
    let mut key = None;
    while let Some(p) = parts.next() {
        match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods.control = true,
            "alt" | "option" => mods.alt = true,
            "shift" => mods.shift = true,
            "cmd" | "meta" | "super" | "platform" => mods.platform = true,
            "fn" | "function" => mods.function = true,
            _ => {
                if parts.peek().is_some() {
                    return None;
                }
                key = Some(p.to_owned());
            }
        }
    }
    key.map(|k| HotkeyValue::new(k, mods))
}

/// `HotkeyValue` → `ctrl+alt+shift+cmd+key` for `{{hotkey}}` write-back.
fn format_hotkey(h: &HotkeyValue) -> String {
    let m = &h.modifiers;
    let mut parts: Vec<&str> = Vec::new();
    if m.control {
        parts.push("ctrl");
    }
    if m.alt {
        parts.push("alt");
    }
    if m.shift {
        parts.push("shift");
    }
    if m.platform {
        parts.push("cmd");
    }
    if m.function {
        parts.push("fn");
    }
    format!("{}+{}", parts.join("+"), h.key)
        .trim_start_matches('+')
        .to_owned()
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

/// `2025-01-15` or `2025-01` → `DateValue`. The day defaults to the first.
fn parse_date(s: &str) -> Option<DateValue> {
    let mut p = s.trim().split('-');
    let y: i32 = p.next()?.parse().ok()?;
    let m: u32 = p.next()?.parse().ok()?;
    let d: u32 = match p.next() {
        Some(d) => d.parse().ok()?,
        None => 1,
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || p.next().is_some() {
        return None;
    }
    Some(DateValue::new(y, m, d))
}

fn format_date(d: &DateValue) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

/// `#rgb` / `#rrggbb` / `#rrggbbaa` → `Hsla`. No alpha means opaque.
fn parse_color(s: &str) -> Option<Hsla> {
    let hex = s.trim().strip_prefix('#')?;
    let hex = match hex.len() {
        3 | 4 => hex.chars().map(|c| format!("{c}{c}")).collect::<String>(),
        _ => hex.to_owned(),
    };
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Hsla::from(Rgba {
        r: byte(0)? as f32 / 255.0,
        g: byte(2)? as f32 / 255.0,
        b: byte(4)? as f32 / 255.0,
        a: if hex.len() == 8 {
            byte(6)? as f32 / 255.0
        } else {
            1.0
        },
    }))
}

/// `Hsla` → `#rrggbb`, with a trailing alpha byte when translucent.
fn format_color(c: Hsla) -> String {
    let rgba = Rgba::from(c);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (r, g, b, a) = (byte(rgba.r), byte(rgba.g), byte(rgba.b), byte(rgba.a));
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}
