//! `ForgeView` for the ratatui base — a terminal-UI view (#112).
//!
//! Same host contract as the GPUI twins (document/state/hooks/sinks, JSON
//! state paths, `fire_call`) minus the GPUI machinery: there is no
//! `Context<Entity>` in a crossterm event loop, so sinks take `&mut ForgeView`
//! directly and `render` draws into a `ratatui::Frame`. The host
//! (`forge-preview-ratatui`) owns the terminal.

use crate::render::{doc_meta, lookup_path, set_path, style_edit_value};
#[cfg(feature = "ansi-to-tui")]
use ansi_to_tui::IntoText;
use forge_spec::catalog::Catalog;
use forge_spec::{Compare, Control, Document, Node, Path, PathSegment, Segment, Unit, Value};
use ratatui::Frame;
#[cfg(any(
    feature = "tui-scrollview",
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable",
    feature = "ratatui-hypertile"
))]
use ratatui::Terminal;
#[cfg(any(
    feature = "tui-scrollview",
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable",
    feature = "ratatui-hypertile"
))]
use ratatui::backend::TestBackend;
#[cfg(feature = "tui-scrollview")]
use ratatui::layout::Size;
use ratatui::layout::{Constraint, Direction, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols;
use ratatui::text::{Line, Span};
#[cfg(feature = "time")]
use ratatui::widgets::calendar::{CalendarEventStore, Monthly};
use ratatui::widgets::canvas::{Canvas, Map, MapResolution};
use ratatui::widgets::{
    Axis, BarChart, Block, BorderType, Borders, Chart, Clear, Dataset, Fill, Gauge, GraphType,
    LineGauge, List, ListItem, ListState, Paragraph, RatatuiLogo, RatatuiMascot, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Sparkline, Tabs, Wrap,
};
// Native-only deps (Cargo.toml target block): tree-sitter grammars and
// ratatui's crossterm backend have no wasm32 build. On the web canvas the
// arms below fall through to the placeholder.
#[cfg(any(
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable",
    feature = "ratatui-hypertile"
))]
use ratatui::buffer::Buffer as TuiBuffer;
#[cfg(any(
    feature = "ratatui-comfy-toaster",
    all(not(target_arch = "wasm32"), feature = "ratatui-explorer")
))]
use ratatui::widgets::WidgetRef;
#[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
use ratatui_code_editor::editor::Editor as CodeEditorWidget;
#[cfg(feature = "ratatui-comfy-toaster")]
use ratatui_comfy_toaster::{Toast, ToastBorderMode, ToastProgressBarStyle, ToastTitle, ToastType};
#[cfg(feature = "ratatui-textarea")]
use ratatui_textarea::{Input as TuiInput, Key as TuiKey, TextArea as TuiTextArea};
// Extension widgets, round three (#204) — all ratatui-core/ratatui-widgets
// or pure Rust, so they build on wasm. The native block needs crossterm
// (ratagrid, tui-prompts) or ratatui's default backend (ratatui-explorer).
#[cfg(feature = "nucleo-matcher")]
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
#[cfg(feature = "ratatui-binary-data-widget")]
use ratatui_binary_data_widget::BinaryDataWidget;
#[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-explorer"))]
use ratatui_explorer::FileExplorer;
#[cfg(feature = "ratatui-widgettable")]
use ratatui_widgettable::Cell as WidgetCell;
#[cfg(all(not(target_arch = "wasm32"), feature = "tui-prompts"))]
use tui_prompts::{Prompt as _, SelectOptionList, SelectPrompt, State as _, TextPrompt};
#[cfg(feature = "tui-syntax-highlight")]
use tui_syntax_highlight::Highlighter;
// Extension widgets, round four (#204) — the interesting tier. Wireframe,
// equalizer, cards, hypertile and rataflow are pure Rust — they build on
// wasm. The 3D viewport, tournament, dialog, edtui and cheese crates pull
// ratatui's default backend or crossterm itself, so they stay native.
#[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-3d"))]
use ratatui_3d::{Camera, RenderMode, Scene, SceneObject, Viewport3DStatic, primitives};
#[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-tournament"))]
use ratatui_tournament::TournamentBracket;
#[cfg(feature = "ratatui-wireframe")]
use ratatui_wireframe::WireframeWidget;

/// Cap on doc-controlled virtual buffer dims (ScrollView, Popup,
/// WidgetList). A saturating `as u16` cast lets a doc allocate gigabytes of
/// cells on wasm — anything past this is far larger than a real viewport.
#[cfg(any(
    feature = "tui-scrollview",
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable"
))]
const MAX_VIRTUAL_DIM: f64 = 1024.0;
use serde_json::Value as Json;
#[cfg(not(target_arch = "wasm32"))]
use serde_json::json;
use std::collections::HashMap;
use std::rc::Rc;
#[cfg(feature = "throbber-widgets-tui")]
use throbber_widgets_tui::symbols::throbber::{self, WhichUse};
#[cfg(feature = "throbber-widgets-tui")]
use throbber_widgets_tui::{Throbber, ThrobberState};
#[cfg(all(not(target_arch = "wasm32"), feature = "tui-big-text"))]
use tui_big_text::{BigText, PixelSize};
#[cfg(all(not(target_arch = "wasm32"), feature = "tui-piechart"))]
use tui_piechart::{PieChart, PieSlice};
#[cfg(feature = "tui-scrollview")]
use tui_scrollview::{ScrollView, ScrollViewState, ScrollbarVisibility};
#[cfg(all(not(target_arch = "wasm32"), feature = "tui-slider"))]
use tui_slider::Slider;
#[cfg(feature = "tui-tree-widget")]
use tui_tree_widget::{Tree as TuiTree, TreeItem, TreeState};

/// Called with `hook(args)` when an event fires and no hook handles its
/// name — no `Context` exists in a TUI loop.
pub type HookSink = Rc<dyn Fn(&str, &mut ForgeView)>;
/// Called with the whole view state after a two-way binding writes to it.
pub type StateSink = Rc<dyn Fn(&Json, &mut ForgeView)>;
/// Rust logic behind `on <event>: name(args)` — the hook registry.
pub type HookHandler = Rc<dyn Fn(&[String], &mut ForgeView)>;

/// Byte cap for `src:` image reads — the decode buffers the file's pixels.
/// `(doc path, src) → (mtime, w, h, raster)` for the `Image` decode cache —
/// one raster per node, so a resize replaces the old one in place.
#[cfg(feature = "image")]
type ImageCache = HashMap<
    (String, String),
    (
        std::time::SystemTime,
        u32,
        u32,
        std::rc::Rc<Vec<Line<'static>>>,
    ),
>;

#[cfg(any(feature = "image", feature = "ratatui-binary-data-widget"))]
const ASSET_FILE_MAX: u64 = 16 * 1024 * 1024;

/// An external element library plugged into the runtime — alias + catalog +
/// render shim for `alias.Name` elements (the adapter contract).
pub trait ForgeLibrary {
    /// The `use:` alias this library handles.
    fn alias(&self) -> &'static str;
    /// The library's catalog manifest, merged into the view's catalogs on
    /// registration.
    fn catalog(&self) -> Option<&Catalog> {
        None
    }
    /// Draws an `alias.Name` node — the custom-widget hook. `view` gives the
    /// library resolved props, state writes and `fire_call`. Return true when
    /// it draws the node so the caller skips the placeholder.
    fn render(&self, node: &Node, area: Rect, view: &mut ForgeView, frame: &mut Frame) -> bool {
        let _ = (node, area, view, frame);
        false
    }
}

/// `pane id → (last-fed seq, emulator)` — the map `TermGrid` and
/// `term_pane`/`feed_term_frame` share (#194).
#[cfg(feature = "forge-term")]
type TermPanes =
    std::cell::RefCell<HashMap<String, (u64, Rc<std::cell::RefCell<forge_term::Emulator>>)>>;

/// One `Diff` element's parsed document, widget state and the hunk
/// index the last bound `hunk:` write scrolled to (#213).
#[cfg(feature = "ratatui-diff")]
struct DiffCache {
    /// The `patch`/`from`/`to`/`context` inputs behind `doc`.
    sig: String,
    doc: ratatui_diff::DiffDocument,
    state: ratatui_diff::DiffState,
    applied: Option<usize>,
}

pub struct ForgeView {
    doc: Option<Document>,
    /// The document's `meta:` map — `{$meta.k}` bindings resolve against it.
    meta: Json,
    pub catalogs: Vec<Catalog>,
    state: Json,
    pub libraries: Vec<Rc<dyn ForgeLibrary>>,
    hooks: HashMap<String, HookHandler>,
    on_hook: Option<HookSink>,
    on_state: Option<StateSink>,
    /// Render-time problems surfaced for the host — `take_errors` drains them.
    errors: Vec<String>,
    /// The directory of the document this view renders.
    base_dir: Option<std::path::PathBuf>,
    /// `forge.Preview` hosts — a nested `ForgeView` per id, rendered into
    /// the node's area (the TUI's flat model has no `Entity`, so the map
    /// holds views directly).
    previews: HashMap<String, ForgeView>,
    /// Focusable inputs — `(binding path, kind, resolved `on:` calls,
    /// drawn rect)` rebuilt each render. `Tab`/`Shift-Tab` cycles, typed keys
    /// write the focused binding, `Enter`/`Space` fire the node's event
    /// calls. The rect is the widget's drawn area, so `on_mouse` hit-tests.
    focusables: Vec<(Path, FocusKind, Calls, Rect)>,
    /// `binding path → scroll limits` for Scroll focusables — rebuilt each
    /// render alongside `focusables` so stale maxima cannot linger. A Vec
    /// because `Path` has no `Hash` — scroll regions are few.
    scroll_meta: Vec<(Path, ScrollMeta)>,
    /// `binding path → range` for Slider focusables — rebuilt each render
    /// with `focusables`. Keys and pointer cells resolve against it.
    sliders: Vec<(Path, SliderMeta)>,
    /// `bound path string → yes_selected` — the dialog's highlighted button
    /// persists between renders. Keyed by string like `trees`.
    dialog_sel: HashMap<String, bool>,
    /// Every rendered node's `(doc path, drawn rect)`, rebuilt each render.
    /// The sender resolves pointer cells to doc paths through it for the
    /// designer's drop-hover and drop (#156).
    zones: Vec<(String, Rect)>,
    /// Every rendered node's identity per path — `forge drive` (#191) reads
    /// it for `tree`/`fire`. Post-expansion and post-`bake_scope`, so event
    /// args carry resolved row values. Rebuilt each render with `zones`.
    rendered_nodes: Vec<(String, crate::rendered::RenderedNode)>,
    /// The highlighted drop target — `(doc path, rect)` — painted as an
    /// accent frame over the zone while a drag hovers it.
    drop_target: Option<(String, Rect)>,
    focused: usize,
    /// `bound path string → TreeState` — expansion and selection persist
    /// between renders. Keyed by string because `Path` has no `Hash`.
    #[cfg(feature = "tui-tree-widget")]
    trees: HashMap<String, TreeState<String>>,
    /// `bound path string → TextArea` — cursor and scroll persist between
    /// renders. Keyed by string because `Path` has no `Hash`.
    #[cfg(feature = "ratatui-textarea")]
    textareas: HashMap<String, TuiTextArea<'static>>,
    /// `bound path string → tui-input buffer` — `Input` editing keeps a
    /// cursor, so the widget state persists between renders.
    #[cfg(feature = "tui-input")]
    inputs: HashMap<String, tui_input::Input>,
    /// `doc path → picker state` — `Picker` keeps the unbound query, the
    /// highlight index and the last match list between renders.
    #[cfg(feature = "nucleo-matcher")]
    pickers: HashMap<String, PickerMeta>,
    /// `doc path → menu tree` — `MenuBar` keeps the highlight path and
    /// pending `MenuEvent`s between renders.
    #[cfg(feature = "tui-menu")]
    menus: HashMap<String, tui_menu::MenuState<String>>,
    /// `doc path → hex cursor` — `HexView` keeps the selected address and
    /// scroll offset between renders.
    #[cfg(feature = "ratatui-binary-data-widget")]
    hex_states: HashMap<String, ratatui_binary_data_widget::BinaryDataWidgetState>,
    /// Reusable nucleo scratch space — `Picker` clears it between runs.
    #[cfg(feature = "nucleo-matcher")]
    matcher: nucleo_matcher::Matcher,
    /// `doc path → file explorer` — `FileTree` keeps the browsed directory
    /// and highlight between renders. Native only — the crate requests
    /// ratatui's default backend, which has no wasm32 build.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-explorer"))]
    explorers: HashMap<String, (FileExplorer, String, bool)>,
    /// `doc path → (grid, rows signature)` — `DataGrid` rows and selection
    /// persist between renders. A changed `rows` prop swaps them in.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratagrid"))]
    grids: HashMap<String, (ratagrid::Grid<Vec<String>>, u64)>,
    /// `doc path → prompt state` — `Prompt` keeps its in-progress value
    /// and its Pending/Done/Aborted status between renders.
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-prompts"))]
    prompts: HashMap<String, PromptState>,
    /// `doc path → flow graph` — `Flow` keeps layout, camera and
    /// selection between renders.
    #[cfg(feature = "rataflow")]
    flows: HashMap<String, rataflow::Flow>,
    /// `doc path → edges hash` — rebuilds the `Flow` only when its
    /// `edges` or `direction` prop changes.
    #[cfg(feature = "rataflow")]
    flow_sigs: HashMap<String, u64>,
    /// `doc path → (children count, hypertile)` — `Hypertile` keeps its
    /// BSP tree and focused pane between renders. A changed child count
    /// rebuilds it.
    #[cfg(feature = "ratatui-hypertile")]
    hypertiles: HashMap<String, (usize, ratatui_hypertile::Hypertile)>,
    /// `doc path → text dialog` — `TextDialog` keeps its in-progress
    /// input between renders. Native only and AGPL — the crate needs
    /// crossterm and carries a copyleft license (#209).
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
    text_dialogs: HashMap<String, tui_dialog::Dialog>,
    /// `doc path → (editor state, key handler)` — `VimEditor` keeps its
    /// buffer, mode and undo history between renders. Native only.
    #[cfg(all(not(target_arch = "wasm32"), feature = "edtui"))]
    vim_editors: HashMap<String, (edtui::EditorState, edtui::EditorEventHandler)>,
    /// `doc path → paginator` — `Paginator` keeps the current page
    /// between renders. Native only — the crate requests ratatui's
    /// default backend.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-cheese"))]
    paginators: HashMap<String, ratatui_cheese::paginator::PaginatorState>,
    /// `doc path → (value binding, open binding)` — `TextDialog` binds
    /// two props, so Forge synthesizes its focusable path. Both
    /// resolved paths live here for the key handler.
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
    dialog_meta: HashMap<String, (Option<Path>, Option<Path>)>,
    /// `pane id → (seq, emulator)` — `TermGrid` panes keep their
    /// `forge_term` grid between renders. `RefCell` so `term_pane`
    /// creates a pane through `&self` for `ForgeLibrary` adapters
    /// (#194). Host panes outlive a doc swap, so `reset_widget_caches`
    /// never touches this map.
    #[cfg(feature = "forge-term")]
    term_panes: TermPanes,
    /// `Diff` documents + widget state per element key — the parsed
    /// doc and `DiffState` persist between renders. The input
    /// signature rebuilds the doc when `patch`/`from`/`to` change.
    #[cfg(feature = "ratatui-diff")]
    diffs: HashMap<String, DiffCache>,
    /// `bound path string → code Editor` — cursor, selection, folds and
    /// scroll persist between renders. Native only — the crate's
    /// grammars link C code wasm cannot ship.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
    editors: HashMap<String, CodeEditorWidget>,
    /// `editor key → config signature` — grammar, folding and diff baseline
    /// are creation-time only, so a change forces a rebuild.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
    editor_cfg: HashMap<String, String>,
    /// `editor key → last applied scroll offset` — the widget scrolls
    /// relative, so renders apply the signed delta, not the bound value.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
    editor_offsets: HashMap<String, usize>,
    /// `for`/`with` scope vars — `(name, value)` frames pushed while control
    /// children expand (same contract as the GPUI twins).
    scopes: Vec<(String, Json)>,
    /// The resolved theme palette — semantic name → `Color`, set by
    /// `HostMsg::Theme`'s `colors` map. `{$theme.*}` style values resolve
    /// here. An empty map keeps the renderer's default colors.
    theme: HashMap<String, Color>,
    /// The wire's dark flag, kept for libraries that paint both modes.
    #[allow(dead_code)]
    dark: bool,
    /// Flags staged for protocol parity — a TUI has no element picker, but the
    /// view acknowledges the commands so hosts don't special-case the base.
    #[allow(dead_code)]
    pick: bool,
    #[allow(dead_code)]
    placing: bool,
    /// The canvas flag — a `dnd` view paints `document.selected` as an accent
    /// frame over the node's zone (the gpui canvas's selection outline).
    dnd: bool,
    /// Whether the document may use capabilities that run host code or touch
    /// paths outside `base_dir` — `forge.Preview` children never inherit it.
    trusted: bool,
    /// `(doc path, src, w, h) → (mtime, raster)` — an Image's decode caches
    /// so `render` does not re-open and re-raster the file every frame.
    #[cfg(feature = "image")]
    image_cache: ImageCache,
    /// Shown while there is no document.
    empty_text: Option<String>,
}

impl ForgeView {
    pub fn new(catalogs: Vec<Catalog>) -> Self {
        Self {
            doc: None,
            catalogs,
            meta: Json::Object(Default::default()),
            state: Json::Object(Default::default()),
            libraries: Vec::new(),
            hooks: HashMap::new(),
            on_hook: None,
            on_state: None,
            errors: Vec::new(),
            base_dir: None,
            previews: HashMap::new(),
            focusables: Vec::new(),
            scroll_meta: Vec::new(),
            sliders: Vec::new(),
            dialog_sel: HashMap::new(),
            zones: Vec::new(),
            rendered_nodes: Vec::new(),
            drop_target: None,
            focused: 0,
            #[cfg(feature = "tui-tree-widget")]
            trees: HashMap::new(),
            #[cfg(feature = "ratatui-textarea")]
            textareas: HashMap::new(),
            #[cfg(feature = "tui-input")]
            inputs: HashMap::new(),
            #[cfg(feature = "nucleo-matcher")]
            pickers: HashMap::new(),
            #[cfg(feature = "tui-menu")]
            menus: HashMap::new(),
            #[cfg(feature = "ratatui-binary-data-widget")]
            hex_states: HashMap::new(),
            #[cfg(feature = "nucleo-matcher")]
            matcher: nucleo_matcher::Matcher::new(nucleo_matcher::Config::DEFAULT),
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-explorer"))]
            explorers: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratagrid"))]
            grids: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-prompts"))]
            prompts: HashMap::new(),
            #[cfg(feature = "rataflow")]
            flows: HashMap::new(),
            #[cfg(feature = "rataflow")]
            flow_sigs: HashMap::new(),
            #[cfg(feature = "ratatui-hypertile")]
            hypertiles: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
            text_dialogs: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "edtui"))]
            vim_editors: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-cheese"))]
            paginators: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
            dialog_meta: HashMap::new(),
            #[cfg(feature = "forge-term")]
            term_panes: std::cell::RefCell::new(HashMap::new()),
            #[cfg(feature = "ratatui-diff")]
            diffs: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            editors: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            editor_cfg: HashMap::new(),
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            editor_offsets: HashMap::new(),
            scopes: Vec::new(),
            theme: HashMap::new(),
            trusted: false,
            #[cfg(feature = "image")]
            image_cache: HashMap::new(),
            dark: false,
            pick: false,
            placing: false,
            dnd: false,
            empty_text: None,
        }
    }

    pub fn set_document(&mut self, doc: Document) {
        self.meta = doc_meta(&doc);
        // Seed `state:` declarations — a declared-but-unwritten path gets
        // its type's zero value (or literal seed, `state_seed`), the same
        // as the gpui-kit view and `forge build --codegen`. Only absent/
        // null paths seed: live values survive a reload.
        for (path, ty) in &doc.state {
            let Ok(p) = forge_spec::value::parse_path(path) else {
                continue;
            };
            let missing = crate::render::get_path(&self.state, &p).is_none_or(|v| v.is_null());
            if missing {
                set_path(&mut self.state, &p, forge_spec::value::state_seed(ty));
            }
        }
        self.doc = Some(doc);
        self.reset_widget_caches();
    }

    /// Drops retained widget state. Caches hold text, scroll and expansion
    /// keyed by paths that a new document or state may point at different
    /// nodes. Also drops nested previews that rendered a doc which no longer
    /// exists.
    fn reset_widget_caches(&mut self) {
        #[cfg(feature = "ratatui-diff")]
        self.diffs.clear();
        #[cfg(feature = "tui-tree-widget")]
        self.trees.clear();
        #[cfg(feature = "ratatui-textarea")]
        self.textareas.clear();
        self.dialog_sel.clear();
        #[cfg(feature = "image")]
        self.image_cache.clear();
        self.previews.clear();
        #[cfg(not(target_arch = "wasm32"))]
        {
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            self.editors.clear();
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            self.editor_cfg.clear();
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            self.editor_offsets.clear();
        }
    }

    pub fn set_state(&mut self, state: Json) {
        self.state = state;
        // Re-seed declared vars the snapshot lacks — `set_document`'s rule.
        // Live values still win. Only absent/null paths take the seed.
        if let Some(doc) = &self.doc {
            for (path, ty) in &doc.state {
                let Ok(p) = forge_spec::value::parse_path(path) else {
                    continue;
                };
                let missing = crate::render::get_path(&self.state, &p).is_none_or(|v| v.is_null());
                if missing {
                    set_path(&mut self.state, &p, forge_spec::value::state_seed(ty));
                }
            }
        }
        self.reset_widget_caches();
    }

    pub fn state(&self) -> &Json {
        &self.state
    }

    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref()
    }

    /// Writes `value` at `path` in the view state — the two-way binding write.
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

    /// The emulator behind a `TermGrid` pane `id`, created at
    /// `cols`×`rows` on first use. `feed_term_frame` writes to it — a
    /// `ForgeLibrary` adapter paints it (#194).
    #[cfg(feature = "forge-term")]
    pub fn term_pane(
        &self,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Rc<std::cell::RefCell<forge_term::Emulator>> {
        self.term_panes
            .borrow_mut()
            .entry(id.to_owned())
            .or_insert_with(|| {
                (
                    0,
                    Rc::new(std::cell::RefCell::new(forge_term::Emulator::new(
                        cols, rows,
                    ))),
                )
            })
            .1
            .clone()
    }

    /// Feed one streaming `frame` into the pane's terminal emulator —
    /// resize to the frame grid, then append the bytes, once per seq.
    /// Runs on the host's event path so a burst loses no frames. A
    /// bound `frame:` prop feeds at render and keeps only the last one.
    /// A respawned host restarts seq at 1 — its stream is a fresh
    /// terminal, so a fresh emulator replaces it (#194).
    #[cfg(feature = "forge-term")]
    pub fn feed_term_frame(&mut self, id: &str, seq: u64, cols: u16, rows: u16, data: &[u8]) {
        let mut panes = self.term_panes.borrow_mut();
        let entry = panes.entry(id.to_owned()).or_insert_with(|| {
            (
                0,
                Rc::new(std::cell::RefCell::new(forge_term::Emulator::new(
                    cols, rows,
                ))),
            )
        });
        if seq < entry.0 {
            // Replace the emulator in place so a `term_pane` holder or
            // painted view keeps watching the live one (#194).
            *entry.1.borrow_mut() = forge_term::Emulator::new(cols, rows);
            entry.0 = 0;
        }
        if seq != entry.0 {
            {
                let mut emu = entry.1.borrow_mut();
                if emu.cols() != cols as usize || emu.rows() != rows as usize {
                    // Grid change: a fresh emulator, not a
                    // resize-preserve — preserved reflow content
                    // ghosts the old layout over the new.
                    *emu = forge_term::Emulator::new(cols, rows);
                }
                emu.feed(data);
            }
            entry.0 = seq;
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
    /// a regular file under `base_dir` — the loader rejects absolute paths,
    /// `..` escapes, FIFOs and device nodes. A trusted document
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

    /// `resolve_contained` plus a size cap — for loaders that buffer or
    /// decode the whole file, so a huge file cannot exhaust memory.
    pub fn resolve_contained_sized(&self, src: &str, max_bytes: u64) -> Option<std::path::PathBuf> {
        let path = self.resolve_contained(src)?;
        let len = path.metadata().ok()?.len();
        (len <= max_bytes).then_some(path)
    }

    /// `resolve_contained` for directories — `FileTree`'s `cwd`. An empty
    /// `src` gives `base_dir`.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-explorer"))]
    fn resolve_dir(&self, src: &str) -> Option<std::path::PathBuf> {
        if src.is_empty() {
            let base = self.base_dir.as_ref()?.canonicalize().ok()?;
            return base.is_dir().then_some(base);
        }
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
        path.is_dir().then_some(path)
    }

    /// A `width`/`height` prop → a `Constraint` — `n%` percentages, `*`
    /// fill, plain numbers cells.
    #[cfg(feature = "tui-overlay")]
    fn constraint(&self, node: &Node, name: &str, fallback: u16) -> Constraint {
        let s = self.prop_text(node, name);
        if let Some(p) = s.strip_suffix('%') {
            return Constraint::Percentage(p.trim().parse::<u16>().unwrap_or(50));
        }
        if s == "*" {
            return Constraint::Fill(1);
        }
        if let Ok(n) = s.trim().parse::<u16>() {
            return Constraint::Length(n);
        }
        Constraint::Length(fallback)
    }

    /// `MenuGroup`/`MenuItem` children → tui-menu items — groups nest,
    /// leaves carry `data` (or their label) as the select value.
    #[cfg(feature = "tui-menu")]
    fn menu_items(&mut self, nodes: &[Node]) -> Vec<tui_menu::MenuItem<String>> {
        self.expand_kids(nodes)
            .iter()
            .map(|c| {
                let name = {
                    let n = self.prop_text(c, "name");
                    if n.is_empty() { self.node_text(c) } else { n }
                };
                if c.element.name == "MenuGroup" {
                    tui_menu::MenuItem::group(name, self.menu_items(&c.children))
                } else {
                    let data = {
                        let d = self.prop_text(c, "data");
                        if d.is_empty() { name.clone() } else { d }
                    };
                    tui_menu::MenuItem::item(name, data)
                }
            })
            .collect()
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

    /// `HostMsg::Theme` — the sender's resolved palette lands as the
    /// `{$theme.*}` lookup table. Colors arrive as `#rrggbb`/`#rrggbbaa`
    /// strings. Unparseable entries drop out.
    pub fn set_theme(&mut self, dark: bool, colors: &serde_json::Map<String, Json>) {
        self.dark = dark;
        self.theme = colors
            .iter()
            .filter_map(|(k, v)| {
                v.as_str()
                    .and_then(forge_spec::Color::parse_hex)
                    .map(|c| (k.clone(), Color::Rgb(c.r, c.g, c.b)))
            })
            .collect();
    }

    /// Protocol-parity no-ops — a TUI has no pick/place/dnd overlays.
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

    /// Sets the document a `forge.Preview` renders — the host forwards the
    /// protocol command here.
    pub fn set_preview_document(&mut self, id: &str, doc: Document) {
        self.preview(id).set_document(doc);
    }

    /// Registers a namespaced-element library (adapter contract).
    pub fn register_library(&mut self, lib: impl ForgeLibrary + 'static) {
        if let Some(cat) = lib.catalog().cloned() {
            self.catalogs.push(cat);
        }
        self.libraries.push(Rc::new(lib));
    }

    /// Drains accumulated errors — the host captures them.
    pub fn take_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.errors)
    }

    /// `forge drive` (#191) — one socket command → its reply JSON. The
    /// flat view has no `cx`. `Screenshot` and `Quit` stay host-level
    /// (only the host owns a `Terminal` and the process).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn drive_request(&mut self, msg: crate::drive::DriveMsg, writable: bool) -> Json {
        use crate::drive::DriveMsg;
        if !writable && msg.is_write() {
            return json!({"ok": false, "error": "read-only drive session"});
        }
        match msg {
            DriveMsg::Ping => json!({
                "ok": true,
                "pong": true,
                "pid": std::process::id(),
                "title": self.meta.get("title").cloned().unwrap_or(Json::Null),
                "doc": self.doc.is_some(),
            }),
            DriveMsg::Tree => json!({"ok": true, "tree": self.drive_tree()}),
            DriveMsg::Query { path } => match forge_spec::value::parse_path(&path) {
                Ok(path) => json!({
                    "ok": true,
                    "value": self.lookup(&path).cloned().unwrap_or(Json::Null),
                }),
                Err(e) => json!({"ok": false, "error": format!("bad path: {e}")}),
            },
            DriveMsg::Set { path, value } => match forge_spec::value::parse_path(&path) {
                Ok(path) => {
                    self.update_state(&path, value);
                    json!({"ok": true})
                }
                Err(e) => json!({"ok": false, "error": format!("bad path: {e}")}),
            },
            DriveMsg::State { writes } => {
                let writes: Vec<(Path, Json)> = writes
                    .iter()
                    .filter_map(|(k, v)| {
                        forge_spec::value::parse_path(k)
                            .ok()
                            .map(|p| (p, v.clone()))
                    })
                    .collect();
                if writes.is_empty() {
                    return json!({"ok": false, "error": "no valid `path` keys in writes"});
                }
                self.update_state_batch(&writes);
                json!({"ok": true})
            }
            // `on_key` is the real input path — a driven key behaves exactly
            // like a typed one: keymap first, then focus/widget handling.
            DriveMsg::Key { key } => {
                let claimed = self.claims_key(&key);
                self.on_key(&key);
                json!({"ok": true, "claimed": claimed})
            }
            DriveMsg::Fire { id, event } => {
                match crate::rendered::find(&self.rendered_nodes, &id).cloned() {
                    Some(node) => {
                        let hits: Vec<(String, Vec<String>)> = node
                            .events
                            .iter()
                            .filter(|e| e.event == event)
                            .map(|e| {
                                let mut args: Vec<String> =
                                    e.handler.args.iter().map(|a| self.text_of(a)).collect();
                                if !node.token.is_empty() {
                                    args.insert(0, node.token.clone());
                                }
                                (e.handler.name.clone(), args)
                            })
                            .collect();
                        if hits.is_empty() {
                            json!({"ok": false, "error": format!("node `{id}` has no `on {event}`")})
                        } else {
                            for (name, args) in hits {
                                self.fire_call(&name, args);
                            }
                            json!({"ok": true, "fired": event})
                        }
                    }
                    None => json!({"ok": false, "error": format!("no node `{id}`")}),
                }
            }
            DriveMsg::Call { name, args } => {
                self.fire_call(&name, args);
                json!({"ok": true, "fired": name})
            }
            DriveMsg::OpenWindow { .. } => json!({
                "ok": false,
                "error": "windows are a gpui mechanism — the terminal draws \
                          every profile in one surface",
            }),
            DriveMsg::Screenshot { .. } => json!({
                "ok": false,
                "error": "screenshot is host-level — the host owns the Terminal",
            }),
            DriveMsg::Quit => json!({"ok": true}),
        }
    }

    /// The painted tree as JSON — `tree` replies. The `rendered_nodes` map
    /// is post-expansion, so paths match the paths `zones` records and
    /// `fire` resolves. Bounds come from `zones` — absent on a node not yet
    /// drawn.
    #[cfg(not(target_arch = "wasm32"))]
    fn drive_tree(&self) -> Json {
        if self.doc.is_none() {
            return Json::Null;
        }
        crate::rendered::assemble_tree(&self.rendered_nodes, &|p: &str| {
            self.zones
                .iter()
                .find(|(zp, _)| zp == p)
                .map(|(_, r)| json!({"x": r.x, "y": r.y, "w": r.width, "h": r.height}))
                .unwrap_or(Json::Null)
        })
    }

    /// Arrow handling for a focused `Tree` — the `TreeState` methods move
    /// the selection or fold/unfold a node, then the bound `selected` path
    /// gets the slash-joined identifier list for `if:`/`Text:` reads.
    #[cfg(feature = "tui-tree-widget")]
    fn tree_step(&mut self, key: &str) {
        let Some((path, ..)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let selected = self.trees.get_mut(&path.to_string()).map(|state| {
            match key {
                "up" => {
                    state.key_up();
                }
                "down" => {
                    state.key_down();
                }
                "left" => {
                    state.key_left();
                }
                "right" => {
                    state.key_right();
                }
                _ => {
                    state.toggle_selected();
                }
            }
            state.selected().join("/")
        });
        if let Some(selected) = selected {
            self.write(&path, Json::String(selected));
        }
    }

    /// Key handling for a focused `TextArea` — translate the key string
    /// to the widget's `Key`, run the edit, then write the joined lines
    /// back to the bound `value`.
    #[cfg(feature = "ratatui-textarea")]
    fn textarea_key(&mut self, key: &str) {
        let Some((path, ..)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let k = match key {
            "Enter" => TuiKey::Enter,
            "Backspace" => TuiKey::Backspace,
            "Delete" => TuiKey::Delete,
            "Up" => TuiKey::Up,
            "Down" => TuiKey::Down,
            "Left" => TuiKey::Left,
            "Right" => TuiKey::Right,
            "Home" => TuiKey::Home,
            "End" => TuiKey::End,
            "PageUp" => TuiKey::PageUp,
            "PageDown" => TuiKey::PageDown,
            "Esc" => TuiKey::Esc,
            c if c.chars().count() == 1 => TuiKey::Char(c.chars().next().unwrap()),
            _ => return,
        };
        let Some(ta) = self.textareas.get_mut(&path.to_string()) else {
            return;
        };
        ta.input(TuiInput {
            key: k,
            ctrl: false,
            alt: false,
            shift: false,
        });
        let text = ta.lines().join("\n");
        self.write(&path, Json::String(text));
        self.fire_focused("change");
    }

    /// Key handling for a focused `CodeEditor` (#178). Translate the key
    /// string to one of the widget's `Action`s and apply it. Then write
    /// the buffer back to the bound `text` and fire `change`.
    /// `Shift-<arrow>` grows the selection. The tty layer encodes it as a
    /// `Shift-` prefix.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
    fn code_editor_key(&mut self, key: &str) {
        use ratatui_code_editor::actions::*;
        let Some((path, _, _, rect)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(ed) = self.editors.get_mut(&path.to_string()) else {
            return;
        };
        match key {
            "Shift-Left" => ed.apply(MoveLeft { shift: true }),
            "Shift-Right" => ed.apply(MoveRight { shift: true }),
            "Shift-Up" => ed.apply(MoveUp { shift: true }),
            "Shift-Down" => ed.apply(MoveDown { shift: true }),
            "Left" => ed.apply(MoveLeft { shift: false }),
            "Right" => ed.apply(MoveRight { shift: false }),
            "Up" => ed.apply(MoveUp { shift: false }),
            "Down" => ed.apply(MoveDown { shift: false }),
            "Backspace" | "Delete" => ed.apply(Delete {}),
            "Enter" => ed.apply(InsertNewline {}),
            "Ctrl-z" => ed.apply(Undo {}),
            "Ctrl-y" => ed.apply(Redo {}),
            "Ctrl-d" => ed.apply(Duplicate {}),
            "Ctrl-a" => ed.apply(SelectAll {}),
            c if c.chars().count() == 1 => ed.apply(InsertText { text: c.to_owned() }),
            _ => return,
        }
        ed.focus(&rect);
        let text = ed.get_content();
        // Navigation actions leave the buffer alone — only a real edit
        // writes back and fires `change`.
        if Json::String(text.clone()) != self.json_text(&path) {
            self.write(&path, Json::String(text));
            self.fire_focused("change");
        }
    }

    /// Key handling for `Picker`/`MenuBar`/`HexView` — the kinds that own
    /// their input on every platform. The focused node's doc path keys
    /// its state map.
    #[allow(unused_variables)]
    fn owned_key(&mut self, key: &str) {
        match self.focusables.get(self.focused).map(|(_, k, _, _)| *k) {
            #[cfg(feature = "nucleo-matcher")]
            Some(FocusKind::Picker) => self.picker_key(key),
            #[cfg(feature = "tui-menu")]
            Some(FocusKind::Menu) => self.menubar_key(key),
            #[cfg(feature = "ratatui-binary-data-widget")]
            Some(FocusKind::Hex) => self.hex_key(key),
            #[cfg(feature = "rataflow")]
            Some(FocusKind::Flow) => self.flow_key(key),
            #[cfg(feature = "ratatui-hypertile")]
            Some(FocusKind::Hypertile) => self.hypertile_key(key),
            _ => {}
        }
    }

    /// `Picker` keys — chars and Backspace edit the query, arrows move
    /// the highlight, Enter writes the item and fires `choose`. Every
    /// edit fires `change`.
    #[cfg(feature = "nucleo-matcher")]
    fn picker_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(meta) = self.pickers.get_mut(&path.to_string()) else {
            return;
        };
        match key {
            "Up" | "k" | "Ctrl-p" => {
                meta.index = meta.index.saturating_sub(1);
            }
            "Down" | "j" | "Ctrl-n" => {
                meta.index = (meta.index + 1).min(meta.matched.len().saturating_sub(1));
            }
            "Backspace" => {
                meta.query.pop();
                meta.index = 0;
            }
            "Esc" => {
                meta.query.clear();
                meta.index = 0;
            }
            c if c.chars().count() == 1 => {
                meta.query.push_str(c);
                meta.index = 0;
            }
            "Enter" => {
                let item = meta.matched.get(meta.index).cloned();
                let sel_path = meta.sel_path.clone();
                let query_path = meta.query_path.clone();
                let query = meta.query.clone();
                if let (Some(p), Some(item)) = (&sel_path, item) {
                    self.write(p, Json::String(item));
                }
                if let Some(p) = &query_path {
                    self.write(p, Json::String(query));
                }
                self.fire_focused("choose");
                return;
            }
            _ => return,
        }
        let query = meta.query.clone();
        let query_path = meta.query_path.clone();
        let item = meta.matched.get(meta.index).cloned();
        let sel_path = meta.sel_path.clone();
        if let Some(p) = &query_path {
            self.write(p, Json::String(query));
        }
        if let (Some(p), Some(item)) = (&sel_path, item) {
            self.write(p, Json::String(item));
        }
        self.fire_focused("change");
    }

    /// Bound doc paths always open with a `Field` segment — focusables
    /// registered on a synthesized index path (unbound interactive
    /// widgets) must never write state through `set_path`.
    fn is_bound(path: &Path) -> bool {
        matches!(path.0.first(), Some(PathSegment::Field(_)))
    }

    /// `MenuBar` keys — Enter opens a group or selects a leaf,
    /// arrows walk the tree, Esc pops a level. A `Selected` event writes
    /// the item's `data` (or its label) and fires `select`.
    #[cfg(feature = "tui-menu")]
    fn menubar_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(menu) = self.menus.get_mut(&path.to_string()) else {
            return;
        };
        match key {
            "Left" | "h" => menu.left(),
            "Right" | "l" => menu.right(),
            "Up" | "k" => menu.up(),
            "Down" | "j" => menu.down(),
            "Enter" | " " => {
                if menu.is_active() {
                    menu.select()
                } else {
                    menu.activate()
                }
            }
            "Esc" | "Backspace" => menu.pop(),
            _ => return,
        }
        let picked: Vec<String> = menu
            .drain_events()
            .map(|e| match e {
                tui_menu::MenuEvent::Selected(data) => data,
            })
            .collect();
        for data in picked {
            if Self::is_bound(&path) {
                self.write(&path, Json::String(data));
            }
            self.fire_focused("select");
        }
    }

    /// `HexView` keys — arrows move the byte cursor, Page keys and the
    /// wheel scroll. A bound `selected` gets the byte address.
    #[cfg(feature = "ratatui-binary-data-widget")]
    fn hex_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(state) = self.hex_states.get_mut(&path.to_string()) else {
            return;
        };
        match key {
            "Up" | "k" => state.key_up(),
            "Down" | "j" => state.key_down(),
            "Left" | "h" => state.key_left(),
            "Right" | "l" => state.key_right(),
            "PageUp" => state.scroll_up(8),
            "PageDown" => state.scroll_down(8),
            "Home" => state.select_address(Some(0)),
            _ => return,
        };
        if let (true, Some(addr)) = (Self::is_bound(&path), state.selected_address()) {
            self.write(&path, Json::from(addr as u64));
        }
        self.fire_focused("change");
    }

    /// `Input` keys → tui-input `InputRequest`s — cursor moves, word
    /// jumps, kills and yanks. A value change writes the binding and
    /// fires `change`.
    #[cfg(feature = "tui-input")]
    fn input_key(&mut self, key: &str) {
        use tui_input::InputRequest as R;
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let req = match key {
            "Left" | "Ctrl-b" => R::GoToPrevChar,
            "Right" | "Ctrl-f" => R::GoToNextChar,
            "Ctrl-Left" | "Alt-b" => R::GoToPrevWord,
            "Ctrl-Right" | "Alt-f" => R::GoToNextWord,
            "Home" | "Ctrl-a" => R::GoToStart,
            "End" | "Ctrl-e" => R::GoToEnd,
            "Backspace" | "Ctrl-h" => R::DeletePrevChar,
            "Delete" | "Ctrl-d" => R::DeleteNextChar,
            "Ctrl-w" => R::DeletePrevWord,
            "Alt-d" => R::DeleteNextWord,
            "Ctrl-u" => R::DeleteFromStart,
            "Ctrl-k" => R::DeleteTillEnd,
            "Ctrl-y" => R::Yank,
            c if c.chars().count() == 1 => R::InsertChar(c.chars().next().unwrap()),
            _ => return,
        };
        let k = path.to_string();
        if !self.inputs.contains_key(&k) {
            let cur = self.json_text(&path);
            self.inputs.insert(k.clone(), tui_input::Input::new(cur));
        }
        let Some(input) = self.inputs.get_mut(&k) else {
            return;
        };
        let changed = input.handle(req).map(|s| s.value).unwrap_or(false);
        if changed {
            let value = input.value().to_string();
            self.write(&path, Json::String(value));
            self.fire_focused("change");
        }
    }

    /// Key handling for `FileTree`/`DataGrid`/`Prompt` — the native-only
    /// kinds, each forwarding crossterm events or its own input enum.
    #[cfg(not(target_arch = "wasm32"))]
    #[allow(unused_variables)]
    fn owned_key_native(&mut self, key: &str) {
        match self.focusables.get(self.focused).map(|(_, k, _, _)| *k) {
            #[cfg(feature = "ratatui-explorer")]
            Some(FocusKind::Explorer) => self.explorer_key(key),
            #[cfg(feature = "ratagrid")]
            Some(FocusKind::Grid) => self.grid_key(key),
            #[cfg(feature = "tui-prompts")]
            Some(FocusKind::Prompt) => self.prompt_key(key),
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
            Some(FocusKind::TextDialog) => self.text_dialog_key(key),
            #[cfg(feature = "edtui")]
            Some(FocusKind::VimEditor) => self.vim_key(key),
            #[cfg(feature = "ratatui-cheese")]
            Some(FocusKind::Pager) => self.pager_key(key),
            _ => {}
        }
    }

    /// The `on_key` vocabulary → a crossterm `KeyEvent` — `Ctrl-`/`Alt-`/
    /// `Shift-` prefixes, named keys, single chars. `DataGrid` and
    /// `Prompt` forward events into their crates.
    #[cfg(all(
        not(target_arch = "wasm32"),
        any(feature = "ratagrid", feature = "tui-prompts", feature = "edtui")
    ))]
    fn crossterm_key(key: &str) -> Option<crossterm::event::KeyEvent> {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut mods = KeyModifiers::NONE;
        let mut base = key;
        for (prefix, flag) in [
            ("Ctrl-", KeyModifiers::CONTROL),
            ("Alt-", KeyModifiers::ALT),
            ("Shift-", KeyModifiers::SHIFT),
            ("Super-", KeyModifiers::SUPER),
        ] {
            if let Some(rest) = base.strip_prefix(prefix) {
                mods |= flag;
                base = rest;
            }
        }
        let code = match base {
            "Tab" => KeyCode::Tab,
            "BackTab" => KeyCode::BackTab,
            "Enter" => KeyCode::Enter,
            "Esc" => KeyCode::Esc,
            "Up" => KeyCode::Up,
            "Down" => KeyCode::Down,
            "Left" => KeyCode::Left,
            "Right" => KeyCode::Right,
            "PageUp" => KeyCode::PageUp,
            "PageDown" => KeyCode::PageDown,
            "Home" => KeyCode::Home,
            "End" => KeyCode::End,
            "Backspace" => KeyCode::Backspace,
            "Delete" => KeyCode::Delete,
            "Insert" => KeyCode::Insert,
            s if s.starts_with('F') && s[1..].parse::<u8>().is_ok() => {
                KeyCode::F(s[1..].parse().unwrap())
            }
            s if s.chars().count() == 1 => KeyCode::Char(s.chars().next().unwrap()),
            _ => return None,
        };
        Some(KeyEvent::new(code, mods))
    }

    /// `FileTree` keys → `ratatui-explorer`'s `Input` — Enter and Right
    /// enter directories, Backspace/Left climb, `Ctrl-h` toggles
    /// hidden files. The current file path writes to `selected`.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-explorer"))]
    fn explorer_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let input = match key {
            "Up" | "k" => ratatui_explorer::Input::Up,
            "Down" | "j" => ratatui_explorer::Input::Down,
            "Left" | "Backspace" | "h" => ratatui_explorer::Input::Left,
            "Right" | "Enter" | "l" => ratatui_explorer::Input::Right,
            "Ctrl-h" => ratatui_explorer::Input::ToggleShowHidden,
            "Home" => ratatui_explorer::Input::Home,
            "End" => ratatui_explorer::Input::End,
            "PageUp" => ratatui_explorer::Input::PageUp,
            "PageDown" => ratatui_explorer::Input::PageDown,
            _ => return,
        };
        let Some((ex, _, _)) = self.explorers.get_mut(&path.to_string()) else {
            return;
        };
        if ex.handle(input).is_ok() {
            let file = ex.current().path.to_string_lossy().to_string();
            if Self::is_bound(&path) {
                self.write(&path, Json::String(file));
            }
            self.fire_focused("change");
        }
    }

    /// `DataGrid` keys → a crossterm `KeyEvent` forwarded to `ratagrid`.
    /// `SelectionChanged`/`RowActivated` write `selected` and fire
    /// `change`/`activate`.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratagrid"))]
    fn grid_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(event) = Self::crossterm_key(key) else {
            return;
        };
        let Some((grid, _)) = self.grids.get_mut(&path.to_string()) else {
            return;
        };
        match grid.handle_event(&crossterm::event::Event::Key(event)) {
            Some(ratagrid::Action::SelectionChanged(i)) => {
                if Self::is_bound(&path) {
                    self.write(&path, Json::from(i as u64));
                }
                self.fire_focused("change");
            }
            Some(ratagrid::Action::RowActivated(i)) => {
                if Self::is_bound(&path) {
                    self.write(&path, Json::from(i as u64));
                }
                self.fire_focused("activate");
            }
            Some(_) => self.fire_focused("change"),
            None => {}
        }
    }

    /// `Prompt` keys → a crossterm `KeyEvent` on the state's handler.
    /// `Done` writes `value`/`selected` and fires `submit` once,
    /// `Aborted` fires `abort` once.
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-prompts"))]
    fn prompt_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(event) = Self::crossterm_key(key) else {
            return;
        };
        let k = path.to_string();
        let Some(slot) = self.prompts.get_mut(&k) else {
            return;
        };
        let bound = Self::is_bound(&path);
        let (finished, write) = match slot {
            PromptState::Text { state, done } => {
                state.handle_key_event(event);
                if *done {
                    return;
                }
                let status = state.status();
                if status.is_pending() {
                    let write = bound.then(|| Json::String(state.value().to_string()));
                    (None, write)
                } else {
                    *done = true;
                    (
                        Some(status == tui_prompts::Status::Done),
                        (bound && status == tui_prompts::Status::Done)
                            .then(|| Json::String(state.value().to_string())),
                    )
                }
            }
            PromptState::Select { state, done } => {
                state.handle_key_event(event);
                if *done {
                    return;
                }
                let status = state.status();
                if status.is_pending() {
                    let write = bound.then(|| Json::from(state.focused_index() as u64));
                    (None, write)
                } else {
                    *done = true;
                    (Some(status == tui_prompts::Status::Done), None)
                }
            }
        };
        if let Some(v) = write {
            self.write(&path, v);
        }
        match finished {
            Some(done) => self.fire_focused(if done { "submit" } else { "abort" }),
            None => self.fire_focused("change"),
        }
    }

    /// `Flow` keys → `rataflow`'s own `KeyEvent` — the crate is
    /// backend-free, so Forge maps its key vocabulary straight. Arrows
    /// move the highlight between nodes, Tab/Shift-Tab cycle, Enter
    /// selects. A `SelectionChanged` event writes `selected` and fires
    /// `select`. Other events fire `change`.
    #[cfg(feature = "rataflow")]
    fn flow_key(&mut self, key: &str) {
        use rataflow::{KeyCode, KeyEvent, Modifiers};
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let mut mods = Modifiers::NONE;
        let mut base = key;
        for (prefix, m) in [
            ("Ctrl-", Modifiers::CTRL),
            ("Alt-", Modifiers::ALT),
            ("Shift-", Modifiers::SHIFT),
        ] {
            if let Some(rest) = base.strip_prefix(prefix) {
                mods.shift |= m.shift;
                mods.ctrl |= m.ctrl;
                mods.alt |= m.alt;
                base = rest;
            }
        }
        let code = match base {
            "Up" => KeyCode::Up,
            "Down" => KeyCode::Down,
            "Left" => KeyCode::Left,
            "Right" => KeyCode::Right,
            "Tab" => KeyCode::Tab,
            "BackTab" => return, // Forge owns focus cycling
            "Enter" => KeyCode::Enter,
            "Esc" => KeyCode::Esc,
            "Delete" => KeyCode::Delete,
            "Backspace" => KeyCode::Backspace,
            "Home" => KeyCode::Home,
            "End" => KeyCode::End,
            "PageUp" => KeyCode::PageUp,
            "PageDown" => KeyCode::PageDown,
            c if c.chars().count() == 1 => KeyCode::Char(c.chars().next().unwrap()),
            _ => return,
        };
        let events = self
            .flows
            .get_mut(&path.to_string())
            .map(|f| {
                f.handle_key_event(KeyEvent::with_modifiers(code, mods))
                    .into_events()
            })
            .unwrap_or_default();
        let mut selected: Option<String> = None;
        for e in events {
            if let rataflow::FlowEvent::SelectionChanged { node_ids, .. } = e
                && let Some(id) = node_ids.first()
            {
                selected = Some(id.clone());
            }
        }
        if let Some(id) = selected
            && Self::is_bound(&path)
        {
            self.write(&path, Json::String(id));
            self.fire_focused("select");
        }
    }

    /// `Hypertile` keys — arrows move pane focus to the nearest pane in
    /// that direction, `Ctrl-<arrow>` splits the focused pane,
    /// `Ctrl-x` closes it. `selected` writes the focused pane index.
    #[cfg(feature = "ratatui-hypertile")]
    fn hypertile_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let k = path.to_string();
        let Some((_, tile)) = self.hypertiles.get_mut(&k) else {
            return;
        };
        let dir = match key {
            "Ctrl-Left" => Some(ratatui::layout::Direction::Horizontal),
            "Ctrl-Right" => Some(ratatui::layout::Direction::Horizontal),
            "Ctrl-Up" => Some(ratatui::layout::Direction::Vertical),
            "Ctrl-Down" => Some(ratatui::layout::Direction::Vertical),
            _ => None,
        };
        if let Some(d) = dir {
            let _ = tile.split_focused(d);
            self.fire_focused("change");
            return;
        }
        if key == "Ctrl-x" {
            let _ = tile.close_focused();
            self.fire_focused("change");
            return;
        }
        let (dx, dy) = match key {
            "Left" | "h" => (-1i32, 0i32),
            "Right" | "l" => (1, 0),
            "Up" | "k" => (0, -1),
            "Down" | "j" => (0, 1),
            _ => return,
        };
        let Some(focused) = tile.focused_pane() else {
            return;
        };
        let Some(fr) = tile.pane_rect(focused) else {
            return;
        };
        let (fx, fy) = (
            f32::from(fr.x) + f32::from(fr.width) / 2.0,
            f32::from(fr.y) + f32::from(fr.height) / 2.0,
        );
        let mut best: Option<(f32, _)> = None;
        for pane in tile.panes_iter() {
            if pane.id == focused {
                continue;
            }
            let (px, py) = (
                f32::from(pane.rect.x) + f32::from(pane.rect.width) / 2.0,
                f32::from(pane.rect.y) + f32::from(pane.rect.height) / 2.0,
            );
            let (vx, vy) = (px - fx, py - fy);
            let ahead = vx * dx as f32 + vy * dy as f32;
            if ahead <= 0.0 {
                continue;
            }
            let side = (vx * dy as f32).abs() + (vy * dx as f32).abs();
            let score = ahead + side * 2.0;
            if best.map(|(s, _)| score < s).unwrap_or(true) {
                best = Some((score, pane.id));
            }
        }
        if let Some((_, id)) = best {
            let _ = tile.focus_pane(id);
            let index = tile
                .panes_iter()
                .position(|p| p.id == id)
                .unwrap_or_default() as u64;
            if Self::is_bound(&path) {
                self.write(&path, Json::from(index));
            }
            self.fire_focused("change");
        }
    }

    /// `TextDialog` keys → `tui-dialog`'s `key_action`. Enter submits —
    /// it writes `value`, closes `open` and fires `submit`. Esc clears
    /// the draft, closes `open` and fires `abort`.
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
    fn text_dialog_key(&mut self, key: &str) {
        use crossterm::event::KeyCode;
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let code = match key {
            "Enter" => KeyCode::Enter,
            "Esc" => KeyCode::Esc,
            "Backspace" => KeyCode::Backspace,
            "Delete" => KeyCode::Delete,
            "Left" => KeyCode::Left,
            "Right" => KeyCode::Right,
            "Home" => KeyCode::Home,
            "End" => KeyCode::End,
            c if c.chars().count() == 1 => KeyCode::Char(c.chars().next().unwrap()),
            _ => return,
        };
        let meta = self.dialog_meta.get(&path.to_string()).cloned();
        let was_submit = code == KeyCode::Enter;
        let k = path.to_string();
        let (submitted, value, closed) = {
            let Some(d) = self.text_dialogs.get_mut(&k) else {
                return;
            };
            d.key_action(&code);
            (d.submitted, d.submitted_input.clone(), !d.open)
        };
        if submitted && was_submit {
            if let Some(vpath) = meta.as_ref().and_then(|m| m.0.clone()) {
                self.write(&vpath, Json::String(value));
            }
            if let Some(opath) = meta.as_ref().and_then(|m| m.1.clone()) {
                self.write(&opath, Json::Bool(false));
            }
            self.fire_focused("submit");
        } else if closed {
            if let Some(opath) = meta.as_ref().and_then(|m| m.1.clone()) {
                self.write(&opath, Json::Bool(false));
            }
            self.fire_focused("abort");
        }
    }

    /// `VimEditor` keys → `edtui`'s `EditorEventHandler` — vim bindings
    /// by default, emacs on `mode: emacs`. An edit writes `value` and
    /// fires `change`.
    #[cfg(all(not(target_arch = "wasm32"), feature = "edtui"))]
    fn vim_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let Some(event) = Self::crossterm_key(key) else {
            return;
        };
        let k = path.to_string();
        let before = self.vim_editors.get(&k).map(|(s, _)| s.lines.to_string());
        let Some((state, handler)) = self.vim_editors.get_mut(&k) else {
            return;
        };
        handler.on_event(crossterm::event::Event::Key(event), state);
        let after = state.lines.to_string();
        if Some(&after) != before.as_ref() && Self::is_bound(&path) {
            self.write(&path, Json::String(after));
            self.fire_focused("change");
        }
    }

    /// `Paginator` keys — Left/Right and h/l move the page, Home/End
    /// jump to the ends. `page` writes the index and fires `change`.
    #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-cheese"))]
    fn pager_key(&mut self, key: &str) {
        let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() else {
            return;
        };
        let k = path.to_string();
        let Some(state) = self.paginators.get_mut(&k) else {
            return;
        };
        match key {
            "Left" | "h" | "PageUp" => state.prev_page(),
            "Right" | "l" | "PageDown" => state.next_page(),
            "Home" => {
                while !state.on_first_page() {
                    state.prev_page();
                }
            }
            "End" => {
                while !state.on_last_page() {
                    state.next_page();
                }
            }
            _ => return,
        }
        let page = state.page() as u64;
        if Self::is_bound(&path) {
            self.write(&path, Json::from(page));
        }
        self.fire_focused("change");
    }

    /// Resolves a key against the document's `keymap:` (#177) — the group
    /// matching the active mode first, then `*` entries. The mode reads
    /// from `keymap.mode`'s binding, or the `mode` state var by
    /// convention. `None` when no binding matches.
    fn keymap_call(&self, key: &str) -> Option<(String, Vec<String>)> {
        if let Some(keymap) = self.doc.as_ref().and_then(|d| d.keymap.as_ref()) {
            let mode_path = keymap
                .mode
                .clone()
                .or_else(|| forge_spec::value::parse_path("mode").ok());
            let mode = mode_path
                .and_then(|p| self.lookup(&p).and_then(Json::as_str).map(str::to_owned))
                .unwrap_or_default();
            for want in [Some(mode.as_str()), None] {
                for b in &keymap.bindings {
                    if b.key == key && b.mode.as_deref() == want {
                        let args = b.handler.args.iter().map(|a| self.text_of(a)).collect();
                        return Some((b.handler.name.clone(), args));
                    }
                }
            }
        }
        // Menu accelerators bind in every mode (#186) — they resolve after
        // the keymap so a mode group can still shadow them. A document
        // without `keymap:` still fires menu keys.
        if let Some(doc) = &self.doc {
            for menu in &doc.menus {
                if let Some(hit) = self.menu_key(&menu.items, key) {
                    return Some(hit);
                }
            }
        }
        None
    }

    /// Whether `keymap:` or `menus:` claims `key` — terminal hosts ask
    /// before applying their own reserved-key defaults (Esc to quit).
    pub fn claims_key(&self, key: &str) -> bool {
        self.keymap_call(key).is_some()
    }

    /// Finds `key` in a `menus:` item list, recursing into submenus.
    fn menu_key(
        &self,
        items: &[forge_spec::model::MenuEntry],
        key: &str,
    ) -> Option<(String, Vec<String>)> {
        for item in items {
            match item {
                forge_spec::model::MenuEntry::Item {
                    key: Some(k),
                    handler,
                    ..
                } if k == key => {
                    let args = handler.args.iter().map(|a| self.text_of(a)).collect();
                    return Some((handler.name.clone(), args));
                }
                forge_spec::model::MenuEntry::Submenu { items, .. } => {
                    if let Some(hit) = self.menu_key(items, key) {
                        return Some(hit);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Terminal keys — the host reads the tty and forwards them (#112).
    /// `Tab`/`Shift-Tab` cycles focusable inputs. Printable keys write into
    /// the focused input's binding. `Enter`/`Space` fires toggle/select.
    pub fn on_key(&mut self, key: &str) {
        // `keymap:` resolves before the focused widget (#177) — a mode
        // group hit shadows the widget's own keys, which is what makes
        // modal editing possible.
        if let Some((name, args)) = self.keymap_call(key) {
            self.fire_call(&name, args);
            return;
        }
        let kind = self.focusables.get(self.focused).map(|(_, k, _, _)| *k);
        match (kind, key) {
            (_, "Tab") | (_, "BackTab") => {}
            (Some(FocusKind::Action), "Enter") | (Some(FocusKind::Action), " ") => {
                self.fire_focused("click");
                return;
            }
            (Some(FocusKind::Bool), "Enter") | (Some(FocusKind::Bool), " ") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let cur = self.lookup(&path).and_then(Json::as_bool).unwrap_or(false);
                    self.write(&path, Json::Bool(!cur));
                }
                self.fire_focused("change");
                return;
            }
            (Some(FocusKind::Select), "Up") | (Some(FocusKind::Select), "k") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let cur = self.lookup(&path).and_then(Json::as_u64).unwrap_or(0);
                    self.write(&path, Json::from(cur.saturating_sub(1)));
                }
                self.fire_focused("select");
                return;
            }
            (Some(FocusKind::Select), "Down") | (Some(FocusKind::Select), "j") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let cur = self.lookup(&path).and_then(Json::as_u64).unwrap_or(0);
                    self.write(&path, Json::from(cur + 1));
                }
                self.fire_focused("select");
                return;
            }
            #[cfg(feature = "tui-tree-widget")]
            (Some(FocusKind::Tree), "Up") | (Some(FocusKind::Tree), "k") => {
                self.tree_step("up");
                self.fire_focused("select");
                return;
            }
            #[cfg(feature = "tui-tree-widget")]
            (Some(FocusKind::Tree), "Down") | (Some(FocusKind::Tree), "j") => {
                self.tree_step("down");
                self.fire_focused("select");
                return;
            }
            #[cfg(feature = "tui-tree-widget")]
            (Some(FocusKind::Tree), "Left") | (Some(FocusKind::Tree), "h") => {
                self.tree_step("left");
                self.fire_focused("select");
                return;
            }
            #[cfg(feature = "tui-tree-widget")]
            (Some(FocusKind::Tree), "Right") | (Some(FocusKind::Tree), "l") => {
                self.tree_step("right");
                self.fire_focused("select");
                return;
            }
            #[cfg(feature = "tui-tree-widget")]
            (Some(FocusKind::Tree), "Enter") | (Some(FocusKind::Tree), " ") => {
                self.tree_step("toggle");
                self.fire_focused("select");
                return;
            }
            (Some(FocusKind::Scroll), "Up") | (Some(FocusKind::Scroll), "k") => {
                self.scroll_by(-1);
                return;
            }
            (Some(FocusKind::Scroll), "Down") | (Some(FocusKind::Scroll), "j") => {
                self.scroll_by(1);
                return;
            }
            (Some(FocusKind::Scroll), "PageUp") => {
                self.scroll_by(-10);
                return;
            }
            (Some(FocusKind::Scroll), "PageDown") => {
                self.scroll_by(10);
                return;
            }
            (Some(FocusKind::Scroll), "Home") => {
                self.scroll_to(0);
                return;
            }
            (Some(FocusKind::Scroll), "End") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let max = self
                        .scroll_meta
                        .iter()
                        .find(|(p, _)| p == &path)
                        .map(|(_, m)| m.max)
                        .unwrap_or(0);
                    self.scroll_to(max);
                }
                return;
            }
            (Some(FocusKind::Slider), "Left")
            | (Some(FocusKind::Slider), "h")
            | (Some(FocusKind::Slider), "Down")
            | (Some(FocusKind::Slider), "j") => {
                self.slider_step(-1.0);
                self.fire_focused("change");
                return;
            }
            (Some(FocusKind::Slider), "Right")
            | (Some(FocusKind::Slider), "l")
            | (Some(FocusKind::Slider), "Up")
            | (Some(FocusKind::Slider), "k") => {
                self.slider_step(1.0);
                self.fire_focused("change");
                return;
            }
            (Some(FocusKind::Dialog), "Left")
            | (Some(FocusKind::Dialog), "Right")
            | (Some(FocusKind::Dialog), "h")
            | (Some(FocusKind::Dialog), "l") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let sel = self.dialog_sel.entry(path.to_string()).or_insert(true);
                    *sel = !*sel;
                }
                return;
            }
            (Some(FocusKind::Dialog), "Enter") | (Some(FocusKind::Dialog), " ") => {
                self.dialog_choose();
                return;
            }
            (Some(FocusKind::Dialog), "y") | (Some(FocusKind::Dialog), "Y") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    self.dialog_sel.insert(path.to_string(), true);
                }
                self.dialog_choose();
                return;
            }
            (Some(FocusKind::Dialog), "n") | (Some(FocusKind::Dialog), "N") => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    self.dialog_sel.insert(path.to_string(), false);
                }
                self.dialog_choose();
                return;
            }
            (Some(FocusKind::Input), "Backspace")
            | (Some(FocusKind::Input), "Enter")
            | (Some(FocusKind::Input), _)
            | (None, _) => {}
            (_, _) => {}
        }
        // TextArea owns its key handling — Enter inserts a newline and
        // chars land at the cursor, so it skips the flat-string rules
        // below. Tab still cycles focus.
        #[cfg(feature = "ratatui-textarea")]
        if kind == Some(FocusKind::TextArea) && key != "Tab" && key != "BackTab" {
            self.textarea_key(key);
            return;
        }
        // CodeEditor owns its key handling the same way — every key maps to
        // one of the widget's `Action`s, then the buffer writes back.
        #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
        if kind == Some(FocusKind::CodeEditor) && key != "Tab" && key != "BackTab" {
            self.code_editor_key(key);
            return;
        }
        // The picker, menu, hex, explorer, grid and prompt widgets own
        // their key handling — each maps the key vocabulary onto its own
        // crate's input type. Tab still cycles focus.
        if matches!(
            kind,
            Some(FocusKind::Picker)
                | Some(FocusKind::Menu)
                | Some(FocusKind::Hex)
                | Some(FocusKind::Flow)
                | Some(FocusKind::Hypertile)
        ) && key != "Tab"
            && key != "BackTab"
        {
            self.owned_key(key);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(
            kind,
            Some(FocusKind::Explorer)
                | Some(FocusKind::Grid)
                | Some(FocusKind::Prompt)
                | Some(FocusKind::TextDialog)
                | Some(FocusKind::VimEditor)
                | Some(FocusKind::Pager)
        ) && key != "Tab"
            && key != "BackTab"
        {
            self.owned_key_native(key);
            return;
        }
        // Input edits through tui-input — cursor moves, kills and yanks
        // map to `InputRequest`s. Enter still fires `submit` below.
        #[cfg(feature = "tui-input")]
        if kind == Some(FocusKind::Input) && key != "Tab" && key != "BackTab" && key != "Enter" {
            self.input_key(key);
            return;
        }
        match key {
            "Tab" => {
                if !self.focusables.is_empty() {
                    self.focused = (self.focused + 1) % self.focusables.len();
                }
            }
            "BackTab" => {
                if !self.focusables.is_empty() {
                    self.focused =
                        (self.focused + self.focusables.len() - 1) % self.focusables.len();
                }
            }
            "Enter" => {
                self.fire_focused("submit");
            }
            "Backspace" => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let mut cur = self.json_text(&path);
                    cur.pop();
                    self.write(&path, Json::String(cur));
                }
                self.fire_focused("change");
            }
            c if c.chars().count() == 1 => {
                if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
                    let mut cur = self.json_text(&path);
                    cur.push_str(c);
                    self.write(&path, Json::String(cur));
                }
                self.fire_focused("change");
            }
            _ => {}
        }
    }

    /// The node's `on:` bindings resolved to `(event, name, args)` — stored
    /// on the focusable so `on_key` can fire them without re-walking the doc.
    /// A `token:` prop resolves now and leads the args so hosts can
    /// correlate the event with the value they handed out (#180).
    fn calls_for(&self, node: &Node) -> Calls {
        let token = self.prop_text(node, "token");
        node.events
            .iter()
            .map(|e| {
                let mut args: Vec<String> =
                    e.handler.args.iter().map(|a| self.text_of(a)).collect();
                if !token.is_empty() {
                    args.insert(0, token.clone());
                }
                (e.event.clone(), e.handler.name.clone(), args)
            })
            .collect()
    }

    /// Fires the focused node's `on <event>:` calls through `fire_call`.
    fn fire_focused(&mut self, event: &str) {
        if let Some((_, _, calls, _)) = self.focusables.get(self.focused).cloned() {
            for (e, name, args) in calls {
                if e == event {
                    self.fire_call(&name, args);
                }
            }
        }
    }

    /// Whether `path` is the focused binding — the Input arm highlights it.
    fn is_focused(&self, path: &Path) -> bool {
        self.focusables
            .get(self.focused)
            .map(|(p, _, _, _)| p == path)
            .unwrap_or(false)
    }

    /// The `{{ path }}` binding behind a prop — two-way input wiring.
    fn binding_of(node: &Node, name: &str) -> Option<Path> {
        node.props
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| match v {
                Value::Binding { path, .. } => Some(path.clone()),
                _ => None,
            })
    }

    // ── state + value helpers (same semantics as the GPUI twins) ────────────

    fn write(&mut self, path: &Path, value: Json) {
        set_path(&mut self.state, path, value);
        if let Some(sink) = self.on_state.clone() {
            let state = self.state.clone();
            sink(&state, self);
        }
    }

    fn lookup(&self, path: &Path) -> Option<&Json> {
        // `for`/`with` scope vars shadow state — innermost frame wins.
        if let Some(PathSegment::Field(name)) = path.0.first()
            && let Some((_, value)) = self.scopes.iter().rev().find(|(n, _)| n == name)
        {
            return path.0[1..]
                .iter()
                .try_fold(value, |json, segment| match segment {
                    PathSegment::Field(name) => json.get(name),
                    PathSegment::Index(i) => json.get(i),
                });
        }
        lookup_path(&self.meta, &self.state, path)
    }

    /// `{{ path }}` text — binding values render as JSON scalars.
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
            Value::Enum(s) => s.clone(),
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

    fn num(&self, node: &Node, name: &str, fallback: f64) -> f64 {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::Number { value, .. }) => *value,
            Some(Value::Binding { path, .. }) => {
                self.lookup(path).and_then(Json::as_f64).unwrap_or(fallback)
            }
            _ => fallback,
        }
    }

    fn boolean(&self, node: &Node, name: &str, fallback: bool) -> bool {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::Bool(b)) => *b,
            Some(Value::Binding { path, .. }) => self
                .lookup(path)
                .and_then(Json::as_bool)
                .unwrap_or(fallback),
            _ => fallback,
        }
    }

    /// A `list<number>` prop — a `[1, 2, 3]` literal or a bound state array.
    fn floats(&self, node: &Node, name: &str) -> Vec<f64> {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::List(items)) => items
                .iter()
                .filter_map(|v| match v {
                    Value::Number { value, .. } => Some(*value),
                    _ => None,
                })
                .collect(),
            Some(Value::Binding { path, .. }) => self
                .lookup(path)
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_f64).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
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

    // ── control flow + theme (same semantics as the GPUI twins) ────────────

    /// A `Value` as state `Json` — bindings look up, literals convert.
    fn resolve(&self, value: &Value) -> Json {
        match value {
            Value::Binding { path, .. } => self.lookup(path).cloned().unwrap_or(Json::Null),
            Value::Bool(b) => Json::Bool(*b),
            Value::Number { value, unit: None } => Json::from(*value),
            Value::List(items) => Json::Array(items.iter().map(|i| self.resolve(i)).collect()),
            Value::Map(entries) => Json::Object(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), self.resolve(v)))
                    .collect(),
            ),
            other => Json::String(self.text_of(other)),
        }
    }

    /// `is:`/`not:`/`case` equality — numbers compare by value so a `u64`
    /// index write and a `4` literal agree.
    fn value_eq(&self, a: &Json, b: &Json) -> bool {
        match (a, b) {
            (Json::Number(x), Json::Number(y)) => x.as_f64() == y.as_f64(),
            _ => a == b,
        }
    }

    /// An `if:` condition — truthiness alone, or equality against `is:`/`not:`.
    fn condition(&self, when: &Value, test: &Option<Compare>) -> bool {
        let value = self.resolve(when);
        match test {
            None => json_truthy(&value),
            Some(Compare::Is(operand)) => self.value_eq(&value, &self.resolve(operand)),
            Some(Compare::Not(operand)) => !self.value_eq(&value, &self.resolve(operand)),
        }
    }

    /// `for:`'s source as items — a single (non-list) value iterates once.
    fn for_items(&self, source: &Value) -> Vec<Json> {
        match self.resolve(source) {
            Json::Array(items) => items,
            Json::Null => Vec::new(),
            value => vec![value],
        }
    }

    /// One node's expansion — `if` picks a branch, `for` repeats, `with` scopes and
    /// `match` picks an arm. Scope bindings bake into the returned clones,
    /// so they render after the scope unwinds.
    fn expand(&mut self, node: &Node) -> Vec<Node> {
        let Some(control) = &node.control else {
            // No control — bake scope bindings into the clone. This is the
            // path bare `for:`/`with:` block children take.
            let mut node = node.clone();
            self.bake_scope(&mut node);
            return vec![node];
        };
        match control {
            Control::If {
                when,
                test,
                otherwise,
            } => {
                if self.condition(when, test) {
                    self.expand_target(node)
                } else {
                    self.expand_kids(otherwise)
                }
            }
            Control::For {
                source,
                each,
                index,
                otherwise,
                ..
            } => {
                let items = self.for_items(source);
                if items.is_empty() {
                    return self.expand_kids(otherwise);
                }
                let mut out = Vec::new();
                for (i, item) in items.into_iter().enumerate() {
                    self.scopes.push((each.clone(), item));
                    if let Some(index) = index {
                        self.scopes.push((index.clone(), Json::from(i)));
                    }
                    out.extend(self.expand_target(node));
                    let pop = 1 + usize::from(index.is_some());
                    self.scopes.truncate(self.scopes.len() - pop);
                }
                out
            }
            Control::With { source, name } => {
                let value = self.resolve(source);
                self.scopes.push((name.clone(), value));
                let out = self.expand_target(node);
                self.scopes.pop();
                out
            }
            Control::Match {
                source,
                cases,
                otherwise,
            } => {
                let value = self.resolve(source);
                match cases
                    .iter()
                    .find(|case| self.value_eq(&self.resolve(&case.value), &value))
                {
                    Some(case) => self.expand_kids(&case.children),
                    None => self.expand_kids(otherwise),
                }
            }
        }
    }

    fn expand_kids(&mut self, nodes: &[Node]) -> Vec<Node> {
        let mut out = Vec::new();
        for node in nodes {
            out.extend(self.expand(node));
        }
        out
    }

    /// The control node's payload. A bare block expands its `children`. A
    /// modified element becomes one baked clone.
    fn expand_target(&mut self, node: &Node) -> Vec<Node> {
        if node.is_block() {
            self.expand_kids(&node.children)
        } else {
            let mut node = node.clone();
            node.control = None;
            self.bake_scope(&mut node);
            vec![node]
        }
    }

    /// Whether `path` starts at a live scope var.
    fn scoped(&self, path: &Path) -> bool {
        matches!(path.0.first(), Some(PathSegment::Field(name))
            if self.scopes.iter().rev().any(|(n, _)| n == name))
    }

    /// Rewrites scope-rooted bindings to their resolved literals across the
    /// node's whole subtree. Props, style, content, events and nested control
    /// sources all bake, so expanded clones render with no live scope.
    fn bake_scope(&self, node: &mut Node) {
        if self.scopes.is_empty() {
            return;
        }
        for (_, v) in &mut node.props {
            self.bake_value(v);
        }
        for (_, v) in &mut node.style {
            self.bake_value(v);
        }
        if let Some(content) = &mut node.content {
            self.bake_value(content);
        }
        for event in &mut node.events {
            for arg in &mut event.handler.args {
                self.bake_value(arg);
            }
        }
        for child in &mut node.children {
            self.bake_scope(child);
        }
        match &mut node.control {
            Some(Control::If {
                when,
                test,
                otherwise,
            }) => {
                self.bake_value(when);
                if let Some(Compare::Is(v) | Compare::Not(v)) = test {
                    self.bake_value(v);
                }
                for child in otherwise {
                    self.bake_scope(child);
                }
            }
            Some(Control::For {
                source, otherwise, ..
            }) => {
                self.bake_value(source);
                for child in otherwise {
                    self.bake_scope(child);
                }
            }
            Some(Control::With { source, .. }) => self.bake_value(source),
            Some(Control::Match {
                source,
                cases,
                otherwise,
            }) => {
                self.bake_value(source);
                for case in cases {
                    self.bake_value(&mut case.value);
                    for child in &mut case.children {
                        self.bake_scope(child);
                    }
                }
                for child in otherwise {
                    self.bake_scope(child);
                }
            }
            None => {}
        }
    }

    fn bake_value(&self, value: &mut Value) {
        match value {
            Value::Binding { path, .. } if self.scoped(path) => {
                *value = literal(self.lookup(path).cloned().unwrap_or(Json::Null));
            }
            Value::Interpolated(segments)
                if segments
                    .iter()
                    .any(|s| matches!(s, Segment::Binding(p) if self.scoped(p))) =>
            {
                let text = self.text_of(value);
                *value = Value::String(text);
            }
            Value::List(items) => {
                for item in items {
                    self.bake_value(item);
                }
            }
            Value::Map(entries) => {
                for (_, v) in entries {
                    self.bake_value(v);
                }
            }
            _ => {}
        }
    }

    /// A `style:` color value → ratatui `Color`. `{$theme.*}` tokens hit
    /// the palette. `Value::Color` and `#hex` parse directly, ANSI names map
    /// to the 16 named colors. Bindings resolve then parse the same way.
    fn style_color(&self, value: &Value) -> Option<Color> {
        let named = |s: &str| {
            ansi_color(s)
                .or_else(|| forge_spec::Color::parse_hex(s).map(|c| Color::Rgb(c.r, c.g, c.b)))
                .or_else(|| self.theme.get(s).copied())
        };
        match value {
            Value::Color(c) => Some(Color::Rgb(c.r, c.g, c.b)),
            Value::Token(path) => self.theme_color(path),
            Value::String(s) | Value::Enum(s) => named(s),
            Value::Binding { path, .. } => self.lookup(path).and_then(Json::as_str).and_then(named),
            _ => None,
        }
    }

    /// `{$theme.<name>}` → palette `Color` — the last path segment names the
    /// semantic slot (`accent`, `muted_foreground`, …).
    fn theme_color(&self, path: &Path) -> Option<Color> {
        let name = match path.0.last() {
            Some(PathSegment::Field(n)) => n.as_str(),
            _ => return None,
        };
        self.theme
            .get(name)
            .or_else(|| match name {
                "muted_foreground" => self.theme.get("muted-foreground"),
                "muted-foreground" => self.theme.get("muted_foreground"),
                _ => None,
            })
            .copied()
    }

    /// A `style:` entry's truth — `true`/`yes`/`1` strings count.
    fn truthy(&self, value: &Value) -> bool {
        match value {
            Value::Bool(b) => *b,
            Value::String(s) | Value::Enum(s) => matches!(s.as_str(), "true" | "yes" | "1"),
            Value::Binding { path, .. } => self.lookup(path).map(json_truthy).unwrap_or(false),
            _ => false,
        }
    }

    /// `style:` entries → a `Style` patch. `color`/`background` resolve
    /// through `style_color`, `weight`/`italic`/`underline`/`dim` set
    /// modifiers. Patch it over a widget's default style.
    fn node_style(&self, node: &Node) -> Style {
        let mut style = Style::default();
        for (key, value) in &node.style {
            match key.as_str() {
                "color" => {
                    if let Some(c) = self.style_color(value) {
                        style = style.fg(c);
                    }
                }
                "background" => {
                    if let Some(c) = self.style_color(value) {
                        style = style.bg(c);
                    }
                }
                "weight" if self.text_of(value) == "bold" => {
                    style = style.add_modifier(Modifier::BOLD)
                }
                "italic" if self.truthy(value) => style = style.add_modifier(Modifier::ITALIC),
                "underline" if self.truthy(value) => {
                    style = style.add_modifier(Modifier::UNDERLINED)
                }
                "dim" if self.truthy(value) => style = style.add_modifier(Modifier::DIM),
                _ => {}
            }
        }
        style
    }

    /// `"red"`/`"#ff8800"`/`"$theme.focus"` → a `Color`. The span-map
    /// and style-map formats hold colors as plain strings.
    fn color_str(&self, s: &str) -> Option<Color> {
        ansi_color(s)
            .or_else(|| forge_spec::Color::parse_hex(s).map(|c| Color::Rgb(c.r, c.g, c.b)))
            .or_else(|| self.theme.get(s).copied())
    }

    /// `style`-map keys (`color`, `background`, `weight`, `italic`,
    /// `underline`, `dim`, `reverse`, `blink`, `crossed`) read from a
    /// `Value::Map`'s entries → a `Style` patch.
    fn entries_style(&self, entries: &forge_spec::Entries) -> Style {
        let mut style = Style::default();
        for (k, v) in entries {
            match k.as_str() {
                "color" | "fg" => {
                    if let Some(c) = self.style_color(v) {
                        style = style.fg(c);
                    }
                }
                "background" | "bg" => {
                    if let Some(c) = self.style_color(v) {
                        style = style.bg(c);
                    }
                }
                "weight" if self.text_of(v) == "bold" => style = style.add_modifier(Modifier::BOLD),
                "italic" if self.truthy(v) => style = style.add_modifier(Modifier::ITALIC),
                "underline" if self.truthy(v) => style = style.add_modifier(Modifier::UNDERLINED),
                "dim" if self.truthy(v) => style = style.add_modifier(Modifier::DIM),
                "reverse" if self.truthy(v) => style = style.add_modifier(Modifier::REVERSED),
                "blink" if self.truthy(v) => style = style.add_modifier(Modifier::RAPID_BLINK),
                "crossed" if self.truthy(v) => style = style.add_modifier(Modifier::CROSSED_OUT),
                _ => {}
            }
        }
        style
    }

    /// The same style-map format on a bound JSON object.
    fn json_style(&self, m: &serde_json::Map<String, Json>) -> Style {
        let mut style = Style::default();
        for (k, v) in m {
            match k.as_str() {
                "color" | "fg" => {
                    if let Some(c) = v.as_str().and_then(|s| self.color_str(s)) {
                        style = style.fg(c);
                    }
                }
                "background" | "bg" => {
                    if let Some(c) = v.as_str().and_then(|s| self.color_str(s)) {
                        style = style.bg(c);
                    }
                }
                "weight" if v.as_str() == Some("bold") => {
                    style = style.add_modifier(Modifier::BOLD)
                }
                "italic" if json_truthy(v) => style = style.add_modifier(Modifier::ITALIC),
                "underline" if json_truthy(v) => style = style.add_modifier(Modifier::UNDERLINED),
                "dim" if json_truthy(v) => style = style.add_modifier(Modifier::DIM),
                "reverse" if json_truthy(v) => style = style.add_modifier(Modifier::REVERSED),
                "blink" if json_truthy(v) => style = style.add_modifier(Modifier::RAPID_BLINK),
                "crossed" if json_truthy(v) => style = style.add_modifier(Modifier::CROSSED_OUT),
                _ => {}
            }
        }
        style
    }

    /// A style-map prop (`Value::Map`, a color string, or a bound JSON
    /// object of the same) → a `Style` patch. `None` when absent.
    fn prop_style(&self, node: &Node, name: &str) -> Option<Style> {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::Map(entries)) => Some(self.entries_style(entries)),
            Some(Value::String(s)) | Some(Value::Enum(s)) => {
                self.color_str(s).map(|c| Style::default().fg(c))
            }
            Some(Value::Binding { path, .. }) => match self.lookup(path) {
                Some(Json::Object(m)) => Some(self.json_style(m)),
                Some(Json::String(s)) => self.color_str(s).map(|c| Style::default().fg(c)),
                _ => None,
            },
            _ => None,
        }
    }

    /// One styled-run spec → a `Span`. Maps take `{text, color,
    /// background, weight, italic, underline, dim, reverse, blink,
    /// crossed}` over `base`. Any other value becomes plain text.
    fn span_of(&self, v: &Value, base: Style) -> Option<Span<'static>> {
        match v {
            Value::Map(entries) => {
                let text = entries
                    .iter()
                    .find(|(k, _)| k == "text")
                    .map(|(_, v)| self.text_of(v))
                    .unwrap_or_default();
                Some(Span::styled(text, base.patch(self.entries_style(entries))))
            }
            other => {
                let t = self.text_of(other);
                if t.is_empty() {
                    None
                } else {
                    Some(Span::styled(t, base))
                }
            }
        }
    }

    /// The bound-JSON variant of `span_of` — objects use the same keys.
    fn span_json(&self, j: &Json, base: Style) -> Option<Span<'static>> {
        match j {
            Json::Object(m) => {
                let text = m.get("text").and_then(Json::as_str).unwrap_or_default();
                Some(Span::styled(
                    text.to_string(),
                    base.patch(self.json_style(m)),
                ))
            }
            Json::String(s) if !s.is_empty() => Some(Span::styled(s.clone(), base)),
            Json::Number(n) => Some(Span::styled(n.to_string(), base)),
            _ => None,
        }
    }

    /// One span onto the current line. Newlines in `text` split it into
    /// successive `Line`s so wrapped runs keep their style.
    fn push_span(
        lines: &mut Vec<Line<'static>>,
        cur: &mut Vec<Span<'static>>,
        text: &str,
        style: Style,
    ) {
        for (i, part) in text.split('\n').enumerate() {
            if i > 0 {
                lines.push(Line::from(std::mem::take(cur)));
            }
            if !part.is_empty() {
                cur.push(Span::styled(part.to_string(), style));
            }
        }
    }

    /// `spans:`-style props → `Line`s. A `list` holds span maps for one
    /// line. A nested list is a whole line of spans. A bound JSON array
    /// resolves the same way. Empty when the prop is absent.
    fn span_lines(&self, node: &Node, name: &str, base: Style) -> Vec<Line<'static>> {
        match node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v) {
            Some(Value::List(items)) => self.lines_from(items, base),
            Some(Value::Binding { path, .. }) => self
                .lookup(path)
                .and_then(Json::as_array)
                .map(|items| self.lines_from_json(items, base))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn lines_from(&self, items: &[Value], base: Style) -> Vec<Line<'static>> {
        let (mut lines, mut cur) = (Vec::new(), Vec::new());
        for v in items {
            if let Value::List(inner) = v {
                lines.push(Line::from(std::mem::take(&mut cur)));
                for s in inner.iter().filter_map(|v| self.span_of(v, base)) {
                    Self::push_span(&mut lines, &mut cur, &s.content, s.style);
                }
                lines.push(Line::from(std::mem::take(&mut cur)));
            } else if let Some(s) = self.span_of(v, base) {
                Self::push_span(&mut lines, &mut cur, &s.content, s.style);
            }
        }
        if !cur.is_empty() {
            lines.push(Line::from(cur));
        }
        lines
    }

    fn lines_from_json(&self, items: &[Json], base: Style) -> Vec<Line<'static>> {
        let (mut lines, mut cur) = (Vec::new(), Vec::new());
        for j in items {
            if let Json::Array(inner) = j {
                lines.push(Line::from(std::mem::take(&mut cur)));
                for s in inner.iter().filter_map(|j| self.span_json(j, base)) {
                    Self::push_span(&mut lines, &mut cur, &s.content, s.style);
                }
                lines.push(Line::from(std::mem::take(&mut cur)));
            } else if let Some(s) = self.span_json(j, base) {
                Self::push_span(&mut lines, &mut cur, &s.content, s.style);
            }
        }
        if !cur.is_empty() {
            lines.push(Line::from(cur));
        }
        lines
    }

    /// A scalar `Value` → `usize` — numbers, numeric strings and bound
    /// JSON numbers all resolve.
    fn usize_of(&self, v: &Value) -> Option<usize> {
        match v {
            Value::Number { value, .. } => Some(value.max(0.0) as usize),
            Value::String(s) | Value::Enum(s) => s.trim().parse().ok(),
            Value::Binding { path, .. } => self
                .lookup(path)
                .and_then(Json::as_f64)
                .map(|n| n.max(0.0) as usize),
            _ => None,
        }
    }

    /// `{row, col}`/`{y, x}`/`[r, c]` → a text cell position.
    fn pos_of(&self, v: &Value) -> Option<(usize, usize)> {
        match v {
            Value::Map(e) => Some((
                self.entry_usize(e, &["row", "y"])?,
                self.entry_usize(e, &["col", "x"])?,
            )),
            Value::List(l) => Some((self.usize_of(l.first()?)?, self.usize_of(l.get(1)?)?)),
            Value::Binding { path, .. } => self.pos_json(self.lookup(path)?),
            _ => None,
        }
    }

    fn entry_usize(&self, e: &forge_spec::Entries, names: &[&str]) -> Option<usize> {
        e.iter()
            .find(|(k, _)| names.contains(&k.as_str()))
            .and_then(|(_, v)| self.usize_of(v))
    }

    /// The bound-JSON variant of `pos_of` — objects or two-arrays.
    fn pos_json(&self, j: &Json) -> Option<(usize, usize)> {
        match j {
            Json::Object(m) => Some((
                m.get("row").or_else(|| m.get("y"))?.as_f64()?.max(0.0) as usize,
                m.get("col").or_else(|| m.get("x"))?.as_f64()?.max(0.0) as usize,
            )),
            Json::Array(a) => Some((
                a.first()?.as_f64()?.max(0.0) as usize,
                a.get(1)?.as_f64()?.max(0.0) as usize,
            )),
            _ => None,
        }
    }

    /// `cursor:` on `Buffer` — `(row, col, show)`. `show` defaults on.
    fn cursor_of(&self, v: &Value) -> Option<(usize, usize, bool)> {
        if let Value::Binding { path, .. } = v {
            let j = self.lookup(path)?;
            let (r, c) = self.pos_json(j)?;
            let show = match j {
                Json::Object(m) => m.get("show").map(json_truthy).unwrap_or(true),
                Json::Array(a) => a.get(2).map(json_truthy).unwrap_or(true),
                _ => true,
            };
            return Some((r, c, show));
        }
        let (r, c) = self.pos_of(v)?;
        let show = match v {
            Value::Map(e) => e
                .iter()
                .find(|(k, _)| k == "show")
                .map(|(_, v)| self.truthy(v))
                .unwrap_or(true),
            _ => true,
        };
        Some((r, c, show))
    }

    /// `selection:` on `Buffer` — `{start, end}` positions, normalized
    /// so the start sorts before the end.
    fn sel_of(&self, v: &Value) -> Option<((usize, usize), (usize, usize))> {
        let (a, b) = match v {
            Value::Map(e) => (
                e.iter()
                    .find(|(k, _)| k == "start")
                    .and_then(|(_, v)| self.pos_of(v))?,
                e.iter()
                    .find(|(k, _)| k == "end")
                    .and_then(|(_, v)| self.pos_of(v))?,
            ),
            Value::List(l) if l.len() >= 4 => (
                (self.usize_of(&l[0])?, self.usize_of(&l[1])?),
                (self.usize_of(&l[2])?, self.usize_of(&l[3])?),
            ),
            Value::Binding { path, .. } => self.sel_json(self.lookup(path)?)?,
            _ => return None,
        };
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    /// Bound `{start, end}` objects/arrays or a flat `[r1, c1, r2, c2]`.
    fn sel_json(&self, j: &Json) -> Option<((usize, usize), (usize, usize))> {
        let (a, b) = match j {
            Json::Object(m) => (
                self.pos_json(m.get("start")?)?,
                self.pos_json(m.get("end")?)?,
            ),
            Json::Array(a) if a.len() >= 4 => (
                (a[0].as_f64()? as usize, a[1].as_f64()? as usize),
                (a[2].as_f64()? as usize, a[3].as_f64()? as usize),
            ),
            _ => return None,
        };
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    /// One `markers` item `{line, char, color, kind, background}` →
    /// (line, glyph, cell style, line tint). `kind` presets the glyph
    /// and color for git-change and diagnostic marks.
    fn mark_of(&self, v: &Value) -> Option<(usize, char, Style, Option<Color>)> {
        let Value::Map(e) = v else { return None };
        let get = |n: &str| e.iter().find(|(k, _)| k == n).map(|(_, v)| v);
        let kind = get("kind").map(|v| self.text_of(v)).unwrap_or_default();
        let line = get("line").and_then(|v| self.usize_of(v))?;
        let ch = get("char")
            .and_then(|v| self.text_of(v).chars().next())
            .unwrap_or_else(|| Self::mark_glyph(&kind).0);
        let color = get("color")
            .and_then(|v| self.style_color(v))
            .unwrap_or_else(|| Self::mark_glyph(&kind).1);
        let bg = get("background").and_then(|v| self.style_color(v));
        Some((line, ch, Style::default().fg(color), bg))
    }

    /// The bound-JSON variant of `mark_of`.
    fn mark_json(&self, j: &Json) -> Option<(usize, char, Style, Option<Color>)> {
        let m = j.as_object()?;
        let kind = m.get("kind").and_then(Json::as_str).unwrap_or_default();
        let line = m.get("line")?.as_f64()?.max(0.0) as usize;
        let ch = m
            .get("char")
            .and_then(Json::as_str)
            .and_then(|s| s.chars().next())
            .unwrap_or_else(|| Self::mark_glyph(kind).0);
        let color = m
            .get("color")
            .and_then(Json::as_str)
            .and_then(|s| self.color_str(s))
            .unwrap_or_else(|| Self::mark_glyph(kind).1);
        let bg = m
            .get("background")
            .and_then(Json::as_str)
            .and_then(|s| self.color_str(s));
        Some((line, ch, Style::default().fg(color), bg))
    }

    /// Default glyph + color for a `markers` `kind` — git-change kinds
    /// first, diagnostic severities after.
    fn mark_glyph(kind: &str) -> (char, Color) {
        match kind {
            "added" => ('▌', Color::Green),
            "modified" => ('▌', Color::Blue),
            "removed" => ('▾', Color::Red),
            "error" => ('✗', Color::Red),
            "warning" => ('!', Color::Yellow),
            "info" => ('i', Color::Cyan),
            "hint" => ('?', Color::DarkGray),
            _ => ('•', Color::DarkGray),
        }
    }

    /// One `Buffer` `lines` item → a styled row. A string or span map
    /// is one row. A nested list is one row of several spans.
    fn buffer_row(&self, v: &Value, base: Style, tab: usize) -> Vec<(char, Style)> {
        match v {
            Value::List(inner) => inner
                .iter()
                .filter_map(|s| self.span_of(s, base))
                .flat_map(|s| Self::expand_text(&s.content, s.style, tab))
                .collect(),
            other => self
                .span_of(other, base)
                .map(|s| Self::expand_text(&s.content, s.style, tab))
                .unwrap_or_default(),
        }
    }

    /// The bound-JSON variant of `buffer_row`.
    fn buffer_row_json(&self, j: &Json, base: Style, tab: usize) -> Vec<(char, Style)> {
        match j {
            Json::Array(inner) => inner
                .iter()
                .filter_map(|s| self.span_json(s, base))
                .flat_map(|s| Self::expand_text(&s.content, s.style, tab))
                .collect(),
            other => self
                .span_json(other, base)
                .map(|s| Self::expand_text(&s.content, s.style, tab))
                .unwrap_or_default(),
        }
    }

    /// Text flattened to styled cells — tabs expand to the next stop.
    fn expand_text(text: &str, style: Style, tab: usize) -> Vec<(char, Style)> {
        let mut out: Vec<(char, Style)> = Vec::new();
        for c in text.chars() {
            if c == '\t' {
                let n = tab - out.len() % tab;
                out.extend(std::iter::repeat_n((' ', style), n));
            } else {
                out.push((c, style));
            }
        }
        out
    }

    /// `border-color` from `style:` — blocks apply it to `border_style`.
    fn border_color(&self, node: &Node) -> Option<Color> {
        node.style
            .iter()
            .find(|(k, _)| k == "border-color")
            .and_then(|(_, v)| self.style_color(v))
    }

    /// Mouse hit-test — `kind` is `down`, `up`, `scroll-up` or `scroll-down`.
    /// A click focuses the zone's widget. Bool zones toggle, select zones
    /// pick the clicked row and scroll moves the selection.
    pub fn on_mouse(&mut self, kind: &str, col: u16, row: u16) {
        let pos = Position::new(col, row);
        let Some(i) = self
            .focusables
            .iter()
            .position(|(_, _, _, r)| r.contains(pos))
        else {
            return;
        };
        self.focused = i;
        let (path, focus_kind, _, rect) = self.focusables[i].clone();
        match (focus_kind, kind) {
            (FocusKind::Action, "down") => {
                self.fire_focused("click");
            }
            (FocusKind::Bool, "down") => {
                let cur = self.lookup(&path).and_then(Json::as_bool).unwrap_or(false);
                self.write(&path, Json::Bool(!cur));
                self.fire_focused("change");
            }
            (FocusKind::Select, "down") => {
                let idx = row.saturating_sub(rect.y + 1);
                self.write(&path, Json::from(idx));
                self.fire_focused("select");
            }
            (FocusKind::Select, "scroll-up") | (FocusKind::Select, "scroll-down") => {
                let cur = self.lookup(&path).and_then(Json::as_u64).unwrap_or(0);
                let next = if kind == "scroll-up" {
                    cur.saturating_sub(1)
                } else {
                    cur + 1
                };
                self.write(&path, Json::from(next));
                self.fire_focused("select");
            }
            #[cfg(feature = "tui-tree-widget")]
            (FocusKind::Tree, "down") => {
                let selected = self.trees.get_mut(&path.to_string()).map(|state| {
                    state.click_at(pos);
                    state.selected().join("/")
                });
                if let Some(selected) = selected {
                    self.write(&path, Json::String(selected));
                }
                self.fire_focused("select");
            }
            #[cfg(feature = "tui-tree-widget")]
            (FocusKind::Tree, "scroll-up") => {
                self.tree_step("up");
            }
            #[cfg(feature = "tui-tree-widget")]
            (FocusKind::Tree, "scroll-down") => {
                self.tree_step("down");
            }
            (FocusKind::Scroll, "scroll-up") | (FocusKind::Scroll, "scroll-down") => {
                self.scroll_by(if kind == "scroll-up" { -1 } else { 1 });
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            (FocusKind::CodeEditor, "down") => {
                if let Some(ed) = self.editors.get_mut(&path.to_string()) {
                    // `cursor_from_mouse` maps the cell to a byte offset.
                    // `handle_mouse_down` sets the cursor and anchor.
                    if let Some(c) = ed.cursor_from_mouse(col, row, &rect) {
                        ed.handle_mouse_down(c);
                    }
                }
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            (FocusKind::CodeEditor, "scroll-up") | (FocusKind::CodeEditor, "scroll-down") => {
                if let Some(ed) = self.editors.get_mut(&path.to_string()) {
                    if kind == "scroll-up" {
                        ed.scroll_up();
                    } else {
                        ed.scroll_down(rect.height as usize);
                    }
                }
            }
            (FocusKind::Slider, "down") => {
                // A click maps its column to a value, snapped to `step`.
                if let Some(meta) = self
                    .sliders
                    .iter()
                    .find(|(p, _)| p == &path)
                    .map(|(_, m)| *m)
                {
                    let frac = col.saturating_sub(meta.x) as f64 / meta.width.max(1) as f64;
                    let raw = meta.min + frac.clamp(0.0, 1.0) * (meta.max - meta.min);
                    let snapped = (raw / meta.step).round() * meta.step;
                    self.write(&path, Json::from(snapped.clamp(meta.min, meta.max)));
                    self.fire_focused("change");
                }
            }
            (FocusKind::Slider, "scroll-up") => {
                self.slider_step(1.0);
                self.fire_focused("change");
            }
            (FocusKind::Slider, "scroll-down") => {
                self.slider_step(-1.0);
                self.fire_focused("change");
            }
            (FocusKind::Scroll, "down") => {
                // On a track (Scrollbar) a click jumps the thumb to the
                // clicked fraction. On a Log `down` only takes focus.
                if let Some(meta) = self
                    .scroll_meta
                    .iter()
                    .find(|(p, _)| p == &path)
                    .map(|(_, m)| *m)
                    && meta.track
                {
                    let frac = if meta.horizontal {
                        col.saturating_sub(rect.x) as f64
                            / rect.width.saturating_sub(1).max(1) as f64
                    } else {
                        row.saturating_sub(rect.y) as f64
                            / rect.height.saturating_sub(1).max(1) as f64
                    };
                    let pos = (frac.clamp(0.0, 1.0) * meta.max as f64).round() as u64;
                    self.write(&path, Json::from(pos));
                    self.fire_focused("change");
                }
            }
            _ => {}
        }
    }

    /// Moves the focused scroll binding by `delta`, clamped to its `max`.
    fn scroll_by(&mut self, delta: i64) {
        if let Some((path, FocusKind::Scroll, _, _)) = self.focusables.get(self.focused).cloned() {
            let cur = self.lookup(&path).and_then(Json::as_u64).unwrap_or(0);
            let max = self
                .scroll_meta
                .iter()
                .find(|(p, _)| p == &path)
                .map(|(_, m)| m.max)
                .unwrap_or(u64::MAX);
            let next = if delta < 0 {
                cur.saturating_sub(delta.unsigned_abs())
            } else {
                cur.saturating_add(delta as u64).min(max)
            };
            self.write(&path, Json::from(next));
            self.fire_focused("change");
        }
    }

    /// Sets the focused scroll binding to an absolute offset.
    fn scroll_to(&mut self, pos: u64) {
        if let Some((path, FocusKind::Scroll, _, _)) = self.focusables.get(self.focused).cloned() {
            self.write(&path, Json::from(pos));
            self.fire_focused("change");
        }
    }

    /// Moves the focused slider by `dir` × `step`, clamped to its range.
    fn slider_step(&mut self, dir: f64) {
        if let Some((path, FocusKind::Slider, _, _)) = self.focusables.get(self.focused).cloned() {
            let meta = self
                .sliders
                .iter()
                .find(|(p, _)| p == &path)
                .map(|(_, m)| *m)
                .unwrap_or(SliderMeta {
                    min: 0.0,
                    max: 100.0,
                    step: 1.0,
                    x: 0,
                    width: 1,
                });
            let cur = self
                .lookup(&path)
                .and_then(Json::as_f64)
                .unwrap_or(meta.min);
            self.write(
                &path,
                Json::from((cur + dir * meta.step).clamp(meta.min, meta.max)),
            );
        }
    }

    /// Writes the dialog's highlighted button (`"yes"`/`"no"`) to the
    /// `choice` binding, then fires `choose`.
    fn dialog_choose(&mut self) {
        if let Some((path, _, _, _)) = self.focusables.get(self.focused).cloned() {
            let yes = self
                .dialog_sel
                .get(&path.to_string())
                .copied()
                .unwrap_or(true);
            self.write(
                &path,
                Json::String(if yes { "yes" } else { "no" }.to_owned()),
            );
        }
        self.fire_focused("choose");
    }

    /// The deepest node under a cell — the smallest containing zone wins,
    /// so a drop targets the inner widget, not its frame.
    fn zone_at(&self, col: u16, row: u16) -> Option<(String, Rect)> {
        let pos = Position::new(col, row);
        self.zones
            .iter()
            .filter(|(_, r)| r.contains(pos))
            .min_by_key(|(_, r)| r.area())
            .map(|(p, r)| (p.clone(), *r))
    }

    /// The doc path of the deepest node under a cell — the drag source
    /// the sender reports on `down` (#156).
    pub fn zone_path_at(&self, col: u16, row: u16) -> Option<String> {
        self.zone_at(col, row).map(|(p, _)| p)
    }

    /// A streamed `drop-hover` — marks the zone the next frame highlights
    /// and returns its doc path for the sender to echo.
    pub fn drop_hover(&mut self, col: u16, row: u16) -> Option<String> {
        let found = self.zone_at(col, row);
        self.drop_target = found.clone();
        found.map(|(p, _)| p)
    }

    /// A streamed `drop` — resolves the target cell to a doc path and
    /// clears the highlight. `None` means the drop missed every zone.
    pub fn drop_at(&mut self, col: u16, row: u16) -> Option<String> {
        let found = self.zone_at(col, row).map(|(p, _)| p);
        self.drop_target = None;
        found
    }

    // ── rendering ────────────────────────────────────────────────────────────

    /// Draws the document into `frame` — called by the host's event loop.
    pub fn render(&mut self, frame: &mut Frame) {
        self.focusables.clear();
        self.scroll_meta.clear();
        self.sliders.clear();
        self.zones.clear();
        self.rendered_nodes.clear();
        let area = frame.area();
        if let Some(doc) = self.doc.clone() {
            let roots = self.expand(&doc.root);
            // A root control can expand to several nodes — each needs its own
            // path or `fire` resolves them all to the first record.
            for (i, node) in roots.iter().enumerate() {
                let path = if roots.len() == 1 {
                    "0".to_owned()
                } else {
                    format!("0.{i}")
                };
                self.render_node(node, &path, area, frame);
            }
        } else if let Some(text) = self.empty_text.clone() {
            frame.render_widget(
                Paragraph::new(text)
                    .style(Style::default().fg(Color::DarkGray))
                    .wrap(Wrap { trim: true }),
                area,
            );
        }
        // The sender's drop hover — an accent frame over the target zone,
        // the TUI twin of the gpui canvas's accent outline.
        if let Some((_, r)) = self.drop_target {
            frame.render_widget(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Yellow)),
                r,
            );
        }
        // `document.selected` — the designer's selected node gets the same
        // treatment, only where a canvas flagged `dnd` (#156).
        if self.dnd
            && let Ok(path) = forge_spec::value::parse_path("document.selected")
            && let Some(selected) = self.lookup(&path).and_then(Json::as_str)
            && let Some((_, r)) = self.zones.iter().find(|(p, _)| p == selected)
        {
            frame.render_widget(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan)),
                *r,
            );
        }
    }

    fn render_node(&mut self, node: &Node, path: &str, area: Rect, frame: &mut Frame) {
        // Map doc path → drawn rect so the sender resolves pointer cells
        // to drop targets and drag sources.
        self.zones.push((path.to_owned(), area));
        let token = self.prop_text(node, "token");
        self.rendered_nodes.push((
            path.to_owned(),
            crate::rendered::RenderedNode::of(
                node,
                token,
                path.split('.').map(str::to_owned).collect(),
            ),
        ));
        if node.element.namespace.as_deref() == Some("forge") {
            if node.element.name == "Preview" {
                let id = self.prop_text(node, "id");
                let id = if id.is_empty() {
                    "preview".to_owned()
                } else {
                    id
                };
                if let Some(view) = self.previews.get_mut(&id) {
                    let doc = view.doc.clone();
                    if let Some(doc) = doc {
                        for node in view.expand(&doc.root) {
                            view.render_node(&node, "0", area, frame);
                        }
                    }
                }
            }
            return;
        }
        if let Some(ns) = node.element.namespace.as_deref() {
            if let Some(lib) = self.libraries.iter().find(|l| l.alias() == ns).cloned()
                && lib.render(node, area, self, frame)
            {
                return;
            }
            // No library claimed `ns.Name` — the placeholder keeps the gap
            // visible instead of dropping it.
            frame.render_widget(
                Paragraph::new(format!("{ns}.{} — no ratatui library", node.element.name))
                    .style(Style::default().fg(Color::DarkGray))
                    .block(Block::default().borders(Borders::ALL)),
                area,
            );
            return;
        }
        // `cursor: $path` — the doc places the frame cursor through a
        // bound `{x, y, show}` object (element-relative cells). The last
        // bound node wins. `show: false` keeps the cursor hidden.
        if let Some(Value::Binding { path: cp, .. }) = node
            .props
            .iter()
            .find(|(k, _)| k == "cursor")
            .map(|(_, v)| v)
            && Self::is_bound(cp)
            && let Some(j) = self.lookup(cp).cloned()
        {
            let (mut cx, mut cy, mut show) = (0u64, 0u64, true);
            match &j {
                Json::Object(m) => {
                    cx = m.get("x").and_then(Json::as_u64).unwrap_or(0);
                    cy = m.get("y").and_then(Json::as_u64).unwrap_or(0);
                    show = m.get("show").map(json_truthy).unwrap_or(true);
                }
                Json::Array(a) => {
                    cx = a.first().and_then(Json::as_u64).unwrap_or(0);
                    cy = a.get(1).and_then(Json::as_u64).unwrap_or(0);
                    show = a.get(2).map(json_truthy).unwrap_or(true);
                }
                _ => {}
            }
            if show {
                frame.set_cursor_position(Position::new(
                    area.x.saturating_add(cx.min(u16::MAX as u64) as u16),
                    area.y.saturating_add(cy.min(u16::MAX as u64) as u16),
                ));
            }
        }
        match node.element.name.as_str() {
            "VStack" => self.render_children(node, path, area, frame, Direction::Vertical),
            "HStack" => self.render_children(node, path, area, frame, Direction::Horizontal),
            "Block" | "Paper" | "Card" => {
                let title = self.prop_text(node, "title");
                // `border-type` picks the border glyph set — `plain`/
                // `square` is the square look acpilot's sidebar uses.
                // Rounded stays the default.
                let btype = match self.prop_text(node, "border-type").as_str() {
                    "plain" | "square" => BorderType::Plain,
                    "thick" => BorderType::Thick,
                    "double" => BorderType::Double,
                    "quadrant-inside" => BorderType::QuadrantInside,
                    "quadrant-outside" => BorderType::QuadrantOutside,
                    _ => BorderType::Rounded,
                };
                // `borders: false` hides the frame — the bool prop was
                // cataloged already but never read.
                let sides = if self.boolean(node, "borders", true) {
                    Borders::ALL
                } else {
                    Borders::NONE
                };
                let mut block = Block::default().borders(sides).border_type(btype);
                if let Some(c) = self.border_color(node) {
                    block = block.border_style(c);
                }
                // `title-spans:` wins over `title` — the span-map format
                // styles each run. `title-style` styles a plain title.
                let title_spans = self.span_lines(node, "title-spans", Style::default());
                if let Some(line) = title_spans.into_iter().next() {
                    block = block.title(line);
                } else if !title.is_empty() {
                    block = block.title(match self.prop_style(node, "title-style") {
                        Some(s) => Line::from(Span::styled(title, s)),
                        None => Line::from(title),
                    });
                }
                let inner = block.inner(area);
                frame.render_widget(block, area);
                if node.children.is_empty() {
                    let text = self.node_text(node);
                    if !text.is_empty() {
                        frame.render_widget(
                            Paragraph::new(text).style(self.node_style(node)),
                            inner,
                        );
                    }
                } else {
                    self.render_children(node, path, inner, frame, Direction::Vertical);
                }
            }
            "Text" | "Title" => {
                let mut style = Style::default().patch(self.node_style(node));
                if node.element.name == "Title" {
                    style = style.add_modifier(Modifier::BOLD);
                }
                // `spans:` — a list of `{text, color, ...}` maps or a
                // bound JSON array — styles each run. Newlines split
                // lines. A nested list is a whole line of spans.
                let spans = self.span_lines(node, "spans", style);
                let mut p = if spans.is_empty() {
                    Paragraph::new(Line::from(Span::styled(self.node_text(node), style)))
                } else {
                    Paragraph::new(spans.clone()).style(style)
                };
                // `trim: false` keeps leading whitespace on wrapped
                // lines — code-adjacent text needs it.
                if self.prop_text(node, "wrap") != "false" {
                    p = p.wrap(Wrap {
                        trim: self.prop_text(node, "trim") != "false",
                    });
                }
                // `offset` — first drawn row. Bound, it takes focus for
                // arrow/PageUp/PageDown scroll like `Log`.
                let off = self.num(node, "offset", 0.0).max(0.0) as u16;
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    let total = if spans.is_empty() {
                        self.node_text(node).lines().count()
                    } else {
                        spans.len()
                    };
                    let last = total.saturating_sub(area.height as usize);
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: last as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                if off > 0 {
                    p = p.scroll((off, 0));
                }
                frame.render_widget(p, area);
            }
            "Divider" => {
                frame.render_widget(
                    Block::default().borders(Borders::TOP),
                    Rect { height: 1, ..area },
                );
            }
            "Clear" => {
                frame.render_widget(Clear, area);
            }
            "Button" => {
                // Buttons take focus by doc path — `on click:` fires on
                // Enter/Space or a cell click, like the gpui twin.
                let node_path = Path(
                    path.split('.')
                        .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                        .collect(),
                );
                let calls = self.calls_for(node);
                self.focusables
                    .push((node_path.clone(), FocusKind::Action, calls, area));
                let focused = self.is_focused(&node_path);
                let label = format!("[ {} ]", self.node_text(node));
                let mut style = Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
                    .patch(self.node_style(node));
                if focused {
                    style = style.fg(Color::Black).bg(Color::Cyan);
                }
                frame.render_widget(Paragraph::new(label).style(style), area);
            }
            "List" | "Select" | "Tabs" | "Menu" => {
                let binding = Self::binding_of(node, "selected");
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Select, calls, area));
                }
                let focused = binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false);
                if node.element.name == "Tabs" {
                    let titles: Vec<Line> = if node.children.is_empty() {
                        self.prop_text(node, "titles")
                            .lines()
                            .map(|l| Line::from(l.to_string()))
                            .collect()
                    } else {
                        self.expand_kids(&node.children)
                            .iter()
                            .map(|c| Line::from(self.node_text(c)))
                            .collect()
                    };
                    let selected = self.num(node, "selected", 0.0) as usize;
                    let mut tabs = Tabs::new(titles)
                        .select(selected)
                        .block(Block::default().borders(Borders::ALL));
                    if focused {
                        tabs = tabs.highlight_style(
                            Style::default()
                                .fg(Color::Cyan)
                                .add_modifier(Modifier::BOLD),
                        );
                    }
                    frame.render_widget(tabs, area);
                } else {
                    // `items` — plain text lines, a `list` of span maps
                    // (one styled row each), or a bound JSON array of
                    // strings/span objects. Children still give rows.
                    let items: Vec<ListItem> = if node.children.is_empty() {
                        let rows = self.span_lines(node, "items", Style::default());
                        if rows.is_empty() {
                            self.prop_text(node, "items")
                                .lines()
                                .map(|l| ListItem::new(l.to_string()))
                                .collect()
                        } else {
                            rows.into_iter().map(ListItem::new).collect()
                        }
                    } else {
                        self.expand_kids(&node.children)
                            .iter()
                            .map(|c| ListItem::new(self.node_text(c)))
                            .collect()
                    };
                    let rows = items.len();
                    let title = self.prop_text(node, "title");
                    let mut list =
                        List::new(items).block(Block::default().borders(Borders::ALL).title(title));
                    if matches!(node.element.name.as_str(), "Select" | "Menu") {
                        list = list.highlight_symbol("> ");
                    }
                    // `selected-style` — a style map for the highlighted
                    // row. The bold-cyan default applies while focused.
                    let sel_style = self.prop_style(node, "selected-style");
                    if focused || sel_style.is_some() {
                        list = list.highlight_style(sel_style.unwrap_or_else(|| {
                            Style::default()
                                .fg(Color::Cyan)
                                .add_modifier(Modifier::BOLD)
                        }));
                    }
                    list = list.style(self.node_style(node));
                    // `selected`/`offset` bound → a `ListState` draws the
                    // selection and holds the scroll offset. `offset`
                    // adds a scroll focus slot like `Log`.
                    let has_sel = node.props.iter().any(|(k, _)| k == "selected");
                    let off_bound = Self::binding_of(node, "offset");
                    if has_sel || off_bound.is_some() {
                        let mut state = ListState::default()
                            .with_offset(self.num(node, "offset", 0.0).max(0.0) as usize);
                        if has_sel {
                            state =
                                state.with_selected(Some(self.num(node, "selected", 0.0) as usize));
                        }
                        if let Some(path) = off_bound {
                            let calls = self.calls_for(node);
                            self.focusables
                                .push((path.clone(), FocusKind::Scroll, calls, area));
                            let inner = area.height.saturating_sub(2) as usize;
                            self.scroll_meta.push((
                                path,
                                ScrollMeta {
                                    max: rows.saturating_sub(inner) as u64,
                                    horizontal: false,
                                    track: false,
                                },
                            ));
                        }
                        frame.render_stateful_widget(list, area, &mut state);
                    } else {
                        frame.render_widget(list, area);
                    }
                }
            }
            "Gauge" | "Progress" => {
                let value = self.num(node, "value", 0.0).clamp(0.0, 100.0);
                let label = self.prop_text(node, "label");
                frame.render_widget(
                    Gauge::default()
                        .block({
                            let mut b = Block::default().borders(Borders::ALL);
                            if let Some(c) = self.border_color(node) {
                                b = b.border_style(c);
                            }
                            b
                        })
                        .gauge_style(
                            Style::default()
                                .fg(Color::Green)
                                .patch(self.node_style(node)),
                        )
                        .label(if label.is_empty() {
                            format!("{value:.0}%")
                        } else {
                            label
                        })
                        .percent(value as u16),
                    Rect {
                        height: 3.min(area.height),
                        ..area
                    },
                );
            }
            #[cfg(feature = "tui-input")]
            "Input" | "TextInput" => {
                // tui-input — a single-line editor with readline keys:
                // word jumps, kills and yanks. `value` binds the text,
                // `placeholder` greys a hint while empty, `label` titles
                // the block. A focused input draws its live edit state —
                // the window after `visual_scroll` plus a block cursor.
                let label = self.prop_text(node, "label");
                let placeholder = self.prop_text(node, "placeholder");
                let binding = Self::binding_of(node, "value");
                let drawn = Rect {
                    height: 3.min(area.height),
                    ..area
                };
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Input, calls, drawn));
                }
                let focused = binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false);
                let inner = drawn.width.saturating_sub(2) as usize;
                let mut line = Line::default();
                if focused && let Some(path) = &binding {
                    let k = path.to_string();
                    if !self.inputs.contains_key(&k) {
                        let cur = self.json_text(path);
                        self.inputs.insert(k.clone(), tui_input::Input::new(cur));
                    }
                    let input = &self.inputs[&k];
                    let chars: Vec<char> = input.value().chars().collect();
                    let scroll = input.visual_scroll(inner).min(chars.len());
                    let cur = input.visual_cursor().clamp(scroll, chars.len());
                    let end = (scroll + inner).min(chars.len());
                    let mut push = |s: String, st: Style| {
                        line.spans.push(Span::styled(s, st));
                    };
                    push(
                        chars[scroll.min(cur)..cur].iter().collect(),
                        Style::default(),
                    );
                    if cur < end {
                        push(
                            chars[cur].to_string(),
                            Style::default().add_modifier(Modifier::REVERSED),
                        );
                        push(chars[cur + 1..end].iter().collect(), Style::default());
                    } else {
                        push(
                            " ".to_string(),
                            Style::default().add_modifier(Modifier::REVERSED),
                        );
                    }
                } else {
                    let value = self.prop_text(node, "value");
                    let empty = value.is_empty();
                    let text = if empty { placeholder } else { value };
                    line.spans.push(Span::styled(
                        if text.is_empty() {
                            " ".to_string()
                        } else {
                            text
                        },
                        if empty {
                            Style::default().fg(Color::DarkGray)
                        } else {
                            Style::default()
                        },
                    ));
                }
                let mut block = Block::default().borders(Borders::ALL);
                if !label.is_empty() {
                    block = block.title(label);
                }
                if let Some(c) = self.border_color(node) {
                    block = block.border_style(c);
                }
                if focused {
                    block = block
                        .border_style(Style::default().fg(Color::Cyan))
                        .title("▸ edit");
                }
                frame.render_widget(
                    Paragraph::new(line)
                        .block(block)
                        .style(self.node_style(node)),
                    drawn,
                );
            }
            #[cfg(feature = "ratatui-textarea")]
            "TextArea" => {
                // ratatui-textarea — a multi-line editor with a real
                // cursor. `value` binds the text. Keys edit it while the
                // widget holds focus. `title` names the block, `numbers`
                // draws a line-number gutter, `placeholder` displays hint
                // text on an empty buffer.
                let value = self.prop_text(node, "value");
                let binding = Self::binding_of(node, "value");
                let title = self.prop_text(node, "title");
                let numbers = self.prop_text(node, "numbers") == "true";
                let ph = self.prop_text(node, "placeholder");
                let border = self.border_color(node);
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::TextArea, calls, area));
                }
                let focused = binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false);
                let key = binding
                    .as_ref()
                    .map(|p| p.to_string())
                    .unwrap_or_else(|| path.to_string());
                let ta = self
                    .textareas
                    .entry(key)
                    .or_insert_with(|| TuiTextArea::new(value.lines().map(String::from).collect()));
                // External writes resync — edits through `textarea_key`
                // already match the bound text.
                if binding.is_some() && ta.lines().join("\n") != value {
                    *ta = TuiTextArea::new(value.lines().map(String::from).collect());
                }
                let mut block = Block::default().borders(Borders::ALL);
                if !title.is_empty() {
                    block = block.title(title);
                }
                if let Some(c) = border {
                    block = block.border_style(c);
                }
                if focused {
                    block = block
                        .border_style(Style::default().fg(Color::Cyan))
                        .title("▸ edit");
                }
                ta.set_block(block);
                if numbers {
                    ta.set_line_number_style(Style::default().fg(Color::DarkGray));
                }
                if !ph.is_empty() {
                    ta.set_placeholder_text(ph.as_str());
                }
                frame.render_widget(&*ta, area);
            }
            "Checkbox" | "Switch" => {
                let binding = Self::binding_of(node, "checked");
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Bool, calls, area));
                }
                let focused = binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false);
                let checked = match node.props.iter().find(|(k, _)| k == "checked") {
                    Some((_, Value::Bool(b))) => *b,
                    Some((_, Value::Binding { path, .. })) => {
                        self.lookup(path).and_then(Json::as_bool).unwrap_or(false)
                    }
                    _ => false,
                };
                let label = self.node_text(node);
                let mut p =
                    Paragraph::new(format!("{} {label}", if checked { "[x]" } else { "[ ]" }))
                        .style(self.node_style(node));
                if focused {
                    p = p.style(
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    );
                }
                frame.render_widget(p, area);
            }
            "Table" => {
                let title = self.prop_text(node, "title");
                let cell = |s: &str| ratatui::widgets::Cell::from(s.trim().to_string());
                let header = self
                    .prop_text(node, "header")
                    .split('|')
                    .map(cell)
                    .collect::<Vec<_>>();
                let rows: Vec<ratatui::widgets::Row> = self
                    .prop_text(node, "rows")
                    .lines()
                    .map(|line| {
                        ratatui::widgets::Row::new(line.split('|').map(cell).collect::<Vec<_>>())
                    })
                    .collect();
                let widths = vec![Constraint::Fill(1); header.len().max(1)];
                frame.render_widget(
                    ratatui::widgets::Table::new(rows, widths)
                        .header(
                            ratatui::widgets::Row::new(header)
                                .style(Style::default().add_modifier(Modifier::BOLD)),
                        )
                        .block(Block::default().borders(Borders::ALL).title(title)),
                    area,
                );
            }
            "Sparkline" => {
                let values: Vec<u64> = self
                    .floats(node, "data")
                    .iter()
                    .map(|v| v.max(0.0) as u64)
                    .collect();
                let mut spark = Sparkline::default().data(&values).style(
                    Style::default()
                        .fg(Color::Yellow)
                        .patch(self.node_style(node)),
                );
                let max = self.num(node, "max", 0.0);
                if max > 0.0 {
                    spark = spark.max(max as u64);
                }
                frame.render_widget(spark, area);
            }
            "BarChart" => {
                let data = self.floats(node, "data");
                let declared = self.prop_text(node, "labels");
                let labels: Vec<String> = if declared.is_empty() {
                    (0..data.len()).map(|i| i.to_string()).collect()
                } else {
                    declared.lines().map(|l| l.to_string()).collect()
                };
                let entries: Vec<(&str, u64)> = data
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        (
                            labels.get(i).map(String::as_str).unwrap_or(""),
                            v.max(0.0) as u64,
                        )
                    })
                    .collect();
                let mut chart = BarChart::default().data(&entries).bar_style(
                    Style::default()
                        .fg(Color::Green)
                        .patch(self.node_style(node)),
                );
                let width = self.num(node, "bar_width", 0.0);
                if width > 0.0 {
                    chart = chart.bar_width(width as u16);
                }
                let max = self.num(node, "max", 0.0);
                if max > 0.0 {
                    chart = chart.max(max as u64);
                }
                frame.render_widget(chart, area);
            }
            "Chart" => {
                let data = self.floats(node, "data");
                let points: Vec<(f64, f64)> = data
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i as f64, *v))
                    .collect();
                let (mut y_lo, mut y_hi) = data
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                        (lo.min(*v), hi.max(*v))
                    });
                if y_lo >= y_hi {
                    (y_lo, y_hi) = (0.0, 1.0);
                }
                let x_hi = data.len().saturating_sub(1).max(1) as f64;
                let name = self.prop_text(node, "name");
                let mut ds = Dataset::default()
                    .marker(symbols::Marker::Braille)
                    .graph_type(GraphType::Line)
                    .style(
                        Style::default()
                            .fg(Color::Cyan)
                            .patch(self.node_style(node)),
                    )
                    .data(&points);
                if !name.is_empty() {
                    ds = ds.name(name);
                }
                frame.render_widget(
                    Chart::new(vec![ds])
                        .x_axis(
                            Axis::default().bounds([
                                self.num(node, "x_min", 0.0),
                                self.num(node, "x_max", x_hi),
                            ]),
                        )
                        .y_axis(Axis::default().bounds([
                            self.num(node, "y_min", y_lo),
                            self.num(node, "y_max", y_hi),
                        ])),
                    area,
                );
            }
            #[cfg(feature = "time")]
            "Calendar" => {
                let declared = self.prop_text(node, "date");
                let date = parse_date(&declared).unwrap_or_else(|| {
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        time::OffsetDateTime::now_utc().date()
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        // `SystemTime::now` has no wasm32 impl — pin a
                        // fixed month rather than panic.
                        time::Date::from_calendar_date(2025, time::Month::January, 1)
                            .expect("fixed date")
                    }
                });
                // Highlight the rendered month, not today — deterministic on
                // every host, and `CalendarEventStore::today` calls
                // `SystemTime::now`, which panics on wasm32.
                let mut events = CalendarEventStore::default();
                events.add(
                    date,
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                );
                let header = Style::default().add_modifier(Modifier::BOLD);
                frame.render_widget(
                    Monthly::new(date, events)
                        .show_month_header(header)
                        .show_weekdays_header(header)
                        .block(Block::default().borders(Borders::ALL)),
                    area,
                );
            }
            "Canvas" => {
                let map = self.boolean(node, "map", true);
                frame.render_widget(
                    Canvas::default()
                        .x_bounds([
                            self.num(node, "x_min", -180.0),
                            self.num(node, "x_max", 180.0),
                        ])
                        .y_bounds([
                            self.num(node, "y_min", -90.0),
                            self.num(node, "y_max", 90.0),
                        ])
                        .paint(move |ctx| {
                            if map {
                                ctx.draw(&Map {
                                    resolution: MapResolution::High,
                                    color: Color::White,
                                });
                            }
                        }),
                    area,
                );
            }
            "LineGauge" => {
                let value = self.num(node, "value", 0.0).clamp(0.0, 100.0);
                let label = self.prop_text(node, "label");
                let set = match self.prop_text(node, "set").as_str() {
                    "thick" => symbols::line::THICK,
                    "double" => symbols::line::DOUBLE,
                    _ => symbols::line::NORMAL,
                };
                frame.render_widget(
                    LineGauge::default()
                        .block({
                            let mut b = Block::default().borders(Borders::ALL);
                            if let Some(c) = self.border_color(node) {
                                b = b.border_style(c);
                            }
                            b
                        })
                        .filled_symbol(set.horizontal)
                        .unfilled_symbol(set.horizontal)
                        .filled_style(
                            Style::default()
                                .fg(Color::Green)
                                .patch(self.node_style(node)),
                        )
                        .label(if label.is_empty() {
                            format!("{value:.0}%")
                        } else {
                            label
                        })
                        .ratio(value / 100.0),
                    area,
                );
            }
            "Scrollbar" => {
                let orient = match self.prop_text(node, "orientation").as_str() {
                    "horizontal" => ScrollbarOrientation::HorizontalBottom,
                    _ => ScrollbarOrientation::VerticalRight,
                };
                let content = self.num(node, "content_length", 10.0).max(1.0) as usize;
                let pos = self.num(node, "position", 0.0).max(0.0) as usize;
                // A bound `position` makes the track interactive — the wheel
                // steps it, a track click jumps to the clicked fraction.
                if let Some(path) = Self::binding_of(node, "position") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: content.saturating_sub(1) as u64,
                            horizontal: matches!(orient, ScrollbarOrientation::HorizontalBottom),
                            track: true,
                        },
                    ));
                }
                let mut state = ScrollbarState::new(content).position(pos);
                frame.render_stateful_widget(Scrollbar::new(orient), area, &mut state);
            }
            "Log" => {
                // A scrollable text view — `offset` is the first drawn row,
                // `wrap` reflows instead of clipping. For log tails and
                // console panes where `Text` would clip. A bound `offset`
                // scrolls on the wheel and arrow keys.
                let text = self.node_text(node);
                let off = self.num(node, "offset", 0.0).max(0.0) as u16;
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    let last = text.lines().count().saturating_sub(area.height as usize);
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: last as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                let mut p = Paragraph::new(text)
                    .scroll((off, 0))
                    .style(self.node_style(node));
                if self.prop_text(node, "wrap") != "false" {
                    p = p.wrap(Wrap { trim: false });
                }
                frame.render_widget(p, area);
            }
            "Spacer" => {
                // Empty area — the `size` prop feeds `child_constraint`,
                // nothing paints.
            }
            "Fill" => {
                // One glyph across the whole rect — backgrounds and
                // separator runs without a hand-rolled loop.
                let symbol = self.prop_text(node, "symbol");
                frame.render_widget(
                    Fill::new(if symbol.is_empty() {
                        " "
                    } else {
                        symbol.as_str()
                    })
                    .style(self.node_style(node)),
                    area,
                );
            }
            "Mascot" => {
                frame.render_widget(RatatuiMascot::new(), area);
            }
            "Logo" => {
                let logo = if self.prop_text(node, "size") == "tiny" {
                    RatatuiLogo::tiny()
                } else {
                    RatatuiLogo::small()
                };
                frame.render_widget(logo, area);
            }
            #[cfg(feature = "tui-tree-widget")]
            "Tree" => {
                // `items` indents text (two spaces or a tab per depth).
                // `TreeItem` children build the same structure in the doc.
                // A bound `selected` — the slash-joined identifier list —
                // makes arrows, wheel and clicks interactive.
                let title = self.prop_text(node, "title");
                let (items, opens) = self.tree_items(node);
                let binding = Self::binding_of(node, "selected");
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Tree, calls, area));
                }
                let focused = binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false);
                let expanded = self.prop_text(node, "expanded") != "false";
                let selected: Vec<String> = binding
                    .as_ref()
                    .and_then(|p| self.lookup(p))
                    .and_then(Json::as_str)
                    .map(|s| s.split('/').map(str::to_owned).collect())
                    .unwrap_or_default();
                match TuiTree::new(&items) {
                    Ok(tree) => {
                        let state = match binding.as_ref().map(|p| p.to_string()) {
                            Some(k) => match self.trees.entry(k) {
                                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                                std::collections::hash_map::Entry::Vacant(e) => {
                                    let s = e.insert(TreeState::default());
                                    if expanded {
                                        for p in &opens {
                                            s.open(p.clone());
                                        }
                                    }
                                    s
                                }
                            },
                            None => {
                                // Unbound trees hold no state — render a
                                // throwaway all-open one.
                                let mut s = TreeState::default();
                                if expanded {
                                    for p in &opens {
                                        s.open(p.clone());
                                    }
                                }
                                if !selected.is_empty() {
                                    s.select(selected);
                                }
                                let t = tree
                                    .block(Block::default().borders(Borders::ALL).title(title))
                                    .highlight_symbol("> ");
                                frame.render_stateful_widget(t, area, &mut s);
                                return;
                            }
                        };
                        if !selected.is_empty() {
                            state.select(selected);
                        }
                        let mut t = tree
                            .block(Block::default().borders(Borders::ALL).title(title))
                            .highlight_symbol("> ");
                        if focused {
                            t = t.highlight_style(
                                Style::default()
                                    .fg(Color::Cyan)
                                    .add_modifier(Modifier::BOLD),
                            );
                        }
                        frame.render_stateful_widget(t, area, state);
                    }
                    Err(e) => {
                        frame.render_widget(
                            Paragraph::new(format!("Tree: {e}"))
                                .style(Style::default().fg(Color::DarkGray)),
                            area,
                        );
                    }
                }
            }
            #[cfg(feature = "tui-tree-widget")]
            "TreeItem" => {
                // Alone it is just its label line — the `Tree` arm consumes
                // the structured form.
                frame.render_widget(Paragraph::new(self.node_text(node)), area);
            }
            #[cfg(feature = "throbber-widgets-tui")]
            "Spinner" => {
                // throbber-widgets-tui — `kind` picks the symbol set,
                // `step` is the frame step (bind it and tick to animate —
                // 0 or absent picks a random frame each draw).
                let set = match self.prop_text(node, "kind").as_str() {
                    "ascii" => throbber::ASCII,
                    "box-drawing" => throbber::BOX_DRAWING,
                    "arrow" => throbber::ARROW,
                    "double-arrow" => throbber::DOUBLE_ARROW,
                    "vertical-block" => throbber::VERTICAL_BLOCK,
                    "horizontal-block" => throbber::HORIZONTAL_BLOCK,
                    "quadrant-block" => throbber::QUADRANT_BLOCK,
                    "quadrant-block-crack" => throbber::QUADRANT_BLOCK_CRACK,
                    "white-square" => throbber::WHITE_SQUARE,
                    "white-circle" => throbber::WHITE_CIRCLE,
                    "black-circle" => throbber::BLACK_CIRCLE,
                    "clock" => throbber::CLOCK,
                    "braille-one" => throbber::BRAILLE_ONE,
                    "braille-double" => throbber::BRAILLE_DOUBLE,
                    "braille-six-double" => throbber::BRAILLE_SIX_DOUBLE,
                    "braille-eight" => throbber::BRAILLE_EIGHT,
                    "braille-eight-double" => throbber::BRAILLE_EIGHT_DOUBLE,
                    "ogham-a" => throbber::OGHAM_A,
                    "ogham-b" => throbber::OGHAM_B,
                    "ogham-c" => throbber::OGHAM_C,
                    "parenthesis" => throbber::PARENTHESIS,
                    "canadian" => throbber::CANADIAN,
                    _ => throbber::BRAILLE_SIX,
                };
                let mut state = ThrobberState::default();
                state.calc_step(self.num(node, "step", 0.0) as i8);
                let label = self.prop_text(node, "label");
                let label = if label.is_empty() {
                    self.node_text(node)
                } else {
                    label
                };
                let use_type = match self.prop_text(node, "symbol").as_str() {
                    "full" => WhichUse::Full,
                    "empty" => WhichUse::Empty,
                    _ => WhichUse::Spin,
                };
                frame.render_stateful_widget(
                    Throbber::default()
                        .label(label)
                        .throbber_set(set)
                        .use_type(use_type)
                        .style(self.node_style(node)),
                    area,
                    &mut state,
                );
            }
            #[cfg(feature = "tui-markdown")]
            "Markdown" => {
                // tui-markdown — parses the body to styled lines. `width`
                // caps rendered table width (default the rect's), then a
                // Paragraph clips them. A bound `offset` scrolls like
                // `Log`.
                let md = self.node_text(node);
                let width = self.num(node, "width", area.width as f64).max(1.0) as u16;
                let off = self.num(node, "offset", 0.0).max(0.0) as u16;
                let options = tui_markdown::Options::default().table_width(width);
                let text = tui_markdown::from_str_with_options(&md, &options);
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    let last = text.lines.len().saturating_sub(area.height as usize);
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: last as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                let title = self.prop_text(node, "title");
                let mut p = Paragraph::new(text)
                    .scroll((off, 0))
                    .style(self.node_style(node));
                if !title.is_empty() {
                    p = p.block(Block::default().borders(Borders::ALL).title(title));
                }
                frame.render_widget(p, area);
            }
            #[cfg(feature = "ansi-to-tui")]
            "AnsiText" => {
                // ansi-to-tui — escape codes become styled spans.
                let text = self.node_text(node);
                let parsed = text
                    .as_str()
                    .into_text()
                    .unwrap_or_else(|_| ratatui::text::Text::from(text));
                frame.render_widget(Paragraph::new(parsed).style(self.node_style(node)), area);
            }
            #[cfg(feature = "ansi-to-tui")]
            "Terminal" => {
                // A bordered ANSI screen — same parse as `AnsiText` plus
                // the terminal frame. A bound `offset` scrolls scrollback.
                let text = self.node_text(node);
                let off = self.num(node, "offset", 0.0).max(0.0) as u16;
                let parsed = text
                    .as_str()
                    .into_text()
                    .unwrap_or_else(|_| ratatui::text::Text::from(text));
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    let last = parsed.lines.len().saturating_sub(area.height as usize);
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: last as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                let title = self.prop_text(node, "title");
                frame.render_widget(
                    Paragraph::new(parsed)
                        .block(Block::default().borders(Borders::ALL).title(title))
                        .scroll((off, 0)),
                    area,
                );
            }
            #[cfg(feature = "forge-term")]
            "TermGrid" => {
                // forge-term — a live emulator paints the cell grid
                // (#204 gap 4). The host feeds `feed_term_frame` on its
                // event path. A bound `frame:` prop feeds here too —
                // bursts between renders keep only the last frame.
                // `offset` scrolls scrollback, `selection:` highlights
                // a copy region and the emulator's cursor paints last.
                let pane = {
                    let p = self.prop_text(node, "pane");
                    if p.is_empty() { path.to_owned() } else { p }
                };
                match node
                    .props
                    .iter()
                    .find(|(k, _)| k == "frame")
                    .map(|(_, v)| v)
                {
                    Some(Value::Binding { path: fp, .. }) => {
                        if let Some(j) = self.lookup(fp).cloned()
                            && let (Some(seq), Some(data)) = (
                                j.get("seq").and_then(Json::as_u64),
                                j.get("data").and_then(Json::as_str),
                            )
                        {
                            let cols = j.get("cols").and_then(Json::as_u64).unwrap_or(80) as u16;
                            let rows = j.get("rows").and_then(Json::as_u64).unwrap_or(24) as u16;
                            self.feed_term_frame(&pane, seq, cols, rows, data.as_bytes());
                        }
                    }
                    Some(Value::Map(e)) => {
                        let get = |n: &str| e.iter().find(|(k, _)| k == n).map(|(_, v)| v);
                        if let (Some(seq), Some(data)) = (
                            get("seq").and_then(|v| self.usize_of(v)),
                            get("data").map(|v| self.text_of(v)),
                        ) {
                            let cols =
                                get("cols").and_then(|v| self.usize_of(v)).unwrap_or(80) as u16;
                            let rows =
                                get("rows").and_then(|v| self.usize_of(v)).unwrap_or(24) as u16;
                            self.feed_term_frame(&pane, seq as u64, cols, rows, data.as_bytes());
                        }
                    }
                    _ => {}
                }
                let cols = self.num(node, "cols", area.width as f64).max(1.0) as u16;
                let rows_n = self.num(node, "rows", area.height as f64).max(1.0) as u16;
                let emu = self.term_pane(&pane, cols, rows_n);
                let base = self.node_style(node);
                let dfg = base.fg.unwrap_or(Color::Reset);
                let dbg = base.bg.unwrap_or(Color::Reset);
                let sel_style = self
                    .prop_style(node, "selection-style")
                    .unwrap_or_else(|| Style::default().bg(Color::Rgb(38, 79, 120)));
                let cur_style = self
                    .prop_style(node, "cursor-style")
                    .unwrap_or_else(|| Style::default().add_modifier(Modifier::REVERSED));
                let show_cursor = self.boolean(node, "cursor", true);
                let selection = node
                    .props
                    .iter()
                    .find(|(k, _)| k == "selection")
                    .and_then(|(_, v)| self.sel_of(v));
                let off = self.num(node, "offset", 0.0).max(0.0) as i32;
                let mut e = emu.borrow_mut();
                let max = e.history_lines() as i32;
                let want = off.min(max);
                let delta = want - e.display_offset() as i32;
                if delta != 0 {
                    e.scroll_lines(delta);
                }
                if let Some(p) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((p.clone(), FocusKind::Scroll, calls, area));
                    self.scroll_meta.push((
                        p,
                        ScrollMeta {
                            max: max.max(0) as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                let buf = frame.buffer_mut();
                for (r, row) in e.lines().iter().enumerate().take(area.height as usize) {
                    let y = area.y + r as u16;
                    for (c, cell) in row.iter().enumerate().take(area.width as usize) {
                        let x = area.x + c as u16;
                        let (fg, bg) = cell.display_colors();
                        let mut st = Style::default()
                            .fg(term_color(fg, dfg))
                            .bg(term_color(bg, dbg));
                        if cell.bold {
                            st = st.add_modifier(Modifier::BOLD);
                        }
                        if cell.dim {
                            st = st.add_modifier(Modifier::DIM);
                        }
                        if cell.italic {
                            st = st.add_modifier(Modifier::ITALIC);
                        }
                        if cell.underline {
                            st = st.add_modifier(Modifier::UNDERLINED);
                        }
                        if let Some(((sr, sc), (er, ec))) = selection {
                            let in_sel = (r > sr && r < er)
                                || (r == sr && r == er && c >= sc && c < ec)
                                || (r == sr && r != er && c >= sc)
                                || (r == er && r != sr && c < ec);
                            if in_sel {
                                st = st.patch(sel_style);
                            }
                        }
                        let ch = if cell.wide_spacer || cell.ch == '\0' {
                            ' '
                        } else {
                            cell.ch
                        };
                        if let Some(b) = buf.cell_mut((x, y)) {
                            b.set_char(ch);
                            b.set_style(st);
                        }
                    }
                }
                if show_cursor
                    && let Some(cur) = e.cursor()
                    && cur.row < area.height as usize
                    && cur.col < area.width as usize
                    && let Some(b) =
                        buf.cell_mut((area.x + cur.col as u16, area.y + cur.row as u16))
                {
                    b.set_style(b.style().patch(cur_style));
                }
            }
            #[cfg(feature = "tui-scrollview")]
            "ScrollView" => {
                // tui-scrollview — children paint into a virtual buffer
                // `width`×`height` cells, the viewport clips it and draws
                // scrollbars. A bound `offset` scrolls vertically.
                let vw = self
                    .num(node, "width", area.width as f64)
                    .clamp(1.0, MAX_VIRTUAL_DIM) as u16;
                let vh = self
                    .num(node, "height", area.height as f64)
                    .clamp(1.0, MAX_VIRTUAL_DIM) as u16;
                let mut sv = ScrollView::new(Size::new(vw, vh));
                sv = match self.prop_text(node, "scrollbars").as_str() {
                    "always" => sv
                        .horizontal_scrollbar_visibility(ScrollbarVisibility::Always)
                        .vertical_scrollbar_visibility(ScrollbarVisibility::Always),
                    "never" => sv
                        .horizontal_scrollbar_visibility(ScrollbarVisibility::Never)
                        .vertical_scrollbar_visibility(ScrollbarVisibility::Never),
                    "vertical" => sv.horizontal_scrollbar_visibility(ScrollbarVisibility::Never),
                    "horizontal" => sv.vertical_scrollbar_visibility(ScrollbarVisibility::Never),
                    _ => sv,
                };
                // Children paint into a headless frame of the virtual size,
                // then the cells copy into the scroll buffer — the same
                // render path, no widget shim. Hit zones inside the view
                // use virtual coordinates, so the arm drops them: children
                // of a ScrollView are display-only for now.
                let mut term = Terminal::new(TestBackend::new(vw, vh)).unwrap();
                let before = self.focusables.len();
                let virtual_area = Rect::new(0, 0, vw, vh);
                let _ = term.draw(|f| {
                    self.render_children(node, path, virtual_area, f, Direction::Vertical);
                });
                self.focusables.truncate(before);
                let src = term.backend().buffer();
                let dst = sv.buf_mut();
                for y in 0..vh {
                    for x in 0..vw {
                        if let Some(cell) = src.cell((x, y))
                            && let Some(d) = dst.cell_mut((x, y))
                        {
                            *d = cell.clone();
                        }
                    }
                }
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: vh.saturating_sub(area.height) as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                let off = self.num(node, "offset", 0.0).max(0.0) as u16;
                let mut state = ScrollViewState::with_offset(Position::new(0, off));
                frame.render_stateful_widget(sv, area, &mut state);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-code-editor"))]
            "CodeEditor" => {
                // ratatui-code-editor — tree-sitter highlighting for the
                // catalog's language list. `original` diffs against `text`.
                // With `text` bound the widget is editable: cursor,
                // selection and folds persist in `editors` and keys map to
                // its `Action`s (#178). `offset` binds scroll for a
                // read-only editor.
                let lang = self.prop_text(node, "language");
                let text = self.node_text(node);
                let binding = Self::binding_of(node, "text");
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::CodeEditor, calls, area));
                }
                let key = binding
                    .as_ref()
                    .map(|p| p.to_string())
                    .unwrap_or_else(|| path.to_string());
                // Grammar, folding and the diff baseline are creation-time
                // — a config change rebuilds the widget.
                let folding = self.prop_text(node, "folding") != "false";
                let original = self.prop_text(node, "original");
                let sig = format!("{lang}|{folding}|{original}");
                if self.editor_cfg.get(&key).is_some_and(|s| s != &sig) {
                    self.editors.remove(&key);
                }
                if !self.editors.contains_key(&key) {
                    let built =
                        CodeEditorWidget::new(&lang, &text, ratatui_code_editor::theme::vesper())
                            .or_else(|_| {
                                CodeEditorWidget::new(
                                    "text",
                                    &text,
                                    ratatui_code_editor::theme::vesper(),
                                )
                            });
                    if let Ok(mut ed) = built {
                        if !folding {
                            ed.set_code_folding_enabled(false);
                        }
                        if !original.is_empty() {
                            let _ = ed.set_original_code(&original);
                            ed.set_diff_enabled(true);
                        }
                        ed.focus(&area);
                        self.editors.insert(key.clone(), ed);
                        self.editor_cfg.insert(key.clone(), sig);
                    }
                }
                // `offset` scrolls read-only editors — bound offsets also
                // register a Scroll focusable so arrows page the view.
                // `calls_for` must run before the `editors` borrow below.
                let scroll = if binding.is_none() {
                    let off = self.num(node, "offset", 0.0).max(0.0) as usize;
                    let bound = Self::binding_of(node, "offset").map(|p| (p, self.calls_for(node)));
                    Some((off, bound))
                } else {
                    None
                };
                match self.editors.get_mut(&key) {
                    Some(ed) => {
                        // External writes resync — edits through
                        // `code_editor_key` already match the bound text.
                        if ed.get_content() != text {
                            ed.set_content(&text);
                            ed.focus(&area);
                        }
                        if let Some((off, bound)) = scroll {
                            // The widget scrolls relative — apply the
                            // signed delta from the last applied offset.
                            let cur = self.editor_offsets.get(&key).copied().unwrap_or(0);
                            for _ in 0..cur.saturating_sub(off).min(500) {
                                ed.scroll_up();
                            }
                            for _ in 0..off.saturating_sub(cur).min(500) {
                                ed.scroll_down(area.height as usize);
                            }
                            self.editor_offsets.insert(key.clone(), off);
                            if let Some((path, calls)) = bound {
                                self.focusables.push((
                                    path.clone(),
                                    FocusKind::Scroll,
                                    calls,
                                    area,
                                ));
                                self.scroll_meta.push((
                                    path,
                                    ScrollMeta {
                                        max: 500,
                                        horizontal: false,
                                        track: false,
                                    },
                                ));
                            }
                        }
                        frame.render_widget(&*ed, area);
                    }
                    None => {
                        frame.render_widget(Paragraph::new(text), area);
                    }
                }
            }
            #[cfg(feature = "ratatui-comfy-toaster")]
            "Toast" => {
                // ratatui-toaster's card — a bordered message tinted by
                // `type` (info/success/warning/error).
                let ty = match self.prop_text(node, "type").as_str() {
                    "success" => ToastType::Success,
                    "warning" | "warn" => ToastType::Warning,
                    "error" => ToastType::Error,
                    _ => ToastType::Info,
                };
                let mut toast = Toast::new(
                    &self.node_text(node),
                    ty,
                    Color::DarkGray,
                    ToastBorderMode::SideRails,
                    ToastProgressBarStyle::Minimal,
                )
                .with_title(Some(ToastTitle::compact(self.prop_text(node, "title"))));
                let progress = self.num(node, "progress", -1.0);
                toast = toast.with_progress_ratio((progress >= 0.0).then_some(progress / 100.0));
                toast.render_ref(area, frame.buffer_mut());
            }
            #[cfg(feature = "tui-popup")]
            "Popup" => {
                // tui-popup — children draw offscreen, then the popup
                // floats them centered over `area` in a bordered surface.
                // `width`/`height` size the body (default: area minus 4).
                let w = self
                    .num(node, "width", f64::from(area.width.saturating_sub(4)))
                    .clamp(1.0, MAX_VIRTUAL_DIM) as u16;
                let h = self
                    .num(node, "height", f64::from(area.height.saturating_sub(4)))
                    .clamp(1.0, MAX_VIRTUAL_DIM) as u16;
                let zstart = self.zones.len();
                let fstart = self.focusables.len();
                let buf = self.children_buffer(node, path, w, h);
                let mut popup = tui_popup::Popup::new(BufWidget::new(buf));
                let title = self.prop_text(node, "title");
                if !title.is_empty() {
                    popup.title = Line::from(title);
                }
                popup.style = popup.style.patch(self.node_style(node));
                if let Some(c) = self.border_color(node) {
                    popup.border_style = Style::default().fg(c);
                }
                // `popup_area` centers the bordered surface — precompute it
                // so offscreen child zones land on the real cells.
                let surface = area.centered(
                    Constraint::Length(w.saturating_add(2)),
                    Constraint::Length(h.saturating_add(2)),
                );
                let mut state = tui_popup::PopupState::default();
                frame.render_stateful_widget(popup, area, &mut state);
                self.translate_zones(zstart, fstart, surface.x + 1, surface.y + 1);
            }
            #[cfg(feature = "tui-widget-list")]
            "WidgetList" => {
                // tui-widget-list — children are items of mixed height.
                // Each draws offscreen at its `height` style (default 3)
                // and the list scrolls through them. A bound `selected`
                // gets arrow/wheel/click navigation.
                let kids = self.expand_kids(&node.children);
                let mut items: Vec<TuiBuffer> = Vec::new();
                let mut heights: Vec<u16> = Vec::new();
                let mut y = area.y;
                for (i, kid) in kids.iter().enumerate() {
                    let h = self
                        .style_num(&kid.style, "height")
                        .map(|(v, _)| v.clamp(1.0, MAX_VIRTUAL_DIM) as u16)
                        .unwrap_or(3);
                    let zstart = self.zones.len();
                    let fstart = self.focusables.len();
                    let buf = self.child_buffer(kid, &format!("{path}.{i}"), area.width, h);
                    self.translate_zones(zstart, fstart, area.x, y);
                    y = y.saturating_add(h);
                    items.push(buf);
                    heights.push(h);
                }
                let count = items.len();
                let builder = tui_widget_list::ListBuilder::new(move |ctx| {
                    let i = ctx.index.min(count.saturating_sub(1));
                    let buf = items
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| TuiBuffer::empty(Rect::new(0, 0, 1, 1)));
                    (BufWidget::new(buf), heights.get(i).copied().unwrap_or(1))
                });
                let mut view = tui_widget_list::ListView::new(builder, count);
                if self.prop_text(node, "direction") == "horizontal" {
                    view = view.scroll_axis(tui_widget_list::ScrollAxis::Horizontal);
                }
                let mut state = tui_widget_list::ListState::default();
                let binding = Self::binding_of(node, "selected");
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Select, calls, area));
                    state.select(Some(
                        self.lookup(path)
                            .and_then(Json::as_u64)
                            .unwrap_or(0)
                            .min(count.saturating_sub(1) as u64) as usize,
                    ));
                }
                frame.render_stateful_widget(view, area, &mut state);
            }
            #[cfg(feature = "tui-nodes")]
            "Nodes" => {
                // tui-nodes — `GraphNode` children are the boxes. The
                // `edges` prop wires ports "from.port>to.port" (child
                // indices, comma-separated). Placement is automatic.
                //
                // The graph's edge field panics on undersized areas.
                if area.width >= 4 && area.height >= 3 {
                    let kids = self.expand_kids(&node.children);
                    let titles: Vec<String> = kids.iter().map(|k| self.node_text(k)).collect();
                    let mut layouts = Vec::new();
                    let mut sizes = Vec::new();
                    for (i, kid) in kids.iter().enumerate() {
                        let w = self.num(kid, "width", 12.0).max(4.0) as u16;
                        let h = self.num(kid, "height", 3.0).max(3.0) as u16;
                        sizes.push((w, h));
                        layouts.push(
                            tui_nodes::NodeLayout::new((w, h))
                                .with_title(titles[i].as_str())
                                .with_border_type(BorderType::Rounded),
                        );
                    }
                    let line_type = match self.prop_text(node, "lines").as_str() {
                        "rounded" => tui_nodes::LineType::Rounded,
                        "double" => tui_nodes::LineType::Double,
                        "thick" => tui_nodes::LineType::Thick,
                        _ => tui_nodes::LineType::Plain,
                    };
                    let edges: Vec<tui_nodes::Connection> = self
                        .prop_text(node, "edges")
                        .split(',')
                        .filter_map(|e| {
                            let (from, to) = e.trim().split_once('>')?;
                            let (fn_, fp) = from.trim().split_once('.')?;
                            let (tn, tp) = to.trim().split_once('.')?;
                            let (fn_, fp, tn, tp) = (
                                fn_.trim().parse::<usize>().ok()?,
                                fp.trim().parse::<usize>().ok()?,
                                tn.trim().parse::<usize>().ok()?,
                                tp.trim().parse::<usize>().ok()?,
                            );
                            // Drop bad indices and ports — the graph indexes
                            // node boxes and its edge field without checking.
                            let fh = sizes.get(fn_).map(|s| s.1 as usize)?;
                            let th = sizes.get(tn).map(|s| s.1 as usize)?;
                            if fp + 2 >= fh || tp + 2 >= th {
                                return None;
                            }
                            Some(
                                tui_nodes::Connection::new(fn_, fp, tn, tp)
                                    .with_line_type(line_type),
                            )
                        })
                        .collect();
                    // Auto-layout nudges chained nodes right until every box and
                    // port lands. Size the field for the worst case — one row
                    // of n boxes, or n stacked rows. The edge field then never
                    // sees an index past its grid. Rendering clips to `area`.
                    let (max_w, max_h) = sizes.iter().fold((0usize, 0usize), |(w, h), (nw, nh)| {
                        (w.max(*nw as usize), h.max(*nh as usize))
                    });
                    let field_w = (area.width as usize).max(sizes.len() * (max_w + 5) + max_w + 2);
                    let field_h = (area.height as usize).max(sizes.len() * (max_h + 5) + max_h + 2);
                    let mut graph = tui_nodes::NodeGraph::new(layouts, edges, field_w, field_h);
                    graph.calculate();
                    let mut st = ();
                    frame.render_stateful_widget(graph, area, &mut st);
                }
            }
            #[cfg(feature = "tui-shimmer")]
            "Shimmer" => {
                // tui-shimmer — a highlight sweeps the text over a 4s
                // cycle. `phase` (0..1) pins a frame. Bind it to animate.
                let phase = self.num(node, "phase", 0.0) as f32;
                let spans = tui_shimmer::shimmer_spans_with_style_at_phase(
                    &self.node_text(node),
                    self.node_style(node),
                    phase,
                );
                frame.render_widget(Paragraph::new(Line::from(spans)), area);
            }
            #[cfg(feature = "tui_confirm_dialog")]
            "Dialog" => {
                // tui_confirm_dialog — `open` draws the centered box.
                // `choice` binds the answer. Left/Right picks a button and
                // Enter/y/n commits. `yes-label`/`no-label` use "(Y)es"
                // markup — the parenthesized char is the hotkey.
                if self.boolean(node, "open", false) {
                    let title = self.prop_text(node, "title");
                    let text = self.node_text(node);
                    let mut st = tui_confirm_dialog::ConfirmDialogState::new(0, title, text);
                    st.modal(true).open();
                    if let Some(path) = Self::binding_of(node, "choice") {
                        let calls = self.calls_for(node);
                        self.focusables
                            .push((path.clone(), FocusKind::Dialog, calls, area));
                        let sel = self
                            .dialog_sel
                            .get(&path.to_string())
                            .copied()
                            .unwrap_or(true);
                        st.with_yes_button_selected(sel);
                    }
                    let yes = self.prop_text(node, "yes-label");
                    if let Ok(l) = tui_confirm_dialog::ButtonLabel::try_from(yes.as_str()) {
                        st.with_yes_button(l);
                    }
                    let no = self.prop_text(node, "no-label");
                    if no == "none" {
                        st.without_no_button();
                    } else if let Ok(l) = tui_confirm_dialog::ButtonLabel::try_from(no.as_str()) {
                        st.with_no_button(l);
                    }
                    let mut w = tui_confirm_dialog::ConfirmDialog::new()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded);
                    if let Some(c) = self.border_color(node) {
                        w = w.border_style(Style::default().fg(c));
                    }
                    frame.render_stateful_widget(w, area, &mut st);
                }
            }
            #[cfg(feature = "tachyonfx")]
            "Fx" => {
                // tachyonfx — children paint first, then the effect
                // post-processes their cells. `progress` (0..1) scrubs
                // through `duration` (ms). A fresh Effect each render
                // makes the frame deterministic.
                self.render_children(node, path, area, frame, Direction::Vertical);
                let ms = self.num(node, "duration", 800.0).max(1.0) as u32;
                let elapsed = tachyonfx::Duration::from_millis(
                    (self.num(node, "progress", 1.0).clamp(0.0, 1.0) * f64::from(ms)) as u32,
                );
                let timer = (ms, tachyonfx::Interpolation::Linear);
                use tachyonfx::fx::ExpandDirection;
                use tachyonfx::{Motion, fx};
                let mut effect = match self.prop_text(node, "kind").as_str() {
                    "coalesce" => fx::coalesce(timer),
                    "dissolve-to" => {
                        fx::dissolve_to(Style::default().fg(Color::Black).bg(Color::Black), timer)
                    }
                    "coalesce-from" => {
                        fx::coalesce_from(Style::default().fg(Color::Black).bg(Color::Black), timer)
                    }
                    "sweep-in" => fx::sweep_in(Motion::LeftToRight, 10, 0, Color::Black, timer),
                    "sweep-out" => fx::sweep_out(Motion::LeftToRight, 10, 0, Color::Black, timer),
                    "slide-in" => fx::slide_in(Motion::UpToDown, 5, 0, Color::Black, timer),
                    "slide-out" => fx::slide_out(Motion::UpToDown, 5, 0, Color::Black, timer),
                    "explode" => fx::explode(2.0, 0.5, timer),
                    "expand" => fx::expand(ExpandDirection::Horizontal, Style::default(), timer),
                    "expand-v" => fx::expand(ExpandDirection::Vertical, Style::default(), timer),
                    "stretch" => fx::stretch(Motion::RightToLeft, Style::default(), timer),
                    "paint" => fx::paint_fg(Color::White, timer),
                    "fade-to" => fx::fade_to_fg(Color::Black, timer),
                    "hsl-shift" => fx::hsl_shift_fg([30.0, 0.0, 0.0], timer),
                    _ => fx::dissolve(timer),
                };
                effect.process(elapsed, frame.buffer_mut(), area);
            }
            #[cfg(feature = "qrcode")]
            "QrCode" => {
                // `qrcode` — unicode half-block rendering of `data`.
                let data = {
                    let d = self.prop_text(node, "data");
                    if d.is_empty() {
                        self.node_text(node)
                    } else {
                        d
                    }
                };
                match qrcode::QrCode::new(data.as_bytes()) {
                    Ok(code) => {
                        let img = code
                            .render::<qrcode::render::unicode::Dense1x2>()
                            .quiet_zone(false)
                            .module_dimensions(2, 1)
                            .build();
                        frame.render_widget(Paragraph::new(img), area);
                    }
                    Err(_) => {
                        frame.render_widget(
                            Paragraph::new("invalid QR data")
                                .style(Style::default().fg(Color::DarkGray)),
                            area,
                        );
                    }
                }
            }
            #[cfg(feature = "image")]
            "Image" => {
                // `image` decode → halfblock raster: each cell is ▀ with
                // fg = upper pixel, bg = lower. `src` resolves on
                // `base_dir` like every other asset reference.
                let src = {
                    let s = self.prop_text(node, "src");
                    if s.is_empty() {
                        self.prop_text(node, "path")
                    } else {
                        s
                    }
                };
                let w = u32::from(area.width.max(1));
                let h = u32::from(area.height.max(1)) * 2;
                // Decode + raster once per `(node, src, size, mtime)` — the
                // frame loop must not re-open the file every paint. A resize
                // replaces the entry rather than growing the map.
                let cache_key = (path.to_owned(), src.clone());
                let lines: Option<std::rc::Rc<Vec<Line>>> = (|| {
                    let file = self.resolve_contained_sized(&src, ASSET_FILE_MAX)?;
                    let mtime = file.metadata().ok()?.modified().ok()?;
                    if let Some((seen, cw, ch, lines)) = self.image_cache.get(&cache_key)
                        && *seen == mtime
                        && *cw == w
                        && *ch == h
                    {
                        return Some(lines.clone());
                    }
                    let img = image::open(&file).ok()?;
                    let rgba =
                        image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
                    let mut lines = Vec::new();
                    for y in (0..h).step_by(2) {
                        let mut spans = Vec::new();
                        for x in 0..w {
                            let t = rgba.get_pixel(x, y).0;
                            let b = if y + 1 < h {
                                rgba.get_pixel(x, y + 1).0
                            } else {
                                [0, 0, 0, 0]
                            };
                            spans.push(Span::styled(
                                "\u{2580}",
                                Style::default()
                                    .fg(Color::Rgb(t[0], t[1], t[2]))
                                    .bg(Color::Rgb(b[0], b[1], b[2])),
                            ));
                        }
                        lines.push(Line::from(spans));
                    }
                    let lines = std::rc::Rc::new(lines);
                    self.image_cache
                        .insert(cache_key, (mtime, w, h, lines.clone()));
                    Some(lines)
                })();
                match lines {
                    Some(lines) => {
                        frame.render_widget(Paragraph::new((*lines).clone()), area);
                    }
                    None => {
                        frame.render_widget(
                            Paragraph::new(format!("image: {src}"))
                                .style(Style::default().fg(Color::DarkGray)),
                            area,
                        );
                    }
                }
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-slider"))]
            "Slider" => {
                // tui-slider — a bound `value` takes Left/Right `step`
                // writes, wheel ticks, and click-to-position.
                let min = self.num(node, "min", 0.0);
                let max = self.num(node, "max", 100.0).max(min);
                let step = self.num(node, "step", 1.0).max(f64::EPSILON);
                let value = self.num(node, "value", min).clamp(min, max);
                let binding = Self::binding_of(node, "value");
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Slider, calls, area));
                    self.sliders.push((
                        path.clone(),
                        SliderMeta {
                            min,
                            max,
                            step,
                            x: area.x,
                            width: area.width,
                        },
                    ));
                }
                let focused = binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false);
                let mut slider = Slider::new(value, min, max)
                    .focused(focused)
                    .show_value(self.boolean(node, "show-value", true));
                let label = self.prop_text(node, "label");
                if !label.is_empty() {
                    slider = slider.label(label);
                }
                if self.prop_text(node, "orientation") == "vertical" {
                    slider = slider.orientation(tui_slider::SliderOrientation::Vertical);
                }
                frame.render_widget(slider, area);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-piechart"))]
            "PieChart" => {
                // tui-piechart — `data` numbers, newline `labels`, and a
                // fixed slice palette. `hole` (0..1) makes it a donut.
                let data = self.floats(node, "data");
                let labels: Vec<String> = self
                    .prop_text(node, "labels")
                    .lines()
                    .map(|l| l.trim().to_owned())
                    .collect();
                const PALETTE: [Color; 8] = [
                    Color::Red,
                    Color::Green,
                    Color::Yellow,
                    Color::Blue,
                    Color::Magenta,
                    Color::Cyan,
                    Color::LightRed,
                    Color::LightBlue,
                ];
                let slices: Vec<PieSlice> = data
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        PieSlice::new(
                            labels.get(i).map(String::as_str).unwrap_or(""),
                            *v,
                            PALETTE[i % PALETTE.len()],
                        )
                    })
                    .collect();
                let mut chart = PieChart::new(slices);
                let title = self.prop_text(node, "title");
                if !title.is_empty() {
                    chart = chart.block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_type(BorderType::Rounded)
                            .title(title),
                    );
                }
                chart = chart
                    .hole(self.num(node, "hole", 0.0).clamp(0.0, 0.9))
                    .show_legend(self.boolean(node, "legend", true))
                    .legend_position(match self.prop_text(node, "legend-position").as_str() {
                        "left" => tui_piechart::LegendPosition::Left,
                        "top" => tui_piechart::LegendPosition::Top,
                        "bottom" => tui_piechart::LegendPosition::Bottom,
                        _ => tui_piechart::LegendPosition::Right,
                    });
                frame.render_widget(chart, area);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-big-text"))]
            "BigText" => {
                // tui-big-text — an 8x8 font drawn as block pixels.
                // `size` is pixels-per-cell: full, half, quadrant…
                let size = match self.prop_text(node, "size").as_str() {
                    "half" | "half-height" => PixelSize::HalfHeight,
                    "half-width" => PixelSize::HalfWidth,
                    "quadrant" => PixelSize::Quadrant,
                    "sextant" => PixelSize::Sextant,
                    "third" => PixelSize::ThirdHeight,
                    "quarter" => PixelSize::QuarterHeight,
                    "octant" => PixelSize::Octant,
                    _ => PixelSize::Full,
                };
                let mut builder = BigText::builder();
                builder
                    .lines(vec![Line::from(self.node_text(node))])
                    .pixel_size(size)
                    .style(self.node_style(node));
                match self.prop_text(node, "align").as_str() {
                    "right" => {
                        builder.right_aligned();
                    }
                    "center" => {
                        builder.centered();
                    }
                    _ => {
                        builder.left_aligned();
                    }
                }
                frame.render_widget(builder.build(), area);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-globe"))]
            "Globe" => {
                // tui-globe — an embedded coastline mesh under a camera.
                // A bound `yaw` rotates it like a slider (-180..180).
                static DATA: std::sync::OnceLock<tui_globe::MapData> = std::sync::OnceLock::new();
                let data = DATA.get_or_init(tui_globe::MapData::embedded);
                if let Some(path) = Self::binding_of(node, "yaw") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Slider, calls, area));
                    self.sliders.push((
                        path,
                        SliderMeta {
                            min: -180.0,
                            max: 180.0,
                            step: 10.0,
                            x: 0,
                            width: 0,
                        },
                    ));
                }
                let camera = tui_globe::Camera {
                    yaw: self.num(node, "yaw", 0.0) as f32,
                    pitch: self.num(node, "pitch", 0.0) as f32,
                    zoom: self.num(node, "zoom", 1.0).max(0.1) as f32,
                };
                frame.render_widget(tui_globe::Globe::new(data, camera), area);
            }
            #[cfg(feature = "nucleo-matcher")]
            "Picker" => {
                // nucleo-matcher — a fuzzy pick list. `items` lists
                // newline-separated choices (or item children). Typing
                // filters, arrows move the highlight, Enter fires
                // `choose`. `query` binds the filter text, `selected`
                // binds the highlighted item's text.
                let items: Vec<String> = if node.children.is_empty() {
                    self.prop_text(node, "items")
                        .lines()
                        .map(|l| l.trim().to_owned())
                        .filter(|l| !l.is_empty())
                        .collect()
                } else {
                    self.expand_kids(&node.children)
                        .iter()
                        .map(|c| self.node_text(c))
                        .filter(|l| !l.is_empty())
                        .collect()
                };
                let qbind = Self::binding_of(node, "query");
                let sbind = Self::binding_of(node, "selected");
                let fpath = qbind.clone().or_else(|| sbind.clone()).unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Picker, calls, area));
                let focused = self.is_focused(&fpath);
                let bound_query = qbind.as_ref().map(|p| self.json_text(p));
                let meta = self.pickers.entry(fpath.to_string()).or_default();
                meta.query_path = qbind;
                meta.sel_path = sbind;
                if let Some(q) = bound_query {
                    meta.query = q;
                }
                let matched: Vec<String> = if meta.query.is_empty() {
                    items.clone()
                } else {
                    Pattern::parse(&meta.query, CaseMatching::Ignore, Normalization::Smart)
                        .match_list(items.iter(), &mut self.matcher)
                        .into_iter()
                        .map(|(s, _)| s.clone())
                        .collect()
                };
                meta.matched = matched.clone();
                meta.index = meta.index.min(matched.len().saturating_sub(1));
                let index = meta.index;
                let query = meta.query.clone();
                let placeholder = self.prop_text(node, "placeholder");
                let title = self.prop_text(node, "title");
                let mut block = Block::default().borders(Borders::ALL);
                if !title.is_empty() {
                    block = block.title(title);
                }
                if let Some(c) = self.border_color(node) {
                    block = block.border_style(c);
                }
                if focused {
                    block = block.border_style(Style::default().fg(Color::Cyan));
                }
                let inner = block.inner(area);
                frame.render_widget(block, area);
                let shown = if query.is_empty() {
                    placeholder.as_str()
                } else {
                    query.as_str()
                };
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(
                            "> ",
                            Style::default().fg(if focused {
                                Color::Cyan
                            } else {
                                Color::DarkGray
                            }),
                        ),
                        Span::styled(
                            if shown.is_empty() { " " } else { shown },
                            if query.is_empty() {
                                Style::default().fg(Color::DarkGray)
                            } else {
                                Style::default()
                            },
                        ),
                    ])),
                    Rect { height: 1, ..inner },
                );
                let list_area = Rect {
                    y: inner.y.saturating_add(1),
                    height: inner.height.saturating_sub(1),
                    ..inner
                };
                let rows: Vec<ListItem> =
                    matched.iter().map(|s| ListItem::new(s.clone())).collect();
                let mut list = List::new(rows).highlight_symbol("> ").highlight_style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                );
                list = list.style(self.node_style(node));
                let mut st = ratatui::widgets::ListState::default();
                st.select(Some(index));
                frame.render_stateful_widget(list, list_area, &mut st);
            }
            #[cfg(feature = "tui-menu")]
            "MenuBar" => {
                // tui-menu — `MenuGroup` children open dropdowns of
                // `MenuItem`s, flat `MenuItem`s are bar entries. Arrows
                // walk the tree, Enter dives or picks. A bound `selected`
                // gets the item's `data` prop (or its label).
                let binding = Self::binding_of(node, "selected");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Menu, calls, area));
                let focused = self.is_focused(&fpath);
                let items = self.menu_items(&node.children);
                let base_style = self.node_style(node);
                let state = self
                    .menus
                    .entry(fpath.to_string())
                    .or_insert_with(|| tui_menu::MenuState::new(items));
                let mut bar = tui_menu::Menu::new().default_style(base_style);
                if focused {
                    bar = bar.highlight(
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    );
                }
                frame.render_stateful_widget(bar, area, state);
            }
            "MenuGroup" | "MenuItem" => {
                // Alone it is just its label — `MenuBar` consumes the
                // structured form.
                frame.render_widget(Paragraph::new(self.node_text(node)), area);
            }
            #[cfg(feature = "ratatui-binary-data-widget")]
            "HexView" => {
                // ratatui-binary-data-widget — a hex editor view over
                // `data` hex text or `src` file bytes. A bound `selected`
                // gets the byte address. Arrows move, the wheel scrolls.
                let hex = self.prop_text(node, "data");
                let bytes: Vec<u8> = if !hex.is_empty() {
                    hex.chars()
                        .filter(|c| c.is_ascii_hexdigit())
                        .collect::<Vec<_>>()
                        .chunks(2)
                        .filter_map(|c| {
                            (c.len() == 2)
                                .then(|| u8::from_str_radix(&format!("{}{}", c[0], c[1]), 16).ok())
                                .flatten()
                        })
                        .collect()
                } else {
                    let src = self.prop_text(node, "src");
                    if src.is_empty() {
                        self.node_text(node).into_bytes()
                    } else {
                        self.resolve_contained_sized(&src, ASSET_FILE_MAX)
                            .and_then(|f| std::fs::read(f).ok())
                            .unwrap_or_default()
                    }
                };
                let binding = Self::binding_of(node, "selected");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Hex, calls, area));
                let focused = self.is_focused(&fpath);
                let widget = BinaryDataWidget::new(&bytes)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(self.prop_text(node, "title")),
                    )
                    .style(self.node_style(node))
                    .highlight_style(
                        Style::default()
                            .fg(Color::Black)
                            .bg(if focused { Color::Cyan } else { Color::Gray })
                            .add_modifier(Modifier::BOLD),
                    );
                let addr = binding
                    .as_ref()
                    .and_then(|p| self.lookup(p))
                    .and_then(Json::as_u64);
                let state = self.hex_states.entry(fpath.to_string()).or_default();
                if let Some(addr) = addr {
                    state.select_address(Some(addr as usize));
                }
                frame.render_stateful_widget(widget, area, state);
            }
            #[cfg(feature = "tui-skeleton")]
            "Skeleton" => {
                // tui-skeleton — a loading placeholder. `kind` picks the
                // shape (block, text, list, table, kv-table, bar-chart,
                // hbar-chart, line-chart, streaming, braille-bar).
                // `elapsed` pins the animation frame — bind it and tick
                // to animate. `mode` picks the shimmer pattern.
                let ms = self.num(node, "elapsed", 0.0).max(0.0) as u64;
                let mode = match self.prop_text(node, "mode").as_str() {
                    "sweep" => tui_skeleton::AnimationMode::Sweep,
                    "plasma" => tui_skeleton::AnimationMode::Plasma,
                    "noise" => tui_skeleton::AnimationMode::Noise,
                    _ => tui_skeleton::AnimationMode::Breathe,
                };
                let style = self.node_style(node);
                let hi = style.fg.unwrap_or(Color::Gray);
                let base = style.bg.unwrap_or(Color::DarkGray);
                let braille = self.boolean(node, "braille", false);
                let count = self.num(node, "count", 4.0).max(1.0) as u16;
                let title = self.prop_text(node, "title");
                let block = Block::default()
                    .borders(if title.is_empty() {
                        Borders::NONE
                    } else {
                        Borders::ALL
                    })
                    .title(title);
                match self.prop_text(node, "kind").as_str() {
                    "text" => frame.render_widget(
                        tui_skeleton::SkeletonText::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .block(block),
                        area,
                    ),
                    "list" => frame.render_widget(
                        tui_skeleton::SkeletonList::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .items(count)
                            .block(block),
                        area,
                    ),
                    "table" => frame.render_widget(
                        tui_skeleton::SkeletonTable::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .rows(count)
                            .block(block),
                        area,
                    ),
                    "kv-table" | "kv" => frame.render_widget(
                        tui_skeleton::SkeletonKvTable::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .pairs(count)
                            .block(block),
                        area,
                    ),
                    "bar-chart" | "bars" => frame.render_widget(
                        tui_skeleton::SkeletonBarChart::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .bars(count)
                            .block(block),
                        area,
                    ),
                    "hbar-chart" | "hbars" => frame.render_widget(
                        tui_skeleton::SkeletonHBarChart::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .bars(count)
                            .block(block),
                        area,
                    ),
                    "line-chart" | "line" => frame.render_widget(
                        tui_skeleton::SkeletonLineChart::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .lines(count)
                            .block(block),
                        area,
                    ),
                    "streaming" | "stream" => frame.render_widget(
                        tui_skeleton::SkeletonStreamingText::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .lines(count)
                            .block(block),
                        area,
                    ),
                    "braille-bar" => frame.render_widget(
                        tui_skeleton::SkeletonBrailleBar::new(ms)
                            .mode(mode)
                            .base(base)
                            .highlight(hi)
                            .bars(count)
                            .block(block),
                        area,
                    ),
                    _ => frame.render_widget(
                        tui_skeleton::SkeletonBlock::new(ms)
                            .mode(mode)
                            .braille(braille)
                            .base(base)
                            .highlight(hi)
                            .block(block),
                        area,
                    ),
                }
            }
            #[cfg(feature = "tui-overlay")]
            "Overlay" | "Drawer" | "Modal" => {
                // tui-overlay — a floating surface over the frame.
                // `open` displays it. `anchor` pins it to an edge or the
                // center, `slide` picks the entry direction, `width` and
                // `height` size it in cells (or `n%`). `backdrop` dims
                // the rest, `duration` (ms) and `progress` (0..1) pin
                // the animation frame — bind `progress` to animate.
                // `Drawer` defaults to a left slide-in, `Modal` to a
                // centered dimmed box.
                if self.boolean(node, "open", true) {
                    let name = node.element.name.as_str();
                    let anchor = match self.prop_text(node, "anchor").as_str() {
                        "top-left" => tui_overlay::Anchor::TopLeft,
                        "top" => tui_overlay::Anchor::Top,
                        "top-right" => tui_overlay::Anchor::TopRight,
                        "left" => tui_overlay::Anchor::Left,
                        "right" => tui_overlay::Anchor::Right,
                        "bottom-left" => tui_overlay::Anchor::BottomLeft,
                        "bottom" => tui_overlay::Anchor::Bottom,
                        "bottom-right" => tui_overlay::Anchor::BottomRight,
                        "center" => tui_overlay::Anchor::Center,
                        _ if name == "Drawer" => tui_overlay::Anchor::Left,
                        _ => tui_overlay::Anchor::Center,
                    };
                    let slide = match self.prop_text(node, "slide").as_str() {
                        "none" => None,
                        "right" => Some(tui_overlay::Slide::Right),
                        "top" => Some(tui_overlay::Slide::Top),
                        "bottom" => Some(tui_overlay::Slide::Bottom),
                        "left" => Some(tui_overlay::Slide::Left),
                        _ if name == "Drawer" => Some(tui_overlay::Slide::Left),
                        _ => None,
                    };
                    let backdrop = self.prop_text(node, "backdrop");
                    let backdrop = if backdrop.is_empty() {
                        name == "Modal"
                    } else {
                        backdrop != "none" && backdrop != "false"
                    };
                    let w = self.constraint(node, "width", area.width / 2);
                    let h = self.constraint(node, "height", area.height / 2);
                    let dur = self.num(node, "duration", 300.0).max(0.0);
                    let mut st = tui_overlay::OverlayState::new()
                        .with_duration(std::time::Duration::from_secs_f64(dur / 1000.0));
                    st.open();
                    if dur > 0.0 {
                        let p = self.num(node, "progress", 1.0).clamp(0.0, 1.0);
                        st.tick(std::time::Duration::from_secs_f64(dur / 1000.0 * p));
                    }
                    let mut overlay = tui_overlay::Overlay::new()
                        .anchor(anchor)
                        .width(w)
                        .height(h)
                        .block(
                            Block::default()
                                .borders(Borders::ALL)
                                .title(self.prop_text(node, "title")),
                        );
                    if let Some(s) = slide {
                        overlay = overlay.slide(s);
                    }
                    if backdrop {
                        overlay = overlay.backdrop(tui_overlay::Backdrop::new(Color::Black));
                    }
                    frame.render_stateful_widget(overlay, area, &mut st);
                    if let Some(inner) = st.inner_area() {
                        self.render_children(node, path, inner, frame, Direction::Vertical);
                    }
                }
            }
            #[cfg(feature = "tui-syntax-highlight")]
            "Code" => {
                // tui-syntax-highlight + syntect — a static highlighted
                // block. `language` picks the grammar, `numbers` draws
                // the gutter, `theme` picks a bundled theme, `highlight`
                // ("a-b") marks a line range, `offset` scrolls like `Log`.
                static SETS: std::sync::OnceLock<(
                    syntect::parsing::SyntaxSet,
                    syntect::highlighting::ThemeSet,
                )> = std::sync::OnceLock::new();
                let (syntaxes, themes) = SETS.get_or_init(|| {
                    (
                        syntect::parsing::SyntaxSet::load_defaults_newlines(),
                        syntect::highlighting::ThemeSet::load_defaults(),
                    )
                });
                let lang = self.prop_text(node, "language");
                let syntax = syntaxes
                    .find_syntax_by_name(&lang)
                    .or_else(|| syntaxes.find_syntax_by_extension(&lang))
                    .unwrap_or_else(|| syntaxes.find_syntax_plain_text());
                let theme_name = self.prop_text(node, "theme");
                let theme = themes
                    .themes
                    .get(if theme_name.is_empty() {
                        "base16-eighties.dark"
                    } else {
                        theme_name.as_str()
                    })
                    .or_else(|| themes.themes.values().next())
                    .cloned();
                let source = self.node_text(node);
                let text = theme
                    .map(|t| {
                        let mut hl =
                            Highlighter::new(t).line_numbers(self.boolean(node, "numbers", true));
                        if let Some((a, b)) = self
                            .prop_text(node, "highlight")
                            .split_once('-')
                            .and_then(|(a, b)| {
                                Some((
                                    a.trim().parse::<usize>().ok()?,
                                    b.trim().parse::<usize>().ok()?,
                                ))
                            })
                        {
                            hl = hl.highlight_range(a.saturating_sub(1)..b);
                        }
                        hl.highlight_lines(source.lines().collect::<Vec<_>>(), syntax, syntaxes)
                            .unwrap_or_else(|_| ratatui::text::Text::from(source.clone()))
                    })
                    .unwrap_or_else(|| ratatui::text::Text::from(source.clone()));
                let off = self.num(node, "offset", 0.0).max(0.0) as u16;
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    let last = text.lines.len().saturating_sub(area.height as usize);
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: last as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                frame.render_widget(
                    Paragraph::new(text).scroll((off, 0)).block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(self.prop_text(node, "title")),
                    ),
                    area,
                );
            }
            #[cfg(feature = "hyperrat")]
            "Link" => {
                // hyperrat — a label terminals may hyperlink to `href`.
                // `enabled` toggles the escape, `focused` styles it,
                // `on click:` fires like a `Button`.
                let node_path = Path(
                    path.split('.')
                        .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                        .collect(),
                );
                let calls = self.calls_for(node);
                self.focusables
                    .push((node_path.clone(), FocusKind::Action, calls, area));
                let focused = self.is_focused(&node_path);
                let label = {
                    let t = self.prop_text(node, "text");
                    if t.is_empty() {
                        self.node_text(node)
                    } else {
                        t
                    }
                };
                let href = {
                    let h = self.prop_text(node, "href");
                    if h.is_empty() {
                        self.prop_text(node, "url")
                    } else {
                        h
                    }
                };
                let suffix = self.prop_text(node, "suffix");
                let mut link = hyperrat::Link::new(label, href)
                    .enabled(self.boolean(node, "enabled", true))
                    .focused(focused)
                    .style(self.node_style(node));
                if !suffix.is_empty() {
                    link = link.fallback_suffix(suffix);
                }
                frame.render_widget(link, area);
            }
            #[cfg(feature = "malevich")]
            "Plot" => {
                // malevich — a plot rendered to text. `kind` picks the
                // chart type (line, scatter, bar, stairs, hist, ecdf,
                // density, violin, box, sparkline, heatmap). `data` is
                // the value series, `x` pairs scatter points, `labels`
                // name bars and violin/box groups, `columns` widths the
                // heatmap. `title`, `x-label`, `y-label` annotate.
                let data = self.floats(node, "data");
                let x = self.floats(node, "x");
                let labels: Vec<String> = self
                    .prop_text(node, "labels")
                    .lines()
                    .map(|l| l.trim().to_owned())
                    .filter(|l| !l.is_empty())
                    .collect();
                let idx: Vec<f64> = (0..data.len()).map(|i| i as f64).collect();
                let x = if x.is_empty() { &idx } else { &x };
                let cats: Vec<String> = if labels.is_empty() {
                    (1..=data.len()).map(|i| i.to_string()).collect()
                } else {
                    labels
                };
                let plot = match self.prop_text(node, "kind").as_str() {
                    "scatter" => malevich::scatter(x, &data),
                    "bar" => malevich::bar(&cats, &data),
                    "hist" | "histogram" => malevich::hist(&data),
                    "stairs" => malevich::stairs(&data),
                    "ecdf" => malevich::ecdf(&data),
                    "density" => malevich::density(&data),
                    "sparkline" => malevich::sparkline(&data),
                    "heatmap" => malevich::heatmap(
                        self.num(node, "columns", data.len().max(1) as f64).max(1.0) as usize,
                        &data,
                    ),
                    "violin" => malevich::violin(&cats, [&data[..]]),
                    "box" | "boxplot" | "box-plot" => malevich::box_plot(&cats, [&data[..]]),
                    _ => malevich::line(&data),
                };
                let mut plot = plot.title({
                    let t = self.prop_text(node, "title");
                    if t.is_empty() {
                        self.prop_text(node, "kind")
                    } else {
                        t
                    }
                });
                let xl = self.prop_text(node, "x-label");
                if !xl.is_empty() {
                    plot = plot.x_label(xl);
                }
                let yl = self.prop_text(node, "y-label");
                if !yl.is_empty() {
                    plot = plot.y_label(yl);
                }
                let w = area.width.max(1) as usize;
                let h = area.height.max(1) as usize;
                let s = plot.render(&malevich::Frame::plain(w, h));
                frame.render_widget(Paragraph::new(s).style(self.node_style(node)), area);
            }
            #[cfg(feature = "ratatui-widgettable")]
            "WidgetTable" => {
                // ratatui-widgettable — `WidgetRow` children are rows and
                // their children are cells holding any element. `widths`
                // sizes columns ("10,20,*" — cells, `n%`, `*` fill),
                // `row-height` sets cell height, `header` titles a header
                // row, `selected` binds the highlighted row.
                use ratatui::widgets::Widget as _;
                let widths: Vec<Constraint> = self
                    .prop_text(node, "widths")
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| {
                        if s == "*" {
                            Constraint::Fill(1)
                        } else if let Some(p) = s.strip_suffix('%') {
                            Constraint::Percentage(p.parse::<u16>().unwrap_or(10))
                        } else {
                            Constraint::Length(s.parse::<u16>().unwrap_or(8))
                        }
                    })
                    .collect();
                let widths = if widths.is_empty() {
                    vec![Constraint::Fill(1)]
                } else {
                    widths
                };
                let cols = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints(widths.clone())
                    .split(area);
                let default_h = self
                    .num(node, "row-height", 3.0)
                    .clamp(1.0, MAX_VIRTUAL_DIM) as u16;
                let kids = self.expand_kids(&node.children);
                let mut rows: Vec<ratatui_widgettable::Row> = Vec::new();
                let mut y = area
                    .y
                    .saturating_add(if self.prop_text(node, "header").is_empty() {
                        0
                    } else {
                        1
                    });
                for (i, kid) in kids.iter().enumerate() {
                    if kid.element.name != "WidgetRow" {
                        continue;
                    }
                    let h = self
                        .num(kid, "height", f64::from(default_h))
                        .clamp(1.0, MAX_VIRTUAL_DIM) as u16;
                    let cell_nodes = self.expand_kids(&kid.children);
                    let mut cells: Vec<WidgetCell> = Vec::new();
                    for (j, cell) in cell_nodes.iter().enumerate() {
                        let cw = cols.get(j).map(|r| r.width).unwrap_or(8).max(1);
                        let cx = cols.get(j).map(|r| r.x).unwrap_or(area.x);
                        let zstart = self.zones.len();
                        let fstart = self.focusables.len();
                        let buf = self.child_buffer(cell, &format!("{path}.{i}.{j}"), cw, h);
                        self.translate_zones(zstart, fstart, cx, y);
                        cells.push(WidgetCell::from_fn(move |a, b| {
                            BufWidget::new(buf.clone()).render(a, b);
                        }));
                    }
                    y = y.saturating_add(h);
                    rows.push(ratatui_widgettable::Row::new(cells).height(h));
                }
                let mut table = ratatui_widgettable::Table::new(rows, widths)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(self.prop_text(node, "title")),
                    )
                    .highlight_symbol("> ");
                let header = self.prop_text(node, "header");
                if !header.is_empty() {
                    table = table.header(ratatui_widgettable::Row::new(
                        header
                            .split('|')
                            .map(|s| s.trim().to_owned())
                            .collect::<Vec<_>>(),
                    ));
                }
                let binding = Self::binding_of(node, "selected");
                if binding
                    .as_ref()
                    .map(|p| self.is_focused(p))
                    .unwrap_or(false)
                {
                    table = table.row_highlight_style(
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    );
                }
                table = table.style(self.node_style(node));
                if let Some(path) = &binding {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Select, calls, area));
                }
                let mut st = ratatui_widgettable::TableState::default();
                if let Some(p) = &binding {
                    st.select(Some(
                        self.lookup(p).and_then(Json::as_u64).unwrap_or(0) as usize
                    ));
                }
                frame.render_stateful_widget(table, area, &mut st);
            }
            #[cfg(feature = "ratatui-widgettable")]
            "WidgetRow" => {
                // Alone it is just its children stacked — `WidgetTable`
                // consumes the structured form.
                self.render_children(node, path, area, frame, Direction::Horizontal);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-explorer"))]
            "FileTree" => {
                // ratatui-explorer — a browsable file listing. `cwd` sets
                // the start directory (under the doc's base for untrusted
                // docs), `show-hidden` toggles dotfiles. Arrows navigate,
                // Enter/Right dives, Left/Backspace climbs, `Ctrl-h`
                // toggles hidden files. `selected` binds the file path.
                let binding = Self::binding_of(node, "selected");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                let cwd = self.prop_text(node, "cwd");
                let hidden = self.boolean(node, "show-hidden", false);
                if !self.explorers.contains_key(&key) {
                    let mut ex = match FileExplorer::new() {
                        Ok(e) => e,
                        Err(e) => {
                            frame.render_widget(
                                Paragraph::new(format!("FileTree: {e}"))
                                    .style(Style::default().fg(Color::DarkGray)),
                                area,
                            );
                            return;
                        }
                    };
                    if let Some(dir) = self.resolve_dir(&cwd) {
                        let _ = ex.set_cwd(dir);
                    }
                    let _ = ex.set_show_hidden(hidden);
                    self.explorers
                        .insert(key.clone(), (ex, cwd.clone(), hidden));
                }
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Explorer, calls, area));
                let dir = self.resolve_dir(&cwd);
                let Some((ex, seen_cwd, seen_hidden)) = self.explorers.get_mut(&key) else {
                    return;
                };
                if *seen_cwd != cwd {
                    if let Some(dir) = dir {
                        let _ = ex.set_cwd(dir);
                    }
                    *seen_cwd = cwd;
                }
                if *seen_hidden != hidden {
                    let _ = ex.set_show_hidden(hidden);
                    *seen_hidden = hidden;
                }
                ex.widget().render_ref(area, frame.buffer_mut());
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratagrid"))]
            "DataGrid" => {
                // ratagrid — a sortable, searchable data table. `columns`
                // names headers ("Name:12|Age:6" — `:w` sizes cells),
                // `rows` lists newline rows of `|` cells. `selected`
                // binds the row index, `page-size` pages, `query` binds
                // the filter text — keys forward to the grid.
                let binding = Self::binding_of(node, "selected");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                let colspec = self.prop_text(node, "columns");
                let rowtext = self.prop_text(node, "rows");
                let sig = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    colspec.hash(&mut h);
                    rowtext.hash(&mut h);
                    h.finish()
                };
                let build = || {
                    let cols: Vec<ratagrid::Column<Vec<String>>> = colspec
                        .split('|')
                        .enumerate()
                        .map(|(i, c)| {
                            let (name, w) = c
                                .split_once(':')
                                .map(|(n, w)| (n.trim(), w.trim().parse::<u16>().unwrap_or(10)))
                                .unwrap_or((c.trim(), 10));
                            ratagrid::Column::new(name, w, move |row: &Vec<String>| {
                                row.get(i).cloned().unwrap_or_default()
                            })
                            .sortable(
                                move |a: &Vec<String>, b: &Vec<String>| {
                                    a.get(i)
                                        .map(String::as_str)
                                        .unwrap_or("")
                                        .cmp(b.get(i).map(String::as_str).unwrap_or(""))
                                },
                            )
                        })
                        .collect();
                    let rows: Vec<Vec<String>> = rowtext
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .map(|l| l.split('|').map(|c| c.trim().to_owned()).collect())
                        .collect();
                    ratagrid::Grid::new(cols, rows)
                };
                let page_size = self.num(node, "page-size", 0.0);
                let query = Self::binding_of(node, "query")
                    .and_then(|p| self.lookup(&p).and_then(Json::as_str).map(str::to_owned));
                let sel = binding
                    .as_ref()
                    .and_then(|p| self.lookup(p))
                    .and_then(Json::as_u64);
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Grid, calls, area));
                let grid = match self.grids.entry(key) {
                    std::collections::hash_map::Entry::Occupied(e) => {
                        let (g, seen) = e.into_mut();
                        if *seen != sig {
                            let rows: Vec<Vec<String>> = rowtext
                                .lines()
                                .filter(|l| !l.trim().is_empty())
                                .map(|l| l.split('|').map(|c| c.trim().to_owned()).collect())
                                .collect();
                            g.replace_rows(rows);
                            *seen = sig;
                        }
                        g
                    }
                    std::collections::hash_map::Entry::Vacant(e) => &mut e.insert((build(), sig)).0,
                };
                if page_size > 0.0
                    && let Some(ps) = std::num::NonZeroUsize::new(page_size as usize)
                {
                    let _ = grid.set_page_size(ps);
                }
                if let Some(q) = query
                    && q.as_str() != grid.search_query()
                {
                    let _ = grid.set_search(q);
                }
                if let Some(sel) = sel {
                    let _ = grid.select_row(sel as usize);
                }
                frame.render_widget(grid.widget(), area);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-prompts"))]
            "Prompt" => {
                // tui-prompts — an inquirer-style prompt. `kind` picks
                // `text` (default), `password` or `select`. `message`
                // leads the line and `options` lists select choices.
                // `value` binds text input, `selected` the option index.
                // Enter fires `submit`, Esc/Ctrl-C fires `abort`.
                let kind_name = self.prop_text(node, "kind");
                let message = self.prop_text(node, "message");
                let message = if message.is_empty() {
                    self.prop_text(node, "title")
                } else {
                    message
                };
                let binding = if kind_name == "select" {
                    Self::binding_of(node, "selected")
                } else {
                    Self::binding_of(node, "value")
                };
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Prompt, calls, area));
                let focused = self.is_focused(&fpath);
                let k = fpath.to_string();
                if kind_name == "select" {
                    let options: SelectOptionList = self
                        .prop_text(node, "options")
                        .lines()
                        .map(|l| l.trim().to_owned())
                        .filter(|l| !l.is_empty())
                        .collect::<Vec<_>>()
                        .into();
                    let slot = self
                        .prompts
                        .entry(k)
                        .or_insert_with(|| PromptState::Select {
                            state: tui_prompts::SelectState::new(),
                            done: false,
                        });
                    if let PromptState::Select { state, .. } = slot {
                        if focused {
                            state.focus();
                        }
                        SelectPrompt::new(message.into(), options).draw(frame, area, state);
                    }
                } else {
                    let bound = binding.as_ref().map(|p| self.json_text(p));
                    let slot = self.prompts.entry(k).or_insert_with(|| PromptState::Text {
                        state: tui_prompts::TextState::new(),
                        done: false,
                    });
                    if let PromptState::Text { state, done } = slot {
                        if let Some(v) = bound
                            && !*done
                            && state.value() != v
                        {
                            *state.value_mut() = v;
                        }
                        if focused {
                            state.focus();
                        }
                        let mut prompt = TextPrompt::new(message.into());
                        if kind_name == "password" {
                            prompt =
                                prompt.with_render_style(tui_prompts::TextRenderStyle::Password);
                        }
                        prompt.draw(frame, area, state);
                    }
                }
            }
            #[cfg(feature = "ratatui-wireframe")]
            "Wireframe" => {
                // ratatui-wireframe — a rotating wireframe mesh. `model`
                // picks cube (default), tetrahedron or octahedron.
                // `pitch`/`yaw`/`roll` set the view in degrees. A bound
                // `yaw` rotates it like a slider (-180..180).
                if let Some(path) = Self::binding_of(node, "yaw") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Slider, calls, area));
                    self.sliders.push((
                        path,
                        SliderMeta {
                            min: -180.0,
                            max: 180.0,
                            step: 10.0,
                            x: 0,
                            width: 0,
                        },
                    ));
                }
                let model = match self.prop_text(node, "model").as_str() {
                    "tetrahedron" => ratatui_wireframe::model::Model::tetrahedron(),
                    "octahedron" => ratatui_wireframe::model::Model::octahedron(),
                    _ => ratatui_wireframe::model::Model::cube(),
                };
                frame.render_widget(
                    WireframeWidget::new(
                        self.num(node, "pitch", 20.0),
                        self.num(node, "yaw", 20.0),
                        self.num(node, "roll", 0.0),
                    )
                    .model(model)
                    .title(self.prop_text(node, "title"))
                    .color(self.node_style(node).fg.unwrap_or(Color::Cyan)),
                    area,
                );
            }
            #[cfg(feature = "tui-equalizer")]
            "Equalizer" => {
                // tui-equalizer — vertical level bars. `data` lists the
                // band levels 0..1, `brightness` scales them.
                let bands: Vec<tui_equalizer::Band> = self
                    .floats(node, "data")
                    .into_iter()
                    .map(|v| tui_equalizer::Band { value: v })
                    .collect();
                frame.render_widget(
                    tui_equalizer::Equalizer {
                        bands,
                        brightness: self.num(node, "brightness", 1.0),
                    },
                    area,
                );
            }
            #[cfg(feature = "tui-cards")]
            "PlayingCard" => {
                // tui-cards — a playing card face. `rank` takes a name
                // (ace..king) or a number, `suit` takes a name.
                let rank = match self.prop_text(node, "rank").to_lowercase().as_str() {
                    "ace" | "a" | "1" => tui_cards::Rank::Ace,
                    "two" | "2" => tui_cards::Rank::Two,
                    "three" | "3" => tui_cards::Rank::Three,
                    "four" | "4" => tui_cards::Rank::Four,
                    "five" | "5" => tui_cards::Rank::Five,
                    "six" | "6" => tui_cards::Rank::Six,
                    "seven" | "7" => tui_cards::Rank::Seven,
                    "eight" | "8" => tui_cards::Rank::Eight,
                    "nine" | "9" => tui_cards::Rank::Nine,
                    "ten" | "10" => tui_cards::Rank::Ten,
                    "jack" | "j" => tui_cards::Rank::Jack,
                    "queen" | "q" => tui_cards::Rank::Queen,
                    _ => tui_cards::Rank::King,
                };
                let suit = match self.prop_text(node, "suit").to_lowercase().as_str() {
                    "hearts" | "h" => tui_cards::Suit::Hearts,
                    "diamonds" | "d" => tui_cards::Suit::Diamonds,
                    "clubs" | "c" => tui_cards::Suit::Clubs,
                    _ => tui_cards::Suit::Spades,
                };
                frame.render_widget(&tui_cards::Card::new(rank, suit), area);
            }
            #[cfg(feature = "ratatui-hypertile")]
            "Hypertile" => {
                // ratatui-hypertile — a BSP tiling. Each child owns one
                // pane. Arrows move pane focus, `Ctrl-<arrow>` splits the
                // focused pane, `Ctrl-x` closes it. `selected` binds the
                // focused pane index.
                let binding = Self::binding_of(node, "selected");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                let kids = self.expand_kids(&node.children);
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Hypertile, calls, area));
                let need = kids.len().max(1);
                let gap = self.num(node, "gap", 0.0).max(0.0) as u16;
                if self.hypertiles.get(&key).map(|(n, _)| *n) != Some(need) {
                    let mut tile = ratatui_hypertile::Hypertile::builder()
                        .with_gap(gap)
                        .with_focus_highlight(true)
                        .build();
                    while tile.panes().len() < need {
                        let dir = if tile.panes().len().is_multiple_of(2) {
                            Direction::Vertical
                        } else {
                            Direction::Horizontal
                        };
                        if tile.split_focused(dir).is_err() {
                            break;
                        }
                    }
                    self.hypertiles.insert(key.clone(), (need, tile));
                }
                let zfrom = self.zones.len();
                let ffrom = self.focusables.len();
                let bufs: Vec<TuiBuffer> = kids
                    .iter()
                    .map(|k| self.child_buffer(k, path, area.width.max(4), area.height.max(4)))
                    .collect();
                // Child buffers capture zones and focusables at buffer
                // coordinates, not pane coordinates — drop them like
                // `WidgetTable` does.
                self.zones.truncate(zfrom);
                self.focusables.truncate(ffrom);
                let Some((_, tile)) = self.hypertiles.get_mut(&key) else {
                    return;
                };
                let mut i = 0usize;
                frame.render_stateful_widget(
                    ratatui_hypertile::HypertileWidget::new(move |pane, buf| {
                        if let Some(child) = bufs.get(i) {
                            ratatui::widgets::Widget::render(
                                BufWidget::new(child.clone()),
                                pane.rect,
                                buf,
                            );
                        }
                        if pane.is_focused {
                            ratatui::widgets::Widget::render(
                                Block::default()
                                    .borders(Borders::ALL)
                                    .border_style(Style::default().fg(Color::Cyan)),
                                pane.rect,
                                buf,
                            );
                        }
                        i += 1;
                    }),
                    area,
                    tile,
                );
            }
            #[cfg(feature = "rataflow")]
            "Flow" => {
                // rataflow — a draggable, zoomable node graph. `edges`
                // lists `a>b` pairs one per line, `direction` picks the
                // layout axis. Arrows move the node highlight, Enter
                // selects. `selected` binds the node id.
                let binding = Self::binding_of(node, "selected");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                let edges_text = self.prop_text(node, "edges");
                let dir = self.prop_text(node, "direction");
                let sig = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    edges_text.hash(&mut h);
                    dir.hash(&mut h);
                    h.finish()
                };
                if self.flow_sigs.get(&key) != Some(&sig) {
                    let pairs: Vec<(&str, &str)> = edges_text
                        .lines()
                        .filter_map(|l| {
                            l.split_once("->")
                                .or_else(|| l.split_once('>'))
                                .map(|(a, b)| (a.trim(), b.trim()))
                        })
                        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
                        .collect();
                    let layout = if dir == "horizontal" {
                        rataflow::Sugiyama::horizontal()
                    } else {
                        rataflow::Sugiyama::vertical()
                    };
                    match rataflow::Flow::from_edges(&pairs, layout) {
                        Ok(flow) => {
                            self.flows.insert(key.clone(), flow);
                            self.flow_sigs.insert(key.clone(), sig);
                        }
                        Err(e) => {
                            frame.render_widget(
                                Paragraph::new(format!("Flow: {e}"))
                                    .style(Style::default().fg(Color::DarkGray)),
                                area,
                            );
                            return;
                        }
                    }
                }
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Flow, calls, area));
                let Some(flow) = self.flows.get_mut(&key) else {
                    return;
                };
                frame.render_widget(flow, area);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-3d"))]
            "Viewport3D" => {
                // ratatui-3d — a shaded 3D viewport. `shape` picks cube
                // (default), sphere or plane, `mode` the raster (halfblock,
                // braille, ascii). `yaw`/`pitch`/`distance` aim the
                // camera. A bound `yaw` orbits it like a slider.
                if let Some(path) = Self::binding_of(node, "yaw") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Slider, calls, area));
                    self.sliders.push((
                        path,
                        SliderMeta {
                            min: -180.0,
                            max: 180.0,
                            step: 10.0,
                            x: 0,
                            width: 0,
                        },
                    ));
                }
                let mesh = match self.prop_text(node, "shape").as_str() {
                    "sphere" => primitives::sphere(16, 24),
                    "plane" => primitives::plane(),
                    _ => primitives::cube(),
                };
                let mut scene = Scene::new();
                scene
                    .add_object(SceneObject::new(mesh))
                    .add_light(ratatui_3d::Light::ambient(
                        ratatui_3d::Rgb(255, 255, 255),
                        0.6,
                    ));
                let yaw = self.num(node, "yaw", 30.0).to_radians() as f32;
                let pitch = self.num(node, "pitch", 20.0).to_radians() as f32;
                let dist = self.num(node, "distance", 5.0).max(0.5) as f32;
                let camera = Camera {
                    position: ratatui_3d::prelude::Vec3::new(
                        dist * yaw.sin() * pitch.cos(),
                        dist * pitch.sin(),
                        dist * yaw.cos() * pitch.cos(),
                    ),
                    ..Camera::default()
                };
                let mode = match self.prop_text(node, "mode").as_str() {
                    "braille" => RenderMode::Braille,
                    "ascii" => RenderMode::Ascii,
                    _ => RenderMode::HalfBlock,
                };
                let title = self.prop_text(node, "title");
                let mut w = Viewport3DStatic::new(&scene, camera).render_mode(mode);
                if !title.is_empty() {
                    w = w.block(Block::default().borders(Borders::ALL).title(title));
                }
                frame.render_widget(w, area);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-tournament"))]
            "Bracket" => {
                // ratatui-tournament — an elimination bracket. `matches`
                // lists `stage|label|home|away|score|winner` rows, one
                // match per line. `stage` sets the column.
                let matches: Vec<ratatui_tournament::BracketMatch> = self
                    .prop_text(node, "matches")
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        let mut c = l.split('|').map(str::trim);
                        ratatui_tournament::BracketMatch {
                            stage_rank: c.next().and_then(|s| s.parse().ok()).unwrap_or(1),
                            label: c.next().unwrap_or_default().to_owned(),
                            home: c.next().unwrap_or_default().to_owned(),
                            away: c.next().unwrap_or_default().to_owned(),
                            score: c.next().unwrap_or("vs").to_owned(),
                            winner: c.next().filter(|s| !s.is_empty()).map(str::to_owned),
                            completed: false,
                            pending_text: None,
                        }
                    })
                    .collect();
                let title = self.prop_text(node, "title");
                let w = TournamentBracket::new(&matches);
                if title.is_empty() {
                    frame.render_widget(w, area);
                } else {
                    let block = Block::default().borders(Borders::ALL).title(title);
                    let inner = block.inner(area);
                    frame.render_widget(block, area);
                    frame.render_widget(w, inner);
                }
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "tui-dialog"))]
            "TextDialog" => {
                // tui-dialog — a text-entry box. `open` displays it. Typing
                // edits the draft, Enter submits it into `value` and
                // fires `submit`, Esc fires `abort`. `title` and
                // `title-bottom` label the frame.
                let vbind = Self::binding_of(node, "value");
                let obind = Self::binding_of(node, "open");
                let fpath = vbind.clone().or_else(|| obind.clone()).unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                let open = obind
                    .as_ref()
                    .and_then(|p| self.lookup(p))
                    .and_then(Json::as_bool)
                    .unwrap_or_else(|| self.boolean(node, "open", false));
                let t = self.prop_text(node, "title");
                let b = self.prop_text(node, "title-bottom");
                let calls = self.calls_for(node);
                let d = self.text_dialogs.entry(key.clone()).or_default();
                d.open = open;
                if d.open {
                    // Like `Dialog` — the box only owns a focus slot and
                    // keys while it is open.
                    self.focusables
                        .push((fpath.clone(), FocusKind::TextDialog, calls, area));
                    self.dialog_meta.insert(key, (vbind, obind));
                    if !t.is_empty() {
                        d.title_top(&t);
                    }
                    if !b.is_empty() {
                        d.title_bottom(&b);
                    }
                    frame.render_widget(d.clone(), area);
                }
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "edtui"))]
            "VimEditor" => {
                // edtui — a modal editor buffer. `text` seeds the lines
                // once, `mode` picks vim (default) or emacs keys,
                // `numbers` draws a gutter. `value` binds the text.
                let binding = Self::binding_of(node, "value");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                if !self.vim_editors.contains_key(&key) {
                    let seed = binding
                        .as_ref()
                        .map(|p| self.json_text(p))
                        .unwrap_or_else(|| self.prop_text(node, "text"));
                    let state = edtui::EditorState::new(edtui::Lines::from(seed.as_str()));
                    let handler = if self.prop_text(node, "mode") == "emacs" {
                        edtui::EditorEventHandler::emacs_mode()
                    } else {
                        edtui::EditorEventHandler::vim_mode()
                    };
                    self.vim_editors.insert(key.clone(), (state, handler));
                }
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::VimEditor, calls, area));
                let focused = self.is_focused(&fpath);
                let numbers = self.boolean(node, "numbers", false);
                let title = self.prop_text(node, "title");
                let mut block = Block::default();
                if !title.is_empty() {
                    block = block.borders(Borders::ALL).title(title);
                }
                if focused {
                    block = block.border_style(Style::default().fg(Color::Cyan));
                }
                let inner = block.inner(area);
                frame.render_widget(block, area);
                let Some((state, _)) = self.vim_editors.get_mut(&key) else {
                    return;
                };
                let mut view = edtui::EditorView::new(state);
                if numbers {
                    view = view.line_numbers(edtui::LineNumbers::Absolute);
                }
                frame.render_widget(view, inner);
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-cheese"))]
            "Paginator" => {
                // ratatui-cheese — a pager control. `total` and
                // `per-page` size it, `mode` picks dots or `2/10`
                // numerals. `page` binds the index — Left/Right move it.
                let total = self.num(node, "total", 0.0).max(0.0) as usize;
                let per = self.num(node, "per-page", 10.0).max(1.0) as usize;
                let binding = Self::binding_of(node, "page");
                let fpath = binding.clone().unwrap_or_else(|| {
                    Path(
                        path.split('.')
                            .filter_map(|s| s.parse::<usize>().ok().map(PathSegment::Index))
                            .collect(),
                    )
                });
                let key = fpath.to_string();
                let calls = self.calls_for(node);
                self.focusables
                    .push((fpath.clone(), FocusKind::Pager, calls, area));
                let bound_page = binding
                    .as_ref()
                    .and_then(|p| self.lookup(p))
                    .and_then(Json::as_u64);
                let mode_name = self.prop_text(node, "mode");
                let state = self
                    .paginators
                    .entry(key)
                    .or_insert_with(|| ratatui_cheese::paginator::PaginatorState::new(total, per));
                state.set_total_items(total);
                if let Some(p) = bound_page {
                    while state.page() < p as usize && !state.on_last_page() {
                        state.next_page();
                    }
                    while state.page() > p as usize && !state.on_first_page() {
                        state.prev_page();
                    }
                }
                let mode = match mode_name.as_str() {
                    "arabic" | "numbers" => ratatui_cheese::paginator::PaginatorMode::Arabic,
                    _ => ratatui_cheese::paginator::PaginatorMode::Dots,
                };
                frame.render_stateful_widget(
                    ratatui_cheese::paginator::Paginator::default().mode(mode),
                    area,
                    state,
                );
            }
            #[cfg(all(not(target_arch = "wasm32"), feature = "ratatui-cheese"))]
            "KeyHelp" => {
                // ratatui-cheese — a shortcut help bar. `bindings` lists
                // `key: description` lines, a blank line starts a new
                // column group. `full` draws every group.
                let text = self.prop_text(node, "bindings");
                let groups: Vec<Vec<ratatui_cheese::help::Binding>> = text
                    .split("\n\n")
                    .map(|g| {
                        g.lines()
                            .filter_map(|l| {
                                l.split_once(':').map(|(k, d)| {
                                    ratatui_cheese::help::Binding::new(k.trim(), d.trim())
                                })
                            })
                            .collect()
                    })
                    .filter(|g: &Vec<ratatui_cheese::help::Binding>| !g.is_empty())
                    .collect();
                let w = ratatui_cheese::help::Help::default()
                    .binding_groups(groups)
                    .show_all(self.boolean(node, "full", true));
                frame.render_widget(w, area);
            }
            #[cfg(feature = "ratatui-diff")]
            "Diff" => {
                // ratatui-diff — navigable unified or split diff
                // (#204, #213). `patch` parses a unified or
                // multi-file patch. `from`/`to` compare two texts
                // with a `context` radius. `mode: split` draws
                // side-by-side panes. A bound `hunk` scrolls to a
                // hunk on arrows and fires `select`. A bound
                // `offset` scrolls display rows.
                let p = self.prop_text(node, "patch");
                let (from, to) = (self.prop_text(node, "from"), self.prop_text(node, "to"));
                let ctx = self.num(node, "context", 3.0).max(0.0) as usize;
                let sig = format!("{p}\u{1}{from}\u{1}{to}\u{1}{ctx}");
                let key = path.to_string();
                if self.diffs.get(&key).is_none_or(|e| e.sig != sig) {
                    let built = if p.is_empty() {
                        Ok(ratatui_diff::DiffDocument::compare(&from, &to, ctx))
                    } else {
                        ratatui_diff::DiffDocument::parse(&p)
                    };
                    match built {
                        Ok(doc) => {
                            let entry =
                                self.diffs.entry(key.clone()).or_insert_with(|| DiffCache {
                                    sig: String::new(),
                                    doc: doc.clone(),
                                    state: ratatui_diff::DiffState::new(),
                                    applied: None,
                                });
                            entry.sig = sig;
                            entry.doc = doc;
                            entry.applied = None;
                        }
                        Err(e) => {
                            let msg = format!("diff parse error: {}", e.message());
                            frame.render_widget(
                                Paragraph::new(msg).style(Style::default().fg(Color::Red)),
                                area,
                            );
                        }
                    }
                }
                // Read every prop first — the cache borrow below
                // excludes `self` calls.
                let off_path = Self::binding_of(node, "offset");
                let want_off = self.num(node, "offset", 0.0).max(0.0) as isize;
                let hunk_path = Self::binding_of(node, "hunk");
                let chosen = node
                    .props
                    .iter()
                    .any(|(k, _)| k == "hunk")
                    .then(|| self.num(node, "hunk", 0.0).max(0.0) as usize);
                let calls =
                    (off_path.is_some() || hunk_path.is_some()).then(|| self.calls_for(node));
                let title = self.prop_text(node, "title");
                let theme = match self.prop_text(node, "theme").as_str() {
                    "light" => ratatui_diff::DiffTheme::light(),
                    "aardvark-ink" => ratatui_diff::DiffTheme::aardvark_ink(),
                    _ => ratatui_diff::DiffTheme::dark(),
                };
                let mode = if self.prop_text(node, "mode") == "split" {
                    ratatui_diff::ViewMode::Split
                } else {
                    ratatui_diff::ViewMode::Unified
                };
                let numbers = self.boolean(node, "numbers", true);
                let words = self.boolean(node, "word-highlights", true);
                let wrap = self.boolean(node, "wrap", false);
                let ws = self.boolean(node, "whitespace", false);
                let tab = self.num(node, "tab-width", 4.0).max(1.0) as usize;
                let sticky = self.boolean(node, "sticky-headers", false);
                let stats = self.boolean(node, "stats", false);
                let fold = self.num(node, "fold", -1.0);
                let mut scroll_max = 0usize;
                if let Some(entry) = self.diffs.get_mut(&key) {
                    if off_path.is_some() {
                        let delta = want_off - entry.state.offset() as isize;
                        if delta != 0 {
                            entry.state.scroll_lines(delta);
                        }
                    }
                    if let Some(i) = chosen
                        && entry.applied != Some(i)
                    {
                        let mut n = 0usize;
                        let mut pos = None;
                        'files: for (f, file) in entry.doc.files().iter().enumerate() {
                            for h in &file.hunks {
                                if n == i {
                                    let (side, line) = if h.new.is_empty() {
                                        (ratatui_diff::Side::Old, h.old.start)
                                    } else {
                                        (ratatui_diff::Side::New, h.new.start)
                                    };
                                    pos = Some(ratatui_diff::SourcePosition {
                                        file: f,
                                        side,
                                        line: line.max(1),
                                    });
                                    break 'files;
                                }
                                n += 1;
                            }
                        }
                        // The first render has no layout yet —
                        // `scroll_to_source` declines until then and
                        // the next frame retries.
                        if let Some(pos) = pos
                            && entry.state.scroll_to_source(pos)
                        {
                            entry.applied = Some(i);
                        }
                    }
                    let inner = if title.is_empty() {
                        area
                    } else {
                        let b = Block::default().borders(Borders::ALL).title(title);
                        let i = b.inner(area);
                        frame.render_widget(b, area);
                        i
                    };
                    let mut w = ratatui_diff::Diff::new(&entry.doc)
                        .mode(mode)
                        .theme(theme)
                        .line_numbers(numbers)
                        .word_highlights(words)
                        .wrap(wrap)
                        .whitespace(ws)
                        .tab_width(tab)
                        .sticky_file_headers(sticky)
                        .show_stats(stats);
                    if fold >= 0.0 {
                        w = w.context_lines(Some(fold as usize));
                    }
                    frame.render_stateful_widget(&w, inner, &mut entry.state);
                    scroll_max = entry
                        .state
                        .row_count()
                        .saturating_sub(inner.height as usize);
                }
                if let Some(bp) = off_path {
                    self.focusables.push((
                        bp.clone(),
                        FocusKind::Scroll,
                        calls.clone().unwrap_or_default(),
                        area,
                    ));
                    self.scroll_meta.push((
                        bp,
                        ScrollMeta {
                            max: scroll_max as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                if let Some(bp) = hunk_path {
                    self.focusables
                        .push((bp, FocusKind::Select, calls.unwrap_or_default(), area));
                }
            }
            "Buffer" => {
                // App-owned text buffer (#204 gap 5) — the doc supplies
                // everything the view paints. `lines` (or `value`)
                // carries the rows, `cursor` marks the caret cell,
                // `selection` highlights a range, `markers` fill a
                // git/diagnostic gutter, `numbers` adds a number
                // column and `offset` scrolls like `Log`.
                let tab = self.num(node, "tab-width", 4.0).max(1.0) as usize;
                let base = self.node_style(node);
                let mut rows: Vec<Vec<(char, Style)>> = Vec::new();
                match node
                    .props
                    .iter()
                    .find(|(k, _)| k == "lines")
                    .map(|(_, v)| v)
                {
                    Some(Value::List(items)) => {
                        rows = items
                            .iter()
                            .map(|v| self.buffer_row(v, base, tab))
                            .collect();
                    }
                    Some(Value::Binding { path, .. }) => {
                        if let Some(Json::Array(items)) = self.lookup(path) {
                            rows = items
                                .iter()
                                .map(|j| self.buffer_row_json(j, base, tab))
                                .collect();
                        }
                    }
                    _ => {}
                }
                if rows.is_empty() {
                    let text = self.prop_text(node, "value");
                    rows = text
                        .split('\n')
                        .map(|l| Self::expand_text(l, base, tab))
                        .collect();
                }
                // `markers` → one glyph per line, last wins.
                let mut marks: std::collections::HashMap<usize, (char, Style, Option<Color>)> =
                    std::collections::HashMap::new();
                match node
                    .props
                    .iter()
                    .find(|(k, _)| k == "markers")
                    .map(|(_, v)| v)
                {
                    Some(Value::List(items)) => {
                        for m in items.iter().filter_map(|v| self.mark_of(v)) {
                            marks.insert(m.0, (m.1, m.2, m.3));
                        }
                    }
                    Some(Value::Binding { path, .. }) => {
                        if let Some(Json::Array(items)) = self.lookup(path) {
                            for m in items.iter().filter_map(|j| self.mark_json(j)) {
                                marks.insert(m.0, (m.1, m.2, m.3));
                            }
                        }
                    }
                    _ => {}
                }
                let has_marks = !marks.is_empty();
                let numbers = self.boolean(node, "numbers", false);
                let digits = rows.len().max(1).to_string().len() as u16;
                let text_x =
                    area.x + u16::from(has_marks) * 2 + if numbers { digits + 1 } else { 0 };
                let gutter = self
                    .prop_style(node, "gutter-style")
                    .unwrap_or_else(|| Style::default().fg(Color::DarkGray));
                let sel_style = self
                    .prop_style(node, "selection-style")
                    .unwrap_or_else(|| Style::default().bg(Color::Rgb(38, 79, 120)));
                let cur_style = self
                    .prop_style(node, "cursor-style")
                    .unwrap_or_else(|| Style::default().add_modifier(Modifier::REVERSED));
                let cursor = node
                    .props
                    .iter()
                    .find(|(k, _)| k == "cursor")
                    .and_then(|(_, v)| self.cursor_of(v));
                let selection = node
                    .props
                    .iter()
                    .find(|(k, _)| k == "selection")
                    .and_then(|(_, v)| self.sel_of(v));
                // `offset` — first drawn row. Bound, it takes focus for
                // arrow/PageUp/PageDown scroll like `Log`.
                let off = self.num(node, "offset", 0.0).max(0.0) as usize;
                if let Some(path) = Self::binding_of(node, "offset") {
                    let calls = self.calls_for(node);
                    self.focusables
                        .push((path.clone(), FocusKind::Scroll, calls, area));
                    let last = rows.len().saturating_sub(area.height as usize);
                    self.scroll_meta.push((
                        path,
                        ScrollMeta {
                            max: last as u64,
                            horizontal: false,
                            track: false,
                        },
                    ));
                }
                let buf = frame.buffer_mut();
                for i in 0..area.height as usize {
                    let r = off + i;
                    if r >= rows.len() {
                        break;
                    }
                    let y = area.y + i as u16;
                    let mut x = area.x;
                    if has_marks {
                        let (ch, st) = marks.get(&r).map(|m| (m.0, m.1)).unwrap_or((' ', gutter));
                        if let Some(c) = buf.cell_mut((x, y)) {
                            c.set_char(ch);
                            c.set_style(st);
                        }
                        x += 2;
                    }
                    if numbers {
                        let s = format!("{:>w$} ", r + 1, w = digits as usize);
                        for c in s.chars() {
                            if let Some(cell) = buf.cell_mut((x, y)) {
                                cell.set_char(c);
                                cell.set_style(gutter);
                            }
                            x += 1;
                        }
                    }
                    let line_bg = marks.get(&r).and_then(|m| m.2);
                    for (col, &(ch, base_st)) in rows[r].iter().enumerate() {
                        let x = text_x + col as u16;
                        if x >= area.right() {
                            break;
                        }
                        let mut st = base_st;
                        if let Some(b) = line_bg {
                            st = st.bg(b);
                        }
                        if let Some(((sr, sc), (er, ec))) = selection {
                            let in_sel = (r > sr && r < er)
                                || (r == sr && r == er && col >= sc && col < ec)
                                || (r == sr && r != er && col >= sc)
                                || (r == er && r != sr && col < ec);
                            if in_sel {
                                st = st.patch(sel_style);
                            }
                        }
                        if let Some(c) = buf.cell_mut((x, y)) {
                            c.set_char(ch);
                            c.set_style(st);
                        }
                    }
                }
                // The caret cell — a style patch on the cell under
                // `cursor`, clamped to the line end. `show: false`
                // hides it.
                if let Some((cr, cc, show)) = cursor
                    && show
                    && cr >= off
                    && cr < off + area.height as usize
                {
                    let len = rows.get(cr).map(|r| r.len()).unwrap_or(0);
                    let x = text_x + cc.min(len) as u16;
                    let y = area.y + (cr - off) as u16;
                    if x < area.right()
                        && let Some(c) = buf.cell_mut((x, y))
                    {
                        c.set_style(c.style().patch(cur_style));
                    }
                }
            }
            _ => {
                frame.render_widget(
                    Paragraph::new(format!("{} — no ratatui renderer", node.element.name))
                        .style(Style::default().fg(Color::DarkGray)),
                    area,
                );
            }
        }
    }

    /// Renders a node's children into an offscreen buffer through a
    /// scratch TestBackend terminal — the same path as the live frame.
    /// Popup bodies and WidgetList items draw this way.
    #[cfg(feature = "tui-popup")]
    fn children_buffer(&mut self, node: &Node, path: &str, w: u16, h: u16) -> TuiBuffer {
        let mut term = Terminal::new(TestBackend::new(w.max(1), h.max(1))).expect("test backend");
        let _ = term.draw(|f| self.render_children(node, path, f.area(), f, Direction::Vertical));
        term.backend().buffer().clone()
    }

    /// One child into an offscreen buffer — the WidgetList item path.
    #[cfg(any(
        feature = "tui-widget-list",
        feature = "ratatui-widgettable",
        feature = "ratatui-hypertile"
    ))]
    fn child_buffer(&mut self, node: &Node, path: &str, w: u16, h: u16) -> TuiBuffer {
        let mut term = Terminal::new(TestBackend::new(w.max(1), h.max(1))).expect("test backend");
        let _ = term.draw(|f| self.render_node(node, path, f.area(), f));
        term.backend().buffer().clone()
    }

    /// Re-anchors zones and focusable rects captured during an offscreen
    /// child render — `zfrom`/`ffrom` are the vec lengths at capture time.
    #[cfg(any(
        feature = "tui-popup",
        feature = "tui-widget-list",
        feature = "ratatui-widgettable"
    ))]
    fn translate_zones(&mut self, zfrom: usize, ffrom: usize, dx: u16, dy: u16) {
        for (_, r) in self.zones.iter_mut().skip(zfrom) {
            r.x = r.x.saturating_add(dx);
            r.y = r.y.saturating_add(dy);
        }
        for (_, _, _, r) in self.focusables.iter_mut().skip(ffrom) {
            r.x = r.x.saturating_add(dx);
            r.y = r.y.saturating_add(dy);
        }
    }

    /// `Tree` content → `TreeItem`s plus every identifier path (for
    /// all-open seeding). `TreeItem` children nest structurally. An `items`
    /// prop parses indented text — two spaces or a tab per depth.
    /// Identifiers are `id` props, else the row text.
    #[cfg(feature = "tui-tree-widget")]
    fn tree_items(&mut self, node: &Node) -> (Vec<TreeItem<'static, String>>, Vec<Vec<String>>) {
        let mut opens = Vec::new();
        let kids = self.expand_kids(&node.children);
        if kids.iter().any(|c| c.element.name == "TreeItem") {
            let items = kids
                .iter()
                .filter(|c| c.element.name == "TreeItem")
                .map(|c| self.tree_item(c, &mut Vec::new(), &mut opens))
                .collect();
            return (items, opens);
        }
        let lines: Vec<(usize, String)> = self
            .prop_text(node, "items")
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let depth: usize = l
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .map(|c| if c == '\t' { 2 } else { 1 })
                    .sum::<usize>()
                    / 2;
                (depth, l.trim().to_string())
            })
            .collect();
        let mut i = 0;
        let items = Self::tree_level(&lines, &mut i, 0, &mut Vec::new(), &mut opens);
        (items, opens)
    }

    /// One depth of the indented `items` lines → `TreeItem`s — deeper lines
    /// attach under the row above them.
    #[cfg(feature = "tui-tree-widget")]
    fn tree_level(
        lines: &[(usize, String)],
        i: &mut usize,
        depth: usize,
        prefix: &mut Vec<String>,
        opens: &mut Vec<Vec<String>>,
    ) -> Vec<TreeItem<'static, String>> {
        let mut out = Vec::new();
        while let Some((d, text)) = lines.get(*i) {
            if *d < depth {
                break;
            }
            *i += 1;
            prefix.push(text.clone());
            opens.push(prefix.clone());
            let kids = if lines.get(*i).is_some_and(|(d2, _)| *d2 > depth) {
                Self::tree_level(lines, i, depth + 1, prefix, opens)
            } else {
                Vec::new()
            };
            prefix.pop();
            let item = if kids.is_empty() {
                TreeItem::new_leaf(text.clone(), text.clone())
            } else {
                TreeItem::new(text.clone(), text.clone(), kids)
                    .unwrap_or_else(|_| TreeItem::new_leaf(text.clone(), text.clone()))
            };
            out.push(item);
        }
        out
    }

    /// A `TreeItem` element → the widget item — `id` or the text is the
    /// identifier, nested `TreeItem` children attach under it.
    #[cfg(feature = "tui-tree-widget")]
    fn tree_item(
        &mut self,
        node: &Node,
        prefix: &mut Vec<String>,
        opens: &mut Vec<Vec<String>>,
    ) -> TreeItem<'static, String> {
        let text = self.node_text(node);
        let id = self.prop_text(node, "id");
        let id = if id.is_empty() { text.clone() } else { id };
        prefix.push(id.clone());
        opens.push(prefix.clone());
        let kids: Vec<TreeItem<String>> = {
            let expanded = self.expand_kids(&node.children);
            expanded
                .iter()
                .filter(|c| c.element.name == "TreeItem")
                .map(|c| self.tree_item(c, prefix, opens))
                .collect()
        };
        prefix.pop();
        if kids.is_empty() {
            TreeItem::new_leaf(id, text)
        } else {
            TreeItem::new(id.clone(), text.clone(), kids)
                .unwrap_or_else(|_| TreeItem::new_leaf(id, text))
        }
    }

    /// A style entry's numeric value and unit — `"40px"`, `30%`, `2fr` or a
    /// bare number all parse. Bound and interpolated values resolve through
    /// `lookup` first, so a bound string still picks up its unit. The unit
    /// picks the `Constraint` kind.
    fn style_num(&self, entries: &forge_spec::Entries, name: &str) -> Option<(f64, Option<Unit>)> {
        entries
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| match v {
                Value::Number { value, unit } => Some((*value, *unit)),
                Value::String(s) => Self::num_unit(s),
                Value::Binding { path, .. } => match self.lookup(path) {
                    Some(Json::Number(n)) => n.as_f64().map(|v| (v, None)),
                    Some(Json::String(s)) => Self::num_unit(s),
                    _ => None,
                },
                Value::Interpolated(_) => Self::num_unit(&self.text_of(v)),
                _ => None,
            })
    }

    /// `"40px"`, `"30%"`, `"2fr"` or a bare number string → value and unit.
    fn num_unit(s: &str) -> Option<(f64, Option<Unit>)> {
        let s = s.trim();
        let (num, unit) = if let Some(n) = s.strip_suffix("px") {
            (n, Some(Unit::Px))
        } else if let Some(n) = s.strip_suffix('%') {
            (n, Some(Unit::Percent))
        } else if let Some(n) = s.strip_suffix("fr") {
            (n, Some(Unit::Fr))
        } else {
            (s, None)
        };
        num.trim().parse::<f64>().ok().map(|v| (v, unit))
    }

    /// The `Constraint` one child earns along `dir`: an explicit `width` or
    /// `height` fixes it. `min`/`max` bound it and `flex` shares the
    /// leftover. A child with none of them takes an equal `Fill` share.
    fn child_constraint(&self, node: &Node, dir: Direction) -> Constraint {
        let (size, min, max) = if dir == Direction::Horizontal {
            ("width", "min-width", "max-width")
        } else {
            ("height", "min-height", "max-height")
        };
        let fill = |n: f64| Constraint::Fill(n.max(1.0) as u16);
        // `Spacer`'s `size` prop is its extent — no style entry needed.
        if node.element.name == "Spacer"
            && let Some((_, Value::Number { value, .. })) =
                node.props.iter().find(|(k, _)| k == "size")
        {
            return Constraint::Length((*value).max(0.0) as u16);
        }
        if let Some((v, unit)) = self.style_num(&node.style, size) {
            return match unit {
                Some(Unit::Percent) => Constraint::Percentage(v as u16),
                Some(Unit::Fr) => fill(v),
                _ => Constraint::Length(v as u16),
            };
        }
        if let Some((v, _)) = self.style_num(&node.style, min) {
            return Constraint::Min(v as u16);
        }
        if let Some((v, _)) = self.style_num(&node.style, max) {
            return Constraint::Max(v as u16);
        }
        if let Some((v, _)) = self.style_num(&node.style, "flex") {
            return fill(v);
        }
        Constraint::Fill(1)
    }

    /// Splits `area` into one chunk per child along `direction` and renders
    /// each child, honoring `width`/`height`/`flex`/`min-*`/`max-*` style
    /// entries — children without one take an equal `Fill` share.
    fn render_children(
        &mut self,
        node: &Node,
        path: &str,
        area: Rect,
        frame: &mut Frame,
        dir: Direction,
    ) {
        let expanded = self.expand_kids(&node.children);
        let constraints: Vec<Constraint> = expanded
            .iter()
            .map(|c| self.child_constraint(c, dir))
            .collect();
        let chunks = Layout::default()
            .direction(dir)
            .constraints(constraints)
            .split(area);
        for (i, (child, chunk)) in expanded.iter().zip(chunks.iter()).enumerate() {
            self.render_node(child, &format!("{path}.{i}"), *chunk, frame);
        }
    }
}

/// An offscreen-rendered child buffer as a `Widget` — Popup bodies and
/// WidgetList items draw through `render_node` first, then blit.
#[cfg(any(
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable",
    feature = "ratatui-hypertile"
))]
struct BufWidget {
    buf: TuiBuffer,
}

#[cfg(any(
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable",
    feature = "ratatui-hypertile"
))]
impl BufWidget {
    fn new(buf: TuiBuffer) -> Self {
        Self { buf }
    }
}

#[cfg(feature = "tui-popup")]
impl tui_popup::KnownSize for BufWidget {
    fn width(&self) -> usize {
        self.buf.area.width as usize
    }
    fn height(&self) -> usize {
        self.buf.area.height as usize
    }
}

#[cfg(any(
    feature = "tui-popup",
    feature = "tui-widget-list",
    feature = "ratatui-widgettable",
    feature = "ratatui-hypertile"
))]
impl ratatui::widgets::Widget for BufWidget {
    fn render(self, area: Rect, buf: &mut TuiBuffer) {
        for y in 0..self.buf.area.height.min(area.height) {
            for x in 0..self.buf.area.width.min(area.width) {
                if let (Some(s), Some(d)) = (
                    self.buf.cell((x, y)),
                    buf.cell_mut((area.x + x, area.y + y)),
                ) {
                    *d = s.clone();
                }
            }
        }
    }
}

/// A `forge_term` cell color → a ratatui `Color`. The terminal's
/// default fg/bg fall back to `default` — the node's own style color.
#[cfg(feature = "forge-term")]
fn term_color(c: forge_term::CellColor, default: Color) -> Color {
    match c {
        forge_term::CellColor::Foreground | forge_term::CellColor::Background => default,
        forge_term::CellColor::Indexed(i) => Color::Indexed(i),
        forge_term::CellColor::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

/// `if:`'s truthiness — numbers, strings, arrays and nulls all have a
/// sense in the doc language (the same contract as the GPUI twin).
fn json_truthy(v: &Json) -> bool {
    match v {
        Json::Bool(b) => *b,
        Json::Null => false,
        Json::Number(n) => n.as_f64() != Some(0.0),
        Json::String(s) => !s.is_empty(),
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
    }
}

/// A resolved `Json` back to a `Value` literal — the shape `bake_scope`
/// writes when a scope binding becomes concrete.
fn literal(v: Json) -> Value {
    match v {
        Json::Bool(b) => Value::Bool(b),
        Json::Number(n) => Value::Number {
            value: n.as_f64().unwrap_or_default(),
            unit: None,
        },
        Json::Array(items) => Value::List(items.into_iter().map(literal).collect()),
        Json::Object(map) => Value::Map(map.into_iter().map(|(k, v)| (k, literal(v))).collect()),
        _ => Value::String(v.as_str().unwrap_or_default().to_owned()),
    }
}

/// ANSI color names → ratatui `Color`. Keeps the GPUI base's named-hue set
/// where a terminal color exists.
fn ansi_color(word: &str) -> Option<Color> {
    Some(match word {
        "black" => Color::Black,
        "white" => Color::White,
        "red" => Color::Red,
        "orange" => Color::LightRed,
        "yellow" => Color::Yellow,
        "green" => Color::Green,
        "teal" | "cyan" => Color::Cyan,
        "blue" | "indigo" => Color::Blue,
        "magenta" | "purple" | "violet" => Color::Magenta,
        "pink" => Color::LightMagenta,
        "gray" | "grey" => Color::Gray,
        "darkgray" | "dark_gray" | "dark-grey" => Color::DarkGray,
        _ => return None,
    })
}

/// `date` prop — `"YYYY-MM"` or `"YYYY-MM-DD"`. Day defaults to the 1st.
#[cfg(feature = "time")]
fn parse_date(text: &str) -> Option<time::Date> {
    let mut parts = text.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next().map_or(Ok(1), |d| d.parse()).ok()?;
    time::Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()
}

/// The interactivity a focused element accepts. Input = text editing.
/// Bool = toggle (Checkbox/Switch). Select = arrow navigation (List/Tabs).
/// Action = fire `click` on Enter/Space/down (Button).
/// Scroll = wheel/keys/track-click move a bound offset (Scrollbar/Log).
/// Tree = arrows navigate/fold, Enter toggles, clicks pick a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusKind {
    Input,
    Bool,
    Select,
    Action,
    Scroll,
    Tree,
    Slider,
    Dialog,
    TextArea,
    /// A `CodeEditor` — keys map to its `Action`s so cursor, selection,
    /// indent and scroll all live inside the widget.
    CodeEditor,
    /// A `Picker` — typed keys edit the `query`, arrows move the
    /// highlight, Enter commits the highlighted item.
    Picker,
    /// A `MenuBar` — arrows walk the menu tree, Enter dives or selects,
    /// Esc pops a level.
    Menu,
    /// A `HexView` — arrows move the byte cursor, the wheel scrolls.
    Hex,
    /// A `FileTree` — keys map to `ratatui-explorer`'s `Input` enum.
    #[cfg(not(target_arch = "wasm32"))]
    Explorer,
    /// A `DataGrid` — keys forward to `ratagrid` as crossterm events.
    #[cfg(not(target_arch = "wasm32"))]
    Grid,
    /// A `Prompt` — keys forward to `tui-prompts` state handlers.
    #[cfg(not(target_arch = "wasm32"))]
    Prompt,
    /// A `Flow` — keys forward to `rataflow`'s own `KeyEvent` type.
    Flow,
    /// A `Hypertile` — arrows move pane focus, `Ctrl-<arrow>` splits.
    Hypertile,
    /// A `TextDialog` — keys forward to `tui-dialog`'s `key_action`.
    #[cfg(not(target_arch = "wasm32"))]
    TextDialog,
    /// A `VimEditor` — keys forward to `edtui`'s `EditorEventHandler`.
    #[cfg(not(target_arch = "wasm32"))]
    VimEditor,
    /// A `Paginator` — Left/Right move the page.
    #[cfg(not(target_arch = "wasm32"))]
    Pager,
}

/// `Picker` render state — the resolved `query`/`selected` bindings, the
/// internal query when `query` is unbound, and the highlight index. The
/// last filtered list also lives here so Enter can resolve the item text.
#[derive(Default)]
#[cfg(feature = "nucleo-matcher")]
struct PickerMeta {
    query_path: Option<Path>,
    sel_path: Option<Path>,
    query: String,
    index: usize,
    matched: Vec<String>,
}

/// `Prompt` render state — `Text` keeps the in-progress buffer, `Select`
/// keeps the focused option. `done` latches the terminal status so the
/// `submit`/`abort` events fire once.
#[cfg(all(not(target_arch = "wasm32"), feature = "tui-prompts"))]
enum PromptState {
    Text {
        state: tui_prompts::TextState<'static>,
        done: bool,
    },
    Select {
        state: tui_prompts::SelectState,
        done: bool,
    },
}

/// Per-path range for a `FocusKind::Slider` zone — `min`/`max`/`step`
/// drive arrow writes, `x`/`width` map a clicked cell to a value.
#[derive(Clone, Copy)]
struct SliderMeta {
    min: f64,
    max: f64,
    step: f64,
    x: u16,
    width: u16,
}

/// Per-path scroll behavior for a `FocusKind::Scroll` zone — `max` clamps
/// writes, `horizontal` picks the click axis, `track` turns `down` into a
/// jump-to-fraction (a scrollbar's track, not a Log's text).
#[derive(Clone, Copy)]
struct ScrollMeta {
    max: u64,
    horizontal: bool,
    track: bool,
}

/// A resolved `on <event>:` call — `(event name, handler name, args)`.
/// Args resolve at render time, so a fired call sees the document as of
/// the last draw.
type Calls = Vec<(String, String, Vec<String>)>;
