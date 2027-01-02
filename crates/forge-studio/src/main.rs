#![recursion_limit = "256"]
// Release builds ship without a console — diagnostics go to the per-run
// log file under `~/.gpui-forge/logs/` (Help → View Logs…).
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
//! Forge Studio: a Forge document rendered by the Forge runtime.
//!
//! The shell is `studio.forge.yaml` — toolbar, palette, source editor, preview and
//! inspector are all declared in YAML and interpreted by `ForgeView`. Events in that
//! document call the hooks registered below.

mod embedded_themes {
    include!(concat!(env!("OUT_DIR"), "/themes.rs"));
}
mod manifest;
mod studio_log;

use manifest::{manifest_section, manifest_value};

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_forge_runtime::base::BASE_ID;
use gpui_forge_runtime::check;
use gpui_forge_runtime::forge_spec::Document;
use gpui_forge_runtime::forge_spec::catalog::{self, Catalog};
use gpui_forge_runtime::forge_spec::value::parse_path;
use gpui_forge_runtime::forge_spec::{
    Control, Diagnostic, ElementRef, Entries, Node, Unit, Value, path_steps, path_string, yaml,
};
use gpui_forge_runtime::render::{ForgeView, ResizableDialog, get_path, pane_state_path, set_path};
use gpui_kit::component::Placement;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::theme::ThemeSet;
use gpui_kit::component::theme::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{prelude::*, *};
use serde_json::{Value as Json, json};

const SHELL: &str = include_str!("../studio.forge.yaml");
const WELCOME: &str = include_str!("../welcome.forge.yaml");
const GALLERY: &str = include_str!("../gallery.forge.yaml");
const GALLERY_FORGE: &str = include_str!("../gallery.forge.forge.yaml");

/// Reads `rel` (crate-dir-relative — `CARGO_MANIFEST_DIR` bakes the source
/// dir at compile time) from disk, falling back to the `include_str!` copy.
/// Packaged builds won't find the path and get the embedded bytes.
fn file_src(rel: &str, embedded: &'static str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
        .unwrap_or_else(|_| embedded.to_owned())
}

/// A document's `meta.watch` opts its file into hot-reload — Studio then
/// polls it and swaps the parsed doc on change (see `watch_file` /
/// `watch_shell`).
fn doc_watches(doc: &Document) -> bool {
    doc.meta
        .iter()
        .any(|(k, v)| k == "watch" && manifest::truthy(v))
}

/// Same check on the loaded view — `view.meta()` mirrors the document's map.
fn view_watches(view: &ForgeView) -> bool {
    view.meta()
        .get("watch")
        .and_then(Json::as_str)
        .is_some_and(manifest::truthy)
}

/// `watch` declared in `meta:` or in the project's `[forge]` — either marks
/// the file for hot-reload.
fn file_watches(view: &ForgeView, shared: &SharedState) -> bool {
    view_watches(view) || shared.borrow().project_watch
}
const BLANK: &str = "$schema: https://gpui-forge.rudeboy.dev/schema/1.0/gpui-kit.json\nforge: \"1.0\"\nbase: gpui-kit\n\nroot:\n  VStack:\n  style:\n    padding: 16px\n  children:\n    - Text: Hello, Forge!\n";

// One demo per widget set, shared with `examples/` and the docs site (#129).
const EXAMPLE_ELY: &str = include_str!("../../../examples/demos/ely-demo.forge.yaml");
const EXAMPLE_GFLOW: &str = include_str!("../../../examples/demos/gflow-demo.forge.yaml");
const EXAMPLE_BASE: &str = include_str!("../../../examples/demos/base-demo.forge.yaml");
const EXAMPLE_VIDEO: &str = include_str!("../../../examples/demos/video-demo.forge.yaml");
const EXAMPLE_PDF: &str = include_str!("../../../examples/demos/pdf-demo.forge.yaml");
const EXAMPLE_WB: &str = include_str!("../../../examples/demos/whiteboard-demo.forge.yaml");
const EXAMPLE_MATH: &str = include_str!("../../../examples/demos/math-demo.forge.yaml");
const EXAMPLE_HIG: &str = include_str!("../../../examples/demos/hig-demo.forge.yaml");
// Foreign-base showcases — they render in the base's own preview host.
const EXAMPLE_GUISE: &str = include_str!("../../../examples/showcases/guise-showcase.forge.yaml");
const EXAMPLE_BEZEL: &str = include_str!("../../../examples/showcases/bezel-showcase.forge.yaml");
const EXAMPLE_RATATUI: &str =
    include_str!("../../../examples/showcases/ratatui-showcase.forge.yaml");
const EXAMPLE_ICED: &str = include_str!("../../../examples/showcases/iced-showcase.forge.yaml");
const EXAMPLE_ADABRAKA: &str =
    include_str!("../../../examples/showcases/adabraka-showcase.forge.yaml");

/// Bases the Oxide tab's preview selector offers — `studio.preview_bases`
/// carries them to the `Select`, and `cycle_preview_base` walks the list.
const PREVIEW_BASES: &[&str] = &[
    "gpui-kit",
    "ely",
    "hig",
    "gflow",
    "math",
    "pdf",
    "gpui-base",
    "guise",
    "bezel",
    "adabraka",
    "iced",
    "ratatui",
];

/// Widget sets the Hearth tab offers in its showcase picker (#129): the
/// gpui-kit base, the `forge` intrinsics, every registered `forge-lib-*`.
/// Then the foreign-base showcases (they start their preview host).
const WIDGET_SETS: &[&str] = &[
    "gpui-kit", "forge", "ely", "gflow", "base", "video", "hig", "pdf", "wb", "math", "guise",
    "bezel", "ratatui", "iced", "adabraka",
];

struct Shared {
    /// The file `editor.source` came from. `None` for embedded documents.
    file: Option<PathBuf>,
    /// The directory the current document lives in — asset paths resolve
    /// here and it's forwarded to the preview host as `base_dir`.
    dir: Option<PathBuf>,
    catalogs: Vec<Catalog>,
    /// The bundled set — `catalogs` always ends with these.
    bundled: Vec<Catalog>,
    /// `[forge] catalogs` — loaded project manifests, ahead of `bundled`
    /// in the check pool.
    project_catalogs: Vec<(PathBuf, Catalog)>,
    /// `*.catalog.yaml` under the project root — lazily scanned the first
    /// time an "unknown library" diagnostic asks for candidates.
    discovered_catalogs: Vec<(PathBuf, Option<Catalog>)>,
    discovered_scanned: bool,
    /// Declared catalog files -> last-seen mtime — `watch_manifest` polls
    /// them so an external edit rebuilds the pool and re-checks the doc.
    catalog_mtimes: std::collections::HashMap<PathBuf, std::time::SystemTime>,
    /// The open document's resolved `catalogs:` paths — `check_doc` refreshes
    /// them. The manifest watcher polls them alongside the manifest's own.
    doc_catalog_files: Vec<PathBuf>,
    /// Every `*.forge.yaml` and `*.catalog.yaml` under the project root ->
    /// last-seen mtime. `watch_manifest` polls the set so doc edits and new
    /// catalog files rebuild the project tree without a manifest touch.
    doc_mtimes: std::collections::HashMap<PathBuf, std::time::SystemTime>,
    /// The open project's `[icons] set` — forwarded to the canvas preview as
    /// its `project_iconset` for docs under `project_dir`. A document's own
    /// `meta.iconset` overrides it.
    project_iconset: Option<String>,
    /// The open project's root — `project_iconset` only applies to docs
    /// under it. Files opened elsewhere fall back to lucide.
    project_dir: Option<PathBuf>,
    /// The project's `[forge] watch` — when true, opened docs hot-reload
    /// even without their own `meta.watch`, and `watch_manifest` tracks the
    /// `forge.toml` itself.
    project_watch: bool,
    /// The `forge.toml` `watch_manifest` currently polls — it exits
    /// when this no longer matches its path (project switched).
    manifest_watching: Option<PathBuf>,
    /// The open project's `forge.toml` — the Workbench tab edits this file.
    /// `save_project` writes `studio.toml_source` back here.
    project_toml: Option<PathBuf>,
    /// Undo/redo — snapshots of `(document, editor source)` taken before each
    /// mutation, so a step back restores the editor text exactly.
    undo: Vec<(Document, String)>,
    redo: Vec<(Document, String)>,
    /// Trust level of the source last passed to `load_source`, recorded
    /// before the parse so a failed load still updates `reload`'s flag.
    doc_trusted: bool,
}

/// #150 — a persisted window placement. `maximized` restores as
/// `WindowBounds::Maximized`. Fullscreen saves as windowed (restoring
/// fullscreen at startup is hostile).
#[derive(Clone, Copy, PartialEq)]
struct SavedWindow {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    maximized: bool,
}

impl SavedWindow {
    fn new(b: Bounds<Pixels>, maximized: bool) -> Self {
        Self {
            x: f64::from(b.origin.x),
            y: f64::from(b.origin.y),
            w: f64::from(b.size.width),
            h: f64::from(b.size.height),
            maximized,
        }
    }
}

/// Last geometry the poll task observed — `save_prefs` writes it out. A
/// static (like HOST/HOSTS) because `#[forge_hook]` call sites can't reach
/// `Shared`.
static LAST_WINDOW: std::sync::Mutex<Option<SavedWindow>> = std::sync::Mutex::new(None);

/// The running `forge-preview` process (#97) — stdin for commands, stdout
/// drained by a reader thread into the event channel the pump loop owns.
struct Host {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    /// Spawn generation — the shell drops `Closed` events from a superseded host
    /// so a restart can't report the new host as dead.
    generation: u64,
}

/// A line the host wrote on stdout, decoded.
enum HostEvent {
    Ready {
        base: String,
    },
    /// `check` items from the host — `{line, col, message, hint?}` maps (older
    /// hosts sent bare strings. The code handles both).
    Diagnostics(Vec<Json>),
    /// A hook fired in the host's view, as `name(args)` — the `on_hook` sink.
    Call(String),
    /// The host's whole view state after a write — the `on_state` sink.
    State(Json),
    /// #120 Phase 3 — a TUI frame as the host's real ANSI byte stream.
    /// the card feeds it through `forge_term`'s emulator into styled cells.
    Frame {
        seq: u64,
        cols: u16,
        rows: u16,
        data: String,
    },
    /// #120 Phase 2 — an rgba screenshot from a pixel-capable host (iced).
    FrameRgba {
        w: u32,
        h: u32,
        data: String,
    },
    /// #156 — stream-pane DnD: the deepest doc path under a `down` cell.
    /// The sender stashes it as the drag source for a node move.
    Zone(String),
    /// #156 — the doc path a `drop-hover` currently highlights, or "".
    DropTarget(String),
    /// #156 — the doc path a `drop` resolved to, or "" on a miss. Carries
    /// the commit — a pending pane payload pairs with it.
    Drop(String),
    /// stdout reached EOF — the host exited (or a restart killed it).
    Closed {
        generation: u64,
    },
}

static HOST: std::sync::Mutex<Option<Host>> = std::sync::Mutex::new(None);
static HOST_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

type SharedState = Rc<RefCell<Shared>>;
/// The hook context type for `#[forge_hook]` wrappers.
type HookCtx = SharedState;

mod studio_assets;
use studio_assets::{StudioAssets, add_icon_root};

fn main() {
    // The shell document alone needs ~10MB of layout stack — re-exec under
    // a raised rlimit before gpui starts.
    gpui_forge_runtime::ensure_main_stack();
    studio_log::init();
    add_icon_root(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"));
    gpui_kit::application().with_assets(StudioAssets).run(|cx| {
        gpui_kit::init(cx);
        cx.bind_keys([
            gpui::KeyBinding::new("escape", gpui_forge_runtime::render::CancelPick, None),
            gpui::KeyBinding::new("ctrl-s", gpui_forge_runtime::render::SaveDocument, None),
            // Never fires on Linux/Windows. Keeps the binding for macOS.
            gpui::KeyBinding::new("cmd-s", gpui_forge_runtime::render::SaveDocument, None),
        ]);
        // Reap the preview hosts on any quit path — the `quit` hook is
        // only one of them (window close, Cmd-Q…). Pane hosts live in
        // HOSTS — without this they'd orphan and survive Studio's exit.
        cx.on_app_quit(|_| async move {
            studio_log::finish();
            if let Some(mut host) = HOST.lock().unwrap().take() {
                let _ = host.child.kill();
                let _ = host.child.wait();
            }
            for (_, (_, mut host)) in HOSTS.lock().unwrap().drain() {
                let _ = host.child.kill();
                let _ = host.child.wait();
            }
            // A downloaded update installs on quit — the child outlives
            // this process, so spawning it here is the whole flow.
            if let Some(f) = UPDATE_FILE.lock().unwrap().take()
                && f.is_file()
            {
                let _ = apply_update(&f);
            }
        })
        .detach();
        // The windowed shell IS the app — quit when its last window closes so
        // no headless process lingers.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        // #150 — restore persisted geometry. The saved rect counts as
        // visible when its title-bar strip still overlaps a live
        // monitor (the user may have unplugged a monitor). Size floors sit
        // at #149's eventual minimum. Anything else → centered.
        let prefs = load_prefs();
        let key = |k: &str| prefs.get(k).and_then(Json::as_f64);
        let centered = |cx: &App| Bounds::centered(None, size(px(1400.0), px(900.0)), cx);
        let bounds = match (
            key("window_x"),
            key("window_y"),
            key("window_w"),
            key("window_h"),
        ) {
            (Some(x), Some(y), Some(w), Some(h)) => {
                let w = w.max(640.0);
                let h = h.max(400.0);
                let visible = cx.displays().iter().any(|d| {
                    let db = d.bounds();
                    let (dx0, dy0) = (f32::from(db.origin.x), f32::from(db.origin.y));
                    let (dx1, dy1) = (
                        dx0 + f32::from(db.size.width),
                        dy0 + f32::from(db.size.height),
                    );
                    let (x, y, w) = (x as f32, y as f32, w as f32);
                    let iw = (x + w).min(dx1) - x.max(dx0);
                    let ih = (y + 30.0).min(dy1) - y.max(dy0);
                    iw >= 100.0 && ih >= 10.0
                });
                if visible {
                    Bounds::new(
                        point(px(x as f32), px(y as f32)),
                        size(px(w as f32), px(h as f32)),
                    )
                } else {
                    centered(cx)
                }
            }
            _ => centered(cx),
        };
        let maximized = prefs
            .get("window_maximized")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let native_deco = native_decorations(&prefs);
        let options = WindowOptions {
            app_id: Some("gpui-forge".into()),
            window_bounds: Some(if maximized {
                WindowBounds::Maximized(bounds)
            } else {
                WindowBounds::Windowed(bounds)
            }),
            titlebar: Some(TitlebarOptions {
                title: Some("Forge Studio".into()),
                appears_transparent: !native_deco,
                traffic_light_position: None,
            }),
            app_owns_titlebar_drag: !native_deco,
            window_decorations: Some(if native_deco {
                WindowDecorations::Server
            } else {
                WindowDecorations::Client
            }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |_, cx| {
            // Default to the OS appearance — the theme switch still
            // overrides to explicit Light/Dark.
            use gpui_kit::WindowAppearance;
            Theme::change(
                match cx.window_appearance() {
                    WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
                    _ => ThemeMode::Light,
                },
                None,
                cx,
            );
            cx.new(build_shell)
        })
        .expect("failed to open window");
    });
}

fn build_shell(cx: &mut Context<ForgeView>) -> ForgeView {
    let shared: SharedState = Rc::new(RefCell::new(Shared {
        file: None,
        dir: None,
        catalogs: check::catalogs(),
        bundled: check::catalogs(),
        project_catalogs: Vec::new(),
        discovered_catalogs: Vec::new(),
        discovered_scanned: false,
        catalog_mtimes: std::collections::HashMap::new(),
        doc_catalog_files: Vec::new(),
        doc_mtimes: std::collections::HashMap::new(),
        project_iconset: None,
        project_dir: None,
        project_watch: false,
        manifest_watching: None,
        project_toml: None,
        undo: Vec::new(),
        redo: Vec::new(),
        doc_trusted: false,
    }));

    let mut view = ForgeView::new(shared.borrow().catalogs.clone());
    let shell = file_src("studio.forge.yaml", SHELL);
    let (doc, diagnostics) = check::check(&shell, BASE_ID, &shared.borrow().catalogs);
    for d in &diagnostics {
        logln!(
            "studio.forge.yaml:{}:{}: {}",
            d.pos.line,
            d.pos.col,
            d.message
        );
    }
    // `meta.watch` on the shell marks it for hot-reload. A broken parse
    // spawns the watcher anyway — it's the recovery path for the fix.
    let shell_watched = doc.as_ref().is_none_or(doc_watches);
    if let Some(doc) = doc {
        view.set_document(doc, cx);
    }
    let shell_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("studio.forge.yaml");
    if shell_watched && shell_path.is_file() {
        watch_shell(shell_path, shared.clone(), cx);
    }
    // Quiet update check on start — Help → Check for Updates… runs the
    // same path with status-bar feedback. Network failures stay silent.
    check_updates(&mut view, &["quiet".into()], cx);

    view.register_library(forge_lib_ely::Ely::new());
    view.register_library(forge_lib_video::VideoPlayer::new());
    view.register_library(forge_lib_zorite::Pdf::new());
    view.register_library(forge_lib_zorite::Whiteboard::new());
    view.register_library(forge_lib_zorite::Math::new());
    view.register_library(forge_lib_hig::Hig::new());
    view.register_library(forge_lib_base::Base::new());
    view.register_library(forge_lib_flow::Flow::new());
    view.register_library(forge_lib_adabraka::Adabraka::new());
    view.set_base_dir(env!("CARGO_MANIFEST_DIR"));
    // The shell doc ships with Studio — adapters may use capabilities that
    // run host code (ely.Terminal ptys). Opened and previewed docs stay
    // untrusted.
    view.set_trusted(true);
    let dark = Theme::global(cx).is_dark();
    // Load every embedded theme JSON — `default-theme.json` is only
    // light+dark. The catalog ships inside the binary so installed
    // builds see it too.
    for content in embedded_themes::THEMES {
        let _ = ThemeRegistry::global_mut(cx).load_themes_from_str(content);
    }
    // Watch the checkout dir too — editing a theme JSON reloads the
    // registry live during development. Installed builds lack the dir.
    let themes_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../themes");
    if themes_dir.is_dir() {
        let _ = ThemeRegistry::watch_dir(themes_dir, cx, |_| {});
    }
    // `forge drive` (#191): FORGE_DRIVE binds the automation socket so an
    // agent can drive Studio itself — `view.drive` turns on zone recording
    // for `tree` bounds.
    let drive = gpui_forge_runtime::drive::listen("forge-studio");
    if drive.is_some() {
        view.drive = true;
    }
    // Replies ride each request's own channel back to its connection
    // thread, so the render loop only has to drain and answer.
    cx.spawn(async move |view, cx| {
        let _drive = drive;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(50))
                .await;
            if let Some(d) = _drive.as_ref() {
                let mut reqs = Vec::new();
                while let Ok(r) = d.rx.try_recv() {
                    reqs.push(r);
                }
                if !reqs.is_empty() {
                    let writable = d.writable;
                    let _ = view.update(cx, |view: &mut ForgeView, cx| {
                        for req in reqs {
                            let reply = view.drive_request(req.msg, writable, cx);
                            let _ = req.reply.send(reply);
                        }
                    });
                }
            }
        }
    })
    .detach();
    let sorted = ThemeRegistry::global(cx).sorted_themes();
    let light_themes: Vec<String> = sorted
        .iter()
        .filter(|t| !t.mode.is_dark())
        .map(|t| t.name.to_string())
        .collect();
    let dark_themes: Vec<String> = sorted
        .iter()
        .filter(|t| t.mode.is_dark())
        .map(|t| t.name.to_string())
        .collect();
    // #127 — one Select for all themes: separator rows group light/dark.
    let mut all_themes = Vec::with_capacity(light_themes.len() + dark_themes.len() + 2);
    all_themes.push("--- Light Themes ---".to_string());
    all_themes.extend(light_themes.iter().cloned());
    all_themes.push("--- Dark Themes ---".to_string());
    all_themes.extend(dark_themes.iter().cloned());
    let prefs = load_prefs();
    // Global pref — a custom iconify cache root, applied before any load.
    if let Some(dir) = prefs.get("icon_cache").and_then(|j| j.as_str())
        && !dir.is_empty()
    {
        gpui_forge_runtime::iconify::set_cache_dir(Some(dir.into()));
    }
    let theme_name = prefs
        .get("theme")
        .and_then(|j| j.as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| Theme::global(cx).theme_name().to_string());
    let dark = prefs.get("dark").and_then(|j| j.as_bool()).unwrap_or(dark);
    let mut theme_json = String::new();
    if let Some(config) = ThemeRegistry::global(cx)
        .themes()
        .get(theme_name.as_str())
        .cloned()
    {
        Theme::update(cx, |theme| theme.apply_config(&config));
        theme_json = serde_json::to_string_pretty(&ThemeSet {
            name: config.name.clone(),
            themes: vec![(*config).clone()],
            ..Default::default()
        })
        .unwrap_or_default();
    }
    view.set_state(
        json!({
                    "studio": {
                        "dark": dark,
                        "light_themes": light_themes,
                        "dark_themes": dark_themes,
                        "all_themes": all_themes,
                        "theme": theme_name,
                        "theme_json": theme_json,
                        // #144 — the base selector's options live in state so the
        // cycle button walks the same list. `theme_preview` persists
                        // across sessions via the prefs file.
                        "preview_bases": PREVIEW_BASES,
                        "theme_preview": prefs
                            .get("theme_preview")
                            .and_then(|j| j.as_str())
                            .unwrap_or(BASE_ID),
                        // `forge.Files` options — Preferences → Files writes these.
                        // persisted across sessions via the prefs file.
                        "files_search": prefs
                            .get("files_search")
                            .and_then(|j| j.as_bool())
                            .unwrap_or(true),
                        "files_icons": prefs
                            .get("files_icons")
                            .and_then(|j| j.as_bool())
                            .unwrap_or(true),
                        "files_hidden": prefs
                            .get("files_hidden")
                            .and_then(|j| j.as_bool())
                            .unwrap_or(false),
                        "files_folders": prefs
                            .get("files_folders")
                            .and_then(|j| j.as_str())
                            .unwrap_or("tree"),
                        "files_highlights": prefs
                            .get("files_highlights")
                            .and_then(|j| j.as_str())
                            .unwrap_or(HL_DEFAULT),
                        // Preferences → Highlights — `hl_seed` builds
                        // `hl_list` rows from the shorthand. The picker's
                        // `colors:` reads this palette.
                        "hl_palette": HL_PALETTE,
                        "hl_list": [],
                        // Iconify cache root — Preferences → Icons. Empty means the
                        // platform default (`~/.cache/gpui-forge/iconify`).
                        "icon_cache": prefs
                            .get("icon_cache")
                            .and_then(|j| j.as_str())
                            .unwrap_or(""),
                        // Window chrome — Preferences → Window. An `if:` on this
                        // path hides in-app title rows when the WM draws them.
                        "native_decorations": native_decorations(&prefs),
                        "file": "welcome.forge.yaml",
                        // Stockpile tab — `refresh_assets` rewrites dir + listing when a
                        // document/project loads. Grid is the default view.
                        // `assets_all` widens the listing to the whole project.
                        // `asset_step` (16–512) × `asset_pct` (continuous
                        // ±25% zoom, resettable) give `asset_px` cell size.
                        "assets_dir": "",
                        "asset_files": [],
                        "assets_zoom": 2,
                        "assets_all": false,
                        "asset_step": 64,
                        "asset_pct": 100,
                        "asset_px": 64,
                        // Application tab — the icon the size sheet renders,
                        // plus the set it resolves under. `icons_in_project`
                        // feeds the browser's plus/minus badge.
                        "app_icon": "",
                        "app_iconset": "lucide",
                        // `asset_view` fills this — the sheet shows the file
                        // image instead of an icon glyph when set.
                        "app_src": "",
                        "icons_in_project": [],
                        // Application tab's size ladder — standard icon sizes.
                        "icon_steps": [16, 32, 64, 128, 256, 512],
                        // New Project wizard — the dialog pages on
                        // `wizard_step`. Pickers re-derive off `wizard_kind`
                        // + `wizard_base` through `wizard_reseed`.
                        "wizard_step": 0,
                        "wizard_kind": 0,
                        "wizard_base": "",
                        "wizard_bases": [],
                        "wizard_name": "",
                        "wizard_loc": "",
                        "wizard_desc": "",
                        "wizard_template": "blank",
                        "wizard_templates": [],
                        "wizard_libs": [],
                        "wizard_error": "",
                        // Help browser + update check — `help_root` roots the
                        // topic tree, `help_sel`/`help_text` the loaded page,
                        // and the update_* pair feeds About's status line.
                        "help_root": "",
                        "help_sel": "",
                        "help_text": "",
                        "update_status": "",
                        "update_url": "",
                        "update_ready": "",
                        "app_version": env!("CARGO_PKG_VERSION"),
                        // Files sidebar "project" toggle — the document's folder.
                        "doc_dir": "",
                        // Ledger tab — `doc_file` is the markdown page being
                        // edited ("" = unsaved), `doc_source` the forge
                        // file or manifest it associates with.
                        "doc_file": "",
                        "doc_source": "",
                        "doc_label": "no document",
                        "doc_text": "",
                        "diagnostics": "",
                        // The Console dialog mirrors the log tail live.
                        "console": "",
                        "widget_sets": WIDGET_SETS,
                        "spec": gpui_forge_runtime::forge_spec::SPEC_VERSION,
                        "base": BASE_ID,
                    },
                    "editor": { "source": file_src("welcome.forge.yaml", WELCOME) },
                    "preview": { "state": "" },
                    "status": { "message": "ready — every panel you see is a Forge document" },
                }),
        cx,
    );
    // #148 — the project sidebar roots at the startup cwd and only moves
    // on an explicit open — a project, the wizard, or a folder pick. A cwd
    // inside a project roots at that project's `forge.toml` instead, so a
    // shell cwd like `~` never yields a bare dotfile listing.
    if let Ok(cwd) = std::env::current_dir() {
        let root = project_root(&cwd).unwrap_or(cwd);
        refresh_files(&mut view, &root, cx);
        refresh_assets(&mut view, &root, cx);
    }
    // After `set_state` — its replace wipes anything written earlier.
    refresh_recent_menu(&mut view, &load_recents(), cx);
    refresh_project_recent_menu(&mut view, &load_project_recents(), cx);

    for name in [
        "new_document",
        "open_document",
        "open_project",
        "open_path",
        "open_recent",
        "open_recent_project",
        "files_scope",
        "assets_scope",
        "pane_selected",
        "grep_project",
        "icon_copy",
        "icon_toggle",
        "icon_view",
        "asset_view",
        "asset_step",
        "asset_zoom_in",
        "asset_zoom_out",
        "asset_zoom_reset",
        "refresh_project_icons",
        "toggle_icon_theme",
        "retry_iconset",
        "create_project",
        "preview_in_host",
        "build_skeleton",
        "demo_app",
        "wizard_open",
        "wizard_kind",
        "wizard_base",
        "wizard_base_tui",
        "wizard_browse",
        "wizard_nav",
        "wizard_create",
        "wizard_confirm",
        "pick_open",
        "help_open",
        "help_load",
        "logs_open",
        "logs_load",
        "logs_reveal",
        "console_open",
        "check_updates",
        "install_update",
        "open_release",
        "raise_host",
        "pane_key",
        "pane_mouse",
        "pane_drop_at",
        "save_document",
        "save_project",
        "format_document",
        "apply_theme",
        "apply_theme_name",
        "apply_theme_json",
        "save_theme",
        "reset_theme",
        "cycle_preview_base",
        "persist_preview_base",
        "persist_prefs",
        "files_pref_changed",
        "fa_validate",
        "fa_add",
        "fa_remove",
        "fa_reset",
        "fa_changed",
        "fa_commit",
        "doc_open",
        "doc_save",
        "close_prefs",
        "apply_icon_cache",
        "source_changed",
        "copy_snippet",
        "insert_component",
        "place_component",
        "pick",
        "undo",
        "redo",
        "remove_component",
        "drop_component",
        "move_node",
        "cancel_place",
        "open_gallery",
        "select_node",
        "prop_changed",
        "style_changed",
        "refname_changed",
        "start_from",
        "widget_set_changed",
        "open_dialog",
        "close_dialog",
        "files_new",
        "files_reveal",
        "files_rename",
        "files_add",
        "files_expand",
        "catalog_add_project",
        "catalog_add_doc",
        "catalog_apply",
        "cat_changed",
        "cat_el_add",
        "cat_el_remove",
        "cat_prop_add",
        "cat_prop_remove",
        "cat_event_add",
        "cat_event_remove",
        "cat_apply",
        "rename_file",
        "test_error",
        "quit",
    ] {
        let shared = shared.clone();
        view.set_hook(
            name,
            Rc::new(move |args, view, cx| {
                dispatch(view, name, args, &shared, cx);
            }),
        );
    }

    // Hooks fired inside the preview bubble up to the shell dispatch. The preview's
    // view state shows in the inspector.
    let shell = cx.entity().downgrade();
    let preview = view.preview("canvas", cx);
    preview.update(cx, |preview, cx| {
        preview.set_dnd(true, cx);
        let weak = shell.clone();
        let shared = shared.clone();
        preview.set_sinks(
            Rc::new(move |call, preview, cx| {
                let (name, args) = parse_call(call);
                // Handler names are document input — a previewed doc must not
                // reach the shell's command set (`quit`, `install_update`, …).
                // Trusted docs (welcome, starters, generated) keep full
                // access. Opened docs get the pane-control names only.
                if !preview.is_trusted() && !PREVIEW_CALLS.contains(&name.as_str()) {
                    preview.report(format!("preview call `{name}` dropped: untrusted document"));
                    return;
                }
                let weak = weak.clone();
                let shared = shared.clone();
                // Defer — a preview event fires while an update call holds the preview entity.
                // Touching it (or the shell, which then touches the preview)
                // must wait until the in-flight update releases.
                cx.defer(move |cx| {
                    weak.update(cx, |view, cx| dispatch(view, &name, &args, &shared, cx))
                        .ok();
                });
            }),
            Rc::new(move |state, _, cx| {
                let shell = shell.clone();
                let state = state.clone();
                cx.defer(move |cx| {
                    shell
                        .update(cx, |view, cx| {
                            view.update_state(
                                &parse_path("preview.state").unwrap(),
                                Json::String(state.to_string()),
                                cx,
                            );
                            mirror_document_state(view, &state, cx);
                        })
                        .ok();
                });
            }),
        );
    });

    let src = file_src("welcome.forge.yaml", WELCOME);
    load_source(
        &mut view,
        "welcome.forge.yaml",
        &src,
        Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))),
        &shared,
        true,
        cx,
    );
    // `forge-studio <doc.forge.yaml>` opens straight into the document.
    // `forge-studio <dir>` or `forge-studio forge.toml` opens the project —
    // same explicit-only resolution the CLI uses.
    if let Some(path) = std::env::args().nth(1).map(PathBuf::from) {
        let toml = if path.is_dir() {
            Some(path.join("forge.toml"))
        } else {
            (path.file_name() == Some(std::ffi::OsStr::new("forge.toml"))).then_some(path.clone())
        };
        match toml.filter(|t| t.is_file()) {
            Some(toml) => load_project(toml, &mut view, shared.clone(), cx),
            None if path.is_file() => load_file(path, &mut view, shared.clone(), cx),
            None => {}
        }
    }
    // FORGE_DEBUG_TAB=<n> forces the initial tab — headless harnesses have
    // no clicks to reach the Oxide tab, whose `if: $studio.tab` guard gates
    // pane spawn.
    if let Some(n) = std::env::var("FORGE_DEBUG_TAB")
        .ok()
        .and_then(|t| t.parse::<i32>().ok())
    {
        view.update_state(&parse_path("studio.tab").unwrap(), Json::from(n), cx);
    }
    // Declared panes in the shell document (the Theme-tab theme preview)
    // spawn hosts from startup — no need to wait for a foreign-base open.
    pane_sync(shared.clone(), cx);
    // #150 — poll the window bounds and persist on change. Covers
    // move/resize and crash-quits without platform resize-event plumbing.
    // writes only on an actual geometry change.
    cx.spawn(async move |view, cx| {
        let mut last: Option<SavedWindow> = None;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let cur = cx.update(|cx| {
                cx.windows().first().and_then(|h| {
                    h.update(cx, |_, w, _| match w.window_bounds() {
                        WindowBounds::Windowed(b) => Some(SavedWindow::new(b, false)),
                        WindowBounds::Maximized(b) => Some(SavedWindow::new(b, true)),
                        WindowBounds::Fullscreen(b) => Some(SavedWindow::new(b, false)),
                    })
                    .ok()
                    .flatten()
                })
            });
            let Some(g) = cur else { continue };
            if last == Some(g) {
                continue;
            }
            last = Some(g);
            *LAST_WINDOW.lock().unwrap() = Some(g);
            view.update(cx, |view, _| save_prefs(view)).ok();
        }
    })
    .detach();
    view
}

/// Routes a fired hook (from the shell or a previewed document) to its implementation.
/// `open_dialog('name')` — finds the document's `Dialog#name` declaration,
/// builds a child ForgeView from its contents, and opens it via `WindowExt`.
fn open_dialog(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(name) = args
        .first()
        .map(|a| a.trim_matches(|c| c == '"' || c == '\'').to_owned())
    else {
        return;
    };
    let Some(node) = view.document().and_then(|doc| {
        doc.dialogs
            .iter()
            .find(|n| n.id.as_deref() == Some(name.as_str()))
            .cloned()
    }) else {
        view.report(format!("dialog `{name}` not found"));
        return;
    };
    // `resizable: true` wraps the dialog in a `ResizableDialog`. The declared
    // width/height become its *initial* size and the root fills it (`full`) so
    // the corner grip can move the card's edges.
    let resizable = node
        .props
        .iter()
        .any(|(k, v)| k == "resizable" && matches!(v, Value::Bool(true)));
    // `sheet: true` opens the declaration as an edge sheet instead of a
    // centered dialog. `placement:` picks the edge (default `right`).
    let sheet = node
        .props
        .iter()
        .any(|(k, v)| k == "sheet" && matches!(v, Value::Bool(true)));
    let placement = node
        .props
        .iter()
        .find_map(|(k, v)| match (k.as_str(), v) {
            ("placement", Value::String(s) | Value::Enum(s)) => Some(match s.as_str() {
                "top" => Placement::Top,
                "bottom" => Placement::Bottom,
                "left" => Placement::Left,
                _ => Placement::Right,
            }),
            _ => None,
        })
        .unwrap_or(Placement::Right);
    // The dialog chrome fixes its own width (448px default) and ignores the
    // child's. A declared `width:` or a resizable wrapper must reach the panel
    // through `dialog.w` / `sheet.size`, or the card stays 448 wide.
    let declared_w = style_px(&node.style, "width");
    let declared_h = style_px(&node.style, "height");
    let mut style = node.style.clone();
    // A declared width/height sizes the CARD through `dialog.w` /
    // `ResizableDialog`, not the child's root. Keeping the px value on both
    // overflows the card by the chrome's padding. The root
    // fills whatever card it lands in.
    for (key, value) in &mut style {
        if (key == "width" && declared_w.is_some()) || (key == "height" && declared_h.is_some()) {
            *value = Value::Enum("full".into());
        }
    }
    let initial = resizable.then(|| {
        size(
            declared_w.unwrap_or(px(560.)),
            declared_h.unwrap_or(px(400.)),
        )
    });
    // The prefs dialog edits `studio.fa_list` rows — rebuild them from the
    // persisted shorthand and `open_with.*` keys before the dialog takes
    // its state copy.
    if name == "preferences" {
        fa_seed(view, cx);
    }
    let catalogs = view.catalogs.clone();
    let libraries = view.libraries.clone();
    // Namespace elements (`forge.Files`, …) resolve their library through the
    // document's `imports` — carry the shell's aliases into the dialog's doc.
    let imports = view
        .document()
        .map(|doc| doc.imports.clone())
        .unwrap_or_default();
    let shell = cx.entity().downgrade();
    let shared = shared.clone();
    let studio_seed = view.state().get("studio").cloned().unwrap_or(Json::Null);
    let child = cx.new(|cx| {
        let mut v = ForgeView::new(catalogs);
        v.libraries = libraries;
        // A dialog is a temporary view — its doc must not touch the app
        // menu bar or install global key bindings.
        v.owns_menus = false;
        let weak = shell.clone();
        let shared = shared.clone();
        let prev_studio = Rc::new(RefCell::new(studio_seed.clone()));
        v.set_sinks(
            Rc::new(move |call, _, cx| {
                let (name, args) = parse_call(call);
                let weak = weak.clone();
                let shared = shared.clone();
                cx.defer(move |cx| {
                    weak.update(cx, |view, cx| dispatch(view, &name, &args, &shared, cx))
                        .ok();
                });
            }),
            Rc::new(move |state, _, cx| {
                let shell = shell.clone();
                let text = state.to_string();
                // `studio.*` binds inside the dialog write the dialog's own
                // state — merge each changed top-level `studio` key back into
                // the shell so toggles, validation and `persist_prefs` see
                // them. `link` mirrors shell writes the other way. Only keys
                // changed since the last sink call go through. Writing every
                // key per write amplifies through `link`'s forward into a
                // defer storm when two keys disagree.
                let studio_now = state.get("studio").cloned().unwrap_or(Json::Null);
                let mut prev = prev_studio.borrow_mut();
                let changes: Vec<(String, Json)> = studio_now
                    .as_object()
                    .map(|obj| {
                        obj.iter()
                            .filter(|(k, v)| prev.get(*k) != Some(*v))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                *prev = studio_now;
                drop(prev);
                cx.defer(move |cx| {
                    shell
                        .update(cx, |view, cx| {
                            for (key, value) in changes {
                                if let Ok(path) = parse_path(&format!("studio.{key}"))
                                    && get_path(view.state(), &path) != Some(&value)
                                {
                                    view.update_state(&path, value, cx);
                                }
                            }
                            view.update_state(
                                &parse_path("dialog.state").unwrap(),
                                Json::String(text.clone()),
                                cx,
                            );
                        })
                        .ok();
                });
            }),
        );
        v.set_document(
            Document {
                schema: None,
                version: "1.0".into(),
                base: None,
                extends: None,
                imports,
                catalogs: vec![],
                meta: vec![],
                state: vec![],
                dialogs: vec![],
                keymap: None,
                menus: vec![],
                windows: vec![],
                refs: vec![],
                raw: None,
                root: Node {
                    element: ElementRef {
                        namespace: None,
                        name: "VStack".into(),
                    },
                    style: style.clone(),
                    children: node.children.clone(),
                    ..Default::default()
                },
            },
            cx,
        );
        // Seed fields dialogs bind against — the base registry for pickers,
        // defaults for the New Project form. A second `open_dialog` arg
        // prefills `name` (the rename dialog passes the current file name).
        v.set_state(
            json!({
                "name": args.get(1).map(String::as_str).unwrap_or("app"),
                "base": BASE_ID,
                "bases": check::bases()
                    .iter()
                    .map(|b| b.id.clone())
                    .collect::<Vec<String>>(),
                // `studio.*` binds resolve against the dialog's own state —
                // seed a copy of the shell's subtree so prefs fields start
                // with their live values. The `on_state` merge writes edits
                // back. `link` mirrors shell writes into the dialog.
                "studio": studio_seed,
            }),
            cx,
        );
        v
    });
    // Shell `studio.*` writes (validation, sync handlers) mirror into the
    // open dialog — the reverse of the `on_state` merge above.
    view.link(child.downgrade());
    // The hook runs inside the main window's own update cycle. `App::windows()`
    // Handles can't be `update`d from in here because the update cycle pulls the window
    // out of the slot map for the duration. A foreground task runs after the update
    // finishes, when the window is live again.
    //
    // `ResizableDialog` gets built here, not in `open_dialog`'s builder — its
    // builder is `Fn` and can re-run. A fresh entity each call would lose the
    // in-progress drag size.
    let resizable = initial.map(|initial| {
        cx.new(|_| ResizableDialog::new(child.clone(), initial, size(px(480.), px(320.))))
    });
    let app = cx.to_async();
    let title = SharedString::from(dialog_title(&node).unwrap_or_else(|| name.clone()));
    cx.foreground_executor()
        .spawn(async move {
            let opened = app.update(|cx| {
                for handle in cx.windows() {
                    let title = title.clone();
                    let child = child.clone();
                    let resizable = resizable.clone();
                    if handle
                        .update(cx, move |_, window, cx| {
                            let content = {
                                let child = child.clone();
                                let resizable = resizable.clone();
                                move || -> AnyElement {
                                    match &resizable {
                                        Some(resizable) => resizable.clone().into_any_element(),
                                        None => child.clone().into_any_element(),
                                    }
                                }
                            };
                            if sheet {
                                window.open_sheet_at(placement, cx, {
                                    let title = title.clone();
                                    let resizable = resizable.clone();
                                    move |sheet, _, cx| {
                                        let mut sheet = sheet.title(title.clone()).child(content());
                                        // `size` is the cross axis — width for
                                        // side sheets, height for top/bottom.
                                        let extent = match &resizable {
                                            Some(r) => {
                                                let s = r.read(cx).size();
                                                Some(match placement {
                                                    Placement::Top | Placement::Bottom => s.height,
                                                    _ => s.width,
                                                })
                                            }
                                            None => match placement {
                                                Placement::Top | Placement::Bottom => declared_h,
                                                _ => declared_w,
                                            },
                                        };
                                        if let Some(extent) = extent {
                                            sheet = sheet.size(extent);
                                        }
                                        sheet
                                    }
                                });
                            } else {
                                window.open_dialog(cx, {
                                    let title = title.clone();
                                    let resizable = resizable.clone();
                                    move |dialog, _, cx| {
                                        let mut dialog =
                                            dialog.title(title.clone()).child(content());
                                        // The builder re-runs each frame, so a
                                        // resizable dialog reads the drag's
                                        // live size. A static one reads its declared
                                        // width. No prop means the 448 default.
                                        if let Some(w) = resizable
                                            .as_ref()
                                            .map(|r| r.read(cx).size().width)
                                            .or(declared_w)
                                        {
                                            dialog = dialog.w(w);
                                        }
                                        dialog
                                    }
                                });
                            }
                        })
                        .is_ok()
                    {
                        return true;
                    }
                }
                false
            });
            if !opened {
                logln!("open_dialog: no live window for `{name}`");
            }
        })
        .detach();
}

/// The `title:` prop on a `Dialog#id` declaration, if the author set one.
fn dialog_title(node: &Node) -> Option<String> {
    node.props.iter().find_map(|(k, v)| match (k.as_str(), v) {
        ("title", Value::String(s) | Value::Enum(s)) => Some(s.clone()),
        _ => None,
    })
}

/// Reads a `width`/`height`-style entry as pixels — `px` and unitless numbers
/// directly, `rem` at 16px. Anything else (`full`, `%`, missing) is `None` and
/// the caller falls back to a default.
fn style_px(style: &Entries, key: &str) -> Option<Pixels> {
    style
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| match v {
            Value::Number {
                value,
                unit: None | Some(Unit::Px),
            } => Some(px(*value as f32)),
            Value::Number {
                value,
                unit: Some(Unit::Rem),
            } => Some(px(*value as f32 * 16.)),
            _ => None,
        })
}

/// `apply_theme_name('Theme name')` — the titlebar `Select` writes `studio.theme`
/// and fires this. Swaps the theme config + mode to match.
#[forge_hooks_macros::forge_hook]
fn apply_theme_name(
    view: &mut ForgeView,
    _ctx: &HookCtx,
    args: &[String],
    cx: &mut Context<ForgeView>,
) {
    let Some(name) = args.first() else {
        return;
    };
    // #127 — separator rows in the merged all_themes list aren't themes.
    if name.starts_with("---") {
        return;
    }
    let Some(config) = ThemeRegistry::global(cx)
        .themes()
        .get(name.as_str())
        .cloned()
    else {
        view.report(format!("theme `{name}` not found"));
        return;
    };
    // `apply_config` installs the config into its mode's slot, switches mode,
    // and applies colors. `edit` sees it as already installed and skips the
    // reload that would otherwise re-apply the OLD config.
    Theme::update(cx, |theme| theme.apply_config(&config));
    save_prefs(view);
    // Show the theme's JSON in the Theme editor.
    if let Ok(json) = serde_json::to_string_pretty(&ThemeSet {
        name: config.name.clone(),
        themes: vec![(*config).clone()],
        ..Default::default()
    }) {
        view.update_state(
            &parse_path("studio.theme_json").unwrap(),
            Json::String(json),
            cx,
        );
    }
    host_send_theme(view, cx);
}

/// `reset_theme()` — the Oxide tab's reset icon — restores the registry's
/// default light/dark theme for the current mode.
#[forge_hooks_macros::forge_hook]
fn reset_theme(
    view: &mut ForgeView,
    _ctx: &HookCtx,
    _args: &[String],
    cx: &mut Context<ForgeView>,
) {
    let registry = ThemeRegistry::global(cx);
    let dark = Theme::global(cx).is_dark();
    // #123+#126 — reset loads the theme STORED in
    // `~/.gpui-forge/settings.toml` (the per-user prefs), not whatever's
    // selected in-session. Falls back to the mode default.
    let stored = load_prefs()
        .get("theme")
        .and_then(|j| j.as_str())
        .map(|s| s.to_owned());
    let default = stored
        .and_then(|name| registry.themes().get(name.as_str()).cloned())
        .unwrap_or_else(|| {
            if dark {
                registry.default_dark_theme().clone()
            } else {
                registry.default_light_theme().clone()
            }
        });
    let name = default.name.to_string();
    Theme::update(cx, |theme| theme.apply_config(&default));
    view.update_state(&parse_path("studio.theme").unwrap(), Json::String(name), cx);
    host_send_theme(view, cx);
}

/// `apply_theme_json()` — parse `studio.theme_json` (a `ThemeSet`) and apply the
/// first theme, so the user can edit a builtin theme's JSON and see it live.
#[forge_hooks_macros::forge_hook]
fn apply_theme_json(
    view: &mut ForgeView,
    _ctx: &HookCtx,
    _args: &[String],
    cx: &mut Context<ForgeView>,
) {
    let json = view
        .state()
        .get("studio")
        .and_then(|s| s.get("theme_json"))
        .and_then(|j| j.as_str())
        .map(|s| s.to_owned());
    let Some(json) = json else {
        return;
    };
    match serde_json::from_str::<ThemeSet>(&json) {
        Ok(set) => {
            let Some(config) = set.themes.into_iter().next() else {
                view.report("theme set has no themes".to_owned());
                return;
            };
            let name = config.name.to_string();
            Theme::update(cx, |theme| theme.apply_config(&Rc::new(config)));
            view.update_state(&parse_path("studio.theme").unwrap(), Json::String(name), cx);
            host_send_theme(view, cx);
        }
        Err(e) => view.report(format!("theme json: {e}")),
    }
}

/// `save_theme()` — write the editor's `ThemeSet` JSON into the open
/// project's themes dir (`[themes] dir` or `themes/`), then refresh so
/// the saved theme lands in the pickers. `forge build` ships the dir
/// with the app, so the theme rides along.
#[forge_hooks_macros::forge_hook]
fn save_theme(view: &mut ForgeView, _ctx: &HookCtx, _args: &[String], cx: &mut Context<ForgeView>) {
    let Some(json) = view
        .state()
        .get("studio")
        .and_then(|s| s.get("theme_json"))
        .and_then(|j| j.as_str())
        .map(|s| s.to_owned())
    else {
        return;
    };
    let name = match serde_json::from_str::<ThemeSet>(&json)
        .ok()
        .and_then(|set| set.themes.into_iter().next())
    {
        Some(config) => config.name.to_string(),
        None => {
            view.report("theme json: parse failed — fix it before saving".to_owned());
            return;
        }
    };
    let project = view.state()["studio"]["project"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if project.is_empty() {
        status(view, "no project open — open one to save a theme", cx);
        return;
    }
    let root = PathBuf::from(project);
    let dir = themes_root(&root);
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug.trim_matches('-').to_owned();
    let file = dir.join(format!(
        "{}.json",
        if slug.is_empty() { "theme" } else { &slug }
    ));
    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &json)) {
        Ok(()) => {
            refresh_themes(view, &root, cx);
            status(view, &format!("saved theme to {}", file.display()), cx);
        }
        Err(e) => view.report(format!("save theme: {e}")),
    }
}

fn dispatch(
    view: &mut ForgeView,
    name: &str,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    // Registry first — #[forge_hook] functions register via inventory and need
    // no arm here. Anything unhandled falls through to the legacy match.
    if forge_hooks::dispatch::<SharedState>(shared, view, name, args, cx) {
        return;
    }
    match name {
        "new_document" => {
            shared.borrow_mut().file = None;
            start_from(view, &["blank".into()], shared, cx);
        }
        "open_document" => open_document(shared.clone(), cx),
        "open_project" => open_project(shared.clone(), cx),
        "files_scope" => files_scope(view, cx),
        "assets_scope" => assets_scope(view, cx),
        "pane_selected" => pane_selected(view, cx),
        "grep_project" => {
            let query = args
                .first()
                .map(String::as_str)
                .unwrap_or_default()
                .to_owned();
            grep_project(view, &query, cx);
        }
        // Icons-tab: clicking a cell copies its SVG into the open project's
        // `assets/icons[<set>]/` so the built app ships it.
        "icon_copy" => {
            if let Some(name) = args.first() {
                icon_copy(view, name, shared, cx);
            }
        }
        // Icons-tab: the hover badge adds/removes the project copy.
        "icon_toggle" => {
            if let Some(name) = args.first() {
                icon_toggle(view, name, shared, cx);
            }
        }
        // Icons-tab: double-click opens the Application size sheet.
        "icon_view" => {
            if let Some(name) = args.first() {
                icon_view(view, name, cx);
            }
        }
        // Assets views: double-click a file to open it in the sheet.
        "asset_view" => {
            if let Some(path) = args.first() {
                asset_view(view, path, cx);
            }
        }
        // Assets grid: the step dropdown (16–512) and the ±/100% buttons —
        // `asset_step`/`asset_pct` recombine into `asset_px` per cell.
        "asset_step" => asset_px(view, cx),
        "asset_zoom_in" => asset_zoom_by(view, 25.0, cx),
        "asset_zoom_out" => asset_zoom_by(view, -25.0, cx),
        "asset_zoom_reset" => {
            view.update_state(
                &parse_path("studio.asset_pct").unwrap(),
                Json::from(100),
                cx,
            );
            asset_px(view, cx);
        }
        // Icons set switch — the badge list re-derives for the new set.
        "refresh_project_icons" => refresh_project_icons(view, shared, cx),
        // Icons-tab: the yaml-side theme checkboxes toggle one encoded
        // `s:`/`p:` entry in `studio.icon_theme`. `forge.Icons` re-derives
        // the filter + re-publishes `checked` flags from there.
        "toggle_icon_theme" => {
            if let Some(k) = args.first() {
                let p = parse_path("studio.icon_theme").expect("static path");
                let mut arr = get_path(view.state(), &p)
                    .and_then(|j| j.as_array())
                    .cloned()
                    .unwrap_or_default();
                match arr.iter().position(|v| v.as_str() == Some(k.as_str())) {
                    Some(ix) => {
                        arr.remove(ix);
                    }
                    None => arr.push(Json::String(k.clone())),
                }
                view.update_state(&p, Json::Array(arr), cx);
            }
        }
        // Icons-tab: Retry on a failed set download.
        "retry_iconset" => {
            if let Some(set) = args.first() {
                gpui_forge_runtime::iconify::retry(set, cx);
            }
        }
        "create_project" => create_project(view, shared.clone(), cx),
        "preview_in_host" => preview_in_host(view, shared.clone(), cx),
        "build_skeleton" => build_skeleton(view, shared.clone(), cx),
        "demo_app" => demo_app(view, shared.clone(), cx),
        "wizard_open" => wizard_open(view, shared.clone(), cx),
        "wizard_kind" | "wizard_base" | "wizard_base_tui" => wizard_reseed(view, cx),
        "wizard_browse" => wizard_browse(view, cx),
        "wizard_nav" => wizard_nav(view, args, cx),
        "wizard_create" => wizard_create(view, shared.clone(), cx),
        "wizard_confirm" => wizard_confirm(view, shared.clone(), cx),
        "pick_open" => pick_open(view, shared.clone(), cx),
        "help_open" => help_open(view, shared.clone(), cx),
        "logs_open" => logs_open(view, shared.clone(), cx),
        "console_open" => console_open(view, shared.clone(), cx),
        "logs_load" => logs_load(view, args, cx),
        "logs_reveal" => logs_reveal(view, args, cx),
        "help_load" => help_load(view, args, cx),
        "check_updates" => check_updates(view, args, cx),
        "install_update" => install_update(view, cx),
        "open_release" => {
            let url = view.state()["studio"]["update_url"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if url.is_empty() {
                status(view, "no release to open — run Check for Updates first", cx);
            } else {
                cx.open_url(&url);
            }
        }
        "raise_host" => host_send(&json!({"cmd":"raise"})),
        // Stream cards (ratatui `mode: stream`) — the card fires `pane_key` /
        // `pane_mouse` for input over its tracked TermView. Forward to that
        // pane's host, never the primary host.
        "pane_key" => {
            if let [id, key] = args {
                pane_send(id, &json!({"cmd":"key","key":key}));
                // The demo docs have no bound widgets, so a forwarded key
                // produces no visible change — the status line is the
                // proof of the wire path.
                status(view, &format!("{id} <- key {key}"), cx);
            }
        }
        "pane_mouse" => {
            if let [id, kind, col, row] = args {
                pane_send(
                    id,
                    &json!({
                        "cmd": "mouse",
                        "kind": kind,
                        "col": col.parse::<u16>().unwrap_or(0),
                        "row": row.parse::<u16>().unwrap_or(0),
                    }),
                );
                status(view, &format!("{id} <- mouse {kind} @{col},{row}"), cx);
            }
        }
        // #156 — a ForgeDrag payload dropped on a stream card. Stash it,
        // then `drop` — the host resolves the cell to a doc path and its
        // `drop` event commits the pair via drop_component/move_node.
        "pane_drop" => {
            if let [id, kind, payload, col, row] = args {
                PANE_DND
                    .lock()
                    .unwrap()
                    .insert(id.clone(), (kind.clone(), payload.clone()));
                pane_send(
                    id,
                    &json!({
                        "cmd": "mouse",
                        "kind": "drop",
                        "col": col.parse::<u16>().unwrap_or(0),
                        "row": row.parse::<u16>().unwrap_or(0),
                    }),
                );
                status(view, &format!("{id} <- drop {payload}"), cx);
            }
        }
        // #156 — the local ratatui canvas resolved the drop cell itself, so
        // the doc path arrives in the args — no PANE_DND stash, no host
        // round-trip. Same commit as `pane_drop`'s `drop` event.
        "pane_drop_at" => {
            if let [id, kind, payload, path] = args {
                if path.is_empty() {
                    status(
                        view,
                        &format!("preview pane `{id}`: drop missed every node"),
                        cx,
                    );
                } else {
                    match kind.as_str() {
                        "component" => {
                            drop_component(view, &[payload.clone(), path.clone()], shared, cx)
                        }
                        _ => move_node(view, &[payload.clone(), path.clone()], shared, cx),
                    }
                }
            }
        }
        // A node dragged inside the card. The source path is the `zone`
        // the host reported on `down`. The release cell is the target.
        "pane_move" => {
            if let [id, col, row] = args {
                let src = get_path(view.state(), &pane_state_path(id, "zone"))
                    .and_then(|j| j.as_str())
                    .unwrap_or_default()
                    .to_owned();
                // The drop cmd clears the host's hover highlight even when
                // the drag stashed no source zone — send it unconditionally.
                if !src.is_empty() {
                    PANE_DND
                        .lock()
                        .unwrap()
                        .insert(id.clone(), ("node".to_string(), src.clone()));
                }
                pane_send(
                    id,
                    &json!({
                        "cmd": "mouse",
                        "kind": "drop",
                        "col": col.parse::<u16>().unwrap_or(0),
                        "row": row.parse::<u16>().unwrap_or(0),
                    }),
                );
                status(view, &format!("{id} <- move {src}"), cx);
            }
        }
        "open_recent" => {
            if let Some(path) = args
                .first()
                .map(|a| a.trim_matches(|c| c == '"' || c == '\''))
                .map(PathBuf::from)
            {
                load_file(path, view, shared.clone(), cx);
            }
        }
        "open_recent_project" => {
            if let Some(path) = args
                .first()
                .map(|a| a.trim_matches(|c| c == '"' || c == '\''))
                .map(PathBuf::from)
            {
                open_project_pick(path, view, shared.clone(), cx);
            }
        }
        // #148 — project tree clicks open into the Anvil tab (index 1),
        // unlike recent/menu opens which land on the Canvas (index 2). A
        // `.json` that parses as a `ThemeSet` opens in the Theme editor
        // (index 4) instead — loaded, not applied. Apply stays explicit.
        "open_path" => {
            if let Some(path) = args.first().map(PathBuf::from) {
                // `.forge-studio` ids are the project view's synthetic
                // folders — expandable rows, not real paths to open.
                if path.components().any(|c| c.as_os_str() == ".forge-studio") {
                    return;
                }
                // A media folder opens the Stockpile tab's grid as a flat
                // listing of supported media. A media file opens the
                // Application sheet — just the picked asset at every size.
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let is_media = ASSET_GLOBS
                    .iter()
                    .any(|g| g.trim_start_matches("*.") == ext);
                if path.is_dir() || is_media {
                    if path.is_dir() {
                        seed_asset_listing(view, &path, cx);
                        view.update_state(
                            &parse_path("studio.assets_zoom").unwrap(),
                            Json::from(2),
                            cx,
                        );
                        view.update_state(&parse_path("studio.tab").unwrap(), Json::from(5), cx);
                    } else {
                        asset_view(view, &path.display().to_string(), cx);
                    }
                    return;
                }
                // Markdown rows — the docs folder's pages — open in the
                // Ledger tab, not the document editor.
                if path.extension().is_some_and(|e| e == "md") {
                    doc_open_path(view, &path, false, cx);
                    return;
                }
                // `*.catalog.yaml` — the Rack tab edits the manifest as a
                // form. A file that does not parse keeps the text route.
                if path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(".catalog.yaml"))
                    && catalog_open(view, &path, cx)
                {
                    return;
                }
                // The tree's `forge.toml` row opens the Workbench tab, not
                // the document editor — re-read so Source shows the file.
                if path.file_name().is_some_and(|n| n == "forge.toml") {
                    let src = std::fs::read_to_string(&path).unwrap_or_default();
                    view.update_state(
                        &parse_path("studio.toml_source").unwrap(),
                        Json::String(src),
                        cx,
                    );
                    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(8), cx);
                    return;
                }
                let src = std::fs::read_to_string(&path).ok();
                // `ThemeSet` is all-default serde — any JSON object parses.
                // Require real `themes` entries or every .json takes the
                // theme path, including ordinary data files.
                let theme = src
                    .as_deref()
                    .filter(|_| path.extension().is_some_and(|e| e == "json"))
                    .and_then(|s| serde_json::from_str::<ThemeSet>(s).ok())
                    .filter(|t| !t.themes.is_empty());
                match theme {
                    Some(_) => {
                        view.update_state(
                            &parse_path("studio.theme_json").unwrap(),
                            Json::String(src.unwrap_or_default()),
                            cx,
                        );
                        view.update_state(&parse_path("studio.tab").unwrap(), Json::from(4), cx);
                    }
                    None => {
                        let name_lc = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        if !name_lc.ends_with(".forge.yaml") {
                            let ext = path
                                .extension()
                                .map(|e| e.to_string_lossy().to_lowercase())
                                .unwrap_or_default();
                            // File associations first — the first matching
                            // glob in `files_highlights` that carries an
                            // action — then the per-ext `open_with` key,
                            // then the built-in routes.
                            if let Some(cmd) = fa_lookup(view, &name_lc) {
                                match cmd.as_str() {
                                    "source" => load_file(path, view, shared.clone(), cx),
                                    "doc" => doc_open_path(view, &path, true, cx),
                                    "image" => asset_view(view, &path.display().to_string(), cx),
                                    c => open_external(c, &path),
                                }
                                return;
                            }
                            if let Some(cmd) = open_with_pref(&ext) {
                                open_external(&cmd, &path);
                                return;
                            }
                            if DOC_EXTS.contains(&ext.as_str()) {
                                doc_open_path(view, &path, false, cx);
                                return;
                            }
                            if !CODE_EXTS.contains(&ext.as_str()) {
                                open_with_pick(view, &path, shared, cx);
                                return;
                            }
                        }
                        load_file(path, view, shared.clone(), cx);
                        view.update_state(&parse_path("studio.tab").unwrap(), Json::from(1), cx);
                    }
                }
            }
        }
        // #148 — the project tree's right-click actions.
        "files_new" => files_new(view, args, shared.clone(), cx),
        "files_reveal" => files_reveal(view, args, cx),
        "files_rename" => files_rename(view, args, shared, cx),
        "files_add" => files_add(view, args, shared, cx),
        "files_expand" => files_expand(view, args, cx),
        "catalog_add_project" => catalog_add_project(view, args, shared, cx),
        "catalog_add_doc" => catalog_add_doc(view, args, shared, cx),
        "catalog_apply" => catalog_apply(view, shared, cx),
        "cat_changed" => cat_changed(view, cx),
        "cat_el_add" => cat_el_add(view, cx),
        "cat_el_remove" => cat_el_remove(view, args, cx),
        "cat_prop_add" => cat_row_add(view, "props", args, cx),
        "cat_prop_remove" => cat_row_remove(view, "props", args, cx),
        "cat_event_add" => cat_row_add(view, "events", args, cx),
        "cat_event_remove" => cat_row_remove(view, "events", args, cx),
        "cat_apply" => cat_apply_editor(view, cx),
        "open_with_apply" => open_with_apply(view, shared.clone(), cx),
        "rename_file" => rename_file(view, shared.clone(), cx),
        "close_dialog" => close_dialog(cx),
        "save_document" => save_document(view, shared, cx),
        "save_project" => save_project(view, shared, cx),
        "format_document" => format_document(view, shared, cx),
        "apply_theme" => {
            let dark = args.first().is_some_and(|a| a == "true");
            Theme::change(
                if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                },
                None,
                cx,
            );
            view.update_state(&parse_path("studio.dark").unwrap(), Json::Bool(dark), cx);
            host_send(&json!({"cmd":"theme","dark": dark}));
        }
        // apply_theme_name/apply_theme_json/reset_theme: registry hooks
        "cycle_preview_base" => {
            let bases = get_path(view.state(), &parse_path("studio.preview_bases").unwrap())
                .and_then(|j| j.as_array().cloned())
                .unwrap_or_default();
            if !bases.is_empty() {
                let cur = get_path(view.state(), &parse_path("studio.theme_preview").unwrap())
                    .and_then(|j| j.as_str())
                    .unwrap_or_default()
                    .to_owned();
                let ix = bases
                    .iter()
                    .position(|b| b.as_str() == Some(cur.as_str()))
                    .map(|i| (i + 1) % bases.len())
                    .unwrap_or(0);
                view.update_state(
                    &parse_path("studio.theme_preview").unwrap(),
                    bases[ix].clone(),
                    cx,
                );
                save_prefs(view);
            }
        }
        "persist_preview_base" => save_prefs(view),
        // Preferences → Files — bound `studio.files_*` changes flush to
        // `~/.gpui-forge/settings.toml` on every control change.
        "persist_prefs" => {
            save_prefs(view);
            apply_decorations(view, cx);
        }
        // Preferences → Files — `files_hidden` re-emits the listing.
        "files_pref_changed" => files_pref_changed(view, cx),
        // Preferences → Highlights rows — scoped `bind` writes the row,
        // these check/sync/persist around it.
        "fa_validate" => fa_validate(view, args, cx),
        "fa_commit" => fa_commit(view, args, cx),
        "fa_changed" => fa_changed(view, args, shared.clone(), cx),
        "fa_add" => fa_add(view, cx),
        "fa_remove" => fa_remove(view, args, cx),
        "fa_reset" => fa_reset(view, cx),
        // Ledger tab — the tree's doc icon fires `doc`, the Save button
        // `doc_save`.
        "doc_open" => {
            if let Some(path) = args.first().map(PathBuf::from) {
                doc_open_path(view, &path, false, cx);
            }
        }
        "doc_save" => doc_save(view, cx),
        "close_prefs" => {
            save_prefs(view);
            close_dialog(cx);
        }
        // Preferences → Icons — the iconify cache root takes effect
        // immediately (memos cleared), then persists like the other prefs.
        "apply_icon_cache" => {
            let dir = view
                .state()
                .get("studio")
                .and_then(|s| s.get("icon_cache"))
                .and_then(|j| j.as_str())
                .unwrap_or_default()
                .to_owned();
            gpui_forge_runtime::iconify::set_cache_dir((!dir.is_empty()).then(|| dir.into()));
            save_prefs(view);
        }
        "source_changed" => reload(view, shared, cx),
        // copy_snippet/insert_component: registry hooks
        "place_component" => place_component(view, args, shared, cx),
        "undo" => undo_action(view, shared, cx),
        "redo" => redo_action(view, shared, cx),
        "remove_component" => remove_component(view, shared, cx),
        "drop_component" => drop_component(view, args, shared, cx),
        "move_node" => move_node(view, args, shared, cx),
        "cancel_place" => {
            view.update_state(&parse_path("studio.placing").unwrap(), Json::Null, cx);
            host_send(&json!({"cmd":"pick","on":false}));
            host_send(&json!({"cmd":"place","on":false}));
            status(view, "cancelled", cx);
            cx.notify();
        }
        "pick" => {
            view.report("pick mode — click an element in the preview".to_owned());
            view.preview("canvas", cx)
                .update(cx, |p, cx| p.set_pick(true, cx));
            host_send(&json!({"cmd":"pick","on":true}));
        }
        "open_dialog" => open_dialog(view, args, shared, cx),
        "open_gallery" => start_from(view, &["gallery".into()], shared, cx),
        "start_from" => start_from(view, args, shared, cx),
        "widget_set_changed" => {
            let alias = args.first().map(String::as_str).unwrap_or("gpui-kit");
            start_from(view, &[alias.to_owned()], shared, cx);
        }
        "select_node" => select_node(view, args, cx),
        "prop_changed" => prop_changed(view, args, shared, cx),
        "style_changed" => style_changed(view, args, shared, cx),
        "refname_changed" => refname_changed(view, shared, cx),
        "test_error" => {
            view.report("test toast — simulated error".to_owned());
        }
        "quit" => {
            if let Some(mut host) = HOST.lock().unwrap().take() {
                let _ = host.child.kill();
                let _ = host.child.wait();
            }
            cx.quit();
        }
        other => status(view, &format!("unhandled hook `{other}`"), cx),
    }
}

/// `start_from('welcome'|'gallery'|'blank'|<widget-set>)` — loads a starter
/// document and shows the preview tab so the user sees the running app.
/// Widget-set aliases resolve to their demo in `examples/{demos,showcases}/` (#129). The paths
/// are relative to the crate so doc-relative `src:` props resolve too.
fn starter(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "welcome" | "welcome.forge.yaml" => ("welcome.forge.yaml", WELCOME),
        "gallery" | "gpui-kit" | "gallery.forge.yaml" => ("gallery.forge.yaml", GALLERY),
        "forge" | "gallery.forge.forge.yaml" => ("gallery.forge.forge.yaml", GALLERY_FORGE),
        "blank" | "blank.forge.yaml" => ("blank.forge.yaml", BLANK),
        "ely" | "ely-demo.forge.yaml" => ("../../examples/demos/ely-demo.forge.yaml", EXAMPLE_ELY),
        "gflow" | "gflow-demo.forge.yaml" => {
            ("../../examples/demos/gflow-demo.forge.yaml", EXAMPLE_GFLOW)
        }
        "base" | "base-demo.forge.yaml" => {
            ("../../examples/demos/base-demo.forge.yaml", EXAMPLE_BASE)
        }
        "video" | "video-demo.forge.yaml" => {
            ("../../examples/demos/video-demo.forge.yaml", EXAMPLE_VIDEO)
        }
        "pdf" | "pdf-demo.forge.yaml" => ("../../examples/demos/pdf-demo.forge.yaml", EXAMPLE_PDF),
        "wb" | "whiteboard-demo.forge.yaml" => (
            "../../examples/demos/whiteboard-demo.forge.yaml",
            EXAMPLE_WB,
        ),
        "math" | "math-demo.forge.yaml" => {
            ("../../examples/demos/math-demo.forge.yaml", EXAMPLE_MATH)
        }
        "hig" | "hig-demo.forge.yaml" => ("../../examples/demos/hig-demo.forge.yaml", EXAMPLE_HIG),
        "guise" | "guise-showcase.forge.yaml" => (
            "../../examples/showcases/guise-showcase.forge.yaml",
            EXAMPLE_GUISE,
        ),
        "bezel" | "bezel-showcase.forge.yaml" => (
            "../../examples/showcases/bezel-showcase.forge.yaml",
            EXAMPLE_BEZEL,
        ),
        "ratatui" | "ratatui-showcase.forge.yaml" => (
            "../../examples/showcases/ratatui-showcase.forge.yaml",
            EXAMPLE_RATATUI,
        ),
        "iced" | "iced-showcase.forge.yaml" => (
            "../../examples/showcases/iced-showcase.forge.yaml",
            EXAMPLE_ICED,
        ),
        "adabraka" | "adabraka-showcase.forge.yaml" => (
            "../../examples/showcases/adabraka-showcase.forge.yaml",
            EXAMPLE_ADABRAKA,
        ),
        _ => return None,
    })
}

fn start_from(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let name = args.first().map(String::as_str).unwrap_or("welcome");
    let Some((path, fallback)) = starter(name) else {
        status(view, &format!("no starter `{name}`"), cx);
        return;
    };
    // Read the real file from disk — `include_str!` would be stale the moment the
    // user edits it. Falls back to embedded.
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let src = std::fs::read_to_string(&full)
        .ok()
        .unwrap_or_else(|| fallback.to_owned());
    load_source(
        view,
        path.rsplit('/').next().unwrap_or(path),
        &src,
        full.parent(),
        shared,
        true,
        cx,
    );
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(2), cx);
    // A foreign-base demo can't render in the embedded (gpui-kit) canvas —
    // spawn the base's preview host so the showcase actually shows (#97).
    let doc_base = get_path(view.state(), &parse_path("studio.doc_base").unwrap())
        .and_then(Json::as_str)
        .unwrap_or(BASE_ID)
        .to_owned();
    if doc_base != BASE_ID {
        preview_in_host(view, shared.clone(), cx);
    }
}

/// The hook names an untrusted previewed document may fire onto Studio's
/// command set — the pane-control calls the canvas preview produces for
/// selection, drag/drop and keys. The pane drops a doc's own `on:` names.
/// Calls an untrusted previewed document may fire at the shell. The pane
/// names forward TUI input. The canvas-edit names only mutate the preview's
/// own document — an untrusted doc cannot reach past itself with them.
const PREVIEW_CALLS: &[&str] = &[
    "select_node",
    "pane_drop_at",
    "pane_key",
    "pane_mouse",
    "drop_component",
    "move_node",
    "place_component",
    "cancel_place",
];

/// `open_document()` → "open_document", `apply_theme(true)` → ("apply_theme", ["true"]).
fn parse_call(call: &str) -> (String, Vec<String>) {
    match call.split_once('(') {
        Some((name, rest)) => {
            let args = rest.trim_end_matches(')');
            let args = if args.trim().is_empty() {
                Vec::new()
            } else {
                args.split(", ").map(|a| a.trim().to_owned()).collect()
            };
            (name.trim().to_owned(), args)
        }
        None => (call.trim().to_owned(), Vec::new()),
    }
}

fn open_document(shared: SharedState, cx: &mut Context<ForgeView>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Open a Forge document".into()),
    });
    cx.spawn(async move |view, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        view.update(cx, move |view, cx| {
            load_file(path, view, shared.clone(), cx);
        })
        .ok();
    })
    .detach();
}

/// `open_project()` — pick a folder or a `forge.toml`. A folder with a
/// manifest loads it, a folder with one `*.forge.yaml` opens it, and
/// several get the picker (#49).
fn open_project(shared: SharedState, cx: &mut Context<ForgeView>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: true,
        multiple: false,
        prompt: Some("Open a Forge project — a folder or a forge.toml".into()),
    });
    cx.spawn(async move |view, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        view.update(cx, move |view, cx| {
            open_project_pick(path, view, shared.clone(), cx);
        })
        .ok();
    })
    .detach();
}

/// What the open prompt handed back — a manifest, a lone doc, or a
/// folder to resolve into one.
fn open_project_pick(
    path: PathBuf,
    view: &mut ForgeView,
    shared: SharedState,
    cx: &mut Context<ForgeView>,
) {
    if path.is_file() {
        if path.file_name().is_some_and(|n| n == "forge.toml") {
            load_project(path, view, shared, cx);
        } else {
            load_file(path, view, shared, cx);
        }
        return;
    }
    let dir = path;
    let toml = dir.join("forge.toml");
    if toml.is_file() {
        load_project(toml, view, shared, cx);
        return;
    }
    let docs = wizard_scan(&dir, &[]).found;
    match docs.as_slice() {
        // One doc opens straight — no dialog for the common case.
        [doc] => adopt_doc_dir(&dir, Some(doc), view, shared, cx),
        _ if docs.is_empty() => adopt_doc_dir(&dir, None, view, shared, cx),
        _ => {
            let rows: Vec<Json> = docs
                .iter()
                .map(|p| {
                    json!({
                        "name": doc_meta_title(p),
                        "doc": p.strip_prefix(&dir).unwrap_or(p).display().to_string(),
                        "path": p.display().to_string(),
                    })
                })
                .collect();
            for (key, value) in [
                ("studio.pick_dir", Json::String(dir.display().to_string())),
                ("studio.pick_rows", Json::Array(rows)),
                ("studio.pick_sel", Json::from(0)),
            ] {
                view.update_state(&parse_path(key).unwrap(), value, cx);
            }
            open_dialog(view, &["pick-project".into()], &shared, cx);
        }
    }
}

/// A doc's label in the picker — `meta.title` when the file names one,
/// else the file stem minus `.forge`.
fn doc_meta_title(path: &std::path::Path) -> String {
    let stem = || {
        path.file_stem()
            .map(|s| s.to_string_lossy().trim_end_matches(".forge").to_owned())
            .unwrap_or_default()
    };
    let Ok(src) = std::fs::read_to_string(path) else {
        return stem();
    };
    let mut in_meta = false;
    for line in src.lines() {
        if line.starts_with("meta:") {
            in_meta = true;
        } else if in_meta && !line.starts_with([' ', '\t', '#']) && !line.trim().is_empty() {
            break;
        } else if in_meta && line.trim_start().starts_with("title:") {
            return line
                .trim_start()
                .trim_start_matches("title:")
                .trim()
                .trim_matches('"')
                .to_owned();
        }
    }
    stem()
}

/// `pick_open()` — the picker's Open button. Adopts the folder at the
/// picked doc.
fn pick_open(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let state = view.state();
    let dir = get_path(state, &parse_path("studio.pick_dir").unwrap())
        .and_then(|j| j.as_str().map(str::to_owned))
        .unwrap_or_default();
    let sel = get_path(state, &parse_path("studio.pick_sel").unwrap())
        .and_then(|j| j.as_i64())
        .unwrap_or(0) as usize;
    let doc = get_path(state, &parse_path("studio.pick_rows").unwrap())
        .and_then(|j| j.as_array().cloned())
        .unwrap_or_default()
        .get(sel)
        .and_then(|r| r["path"].as_str().map(PathBuf::from));
    close_dialog(cx);
    if dir.is_empty() {
        return;
    }
    adopt_doc_dir(&PathBuf::from(dir), doc.as_deref(), view, shared, cx);
}

/// `create_project()` — the New Project dialog's Create button (#98). It reads the
/// dialog's `name`/`base` fields (its state lands in `dialog.state` as JSON)
/// and loads a fresh `app.forge.yaml`-style document into the editor.
///
/// #133 — no folder prompt: a project is one YAML file, so nothing needs a
/// path until an operation does. `save_document` → `save_as` asks where to
/// put it. `forge.toml` scaffolding waits for `forge new`/`forge build`.
fn create_project(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let fields = get_path(view.state(), &parse_path("dialog.state").unwrap())
        .and_then(|j| j.as_str())
        .and_then(|s| serde_json::from_str::<Json>(s).ok())
        .unwrap_or_default();
    let name = fields["name"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let base = fields["base"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let base = if base.is_empty() {
        BASE_ID.to_owned()
    } else {
        base
    };
    if name.is_empty() || name.contains(['/', '\\']) {
        status(view, "project name required (no slashes)", cx);
        return;
    }
    if !check::bases().iter().any(|b| b.id == base) {
        status(view, &format!("unknown base `{base}`"), cx);
        return;
    }
    let doc = format!(
        "$schema: {}\nforge: \"1.0\"\nbase: {base}\n\nroot:\n  VStack:\n  style:\n    padding: 16px\n    gap: 8px\n  children:\n    - Text: Hello, Forge!\n",
        gpui_forge_runtime::forge_spec::yaml_schema::schema_url(&base)
    );
    shared.borrow_mut().file = None;
    shared.borrow_mut().dir = None;
    load_source(
        view,
        &format!("{name}.forge.yaml"),
        &doc,
        None,
        &shared,
        true,
        cx,
    );
    view.update_state(
        &parse_path("studio.project").unwrap(),
        Json::String(String::new()),
        cx,
    );
    view.update_state(
        &parse_path("studio.apps").unwrap(),
        Json::Array(Vec::new()),
        cx,
    );
    view.update_state(
        &parse_path("studio.multiapp").unwrap(),
        Json::Bool(false),
        cx,
    );
    view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(2), cx);
    status(
        view,
        &format!("new project `{name}` — unsaved; pick a folder on first save"),
        cx,
    );
}

// ---------------------------------------------------------------------
// New Project wizard — `Dialog#new-project` pages on `studio.wizard_step`.
// Fields live under `studio.wizard_*` so the dialog's `studio` seed and
// the shell↔dialog link keep both sides in sync.

/// GUI bases link a `gpui*` toolkit crate. The rest are console — today
/// just ratatui, a terminal surface.
/// Console bases are the terminal-only ones — `gpui.crate` names like
/// `adabraka-gpui`/`bezel-gpui`/`iced` do not share a `gpui` prefix, so
/// classify by exclusion instead of a prefix match.
fn wizard_is_gui(base: &gpui_forge_runtime::forge_spec::base::Base) -> bool {
    base.gpui_crate != "ratatui"
}

/// `wizard_open()` — File → New Project… and the welcome button. Resets
/// the fields, then opens the dialog so a fresh run inherits nothing.
fn wizard_open(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    for (key, value) in [
        ("studio.wizard_step", Json::from(0)),
        ("studio.wizard_kind", Json::from(0)),
        ("studio.wizard_name", Json::String(String::new())),
        (
            "studio.wizard_loc",
            Json::String(home_dir().display().to_string()),
        ),
        ("studio.wizard_desc", Json::String(String::new())),
        ("studio.wizard_template", Json::String("blank".into())),
        ("studio.wizard_base_tui", Json::String(String::new())),
        ("studio.wizard_template_tui", Json::String("blank".into())),
        ("studio.wizard_error", Json::String(String::new())),
        ("studio.wizard_existing", Json::Bool(false)),
        ("studio.wizard_use_existing", Json::from(1)),
        ("studio.wizard_collision", Json::Bool(false)),
        ("studio.wizard_overwrite", Json::Bool(false)),
        ("studio.wizard_make_doc", Json::Bool(true)),
        ("studio.wizard_add_all", Json::Bool(false)),
        ("studio.wizard_found", Json::from(0)),
    ] {
        view.update_state(&parse_path(key).unwrap(), value, cx);
    }
    wizard_reseed(view, cx);
    open_dialog(view, &["new-project".into()], &shared, cx);
}

/// Re-derive the pickers that depend on kind and base: the base list, the
/// template list, and the library rows. `wizard_kind()`/`wizard_base()`
/// both land here. Kind `2` ("both") runs two flows — the plain keys
/// follow the GUI pick, the `_tui` keys follow the console pick.
fn wizard_reseed(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let get = |key: &str| {
        get_path(view.state(), &parse_path(key).unwrap())
            .and_then(|j| j.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    let kind = get_path(view.state(), &parse_path("studio.wizard_kind").unwrap())
        .and_then(|j| j.as_i64())
        .unwrap_or(0);
    // kind 0 — GUI, 1 — console, 2 — both (primary flow stays GUI).
    let primary_gui = kind != 1;
    let all = check::bases();
    let ids_of = |gui: bool| {
        all.iter()
            .filter(|b| wizard_is_gui(b) == gui)
            .map(|b| b.id.clone())
            .collect::<Vec<_>>()
    };
    let primary_ids = ids_of(primary_gui);
    let tui_ids = ids_of(false);
    let base = pick_or_first(&primary_ids, get("studio.wizard_base"));
    let base_tui = pick_or_first(&tui_ids, get("studio.wizard_base_tui"));
    let template = get("studio.wizard_template");
    let template_tui = get("studio.wizard_template_tui");
    view.update_state(
        &parse_path("studio.wizard_bases").unwrap(),
        primary_ids.into(),
        cx,
    );
    view.update_state(
        &parse_path("studio.wizard_base").unwrap(),
        Json::String(base.clone()),
        cx,
    );
    view.update_state(
        &parse_path("studio.wizard_bases_tui").unwrap(),
        tui_ids.into(),
        cx,
    );
    view.update_state(
        &parse_path("studio.wizard_base_tui").unwrap(),
        Json::String(base_tui.clone()),
        cx,
    );
    wizard_seed_flow(
        view,
        (
            "studio.wizard_templates",
            "studio.wizard_template",
            "studio.wizard_libs",
        ),
        &base,
        template,
        cx,
    );
    wizard_seed_flow(
        view,
        (
            "studio.wizard_templates_tui",
            "studio.wizard_template_tui",
            "studio.wizard_libs_tui",
        ),
        &base_tui,
        template_tui,
        cx,
    );
}

/// `current` when it still names a base in `ids`, else the first id.
fn pick_or_first(ids: &[String], current: String) -> String {
    if ids.contains(&current) {
        current
    } else {
        ids.first().cloned().unwrap_or_default()
    }
}

/// One flow's template list and library rows for `base` — `blank` plus
/// every doc the base ships, and the base's adapters as unchecked rows.
fn wizard_seed_flow(
    view: &mut ForgeView,
    keys: (&str, &str, &str),
    base: &str,
    template: String,
    cx: &mut Context<ForgeView>,
) {
    let mut templates = vec!["blank".to_owned()];
    templates.extend(wizard_template_docs(base).into_iter().map(|(stem, _)| stem));
    view.update_state(&parse_path(keys.0).unwrap(), templates.clone().into(), cx);
    if !templates.contains(&template) {
        view.update_state(
            &parse_path(keys.1).unwrap(),
            Json::String("blank".into()),
            cx,
        );
    }
    let libs: Vec<Json> = check::bases()
        .iter()
        .find(|b| b.id == base)
        .map(|b| {
            b.library_versions
                .iter()
                .map(|(id, v)| {
                    let mut row = serde_json::json!({"id": id, "version": v, "checked": false});
                    // A `feature:` entry enables a runtime flag — the emit
                    // writes it under `[forge] features`, not `[libraries]`.
                    if let Some((_, flag)) = b.library_features.iter().find(|(lid, _)| lid == id) {
                        row["feature"] = Json::String(flag.clone());
                    }
                    row
                })
                .collect()
        })
        .unwrap_or_default();
    view.update_state(&parse_path(keys.2).unwrap(), Json::Array(libs), cx);
}

/// A doc's source — the checkout file first, the embedded copy when the
/// app runs installed. `key` is the repo-relative path, e.g.
/// `examples/templates/kanban-board.forge.yaml`.
fn doc_source(key: &str) -> Option<String> {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(key);
    std::fs::read_to_string(&file).ok().or_else(|| {
        studio_assets::embedded_doc(key)
            .and_then(|b| std::str::from_utf8(b).ok())
            .map(str::to_owned)
    })
}

/// `(stem, source)` pairs the wizard's template select can offer for
/// `base`: the base's shipped example doc plus every
/// `examples/templates/*.forge.yaml` whose `base:` matches. Sources come
/// from `doc_source` — the filesystem wins on a checkout so template
/// edits apply.
fn wizard_template_docs(base: &str) -> Vec<(String, String)> {
    let mut docs = Vec::new();
    let name = match base {
        "ratatui" => "demos/ratatui-dashboard".to_owned(),
        b => format!("showcases/{b}-showcase"),
    };
    if let Some(src) = doc_source(&format!("examples/{name}.forge.yaml")) {
        let stem = name.rsplit('/').next().unwrap_or(&name).to_owned();
        docs.push((stem, src));
    }
    // Template stems — the checkout dir and the embedded table, deduped.
    let mut stems: Vec<String> = Vec::new();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/templates");
    if let Ok(entries) = std::fs::read_dir(&dir) {
        stems.extend(entries.flatten().filter_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".forge.yaml").map(str::to_owned))
        }));
    }
    stems.extend(studio_assets::embedded_doc_stems("examples/templates"));
    stems.sort();
    stems.dedup();
    for stem in stems {
        if let Some(src) = doc_source(&format!("examples/templates/{stem}.forge.yaml"))
            && template_base(&src).as_deref() == Some(base)
        {
            docs.push((stem, src));
        }
    }
    docs
}

/// The `base:` line of a template doc, read from its first lines.
fn template_base(text: &str) -> Option<String> {
    text.lines().take(20).find_map(|l| {
        l.trim()
            .strip_prefix("base:")
            .map(|rest| rest.trim().trim_matches('"').to_owned())
    })
}

/// `wizard_browse()` — the location field's folder button. Native picker,
/// `directories: true`, lands in `studio.wizard_loc`.
fn wizard_browse(_view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Pick the project folder".into()),
    });
    cx.spawn(async move |view, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        view.update(cx, move |view, cx| {
            view.update_state(
                &parse_path("studio.wizard_loc").unwrap(),
                Json::String(path.display().to_string()),
                cx,
            );
        })
        .ok();
    })
    .detach();
}

/// `wizard_nav(<delta>)` — Back/Next move `studio.wizard_step` in 0..=3.
/// `studio.wizard_error` — validation feedback inside the dialog. The
/// shell status bar is invisible behind a modal, so wizard failures
/// write here instead. `link` mirrors `studio.*` into the dialog's copy.
fn wizard_err(view: &mut ForgeView, message: &str, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.wizard_error").unwrap(),
        Json::String(message.to_owned()),
        cx,
    );
}

fn wizard_nav(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let delta: i64 = args
        .first()
        .and_then(|a| a.trim_matches(|c| c == '"' || c == '\'').parse().ok())
        .unwrap_or(1);
    let path = parse_path("studio.wizard_step").unwrap();
    let step = get_path(view.state(), &path)
        .and_then(|j| j.as_i64())
        .unwrap_or(0)
        + delta;
    view.update_state(&path, Json::from(step.clamp(0, 4)), cx);
    wizard_err(view, "", cx);
}

/// The fields the wizard's create flow needs, read off
/// `studio.wizard_*` state in one borrow.
struct WizardFields {
    name: String,
    loc: String,
    kind: i64,
    base: String,
    desc: String,
    template: String,
    libs: Vec<(String, String)>,
    /// Runtime feature flags picked across both flows — `feature:`-marked
    /// library rows. `[forge] features` in the emitted manifest.
    features: Vec<String>,
    /// The second flow's picks when `kind` is "both" — base, template
    /// and library rows for the console app.
    base_tui: String,
    template_tui: String,
    libs_tui: Vec<(String, String)>,
}

fn wizard_fields(view: &ForgeView) -> WizardFields {
    let state = view.state();
    let field = |key: &str| {
        get_path(state, &parse_path(&format!("studio.{key}")).unwrap())
            .and_then(|j| j.as_str().map(str::to_owned))
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let libs_of = |key: &str| {
        let mut libs = Vec::new();
        let mut features = Vec::new();
        for l in get_path(state, &parse_path(&format!("studio.{key}")).unwrap())
            .and_then(|j| j.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter(|l| l["checked"].as_bool().unwrap_or(false))
        {
            if let Some(flag) = l["feature"].as_str() {
                features.push(flag.to_owned());
            } else {
                libs.push((
                    l["id"].as_str().unwrap_or_default().to_owned(),
                    l["version"].as_str().unwrap_or_default().to_owned(),
                ));
            }
        }
        (libs, features)
    };
    let (libs, mut features) = libs_of("wizard_libs");
    let (libs_tui, features_tui) = libs_of("wizard_libs_tui");
    features.extend(features_tui);
    WizardFields {
        name: field("wizard_name"),
        loc: field("wizard_loc"),
        kind: get_path(state, &parse_path("studio.wizard_kind").unwrap())
            .and_then(|j| j.as_i64())
            .unwrap_or(0),
        base: field("wizard_base"),
        desc: field("wizard_desc"),
        template: field("wizard_template"),
        libs,
        features,
        base_tui: field("wizard_base_tui"),
        template_tui: field("wizard_template_tui"),
        libs_tui,
    }
}

/// What a scan of the wizard's chosen folder found — the last page
/// shows a control for each non-trivial case.
struct WizardScan {
    /// The folder exists and holds at least one entry.
    non_empty: bool,
    /// `forge.toml` or a top-level `*.forge.yaml` — a project already
    /// lives here.
    existing: bool,
    /// A doc the wizard would write already exists — writing it needs
    /// the overwrite checked.
    collision: bool,
    /// The first existing doc to open when `use existing` wins —
    /// `app.forge.yaml` when there, else the first sorted scan hit.
    existing_doc: Option<PathBuf>,
    /// Every `*.forge.yaml` under the folder, recursively — the
    /// "add all to the project" candidate set.
    found: Vec<PathBuf>,
}

fn wizard_scan(dir: &std::path::Path, doc_names: &[String]) -> WizardScan {
    let mut top_yamls = Vec::new();
    let mut non_empty = false;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            non_empty = true;
            let p = e.path();
            if p.is_file()
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(".forge.yaml"))
            {
                top_yamls.push(p);
            }
        }
    }
    top_yamls.sort();
    let has_toml = dir.join("forge.toml").is_file();
    let existing_doc = if has_toml {
        None
    } else {
        top_yamls
            .iter()
            .find(|p| p.file_name().is_some_and(|n| n == "app.forge.yaml"))
            .cloned()
            .or_else(|| top_yamls.first().cloned())
    };
    let found = if non_empty {
        let mut budget = 400usize;
        let entries = gpui_forge_runtime::render::scan_files(
            dir,
            &["*.forge.yaml".to_owned()],
            8,
            false,
            &mut budget,
        );
        let mut out = Vec::new();
        let mut stack = entries;
        while let Some(e) = stack.pop() {
            if e["dir"].as_bool() == Some(true) {
                stack.extend(e["children"].as_array().cloned().unwrap_or_default());
            } else if let Some(p) = e["path"].as_str() {
                out.push(PathBuf::from(p));
            }
        }
        out.sort();
        out
    } else {
        Vec::new()
    };
    WizardScan {
        non_empty,
        existing: has_toml || !top_yamls.is_empty(),
        collision: doc_names
            .iter()
            .any(|n| dir.join(format!("{n}.forge.yaml")).is_file()),
        existing_doc,
        found,
    }
}

/// The doc stems `wizard_finish` writes — `<name>` alone, or `<name>`
/// plus `<name>-tui` when the wizard runs both flows.
fn wizard_doc_names(f: &WizardFields) -> Vec<String> {
    let mut names = vec![f.name.clone()];
    if f.kind == 2 {
        names.push(format!("{}-tui", f.name));
    }
    names
}

/// `wizard_create()` — the last page's Create button. The picked folder
/// is the project directory now — nothing nests under `<loc>/<name>`.
/// An empty or missing folder creates directly. Anything else routes to
/// the wizard's last step, which folds every question into one page.
fn wizard_create(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let f = wizard_fields(view);
    if f.name.is_empty() || f.name.contains(['/', '\\']) {
        wizard_err(view, "project name required (no slashes)", cx);
        return;
    }
    if f.loc.is_empty() {
        wizard_err(view, "pick a folder for the project", cx);
        return;
    }
    let dir = PathBuf::from(&f.loc);
    let scan = wizard_scan(&dir, &wizard_doc_names(&f));
    if !scan.non_empty {
        wizard_finish(view, shared, &f, &scan, true, false, cx);
        return;
    }
    let flags = [
        ("studio.wizard_existing", Json::Bool(scan.existing)),
        (
            "studio.wizard_use_existing",
            Json::from(if scan.existing { 0 } else { 1 }),
        ),
        ("studio.wizard_collision", Json::Bool(scan.collision)),
        ("studio.wizard_overwrite", Json::Bool(false)),
        ("studio.wizard_make_doc", Json::Bool(true)),
        ("studio.wizard_add_all", Json::Bool(!scan.found.is_empty())),
        ("studio.wizard_found", Json::from(scan.found.len() as i64)),
        ("studio.wizard_step", Json::from(4)),
    ];
    for (key, value) in flags {
        view.update_state(&parse_path(key).unwrap(), value, cx);
    }
    wizard_err(view, "", cx);
}

/// `wizard_confirm()` — the last page's button. `use existing` loads
/// the folder's project untouched. `create new` runs `wizard_finish`
/// with the page's choices.
fn wizard_confirm(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let f = wizard_fields(view);
    let flag = |key: &str| {
        get_path(view.state(), &parse_path(&format!("studio.{key}")).unwrap())
            .and_then(|j| j.as_bool())
            .unwrap_or(false)
    };
    let use_existing = get_path(
        view.state(),
        &parse_path("studio.wizard_use_existing").unwrap(),
    )
    .and_then(|j| j.as_i64())
    .unwrap_or(1)
        == 0;
    let dir = PathBuf::from(&f.loc);
    let scan = wizard_scan(&dir, &wizard_doc_names(&f));
    if flag("wizard_existing") && use_existing {
        close_dialog(cx);
        let toml = dir.join("forge.toml");
        if toml.is_file() {
            load_project(toml, view, shared, cx);
        } else {
            adopt_doc_dir(&dir, scan.existing_doc.as_deref(), view, shared, cx);
        }
        return;
    }
    let make_doc = flag("wizard_make_doc");
    if scan.collision && make_doc && !flag("wizard_overwrite") {
        wizard_err(
            view,
            "a project file with that name exists — confirm the overwrite below",
            cx,
        );
        return;
    }
    wizard_finish(
        view,
        shared,
        &f,
        &scan,
        make_doc,
        flag("wizard_add_all"),
        cx,
    );
}

/// A `*.forge.yaml`-only folder the user adopted — no `forge.toml` to
/// load, so seed the project state by hand and open the picked doc.
fn adopt_doc_dir(
    dir: &std::path::Path,
    doc: Option<&std::path::Path>,
    view: &mut ForgeView,
    shared: SharedState,
    cx: &mut Context<ForgeView>,
) {
    shared.borrow_mut().project_dir = Some(dir.to_path_buf());
    shared.borrow_mut().project_toml = None;
    shared.borrow_mut().project_iconset = None;
    shared.borrow_mut().project_watch = false;
    shared.borrow_mut().manifest_watching = None;
    add_icon_root(dir.to_path_buf());
    let rows: Vec<Json> = wizard_scan(dir, &[])
        .found
        .iter()
        .map(|p| {
            json!({
                "name": p.file_stem()
                    .map(|s| s.to_string_lossy().trim_end_matches(".forge").to_owned())
                    .unwrap_or_default(),
                "doc": p.display().to_string(),
                "path": p.display().to_string(),
                "active": Some(p.as_path()) == doc,
            })
        })
        .collect();
    view.update_state(&parse_path("studio.apps").unwrap(), Json::Array(rows), cx);
    view.update_state(
        &parse_path("studio.multiapp").unwrap(),
        Json::Bool(false),
        cx,
    );
    view.update_state(
        &parse_path("studio.project").unwrap(),
        Json::String(dir.display().to_string()),
        cx,
    );
    view.update_state(
        &parse_path("studio.files_mode").unwrap(),
        Json::String("project".to_owned()),
        cx,
    );
    view.update_state(&parse_path("studio.files_view").unwrap(), Json::from(0), cx);
    view.update_state(
        &parse_path("studio.toml_source").unwrap(),
        Json::String(String::new()),
        cx,
    );
    refresh_files(view, dir, cx);
    refresh_assets(view, dir, cx);
    refresh_themes(view, dir, cx);
    refresh_project_icons(view, &shared, cx);
    if let Some(doc) = doc {
        load_file(doc.to_path_buf(), view, shared, cx);
    }
    status(view, &format!("opened project in {}", dir.display()), cx);
}

/// Writes `<dir>/<stem>.forge.yaml` for `base` — the picked template
/// with `meta.title` re-pointed at the project, or a blank hello-world
/// doc. The code renames a file already there to `.bak` first.
fn wizard_write_doc(
    dir: &std::path::Path,
    stem: &str,
    title: &str,
    base: &str,
    template: &str,
) -> Result<(), String> {
    let target = dir.join(format!("{stem}.forge.yaml"));
    if target.is_file() {
        let _ = std::fs::rename(&target, dir.join(format!("{stem}.forge.yaml.bak")));
    }
    let doc = if template != "blank"
        && let Some((_, doc)) = wizard_template_docs(base)
            .into_iter()
            .find(|(s, _)| *s == template)
    {
        // A picked template becomes the project doc — same base either
        // way, so only `meta.title` needs the project name.
        let mut in_meta = false;
        let mut titled = false;
        doc.lines()
            .map(|l| {
                if l.starts_with("meta:") {
                    in_meta = true;
                } else if in_meta && !l.starts_with([' ', '\t', '#']) && !l.trim().is_empty() {
                    in_meta = false;
                }
                if in_meta && !titled && l.trim_start().starts_with("title:") {
                    titled = true;
                    let indent = &l[..l.len() - l.trim_start().len()];
                    return format!("{indent}title: {title}");
                }
                l.to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        format!(
            "$schema: {}\nforge: \"1.0\"\nbase: {}\n\nmeta:\n  title: {}\n\nroot:\n  VStack:\n  style:\n    padding: 16px\n    gap: 8px\n  children:\n    - Text: Hello, Forge!\n",
            gpui_forge_runtime::forge_spec::yaml_schema::schema_url(base),
            base,
            title,
        )
    };
    std::fs::write(&target, doc).map_err(|e| format!("cannot write {}: {e}", target.display()))
}

/// Writes the project into the chosen folder: `forge.toml` plus the
/// `<name>.forge.yaml` doc (template-applied) when `make_doc`, each
/// pre-existing file it replaces renamed to `.bak` first. `add_all`
/// registers every scanned `*.forge.yaml` as a `forge.documents` entry.
fn wizard_finish(
    view: &mut ForgeView,
    shared: SharedState,
    f: &WizardFields,
    scan: &WizardScan,
    make_doc: bool,
    add_all: bool,
    cx: &mut Context<ForgeView>,
) {
    let dir = PathBuf::from(&f.loc);
    if !dir.is_dir()
        && let Err(e) = std::fs::create_dir_all(&dir)
    {
        wizard_err(view, &format!("cannot create {}: {e}", dir.display()), cx);
        return;
    }
    let doc_name = format!("{}.forge.yaml", f.name);
    // Each stem the run writes — the primary doc plus the console one
    // when the wizard runs both flows. `make_doc` unchecked writes none.
    let stems = if make_doc {
        wizard_doc_names(f)
    } else {
        Vec::new()
    };
    let bases = [f.base.as_str(), f.base_tui.as_str()];
    let templates = [f.template.as_str(), f.template_tui.as_str()];
    for (i, stem) in stems.iter().enumerate() {
        if let Err(e) = wizard_write_doc(&dir, stem, stem, bases[i], templates[i]) {
            wizard_err(view, &e, cx);
            return;
        }
    }
    let toml_path = dir.join("forge.toml");
    if toml_path.is_file() {
        let _ = std::fs::rename(&toml_path, dir.join("forge.toml.bak"));
    }
    // `document` — the new doc when written or kept, else the first
    // adopted scan hit, else the name file it will become later.
    let rel = |p: &std::path::Path| p.strip_prefix(&dir).unwrap_or(p).display().to_string();
    let adopted: Vec<String> = if add_all {
        scan.found
            .iter()
            .map(|p| rel(p))
            .filter(|r| !stems.iter().any(|s| *r == format!("{s}.forge.yaml")))
            .collect()
    } else {
        Vec::new()
    };
    let entry = stems
        .first()
        .map(|s| format!("{s}.forge.yaml"))
        .unwrap_or_else(|| {
            adopted
                .iter()
                .find(|r| **r == doc_name)
                .cloned()
                .or_else(|| adopted.first().cloned())
                .unwrap_or(doc_name.clone())
        });
    let mut toml = format!(
        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nid = \"dev.forge.{}\"\n",
        f.name, f.name
    );
    if !f.desc.is_empty() {
        toml.push_str(&format!(
            "description = \"{}\"\n",
            f.desc.replace('"', "\\\"")
        ));
    }
    toml.push_str(&format!(
        "\n[forge]\nbase = \"{}\"\ndocument = \"{entry}\"\n",
        f.base
    ));
    if !f.features.is_empty() {
        toml.push_str(&format!(
            "features = [{}]\n",
            f.features
                .iter()
                .map(|d| format!("\"{d}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    // The console app rides as a second `[[apps]]` entry — its doc names
    // its own base, so the manifest only needs the file.
    if let Some(tui) = stems.get(1) {
        toml.push_str(&format!(
            "\n[[apps]]\nname = \"{tui}\"\ndocument = \"{tui}.forge.yaml\"\n"
        ));
    }
    if !adopted.is_empty() {
        toml.push_str(&format!(
            "documents = [{}]\n",
            adopted
                .iter()
                .map(|d| format!("\"{d}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let libs: Vec<&(String, String)> = f.libs.iter().chain(&f.libs_tui).collect();
    if !libs.is_empty() {
        toml.push_str("\n[libraries]\n");
        for (id, v) in libs {
            toml.push_str(&format!("{id} = \"^{v}\"\n"));
        }
    }
    if let Err(e) = std::fs::write(&toml_path, toml) {
        wizard_err(
            view,
            &format!("cannot write {}: {e}", toml_path.display()),
            cx,
        );
        return;
    }
    close_dialog(cx);
    load_project(toml_path, view, shared, cx);
    status(view, &format!("created project `{}`", f.name), cx);
}

/// The dir the help browser reads — the checkout's `docs/` when it is
/// there, the materialized embedded copy under `~/.gpui-forge/docs/`
/// when the app runs installed.
fn help_root_dir() -> std::path::PathBuf {
    let docs = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    if docs.is_dir() {
        docs
    } else {
        studio_assets::materialize_help()
    }
}

/// The bundled help library — `docs/**/*.md` from the workspace root,
/// as `{title, path}` rows for the help browser's topic list.
fn help_pages() -> Vec<Json> {
    let docs = help_root_dir();
    let mut pages = Vec::new();
    let mut stack = vec![docs.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let group = path
                .parent()
                .and_then(|p| p.strip_prefix(&docs).ok())
                .and_then(|r| r.to_str())
                .unwrap_or("");
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("page")
                .replace('-', " ");
            let title = if group.is_empty() {
                stem
            } else {
                format!("{group} / {stem}")
            };
            pages.push(json!({
                "title": title,
                "path": path.display().to_string(),
            }));
        }
    }
    pages.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
    pages
}

/// `help_open()` — Help → Forge Studio Help. Points the dialog's `forge.Files`
/// tree at the bundled docs folder, preloads the first page, then opens the
/// help browser dialog.
fn help_open(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let docs = help_root_dir();
    view.update_state(
        &parse_path("studio.help_root").unwrap(),
        Json::String(docs.display().to_string()),
        cx,
    );
    let first = help_pages()
        .first()
        .and_then(|p| p["path"].as_str().map(str::to_owned));
    if let Some(first) = first {
        let text = std::fs::read_to_string(&first).unwrap_or_default();
        view.update_state(
            &parse_path("studio.help_sel").unwrap(),
            Json::String(first),
            cx,
        );
        view.update_state(
            &parse_path("studio.help_text").unwrap(),
            Json::String(text),
            cx,
        );
    }
    open_dialog(view, &["help".into()], &shared, cx);
}

/// `help_load()` — a help tree row's `select`. The row already wrote its
/// path to `studio.help_sel`. Load that file's markdown into
/// `studio.help_text` for the browser's preview pane.
fn help_load(view: &mut ForgeView, _args: &[String], cx: &mut Context<ForgeView>) {
    let path = get_path(view.state(), &parse_path("studio.help_sel").unwrap())
        .and_then(|j| j.as_str().map(str::to_owned))
        .unwrap_or_default();
    if !std::path::Path::new(&path).is_file() {
        return;
    }
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    view.update_state(
        &parse_path("studio.help_text").unwrap(),
        Json::String(text),
        cx,
    );
}

/// `logs_open()` — roots the Logs dialog's `forge.Files` at the log dir and
/// preselects the current run's file. Mirrors `help_open`.
fn logs_open(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.log_root").unwrap(),
        Json::String(studio_log::dir().display().to_string()),
        cx,
    );
    let sel = studio_log::path()
        .or_else(studio_log::newest)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    view.update_state(
        &parse_path("studio.log_sel").unwrap(),
        Json::String(sel.clone()),
        cx,
    );
    view.update_state(
        &parse_path("studio.log_text").unwrap(),
        Json::String(studio_log::read(std::path::Path::new(&sel))),
        cx,
    );
    open_dialog(view, &["logs".into()], &shared, cx);
}

/// `console_open()` — seeds `studio.console` with the log tail and opens
/// the Console dialog. `start_console_mirror` keeps it live — a command
/// like Proof in Host opens it so the spawned process's output shows.
fn console_open(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.console").unwrap(),
        Json::String(studio_log::tail().join("\n")),
        cx,
    );
    open_dialog(view, &["console".into()], &shared, cx);
    start_console_mirror(cx);
}

/// Mirrors the log tail into `studio.console` every 500 ms. Started lazily.
/// The loop skips the state write when the tail has no new lines. An idle
/// app pays nothing.
fn start_console_mirror(cx: &mut Context<ForgeView>) {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    cx.spawn(async move |view, cx| {
        let mut last: Option<String> = None;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let text = studio_log::tail().join("\n");
            if last.as_deref() == Some(text.as_str()) {
                continue;
            }
            last = Some(text.clone());
            if view
                .update(cx, |view, cx| {
                    view.update_state(
                        &parse_path("studio.console").unwrap(),
                        Json::String(text),
                        cx,
                    );
                })
                .is_err()
            {
                return;
            }
        }
    })
    .detach();
}

/// `logs_load()` — a log row's `select`. The row already wrote its path to
/// `studio.log_sel`. Load that file into `studio.log_text`.
fn logs_load(view: &mut ForgeView, _args: &[String], cx: &mut Context<ForgeView>) {
    let path = get_path(view.state(), &parse_path("studio.log_sel").unwrap())
        .and_then(|j| j.as_str().map(str::to_owned))
        .unwrap_or_default();
    if !std::path::Path::new(&path).is_file() {
        return;
    }
    let text = studio_log::read(std::path::Path::new(&path));
    view.update_state(
        &parse_path("studio.log_text").unwrap(),
        Json::String(text),
        cx,
    );
}

/// `logs_reveal()` — show the logs folder in the OS file manager.
fn logs_reveal(view: &mut ForgeView, _args: &[String], cx: &mut Context<ForgeView>) {
    let dir = studio_log::dir();
    cx.reveal_path(&dir);
    status(view, &format!("revealed {}", dir.display()), cx);
}

/// The latest-release record — tag, release page URL, and the release's
/// `(asset name, download URL)` pairs.
type ReleaseInfo = (String, String, Vec<(String, String)>);

/// One blocking GET with a hard timeout — update checks run internally
/// instead of spawning curl, which flashed a console window on Windows.
fn http_get(uri: &str, timeout: std::time::Duration) -> Option<ureq::http::Response<ureq::Body>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    agent
        .get(uri)
        .header(
            "User-Agent",
            concat!("forge-studio/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .ok()
}

/// GitHub's latest-release payload for `check_updates` — the tag, the
/// release page URL, and `(asset name, download URL)` pairs so the
/// updater can pick an installer for this platform.
fn latest_release() -> Option<ReleaseInfo> {
    let mut res = http_get(
        "https://api.github.com/repos/skamansam/gpui-forge/releases/latest",
        std::time::Duration::from_secs(8),
    )?;
    if !res.status().is_success() {
        return None;
    }
    let json: Json = res
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())?;
    let tag = json["tag_name"].as_str()?.to_owned();
    let url = json["html_url"].as_str().unwrap_or_default().to_owned();
    let assets = json["assets"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some((
                        x["name"].as_str()?.to_owned(),
                        x["browser_download_url"].as_str()?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    Some((tag, url, assets))
}

/// Numeric so a zero-padded tag counter (0.9.003) matches the crate
/// semver (0.9.3). Preview tags like `0.9.6-preview.branch.2` keep only
/// their leading digits per component.
fn version_key(s: &str) -> Option<(u64, u64, u64)> {
    let mut it = s.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .ok()
    });
    Some((it.next()??, it.next()??, it.next()??))
}

/// The downloaded update payload — the background download writes it,
/// `install_update` and the quit hook run it.
static UPDATE_FILE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// One download at a time — a manual Check for Updates can overlap the
/// startup run and two `curl`s would fight over the same `.part` file.
static UPDATE_FETCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `~/.gpui-forge/update/` — the background download's target dir.
fn update_dir() -> PathBuf {
    home_dir().join(".gpui-forge/update")
}

/// The nearest enclosing project — climbs `dir`'s ancestors for a
/// `forge.toml`, like `forge check`'s cwd lookup. Startup roots the Files
/// browser at the project, not a bare cwd full of dotfiles.
fn project_root(dir: &std::path::Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|a| a.join("forge.toml").is_file())
        .map(|a| a.to_path_buf())
}

/// The running .app bundle on macOS — `Forge Studio.app` three levels
/// up from `Contents/MacOS/forge-studio`. Dev runs in `target/` return
/// None, which keeps them out of the self-update path.
#[cfg(target_os = "macos")]
fn running_app() -> Option<PathBuf> {
    let app = std::env::current_exe()
        .ok()?
        .ancestors()
        .nth(3)?
        .to_path_buf();
    (app.extension() == Some("app".as_ref()) && app.join("Contents/MacOS").is_dir()).then_some(app)
}

/// The release asset an installed build can self-apply. Windows runs the
/// NSIS setup silently, and macOS mounts the dmg and replaces the .app.
/// Linux stays manual — package installs go through apt/dnf and tarball
/// installs have no canonical location.
fn update_asset(assets: &[(String, String)]) -> Option<(String, String)> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|(n, _)| n == "forge-studio-setup-windows-x86_64.exe")
            .cloned()
    }
    #[cfg(target_os = "macos")]
    {
        running_app()?;
        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x86_64"
        };
        assets
            .iter()
            .find(|(n, _)| n == &format!("gpui-forge-macos-{arch}.dmg"))
            .cloned()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = assets;
        None
    }
}

/// Downloads an asset into `update_dir()` over the same internal HTTP path
/// `latest_release` uses. The `.part` temp file + rename keeps a
/// half-written download from ever counting as the payload.
fn fetch_asset(url: &str, name: &str) -> Option<PathBuf> {
    let dir = update_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let dest = dir.join(name);
    let part = dir.join(format!("{name}.part"));
    let ok = http_get(url, std::time::Duration::from_secs(300))
        .filter(|res| res.status().is_success())
        .and_then(|mut res| {
            let mut file = std::fs::File::create(&part).ok()?;
            std::io::copy(&mut res.body_mut().as_reader(), &mut file).ok()
        })
        .is_some();
    if ok && std::fs::rename(&part, &dest).is_ok() {
        Some(dest)
    } else {
        let _ = std::fs::remove_file(&part);
        None
    }
}

/// Applies the downloaded update payload and returns true when the
/// spawn worked. Windows waits ~2s, then runs the NSIS setup with the
/// silent flag. macOS waits on the parent's death, mounts the dmg at a
/// fresh mountpoint, swaps the .app, strips quarantine and relaunches.
fn apply_update(file: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        // The installer must not run while this exe is still mapped, or a
        // silent overwrite fails. `cmd /c` waits ~2s (three pings), then
        // starts the NSIS setup with the silent flag. `raw_arg` hands the
        // line to cmd verbatim — `arg`'s Windows escaping emits quotes cmd
        // misreads ("Windows cannot find '\'", #197 review). CREATE_NO_WINDOW
        // keeps the intermediate console hidden.
        let line = format!(
            "ping -n 3 127.0.0.1 >nul & start \"\" \"{}\" /S",
            file.display()
        );
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd")
            .arg("/c")
            .raw_arg(line)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        // Dev runs have no bundle — nothing to swap. Paths containing
        // `'` would break the single-quoted shell line.
        let Some(app) = running_app() else {
            return false;
        };
        if file.to_string_lossy().contains('\'') || app.to_string_lossy().contains('\'') {
            return false;
        }
        // Wait on the parent's death, not a fixed sleep. `mktemp -d` keeps
        // a stale mountpoint from breaking the attach. The rm+open pair
        // swaps the bundle cleanly instead of merging into it.
        let script = format!(
            "while kill -0 $PPID 2>/dev/null; do sleep 0.2; done; \
             mnt=$(mktemp -d /tmp/forge-update.XXXXXX) && \
             hdiutil attach -nobrowse -readonly -mountpoint \"$mnt\" '{}' && \
             ditto \"$mnt/Forge Studio.app\" '{}.new' && \
             hdiutil detach \"$mnt\" -quiet && \
             rm -rf '{}' && \
             mv '{}.new' '{}' && \
             xattr -dr com.apple.quarantine '{}' 2>/dev/null; \
             open '{}'",
            file.display(),
            app.display(),
            app.display(),
            app.display(),
            app.display(),
            app.display(),
            app.display()
        );
        std::process::Command::new("sh")
            .args(["-c", &script])
            .spawn()
            .is_ok()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = file;
        false
    }
}

/// `check_updates('quiet')` — Help → Check for Updates…, and the auto run
/// at startup (the `quiet` arg). Writes `studio.update_status` and
/// `studio.update_url`. A strictly newer tag reports the release and
/// starts the background download on platforms with a self-applying
/// installer. Anything else — same tag, older tag, unreachable API —
/// stays silent in quiet mode.
fn check_updates(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let quiet = args
        .first()
        .is_some_and(|a| a.trim_matches(|c| c == '"' || c == '\'') == "quiet");
    if !quiet {
        status(view, "checking for updates…", cx);
    }
    cx.spawn(async move |view, cx| {
        let outcome = cx
            .background_executor()
            .spawn(async move { latest_release() })
            .await;
        let current = env!("CARGO_PKG_VERSION");
        // Decide the outcome outside the view lock — `view.update` takes a
        // `move` closure, so anything it assigns stays captured.
        let (status_line, ready_msg, download) = match &outcome {
            Some((tag, _url, assets)) => {
                let latest = tag.trim_start_matches('v');
                // Tags carry a zero-padded counter (0.9.003) and the crate
                // reports semver (0.9.3), so compare numerically. Only
                // newer releases count (preview builds stay ahead of the
                // latest stable).
                let keys = (version_key(latest), version_key(current));
                let newer = matches!(keys, (Some(l), Some(c)) if l > c);
                if keys.0.is_none() {
                    // A tag that will not parse means the scheme drifted —
                    // say so instead of a wrong "up to date".
                    (
                        format!("unparseable release tag: {tag}"),
                        (!quiet).then(|| format!("cannot compare tag {tag}")),
                        None,
                    )
                } else if !newer {
                    (
                        format!("up to date ({current})"),
                        (!quiet).then(|| format!("forge-studio {current} is up to date")),
                        None,
                    )
                } else {
                    // Package-managed installs update through the package
                    // manager, not the release page. The .deb and .rpm land
                    // the binary under /usr/lib/gpui-forge.
                    let managed = std::env::current_exe()
                        .is_ok_and(|p| p.starts_with("/usr/lib/gpui-forge"));
                    let asset = (!managed).then(|| update_asset(assets)).flatten();
                    let how = if managed {
                        "update via your package manager (apt/dnf)"
                    } else if asset.is_some() {
                        "downloading — installs on quit, or Help → Install Update"
                    } else {
                        "download the installer from Releases"
                    };
                    (
                        format!("update available: {tag} (you have {current}) — {how}"),
                        Some(format!("forge-studio {tag} available — {how}")),
                        asset.map(|a| (tag.clone(), a)),
                    )
                }
            }
            None => (
                "update check unavailable".to_owned(),
                (!quiet).then(|| "update check failed — no releases or offline".to_owned()),
                None,
            ),
        };
        let update_url = outcome
            .as_ref()
            .map(|(_, u, _)| u.clone())
            .unwrap_or_default();
        view.update(cx, move |view, cx| {
            view.update_state(
                &parse_path("studio.update_status").unwrap(),
                Json::String(status_line),
                cx,
            );
            view.update_state(
                &parse_path("studio.update_url").unwrap(),
                Json::String(update_url),
                cx,
            );
            if let Some(msg) = ready_msg {
                status(view, &msg, cx);
            }
        })
        .ok();
        // The download runs after the status write — it is slow, and the
        // "available" line already told the user.
        if let Some((tag, (name, asset_url))) = download {
            use std::sync::atomic::Ordering::SeqCst;
            if UPDATE_FETCHING.swap(true, SeqCst) {
                return;
            }
            let file = cx
                .background_executor()
                .spawn(async move { fetch_asset(&asset_url, &name) })
                .await;
            UPDATE_FETCHING.store(false, SeqCst);
            if let Some(file) = file {
                *UPDATE_FILE.lock().unwrap() = Some(file);
                view.update(cx, move |view, cx| {
                    view.update_state(
                        &parse_path("studio.update_ready").unwrap(),
                        Json::String(tag.clone()),
                        cx,
                    );
                    view.update_state(
                        &parse_path("studio.update_status").unwrap(),
                        Json::String(format!(
                            "{tag} downloaded — installs on quit, or Help → Install Update"
                        )),
                        cx,
                    );
                    status(
                        view,
                        &format!(
                            "forge-studio {tag} downloaded — installs on quit, or Help → Install Update"
                        ),
                        cx,
                    );
                })
                .ok();
            } else {
                let _ = view.update(cx, move |view, cx| {
                    view.update_state(
                        &parse_path("studio.update_status").unwrap(),
                        Json::String(format!("{tag} download failed — get it from Releases")),
                        cx,
                    );
                });
            }
        }
    })
    .detach();
}

/// Help → Install Update — quits so the quit hook applies the
/// downloaded payload. Spawning the installer here would race the
/// still-running app, so the file stays in `UPDATE_FILE` for the hook.
/// With nothing downloaded the item reports and stays put.
fn install_update(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let ready = UPDATE_FILE
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|f| f.is_file());
    if ready {
        status(view, "installing update — quitting…", cx);
        cx.quit();
    } else {
        status(view, "no update downloaded yet", cx);
    }
}

/// #148 context menu — the row's path may be a dir or a file. `dir_of` picks
/// the folder the action applies to (files act on their parent).
fn context_dir(arg: Option<&String>, shared: &SharedState) -> Option<PathBuf> {
    let mut dir = arg
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| shared.borrow().dir.clone())?;
    if !dir.is_dir() {
        dir.pop();
    }
    Some(dir)
}

/// `files_new(path)` — the tree's "New document here". Creates the first free
/// `untitled{,-N}.forge.yaml` in the folder seeded with the open document's
/// base, then opens it in the Anvil tab.
fn files_new(
    view: &mut ForgeView,
    args: &[String],
    shared: SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(dir) = context_dir(args.first(), &shared) else {
        status(view, "no project folder for the new document", cx);
        return;
    };
    let mut candidate = dir.join("untitled.forge.yaml");
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("untitled-{n}.forge.yaml"));
        n += 1;
    }
    let base = get_path(view.state(), &parse_path("studio.doc_base").unwrap())
        .and_then(Json::as_str)
        .unwrap_or(BASE_ID)
        .to_owned();
    let doc = format!(
        "$schema: {}\nforge: \"1.0\"\nbase: {base}\n\nroot:\n  VStack:\n  style:\n    padding: 16px\n    gap: 8px\n  children:\n    - Text: Hello, Forge!\n",
        gpui_forge_runtime::forge_spec::yaml_schema::schema_url(&base)
    );
    if let Err(e) = std::fs::write(&candidate, &doc) {
        status(
            view,
            &format!("cannot create {}: {e}", candidate.display()),
            cx,
        );
        return;
    }
    status(view, &format!("created {}", candidate.display()), cx);
    // `load_file` refreshes the tree via `load_source`. It lands on Canvas,
    // so re-point at the Anvil tab like `open_path` does.
    load_file(candidate, view, shared, cx);
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(1), cx);
}

/// `files_reveal(path)` — show the file or folder in the OS file manager.
fn files_reveal(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let Some(path) = args.first().map(PathBuf::from) else {
        return;
    };
    let target = if path.is_dir() {
        path.clone()
    } else {
        path.parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| path.clone())
    };
    #[cfg(target_os = "linux")]
    let spawned = std::process::Command::new("xdg-open").arg(&target).spawn();
    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("open").arg(&target).spawn();
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("explorer").arg(&target).spawn();
    match spawned {
        Ok(_) => status(view, &format!("revealed {}", target.display()), cx),
        Err(e) => status(
            view,
            &format!("cannot reveal {}: {e}", target.display()),
            cx,
        ),
    }
}

/// `files_rename(path)` — remember the target, then open the `rename` dialog
/// with the input pre-seeded to the current name (`open_dialog`'s second arg
/// lands in the dialog's `name` field).
fn files_rename(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(path) = args.first().map(PathBuf::from) else {
        return;
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    view.update_state(
        &parse_path("studio.rename_target").unwrap(),
        Json::String(path.display().to_string()),
        cx,
    );
    open_dialog(view, &["rename".to_owned(), name], shared, cx);
}

/// `rename_file()` — the rename dialog's accept action. Reads `studio.rename_target`
/// and the dialog's `name` field, then `fs::rename`s and refreshes the tree.
/// Renaming the open document re-points `shared.file` so a later save doesn't
/// resurrect the old name.
fn rename_file(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let Some(from) = get_path(view.state(), &parse_path("studio.rename_target").unwrap())
        .and_then(|j| j.as_str().map(str::to_owned))
        .map(PathBuf::from)
    else {
        status(view, "nothing to rename", cx);
        return;
    };
    let fields = get_path(view.state(), &parse_path("dialog.state").unwrap())
        .and_then(|j| j.as_str().map(str::to_owned))
        .and_then(|s| serde_json::from_str::<Json>(&s).ok())
        .unwrap_or_default();
    let name = fields["name"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if name.is_empty() || name.contains(['/', '\\']) {
        status(view, "name required (no slashes)", cx);
        return;
    }
    let file_name = || from.file_name().map(|n| n.to_string_lossy().into_owned());
    if from.is_file()
        && file_name().is_some_and(|n| n.ends_with(".forge.yaml"))
        && !name.ends_with(".forge.yaml")
    {
        status(view, "file names must end in .forge.yaml", cx);
        return;
    }
    if from.is_file() && file_name().as_deref() == Some("forge.toml") && name != "forge.toml" {
        status(view, "the project file must be named forge.toml", cx);
        return;
    }
    let Some(parent) = from.parent().map(PathBuf::from) else {
        return;
    };
    let to = parent.join(&name);
    if to == from {
        close_dialog(cx);
        return;
    }
    if to.exists() {
        status(view, &format!("{} already exists", to.display()), cx);
        return;
    }
    if let Err(e) = std::fs::rename(&from, &to) {
        status(view, &format!("cannot rename {}: {e}", from.display()), cx);
        return;
    }
    if shared.borrow().file.as_deref() == Some(from.as_path()) {
        shared.borrow_mut().file = Some(to.clone());
        if file_watches(view, &shared) {
            watch_file(to.clone(), shared.clone(), cx);
        }
    }
    refresh_files(view, &parent, cx);
    refresh_assets(view, &parent, cx);
    refresh_themes(view, &parent, cx);
    status(view, &format!("renamed to {}", to.display()), cx);
    close_dialog(cx);
}

/// `window.close_dialog` can't run mid-update (windows are out of the slot
/// map) — the same defer `open_dialog` uses for opening, for closing.
fn close_dialog(cx: &mut Context<ForgeView>) {
    let app = cx.to_async();
    cx.foreground_executor()
        .spawn(async move {
            app.update(|cx| {
                for handle in cx.windows() {
                    let _ = handle.update(cx, |_, window, cx| window.close_dialog(cx));
                }
            });
        })
        .detach();
}

/// `preview_in_host()` — spawn the out-of-process preview host (#97) on the
/// current document. The host renders its own GPUI graph. Studio feeds it
/// the doc path over the JSON control channel and reads its events back.
/// `call`/`state` lines play the same role as the embedded preview's sinks.
fn preview_in_host(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    // `load` for file-backed docs (also seeds the host's base_dir). Unsaved
    // documents go over `source` — the editor buffer is the document.
    let file = shared.borrow().file.clone();
    // One host binary per base — `forge-preview-guise` for guise docs, and
    // the plain `forge-preview` stays the gpui-kit host (#96).
    let base = get_path(view.state(), &parse_path("studio.doc_base").unwrap())
        .and_then(Json::as_str)
        .unwrap_or(BASE_ID)
        .to_owned();
    // #156 — ratatui docs render in-process on the canvas card. No host —
    // it would only stream frames nothing paints.
    if base == "ratatui" {
        status(
            view,
            "ratatui documents render in-canvas — there is no host to prove",
            cx,
        );
        console_open(view, shared, cx);
        return;
    }
    let Some(binary) = find_preview_binary(&base) else {
        status(
            view,
            &format!("no proof host for base `{base}` — build `forge-preview-{base}`"),
            cx,
        );
        console_open(view, shared, cx);
        return;
    };
    console_open(view, shared.clone(), cx);
    studio_log::write(&format!("proof in host: spawning {}", binary.display()));
    let spawned = preview_command(&binary, &base)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => {
            status(
                view,
                &format!("cannot spawn forge-preview: {e} — build it with `cargo xtask host`"),
                cx,
            );
            return;
        }
    };
    // stderr lands in the run's log file — release builds carry no console
    // for it to reach.
    if let Some(stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stderr)
                .lines()
                .map_while(Result::ok)
                .filter(|l| !l.trim().is_empty())
            {
                studio_log::write(&format!("[preview] {line}"));
            }
        });
    }
    let Some(stdin) = child.stdin.take() else {
        status(view, "cannot spawn forge-preview: no stdin", cx);
        return;
    };
    let generation = HOST_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    // stdout → HostEvent lines, one JSON value per line. EOF (host exit or a
    // restart's kill) reports `Closed` so the pump loop below can retire.
    let (tx, rx) = std::sync::mpsc::channel::<HostEvent>();
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
            {
                let Ok(v) = serde_json::from_str::<Json>(&line) else {
                    continue;
                };
                let event = match v["event"].as_str() {
                    Some("ready") => HostEvent::Ready {
                        base: v["base"].as_str().unwrap_or_default().to_owned(),
                    },
                    Some("diagnostics") => {
                        HostEvent::Diagnostics(v["items"].as_array().cloned().unwrap_or_default())
                    }
                    Some("call") => {
                        HostEvent::Call(v["call"].as_str().unwrap_or_default().to_owned())
                    }
                    Some("state") => HostEvent::State(v["state"].clone()),
                    Some("frame_rgba") => HostEvent::FrameRgba {
                        w: v["w"].as_u64().unwrap_or(0) as u32,
                        h: v["h"].as_u64().unwrap_or(0) as u32,
                        data: v["data"].as_str().unwrap_or_default().to_owned(),
                    },
                    Some("frame") => HostEvent::Frame {
                        seq: v["seq"].as_u64().unwrap_or(0),
                        cols: v["cols"].as_u64().unwrap_or(80) as u16,
                        rows: v["rows"].as_u64().unwrap_or(24) as u16,
                        data: v["data"].as_str().unwrap_or_default().to_owned(),
                    },
                    _ => continue,
                };
                if tx.send(event).is_err() {
                    return;
                }
            }
            let _ = tx.send(HostEvent::Closed { generation });
        });
    }
    // Restart the host against the fresh path — the killed host's reader hits
    // EOF and its pump retires on `Closed` (ignored for the new generation).
    {
        let mut guard = HOST.lock().unwrap();
        if let Some(mut old) = guard.take() {
            let _ = old.child.kill();
            let _ = old.child.wait();
        }
        *guard = Some(Host {
            child,
            stdin,
            generation,
        });
    }
    if let Some(path) = &file {
        host_send(&json!({"cmd":"load","doc":path.display().to_string()}));
    } else {
        host_send_source(view, &shared);
    }
    host_send(&json!({"cmd":"dnd","on":true}));
    host_send_theme(view, cx);
    pane_sync(shared.clone(), cx);
    cx.spawn(async move |view, cx| {
        let mut last_rect: Option<String> = None;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(50))
                .await;
            let mut events = Vec::new();
            while let Ok(event) = rx.try_recv() {
                let done = matches!(event, HostEvent::Closed { .. });
                events.push(event);
                if done {
                    break;
                }
            }
            // #120 Phase 1 — poll the canvas slot's bounds + send frame_rect
            // so the host can float its window over the Studio card
            // (fake-embed position tracking).
            if let Ok(Some((WindowBounds::Windowed(wb), b))) = view.update(cx, |view, cx| {
                view.preview_bounds("canvas")
                    .and_then(|cell| *cell.borrow())
                    .and_then(|b| {
                        let wb = cx
                            .windows()
                            .first()
                            .and_then(|h| h.update(cx, |_, w, _| w.window_bounds()).ok());
                        wb.map(|wb| (wb, b))
                    })
            }) {
                // window space → screen space: add the window's origin
                let rect = json!({
                    "cmd": "frame_rect",
                    "x": f64::from(wb.origin.x) + f64::from(b.origin.x),
                    "y": f64::from(wb.origin.y) + f64::from(b.origin.y),
                    "w": f64::from(b.size.width),
                    "h": f64::from(b.size.height),
                });
                // Send only on change — unconditional sends at 20Hz are
                // pure noise for an idle canvas.
                let key = rect.to_string();
                if last_rect.as_deref() != Some(key.as_str()) {
                    last_rect = Some(key);
                    host_send(&rect);
                }
            }
            if events.is_empty() {
                continue;
            }
            let mut done = false;
            let alive = view
                .update(cx, |view, cx| {
                    for event in events.drain(..) {
                        done = matches!(event, HostEvent::Closed { .. });
                        host_event(view, event, &shared, cx);
                    }
                })
                .is_ok();
            if done || !alive {
                return;
            }
        }
    })
    .detach();
    status(view, "proof host launched", cx);
}

/// A line decoded from the host's stdout — the out-of-process twin of the
/// embedded preview's `on_hook`/`on_state` sinks.
fn host_event(
    view: &mut ForgeView,
    event: HostEvent,
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    match event {
        HostEvent::Ready { base } => {
            view.update_state(
                &parse_path("studio.host").unwrap(),
                Json::String(format!("preview host: {base}")),
                cx,
            );
            status(view, &format!("proof host ready ({base})"), cx);
            // #120 — `FORGE_EMBED` / `?mode=embedded` marks the canvas
            // card embedded: the host floats over it via frame_rect.
            let mode = if std::env::var_os("FORGE_EMBED").is_some() {
                "embedded"
            } else {
                "remote"
            };
            view.update_state(
                &parse_path("preview.mode").unwrap(),
                Json::String(mode.to_owned()),
                cx,
            );
        }
        HostEvent::Diagnostics(items) => {
            // The host checks with ITS base's catalogs — for a foreign-base
            // doc these are the accurate diagnostics, not Studio's own.
            let text = if items.is_empty() {
                "no problems".to_owned()
            } else {
                items
                    .iter()
                    .map(|i| {
                        i.as_str().map(str::to_owned).unwrap_or_else(|| {
                            let line = i["line"].as_u64().unwrap_or(0);
                            let col = i["col"].as_u64().unwrap_or(0);
                            let msg = i["message"].as_str().unwrap_or_default();
                            match i["hint"].as_str() {
                                Some(hint) => format!("{line}:{col}: {msg} — {hint}"),
                                None => format!("{line}:{col}: {msg}"),
                            }
                        })
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            // Squiggle markers for the source editor — objects only. Bare
            // strings carry no position.
            let markers = Json::Array(items.iter().filter(|i| i.is_object()).cloned().collect());
            view.update_state(
                &parse_path("studio.diagnostics").unwrap(),
                Json::String(text),
                cx,
            );
            view.update_state(
                &parse_path("studio.problem_variant").unwrap(),
                Json::String(if items.is_empty() {
                    "Success".into()
                } else {
                    "Error".into()
                }),
                cx,
            );
            view.update_state(&parse_path("studio.markers").unwrap(), markers, cx);
        }
        HostEvent::Call(call) => {
            let (name, args) = parse_call(&call);
            dispatch(view, &name, &args, shared, cx);
            // The dispatch may have mutated the preview doc (place/move/drop)
            // — push the synced source back so the host re-renders it.
            host_send_source(view, shared);
        }
        HostEvent::State(state) => {
            view.update_state(
                &parse_path("preview.state").unwrap(),
                Json::String(state.to_string()),
                cx,
            );
            mirror_document_state(view, &state, cx);
        }
        HostEvent::FrameRgba { w, h, data } => {
            view.update_state(
                &parse_path("preview.frame_rgba").unwrap(),
                Json::String(data),
                cx,
            );
            let _ = (w, h); // dims for the image arm when it lands
        }
        HostEvent::Frame {
            seq,
            cols,
            rows,
            data,
        } => {
            // #120 Phase 3 — the ANSI stream chunk lands in `preview.frame`.
            // the card's emulator consumes it by `seq`.
            view.update_state(
                &parse_path("preview.frame").unwrap(),
                serde_json::json!({"seq": seq, "cols": cols, "rows": rows, "data": data}),
                cx,
            );
        }
        HostEvent::Closed { generation } => {
            let mut guard = HOST.lock().unwrap();
            if guard.as_ref().is_some_and(|h| h.generation == generation) {
                if let Some(mut host) = guard.take() {
                    let _ = host.child.kill();
                    let _ = host.child.wait();
                }
                drop(guard);
                view.update_state(&parse_path("studio.host").unwrap(), Json::Null, cx);
                status(view, "proof host exited", cx);
            }
        }
        // Stream-pane DnD events — only pane hosts emit them. The pane
        // reader maps each onto `preview.panes.<id>.*` in `pane_sync`.
        HostEvent::Zone(_) | HostEvent::DropTarget(_) | HostEvent::Drop(_) => {}
    }
}

/// State paths the preview (embedded or hosted) mirrors into the shell so
/// outline/inspector interactions work identically either way. Writes are
/// skipped when the value already matches — the host echoes `document.selected`
/// back on `select`, and without the guard that echo would loop forever.
fn mirror_document_state(view: &mut ForgeView, state: &Json, cx: &mut Context<ForgeView>) {
    let selected = parse_path("document.selected").unwrap();
    let value = get_path(state, &selected).cloned().unwrap_or(Json::Null);
    if get_path(view.state(), &selected) != Some(&value) {
        view.update_state(&selected, value, cx);
        if let Some(path) = get_path(view.state(), &selected).and_then(|j| j.as_str()) {
            let path = path.to_owned();
            view.update_state(
                &parse_path("status.message").unwrap(),
                Json::String(format!("selected {path}")),
                cx,
            );
        }
    }
    let drop_target = parse_path("studio.drop_target").unwrap();
    let value = get_path(state, &drop_target).cloned().unwrap_or(Json::Null);
    if get_path(view.state(), &drop_target) != Some(&value) {
        view.update_state(&drop_target, value, cx);
    }
}

/// Sends one JSON line to the running host's stdin — a no-op without a host.
fn host_send(value: &Json) {
    use std::io::Write;
    let mut guard = HOST.lock().unwrap();
    if let Some(host) = guard.as_mut() {
        let _ = writeln!(host.stdin, "{value}");
        let _ = host.stdin.flush();
    }
}

/// Pushes the current `editor.source` to the host — after doc mutations and
/// on every edit, so the out-of-process preview stays live-synced.
fn host_send_source(view: &ForgeView, shared: &SharedState) {
    let dir = shared.borrow().dir.clone();
    host_send(&json!({"cmd":"source","src": source(view),"dir": dir}));
}

/// Sends the current theme to the host — the registry name when `studio.theme`
/// names a config, else just the light/dark mode.
/// The `theme` command payload — registry name when `studio.theme` names a
/// theme, else just the light/dark flag. Shared by the main host and pane
/// hosts so a theme preview applies to every live preview.
/// The `theme` command: name and/or dark flag plus the resolved palette.
/// Foreign hosts can't look Forge theme names up, but `colors` gives every
/// host the actual hex values to paint with — `Hsla` serializes to
/// `#rrggbbaa`, so `ThemeColor`'s `Serialize` produces `{field: "#hex"}`.
fn theme_cmd(view: &ForgeView, theme: &Theme) -> Json {
    let colors = serde_json::to_value(theme.colors).unwrap_or_default();
    let dark = get_path(view.state(), &parse_path("studio.dark").unwrap())
        .and_then(|j| j.as_bool())
        .unwrap_or_default();
    let mut cmd = json!({"cmd":"theme","dark": dark,"colors": colors});
    if let Some(name) = get_path(view.state(), &parse_path("studio.theme").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned)
    {
        cmd["name"] = Json::from(name);
    }
    cmd
}

/// A pane's theme mode — `preview.panes.<id>.mode`: `follow` (default —
/// Studio's theme), `dark`, or `light`. Dark/light-only bases pin their own
/// appearance here instead of silently degrading (#144). A pinned pane gets
/// a bare dark/light command — a named theme or palette would paint the
/// *wrong* mode's colors.
fn pane_theme_cmd(theme: &Json, view: &ForgeView, id: &str) -> Json {
    match get_path(view.state(), &pane_state_path(id, "mode")).and_then(|j| j.as_str()) {
        Some("dark") => json!({"cmd":"theme","dark": true,"colors":{}}),
        Some("light") => json!({"cmd":"theme","dark": false,"colors":{}}),
        _ => theme.clone(),
    }
}

fn host_send_theme(view: &ForgeView, cx: &App) {
    host_send(&theme_cmd(view, cx.theme()));
}

/// Media globs the Stockpile tab lists — images, video, fonts. Keep the
/// `forge.Files` `filter:` in `studio.forge.yaml` in sync.
const ASSET_GLOBS: &[&str] = &[
    "*.png", "*.jpg", "*.jpeg", "*.gif", "*.webp", "*.svg", "*.ico", "*.bmp", "*.avif", "*.mp4",
    "*.webm", "*.mov", "*.mkv", "*.ttf", "*.otf", "*.woff", "*.woff2",
];

const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "ico", "bmp", "avif",
];

/// The directory the Stockpile tab browses for `root`: the project's
/// `[assets] dir` when the manifest names one, else `<root>/assets` when it
/// exists, else the root itself.
fn assets_root(root: &std::path::Path) -> PathBuf {
    let declared = std::fs::read_to_string(root.join("forge.toml"))
        .ok()
        .and_then(|src| manifest_section(&src, "assets", "dir"))
        .map(|d| root.join(d));
    declared.filter(|d| d.is_dir()).unwrap_or_else(|| {
        let guess = root.join("assets");
        if guess.is_dir() {
            guess
        } else {
            root.to_path_buf()
        }
    })
}

/// Seeds the Stockpile tab: `studio.assets_dir` names the browsed root and
/// `studio.asset_files` is the flattened media listing the zooms iterate.
/// `assets_all` widens the listing to every supported file under the
/// project directory — the declared assets dir otherwise.
fn refresh_assets(view: &mut ForgeView, root: &std::path::Path, cx: &mut Context<ForgeView>) {
    let (all, project) = {
        let s = view.state();
        (
            s["studio"]["assets_all"].as_bool().unwrap_or(false),
            s["studio"]["project"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        )
    };
    let dir = if all && !project.is_empty() {
        PathBuf::from(project)
    } else if all {
        root.to_path_buf()
    } else {
        assets_root(root)
    };
    seed_asset_listing(view, &dir, cx);
}

/// Writes `assets_dir` + `asset_files` for `dir` — the flat listing of
/// supported media under it, folders flattened away.
fn seed_asset_listing(view: &mut ForgeView, dir: &std::path::Path, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.assets_dir").unwrap(),
        Json::String(dir.display().to_string()),
        cx,
    );
    let mut budget = 800usize;
    let filters: Vec<String> = ASSET_GLOBS.iter().map(|s| s.to_string()).collect();
    let entries = gpui_forge_runtime::render::scan_files(dir, &filters, 6, false, &mut budget);
    let mut files = Vec::new();
    flatten_assets(&entries, dir, &mut files);
    view.update_state(
        &parse_path("studio.asset_files").unwrap(),
        Json::Array(files),
        cx,
    );
}

/// The Assets scope checkbox flipped — re-seed the listing under the
/// project root, the open document's folder, or the cwd as a last resort.
fn assets_scope(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let root = {
        let s = view.state();
        let project = s["studio"]["project"].as_str().unwrap_or_default();
        let doc_dir = s["studio"]["doc_dir"].as_str().unwrap_or_default();
        if !project.is_empty() {
            PathBuf::from(project)
        } else if !doc_dir.is_empty() {
            PathBuf::from(doc_dir)
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }
    };
    refresh_assets(view, &root, cx);
}

/// `Tabs#panes` changed — a click into the Stockpile tab re-seeds the media
/// listing so the grid never shows a folder the app left behind.
fn pane_selected(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let tab = view.state()["studio"]["tab"].as_i64().unwrap_or_default();
    if tab == 5 {
        assets_scope(view, cx);
    }
}

/// The project's theme dir: `[themes] dir` in `forge.toml` when declared,
/// else `<root>/themes`. Mirrors `emit_themes`' project half in forge-cli.
fn themes_root(root: &std::path::Path) -> PathBuf {
    std::fs::read_to_string(root.join("forge.toml"))
        .ok()
        .and_then(|src| manifest_section(&src, "themes", "dir"))
        .map(|d| root.join(d))
        .unwrap_or_else(|| root.join("themes"))
}

/// Loads the project's theme JSONs into the shared registry and re-seeds
/// the Oxide tab's select lists so project themes appear alongside the
/// shipped catalog. Theme names key the registry entries — a project
/// theme with the same name replaces the shipped one, matching `forge
/// build`'s project-wins merge.
fn refresh_themes(view: &mut ForgeView, root: &std::path::Path, cx: &mut Context<ForgeView>) {
    // A doc refresh names the doc's folder — when a project is open its
    // themes are the ones that matter, so prefer the project root.
    let project = view.state()["studio"]["project"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let root = if project.is_empty() {
        root.to_path_buf()
    } else {
        PathBuf::from(project)
    };
    let dir = themes_root(&root);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            if e.path().extension().and_then(|s| s.to_str()) == Some("json")
                && let Ok(content) = std::fs::read_to_string(e.path())
            {
                let _ = ThemeRegistry::global_mut(cx).load_themes_from_str(&content);
            }
        }
    }
    let sorted = ThemeRegistry::global(cx).sorted_themes();
    let light_themes: Vec<String> = sorted
        .iter()
        .filter(|t| !t.mode.is_dark())
        .map(|t| t.name.to_string())
        .collect();
    let dark_themes: Vec<String> = sorted
        .iter()
        .filter(|t| t.mode.is_dark())
        .map(|t| t.name.to_string())
        .collect();
    let mut all_themes = Vec::with_capacity(light_themes.len() + dark_themes.len() + 2);
    all_themes.push("--- Light Themes ---".to_string());
    all_themes.extend(light_themes.iter().cloned());
    all_themes.push("--- Dark Themes ---".to_string());
    all_themes.extend(dark_themes.iter().cloned());
    for (key, list) in [
        ("studio.light_themes", light_themes),
        ("studio.dark_themes", dark_themes),
        ("studio.all_themes", all_themes),
    ] {
        view.update_state(
            &parse_path(key).unwrap(),
            Json::Array(list.into_iter().map(Json::String).collect()),
            cx,
        );
    }
}

/// `scan_files` returns nested `{name,path,dir,children}` entries — the
/// thumbnail/grid zooms want one flat row per media file.
fn flatten_assets(entries: &[Json], root: &std::path::Path, out: &mut Vec<Json>) {
    for entry in entries {
        if entry["dir"].as_bool().unwrap_or(false) {
            if let Some(children) = entry["children"].as_array() {
                flatten_assets(children, root, out);
            }
            continue;
        }
        let path = entry["path"].as_str().unwrap_or_default();
        let name = entry["name"].as_str().unwrap_or_default();
        let ext = std::path::Path::new(name)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let rel = std::path::Path::new(path)
            .strip_prefix(root)
            .map(|r| r.display().to_string())
            .unwrap_or_else(|_| name.to_owned());
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or_default();
        out.push(serde_json::json!({
            "name": name,
            "rel": rel,
            "path": path,
            "ext": ext.clone(),
            "img": IMAGE_EXTS.contains(&ext.as_str()),
            "size": size,
        }));
    }
}

/// The `forge` CLI beside the running Studio — the same sibling-binary
/// convention the preview hosts use. `EXE_SUFFIX` covers `forge.exe` on
/// Windows, where a bare `forge` path never matches a file.
fn find_forge_binary() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|d| d.join(format!("forge{}", std::env::consts::EXE_SUFFIX)))
        .filter(|p| p.is_file())
}

/// The loaded project's manifest path — `forge.toml` under `project_dir`.
fn project_manifest(shared: &SharedState) -> Option<PathBuf> {
    shared
        .borrow()
        .project_dir
        .as_ref()
        .map(|d| d.join("forge.toml"))
        .filter(|p| p.is_file())
}

/// Project → Build Skeleton — `forge skeleton <manifest>` generates each
/// application's scaffold (`app/src/main.rs` et al.) from the declared
/// docs. Synchronous — the emit is fast — so its stdout/stderr reach the
/// status bar.
fn build_skeleton(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let Some(toml) = project_manifest(&shared) else {
        status(view, "open a project first — no forge.toml", cx);
        return;
    };
    let Some(forge) = find_forge_binary() else {
        status(view, "no `forge` binary next to studio", cx);
        return;
    };
    match std::process::Command::new(&forge)
        .arg("skeleton")
        .arg(&toml)
        .output()
    {
        Ok(out) => {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            let msg = if msg.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_owned()
            } else {
                msg
            };
            status(
                view,
                &if msg.is_empty() {
                    format!("skeleton rc {}", out.status.code().unwrap_or(-1))
                } else {
                    msg
                },
                cx,
            );
        }
        Err(e) => status(view, &format!("forge skeleton failed: {e}"), cx),
    }
}

/// Project → Demo — `forge preview <manifest>` builds the generated app
/// and starts it. The build runs detached — it can take a while — so
/// the status bar says what is running rather than blocking the UI.
fn demo_app(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let Some(toml) = project_manifest(&shared) else {
        status(view, "open a project first — no forge.toml", cx);
        return;
    };
    let Some(forge) = find_forge_binary() else {
        status(view, "no `forge` binary next to studio", cx);
        return;
    };
    match std::process::Command::new(&forge)
        .arg("preview")
        .arg(&toml)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
    {
        Ok(_) => status(view, "building + launching the demo app…", cx),
        Err(e) => status(view, &format!("forge preview failed: {e}"), cx),
    }
}

/// The `forge-preview{,-base}` binary for `base` — next to the running
/// executable, or in the nested `hosts/<base>` workspace for links-conflicted
/// bases (#95). `None` when no host exists for the base.
fn find_preview_binary(base: &str) -> Option<PathBuf> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let exe = std::env::consts::EXE_SUFFIX;
    let named = dir
        .as_ref()
        .map(|d| d.join(format!("forge-preview-{base}{exe}")));
    let nested = dir.as_ref().and_then(|d| {
        let profile = d.file_name()?;
        let root = d.parent()?.parent()?;
        let p = root.join(format!(
            "hosts/{base}/target/{}/forge-preview-{base}{exe}",
            profile.to_string_lossy()
        ));
        p.exists().then_some(p)
    });
    named.filter(|p| p.exists()).or(nested).or_else(|| {
        (base == BASE_ID).then(|| {
            dir.map(|d| d.join(format!("forge-preview{exe}")))
                .unwrap_or_else(|| PathBuf::from(format!("forge-preview{exe}")))
        })
    })
}

// ── Declared remote preview panes ────────────────────────────────────
// A `forge.Preview` with `remote:` + `id:` declares its own preview host.
// `base:` picks the host binary (empty → the document's base). `doc:`
// picks the document (a doc-relative path, a named ref's head-less body, or
// the parent document when absent). `pane_sync` diffs declared panes against
// running hosts, spawns/kills deltas, streams each pane's document, and
// `frame_rect`s each host window over its tracked slot.

/// A remote `forge.Preview` pane declared in the open document.
struct PaneSpec {
    /// The pane's `#id` — also the `preview_bounds` key its slot tracks.
    id: String,
    base: String,
    /// `doc:` — doc-relative path, ref name, or none (the parent document).
    doc: Option<String>,
    /// `mode:` — `embedded` floats the host window over the slot. `stream`
    /// routes the host's `frame` events into `preview.panes.<id>.frame`.
    mode: String,
}

impl PaneSpec {
    /// Panes that want the slot rect — windowed hosts float on it, streaming
    /// hosts use it to size their headless grid.
    fn wants_frame_rect(&self) -> bool {
        self.mode == "embedded" || self.mode == "stream"
    }
}

static HOSTS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (String, Host)>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
static PANE_SYNC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PANE_STDERR: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, StderrTail>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(Default::default()));

fn pane_send(id: &str, value: &Json) {
    use std::io::Write;
    let mut guard = HOSTS.lock().unwrap();
    if let Some((_, host)) = guard.get_mut(id) {
        let _ = writeln!(host.stdin, "{value}");
        let _ = host.stdin.flush();
    }
}

/// Does any top-level X11 window carry `_NET_WM_PID == pid`? `None` when the
/// check can't run (no X connection — e.g. wayland-only) — the caller treats
/// that as "can't tell", not "no window".
#[cfg(target_os = "linux")]
fn x11_pid_has_window(pid: u32) -> Option<bool> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;
    let pid_atom = conn
        .intern_atom(false, b"_NET_WM_PID")
        .ok()?
        .reply()
        .ok()?
        .atom;
    // `_NET_WM_PID` sits on the client window. Under XWayland/XWM (WSLg) a
    // toplevel needn't be a direct child of root, so walk the whole tree
    // rather than `query_tree(root)`'s first level alone.
    let tree = conn.query_tree(root).ok()?.reply().ok()?;
    let mut stack: Vec<u32> = tree.children.to_vec();
    let mut visited = 0usize;
    while let Some(win) = stack.pop() {
        if visited >= 512 {
            break;
        }
        visited += 1;
        let ours = conn
            .get_property(false, win, pid_atom, AtomEnum::CARDINAL, 0, 1)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().and_then(|mut v| v.next()))
            == Some(pid);
        if ours {
            return Some(true);
        }
        if let Some(children) = conn.query_tree(win).ok().and_then(|c| c.reply().ok()) {
            stack.extend_from_slice(&children.children);
        }
    }
    Some(false)
}

#[cfg(not(target_os = "linux"))]
fn x11_pid_has_window(_pid: u32) -> Option<bool> {
    None
}

/// Literal string prop — pane declarations are static metadata, not bindings.
fn pane_prop<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    node.props
        .iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v)| match v {
            Value::String(s) | Value::Enum(s) => Some(s.as_str()),
            _ => None,
        })
}

/// Every `forge.Preview` with a non-empty `remote:` in the *rendered* tree —
/// control flow evaluates against view state, so a `match`/`if` arm's pane
/// only spawns while that branch is live. Panes without `id:` can't be
/// addressed — counted in `skipped`.
fn remote_panes(view: &ForgeView, node: &Node, out: &mut Vec<PaneSpec>, skipped: &mut usize) {
    if node.element.namespace.as_deref() == Some("forge")
        && node.element.name == "Preview"
        && pane_prop(node, "remote").is_some_and(|s| !s.is_empty())
    {
        match node.id.clone() {
            Some(id) => out.push(PaneSpec {
                id,
                base: pane_prop(node, "base").unwrap_or_default().to_owned(),
                doc: pane_prop(node, "doc").map(str::to_owned),
                mode: pane_prop(node, "mode").unwrap_or_default().to_owned(),
            }),
            None => *skipped += 1,
        }
    }
    // Which children render decides which panes exist — walk the branch the
    // control flow actually selects, never a hidden arm.
    match &node.control {
        Some(Control::If {
            when,
            test,
            otherwise,
        }) => {
            let arm = if view.condition(when, test) {
                &node.children
            } else {
                otherwise
            };
            for child in arm {
                remote_panes(view, child, out, skipped);
            }
        }
        Some(Control::For {
            source, otherwise, ..
        }) => {
            let arm = if view.for_items(source).is_empty() {
                otherwise
            } else {
                &node.children
            };
            for child in arm {
                remote_panes(view, child, out, skipped);
            }
        }
        Some(Control::Match {
            source,
            cases,
            otherwise,
            ..
        }) => {
            let resolved = view.resolve(source);
            let arm = cases
                .iter()
                .find(|c| view.value_eq(&view.resolve(&c.value), &resolved))
                .map(|c| &c.children)
                .unwrap_or(otherwise);
            for child in arm {
                remote_panes(view, child, out, skipped);
            }
        }
        _ => {
            for child in &node.children {
                remote_panes(view, child, out, skipped);
            }
        }
    }
}

/// Spawns `forge-preview-{base}` for a declared pane — stdin feeds commands,
/// stdout drains on a thread (pane events stay inside their own document).
/// Pane host stdout events — `(pane_id, event)` — drained each pane-sync
/// tick so streaming bases' frames land in `preview.panes.<id>.*` state.
type PaneEvent = (String, HostEvent);
static PANE_EVENTS: std::sync::LazyLock<(
    std::sync::mpsc::Sender<PaneEvent>,
    std::sync::Mutex<std::sync::mpsc::Receiver<PaneEvent>>,
)> = std::sync::LazyLock::new(|| {
    let (tx, rx) = std::sync::mpsc::channel();
    (tx, std::sync::Mutex::new(rx))
});

/// #156 — a drop's Studio-side payload awaiting the host's resolved path:
/// `pane id → (kind, payload)` where `kind` is `component` or `node`.
/// `pane_drop`/`pane_move` stash it. The pane's `drop` event commits it.
static PANE_DND: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (String, String)>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// The `Command` for a preview host — older-gpui bases can't talk to newer
/// Wayland compositors (`UnsupportedVersion`), so non-default hosts get X11
/// via XWayland. Streaming bases (iced/ratatui) have no window — the env is
/// inert there.
fn preview_command(binary: &PathBuf, base: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new(binary);
    if base != BASE_ID {
        cmd.env("WAYLAND_DISPLAY", "")
            .env("XDG_SESSION_TYPE", "x11");
    }
    cmd
}

/// A pane's last stderr lines — the pane drains stderr rather than
/// inherits it, so a host panic would otherwise leave no trace. A short
/// ring holds the tail, which the code reports when the host exits.
type StderrTail = std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<String>>>;

fn stderr_tail(map: &std::collections::HashMap<String, StderrTail>, id: &str) -> Option<String> {
    map.get(id).and_then(|t| {
        t.lock()
            .unwrap()
            .iter()
            .rev()
            .find(|l| !l.trim().is_empty())
            .cloned()
    })
}

fn spawn_pane(base: &str, id: &str) -> Option<(Host, StderrTail)> {
    let binary = find_preview_binary(base)?;
    let mut child = preview_command(&binary, base)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        // Drained, not inherited — a pane's panics/debug dumps would spam
        // Studio's own stderr (and crash-looping hosts spam it per respawn).
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    let tail: StderrTail = Default::default();
    if let Some(stderr) = child.stderr.take() {
        let tail = tail.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stderr)
                .lines()
                .map_while(Result::ok)
            {
                let mut ring = tail.lock().unwrap();
                if ring.len() >= 30 {
                    ring.pop_front();
                }
                ring.push_back(line);
            }
        });
    }
    if let Some(stdout) = child.stdout.take() {
        let tx = PANE_EVENTS.0.clone();
        let id = id.to_owned();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
            {
                let Ok(v) = serde_json::from_str::<Json>(&line) else {
                    continue;
                };
                let event = match v["event"].as_str() {
                    Some("ready") => HostEvent::Ready {
                        base: v["base"].as_str().unwrap_or_default().to_owned(),
                    },
                    Some("diagnostics") => {
                        HostEvent::Diagnostics(v["items"].as_array().cloned().unwrap_or_default())
                    }
                    Some("call") => {
                        HostEvent::Call(v["call"].as_str().unwrap_or_default().to_owned())
                    }
                    Some("zone") => {
                        HostEvent::Zone(v["path"].as_str().unwrap_or_default().to_owned())
                    }
                    Some("drop_target") => {
                        HostEvent::DropTarget(v["path"].as_str().unwrap_or_default().to_owned())
                    }
                    Some("drop") => {
                        HostEvent::Drop(v["path"].as_str().unwrap_or_default().to_owned())
                    }
                    Some("frame") => HostEvent::Frame {
                        seq: v["seq"].as_u64().unwrap_or(0),
                        cols: v["cols"].as_u64().unwrap_or(80) as u16,
                        rows: v["rows"].as_u64().unwrap_or(24) as u16,
                        data: v["data"].as_str().unwrap_or_default().to_owned(),
                    },
                    Some("frame_rgba") => HostEvent::FrameRgba {
                        w: v["w"].as_u64().unwrap_or(0) as u32,
                        h: v["h"].as_u64().unwrap_or(0) as u32,
                        data: v["data"].as_str().unwrap_or_default().to_owned(),
                    },
                    _ => continue,
                };
                if tx.send((id.clone(), event)).is_err() {
                    return;
                }
            }
            let _ = tx.send((id, HostEvent::Closed { generation: 0 }));
        });
    }
    let stdin = child.stdin.take()?;
    Some((
        Host {
            child,
            stdin,
            generation: HOST_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
        },
        tail,
    ))
}

/// The `source` command for a pane — a named ref becomes a document clone
/// with the ref body as root. No `doc:` previews the parent buffer.
fn pane_doc_source(view: &ForgeView, pane: &PaneSpec, dir: &str) -> Json {
    match pane.doc.as_deref() {
        Some(name) => {
            let Some(mut doc) = view.document().cloned() else {
                return json!({"cmd":"source","src":"","dir":dir});
            };
            doc.root = view
                .document()
                .and_then(|d| {
                    d.refs
                        .iter()
                        .find(|(n, _)| n == name)
                        .map(|(_, b)| b.clone())
                })
                .unwrap_or_default();
            if !pane.base.is_empty() {
                doc.base = Some(pane.base.clone());
            }
            json!({
                "cmd": "source",
                "src": yaml::to_string(&doc, &yaml::WriteOptions::default()),
                "dir": dir,
            })
        }
        None => json!({"cmd": "source", "src": source(view), "dir": dir}),
    }
}

/// Starts the pane-sync task once. Diffs declared `remote:` panes against
/// running hosts every 200ms, spawns/kills deltas, streams each pane's doc
/// on change, and floats each host window over its `preview_bounds(id)` slot.
fn pane_sync(shared: SharedState, cx: &mut Context<ForgeView>) {
    if PANE_SYNC.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    cx.spawn(async move |view, cx| {
        let mut fed: std::collections::HashMap<String, String> = Default::default();
        let mut rects: std::collections::HashMap<String, String> = Default::default();
        let mut themes: std::collections::HashMap<String, String> = Default::default();
        let mut deaths: std::collections::HashMap<String, u32> = Default::default();
        let mut gave_up: std::collections::HashSet<String> = Default::default();
        // Pane id → (spawn time, child pid) for windowed hosts not yet seen to
        // map a window. Probed once after a grace period — a live process with
        // no window (e.g. old-gpui on WSLg) is as useless as a dead one.
        let mut pending: std::collections::HashMap<String, (std::time::Instant, u32)> =
            Default::default();
        let mut last_skipped = 0usize;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;
            let Ok(work) = view.update(cx, |view, cx| {
                let mut panes = Vec::new();
                let mut skipped = 0usize;
                if let Some(doc) = view.document() {
                    remote_panes(view, &doc.root, &mut panes, &mut skipped);
                }
                // Pane host events — a `mode: stream` pane's frames land in
                // `preview.panes.<id>.*` so its card renders the grid. Other
                // panes' stdout (iced's debug grid) stays drained.
                let streams: std::collections::HashSet<&str> = panes
                    .iter()
                    .filter(|p| p.mode == "stream")
                    .map(|p| p.id.as_str())
                    .collect();
                while let Ok((pid, ev)) = PANE_EVENTS.1.lock().unwrap().try_recv() {
                    match ev {
                        HostEvent::Frame {
                            seq,
                            cols,
                            rows,
                            data,
                        } if streams.contains(pid.as_str()) =>
                        {
                            // Feed the emulator per event, in seq order.
                            // The state slot below holds only the last
                            // frame of a drain batch. Render-time feeding
                            // drops every burst except the final diff —
                            // the full first frame was always lost.
                            view.feed_term_frame(
                                &pid, seq, cols, rows, data.as_bytes(),
                            );
                            view.update_state(
                                &pane_state_path(&pid, "frame"),
                                serde_json::json!({"seq": seq, "cols": cols, "rows": rows, "data": data}),
                                cx,
                            );
                        }
                        HostEvent::FrameRgba { data, .. } if streams.contains(pid.as_str()) => {
                            view.update_state(
                                &pane_state_path(&pid, "frame_rgba"),
                                Json::String(data),
                                cx,
                            );
                        }
                        HostEvent::Ready { base } => {
                            status(view, &format!("preview pane `{pid}` ready ({base})"), cx)
                        }
                        HostEvent::Diagnostics(items) if !items.is_empty() => {
                            status(
                                view,
                                &format!("preview pane `{pid}`: {} diagnostic(s)", items.len()),
                                cx,
                            )
                        }
                        HostEvent::Zone(path) => {
                            view.update_state(
                                &pane_state_path(&pid, "zone"),
                                Json::String(path),
                                cx,
                            );
                        }
                        HostEvent::DropTarget(path) => {
                            view.update_state(
                                &pane_state_path(&pid, "drop_target"),
                                Json::String(path),
                                cx,
                            );
                        }
                        HostEvent::Drop(path) => {
                            view.update_state(
                                &pane_state_path(&pid, "drop"),
                                Json::String(path.clone()),
                                cx,
                            );
                            // A stashed pane payload pairs with the resolved
                            // path — the same `drop_component`/`move_node`
                            // the gpui canvas fires.
                            if let Some((kind, payload)) =
                                PANE_DND.lock().unwrap().remove(&pid)
                            {
                                if path.is_empty() {
                                    status(
                                        view,
                                        &format!(
                                            "preview pane `{pid}`: drop missed every node"
                                        ),
                                        cx,
                                    );
                                } else {
                                    match kind.as_str() {
                                        "component" => drop_component(
                                            view,
                                            &[payload, path.clone()],
                                            &shared,
                                            cx,
                                        ),
                                        _ => move_node(
                                            view,
                                            &[payload, path.clone()],
                                            &shared,
                                            cx,
                                        ),
                                    }
                                }
                            }
                        }
                        HostEvent::Call(call) => {
                            // Hooks inside the pane's doc (`on <event>:`)
                            // ride the same dispatch as the primary host's.
                            let (name, args) = parse_call(&call);
                            dispatch(view, &name, &args, &shared, cx);
                        }
                        _ => {}
                    }
                }
                let wb = cx
                    .windows()
                    .first()
                    .and_then(|h| h.update(cx, |_, w, _| w.window_bounds()).ok())
                    .and_then(|b| match b {
                        WindowBounds::Windowed(wb) => Some(wb),
                        _ => None,
                    });
                let slots: std::collections::HashMap<String, Option<Bounds<Pixels>>> = panes
                    .iter()
                    .filter_map(|p| {
                        // Stream panes size their grid to the `TermView`'s
                        // own painted rect — the card's `preview_bounds`
                        // includes padding the grid never sees.
                        let cell = if p.mode == "stream" {
                            view.term_bounds(&p.id)
                                .or_else(|| view.preview_bounds(&p.id))
                        } else {
                            view.preview_bounds(&p.id)
                        };
                        cell.map(|cell| (p.id.clone(), *cell.borrow()))
                    })
                    .collect();
                let doc_base = get_path(view.state(), &parse_path("studio.doc_base").unwrap())
                    .and_then(Json::as_str)
                    .unwrap_or(BASE_ID)
                    .to_owned();
                let theme = theme_cmd(view, cx.theme());
                // No open file → pane `doc:` paths resolve against the shell
                // doc's own directory (`studio.forge.yaml` lives in the crate).
                let dir = shared
                    .borrow()
                    .dir
                    .clone()
                    .or_else(|| Some(env!("CARGO_MANIFEST_DIR").into()));
                (panes, slots, wb, doc_base, dir, skipped, theme)
            }) else {
                return;
            };
            let (panes, slots, wb, doc_base, dir, skipped, theme) = work;
            if skipped != last_skipped {
                last_skipped = skipped;
                if skipped > 0 {
                    let _ = view.update(cx, |view, cx| {
                        status(
                            view,
                            &format!(
                                "{skipped} remote forge.Preview pane(s) have no `id:` — no host spawned"
                            ),
                            cx,
                        )
                    });
                }
            }

            // Kill panes no longer declared.
            let stale: Vec<String> = {
                let guard = HOSTS.lock().unwrap();
                guard
                    .keys()
                    .filter(|id| !panes.iter().any(|p| &p.id == *id))
                    .cloned()
                    .collect()
            };
            for id in stale {
                if let Some((_, mut old)) = HOSTS.lock().unwrap().remove(&id) {
                    let _ = old.child.kill();
                    let _ = old.child.wait();
                }
                fed.remove(&id);
                rects.remove(&id);
                themes.remove(&id);
                deaths.remove(&id);
                gave_up.remove(&id);
                pending.remove(&id);
                PANE_STDERR.lock().unwrap().remove(&id);
            }

            // A dead pane host respawns on the next tick — report, then drop it
            // so the spec check below spawns a replacement. Two deaths marks
            // the host unusable — a host that can't window here (e.g. old-gpui
            // on WSL2's GPU) must not flash-crash on every tick.
            let dead: Vec<String> = {
                let mut guard = HOSTS.lock().unwrap();
                guard
                    .iter_mut()
                    .filter_map(|(id, (_, h))| h.child.try_wait().ok().flatten().map(|_| id.clone()))
                    .collect()
            };
            for id in dead {
                HOSTS.lock().unwrap().remove(&id);
                fed.remove(&id);
                let tries = deaths.entry(id.clone()).or_insert(0);
                *tries += 1;
                let tail = stderr_tail(&PANE_STDERR.lock().unwrap(), &id)
                    .map(|l| format!(" — {l}"))
                    .unwrap_or_default();
                if *tries > 1 {
                    if gave_up.insert(id.clone()) {
                        let _ = view.update(cx, |view, cx| {
                            status(
                                view,
                                &format!(
                                    "preview host for `{id}` keeps exiting — giving up{tail}"
                                ),
                                cx,
                            )
                        });
                    }
                } else {
                    let _ = view.update(cx, |view, cx| {
                        status(
                            view,
                            &format!("preview host for `{id}` exited — restarting{tail}"),
                            cx,
                        )
                    });
                }
            }

            // A host that stays alive but never maps a window still claims the
            // card's "separate window" is open. Old-gpui keeps running even
            // when its window creation fails. Probe X11 once, three seconds
            // after spawn. The code kills and reports a live child with no `_NET_WM_PID` window
            // instead of letting it sit as a zombie.
            let unmapped: Vec<String> = pending
                .iter()
                .filter(|(_, (t0, _))| t0.elapsed() > std::time::Duration::from_secs(6))
                .filter(|(id, (_, pid))| {
                    HOSTS
                        .lock()
                        .unwrap()
                        .get(*id)
                        .is_some_and(|(_, h)| h.child.id() == *pid)
                })
                .filter(|(_, (_, pid))| x11_pid_has_window(*pid) == Some(false))
                .map(|(id, _)| id.clone())
                .collect();
            for id in unmapped {
                if let Some((_, mut h)) = HOSTS.lock().unwrap().remove(&id) {
                    let _ = h.child.kill();
                    let _ = h.child.wait();
                }
                fed.remove(&id);
                PANE_STDERR.lock().unwrap().remove(&id);
                if gave_up.insert(id.clone()) {
                    let _ = view.update(cx, |view, cx| {
                        status(
                            view,
                            &format!(
                                "preview host for `{id}` opened no window — can't render here"
                            ),
                            cx,
                        )
                    });
                }
            }
            // The code probed expired entries once (or couldn't — Wayland).
            // drop them either way.
            pending.retain(|_, (t0, _)| t0.elapsed() <= std::time::Duration::from_secs(6));

            for pane in &panes {
                if gave_up.contains(&pane.id) {
                    continue;
                }
                let base = if pane.base.is_empty() {
                    &doc_base
                } else {
                    &pane.base
                };
                let spec = format!("{base}\u{1}{}", pane.doc.as_deref().unwrap_or(""));
                let running = HOSTS.lock().unwrap().get(&pane.id).map(|(s, _)| s.clone());
                if running.as_deref() != Some(spec.as_str()) {
                    if let Some((_, mut old)) = HOSTS.lock().unwrap().remove(&pane.id) {
                        let _ = old.child.kill();
                        let _ = old.child.wait();
                    }
                    themes.remove(&pane.id);
                    deaths.remove(&pane.id);
                    gave_up.remove(&pane.id);
                    match spawn_pane(base, &pane.id) {
                        Some((host, tail)) => {
                            if pane.mode != "stream" {
                                pending.insert(
                                    pane.id.clone(),
                                    (std::time::Instant::now(), host.child.id()),
                                );
                            }
                            HOSTS.lock().unwrap().insert(pane.id.clone(), (spec, host));
                            PANE_STDERR.lock().unwrap().insert(pane.id.clone(), tail);
                            fed.remove(&pane.id);
                        }
                        None => continue,
                    }
                }

                // Feed the pane its document — `load` for real paths (sent
                // once per spawn), `source` for refs/parent docs (on change).
                match pane.doc.as_deref() {
                    Some(rel) if !rel.is_empty() => {
                        // `doc:` may name a `refs` entry instead of a
                        // file — those go through `pane_doc_source`,
                        // which inlines the named body as `source`.
                        let is_ref = view
                            .update(cx, |view, _| {
                                view.document()
                                    .is_some_and(|d| d.refs.iter().any(|(n, _)| n == rel))
                            })
                            .unwrap_or(false);
                        let path = dir
                            .as_ref()
                            .map(|d| d.join(rel))
                            .unwrap_or_else(|| PathBuf::from(rel));
                        // `load` sends once per spawn AND on file change — the
                        // mtime folds into the fed key so edits outside Studio
                        // (and to non-buffer files) still live-reload.
                        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                        // Installed builds lack the checkout — feed the
                        // embedded doc over `source` instead.
                        let embedded = (!is_ref && !path.exists())
                            .then(|| studio_assets::embedded_doc(rel.trim_start_matches("../")))
                            .flatten();
                        let cmd = if is_ref {
                            let d = dir
                                .as_ref()
                                .map(|d| d.display().to_string())
                                .unwrap_or_default();
                            view.update(cx, |view, _| pane_doc_source(view, pane, &d))
                                .unwrap_or_else(|_| json!({"cmd":"source","src":"","dir":""}))
                        } else {
                            match embedded {
                                Some(bytes) => json!({
                                    "cmd": "source",
                                    "src": String::from_utf8_lossy(bytes),
                                    "dir": dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default(),
                                }),
                                None => json!({"cmd":"load","doc":path.display().to_string()}),
                            }
                        };
                        let key = format!("{cmd}|{mtime:?}");
                        if fed.get(&pane.id) != Some(&key) {
                            pane_send(&pane.id, &cmd);
                            fed.insert(pane.id.clone(), key);
                        }
                    }
                    _ => {
                        let d = dir
                            .as_ref()
                            .map(|d| d.display().to_string())
                            .unwrap_or_default();
                        let cmd = view
                            .update(cx, |view, _| pane_doc_source(view, pane, &d))
                            .unwrap_or_else(|_| json!({"cmd":"source","src":"","dir":""}));
                        let key = cmd.to_string();
                        if fed.get(&pane.id) != Some(&key) {
                            pane_send(&pane.id, &cmd);
                            fed.insert(pane.id.clone(), key);
                        }
                    }
                }

                // Theme applies to pane hosts too — a theme preview shows the
                // same theme everywhere it can, except a pane pinned to
                // dark/light via `preview.panes.<id>.mode` (#144).
                let cmd = view
                    .update(cx, |view, _| pane_theme_cmd(&theme, view, &pane.id))
                    .unwrap_or_else(|_| theme.clone());
                let key = cmd.to_string();
                if themes.get(&pane.id) != Some(&key) {
                    pane_send(&pane.id, &cmd);
                    themes.insert(pane.id.clone(), key);
                }

                // Float the host window over the pane's tracked slot — or, for
                // a streaming host, size its headless grid to the slot.
                let slot = pane
                    .wants_frame_rect()
                    .then(|| slots.get(&pane.id).copied().flatten())
                    .flatten();
                if let (Some(wb), Some(b)) = (wb, slot) {
                    let mut rect = json!({
                        "cmd": "frame_rect",
                        "x": f64::from(wb.origin.x) + f64::from(b.origin.x),
                        "y": f64::from(wb.origin.y) + f64::from(b.origin.y),
                        "w": f64::from(b.size.width),
                        "h": f64::from(b.size.height),
                    });
                    // Stream panes ride the `TermView`'s measured cell
                    // metrics — without them the host guesses an 8x18px
                    // cell and the grids drift on resize (#156).
                    if pane.mode == "stream"
                        && let Ok(Some((cw, ch))) = view.update(cx, |view, _| {
                            view.term_metrics(&pane.id).and_then(|c| *c.borrow())
                        })
                    {
                        rect["cols"] =
                            json!((f64::from(b.size.width) / f64::from(cw)).floor().max(2.));
                        rect["rows"] =
                            json!((f64::from(b.size.height) / f64::from(ch)).floor().max(2.));
                    }
                    let key = rect.to_string();
                    if rects.get(&pane.id) != Some(&key) {
                        pane_send(&pane.id, &rect);
                        rects.insert(pane.id.clone(), key);
                    }
                }
            }
        }
    })
    .detach();
}

/// The project's applications in order: `forge.document` is the primary
/// entry — named by `[package] name` or its file stem — and every `[[apps]]`
/// document follows. Mirrors the window order `forge skeleton` emits.
fn project_apps(src: &str) -> Vec<(String, String)> {
    let mut apps = Vec::new();
    if let Some(doc) = manifest_value(src, "document") {
        let name = manifest_section(src, "package", "name").unwrap_or_else(|| {
            std::path::Path::new(&doc)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .trim_end_matches(".forge")
                .to_owned()
        });
        apps.push((name, doc));
    }
    apps.extend(manifest::manifest_apps(src));
    apps
}

/// Re-marks `studio.apps` rows against the open file so the sidebar
/// highlights the application the editor shows. A member document marks its
/// `meta.window` target's app — the file you edit belongs to that app.
fn mark_active_app(view: &mut ForgeView, file: &std::path::Path, cx: &mut Context<ForgeView>) {
    let Json::Array(apps) = view.state()["studio"]["apps"].clone() else {
        return;
    };
    if apps.is_empty() {
        return;
    }
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let open = canon(file);
    // `meta.window` on the open doc resolves relative to the doc's folder.
    let window = view
        .document()
        .and_then(|doc| {
            doc.meta
                .iter()
                .find(|(k, _)| k == "window")
                .map(|(_, v)| v.clone())
        })
        .map(|w| canon(&file.parent().unwrap_or(std::path::Path::new(".")).join(w)));
    let rows = apps
        .into_iter()
        .map(|mut row| {
            let path = row["path"].as_str().map(|p| canon(std::path::Path::new(p)));
            let active = path == Some(open.clone()) || path == window;
            row["active"] = Json::Bool(active);
            row
        })
        .collect();
    view.update_state(&parse_path("studio.apps").unwrap(), Json::Array(rows), cx);
}

/// One scanned `*.forge.yaml` — path plus the `meta:` fields the project
/// tree groups on. Docs that fail to parse still list, just with empty
/// `meta:`.
struct ScannedDoc {
    path: std::path::PathBuf,
    /// `meta.name` — names the app when this doc is a window.
    name: Option<String>,
    /// `meta.dir` — the app's file-browser root when this doc is a window.
    /// Absent means the doc's own directory.
    dir: Option<String>,
    /// `meta.themes` — the app's themes directory when this doc is a
    /// window. Falls back to the manifest's `[themes] dir`.
    themes: Option<String>,
    window: Option<String>,
    include: Vec<String>,
    assets: Option<String>,
    icon: Option<String>,
    base: Option<String>,
    docs: Vec<std::path::PathBuf>,
    /// Top-level `catalogs:` — manifest paths the doc declares, relative
    /// to its own directory.
    catalogs: Vec<String>,
}

/// A `meta:` scalar off a doc's source without a full parse. This is the
/// fallback for docs whose body has errors — `from_str` fails wholesale
/// on one bad node, but a broken doc still belongs to its app.
fn meta_scalar(src: &str, key: &str) -> Option<String> {
    let mut in_meta = false;
    for line in src.lines() {
        let t = line.trim_start();
        if !in_meta {
            in_meta = line.starts_with("meta:") && t == "meta:";
            continue;
        }
        if !t.is_empty() && !line.starts_with(' ') && !line.starts_with('\t') {
            break;
        }
        if let Some(v) = t.strip_prefix(&format!("{key}:")) {
            let v = v.trim().trim_matches('"');
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// Top-level `key: value` off a doc's source without a full parse — the
/// `meta_scalar` twin for keys that sit outside `meta:`.
fn top_scalar(src: &str, key: &str) -> Option<String> {
    for line in src.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        if let Some(v) = line.trim().strip_prefix(&format!("{key}:")) {
            let v = v.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// `meta:` off every `*.forge.yaml` under `dir` — one cheap parse each,
/// the line-scan fallback for docs that fail it.
/// A file's mtime — `watch_manifest` polls these on declared catalogs.
fn mtime_of(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

/// Reads + parses a catalog manifest. Logs the failure and returns `None`
/// so a bad entry drops out of the pool instead of failing the project.
fn load_catalog(path: &std::path::Path) -> Option<Catalog> {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            logln!("cannot read catalog {}: {e}", path.display());
            return None;
        }
    };
    match gpui_forge_runtime::forge_spec::catalog::from_yaml(&src) {
        Ok(cat) => Some(cat),
        Err(errs) => {
            let first = errs
                .0
                .first()
                .map(|d| d.message.clone())
                .unwrap_or_default();
            logln!("invalid catalog {}: {first}", path.display());
            None
        }
    }
}

/// `*.catalog.yaml` files under `dir`, each parsed once — the same
/// bounded walk `scan_docs` runs, with the catalog glob instead.
fn scan_catalogs(dir: &std::path::Path) -> Vec<(PathBuf, Option<Catalog>)> {
    let mut budget = 400usize;
    let filters = vec!["*.catalog.yaml".to_owned()];
    let entries = gpui_forge_runtime::render::scan_files(dir, &filters, 8, false, &mut budget);
    let mut paths = Vec::new();
    let mut stack = entries;
    while let Some(e) = stack.pop() {
        if e["dir"].as_bool() == Some(true) {
            stack.extend(e["children"].as_array().cloned().unwrap_or_default());
        } else if let Some(p) = e["path"].as_str() {
            let path = std::path::PathBuf::from(p);
            paths.push((path.clone(), load_catalog(&path)));
        }
    }
    paths
}

/// Rebuilds the check pool — `shared.catalogs` is the project's declared
/// catalogs ahead of the bundled set. A document's own `catalogs:` still
/// resolve first: `check::check_dir` loads them at each call site.
fn rebuild_catalogs(shared: &SharedState) {
    let mut s = shared.borrow_mut();
    s.catalogs = s
        .project_catalogs
        .iter()
        .map(|(_, c)| c.clone())
        .chain(s.bundled.iter().cloned())
        .collect();
}

/// `path` written relative to `base` — `..` segments climb past the common
/// prefix. Falls back to the absolute path when the paths share no prefix (a
/// different drive on Windows).
fn rel_from(base: &std::path::Path, path: &std::path::Path) -> String {
    let b: Vec<_> = base.components().collect();
    let p: Vec<_> = path.components().collect();
    let common = b.iter().zip(&p).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return path.display().to_string();
    }
    let ups = b.len() - common;
    let mut rel = std::path::PathBuf::new();
    for _ in 0..ups {
        rel.push("..");
    }
    for c in &p[common..] {
        rel.push(c.as_os_str());
    }
    rel.to_string_lossy().replace('\\', "/")
}

/// `check` on `src` with the layered pool — the document's `catalogs:`
/// paths resolve against `dir`, `shared.catalogs` carries project + bundled.
/// Unknown-library hints name discovered manifests, and the doc's declared
/// catalog files join the manifest watcher's poll set.
fn check_doc(
    src: &str,
    base: &str,
    dir: &std::path::Path,
    shared: &SharedState,
) -> (
    Option<Document>,
    Vec<gpui_forge_runtime::forge_spec::Diagnostic>,
) {
    let catalogs = shared.borrow().catalogs.clone();
    let (doc, mut diagnostics) = check::check_dir(src, base, &catalogs, dir, |p| {
        std::fs::read_to_string(p).map_err(|e| e.to_string())
    });
    enrich_catalog_hints(&mut diagnostics, shared);
    if let Some(d) = &doc {
        let mut s = shared.borrow_mut();
        s.doc_catalog_files = d.catalogs.iter().map(|c| dir.join(c)).collect();
        // Watch the `extends:` chain too — editing a target file, or a
        // catalog a target declares, changes this doc's diagnostics.
        if d.extends.is_some() {
            let resolved = gpui_forge_runtime::forge_spec::extends::resolve(d, dir, |p| {
                std::fs::read_to_string(p).map_err(|e| e.to_string())
            });
            s.doc_catalog_files.extend(resolved.chain);
            for layer in &resolved.layers {
                s.doc_catalog_files
                    .extend(layer.catalogs.iter().map(|c| dir.join(c)));
            }
        }
    }
    (doc, diagnostics)
}

/// Rewrites each `unknown library` diagnostic to name the discovered
/// manifests that could declare it — the possible values, listed.
fn enrich_catalog_hints(
    diagnostics: &mut [gpui_forge_runtime::forge_spec::Diagnostic],
    shared: &SharedState,
) {
    let needs_scan = diagnostics
        .iter()
        .any(|d| d.message.starts_with("unknown library `"));
    if !needs_scan {
        return;
    }
    {
        let mut s = shared.borrow_mut();
        if !s.discovered_scanned {
            s.discovered_catalogs = s
                .project_dir
                .clone()
                .map(|d| scan_catalogs(&d))
                .unwrap_or_default();
            s.discovered_scanned = true;
        }
    }
    let s = shared.borrow();
    for d in diagnostics.iter_mut() {
        let Some(lib) = d
            .message
            .strip_prefix("unknown library `")
            .and_then(|m| m.strip_suffix('`'))
        else {
            continue;
        };
        let found: Vec<String> = s
            .discovered_catalogs
            .iter()
            .filter(|(_, cat)| cat.as_ref().is_some_and(|c| c.library == lib))
            .map(|(p, _)| rel_from(&s.dir.clone().unwrap_or_default(), p))
            .collect();
        if !found.is_empty() {
            d.hint = Some(format!("discovered: {}", found.join(", ")));
        }
    }
}

/// `*.forge.yaml` and `*.catalog.yaml` under `dir` -> (path, mtime). The
/// watcher's change feed — metadata only, no file reads. Paths canon so
/// they key the same way `ScannedDoc.path` does.
fn project_file_mtimes(
    dir: &std::path::Path,
) -> std::collections::HashMap<PathBuf, std::time::SystemTime> {
    let mut budget = 400usize;
    let filters = vec!["*.forge.yaml".to_owned(), "*.catalog.yaml".to_owned()];
    let entries = gpui_forge_runtime::render::scan_files(dir, &filters, 8, false, &mut budget);
    let mut out = std::collections::HashMap::new();
    let mut stack = entries;
    while let Some(e) = stack.pop() {
        if e["dir"].as_bool() == Some(true) {
            stack.extend(e["children"].as_array().cloned().unwrap_or_default());
        } else if let Some(p) = e["path"].as_str() {
            let p = PathBuf::from(p)
                .canonicalize()
                .unwrap_or_else(|_| PathBuf::from(p));
            if let Some(m) = mtime_of(&p) {
                out.insert(p, m);
            }
        }
    }
    out
}

fn scan_docs(dir: &std::path::Path) -> Vec<ScannedDoc> {
    let mut budget = 400usize;
    let filters = vec!["*.forge.yaml".to_owned()];
    let entries = gpui_forge_runtime::render::scan_files(dir, &filters, 8, false, &mut budget);
    let mut paths = Vec::new();
    let mut stack = entries;
    while let Some(e) = stack.pop() {
        if e["dir"].as_bool() == Some(true) {
            stack.extend(e["children"].as_array().cloned().unwrap_or_default());
        } else if let Some(p) = e["path"].as_str() {
            paths.push(std::path::PathBuf::from(p));
        }
    }
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    paths
        .into_iter()
        .map(|path| {
            let src = std::fs::read_to_string(&path).unwrap_or_default();
            let doc = yaml::from_str(&src).ok();
            let meta = |key: &str| doc_meta(&src, key);
            // `meta.include` splits on commas, newlines and whitespace —
            // the same grammar `forge skeleton` uses.
            let include = meta("include")
                .map(|v| {
                    v.split([',', '\n'])
                        .flat_map(str::split_whitespace)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            // `meta docs` names the doc's markdown pages — the same
            // comma/whitespace grammar `include` uses. `meta doc` works for
            // a single page. Paths resolve against the doc's folder.
            let parent = path.parent().unwrap_or(std::path::Path::new("."));
            let md_docs = meta("docs")
                .or_else(|| meta("doc"))
                .map(|v| {
                    v.split([',', '\n'])
                        .flat_map(str::split_whitespace)
                        .map(|d| canon(&parent.join(d)))
                        .collect()
                })
                .unwrap_or_default();
            ScannedDoc {
                path: canon(&path),
                name: meta("name"),
                dir: meta("dir"),
                themes: meta("themes"),
                window: meta("window"),
                include,
                assets: meta("assets"),
                icon: meta("icon"),
                base: doc
                    .as_ref()
                    .and_then(|d| d.base.clone())
                    .or_else(|| top_scalar(&src, "base")),
                docs: md_docs,
                catalogs: doc.as_ref().map(|d| d.catalogs.clone()).unwrap_or_default(),
            }
        })
        .collect()
}

/// A project application — window doc, claimed member docs, asset folder.
/// `assets_linker` names what declares the folder: the window doc for
/// `meta.assets`, the manifest for `[assets] dir`. `icon` is the sidebar
/// glyph — a lucide name by default, a project-relative file path when a
/// spec icon exists.
struct ProjectApp {
    name: String,
    icon: String,
    docs: Vec<std::path::PathBuf>,
    doc_files: Vec<std::path::PathBuf>,
    /// The Files folder's root — the window doc's `meta.dir` resolved, or
    /// the doc's own directory when unset.
    files_root: std::path::PathBuf,
    assets_dir: Option<std::path::PathBuf>,
    assets_linker: Option<std::path::PathBuf>,
    /// The window doc's `meta.themes`, else the manifest's `[themes] dir`.
    themes_dir: Option<std::path::PathBuf>,
    themes_linker: Option<std::path::PathBuf>,
    /// The window doc's declared `catalogs:` paths, resolved.
    catalogs: Vec<std::path::PathBuf>,
}

/// The sidebar's default app glyph per base — a spec icon
/// (`meta.icon`, `package.icon`) overrides it in `project_groups`.
fn base_icon(base: &str) -> &'static str {
    match base {
        "gpui-kit" => "app-window",
        "ratatui" => "terminal",
        "iced" => "snowflake",
        "guise" => "venetian-mask",
        "bezel" => "frame",
        "adabraka" => "monitor-play",
        _ => "package",
    }
}

/// `project_groups`' result: apps, unclaimed docs, each shown doc's linker,
/// the manifest's `[forge] documents` list, and the scanned docs.
type ProjectGroups = (
    Vec<ProjectApp>,
    Vec<std::path::PathBuf>,
    std::collections::HashMap<std::path::PathBuf, std::path::PathBuf>,
    Vec<std::path::PathBuf>,
    Vec<ScannedDoc>,
);

/// Claims each `*.forge.yaml` under `dir` for an application: `meta.window`
/// points at the app, `meta.include` follows the includer, `forge.documents`
/// lands on the primary app. The rest come back unassigned. Mirrors
/// `forge skeleton`'s grouping — an unlisted `meta.window` target becomes
/// an application too. Also returns each shown doc's linker — the file
/// whose declaration pulls it in — for the view's `linked by` tooltips.
fn project_groups(dir: &std::path::Path, src: &str) -> ProjectGroups {
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    // Canon the dir — it always exists — so `manifest.parent()` is the
    // canonical project root even when `forge.toml` is absent. Canon of a
    // missing file falls back raw, and its parent then mismatches the
    // canonical doc paths on hosts where temp dirs resolve (macOS /var).
    let manifest = canon(dir).join("forge.toml");
    let docs = scan_docs(dir);
    let mut windows: Vec<(String, std::path::PathBuf)> = project_apps(src)
        .into_iter()
        .map(|(n, d)| (n, canon(&dir.join(d))))
        .collect();
    let declared_len = windows.len();
    // `meta.window` targets are windows even when `[[apps]]` never names
    // them — implicit applications, same as `group_apps`. `implicit_src`
    // keeps the first doc that names each target — its linker.
    let mut member_of: std::collections::HashMap<std::path::PathBuf, std::path::PathBuf> =
        std::collections::HashMap::new();
    let mut implicit_src: std::collections::HashMap<std::path::PathBuf, std::path::PathBuf> =
        std::collections::HashMap::new();
    for d in &docs {
        if let Some(w) = &d.window {
            let target = canon(&d.path.parent().unwrap_or(std::path::Path::new(".")).join(w));
            if target != d.path {
                member_of.insert(d.path.clone(), target.clone());
                implicit_src.entry(target).or_insert_with(|| d.path.clone());
            }
        }
    }
    for target in member_of.values() {
        if !windows.iter().any(|(_, p)| p == target) {
            let name = target
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .trim_end_matches(".forge")
                .to_owned();
            windows.push((name, target.clone()));
        }
    }
    let mut links: std::collections::HashMap<std::path::PathBuf, std::path::PathBuf> =
        std::collections::HashMap::new();
    for (ix, (_, w)) in windows.iter().enumerate() {
        let linker = if ix < declared_len {
            manifest.clone()
        } else {
            implicit_src
                .get(w)
                .cloned()
                .unwrap_or_else(|| manifest.clone())
        };
        links.insert(w.clone(), linker);
    }
    // Include edges — the includer's app claims the included doc. The
    // first includer wins, matching the chase order `collect_docs` uses.
    let mut included_by: std::collections::HashMap<std::path::PathBuf, std::path::PathBuf> =
        std::collections::HashMap::new();
    for d in &docs {
        let base = d.path.parent().unwrap_or(std::path::Path::new("."));
        for inc in &d.include {
            let p = canon(&base.join(inc));
            if p != d.path {
                included_by.entry(p).or_insert_with(|| d.path.clone());
            }
        }
    }
    let claim = |path: &std::path::Path,
                 seen: &mut std::collections::HashSet<std::path::PathBuf>|
     -> Option<usize> {
        let mut cur = path.to_path_buf();
        loop {
            if let Some(i) = windows.iter().position(|(_, w)| *w == cur) {
                return Some(i);
            }
            if !seen.insert(cur.clone()) {
                return None;
            }
            if let Some(next) = member_of.get(&cur).or_else(|| included_by.get(&cur)) {
                cur = next.clone();
                continue;
            }
            return None;
        }
    };
    // `meta docs` per forge doc — keyed by the doc's canon path so the
    // app claim loop can collect each member's markdown pages.
    let md_of: std::collections::HashMap<std::path::PathBuf, Vec<std::path::PathBuf>> = docs
        .iter()
        .map(|d| (d.path.clone(), d.docs.clone()))
        .collect();
    let manifest_docs: Vec<std::path::PathBuf> =
        manifest::manifest_list_section(src, "forge", "docs")
            .into_iter()
            .map(|d| canon(&dir.join(d)))
            .collect();
    let manifest_assets = manifest_section(src, "assets", "dir");
    let manifest_themes = manifest_section(src, "themes", "dir");
    let manifest_base = manifest_section(src, "forge", "base");
    let package_icon = manifest_section(src, "package", "icon");
    let make_app = |(ix, name, window): (usize, &String, &std::path::PathBuf)| -> ProjectApp {
        // `meta.assets` on the window doc wins. `[assets] dir` fills
        // the gap — the same precedence the runtime applies.
        let meta_assets = docs
            .iter()
            .find(|d| d.path == *window)
            .and_then(|d| d.assets.clone());
        let (assets_dir, assets_linker) = if let Some(a) = meta_assets {
            (
                Some(window.parent().unwrap_or(std::path::Path::new(".")).join(a)),
                window.clone(),
            )
        } else {
            (
                manifest_assets.clone().map(|a| dir.join(a)),
                manifest.clone(),
            )
        };
        let assets_dir = assets_dir.filter(|p| p.is_dir());
        // `meta.themes` on the window doc wins. `[themes] dir` fills the
        // gap — the same precedence `meta.assets`/`[assets] dir` follows.
        let meta_themes = docs
            .iter()
            .find(|d| d.path == *window)
            .and_then(|d| d.themes.clone());
        let (themes_dir, themes_linker) = if let Some(t) = meta_themes {
            (
                Some(window.parent().unwrap_or(std::path::Path::new(".")).join(t)),
                window.clone(),
            )
        } else {
            (
                manifest_themes.clone().map(|t| dir.join(t)),
                manifest.clone(),
            )
        };
        let themes_dir = themes_dir.filter(|p| p.is_dir());
        // The Files folder roots at the window doc's `meta.dir` — absent,
        // the doc's own directory.
        let window_parent = window
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_path_buf();
        let files_root = docs
            .iter()
            .find(|d| d.path == *window)
            .and_then(|d| d.dir.clone())
            .map(|dd| canon(&window_parent.join(dd)))
            .unwrap_or_else(|| canon(&window_parent));
        // The window doc's `catalogs:` paths — the app's declared
        // catalogs. They resolve against the doc's directory.
        let catalogs = docs
            .iter()
            .find(|d| d.path == *window)
            .map(|d| {
                d.catalogs
                    .iter()
                    .map(|c| canon(&window_parent.join(c)))
                    .collect()
            })
            .unwrap_or_default();
        // Base: the window doc's own `base:`, then `[forge] base`,
        // then the runtime default — `forge package`'s precedence.
        let base = docs
            .iter()
            .find(|d| d.path == *window)
            .and_then(|d| d.base.clone())
            .or_else(|| manifest_base.clone())
            .unwrap_or_else(|| BASE_ID.to_owned());
        // Spec icon: `meta.icon` on the window doc, then `package.icon`
        // for the primary app — `forge package`'s precedence. Emits a
        // project-relative path only when the file sits under the
        // project root. The tree falls back to the base's glyph.
        let spec = docs
            .iter()
            .find(|d| d.path == *window)
            .and_then(|d| d.icon.clone())
            .map(|i| window.parent().unwrap_or(std::path::Path::new(".")).join(i))
            .or_else(|| {
                (ix == 0)
                    .then(|| package_icon.clone().map(|i| dir.join(i)))
                    .flatten()
            });
        let icon = spec
            .map(|p| canon(&p))
            .filter(|p| p.is_file())
            .and_then(|p| {
                manifest
                    .parent()
                    .and_then(|root| p.strip_prefix(root).ok())
                    .map(|r| r.display().to_string().replace('\\', "/"))
            })
            .unwrap_or_else(|| base_icon(&base).to_owned());
        // `meta.name` on the window doc names the app — the same
        // precedence `meta.title`, `meta.icon` and `meta.assets` follow.
        let name = docs
            .iter()
            .find(|d| d.path == *window)
            .and_then(|d| d.name.clone())
            .unwrap_or_else(|| name.clone());
        ProjectApp {
            name,
            icon,
            docs: vec![window.clone()],
            doc_files: md_of.get(window).cloned().unwrap_or_default(),
            files_root,
            assets_dir: assets_dir.clone(),
            assets_linker: assets_dir.map(|_| assets_linker),
            themes_dir: themes_dir.clone(),
            themes_linker: themes_dir.map(|_| themes_linker),
            catalogs,
        }
    };
    let mut groups: Vec<ProjectApp> = windows
        .iter()
        .enumerate()
        .map(|(ix, (name, window))| make_app((ix, name, window)))
        .collect();
    let mut unassigned = Vec::new();
    for d in &docs {
        if windows.iter().any(|(_, w)| *w == d.path) {
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        match claim(&d.path, &mut seen) {
            Some(i) => {
                // Same precedence `claim` walks — `meta.window`, then
                // `meta.include`.
                let linker = member_of
                    .get(&d.path)
                    .or_else(|| included_by.get(&d.path))
                    .cloned()
                    .unwrap_or_else(|| manifest.clone());
                links.insert(d.path.clone(), linker);
                groups[i].docs.push(d.path.clone());
                if let Some(mds) = md_of.get(&d.path) {
                    groups[i].doc_files.extend(mds.iter().cloned());
                }
            }
            // An unclaimed doc becomes its own application — a doc nothing
            // references is almost always an entry point. The doc itself
            // declares it, so `links` names the doc as its own linker.
            None => {
                let name = d
                    .path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .trim_end_matches(".forge")
                    .to_owned();
                links.insert(d.path.clone(), d.path.clone());
                groups.push(make_app((groups.len(), &name, &d.path)));
                unassigned.push(d.path.clone());
            }
        }
    }
    for g in &mut groups {
        g.doc_files.sort();
        g.doc_files.dedup();
    }
    (groups, unassigned, links, manifest_docs, docs)
}

/// A `scan_files`-shaped file row. `tip` is the row's tooltip — the
/// project view fills it with `path - linked by declarer`. `doc` marks a
/// forge file so the tree draws its trailing doc icon.
fn file_item(path: &std::path::Path, tip: &str, doc: bool) -> Json {
    json!({
        "name": path.file_name().unwrap_or_default().to_string_lossy(),
        "path": path.display().to_string(),
        "dir": false,
        "children": [],
        "tip": tip,
        "doc": doc,
    })
}

/// A `scan_files`-shaped folder row. `path` doubles as the tree's row id,
/// so virtual folders name a stable synthetic spot under the project.
fn dir_item(name: &str, path: std::path::PathBuf, children: Vec<Json>, tip: &str) -> Json {
    json!({
        "name": name,
        "path": path.display().to_string(),
        "dir": true,
        "children": children,
        "tip": tip,
    })
}

/// The project-relative form of `p` — falls back to the full path
/// outside `root`.
fn rel_of(root: &std::path::Path, p: &std::path::Path) -> String {
    p.strip_prefix(root).unwrap_or(p).display().to_string()
}

/// `<path> - linked by <declarer>` — the project-view tooltip shape.
fn link_tip(root: &std::path::Path, name: &str, linker: &std::path::Path) -> String {
    format!("{name} - linked by {}", rel_of(root, linker))
}

/// A muted placeholder row — "no assets", "no documents". The tooltip
/// says how to populate the folder. `path` is a synthetic id under
/// `.forge-studio`, so `open_path` ignores it and the render layer drops
/// its handlers.
fn ghost_item(path: std::path::PathBuf, label: &str, tip: &str) -> Json {
    json!({
        "name": label,
        "path": path.display().to_string(),
        "dir": false,
        "children": [],
        "tip": tip,
        "ghost": true,
    })
}

/// File rows nested by their folders under `root` — an app's docs keep
/// their directory shape instead of listing flat. Tooltips name each
/// doc's declarer from `links`. Folder rows point at the app's window doc.
fn doc_tree(
    root: &std::path::Path,
    paths: &[std::path::PathBuf],
    links: &std::collections::HashMap<std::path::PathBuf, std::path::PathBuf>,
    window: &std::path::Path,
) -> Vec<Json> {
    #[derive(Default)]
    struct Tier {
        files: Vec<Json>,
        dirs: std::collections::BTreeMap<String, Tier>,
    }
    fn emit(
        prefix: &std::path::Path,
        tier: Tier,
        root: &std::path::Path,
        window: &std::path::Path,
    ) -> Vec<Json> {
        let mut out: Vec<Json> = tier
            .dirs
            .into_iter()
            .map(|(name, sub)| {
                let path = prefix.join(&name);
                dir_item(
                    &name,
                    path.clone(),
                    emit(&path, sub, root, window),
                    &link_tip(root, &rel_of(root, &path), window),
                )
            })
            .collect();
        out.extend(tier.files);
        out
    }
    let mut root_tier = Tier::default();
    for p in paths {
        let rel = p.strip_prefix(root).unwrap_or(p.as_path());
        let mut tier = &mut root_tier;
        if let Some(parent) = rel.parent() {
            for part in parent.components() {
                tier = tier
                    .dirs
                    .entry(part.as_os_str().to_string_lossy().into_owned())
                    .or_default();
            }
        }
        let linker = links.get(p).map(|p| p.as_path()).unwrap_or(window);
        tier.files.push(file_item(
            p,
            &link_tip(root, &rel_of(root, p), linker),
            true,
        ));
    }
    emit(root, root_tier, root, window)
}

/// Stamps `<path> - linked by <linker>` tips onto a `scan_files` listing —
/// the project's asset trees get the same tooltip treatment as docs.
fn tip_scan(root: &std::path::Path, linker: &std::path::Path, items: &mut [Json]) {
    for e in items.iter_mut() {
        let path = std::path::PathBuf::from(e["path"].as_str().unwrap_or_default());
        e["tip"] = Json::String(link_tip(root, &rel_of(root, &path), linker));
        if let Some(kids) = e["children"].as_array_mut() {
            tip_scan(root, linker, kids);
        }
    }
}

/// The sidebar's project view — `forge.toml` first, then each application
/// with its claimed docs and asset folder. Only declared membership lists:
/// a file the manifest and `meta:` never name is not the project's, and
/// stays out of this view. Emitted as `scan_files`-shaped entries so
/// `forge.Files of:` renders it like a scanned tree.
fn project_items(dir: &std::path::Path, src: &str, hidden: bool) -> Vec<Json> {
    let (mut apps, _, links, manifest_docs, scanned) = project_groups(dir, src);
    let base = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let synth = |parts: &[&str]| {
        let mut p = dir.join(".forge-studio");
        p.extend(parts);
        p
    };
    // Media scan for an assets folder — the folder shows only when it
    // yields files. `linker` names the declarer for the row tooltips.
    let scan_assets = |root: &std::path::Path, linker: &std::path::Path| -> Vec<Json> {
        let mut budget = 200usize;
        let mut scan = gpui_forge_runtime::render::scan_files(root, &[], 6, hidden, &mut budget);
        tip_scan(&base, linker, &mut scan);
        scan
    };
    // A docs folder lists markdown pages — one page opens straight from
    // the row's doc icon instead, so the folder only shows on two or more.
    let doc_folder = |label: &str,
                      mds: &[std::path::PathBuf],
                      path: std::path::PathBuf,
                      linker: &std::path::Path| {
        let kids = mds
            .iter()
            .map(|m| file_item(m, &link_tip(&base, &rel_of(&base, m), linker), false))
            .collect();
        let mut folder = dir_item(label, path, kids, &link_tip(&base, label, linker));
        folder["icon"] = Json::String("library".to_owned());
        folder
    };
    let toml = dir.join("forge.toml");
    // A resource folder — the directory's scan, or one ghost row naming
    // how to populate it. Always emitted: an unshown folder is a feature
    // the user never learns about.
    let res_folder = |label: &str,
                      icon: &str,
                      parts: &[&str],
                      root: Option<&std::path::Path>,
                      linker: &std::path::Path,
                      ghost_label: &str,
                      ghost_tip: &str|
     -> Json {
        let kids = match root {
            Some(r) => {
                let scan = scan_assets(r, linker);
                if scan.is_empty() {
                    vec![ghost_item(synth(parts), ghost_label, ghost_tip)]
                } else {
                    scan
                }
            }
            None => vec![ghost_item(synth(parts), ghost_label, ghost_tip)],
        };
        let mut folder = dir_item(label, synth(parts), kids, &link_tip(&base, label, linker));
        folder["icon"] = Json::String(icon.to_owned());
        folder
    };
    // Project-scope resource roots.
    let manifest_assets_dir = manifest_section(src, "assets", "dir")
        .map(|a| dir.join(a))
        .filter(|d| d.is_dir())
        .or_else(|| dir.join("assets").is_dir().then(|| dir.join("assets")));
    let manifest_themes_dir = manifest_section(src, "themes", "dir")
        .map(|t| dir.join(t))
        .filter(|d| d.is_dir());
    let manifest_icons_dir = manifest_assets_dir
        .as_ref()
        .map(|a| a.join("icons"))
        .filter(|d| d.is_dir());
    // The Catalogs folder — every manifest a doc or the project references,
    // then a Discovered subfolder of `*.catalog.yaml` files nothing claims.
    // Doc entries name their declaring doc in the tooltip. Project entries
    // name the manifest.
    let mut referenced: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
    for entry in manifest::manifest_list_section(src, "forge", "catalogs") {
        referenced.push((canon(&dir.join(&entry)), toml.clone()));
    }
    for d in &scanned {
        let parent = d.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        for entry in &d.catalogs {
            referenced.push((canon(&parent.join(entry)), d.path.clone()));
        }
    }
    referenced.sort();
    referenced.dedup();
    let discovered = scan_catalogs(dir)
        .into_iter()
        .map(|(p, _)| canon(&p))
        .filter(|p| !referenced.iter().any(|(r, _)| r == p))
        .collect::<Vec<_>>();
    // `forge.toml` heads the view and doubles as the project scope's
    // folder — its children are the project-level resources. The row
    // toggles. The trailing doc icon opens the Workbench tab.
    let mut toml_kids: Vec<Json> = Vec::new();
    toml_kids.push(if manifest_docs.is_empty() {
        dir_item(
            "Docs",
            synth(&["docs"]),
            vec![ghost_item(
                synth(&["docs", "empty"]),
                "no documents",
                "set [forge] docs in forge.toml",
            )],
            "[forge] docs pages",
        )
    } else {
        doc_folder("Docs", &manifest_docs, synth(&["docs"]), &toml)
    });
    toml_kids.push(res_folder(
        "Assets",
        "images",
        &["assets"],
        manifest_assets_dir.as_deref(),
        &toml,
        "no assets",
        "set [assets] dir in forge.toml",
    ));
    toml_kids.push(res_folder(
        "Themes",
        "palette",
        &["themes"],
        manifest_themes_dir.as_deref(),
        &toml,
        "no themes",
        "set [themes] dir in forge.toml",
    ));
    toml_kids.push(res_folder(
        "Icons",
        "star",
        &["icons"],
        manifest_icons_dir.as_deref(),
        &toml,
        "no icons",
        "drop SVGs under <assets>/icons/<set>/",
    ));
    let mut cat_kids: Vec<Json> = referenced
        .iter()
        .map(|(p, linker)| file_item(p, &link_tip(&base, &rel_of(&base, p), linker), false))
        .collect();
    if cat_kids.is_empty() && discovered.is_empty() {
        cat_kids.push(ghost_item(
            synth(&["catalogs", "empty"]),
            "no catalogs",
            "declare catalogs: on a doc or [forge] catalogs in forge.toml",
        ));
    }
    if !discovered.is_empty() {
        let found: Vec<Json> = discovered
            .iter()
            .map(|p| {
                file_item(
                    p,
                    &format!("{} - discovered, not referenced", rel_of(&base, p)),
                    false,
                )
            })
            .collect();
        let mut folder = dir_item(
            "Discovered",
            synth(&["catalogs", "discovered"]),
            found,
            "scanned *.catalog.yaml files nothing references yet — right-click to add",
        );
        folder["icon"] = Json::String("search".to_owned());
        cat_kids.push(folder);
    }
    let mut cat_folder = dir_item(
        "Catalogs",
        synth(&["catalogs"]),
        cat_kids,
        "catalog manifests the project and its documents resolve `use:` from",
    );
    cat_folder["icon"] = Json::String("library".to_owned());
    toml_kids.push(cat_folder);
    let mut toml_row = dir_item(
        "forge.toml",
        toml.clone(),
        toml_kids,
        "the project manifest — folders hold the project's resources",
    );
    toml_row["icon"] = Json::String("file-cog".to_owned());
    toml_row["doc"] = Json::String(toml.display().to_string());
    let mut out = vec![toml_row];
    for app in &mut apps {
        let window = app.docs[0].clone();
        app.docs[1..].sort();
        let app_linker = links.get(&window).cloned().unwrap_or_else(|| toml.clone());
        let mut kids = Vec::new();
        // Documents — the app's *.forge.yaml set: the window doc, then
        // member/include claims.
        let mut docs_folder = dir_item(
            "Documents",
            synth(&[&app.name, "documents"]),
            doc_tree(&base, &app.docs, &links, &window),
            &link_tip(&base, "documents", &window),
        );
        docs_folder["icon"] = Json::String("files".to_owned());
        kids.push(docs_folder);
        // Files — the mini browser rooted at the window doc's `meta.dir`,
        // its own directory by default.
        let mut budget = 400usize;
        let mut file_scan =
            gpui_forge_runtime::render::scan_files(&app.files_root, &[], 6, hidden, &mut budget);
        tip_scan(&base, &window, &mut file_scan);
        if file_scan.is_empty() {
            file_scan.push(ghost_item(
                synth(&[&app.name, "files", "empty"]),
                "no files",
                &format!(
                    "nothing under {} — set meta.dir on the window doc to point elsewhere",
                    rel_of(&base, &app.files_root)
                ),
            ));
        }
        let mut files_folder = dir_item(
            "Files",
            synth(&[&app.name, "files"]),
            file_scan,
            &format!(
                "files under {} — meta.dir on the window doc",
                rel_of(&base, &app.files_root)
            ),
        );
        files_folder["icon"] = Json::String("folder-search".to_owned());
        kids.push(files_folder);
        // Docs — `meta.docs` pages.
        kids.push(if app.doc_files.is_empty() {
            dir_item(
                "Docs",
                synth(&[&app.name, "docs"]),
                vec![ghost_item(
                    synth(&[&app.name, "docs", "empty"]),
                    "no documents",
                    "set meta.docs on the window doc",
                )],
                &link_tip(&base, "docs", &window),
            )
        } else {
            doc_folder("Docs", &app.doc_files, synth(&[&app.name, "docs"]), &window)
        });
        // Assets — `meta.assets` on the window doc, else `[assets] dir`.
        kids.push(res_folder(
            "Assets",
            "images",
            &[&app.name, "assets"],
            app.assets_dir.as_deref(),
            app.assets_linker.as_deref().unwrap_or(&window),
            "no assets",
            "set meta.assets on the window doc (or [assets] dir in forge.toml)",
        ));
        // Themes — `meta.themes` on the window doc, else `[themes] dir`.
        kids.push(res_folder(
            "Themes",
            "palette",
            &[&app.name, "themes"],
            app.themes_dir.as_deref(),
            app.themes_linker.as_deref().unwrap_or(&window),
            "no themes",
            "set meta.themes on the window doc (or [themes] dir in forge.toml)",
        ));
        // Icons — `icons/` under the app's assets root.
        let app_icons_dir = app
            .assets_dir
            .as_ref()
            .map(|a| a.join("icons"))
            .filter(|d| d.is_dir());
        kids.push(res_folder(
            "Icons",
            "star",
            &[&app.name, "icons"],
            app_icons_dir.as_deref(),
            app.assets_linker.as_deref().unwrap_or(&window),
            "no icons",
            "drop SVGs under <assets>/icons/<set>/",
        ));
        // Catalogs — the window doc's `catalogs:` declarations.
        let app_cat_kids: Vec<Json> = if app.catalogs.is_empty() {
            vec![ghost_item(
                synth(&[&app.name, "catalogs", "empty"]),
                "no catalogs",
                "declare catalogs: paths on the window doc",
            )]
        } else {
            app.catalogs
                .iter()
                .map(|p| file_item(p, &link_tip(&base, &rel_of(&base, p), &window), false))
                .collect()
        };
        let mut app_cat_folder = dir_item(
            "Catalogs",
            synth(&[&app.name, "catalogs"]),
            app_cat_kids,
            "catalogs the window doc's `use:` resolves from",
        );
        app_cat_folder["icon"] = Json::String("library".to_owned());
        kids.push(app_cat_folder);
        let mut app_row = dir_item(
            &format!("App: {}", app.name),
            synth(&[&app.name]),
            kids,
            &link_tip(&base, &app.name, &app_linker),
        );
        app_row["icon"] = Json::String(app.icon.clone());
        // The doc icon opens the window doc's pages, not the synthetic id.
        app_row["doc"] = Json::String(window.display().to_string());
        out.push(app_row);
    }
    // Project view opens collapsed — every folder closed until clicked.
    for item in &mut out {
        close_dirs(item);
    }
    out
}

/// Stamps `expanded: false` on a row and every folder beneath it — the
/// project view's closed-by-default shape.
fn close_dirs(item: &mut Json) {
    if item["dir"].as_bool().unwrap_or(false) {
        item["expanded"] = Json::Bool(false);
    }
    if let Some(children) = item["children"].as_array_mut() {
        for child in children {
            close_dirs(child);
        }
    }
}

fn load_project(
    toml: PathBuf,
    view: &mut ForgeView,
    shared: SharedState,
    cx: &mut Context<ForgeView>,
) {
    let src = match std::fs::read_to_string(&toml) {
        Ok(s) => s,
        Err(e) => {
            status(view, &format!("cannot read {}: {e}", toml.display()), cx);
            return;
        }
    };
    // Project recents record the manifest — the menu reopens through
    // `open_project_pick`, which routes it straight back here.
    let recents = record_project_recent(&toml);
    refresh_project_recent_menu(view, &recents, cx);
    // The project's applications: `forge.document` is the primary entry,
    // every `[[apps]]` document follows — same order `forge skeleton` uses.
    let apps = project_apps(&src);
    let Some((_, rel)) = apps.first() else {
        status(view, "forge.toml names no entry document", cx);
        return;
    };
    let rel = rel.clone();
    // `[icons] set` — a non-lucide iconset served from the project's
    // `<assets>/icons/<set>/` directory. `meta.iconset` on a doc wins. It
    // scopes to docs under `project_dir` — a file opened elsewhere falls
    // back to lucide.
    shared.borrow_mut().project_iconset = manifest_section(&src, "icons", "set");
    // `[forge] watch = true` — opened docs hot-reload and the manifest
    // itself (one watcher per forge.toml. `watch_manifest`
    // re-enters here on change without re-spawning).
    let watching = manifest_section(&src, "forge", "watch").is_some_and(|v| manifest::truthy(&v));
    shared.borrow_mut().project_watch = watching;
    if !watching {
        shared.borrow_mut().manifest_watching = None;
    }
    let dir = toml.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    shared.borrow_mut().project_dir = Some(dir.clone());
    shared.borrow_mut().project_toml = Some(toml.clone());
    // `[forge] catalogs` — project-level manifests join the pool ahead of
    // the bundled set, and the manifest watcher polls their mtimes.
    {
        let mut s = shared.borrow_mut();
        s.project_catalogs = manifest::manifest_list_section(&src, "forge", "catalogs")
            .iter()
            .filter_map(|e| {
                let p = dir.join(e);
                load_catalog(&p).map(|c| (p.clone(), c))
            })
            .collect();
        // The watcher keeps the poll set to currently-declared paths, and
        // the discovered scan re-runs on the next unknown-library hint.
        s.discovered_scanned = false;
        let declared: Vec<PathBuf> = s.project_catalogs.iter().map(|(p, _)| p.clone()).collect();
        for p in declared {
            s.catalog_mtimes
                .entry(p.clone())
                .or_insert_with(|| mtime_of(&p).unwrap_or(std::time::SystemTime::UNIX_EPOCH));
        }
    }
    // Seed the project-file mtime map — `watch_manifest` polls it so doc
    // and catalog edits rebuild the project tree between manifest saves.
    shared.borrow_mut().doc_mtimes = project_file_mtimes(&dir);
    rebuild_catalogs(&shared);
    // The assets root serves `icons/<set>/` iconsets. The project root
    // itself joins the roots so a spec icon (`meta.icon`, `package.icon`)
    // resolves wherever in the project the file lives.
    add_icon_root(assets_root(&dir));
    add_icon_root(dir.clone());
    let doc_path = dir.join(&rel);
    // `studio.apps` feeds the sidebar's application list — each row's `path`
    // is absolute so `open_path` can load it directly.
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let open = canon(&doc_path);
    let rows: Vec<Json> = apps
        .iter()
        .map(|(name, doc)| {
            let path = dir.join(doc);
            json!({
                "name": name,
                "doc": doc,
                "path": path.display().to_string(),
                "active": canon(&path) == open,
            })
        })
        .collect();
    view.update_state(&parse_path("studio.apps").unwrap(), Json::Array(rows), cx);
    view.update_state(
        &parse_path("studio.multiapp").unwrap(),
        Json::Bool(apps.len() > 1),
        cx,
    );
    view.update_state(
        &parse_path("studio.project").unwrap(),
        Json::String(dir.display().to_string()),
        cx,
    );
    view.update_state(
        &parse_path("studio.files_mode").unwrap(),
        Json::String("project".to_owned()),
        cx,
    );
    view.update_state(&parse_path("studio.files_view").unwrap(), Json::from(0), cx);
    view.update_state(
        &parse_path("studio.toml_source").unwrap(),
        Json::String(src.clone()),
        cx,
    );
    // The Editor sub-tab's form fields — each reads its manifest key, an
    // empty field means "absent". `documents` lists one path per line and
    // `[[apps]]` comes back as `name = doc` lines (name optional).
    let mut set = |key: &str, v: Json| {
        view.update_state(&parse_path(&format!("studio.{key}")).unwrap(), v, cx);
    };
    for key in ["name", "version", "id", "title", "icon", "binary"] {
        set(
            &format!("proj_{key}"),
            Json::String(manifest_section(&src, "package", key).unwrap_or_default()),
        );
    }
    set(
        "proj_base",
        Json::String(manifest_section(&src, "forge", "base").unwrap_or_default()),
    );
    set(
        "proj_document",
        Json::String(manifest_value(&src, "document").unwrap_or_default()),
    );
    set(
        "proj_watch",
        Json::Bool(manifest_section(&src, "forge", "watch").is_some_and(|v| manifest::truthy(&v))),
    );
    set(
        "proj_documents",
        Json::String(manifest::manifest_list_section(&src, "forge", "documents").join("\n")),
    );
    set(
        "proj_docs",
        Json::String(manifest::manifest_list_section(&src, "forge", "docs").join("\n")),
    );
    set(
        "proj_apps",
        Json::String(
            manifest::manifest_apps(&src)
                .into_iter()
                .map(|(n, d)| format!("{n} = {d}"))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    );
    set(
        "proj_assets_dir",
        Json::String(manifest_section(&src, "assets", "dir").unwrap_or_default()),
    );
    set(
        "proj_themes_dir",
        Json::String(manifest_section(&src, "themes", "dir").unwrap_or_default()),
    );
    set(
        "proj_iconset",
        Json::String(manifest_section(&src, "icons", "set").unwrap_or_default()),
    );
    // Root the workspace panels at the project — the Files tree, Assets
    // tab and theme list all follow `studio.project`.
    refresh_files(view, &dir, cx);
    refresh_assets(view, &dir, cx);
    refresh_themes(view, &dir, cx);
    refresh_project_icons(view, &shared, cx);
    if watching && shared.borrow().manifest_watching.as_deref() != Some(toml.as_path()) {
        shared.borrow_mut().manifest_watching = Some(toml.clone());
        watch_manifest(toml.clone(), shared.clone(), cx);
    }
    load_file(doc_path, view, shared, cx);
}

/// Reads `path` into the editor, updates recents + the menu, starts the
/// external-change watcher.
/// `studio.open_files` — `{src, doc, asset}` path slots for every surface
/// that holds a file open. `forge.Files` `loaded:` marks each row whose
/// path sits in a slot. The source file, the doc page and the viewed
/// asset can all stay lit in the tree at once.
fn mark_open(
    view: &mut ForgeView,
    slot: &str,
    path: &std::path::Path,
    cx: &mut Context<ForgeView>,
) {
    let mut open = view.state()["studio"]["open_files"].clone();
    if !open.is_object() {
        open = json!({});
    }
    open[slot] = Json::String(path.display().to_string());
    view.update_state(&parse_path("studio.open_files").unwrap(), open, cx);
}

fn load_file(
    path: PathBuf,
    view: &mut ForgeView,
    shared: SharedState,
    cx: &mut Context<ForgeView>,
) {
    match std::fs::read_to_string(&path) {
        Ok(src) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let dir = path.parent().map(|p| p.to_path_buf());
            shared.borrow_mut().file = Some(path.clone());
            // `*.catalog.yaml` that parses as a manifest opens on the
            // Rack tab as a form — the same route the file tree takes.
            if name.ends_with(".catalog.yaml") && catalog_open(view, &path, cx) {
                mark_active_app(view, &path, cx);
                let recents = record_recent(&path);
                refresh_recent_menu(view, &recents, cx);
                view.update_state(
                    &parse_path("studio.file_selected").unwrap(),
                    Json::String(path.display().to_string()),
                    cx,
                );
                return;
            }
            load_source(view, &name, &src, dir.as_deref(), &shared, false, cx);
            mark_active_app(view, &path, cx);
            let recents = record_recent(&path);
            refresh_recent_menu(view, &recents, cx);
            // `meta.watch` or project `[forge] watch` — hot-reload on save.
            if file_watches(view, &shared) {
                watch_file(path.clone(), shared.clone(), cx);
            }
            // The project tree highlights `studio.file_selected` — keep it on
            // the open file whichever way the user opened it (tree, recents, menu).
            view.update_state(
                &parse_path("studio.file_selected").unwrap(),
                Json::String(path.display().to_string()),
                cx,
            );
            // A forge doc lands on the canvas, anything else on the source
            // editor — the canvas only renders forge documents.
            let tab = if name.ends_with(".forge.yaml") { 2 } else { 1 };
            view.update_state(&parse_path("studio.tab").unwrap(), Json::from(tab), cx);
            mark_open(view, "src", &path, cx);
        }
        Err(e) => status(view, &format!("cannot read {}: {e}", path.display()), cx),
    }
}

/// `$HOME` on Unix, `%USERPROFILE%` on Windows — the base for
/// `~/.gpui-forge/`. Native Windows apps get no `HOME`, so the temp dir
/// backs both up. Shared by `prefs_file`, `recents_file` and the new-
/// project wizard's default location.
pub(crate) fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("USERPROFILE").ok().filter(|v| !v.is_empty()))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// Recent-files list, persisted one absolute path per line under
/// `~/.local/share/gpui-forge/recent.txt` (first = most recent).
fn recents_file() -> Option<PathBuf> {
    Some(home_dir().join(".local/share/gpui-forge/recent.txt"))
}

/// Recent-projects list — same store shape, own file so the File and
/// Project menus track their opens apart.
fn recent_projects_file() -> Option<PathBuf> {
    Some(home_dir().join(".local/share/gpui-forge/recent-projects.txt"))
}

fn load_recents() -> Vec<PathBuf> {
    recents_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| s.lines().map(PathBuf::from).collect())
        .unwrap_or_default()
}

fn load_project_recents() -> Vec<PathBuf> {
    recent_projects_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| s.lines().map(PathBuf::from).collect())
        .unwrap_or_default()
}

/// Prepends `path` to the recent list, deduping and capping at 8, then
/// rewrites the store.
/// #123 — persisted preferences at `~/.gpui-forge/settings.toml` —
/// `theme` + `dark` per user, in TOML like a real settings file.
fn prefs_file() -> Option<PathBuf> {
    Some(home_dir().join(".gpui-forge/settings.toml"))
}

/// The `native_decorations` preference — true means the WM draws the
/// window frame and title bar. Defaults preserve the platform's existing
/// look: server frames on Linux and Windows, the transparent unified
/// titlebar on macOS. Docs read it as `studio.native_decorations`, so an
/// `if:` can hide an in-app title row or move the menus.
fn native_decorations(prefs: &Json) -> bool {
    prefs
        .get("native_decorations")
        .and_then(Json::as_bool)
        .unwrap_or(!cfg!(target_os = "macos"))
}

fn load_prefs() -> Json {
    let s = prefs_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    // tiny TOML-ish parse: `key = value` lines. Strings quoted, bools and
    // numbers bare.
    let mut m = serde_json::Map::new();
    for line in s.lines() {
        let line = line.trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if v == "true" || v == "false" {
            m.insert(k.to_owned(), Json::Bool(v == "true"));
        } else if let Ok(n) = v.parse::<f64>() {
            m.insert(k.to_owned(), Json::from(n));
        } else {
            m.insert(k.to_owned(), Json::String(v.trim_matches('"').to_owned()));
        }
    }
    Json::Object(m)
}

fn save_prefs(view: &ForgeView) {
    let theme = view
        .state()
        .get("studio")
        .and_then(|s| s.get("theme"))
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    let dark = view
        .state()
        .get("studio")
        .and_then(|s| s.get("dark"))
        .and_then(|j| j.as_bool())
        .unwrap_or(false);
    let preview_base = view
        .state()
        .get("studio")
        .and_then(|s| s.get("theme_preview"))
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    // `forge.Files` options — the Preferences → Files page binds these.
    let files = |key: &str| {
        view.state()
            .get("studio")
            .and_then(|s| s.get(key))
            .cloned()
            .unwrap_or(Json::Null)
    };
    if let Some(f) = prefs_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let mut body =
            format!("theme = \"{theme}\"\ndark = {dark}\ntheme_preview = \"{preview_base}\"\n");
        let bool_pref = |v: &Json| {
            if v.as_bool().unwrap_or(false) {
                "true"
            } else {
                "false"
            }
        };
        body += &format!(
            "files_search = {}\nfiles_icons = {}\nfiles_hidden = {}\n",
            bool_pref(&files("files_search")),
            bool_pref(&files("files_icons")),
            bool_pref(&files("files_hidden")),
        );
        let folders = files("files_folders");
        let folders = folders.as_str().unwrap_or("tree");
        let highlights = files("files_highlights");
        let highlights = highlights.as_str().unwrap_or_default();
        body += &format!("files_folders = \"{folders}\"\nfiles_highlights = \"{highlights}\"\n");
        let icon_cache = files("icon_cache");
        let icon_cache = icon_cache.as_str().unwrap_or_default();
        body += &format!("icon_cache = \"{icon_cache}\"\n");
        body += &format!(
            "native_decorations = {}\n",
            bool_pref(&files("native_decorations"))
        );
        // #150 — last observed geometry, when the poll task saw any.
        if let Some(w) = *LAST_WINDOW.lock().unwrap() {
            body += &format!(
                "window_x = {}\nwindow_y = {}\nwindow_w = {}\nwindow_h = {}\nwindow_maximized = {}\n",
                w.x, w.y, w.w, w.h, w.maximized
            );
        }
        let _ = std::fs::write(f, body);
    }
}

/// The fixed palette a new highlight row picks from — hex strings both the
/// `highlights:` spec parser and `ColorPicker`'s `colors:` prop read.
/// Factory `files_highlights` — common file kinds keyed to palette colors.
/// The dotfile rule goes last: matching takes the first glob that hits.
const HL_DEFAULT: &str = "*.forge.yaml = #e03131 bold; *.toml = #f59f00 bold; \
    *.md = #1c7ed6; *.rs = #f76707; *.json = #37b24d; *.yaml = #ae3ec9; \
    *.yml = #ae3ec9; .* = #868e96";

/// Twelve-color pool for the `colors:` featured palette — `hl_add` hands
/// out the first one no row uses yet.
const HL_PALETTE: &[&str] = &[
    "#e03131", "#f76707", "#f59f00", "#37b24d", "#0ca678", "#1098ad", "#1c7ed6", "#3b5bdb",
    "#7048e8", "#ae3ec9", "#d6336c", "#868e96",
];

/// Highlight-spec words that are styles, not colors — weights, `italic`,
/// `underline`. `hl_seed` keeps the first non-style word as the row color.
const HL_STYLE_WORDS: &[&str] = &[
    "italic",
    "underline",
    "thin",
    "light",
    "medium",
    "normal",
    "semibold",
    "bold",
    "black",
];

/// `studio.fa_list` — the editable rows `{id, glob, color, bold, action,
/// cmd, ow, error}` behind the `files_highlights` shorthand. `action` is
/// the label the row's Select shows, `cmd` the token the shorthand keeps.
/// Rows imported from `open_with.<ext>` prefs carry `ow: true`. The next
/// sync writes them into the shorthand and removes the old key.
fn fa_rows(view: &ForgeView) -> Vec<Json> {
    view.state()["studio"]["fa_list"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The surfaces an association can point at — the Select's fixed options.
const FA_ACTIONS: &[(&str, &str)] = &[
    ("Open in Source View", "source"),
    ("Open in Doc Editor", "doc"),
    ("Open in Image Viewer", "image"),
];

/// The Select's last option is a command, not a state: `fa_changed` opens
/// the app chooser and restores the row's label instead of storing it.
const FA_BROWSE: &str = "Open With\u{2026}";

/// A shorthand token is an action when it names a surface or a command —
/// colors and style words pass it by.
fn fa_is_action(t: &str) -> bool {
    matches!(t, "source" | "doc" | "image" | "default" | "openas")
        || t.starts_with("gio:")
        || t.starts_with("cmd:")
}

/// The label a stored command shows in the row's Select and in the
/// open-with dialog. `cmd:` values keep their arguments readable.
fn fa_cmd_label(cmd: &str) -> String {
    FA_ACTIONS
        .iter()
        .find(|(_, t)| *t == cmd)
        .map(|(l, _)| l.to_string())
        .unwrap_or_else(|| match cmd {
            "" => String::new(),
            "default" => "System default".to_owned(),
            "openas" => "the platform's Open With dialog".to_owned(),
            c if c.starts_with("gio:") => c[4..]
                .rsplit('/')
                .next()
                .unwrap_or(c)
                .trim_end_matches(".desktop")
                .to_owned(),
            c => c
                .strip_prefix("cmd:")
                .unwrap_or(c)
                .replace("%20", " ")
                .to_owned(),
        })
}

/// Rebuilds `studio.files_highlights` — `glob = color bold action` joined
/// by `;` — from the row list. Empty globs drop out. The rest round-trips
/// to the prefs file verbatim. A `*.ext` row carrying an action supersedes
/// the older `open_with.<ext>` line, which the sync then removes.
fn fa_sync(view: &mut ForgeView, rows: &[Json], cx: &mut Context<ForgeView>) {
    let spec = rows
        .iter()
        .filter_map(|row| {
            let glob = row["glob"].as_str()?.trim();
            (!glob.is_empty()).then(|| {
                let mut spec = row["color"].as_str().unwrap_or_default().to_owned();
                if row["bold"].as_bool().unwrap_or(false) {
                    spec.push_str(" bold");
                }
                let cmd = row["cmd"].as_str().unwrap_or_default();
                if !cmd.is_empty() {
                    spec.push(' ');
                    spec.push_str(cmd);
                }
                format!("{glob} = {}", spec.trim())
            })
        })
        .collect::<Vec<_>>()
        .join("; ");
    view.update_state(
        &parse_path("studio.files_highlights").unwrap(),
        Json::String(spec),
        cx,
    );
    let prefs = load_prefs();
    for row in rows {
        let cmd = row["cmd"].as_str().unwrap_or_default();
        let ext = row["glob"]
            .as_str()
            .and_then(|g| g.strip_prefix("*."))
            .unwrap_or_default();
        if !cmd.is_empty() && !ext.is_empty() && prefs.get(format!("open_with.{ext}")).is_some() {
            remove_pref(&format!("open_with.{ext}"));
        }
    }
}

/// Parses `files_highlights` shorthand (`glob = spec` pairs) into `fa_list`
/// rows, then folds in every `open_with.<ext>` key not already covered by
/// a `*.ext` row. A spec's color is its last word that is neither a style
/// nor an action. Runs when prefs load and before the dialog takes its
/// `studio` copy. `fa_cmds` maps every pickable label to its token. The
/// Select's options are `fa_actions`.
fn fa_seed(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let spec = view.state()["studio"]["files_highlights"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut rows = Vec::new();
    let mut globs = Vec::new();
    for (i, part) in spec.split([';', '\n']).enumerate() {
        let Some((glob, spec)) = part.split_once('=') else {
            continue;
        };
        let glob = glob.trim();
        if glob.is_empty() {
            continue;
        }
        let words: Vec<&str> = spec
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
            .collect();
        let cmd = words
            .iter()
            .find(|w| fa_is_action(w))
            .map(|s| s.to_string())
            .unwrap_or_default();
        let color = words
            .iter()
            .rfind(|w| !HL_STYLE_WORDS.contains(*w) && !fa_is_action(w))
            .map(|s| s.to_string())
            .unwrap_or_else(|| HL_PALETTE[i % HL_PALETTE.len()].to_owned());
        let bold = words
            .iter()
            .any(|w| matches!(*w, "bold" | "semibold" | "black"));
        globs.push(glob.to_owned());
        rows.push(json!({
            "id": i.to_string(),
            "glob": glob,
            "color": color,
            "bold": bold,
            "action": fa_cmd_label(&cmd),
            "cmd": cmd,
            "error": "",
        }));
    }
    let mut next = rows
        .iter()
        .filter_map(|r| r["id"].as_str()?.parse::<usize>().ok())
        .max()
        .map(|m| m + 1)
        .unwrap_or(0);
    if let Json::Object(m) = load_prefs() {
        let mut ow: Vec<(&str, &str)> = m
            .iter()
            .filter_map(|(k, v)| {
                k.strip_prefix("open_with.")
                    .and_then(|e| v.as_str().map(|c| (e, c)))
            })
            .collect();
        ow.sort();
        for (ext, cmd) in ow {
            let glob = format!("*.{ext}");
            if globs.contains(&glob) {
                continue;
            }
            globs.push(glob.clone());
            rows.push(json!({
                "id": next.to_string(),
                "glob": glob,
                "color": "",
                "bold": false,
                "action": fa_cmd_label(cmd),
                "cmd": cmd,
                "error": "",
            }));
            next += 1;
        }
    }
    // Options: the three surfaces, then "pick an app", then every label a
    // row already shows — a Select shows only what its options contain.
    let mut actions: Vec<String> = FA_ACTIONS.iter().map(|(l, _)| l.to_string()).collect();
    actions.push(FA_BROWSE.to_owned());
    for r in &rows {
        let a = r["action"].as_str().unwrap_or_default();
        if !a.is_empty() && !actions.iter().any(|x| x == a) {
            actions.push(a.to_owned());
        }
    }
    let cmds: serde_json::Map<String, Json> = FA_ACTIONS
        .iter()
        .map(|(l, c)| (l.to_string(), Json::String(c.to_string())))
        .chain(rows.iter().filter_map(|r| {
            let a = r["action"].as_str().unwrap_or_default();
            let c = r["cmd"].as_str().unwrap_or_default();
            (!a.is_empty() && !c.is_empty()).then(|| (a.to_owned(), Json::String(c.to_owned())))
        }))
        .collect();
    for (key, val) in [
        ("studio.fa_list", Json::Array(rows)),
        (
            "studio.fa_actions",
            Json::Array(actions.into_iter().map(Json::String).collect()),
        ),
        ("studio.fa_cmds", Json::Object(cmds)),
    ] {
        view.update_state(&parse_path(key).unwrap(), val, cx);
    }
}

/// The first association in `files_highlights` whose glob matches `name`
/// and carries an action — the same token the row's Select writes.
/// `open_path` asks before the built-in routes.
fn fa_lookup(view: &ForgeView, name: &str) -> Option<String> {
    let spec = view.state()["studio"]["files_highlights"].as_str()?;
    for part in spec.split([';', '\n']) {
        let Some((glob, spec)) = part.split_once('=') else {
            continue;
        };
        let glob = glob.trim();
        if glob.is_empty() || !gpui_forge_runtime::render::glob_match(glob, name) {
            continue;
        }
        if let Some(cmd) = spec
            .split(|c: char| c.is_whitespace() || c == ',')
            .find(|w| !w.is_empty() && fa_is_action(w))
        {
            return Some(cmd.to_owned());
        }
    }
    None
}

/// A glob the highlighter can match — `*`, `?` and literal text. Other
/// wildcard syntax fails quietly, so it gets a small error instead.
fn valid_glob(glob: &str) -> Result<(), String> {
    if glob.trim().is_empty() {
        return Err("glob is empty".to_owned());
    }
    if glob.chars().all(|c| c == '*' || c == '?') {
        return Err("matches every file".to_owned());
    }
    if glob.contains('/') {
        return Err("globs match file names, not paths".to_owned());
    }
    if let Some(c) = glob.chars().find(|c| "[]{}!\\".contains(*c)) {
        return Err(format!("`{c}` isn't a wildcard — only `*` and `?` match"));
    }
    Ok(())
}

/// `fa_validate(id)` — a row's glob input wrote its value already. Check
/// it, flag `error`, resync the shorthand. Persistence waits for submit,
/// add/remove, or close — not every keystroke.
fn fa_validate(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let Some(id) = args.first() else {
        return;
    };
    let mut rows = fa_rows(view);
    if let Some(row) = rows
        .iter_mut()
        .find(|r| r["id"].as_str() == Some(id.as_str()))
    {
        let glob = row["glob"].as_str().unwrap_or_default().to_owned();
        row["error"] = Json::String(valid_glob(&glob).err().unwrap_or_default());
    }
    view.update_state(
        &parse_path("studio.fa_list").unwrap(),
        Json::Array(rows.clone()),
        cx,
    );
    fa_sync(view, &rows, cx);
}

/// `fa_commit(id)` — Enter on a glob field — check, resync, persist.
fn fa_commit(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    fa_validate(view, args, cx);
    save_prefs(view);
}

/// `fa_changed(id)` — a color pick, the bold box or the action Select
/// wrote its row already. Resync and persist. "Open With…" is not stored:
/// the previous label goes back and the app chooser opens for this row.
fn fa_changed(
    view: &mut ForgeView,
    args: &[String],
    shared: SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(id) = args.first() else {
        return;
    };
    let mut rows = fa_rows(view);
    let Some(ix) = rows
        .iter()
        .position(|r| r["id"].as_str() == Some(id.as_str()))
    else {
        return;
    };
    let action = rows[ix]["action"].as_str().unwrap_or_default().to_owned();
    if action == FA_BROWSE {
        let prev = fa_cmd_label(rows[ix]["cmd"].as_str().unwrap_or_default());
        rows[ix]["action"] = Json::String(prev);
        view.update_state(
            &parse_path("studio.fa_list").unwrap(),
            Json::Array(rows),
            cx,
        );
        fa_browse(view, id, &shared, cx);
        return;
    }
    let cmd = if action.is_empty() {
        String::new()
    } else {
        view.state()["studio"]["fa_cmds"][&action]
            .as_str()
            .unwrap_or(&action)
            .to_owned()
    };
    rows[ix]["cmd"] = Json::String(cmd);
    view.update_state(
        &parse_path("studio.fa_list").unwrap(),
        Json::Array(rows.clone()),
        cx,
    );
    fa_sync(view, &rows, cx);
    save_prefs(view);
}

/// `fa_add` — a new row with a palette color the list isn't using yet,
/// wrapping when the list holds all twelve.
fn fa_add(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let mut rows = fa_rows(view);
    let used: Vec<&str> = rows.iter().filter_map(|r| r["color"].as_str()).collect();
    let color = HL_PALETTE
        .iter()
        .find(|c| !used.contains(c))
        .copied()
        .unwrap_or_else(|| HL_PALETTE[rows.len() % HL_PALETTE.len()]);
    let id = rows
        .iter()
        .filter_map(|r| r["id"].as_str()?.parse::<usize>().ok())
        .max()
        .map(|m| m + 1)
        .unwrap_or(0);
    rows.push(json!({
        "id": id.to_string(),
        "glob": "*.forge.yaml",
        "color": color,
        "bold": false,
        "action": "",
        "cmd": "",
        "error": "",
    }));
    view.update_state(
        &parse_path("studio.fa_list").unwrap(),
        Json::Array(rows.clone()),
        cx,
    );
    fa_sync(view, &rows, cx);
    save_prefs(view);
}

/// `fa_remove(id)` — drops the row, resyncs, persists.
fn fa_remove(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let Some(id) = args.first() else {
        return;
    };
    let rows: Vec<Json> = fa_rows(view)
        .into_iter()
        .filter(|r| r["id"].as_str() != Some(id.as_str()))
        .collect();
    view.update_state(
        &parse_path("studio.fa_list").unwrap(),
        Json::Array(rows.clone()),
        cx,
    );
    fa_sync(view, &rows, cx);
    save_prefs(view);
}

/// `fa_reset` — restores the factory list and persists it. `open_with.*`
/// lines the dialog wrote go with the rest.
fn fa_reset(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.files_highlights").unwrap(),
        Json::String(HL_DEFAULT.to_owned()),
        cx,
    );
    if let Json::Object(m) = load_prefs() {
        for key in m
            .keys()
            .filter(|k| k.starts_with("open_with."))
            .cloned()
            .collect::<Vec<_>>()
        {
            remove_pref(&key);
        }
    }
    fa_seed(view, cx);
    save_prefs(view);
}

/// `files_pref_changed` — `files_hidden` feeds the emitted listing rather
/// than a bound prop, so the tree re-emits before prefs flush to disk.
fn files_pref_changed(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let dir = view.state()["studio"]["project_dir"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if !dir.is_empty() {
        emit_project_items(view, std::path::Path::new(&dir), cx);
    }
    save_prefs(view);
}

/// `meta:<key>` off a doc source — parse first, `meta_scalar` fallback.
/// Same precedence `scan_docs` uses.
fn doc_meta(src: &str, key: &str) -> Option<String> {
    yaml::from_str(src)
        .ok()
        .and_then(|d| {
            d.meta
                .iter()
                .find(|(n, _)| n == key)
                .map(|(_, v)| v.clone())
        })
        .filter(|v| !v.is_empty())
        .or_else(|| meta_scalar(src, key))
}

/// The markdown paths a file associates with — `meta docs`/`meta doc` on a
/// forge doc, `[forge] docs` on the manifest. Missing files still list.
fn doc_list_for(path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let parent = path.parent().unwrap_or(std::path::Path::new("."));
    let src = std::fs::read_to_string(path).unwrap_or_default();
    let raw: Vec<String> = if path.file_name().is_some_and(|n| n == "forge.toml") {
        manifest::manifest_list_section(&src, "forge", "docs")
    } else {
        doc_meta(&src, "docs")
            .or_else(|| doc_meta(&src, "doc"))
            .map(|v| {
                v.split([',', '\n'])
                    .flat_map(str::split_whitespace)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    raw.into_iter().map(|d| canon(&parent.join(d))).collect()
}

/// The Ledger tab loader — an `.md` opens directly, a forge file or the
/// manifest resolves its first associated page. No page yet means an
/// unsaved buffer that `doc_save` creates and associates.
/// `force_text` is the open-with dialog's "Studio — open as text" pick —
/// the file loads verbatim whatever its extension. The normal route keeps
/// the forge-doc association (a `.forge.yaml` resolves `meta.docs` instead).
fn doc_open_path(
    view: &mut ForgeView,
    path: &std::path::Path,
    force_text: bool,
    cx: &mut Context<ForgeView>,
) {
    // The tree highlights the open doc too — a `.md` row stays lit while
    // the Ledger tab shows it.
    view.update_state(
        &parse_path("studio.file_selected").unwrap(),
        Json::String(path.display().to_string()),
        cx,
    );
    mark_open(view, "doc", path, cx);
    // The manifest's doc icon opens the Workbench tab — same route the
    // `forge.toml` file row takes through `open_path`.
    if path.file_name().is_some_and(|n| n == "forge.toml") {
        let src = std::fs::read_to_string(path).unwrap_or_default();
        view.update_state(
            &parse_path("studio.toml_source").unwrap(),
            Json::String(src),
            cx,
        );
        view.update_state(&parse_path("studio.tab").unwrap(), Json::from(8), cx);
        return;
    }
    // `.md` pages and plain-text docs open straight. Anything else (a
    // `.forge.yaml`) resolves its `meta.docs` pages instead.
    let is_text = force_text
        || path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| DOC_EXTS.contains(&e.to_lowercase().as_str()));
    let (file, text) = if is_text {
        (
            path.display().to_string(),
            std::fs::read_to_string(path).unwrap_or_default(),
        )
    } else {
        match doc_list_for(path).into_iter().next() {
            Some(md) => (
                md.display().to_string(),
                std::fs::read_to_string(&md).unwrap_or_default(),
            ),
            None => (String::new(), String::new()),
        }
    };
    view.update_state(
        &parse_path("studio.doc_label").unwrap(),
        Json::String(if file.is_empty() {
            "unsaved document — Save creates it".to_owned()
        } else {
            file.clone()
        }),
        cx,
    );
    view.update_state(
        &parse_path("studio.doc_file").unwrap(),
        Json::String(file),
        cx,
    );
    view.update_state(
        &parse_path("studio.doc_source").unwrap(),
        Json::String(if is_text {
            String::new()
        } else {
            path.display().to_string()
        }),
        cx,
    );
    view.update_state(
        &parse_path("studio.doc_text").unwrap(),
        Json::String(text),
        cx,
    );
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(7), cx);
}

/// Where a new page lands — `README.md` for the manifest, the doc's stem
/// beside a forge file.
fn default_doc_path(source: &std::path::Path) -> std::path::PathBuf {
    let dir = source.parent().unwrap_or(std::path::Path::new("."));
    if source.file_name().is_some_and(|n| n == "forge.toml") {
        dir.join("README.md")
    } else {
        let stem = source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .trim_end_matches(".forge.yaml")
            .to_owned();
        dir.join(format!("{stem}.md"))
    }
}

/// `docs: "<rel>"` under `meta:` in a forge doc — merges into an existing
/// `docs`/`doc` line, inserts under `meta:`, or appends the block.
fn meta_docs_insert(src: &str, rel: &str) -> String {
    let mut names: Vec<String> = doc_meta(src, "docs")
        .or_else(|| doc_meta(src, "doc"))
        .map(|v| {
            v.split([',', '\n'])
                .flat_map(str::split_whitespace)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if !names.iter().any(|n| n == rel) {
        names.push(rel.to_owned());
    }
    let value = format!("docs: \"{}\"", names.join(", "));
    let finish = |lines: &[String]| {
        let mut out = lines.join("\n");
        if src.ends_with('\n') {
            out.push('\n');
        }
        out
    };
    let mut lines: Vec<String> = src.lines().map(str::to_owned).collect();
    let mut meta_ix = None;
    let mut in_meta = false;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if !in_meta {
            in_meta = !l.starts_with(' ') && !l.starts_with('\t') && t == "meta:";
            if in_meta {
                meta_ix = Some(i);
            }
            continue;
        }
        if !t.is_empty() && !l.starts_with(' ') && !l.starts_with('\t') {
            break;
        }
        if t.starts_with("docs:") || t.starts_with("doc:") {
            let indent = &l[..l.len() - t.len()];
            lines[i] = format!("{indent}{value}");
            return finish(&lines);
        }
    }
    match meta_ix {
        Some(i) => lines.insert(i + 1, format!("  {value}")),
        None => {
            lines.push("meta:".to_owned());
            lines.push(format!("  {value}"));
        }
    }
    finish(&lines)
}

/// Records `md` on `source` — `[forge] docs` for the manifest via
/// `toml_edit`, `meta docs` for a forge doc.
fn associate_doc(source: &std::path::Path, md: &std::path::Path) -> Result<(), String> {
    let parent = source.parent().unwrap_or(std::path::Path::new("."));
    let rel = md
        .strip_prefix(parent)
        .unwrap_or(md)
        .display()
        .to_string()
        .replace('\\', "/");
    let src = std::fs::read_to_string(source)
        .map_err(|e| format!("cannot read {}: {e}", source.display()))?;
    let out = if source.file_name().is_some_and(|n| n == "forge.toml") {
        let mut doc = src
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| format!("cannot parse {}: {e}", source.display()))?;
        let mut arr = doc
            .get("forge")
            .and_then(|f| f.get("docs"))
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        if !arr.iter().any(|v| v.as_str() == Some(rel.as_str())) {
            arr.push(rel.as_str());
        }
        doc["forge"]["docs"] = toml_edit::value(arr);
        doc.to_string()
    } else {
        meta_docs_insert(&src, &rel)
    };
    std::fs::write(source, out).map_err(|e| format!("cannot write {}: {e}", source.display()))
}

/// Ledger tab Save — writes `studio.doc_text` to `studio.doc_file`. A new
/// buffer lands at its source's default spot and associates there.
fn doc_save(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let state = view.state();
    let get = |key: &str| {
        get_path(state, &parse_path(&format!("studio.{key}")).unwrap())
            .and_then(|j| j.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let text = get("doc_text");
    let file = get("doc_file");
    let source = get("doc_source");
    let target = if !file.is_empty() {
        PathBuf::from(&file)
    } else if !source.is_empty() {
        default_doc_path(std::path::Path::new(&source))
    } else {
        status(view, "no document open", cx);
        return;
    };
    if let Err(e) = std::fs::write(&target, &text) {
        status(view, &format!("cannot save {}: {e}", target.display()), cx);
        return;
    }
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if !source.is_empty() {
        let src = std::path::Path::new(&source);
        if !doc_list_for(src).iter().any(|d| *d == canon(&target)) {
            match associate_doc(src, &target) {
                Ok(()) => {
                    let dir = view.state()["studio"]["project_dir"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned();
                    if !dir.is_empty() {
                        emit_project_items(view, std::path::Path::new(&dir), cx);
                    }
                }
                Err(e) => status(view, &e, cx),
            }
        }
    }
    view.update_state(
        &parse_path("studio.doc_file").unwrap(),
        Json::String(target.display().to_string()),
        cx,
    );
    view.update_state(
        &parse_path("studio.doc_label").unwrap(),
        Json::String(target.display().to_string()),
        cx,
    );
    status(view, &format!("saved {}", target.display()), cx);
}

/// Live window-chrome switch — `request_decorations` applies on Linux and
/// Windows. macOS ignores it, so the transparent-titlebar half of the
/// preference there needs a restart.
fn apply_decorations(view: &ForgeView, cx: &mut Context<ForgeView>) {
    let native = get_path(
        view.state(),
        &parse_path("studio.native_decorations").unwrap(),
    )
    .and_then(|j| j.as_bool())
    .unwrap_or(false);
    if let Some(h) = cx.windows().first() {
        let _ = h.update(cx, |_, w, _| {
            w.request_decorations(if native {
                WindowDecorations::Server
            } else {
                WindowDecorations::Client
            });
        });
    }
}

fn record_recent(path: &PathBuf) -> Vec<PathBuf> {
    let recents: Vec<PathBuf> = std::iter::once(path.clone())
        .chain(load_recents().into_iter().filter(|p| p != path))
        .take(8)
        .collect();
    if let Some(f) = recents_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let mut body = recents
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        body.push('\n');
        let _ = std::fs::write(f, body);
    }
    recents
}

/// Same prepend/dedup/cap for `forge.toml` paths — the Project menu's
/// recents feed off this store.
fn record_project_recent(path: &PathBuf) -> Vec<PathBuf> {
    let recents: Vec<PathBuf> = std::iter::once(path.clone())
        .chain(load_project_recents().into_iter().filter(|p| p != path))
        .take(8)
        .collect();
    if let Some(f) = recent_projects_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let mut body = recents
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        body.push('\n');
        let _ = std::fs::write(f, body);
    }
    recents
}

/// `studio.recent_files`/`has_recents` — `DropdownMenu#file-menu` lists
/// the rows through a `for:` block, so the menu needs no doc surgery.
fn refresh_recent_menu(view: &mut ForgeView, recents: &[PathBuf], cx: &mut Context<ForgeView>) {
    let rows: Vec<Json> = recents
        .iter()
        .map(|p| {
            let label = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string());
            json!({"label": label, "path": p.display().to_string()})
        })
        .collect();
    view.update_state_batch(
        &[
            (
                parse_path("studio.recent_files").unwrap(),
                Json::Array(rows),
            ),
            (
                parse_path("studio.has_recents").unwrap(),
                Json::Bool(!recents.is_empty()),
            ),
        ],
        cx,
    );
}

/// `studio.recent_projects`/`has_recent_projects` — the Project menu's
/// recents list. Labels show the project directory, not `forge.toml`.
fn refresh_project_recent_menu(
    view: &mut ForgeView,
    recents: &[PathBuf],
    cx: &mut Context<ForgeView>,
) {
    let rows: Vec<Json> = recents
        .iter()
        .map(|p| {
            let label = if p.file_name().is_some_and(|n| n == "forge.toml") {
                p.parent()
                    .and_then(|d| d.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.display().to_string())
            } else {
                p.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.display().to_string())
            };
            json!({"label": label, "path": p.display().to_string()})
        })
        .collect();
    view.update_state_batch(
        &[
            (
                parse_path("studio.recent_projects").unwrap(),
                Json::Array(rows),
            ),
            (
                parse_path("studio.has_recent_projects").unwrap(),
                Json::Bool(!recents.is_empty()),
            ),
        ],
        cx,
    );
}

/// Watches `path` for external edits — polls mtime, reloads when the on-disk
/// contents differ from the editor (so our own saves don't trigger a reload).
/// Stops when the user opens a different file.
fn watch_file(path: PathBuf, shared: SharedState, cx: &mut Context<ForgeView>) {
    cx.spawn(async move |view, cx| {
        let mut mtime = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok());
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            if shared.borrow().file.as_deref() != Some(path.as_path()) {
                return;
            }
            let new = std::fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok());
            if new.is_none() || new == mtime {
                continue;
            }
            mtime = new;
            let Ok(src) = std::fs::read_to_string(&path) else {
                continue;
            };
            let path = path.clone();
            let shared = shared.clone();
            let keep = view
                .update(cx, move |view, cx| {
                    if source(view) == src {
                        return true;
                    }
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let dir = path.parent().map(|p| p.to_path_buf());
                    load_source(view, &name, &src, dir.as_deref(), &shared, false, cx);
                    status(view, "reloaded — file changed on disk", cx);
                    // A reload that dropped `meta.watch` ends the watch.
                    file_watches(view, &shared)
                })
                .unwrap_or(false);
            if !keep {
                return;
            }
        }
    })
    .detach();
}

/// `meta.watch` on `studio.forge.yaml` — the shell hot-reloads itself.
/// Valid reloads swap in via `set_document` (view state survives). A parse
/// failure keeps the last-good document and reports the first diagnostic
/// in the status bar instead of blanking the window. Removing `watch` from
/// a valid reload ends the watch.
fn watch_shell(path: PathBuf, shared: SharedState, cx: &mut Context<ForgeView>) {
    cx.spawn(async move |view, cx| {
        let mut mtime = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok());
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            let new = std::fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok());
            if new.is_none() || new == mtime {
                continue;
            }
            mtime = new;
            let Ok(src) = std::fs::read_to_string(&path) else {
                continue;
            };
            let shared = shared.clone();
            let dir = path.parent().map(|p| p.to_path_buf());
            let keep = view
                .update(cx, move |view, cx| {
                    let (doc, diagnostics) =
                        check_doc(&src, BASE_ID, &dir.clone().unwrap_or_default(), &shared);
                    match doc {
                        Some(doc) => {
                            let keep = doc_watches(&doc);
                            view.set_document(doc, cx);
                            // Clear any reload diagnostics a broken edit left.
                            view.update_state(
                                &parse_path("studio.diagnostics").unwrap(),
                                Json::String(problems(&diagnostics)),
                                cx,
                            );
                            view.update_state(
                                &parse_path("studio.problem_variant").unwrap(),
                                Json::String(problem_variant(&diagnostics)),
                                cx,
                            );
                            view.update_state(
                                &parse_path("studio.markers").unwrap(),
                                Json::Array(Vec::new()),
                                cx,
                            );
                            status(view, "shell reloaded — studio.forge.yaml changed", cx);
                            keep
                        }
                        None => {
                            // Surface on every channel `load_source` uses:
                            // status bar + diagnostics panel + editor markers.
                            view.update_state(
                                &parse_path("studio.diagnostics").unwrap(),
                                Json::String(problems(&diagnostics)),
                                cx,
                            );
                            view.update_state(
                                &parse_path("studio.problem_variant").unwrap(),
                                Json::String(problem_variant(&diagnostics)),
                                cx,
                            );
                            view.update_state(
                                &parse_path("studio.markers").unwrap(),
                                markers(&diagnostics),
                                cx,
                            );
                            let msg = format!(
                                "shell reload failed — {}",
                                diagnostics
                                    .first()
                                    .map(|d| {
                                        format!(
                                            "studio.forge.yaml:{}:{}: {}",
                                            d.pos.line, d.pos.col, d.message
                                        )
                                    })
                                    .unwrap_or_else(|| "invalid yaml".into())
                            );
                            status(view, &msg, cx);
                            // Keep polling — the next edit may fix it.
                            true
                        }
                    }
                })
                .unwrap_or(false);
            if !keep {
                return;
            }
        }
    })
    .detach();
}

/// `[forge] watch` — polls the project manifest and re-runs `load_project`
/// on change so `document`/`icons`/`assets`/`themes` edits apply live.
/// Exits when `manifest_watching` moves to a different `forge.toml`.
fn watch_manifest(toml: PathBuf, shared: SharedState, cx: &mut Context<ForgeView>) {
    cx.spawn(async move |view, cx| {
        let mut mtime = std::fs::metadata(&toml)
            .ok()
            .and_then(|m| m.modified().ok());
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            if shared.borrow().manifest_watching.as_deref() != Some(toml.as_path()) {
                return;
            }
            let new = std::fs::metadata(&toml)
                .ok()
                .and_then(|m| m.modified().ok());
            // Declared catalog files poll alongside the manifest — an
            // external edit rebuilds the pool and re-checks the open doc.
            // The set itself refreshes: only paths still declared stay.
            let mut cat_changed = Vec::new();
            {
                let mut s = shared.borrow_mut();
                let keep: std::collections::HashSet<PathBuf> = s
                    .project_catalogs
                    .iter()
                    .map(|(p, _)| p.clone())
                    .chain(s.doc_catalog_files.iter().cloned())
                    .collect();
                s.catalog_mtimes.retain(|p, _| keep.contains(p));
                for p in &keep {
                    s.catalog_mtimes.entry(p.clone()).or_insert_with(|| {
                        mtime_of(p).unwrap_or(std::time::SystemTime::UNIX_EPOCH)
                    });
                }
                for (p, m) in s.catalog_mtimes.iter_mut() {
                    if let Some(n) = mtime_of(p)
                        && n != *m
                    {
                        *m = n;
                        cat_changed.push(p.clone());
                    }
                }
            }
            // The whole project file set polls too — a doc's `meta` or
            // `catalogs:` edits move the tree rows, and a new
            // `*.catalog.yaml` joins the discovered set.
            let dir = toml.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let scan = project_file_mtimes(&dir);
            let (docs_changed, cats_moved) = {
                let mut s = shared.borrow_mut();
                let mut changed = false;
                let mut cats = false;
                for (p, m) in &scan {
                    match s.doc_mtimes.get(p) {
                        Some(old) if *old == *m => {}
                        _ => {
                            changed = true;
                            if p.to_string_lossy().ends_with(".catalog.yaml") {
                                cats = true;
                            }
                        }
                    }
                }
                if s.doc_mtimes.keys().any(|p| !scan.contains_key(p)) {
                    changed = true;
                }
                if changed {
                    s.doc_mtimes = scan;
                }
                (changed, cats)
            };
            if docs_changed {
                let shared = shared.clone();
                let dir = dir.clone();
                view.update(cx, move |view, cx| {
                    if cats_moved {
                        let mut s = shared.borrow_mut();
                        s.discovered_catalogs = scan_catalogs(&dir);
                        s.discovered_scanned = true;
                    }
                    emit_project_items(view, &dir, cx);
                })
                .ok();
            }
            if new.is_none() || (new == mtime && cat_changed.is_empty()) {
                continue;
            }
            let toml_changed = new != mtime;
            mtime = new;
            let toml = toml.clone();
            let shared = shared.clone();
            view.update(cx, move |view, cx| {
                if toml_changed {
                    load_project(toml, view, shared, cx);
                    return;
                }
                // A catalog file moved — reload the project's copies,
                // rebuild the pool and re-check the open source.
                {
                    let mut s = shared.borrow_mut();
                    for p in &cat_changed {
                        if let Some(slot) = s.project_catalogs.iter_mut().find(|(cp, _)| cp == p)
                            && let Some(cat) = load_catalog(p)
                        {
                            slot.1 = cat;
                        }
                    }
                }
                rebuild_catalogs(&shared);
                reload(view, &shared, cx);
            })
            .ok();
        }
    })
    .detach();
}

/// Loads `src` into the editor and the preview, reporting diagnostics in the inspector.
fn load_source(
    view: &mut ForgeView,
    name: &str,
    src: &str,
    dir: Option<&std::path::Path>,
    shared: &SharedState,
    trusted: bool,
    cx: &mut Context<ForgeView>,
) {
    // A different document invalidates the mutation history.
    shared.borrow_mut().undo.clear();
    shared.borrow_mut().redo.clear();
    // Trust belongs to the source, not the parse — record it even when the
    // doc fails to load, or `reload` installs the fix under a stale flag.
    shared.borrow_mut().doc_trusted = trusted;
    // Only a `.forge.yaml` gets the forge check — the source editor doubles
    // as the code editor for every other text file the project tree opens.
    // A `.rs` or `.toml` does not want forge diagnostics.
    let (doc, diagnostics) = if name.ends_with(".forge.yaml") {
        check_doc(
            src,
            &doc_base(src, BASE_ID),
            &dir.map(|d| d.to_path_buf()).unwrap_or_default(),
            shared,
        )
    } else {
        (None, Vec::new())
    };
    let mut state = view.state().clone();
    // The source editor's grammar follows the open file's extension —
    // `Editor#source` binds `language:` to this state key.
    set_path(
        &mut state,
        &parse_path("studio.editor_lang").unwrap(),
        Json::String(editor_language(name).to_owned()),
    );
    set_path(
        &mut state,
        &parse_path("editor.source").unwrap(),
        Json::String(src.to_owned()),
    );
    set_path(
        &mut state,
        &parse_path("studio.file").unwrap(),
        Json::String(name.to_owned()),
    );
    // The Mold tab disables itself while a non-forge file is open — it
    // has nothing to render.
    set_path(
        &mut state,
        &parse_path("studio.canvas_disabled").unwrap(),
        Json::Bool(!name.ends_with(".forge.yaml")),
    );
    set_path(
        &mut state,
        &parse_path("studio.dirty").unwrap(),
        Json::Bool(false),
    );
    set_path(
        &mut state,
        &parse_path("studio.diagnostics").unwrap(),
        Json::String(problems(&diagnostics)),
    );
    set_path(
        &mut state,
        &parse_path("studio.problem_variant").unwrap(),
        Json::String(problem_variant(&diagnostics)),
    );
    set_path(
        &mut state,
        &parse_path("studio.markers").unwrap(),
        markers(&diagnostics),
    );
    set_path(
        &mut state,
        &parse_path("studio.doc_base").unwrap(),
        Json::String(
            doc.as_ref()
                .and_then(|d| d.base.clone())
                .unwrap_or_else(|| BASE_ID.to_owned()),
        ),
    );
    set_path(
        &mut state,
        &parse_path("status.message").unwrap(),
        Json::String(problem_count(&diagnostics)),
    );
    view.set_state(state, cx);
    // Sync the editor's text without firing `source_changed` — a fresh load
    // is clean, not a user edit.
    view.reset_inputs("source");
    if let Some(dir) = dir {
        shared.borrow_mut().dir = Some(dir.to_path_buf());
        // The Files sidebar's "project" toggle returns here when it leaves
        // the project root.
        view.update_state(
            &parse_path("studio.doc_dir").unwrap(),
            Json::String(dir.display().to_string()),
            cx,
        );
    }
    if let Some(doc) = doc {
        // Vendor-on-use — download just the icons this doc references into
        // `<assets>/icons/<set>/`, then re-render so they resolve locally.
        vendor_doc_icons(dir, &doc, shared, cx);
        view.set_preview_document("canvas", doc, cx);
        // `[icons] set` scopes to docs under the project root — a file opened
        // elsewhere, or with no project loaded, resolves icons as lucide.
        let iconset = {
            let shared = shared.borrow();
            dir.is_some_and(|d| {
                shared
                    .project_dir
                    .as_ref()
                    .is_some_and(|root| d.starts_with(root))
            })
            .then(|| shared.project_iconset.clone())
            .flatten()
        };
        let root = dir.map(assets_root);
        view.preview("canvas", cx).update(cx, |p, _| {
            p.set_trusted(trusted);
            p.set_project_iconset(iconset);
            if let Some(dir) = dir {
                p.set_base_dir(dir.to_path_buf());
            }
        });
        if let Some(dir) = dir {
            add_icon_root(dir.join("assets"));
        }
        if let Some(root) = root {
            add_icon_root(root);
        }
    }
    host_send_source(view, shared);
    // Opening a file must not move the browser — the sidebar keeps the
    // folder it has. Only an explicit open (project, wizard, folder pick)
    // re-roots `project_items`, `assets` and `themes`.
}

/// Icons-tab copy — writes the clicked icon's SVG into the open document's
/// `assets/icons[<set>]/` so the built app ships it, plus the set's
/// `LICENSE.txt` on first copy. Iconify sets synthesize bytes locally from
/// the cached `IconifyJSON`. Bundled/vendored icons load straight from the
/// asset source. Lands under a registered icon root, so the browser's
/// "on disk" ring shows on the next render.
/// The directory icon ops write under — the open document's folder, else
/// the project root when a project loads alone.
fn icon_base_dir(shared: &SharedState) -> Option<PathBuf> {
    let s = shared.borrow();
    s.dir.clone().or_else(|| s.project_dir.clone())
}

/// Where a project icon lives — `<assets>/icons/<name>.svg` for bundled
/// sets, `<assets>/icons/<set>/<name>.svg` for iconify/vendored sets.
fn icon_dest(dir: &std::path::Path, set: &str, name: &str) -> PathBuf {
    let base = assets_root(dir).join("icons");
    if matches!(set, "" | "lucide" | "heroicons") {
        base.join(format!("{name}.svg"))
    } else {
        base.join(set).join(format!("{name}.svg"))
    }
}

fn icon_copy(view: &mut ForgeView, name: &str, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let set = get_path(view.state(), &parse_path("studio.iconset").unwrap())
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    let bundled = matches!(set.as_str(), "" | "lucide" | "heroicons");
    let rel = if bundled {
        format!("icons/{name}.svg")
    } else {
        format!("icons/{set}/{name}.svg")
    };
    let Some(bytes) = cx.asset_source().load(&rel).ok().flatten() else {
        status(
            view,
            &format!("icon `{name}` isn't available locally yet"),
            cx,
        );
        return;
    };
    let Some(dir) = icon_base_dir(shared) else {
        status(view, "open a document first — no assets/ to copy into", cx);
        return;
    };
    let dest = icon_dest(&dir, &set, name);
    let dest_dir = dest
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .to_path_buf();
    match std::fs::create_dir_all(&dest_dir).and_then(|_| std::fs::write(&dest, &bytes)) {
        Ok(()) => {
            // Ship attribution with the first copied icon of a licensed set.
            if !bundled
                && let Some((title, license, _spdx)) = gpui_forge_runtime::iconify::set_info(&set)
            {
                let lic = dest_dir.join("LICENSE.txt");
                if !lic.exists() {
                    let _ = std::fs::write(
                        &lic,
                        format!("{title} icon set\nLicense: {license}\nhttps://iconify.design/\n"),
                    );
                }
            }
            status(
                view,
                &format!("copied {set}:{name} → {}", dest.display()),
                cx,
            );
        }
        Err(e) => status(view, &format!("copy failed: {e}"), cx),
    }
    cx.refresh_windows();
}

/// `studio.icons_in_project` — the `.svg` stems under the current set's
/// project icon dir. The browser's badge paints minus for every name here.
fn refresh_project_icons(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let Some(dir) = icon_base_dir(shared) else {
        return;
    };
    let set = get_path(view.state(), &parse_path("studio.iconset").unwrap())
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    let base = assets_root(&dir).join("icons");
    let scan = if matches!(set.as_str(), "" | "lucide" | "heroicons") {
        base
    } else {
        base.join(&set)
    };
    let mut names: Vec<Json> = std::fs::read_dir(&scan)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let p = e.path();
                    (p.extension().is_some_and(|x| x == "svg"))
                        .then(|| {
                            p.file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string()
                        })
                        .map(Json::String)
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort_by(|a, b| {
        a.as_str()
            .unwrap_or_default()
            .cmp(b.as_str().unwrap_or_default())
    });
    view.update_state(
        &parse_path("studio.icons_in_project").unwrap(),
        Json::Array(names),
        cx,
    );
}

/// Icons-tab badge — adds the icon when the project lacks it, removes the
/// project copy when present. `icons_in_project` re-derives afterward.
fn icon_toggle(
    view: &mut ForgeView,
    name: &str,
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let set = get_path(view.state(), &parse_path("studio.iconset").unwrap())
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    let Some(dir) = icon_base_dir(shared) else {
        status(view, "open a document first — no assets/ to copy into", cx);
        return;
    };
    let dest = icon_dest(&dir, &set, name);
    if dest.is_file() {
        match std::fs::remove_file(&dest) {
            Ok(()) => status(view, &format!("removed {set}:{name} from the project"), cx),
            Err(e) => status(view, &format!("remove failed: {e}"), cx),
        }
    } else {
        icon_copy(view, name, shared, cx);
    }
    refresh_project_icons(view, shared, cx);
    cx.refresh_windows();
}

/// Icons-tab double-click — the Application sheet renders the picked icon
/// at every standard size. `app_icon`/`app_iconset` feed the sheet.
fn icon_view(view: &mut ForgeView, name: &str, cx: &mut Context<ForgeView>) {
    let set = get_path(view.state(), &parse_path("studio.iconset").unwrap())
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    view.update_state(
        &parse_path("studio.app_icon").unwrap(),
        Json::String(name.to_owned()),
        cx,
    );
    view.update_state(
        &parse_path("studio.app_iconset").unwrap(),
        Json::String(if set.is_empty() { "lucide".into() } else { set }),
        cx,
    );
    view.update_state(
        &parse_path("studio.app_src").unwrap(),
        Json::String(String::new()),
        cx,
    );
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(5), cx);
    view.update_state(
        &parse_path("studio.assets_zoom").unwrap(),
        Json::from(3),
        cx,
    );
}

/// Asset-view double-click — the Application sheet renders the file at
/// every standard size. `app_src` carries the path. `app_icon` clears so
/// the sheet's icon cells hide.
fn asset_view(view: &mut ForgeView, path: &str, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.app_src").unwrap(),
        Json::String(path.to_owned()),
        cx,
    );
    // The tree highlights whatever surface has focus — same row the
    // document editor writes through `load_file`.
    view.update_state(
        &parse_path("studio.file_selected").unwrap(),
        Json::String(path.to_owned()),
        cx,
    );
    mark_open(view, "asset", std::path::Path::new(path), cx);
    view.update_state(
        &parse_path("studio.app_icon").unwrap(),
        Json::String(String::new()),
        cx,
    );
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(5), cx);
    view.update_state(
        &parse_path("studio.assets_zoom").unwrap(),
        Json::from(3),
        cx,
    );
}

/// Recomputes `studio.asset_px` — `asset_step` (a standard size) scaled by
/// the continuous `asset_pct` zoom.
fn asset_px(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let state = view.state();
    let step = get_path(state, &parse_path("studio.asset_step").unwrap())
        .and_then(|j| j.as_f64().or_else(|| j.as_str()?.parse().ok()))
        .unwrap_or(64.0);
    let pct = get_path(state, &parse_path("studio.asset_pct").unwrap())
        .and_then(|j| j.as_f64().or_else(|| j.as_str()?.parse().ok()))
        .unwrap_or(100.0);
    view.update_state(
        &parse_path("studio.asset_px").unwrap(),
        Json::from((step * pct / 100.0).round().clamp(1.0, 4096.0)),
        cx,
    );
}

/// Continuous zoom on the assets grid — ±25% steps, clamped 10–800%.
fn asset_zoom_by(view: &mut ForgeView, delta: f64, cx: &mut Context<ForgeView>) {
    let cur = get_path(view.state(), &parse_path("studio.asset_pct").unwrap())
        .and_then(|j| j.as_f64().or_else(|| j.as_str()?.parse().ok()))
        .unwrap_or(100.0);
    view.update_state(
        &parse_path("studio.asset_pct").unwrap(),
        Json::from((cur + delta).clamp(10.0, 800.0)),
        cx,
    );
    asset_px(view, cx);
}

/// Vendor-on-use — walks a freshly-loaded doc for `icon:` props and `Icon`
/// element names under a non-lucide iconset, then downloads just those SVGs
/// into `<assets>/icons/<set>/`. The files land under the registered icon
/// root. The next render resolves them through the normal asset path —
/// a project accumulates exactly the icons it uses.
fn vendor_doc_icons(
    dir: Option<&std::path::Path>,
    doc: &Document,
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(dir) = dir else { return };
    // Same precedence as the preview's `iconset()` — `meta.iconset`, then a
    // project-scoped `[icons] set`, then lucide (nothing to vendor).
    let iconset = doc
        .meta
        .iter()
        .find(|(k, _)| k == "iconset")
        .map(|(_, v)| v.clone())
        .or_else(|| {
            let shared = shared.borrow();
            dir.starts_with(shared.project_dir.as_ref()?)
                .then(|| shared.project_iconset.clone())
                .flatten()
        })
        .unwrap_or_default();
    if matches!(iconset.as_str(), "" | "lucide") {
        return;
    }
    let mut names = Vec::new();
    collect_icon_names(&doc.root, &mut names);
    if names.is_empty() {
        return;
    }
    let dest = assets_root(dir).join("icons").join(&iconset);
    let set_name = iconset.clone();
    cx.spawn(async move |_, cx| {
        // Blocking ureq calls go on the background executor. A
        // non-iconify set (e.g. a custom local one) errors out rather than
        // 404ing per icon, since `vendor_blocking` gates on the catalog.
        let result = cx
            .background_executor()
            .spawn(async move {
                gpui_forge_runtime::iconify::vendor_blocking(&iconset, &names, &dest)
                    .map(|(n, missing)| (n, missing, dest))
            })
            .await;
        match result {
            Ok((0, _, _)) => {}
            Ok((n, missing, dest)) => {
                logln!("[icons] vendored {n} icons → {}", dest.display());
                if !missing.is_empty() {
                    logln!("[icons] not found in `{set_name}`: {}", missing.join(", "));
                }
            }
            Err(e) => logln!("[icons] vendor failed: {e}"),
        }
        // Fresh files under the assets root resolve on the next render.
        cx.update(|app| app.refresh_windows());
    })
    .detach();
}

/// Every icon name a node tree references — `Icon` element content/`name`
/// and any element's `icon:` prop — recursing `children` and control-flow
/// branch lists (`else:`, `match` cases).
fn collect_icon_names(node: &gpui_forge_runtime::forge_spec::model::Node, out: &mut Vec<String>) {
    use gpui_forge_runtime::forge_spec::model::{Control, Value};
    let as_name = |v: &Value| match v {
        Value::String(s) | Value::Enum(s) => Some(s.clone()),
        _ => None,
    };
    if node.element.name == "Icon"
        && let Some(name) = node
            .props
            .iter()
            .find(|(k, _)| k == "name")
            .and_then(|(_, v)| as_name(v))
            .or_else(|| node.content.as_ref().and_then(as_name))
    {
        out.push(name);
    }
    if let Some(name) = node
        .props
        .iter()
        .find(|(k, _)| k == "icon")
        .and_then(|(_, v)| as_name(v))
    {
        out.push(name);
    }
    fn walk(nodes: &[gpui_forge_runtime::forge_spec::model::Node], out: &mut Vec<String>) {
        for child in nodes {
            collect_icon_names(child, out);
        }
    }
    walk(&node.children, out);
    match &node.control {
        Some(Control::If { otherwise, .. })
        | Some(Control::For { otherwise, .. })
        | Some(Control::Match { otherwise, .. }) => walk(otherwise, out),
        _ => {}
    }
    if let Some(Control::Match { cases, .. }) = &node.control {
        for case in cases {
            walk(&case.children, out);
        }
    }
}

/// The sidebar's "project" button — toggles `studio.project_dir` between the
/// project root (`studio.project`, set by `open_project`) and the current
/// document's folder (`studio.doc_dir`).
fn files_scope(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let (project, ix) = {
        let state = view.state();
        (
            state["studio"]["project"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            state["studio"]["files_view"].as_u64().unwrap_or(0),
        )
    };
    if project.is_empty() {
        status(view, "no project — open a forge.toml first", cx);
        return;
    }
    // `project` view shows declared membership, `files` browses the whole
    // folder — same root, two listings. `files_view` is the segmented
    // switcher's selected index.
    let mode = if ix == 1 { "files" } else { "project" };
    view.update_state(
        &parse_path("studio.files_mode").unwrap(),
        Json::String(mode.to_owned()),
        cx,
    );
    emit_project_items(view, std::path::Path::new(&project), cx);
}

/// Appends `rel` to `[forge] documents` in the manifest text — creates
/// the array when absent. Members land on the primary app, matching how
/// `forge skeleton` resolves the list.
fn add_document(src: &str, rel: &str) -> String {
    let mut doc = src.parse::<toml_edit::DocumentMut>().unwrap_or_default();
    let mut arr = doc
        .get("forge")
        .and_then(|f| f.get("documents"))
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    arr.push(rel);
    doc["forge"]["documents"] = toml_edit::value(arr);
    doc.to_string()
}

/// `files_add` — the tree's "Add to project" context action. Adds the doc
/// to `[forge] documents` and reloads the project so the hierarchy shows
/// the new member.
fn files_add(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(path) = args.first().map(PathBuf::from) else {
        return;
    };
    let Some(toml) = shared.borrow().project_toml.clone() else {
        status(view, "no project open", cx);
        return;
    };
    if !path.to_string_lossy().ends_with(".forge.yaml") {
        status(view, "only Forge documents join a project", cx);
        return;
    }
    let dir = toml.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let doc_path = canon(&path);
    let Ok(rel) = doc_path.strip_prefix(canon(&dir)) else {
        status(view, "file is outside the project", cx);
        return;
    };
    // Already claimed? `claim` resolution says so — nothing to write.
    let src = std::fs::read_to_string(&toml).unwrap_or_default();
    let (groups, _, _, _, _) = project_groups(&dir, &src);
    if groups
        .iter()
        .flat_map(|g| g.docs.iter())
        .any(|d| *d == doc_path)
    {
        status(view, "already in the project", cx);
        return;
    }
    let rel = rel.to_string_lossy().replace('\\', "/");
    match std::fs::write(&toml, add_document(&src, &rel)) {
        Ok(()) => {
            status(view, &format!("added {rel} to the project"), cx);
            load_project(toml, view, shared.clone(), cx);
        }
        Err(e) => status(view, &format!("cannot write {}: {e}", toml.display()), cx),
    }
}

/// Adds `rel` under `[forge] catalogs` — the `add_document` splice on the
/// `catalogs` key. Creates the array when absent.
fn add_catalog(src: &str, rel: &str) -> String {
    let mut doc = src.parse::<toml_edit::DocumentMut>().unwrap_or_default();
    let mut arr = doc
        .get("forge")
        .and_then(|f| f.get("catalogs"))
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    arr.push(rel);
    doc["forge"]["catalogs"] = toml_edit::value(arr);
    doc.to_string()
}

/// `catalog_add_project(path)` — a discovered catalog's "Add to project"
/// context action. Writes the project-relative path under `[forge]
/// catalogs`, reloads the manifest (pool rebuild + tree refresh) and
/// re-checks the open doc so its diagnostics clear on the spot.
fn catalog_add_project(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(path) = args.first().map(PathBuf::from) else {
        return;
    };
    let Some(toml) = shared.borrow().project_toml.clone() else {
        status(view, "no project open", cx);
        return;
    };
    let dir = toml.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let cat_path = canon(&path);
    let Ok(rel) = cat_path.strip_prefix(canon(&dir)) else {
        status(view, "catalog is outside the project", cx);
        return;
    };
    let rel = rel.to_string_lossy().replace('\\', "/");
    let src = std::fs::read_to_string(&toml).unwrap_or_default();
    match std::fs::write(&toml, add_catalog(&src, &rel)) {
        Ok(()) => {
            status(view, &format!("added {rel} to the project's catalogs"), cx);
            load_project(toml, view, shared.clone(), cx);
            reload(view, shared, cx);
        }
        Err(e) => status(view, &format!("cannot write {}: {e}", toml.display()), cx),
    }
}

/// `catalog_add_doc(path)` — a discovered catalog's "Add to document…"
/// context action. Stashes the catalog path in `studio.catalog_pick` and
/// opens `Dialog#catalog-add` with one row per project document.
fn catalog_add_doc(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(path) = args.first().map(PathBuf::from) else {
        return;
    };
    let Some(toml) = shared.borrow().project_toml.clone() else {
        status(view, "no project open", cx);
        return;
    };
    let dir = toml.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let src = std::fs::read_to_string(&toml).unwrap_or_default();
    let (apps, _, _, _, _) = project_groups(&dir, &src);
    let rows: Vec<Json> = apps
        .iter()
        .flat_map(|a| a.docs.iter())
        .map(|d| {
            json!({
                "name": d.file_name().unwrap_or_default().to_string_lossy(),
                "path": d.display().to_string(),
                "rel": rel_from(&d.parent().map(|p| p.to_path_buf()).unwrap_or_default(), &path),
            })
        })
        .collect();
    if rows.is_empty() {
        status(view, "no project documents to add it to", cx);
        return;
    }
    view.update_state(
        &parse_path("studio.catalog_pick").unwrap(),
        Json::String(path.display().to_string()),
        cx,
    );
    view.update_state(
        &parse_path("studio.catalog_docs").unwrap(),
        Json::Array(rows),
        cx,
    );
    view.update_state(
        &parse_path("studio.catalog_sel").unwrap(),
        Json::from(0),
        cx,
    );
    open_dialog(view, &["catalog-add".to_owned()], shared, cx);
}

/// `catalog_apply()` — the dialog's Add button. Splices `catalogs:` +
/// the relative path into the chosen document, then re-checks the open
/// doc so diagnostics update on the spot.
fn catalog_apply(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let state = view.state();
    let pick = get_path(state, &parse_path("studio.catalog_pick").unwrap())
        .and_then(|j| j.as_str().map(PathBuf::from))
        .unwrap_or_default();
    let sel = get_path(state, &parse_path("studio.catalog_sel").unwrap())
        .and_then(|j| j.as_i64())
        .unwrap_or(0) as usize;
    let doc_path = get_path(state, &parse_path("studio.catalog_docs").unwrap())
        .and_then(|j| j.as_array().cloned())
        .unwrap_or_default()
        .get(sel)
        .and_then(|r| r["path"].as_str().map(PathBuf::from));
    close_dialog(cx);
    let Some(doc_path) = doc_path else {
        return;
    };
    let rel = rel_from(
        &doc_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default(),
        &pick,
    );
    let src = std::fs::read_to_string(&doc_path).unwrap_or_default();
    match yaml::from_str_with_source_map(&src) {
        Ok((mut doc, _)) => {
            if !doc.catalogs.contains(&rel) {
                doc.catalogs.push(rel.clone());
            }
            let out = yaml::to_string_preserving(&doc, &yaml::WriteOptions::default());
            match std::fs::write(&doc_path, out) {
                Ok(()) => {
                    status(view, &format!("added {rel} to {}", doc_path.display()), cx);
                }
                Err(e) => {
                    status(
                        view,
                        &format!("cannot write {}: {e}", doc_path.display()),
                        cx,
                    );
                    return;
                }
            }
        }
        Err(_) => {
            status(view, "document doesn't parse — fix it before adding", cx);
            return;
        }
    }
    // The open file changed on disk — reload it (or, when another file is
    // open, just re-check so the project pool still applies).
    let open = shared.borrow().file.clone();
    if open.as_deref() == Some(doc_path.as_path()) {
        let src = std::fs::read_to_string(&doc_path).unwrap_or_default();
        let name = doc_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| doc_path.display().to_string());
        let dir = doc_path.parent().map(|p| p.to_path_buf());
        load_source(view, &name, &src, dir.as_deref(), shared, false, cx);
    } else {
        reload(view, shared, cx);
    }
    // The doc's `catalogs:` set changed — so did its linked-by row in the
    // Catalogs folder.
    let p = doc_path.canonicalize().unwrap_or_else(|_| doc_path.clone());
    if let Some(m) = mtime_of(&p) {
        shared.borrow_mut().doc_mtimes.insert(p, m);
    }
    if let Some(dir) = shared.borrow().project_dir.clone() {
        emit_project_items(view, &dir, cx);
    }
}

/// File name → the `Editor` component's `language:` — a tree-sitter grammar
/// name. Anything unmapped gets `plaintext` — no highlighting, no guesses.
fn editor_language(name: &str) -> &'static str {
    if name.ends_with(".forge.yaml") {
        return "yaml";
    }
    match name.rsplit('.').next().unwrap_or_default() {
        "rs" => "rust",
        "py" | "pyi" => "python",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "ts" => "typescript",
        "tsx" => "tsx",
        "go" => "go",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => "cpp",
        "cs" => "c-sharp",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "scala" => "scala",
        "dart" => "dart",
        "lua" => "lua",
        "sh" | "bash" | "zsh" => "bash",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "json" | "jsonc" => "json",
        "xml" => "xml",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" | "less" => "scss",
        "sql" => "sql",
        "md" | "markdown" => "markdown",
        "graphql" => "graphql",
        "proto" => "proto",
        "diff" | "patch" => "diff",
        _ => "plaintext",
    }
}

/// Extensions the built-in editors own: `CODE_EXTS` loads into the source
/// editor, `DOC_EXTS` into the Ledger tab. Media (`ASSET_GLOBS`), `forge.toml`,
/// theme `.json` and `.forge.yaml` route before this table is ever read.
const CODE_EXTS: &[&str] = &[
    "rs", "py", "js", "jsx", "ts", "tsx", "mjs", "cjs", "go", "c", "cc", "cpp", "cxx", "h", "hpp",
    "cs", "java", "kt", "kts", "scala", "rb", "php", "swift", "m", "mm", "dart", "lua", "vim",
    "sh", "bash", "zsh", "fish", "ps1", "toml", "yaml", "yml", "jsonc", "xml", "html", "css",
    "scss", "less", "sql", "graphql", "proto", "ini", "cfg", "conf", "env", "lock", "diff",
    "patch",
];
const DOC_EXTS: &[&str] = &["md", "markdown", "txt", "rst", "adoc", "text", "log"];

/// The user's `open_with.<ext>` association from `~/.gpui-forge/settings.toml`
/// — beats every built-in route in `open_path`.
fn open_with_pref(ext: &str) -> Option<String> {
    if ext.is_empty() {
        return None;
    }
    load_prefs()
        .get(format!("open_with.{ext}"))
        .and_then(|j| j.as_str())
        .map(str::to_owned)
}

/// Removes a `key = …` line from `~/.gpui-forge/settings.toml` — the
/// removal half of `write_pref`.
fn remove_pref(key: &str) {
    let Some(f) = prefs_file() else {
        return;
    };
    let mut lines: Vec<String> = std::fs::read_to_string(&f)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    let prefix = format!("{key} =");
    let before = lines.len();
    lines.retain(|l| !l.trim_start().starts_with(&prefix));
    if lines.len() != before {
        std::fs::write(&f, format!("{}\n", lines.join("\n"))).ok();
    }
}

/// The extension→mime lookup `gio mime` needs — `/etc/mime.types` maps
/// suffixes without touching the file's contents, so it works for a type
/// no real file exists for.
#[cfg(all(unix, not(target_os = "macos")))]
fn mime_for_ext(ext: &str) -> Option<String> {
    let text = std::fs::read_to_string("/etc/mime.types").ok()?;
    text.lines().find_map(|l| {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            return None;
        }
        let mut parts = l.split_whitespace();
        let mime = parts.next()?;
        parts.any(|e| e == ext).then(|| mime.to_owned())
    })
}

/// `gio mime <type>`'s registered `*.desktop` ids → `(label, cmd)` rows —
/// the enumeration half of `open_with_candidates`.
#[cfg(all(unix, not(target_os = "macos")))]
fn gio_candidates(mime: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(o) = std::process::Command::new("gio")
        .args(["mime", mime])
        .output()
    {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let id = line.trim();
            if !id.ends_with(".desktop") {
                continue;
            }
            if let Some(file) = desktop_file(id) {
                out.push((
                    id.trim_end_matches(".desktop").to_owned(),
                    format!("gio:{}", file.display()),
                ));
            }
        }
    }
    out
}

/// Writes one `key = "value"` line to `~/.gpui-forge/settings.toml`,
/// replacing any earlier line for the key. `load_prefs` reads it back.
fn write_pref(key: &str, val: &str) {
    let Some(f) = prefs_file() else {
        return;
    };
    let mut lines: Vec<String> = std::fs::read_to_string(&f)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    let prefix = format!("{key} =");
    lines.retain(|l| !l.trim_start().starts_with(&prefix));
    lines.push(format!("{key} = \"{}\"", val.replace('"', "\\\"")));
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p).ok();
    }
    std::fs::write(&f, format!("{}\n", lines.join("\n"))).ok();
}

/// The platform's default handler — `xdg-open`, `open`, `start`.
fn open_default(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let (prog, args) = (
        "cmd",
        vec![
            "/c".to_owned(),
            "start".to_owned(),
            "".to_owned(),
            path.display().to_string(),
        ],
    );
    #[cfg(target_os = "macos")]
    let (prog, args) = ("open", vec![path.display().to_string()]);
    #[cfg(all(unix, not(target_os = "macos")))]
    let (prog, args) = ("xdg-open", vec![path.display().to_string()]);
    std::process::Command::new(prog).args(&args).spawn().ok();
}

/// A `.desktop` id → its file under the usual applications dirs — `gio
/// launch` wants the file, not the id.
#[cfg(all(unix, not(target_os = "macos")))]
fn desktop_file(id: &str) -> Option<PathBuf> {
    let home = home_dir();
    let dirs = [
        "/usr/share/applications".to_owned(),
        "/usr/local/share/applications".to_owned(),
        home.join(".local/share/applications").display().to_string(),
        "/var/lib/flatpak/exports/share/applications".to_owned(),
        "/var/lib/snapd/desktop/applications".to_owned(),
    ];
    dirs.iter()
        .map(|d| std::path::Path::new(d).join(id))
        .find(|p| p.is_file())
}

/// Apps that can open `path` — `(label, cmd)` rows for the open-with
/// dialog. `cmd` is a tagged string: `internal`, `default`, `gio:<file>`,
/// `openas`, `cmd:<text>`. Linux enumerates `gio mime`'s registered
/// applications. Windows offers its own Open With dialog. macOS and
/// everything else get the default plus the custom-command field.
// macOS adds no rows — the platform blocks below own the mutation.
#[allow(unused_mut)]
fn open_with_candidates(path: &std::path::Path) -> Vec<(String, String)> {
    let mut out = vec![
        (
            "Studio — open as text (Ledger tab)".to_owned(),
            "internal:doc".to_owned(),
        ),
        (
            "Studio — open as source code".to_owned(),
            "internal:code".to_owned(),
        ),
        ("System default".to_owned(), "default".to_owned()),
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mime = std::process::Command::new("file")
            .args(["--mime-type", "-b"])
            .arg(path)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|m| !m.is_empty());
        if let Some(mime) = mime {
            out.extend(gio_candidates(&mime));
        }
    }
    #[cfg(target_os = "windows")]
    out.push(("Choose an application…".to_owned(), "openas".to_owned()));
    let _ = path;
    out
}

/// Spawns `cmd` on `path` — the tagged strings `open_with_candidates`
/// produces plus `cmd:<text>` for the dialog's custom field.
fn open_external(cmd: &str, path: &std::path::Path) {
    match cmd {
        "default" => open_default(path),
        "openas" => {
            #[cfg(target_os = "windows")]
            std::process::Command::new("rundll32")
                .args(["shell32.dll,OpenAs_RunDLL", &path.display().to_string()])
                .spawn()
                .ok();
        }
        c if c.starts_with("gio:") => {
            std::process::Command::new("gio")
                .args(["launch", &c[4..], &path.display().to_string()])
                .spawn()
                .ok();
        }
        c if c.starts_with("open -a ") => {
            std::process::Command::new("open")
                .args(["-a", &c[8..], &path.display().to_string()])
                .spawn()
                .ok();
        }
        c => {
            let c = c.strip_prefix("cmd:").unwrap_or(c);
            let mut parts = c.split_whitespace();
            if let Some(prog) = parts.next() {
                std::process::Command::new(prog)
                    .args(parts)
                    .arg(path)
                    .spawn()
                    .ok();
            }
        }
    }
}

/// An extension no built-in or association claims — seed the open-with
/// dialog's rows and state, then show it.
fn open_with_pick(
    view: &mut ForgeView,
    path: &std::path::Path,
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let rows: Vec<Json> = open_with_candidates(path)
        .into_iter()
        .map(|(label, cmd)| json!({"label": label, "cmd": cmd}))
        .collect();
    for (key, val) in [
        (
            "studio.open_with_file",
            Json::String(path.display().to_string()),
        ),
        ("studio.open_with_ext", Json::String(ext)),
        ("studio.open_with_rows", Json::Array(rows)),
        ("studio.open_with_sel", Json::from(0)),
        ("studio.open_with_cmd", Json::String(String::new())),
        ("studio.open_with_remember", Json::Bool(false)),
        ("studio.open_with_mode", Json::String("file".to_owned())),
    ] {
        view.update_state(&parse_path(key).unwrap(), val, cx);
    }
    open_dialog(view, &["open-with".to_owned()], shared, cx);
}

/// `fa_changed` sends "Open With\u{2026}" picks here — the app chooser
/// re-seeded for the row's glob. `studio.fa_row` holds the row id until
/// `open_with_apply` mode `assoc` writes the pick back.
fn fa_browse(view: &mut ForgeView, id: &str, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let glob = fa_rows(view)
        .iter()
        .find(|r| r["id"].as_str() == Some(id))
        .and_then(|r| r["glob"].as_str())
        .unwrap_or_default()
        .to_owned();
    let ext = glob.strip_prefix("*.").unwrap_or_default().to_owned();
    #[allow(unused_mut)] // macOS adds no rows — `mut` only serves the platform blocks.
    let mut rows = vec![
        json!({"label": "Studio — open as source code", "cmd": "source"}),
        json!({"label": "Studio — open as text", "cmd": "doc"}),
        json!({"label": "Studio — image viewer", "cmd": "image"}),
        json!({"label": "System default", "cmd": "default"}),
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(mime) = mime_for_ext(&ext) {
        for (label, cmd) in gio_candidates(&mime) {
            rows.push(json!({"label": label, "cmd": cmd}));
        }
    }
    #[cfg(target_os = "windows")]
    rows.push(json!({"label": "Choose an application…", "cmd": "openas"}));
    for (key, val) in [
        (
            "studio.open_with_file",
            Json::String(format!("(pattern: {glob})")),
        ),
        ("studio.open_with_ext", Json::String(ext)),
        ("studio.open_with_rows", Json::Array(rows)),
        ("studio.open_with_sel", Json::from(0)),
        ("studio.open_with_cmd", Json::String(String::new())),
        ("studio.open_with_remember", Json::Bool(false)),
        ("studio.open_with_mode", Json::String("assoc".to_owned())),
        ("studio.fa_row", Json::String(id.to_owned())),
    ] {
        view.update_state(&parse_path(key).unwrap(), val, cx);
    }
    open_dialog(view, &["open-with".to_owned()], shared, cx);
}

/// `on click: open_with_apply()` — the picked row (or the custom command
/// field) opens the file. "Always use" writes `open_with.<ext>` to
/// `~/.gpui-forge/settings.toml`.
fn open_with_apply(view: &mut ForgeView, shared: SharedState, cx: &mut Context<ForgeView>) {
    let (file, ext, cmd, remember, mode) = {
        let state = view.state();
        let file = state["studio"]["open_with_file"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let ext = state["studio"]["open_with_ext"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let sel = state["studio"]["open_with_sel"].as_u64().unwrap_or(0) as usize;
        let picked = state["studio"]["open_with_rows"]
            .as_array()
            .and_then(|rows| rows.get(sel))
            .and_then(|r| r["cmd"].as_str())
            .unwrap_or("default")
            .to_owned();
        let custom = state["studio"]["open_with_cmd"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let cmd = if custom.is_empty() {
            picked
        } else {
            format!("cmd:{custom}")
        };
        let remember = state["studio"]["open_with_remember"]
            .as_bool()
            .unwrap_or(false);
        let mode = state["studio"]["open_with_mode"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        (file, ext, cmd, remember, mode)
    };
    close_dialog(cx);
    // `assoc` mode comes from a file-association row's "Open With…" pick:
    // the command lands in the row and in the shorthand — no file opens.
    if mode == "assoc" {
        let row_id = {
            let state = view.state();
            state["studio"]["fa_row"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        let cmd = match cmd.as_str() {
            "internal:code" => "source".to_owned(),
            "internal:doc" => "doc".to_owned(),
            "internal:image" => "image".to_owned(),
            c => c.to_owned(),
        };
        let label = fa_cmd_label(&cmd);
        let mut rows = fa_rows(view);
        if let Some(row) = rows
            .iter_mut()
            .find(|r| r["id"].as_str() == Some(row_id.as_str()))
        {
            row["action"] = Json::String(label.clone());
            row["cmd"] = Json::String(cmd.clone());
        }
        // The picked app's label joins the Select's options and the
        // label→token map, so the row shows the name just chosen.
        let mut actions = view.state()["studio"]["fa_actions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !label.is_empty() && !actions.iter().any(|a| a.as_str() == Some(label.as_str())) {
            actions.push(Json::String(label.clone()));
        }
        let mut cmds = view.state()["studio"]["fa_cmds"].clone();
        if !cmds.is_object() {
            cmds = json!({});
        }
        cmds[&label] = Json::String(cmd);
        view.update_state(
            &parse_path("studio.fa_list").unwrap(),
            Json::Array(rows.clone()),
            cx,
        );
        view.update_state(
            &parse_path("studio.fa_actions").unwrap(),
            Json::Array(actions),
            cx,
        );
        view.update_state(&parse_path("studio.fa_cmds").unwrap(), cmds, cx);
        fa_sync(view, &rows, cx);
        save_prefs(view);
        return;
    }
    if file.is_empty() {
        return;
    }
    let path = PathBuf::from(&file);
    let internal = cmd.starts_with("internal");
    if remember && !ext.is_empty() && !internal {
        write_pref(&format!("open_with.{ext}"), &cmd);
    }
    match cmd.as_str() {
        "internal:doc" => doc_open_path(view, &path, true, cx),
        "internal:code" => load_file(path, view, shared, cx),
        _ => open_external(&cmd, &path),
    }
}

/// `on change: grep_project($studio.project_grep)` — finds the query text
/// inside every readable file under the Files root. It rewrites
/// `studio.project_items` into flat `file:line` match rows, so the same
/// `forge.Files` tree lists them. An empty query emits the normal listing
/// back.
fn grep_project(view: &mut ForgeView, query: &str, cx: &mut Context<ForgeView>) {
    let query = query.trim();
    if query.is_empty() {
        let dir = view.state()["studio"]["project_dir"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if !dir.is_empty() {
            emit_project_items(view, std::path::Path::new(&dir), cx);
        }
        return;
    }
    let root = view.state()["studio"]["project_dir"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if root.is_empty() {
        return;
    }
    let needle = query.to_lowercase();
    let mut budget = 600usize;
    let entries = gpui_forge_runtime::render::scan_files(
        std::path::Path::new(&root),
        &[],
        8,
        false,
        &mut budget,
    );
    let mut rows = Vec::new();
    let mut stack = entries;
    while let Some(e) = stack.pop() {
        if rows.len() >= 200 {
            break;
        }
        if e["dir"].as_bool() == Some(true) {
            stack.extend(e["children"].as_array().cloned().unwrap_or_default());
            continue;
        }
        let Some(path) = e["path"].as_str() else {
            continue;
        };
        // Text files only — `read_to_string` fails on binary content, and
        // big files cap at 256 KiB.
        let meta = std::fs::metadata(path).ok();
        if meta.is_none_or(|m| m.len() > 256 * 1024) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let rel = std::path::Path::new(path)
            .strip_prefix(&root)
            .unwrap_or(std::path::Path::new(path))
            .display()
            .to_string();
        for (ix, line) in text.lines().enumerate() {
            if rows.len() >= 200 {
                break;
            }
            if line.to_lowercase().contains(&needle) {
                let snippet: String = line.trim().chars().take(60).collect();
                rows.push(json!({
                    "name": format!("{rel}:{} · {snippet}", ix + 1),
                    "path": path,
                    "dir": false,
                    "children": [],
                    "tip": format!("{rel}:{}", ix + 1),
                }));
            }
        }
    }
    view.update_state(
        &parse_path("studio.project_items").unwrap(),
        Json::Array(rows),
        cx,
    );
}

/// #148. Point the sidebar's `forge.Files` at `dir` and bust its scan cache.
/// Re-roots the tree and bumps `studio.files_nonce`, then emits
/// `studio.project_items` — the project hierarchy at the root, a plain
/// scan elsewhere.
fn refresh_files(view: &mut ForgeView, dir: &std::path::Path, cx: &mut Context<ForgeView>) {
    view.update_state(
        &parse_path("studio.project_dir").unwrap(),
        Json::String(dir.display().to_string()),
        cx,
    );
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string());
    view.update_state(
        &parse_path("studio.project_name").unwrap(),
        Json::String(name),
        cx,
    );
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    view.update_state(
        &parse_path("studio.files_nonce").unwrap(),
        Json::from(nonce),
        cx,
    );
    emit_project_items(view, dir, cx);
}

/// `studio.project_items` drives the `of:` listing — the project
/// hierarchy at the root in `project` mode, a plain filesystem scan
/// everywhere else (`files` mode browses the whole folder).
fn emit_project_items(view: &mut ForgeView, dir: &std::path::Path, cx: &mut Context<ForgeView>) {
    let state = view.state();
    let hidden = state["studio"]["files_hidden"]
        .as_bool()
        .unwrap_or_default();
    let project = state["studio"]["project"].as_str().unwrap_or_default();
    let browse = state["studio"]["files_mode"].as_str().unwrap_or_default() == "files";
    let canon = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let mut items =
        if !browse && !project.is_empty() && canon(dir) == canon(std::path::Path::new(project)) {
            let src = std::fs::read_to_string(dir.join("forge.toml")).unwrap_or_default();
            project_items(dir, &src, hidden)
        } else {
            // Browse mode ships one level — folders get children on
            // expand. Dirs the user already expanded keep their contents
            // across re-emits (a watcher tick, a file open).
            let old = state["studio"]["project_items"].clone();
            let mut budget = 400usize;
            let mut scan = gpui_forge_runtime::render::scan_files(dir, &[], 1, hidden, &mut budget);
            if let Json::Array(old_rows) = &old {
                carry_fetched_dirs(&mut scan, old_rows, hidden);
            }
            scan
        };
    decorate_file_icons(&mut items);
    view.update_state(
        &parse_path("studio.project_items").unwrap(),
        Json::Array(items),
        cx,
    );
}

/// Stamps `icon` on file rows the name or content marks as forge-related —
/// catalog, base, document, project and settings shapes. Recurses through
/// folder `children`. Rows that already carry `icon` keep it.
fn decorate_file_icons(entries: &mut [Json]) {
    for e in entries.iter_mut() {
        if e["dir"].as_bool() == Some(true) {
            if let Some(kids) = e["children"].as_array_mut() {
                decorate_file_icons(kids);
            }
            continue;
        }
        if e.get("icon").is_some() {
            continue;
        }
        let Some(path) = e["path"].as_str() else {
            continue;
        };
        if let Some(icon) = forge_file_icon(std::path::Path::new(path)) {
            e["icon"] = Json::String(icon.to_owned());
        }
    }
}

/// The forge-flavored icon for a file row — name conventions first, then a
/// 4 KiB head sniff for yaml and json signatures.
fn forge_file_icon(path: &std::path::Path) -> Option<&'static str> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    if name == "forge.toml" {
        return Some("package");
    }
    if name.ends_with(".forge.yaml") {
        return Some("app-window");
    }
    if name.ends_with(".catalog.yaml") {
        return Some("library");
    }
    if name.ends_with(".base.yaml") {
        return Some("layers");
    }
    let head = || -> String {
        std::fs::read(path).ok().map_or(String::new(), |b| {
            String::from_utf8_lossy(&b[..b.len().min(4096)]).into_owned()
        })
    };
    if name.ends_with(".yaml") || name.ends_with(".yml") {
        let src = head();
        let has = |key: &str| src.lines().any(|l| l.starts_with(key));
        if has("catalog:") {
            return Some("library");
        }
        if has("base:") && has("id:") {
            return Some("layers");
        }
        if has("forge:") {
            return Some("app-window");
        }
        // An extends-target or shared settings file — forge keys with no
        // document marker.
        if has("extends:") || has("use:") || has("libraries:") || has("catalogs:") {
            return Some("file-cog");
        }
        return None;
    }
    if name.ends_with(".json") && head().contains("\"themes\"") {
        return Some("palette");
    }
    None
}

/// Re-scans every dir the old listing populated and merges it into the
/// fresh one. Expanded folders keep their contents across re-emits
/// instead of snapping back to a lazy stub.
fn carry_fetched_dirs(new_items: &mut [Json], old_items: &[Json], hidden: bool) {
    let mut populated = Vec::new();
    let mut stack: Vec<&Json> = old_items.iter().collect();
    while let Some(e) = stack.pop() {
        if e["dir"].as_bool() != Some(true) {
            continue;
        }
        let kids = e["children"].as_array();
        if let Some(kids) = kids {
            stack.extend(kids.iter());
        }
        if e["lazy"].as_bool() == Some(true) || kids.is_none_or(|k| k.is_empty()) {
            continue;
        }
        if let Some(path) = e["path"].as_str() {
            populated.push(path.to_owned());
        }
    }
    // Parents first — a nested dir's merge lands inside children its
    // parent's scan just delivered.
    populated.sort_by_key(|p| p.len());
    for dir in populated {
        let mut budget = 400usize;
        let mut children = gpui_forge_runtime::render::scan_files(
            std::path::Path::new(&dir),
            &[],
            1,
            hidden,
            &mut budget,
        );
        decorate_file_icons(&mut children);
        merge_lazy_children(new_items, &dir, &children);
    }
}

/// Fills a `lazy` folder's children inside an emitted `scan_files` listing
/// — the `expand` event's host half. Returns true when it finds the row.
fn merge_lazy_children(items: &mut [Json], dir: &str, children: &[Json]) -> bool {
    for e in items.iter_mut() {
        if e["dir"].as_bool() != Some(true) {
            continue;
        }
        if e["path"].as_str() == Some(dir) {
            e["children"] = Json::Array(children.to_vec());
            e["lazy"] = Json::Bool(false);
            return true;
        }
        if let Some(kids) = e["children"].as_array_mut()
            && merge_lazy_children(kids, dir, children)
        {
            return true;
        }
    }
    false
}

/// `on expand:` — the lazy folder's single-level scan, merged into the
/// emitted listing under its `path` row.
fn files_expand(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let Some(raw) = args.first() else {
        return;
    };
    let dir = PathBuf::from(raw.trim_end_matches('/'));
    if !dir.is_dir() {
        return;
    }
    let hidden = view.state()["studio"]["files_hidden"]
        .as_bool()
        .unwrap_or_default();
    let mut budget = 400usize;
    let mut children = gpui_forge_runtime::render::scan_files(&dir, &[], 1, hidden, &mut budget);
    decorate_file_icons(&mut children);
    let mut items = view.state()["studio"]["project_items"].clone();
    if let Json::Array(rows) = &mut items {
        merge_lazy_children(rows, &dir.display().to_string(), &children);
    }
    view.update_state(&parse_path("studio.project_items").unwrap(), items, cx);
}

/// `on change: source_changed()` — re-check the source on every edit and keep the
/// preview showing the last valid document.
fn reload(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
    let src = source(view);
    let current_base = get_path(view.state(), &parse_path("studio.doc_base").unwrap())
        .and_then(Json::as_str)
        .unwrap_or(BASE_ID)
        .to_owned();
    let dir = shared.borrow().dir.clone().unwrap_or_default();
    // The open file governs the check — a `.rs` or `.toml` in the source
    // editor is plain text, not a malformed forge doc. `studio.file` is the
    // shown name, so unsaved forge docs still check.
    let is_forge = view.state()["studio"]["file"]
        .as_str()
        .unwrap_or_default()
        .ends_with(".forge.yaml");
    let (doc, diagnostics) = if is_forge {
        check_doc(&src, &doc_base(&src, &current_base), &dir, shared)
    } else {
        (None, Vec::new())
    };
    view.update_state(
        &parse_path("studio.diagnostics").unwrap(),
        Json::String(problems(&diagnostics)),
        cx,
    );
    view.update_state(
        &parse_path("studio.problem_variant").unwrap(),
        Json::String(problem_variant(&diagnostics)),
        cx,
    );
    view.update_state(
        &parse_path("studio.markers").unwrap(),
        markers(&diagnostics),
        cx,
    );
    view.update_state(
        &parse_path("studio.doc_base").unwrap(),
        Json::String(
            doc.as_ref()
                .and_then(|d| d.base.clone())
                .unwrap_or_else(|| BASE_ID.to_owned()),
        ),
        cx,
    );
    view.update_state(
        &parse_path("status.message").unwrap(),
        Json::String(problem_count(&diagnostics)),
        cx,
    );
    if let Some(doc) = doc {
        let trusted = shared.borrow().doc_trusted;
        view.preview("canvas", cx)
            .update(cx, |p, _| p.set_trusted(trusted));
        view.set_preview_document("canvas", doc, cx);
    }
    host_send_source(view, shared);
}

fn save_document(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    // Ctrl+S follows the visible surface: the Ledger tab writes its markdown
    // page through `doc_save`, everything else the source file.
    if view.state()["studio"]["tab"].as_u64() == Some(7) {
        doc_save(view, cx);
        return;
    }
    let Some(path) = shared.borrow().file.clone() else {
        save_as(shared.clone(), cx);
        return;
    };
    match std::fs::write(&path, source(view)) {
        Ok(()) => {
            view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(false), cx);
            status(view, &format!("saved {}", path.display()), cx);
            // `meta`/`catalogs:`/`include` edits move project tree rows —
            // refresh now, not at the watcher's next tick.
            let p = path.canonicalize().unwrap_or_else(|_| path.clone());
            if let Some(m) = mtime_of(&p) {
                shared.borrow_mut().doc_mtimes.insert(p, m);
            }
            if let Some(dir) = shared.borrow().project_dir.clone() {
                emit_project_items(view, &dir, cx);
            }
        }
        Err(e) => status(view, &format!("cannot save {}: {e}", path.display()), cx),
    }
}

/// `save_project` — the Workbench tab's Apply button: write `studio.toml_source`
/// back to `forge.toml` and re-run `load_project` so document/icons/assets/
/// themes changes apply immediately (the manifest watcher re-detects it too).
/// The Editor tab's form written back into the manifest text — `toml_edit`
/// patches the named keys only, so comments and untouched sections survive.
/// An empty field removes its key. `documents`/`apps` parse one entry per
/// line (`apps` takes `name = doc`, the name optional).
fn patch_manifest(src: &str, studio: &Json) -> String {
    use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};
    let mut doc = src.parse::<DocumentMut>().unwrap_or_default();
    let get = |key: &str| studio[key].as_str().unwrap_or_default().trim().to_owned();
    fn put(doc: &mut DocumentMut, sec: &str, key: &str, v: String) {
        if v.is_empty() {
            if let Some(t) = doc.get_mut(sec).and_then(Item::as_table_mut) {
                t.remove(key);
            }
        } else {
            doc[sec][key] = toml_edit::value(v);
        }
    }
    for key in ["name", "version", "id", "title", "icon", "binary"] {
        put(&mut doc, "package", key, get(&format!("proj_{key}")));
    }
    for key in ["base", "document"] {
        put(&mut doc, "forge", key, get(&format!("proj_{key}")));
    }
    // `watch` is a bool — the Switch's value is authoritative.
    let watch = studio["proj_watch"].as_bool().unwrap_or_default();
    doc["forge"]["watch"] = value(watch);
    // List fields — one relative path per line: `[forge] documents`
    // claims member docs, `[forge] docs` names markdown pages.
    fn put_list(doc: &mut DocumentMut, sec: &str, key: &str, text: String) {
        let items: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if items.is_empty() {
            if let Some(t) = doc.get_mut(sec).and_then(Item::as_table_mut) {
                t.remove(key);
            }
        } else {
            let mut a = Array::new();
            for i in items {
                a.push(i);
            }
            doc[sec][key] = value(a);
        }
    }
    put_list(&mut doc, "forge", "documents", get("proj_documents"));
    put_list(&mut doc, "forge", "docs", get("proj_docs"));
    // `[[apps]]` — one `name = doc` (or bare `doc`) per line.
    let apps: Vec<(String, String)> = get("proj_apps")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            l.split_once('=')
                .map(|(n, d)| (n.trim().to_owned(), d.trim().to_owned()))
                .unwrap_or_else(|| (String::new(), l.to_owned()))
        })
        .collect();
    if apps.is_empty() {
        doc.remove("apps");
    } else {
        let mut aot = ArrayOfTables::new();
        for (name, doc_path) in apps {
            let mut t = Table::new();
            if !name.is_empty() {
                t["name"] = value(name);
            }
            t["document"] = value(doc_path);
            aot.push(t);
        }
        doc["apps"] = Item::ArrayOfTables(aot);
    }
    put(&mut doc, "assets", "dir", get("proj_assets_dir"));
    put(&mut doc, "themes", "dir", get("proj_themes_dir"));
    put(&mut doc, "icons", "set", get("proj_iconset"));
    doc.to_string()
}

fn save_project(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let Some(toml) = shared.borrow().project_toml.clone() else {
        status(view, "no project open", cx);
        return;
    };
    // The Source sub-tab writes its buffer. The Editor sub-tab patches the
    // file on disk from its form fields.
    let mode = get_path(view.state(), &parse_path("studio.project_mode").unwrap())
        .and_then(Json::as_u64)
        .unwrap_or_default();
    let src = if mode == 1 {
        get_path(view.state(), &parse_path("studio.toml_source").unwrap())
            .and_then(|j| j.as_str())
            .unwrap_or_default()
            .to_owned()
    } else {
        let base = std::fs::read_to_string(&toml).unwrap_or_default();
        patch_manifest(&base, &view.state()["studio"])
    };
    match std::fs::write(&toml, &src) {
        Ok(()) => {
            status(view, &format!("saved {}", toml.display()), cx);
            load_project(toml, view, shared.clone(), cx);
        }
        Err(e) => status(view, &format!("cannot save {}: {e}", toml.display()), cx),
    }
}

/// Save with no open file: prompt for a path, then write the source there.
fn save_as(shared: SharedState, cx: &mut Context<ForgeView>) {
    let directory = std::env::current_dir().unwrap_or_default();
    let receiver = cx.prompt_for_new_path(&directory, Some("untitled.forge.yaml"));
    cx.spawn(async move |view, cx| {
        let Ok(Ok(Some(path))) = receiver.await else {
            return;
        };
        view.update(cx, move |view, cx| {
            match std::fs::write(&path, source(view)) {
                Ok(()) => {
                    view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(false), cx);
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    shared.borrow_mut().file = Some(path.clone());
                    let recents = record_recent(&path);
                    refresh_recent_menu(view, &recents, cx);
                    if file_watches(view, &shared) {
                        watch_file(path.clone(), shared.clone(), cx);
                    }
                    view.update_state(&parse_path("studio.file").unwrap(), Json::String(name), cx);
                    status(view, &format!("saved {}", path.display()), cx);
                }
                Err(e) => status(view, &format!("cannot save {}: {e}", path.display()), cx),
            }
        })
        .ok();
    })
    .detach();
}

fn format_document(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let src = source(view);
    let dir = shared.borrow().dir.clone().unwrap_or_default();
    let (doc, _) = check_doc(&src, &doc_base(&src, BASE_ID), &dir, shared);
    match doc {
        Some(doc) => {
            let formatted = yaml::to_string(&doc, &yaml::WriteOptions::default());
            let mut state = view.state().clone();
            set_path(
                &mut state,
                &parse_path("editor.source").unwrap(),
                Json::String(formatted),
            );
            view.set_state(state, cx);
            reload(view, shared, cx);
        }
        None => status(view, "cannot format: the document does not parse", cx),
    }
}

/// Palette click — arms click-to-place: the next preview click inserts the
/// element's snippet under that node. Clicking the palette again cancels.
#[forge_hooks_macros::forge_hook]
fn insert_component(
    view: &mut ForgeView,
    _ctx: &HookCtx,
    args: &[String],
    cx: &mut Context<ForgeView>,
) {
    let Some(tag) = args.first().cloned() else {
        return;
    };
    let placing = get_path(view.state(), &parse_path("studio.placing").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned);
    let preview = view.preview("canvas", cx);
    if placing.as_deref() == Some(tag.as_str()) {
        // Same palette item clicked while armed — cancel place mode.
        view.update_state(&parse_path("studio.placing").unwrap(), Json::Null, cx);
        preview.update(cx, |p, cx| p.set_placing(false, cx));
        host_send(&json!({"cmd":"place","on":false}));
        status(view, "place cancelled", cx);
        return;
    }
    view.update_state(
        &parse_path("studio.placing").unwrap(),
        Json::String(tag.clone()),
        cx,
    );
    preview.update(cx, |p, cx| p.set_placing(true, cx));
    host_send(&json!({"cmd":"place","on":true}));
    status(
        view,
        &format!("placing {tag} — click a container in the preview (palette again to cancel)"),
        cx,
    );
    cx.notify();
}

/// Fires when the preview reports a drop target (`studio.drop_target`) while
/// `studio.placing` holds a palette item armed. It parses the element's snippet into a
/// node and inserts it under the clicked node.
fn place_component(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let state = view.state().clone();
    let Some(tag) = get_path(&state, &parse_path("studio.placing").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned)
    else {
        return;
    };
    let target = args
        .first()
        .map(|t| t.trim_matches(|c| c == '"' || c == '\'').to_owned());
    let node = snippet_node(&tag);
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    let mut placed = None;
    preview.update(cx, |p, cx| {
        let Some(mut doc) = p.document().cloned() else {
            return;
        };
        // Namespaced tag — make sure the `use:` import for the alias exists.
        if let Some(ns) = node.element.namespace.as_ref()
            && !doc.imports.iter().any(|i| &i.alias == ns)
        {
            let library = view
                .libraries
                .iter()
                .find(|l| l.alias() == ns.as_str())
                .and_then(|l| l.catalog().map(|c| c.library.clone()))
                .unwrap_or_else(|| ns.clone());
            doc.imports.push(gpui_forge_runtime::forge_spec::Import {
                alias: ns.clone(),
                library,
                version: None,
                path: None,
            });
        }
        let target = target
            .as_deref()
            .filter(|path| doc.node_at(path).is_some())
            .unwrap_or("0");
        let into = target == "0" || accepts_children(&shared.borrow().catalogs, &doc, target);
        // Container targets take the node inside. Leaf targets take it as
        // the sibling right after.
        let result = if into {
            doc.insert_node(target, node, None).then(|| {
                format!(
                    "{target}.{}",
                    doc.node_at(target).unwrap().children.len() - 1
                )
            })
        } else {
            doc.insert_after(target, node)
        };
        if result.is_some() {
            placed = result;
            p.set_document(doc, cx);
        }
    });
    if let Some(path) = placed {
        view.update_state(
            &parse_path("document.selected").unwrap(),
            Json::String(path.clone()),
            cx,
        );
        echo_selected(view, cx);
        view.update_state(&parse_path("studio.placing").unwrap(), Json::Null, cx);
        view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
        status(view, &format!("placed {tag} at {path}"), cx);
        if let Some(doc) = preview.read(cx).document().cloned() {
            let src = yaml::to_string_preserving(&doc, &yaml::WriteOptions::default());
            view.update_state(&parse_path("editor.source").unwrap(), Json::String(src), cx);
            view.reset_inputs("source");
        }
    }
    cx.notify();
}

/// A palette item dropped on a preview node or outline row —
/// `drop_component('<tag>', '<target-path>')`.
fn drop_component(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(tag) = args
        .first()
        .map(|t| t.trim_matches(|c| c == '"' || c == '\'').to_owned())
    else {
        return;
    };
    let target = args
        .get(1)
        .map(|t| t.trim_matches(|c| c == '"' || c == '\'').to_owned());
    let node = snippet_node(&tag);
    insert_at(view, shared, node, &tag, target, cx);
}

/// A document node dragged onto a preview node or outline row —
/// `move_node('<src-path>', '<target-path>')`.
fn move_node(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(src) = args
        .first()
        .map(|p| p.trim_matches(|c| c == '"' || c == '\'').to_owned())
    else {
        return;
    };
    let Some(target) = args
        .get(1)
        .map(|t| t.trim_matches(|c| c == '"' || c == '\'').to_owned())
    else {
        return;
    };
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    let mut moved = None;
    preview.update(cx, |p, cx| {
        let Some(mut doc) = p.document().cloned() else {
            return;
        };
        // Container targets take the node inside. Leaf targets take it as
        // the sibling right after.
        let into = target == "0" || accepts_children(&shared.borrow().catalogs, &doc, &target);
        let result = if into {
            doc.reparent(&src, &target, None).then(|| {
                format!(
                    "{target}.{}",
                    doc.node_at(&target).unwrap().children.len() - 1
                )
            })
        } else {
            doc.move_after(&src, &target)
        };
        if result.is_some() {
            moved = result;
            p.set_document(doc, cx);
        }
    });
    if let Some(path) = moved {
        view.update_state(
            &parse_path("document.selected").unwrap(),
            Json::String(path.clone()),
            cx,
        );
        echo_selected(view, cx);
        view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
        status(view, &format!("moved {src} under {target}"), cx);
        sync_source(view, &preview, cx);
    } else {
        status(view, &format!("cannot move {src} under {target}"), cx);
    }
    cx.notify();
}

/// Inserts `node` at `target` (or root), records undo, selects the new node,
/// and syncs the source pane. Shared by click-to-place and DnD.
fn insert_at(
    view: &mut ForgeView,
    shared: &SharedState,
    node: Node,
    tag: &str,
    target: Option<String>,
    cx: &mut Context<ForgeView>,
) {
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    let mut placed = None;
    preview.update(cx, |p, cx| {
        let Some(mut doc) = p.document().cloned() else {
            return;
        };
        // Namespaced tag — make sure the `use:` import for the alias exists.
        if let Some(ns) = node.element.namespace.as_ref()
            && !doc.imports.iter().any(|i| &i.alias == ns)
        {
            let library = view
                .libraries
                .iter()
                .find(|l| l.alias() == ns.as_str())
                .and_then(|l| l.catalog().map(|c| c.library.clone()))
                .unwrap_or_else(|| ns.clone());
            doc.imports.push(gpui_forge_runtime::forge_spec::Import {
                alias: ns.clone(),
                library,
                version: None,
                path: None,
            });
        }
        let target = target
            .as_deref()
            .filter(|path| doc.node_at(path).is_some())
            .unwrap_or("0");
        let into = target == "0" || accepts_children(&shared.borrow().catalogs, &doc, target);
        // Container targets take the node inside. Leaf targets take it as
        // the sibling right after.
        let result = if into {
            doc.insert_node(target, node, None).then(|| {
                format!(
                    "{target}.{}",
                    doc.node_at(target).unwrap().children.len() - 1
                )
            })
        } else {
            doc.insert_after(target, node)
        };
        if result.is_some() {
            placed = result;
            p.set_document(doc, cx);
        }
    });
    if let Some(path) = placed {
        view.update_state(
            &parse_path("document.selected").unwrap(),
            Json::String(path.clone()),
            cx,
        );
        echo_selected(view, cx);
        view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
        status(view, &format!("placed {tag} at {path}"), cx);
        sync_source(view, &preview, cx);
    }
    cx.notify();
}

/// True when the node at `path` accepts children per its catalog entry.
fn accepts_children(catalogs: &[Catalog], doc: &Document, path: &str) -> bool {
    doc.node_at(path).is_some_and(|node| {
        catalogs.iter().any(|c| {
            c.element(&node.element.name).is_some_and(|def| {
                !matches!(
                    def.children,
                    gpui_forge_runtime::forge_spec::catalog::Children::None
                )
            })
        })
    })
}

/// Re-writes `editor.source` from the preview document via the preserving writer.
fn sync_source(view: &mut ForgeView, preview: &Entity<ForgeView>, cx: &mut Context<ForgeView>) {
    if let Some(doc) = preview.read(cx).document().cloned() {
        let src = yaml::to_string_preserving(&doc, &yaml::WriteOptions::default());
        view.update_state(&parse_path("editor.source").unwrap(), Json::String(src), cx);
        view.reset_inputs("source");
    }
}

/// Parses a palette `snippet` into a `Node` by wrapping it as a document
/// children item. Falls back to a bare `Element: Name` node.
fn snippet_node(tag: &str) -> Node {
    if let Some(snippet) = snippet(tag) {
        let body: String = snippet
            .lines()
            .map(|line| format!("    {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let src = format!("forge: \"1.0\"\nroot:\n  VStack:\n  children:\n{body}");
        if let Ok(doc) = yaml::from_str(&src)
            && let Some(node) = doc.root.children.into_iter().next()
        {
            return node;
        }
    }
    let (namespace, name) = match tag.split_once('.') {
        Some((ns, n)) => (Some(ns.to_owned()), n.to_owned()),
        None => (None, tag.to_owned()),
    };
    Node {
        element: ElementRef { name, namespace },
        content: Some(Value::String(tag.to_owned())),
        ..Default::default()
    }
}

/// Removes the selected node (`document.selected`) — undoable, root-excluded.
fn remove_component(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let Some(path) = get_path(view.state(), &parse_path("document.selected").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned)
    else {
        status(view, "nothing selected", cx);
        return;
    };
    if path == "0" {
        status(view, "cannot remove the root node", cx);
        return;
    }
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    let mut removed = false;
    preview.update(cx, |p, cx| {
        let Some(mut doc) = p.document().cloned() else {
            return;
        };
        if doc.remove_node(&path).is_some() {
            removed = true;
            p.set_document(doc, cx);
        }
    });
    if !removed {
        status(view, &format!("cannot remove {path}"), cx);
        return;
    }
    // Select the parent so the inspector lands somewhere sensible — for
    // `e`/`c` branch paths the parent is the control node itself.
    let parent = path_steps(&path)
        .and_then(|steps| {
            let parent = &steps[..steps.len().saturating_sub(1)];
            (!parent.is_empty()).then(|| path_string(parent))
        })
        .unwrap_or_else(|| "0".into());
    view.update_state(
        &parse_path("document.selected").unwrap(),
        Json::String(parent),
        cx,
    );
    echo_selected(view, cx);
    view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
    status(view, &format!("removed {path}"), cx);
    if let Some(doc) = preview.read(cx).document().cloned() {
        let src = yaml::to_string_preserving(&doc, &yaml::WriteOptions::default());
        view.update_state(&parse_path("editor.source").unwrap(), Json::String(src), cx);
        view.reset_inputs("source");
    }
    cx.notify();
}

/// Snapshots `(document, source)` before a mutation. Clears the redo stack.
fn record_undo(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let preview = view.preview("canvas", cx);
    let Some(doc) = preview.read(cx).document().cloned() else {
        return;
    };
    let src = source(view);
    let mut shared = shared.borrow_mut();
    shared.undo.push((doc, src));
    if shared.undo.len() > 100 {
        shared.undo.remove(0);
    }
    shared.redo.clear();
}

/// Restores the snapshot at the top of `stack`, pushing the current state onto
/// the opposite stack.
fn restore(
    view: &mut ForgeView,
    shared: &SharedState,
    stack: impl Fn(&mut Shared) -> &mut Vec<(Document, String)>,
    other: impl Fn(&mut Shared) -> &mut Vec<(Document, String)>,
    cx: &mut Context<ForgeView>,
) {
    let Some((doc, src)) = stack(&mut shared.borrow_mut()).pop() else {
        status(view, "nothing to restore", cx);
        return;
    };
    let preview = view.preview("canvas", cx);
    let current = preview.read(cx).document().cloned();
    if let Some(current) = current {
        other(&mut shared.borrow_mut()).push((current, source(view)));
    }
    preview.update(cx, |p, cx| p.set_document(doc, cx));
    view.update_state(&parse_path("editor.source").unwrap(), Json::String(src), cx);
    view.reset_inputs("source");
    view.update_state(&parse_path("studio.dirty").unwrap(), Json::Bool(true), cx);
}

fn undo_action(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    status(view, "undo", cx);
    restore(view, shared, |s| &mut s.undo, |s| &mut s.redo, cx);
}

fn redo_action(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    status(view, "redo", cx);
    restore(view, shared, |s| &mut s.redo, |s| &mut s.undo, cx);
}

#[forge_hooks_macros::forge_hook]
fn copy_snippet(
    view: &mut ForgeView,
    _ctx: &HookCtx,
    args: &[String],
    cx: &mut Context<ForgeView>,
) {
    let Some(name) = args.first() else {
        return;
    };
    let Some(snippet) = snippet(name) else {
        status(view, &format!("no snippet for `{name}`"), cx);
        return;
    };
    cx.write_to_clipboard(ClipboardItem::new_string(snippet.to_owned()));
    status(
        view,
        &format!("copied a `{name}` snippet to the clipboard"),
        cx,
    );
}

/// A node snippet for each palette element.
fn snippet(name: &str) -> Option<&'static str> {
    Some(match name {
        "Button" => "- Button: Label",
        "Input" => "- Input:\n  value: bind $form.field\n  placeholder: Text",
        "Textarea" => "- Textarea:\n  value: bind $form.text\n  rows: 3",
        "Checkbox" => "- Checkbox: Label\n  checked: bind $form.flag",
        "Switch" => "- Switch: Label\n  checked: bind $form.flag",
        "RadioGroup" => {
            "- RadioGroup:\n  selected: bind $form.choice\n  children:\n    - Radio: One\n    - Radio: Two"
        }
        "Select" => "- Select:\n  options: [One, Two]\n  value: bind $form.choice",
        "Tabs" => {
            "- Tabs:\n  children:\n    - Tab: One\n      children:\n        - Text: first panel\n    - Tab: Two\n      children:\n        - Text: second panel"
        }
        "VStack" => "- VStack:\n  children:\n    - Text: Hello",
        "HStack" => "- HStack:\n  children:\n    - Text: Hello",
        "GroupBox" => "- GroupBox: Title\n  variant: Outline\n  children:\n    - Text: Hello",
        "Text" => "- Text: Hello",
        "Label" => "- Label: Title\n  secondary: supporting text",
        "Tag" => "- Tag: Tag\n  variant: Primary",
        "Icon" => "- Icon: star\n  size: Small",
        "Badge" => "- Badge: 3\n  children:\n    - Icon: bell\n    size: Small",
        "Separator" => "- Separator:\n  label: Section",
        "Link" => "- Link: Label\n  href: https://",
        "Empty" => "- Empty: Nothing here\n  description: an empty state",
        "Preview" => "- forge.Preview:\n  placeholder: document goes here",
        _ => return None,
    })
}

fn source(view: &ForgeView) -> String {
    view.state()
        .get("editor")
        .and_then(|e| e.get("source"))
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The check context for an open document: its own `base:` when declared, the
/// compiled base otherwise. This is the rule `forge check` uses — a
/// foreign-base doc checks against its own catalog, not a mismatch. A source
/// that fails to parse keeps `current`, so a mid-edit keystroke does not
/// flicker the base back to the default.
fn doc_base(src: &str, current: &str) -> String {
    match yaml::from_str(src) {
        Ok(doc) => doc.base.unwrap_or_else(|| BASE_ID.to_owned()),
        Err(_) => current.to_owned(),
    }
}

fn status(view: &mut ForgeView, message: &str, cx: &mut Context<ForgeView>) {
    // Status messages are the command feedback trail — the Console dialog
    // and the log file show what a silent status bar would drop.
    studio_log::write(message);
    view.update_state(
        &parse_path("status.message").unwrap(),
        Json::String(message.to_owned()),
        cx,
    );
}

/// Diagnostics formatted for the inspector: one `line:col: message — hint` per line.
fn problems(diagnostics: &[Diagnostic]) -> String {
    if diagnostics.is_empty() {
        return "no problems".into();
    }
    diagnostics
        .iter()
        .map(|d| {
            let sev = match d.severity {
                gpui_forge_runtime::forge_spec::diagnostic::Severity::Info => "info: ",
                _ => "",
            };
            match &d.hint {
                Some(hint) => format!("{}:{}: {sev}{} — {hint}", d.pos.line, d.pos.col, d.message),
                None => format!("{}:{}: {sev}{}", d.pos.line, d.pos.col, d.message),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn problem_count(diagnostics: &[Diagnostic]) -> String {
    match diagnostics.len() {
        0 => "ok".into(),
        1 => "1 problem".into(),
        n => format!("{n} problems"),
    }
}

/// `studio.problem_variant` — the Diagnostics panel renders an `Alert` bound
/// to this: `Error` with any error diagnostic, `Info` when only advisories
/// remain, `Success` clean.
fn problem_variant(diagnostics: &[Diagnostic]) -> String {
    if diagnostics
        .iter()
        .any(|d| d.severity == gpui_forge_runtime::forge_spec::diagnostic::Severity::Error)
    {
        "Error".into()
    } else if diagnostics.is_empty() {
        "Success".into()
    } else {
        "Info".into()
    }
}

/// Diagnostics as a `studio.markers` JSON list — `{line, col, message, hint?}`
/// maps the source `Editor`'s `diagnostics:` prop renders as squiggles (#128).
fn markers(diagnostics: &[Diagnostic]) -> Json {
    check::diagnostics_json(diagnostics)
}

/// `prop_changed(prop)` — an inspector field wrote `document.edits.<prop>`. Push the
/// new value into the preview's document at `document.selected` and re-render.
/// `style_changed('<style-prop>')` — the Inspector's Style tab writes the bound
/// `document.edits.style.<name>` value back into the node's `style` entries.
fn style_changed(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(name) = args.first() else {
        return;
    };
    let state = view.state();
    let Some(path) = get_path(state, &parse_path("document.selected").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned)
    else {
        return;
    };
    let value = get_path(
        state,
        &parse_path(&format!("document.edits.style.{name}")).unwrap(),
    )
    .cloned()
    .unwrap_or(Json::Null);
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    preview.update(cx, |preview, cx| {
        preview.set_node_style(&path, name, &value, cx);
    });
}

/// `refname_changed()` — the inspector's ref field wrote `document.edits.refname`.
/// Assign it on the selected node — `sync_refs` turns it into a `name: &name`
/// block and the preserving writer emits `<<: *name` (or a new ref block).
fn refname_changed(view: &mut ForgeView, shared: &SharedState, cx: &mut Context<ForgeView>) {
    let state = view.state();
    let Some(path) = get_path(state, &parse_path("document.selected").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned)
    else {
        return;
    };
    let value = get_path(state, &parse_path("document.edits.refname").unwrap())
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .trim()
        .to_owned();
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    preview.update(cx, |preview, cx| {
        preview.set_node_refname(&path, (!value.is_empty()).then_some(value), cx);
    });
    if let Some(doc) = preview.read(cx).document().cloned() {
        let src = yaml::to_string_preserving(&doc, &yaml::WriteOptions::default());
        view.update_state(&parse_path("editor.source").unwrap(), Json::String(src), cx);
        view.reset_inputs("source");
    }
}

fn prop_changed(
    view: &mut ForgeView,
    args: &[String],
    shared: &SharedState,
    cx: &mut Context<ForgeView>,
) {
    let Some(prop) = args.first() else {
        return;
    };
    let state = view.state();
    let Some(path) = get_path(state, &parse_path("document.selected").unwrap())
        .and_then(|j| j.as_str())
        .map(str::to_owned)
    else {
        return;
    };
    let value = get_path(
        state,
        &parse_path(&format!("document.edits.{prop}")).unwrap(),
    )
    .cloned()
    .unwrap_or(Json::Null);
    record_undo(view, shared, cx);
    let preview = view.preview("canvas", cx);
    preview.update(cx, |preview, cx| {
        preview.set_node_prop(&path, prop, &value, cx);
    });
    // Keep the source pane in sync with the mutated document — rebuild the editor
    // entity from the bound path so the new text shows.
    if let Some(doc) = preview.read(cx).document().cloned() {
        let src = yaml::to_string_preserving(&doc, &yaml::WriteOptions::default());
        view.update_state(&parse_path("editor.source").unwrap(), Json::String(src), cx);
        view.reset_inputs("source");
    }
}

/// Selection in the `forge.Outline` — the row's `bind selected` write already landed
/// the path in `document.selected`. This just surfaces it in the status bar.
fn select_node(view: &mut ForgeView, _args: &[String], cx: &mut Context<ForgeView>) {
    let path = get_path(view.state(), &parse_path("document.selected").unwrap())
        .and_then(|j| j.as_str())
        .unwrap_or_default()
        .to_owned();
    host_send(&json!({"cmd":"select","path": path}));
    view.update_state(
        &parse_path("status.message").unwrap(),
        Json::String(format!("selected {path}")),
        cx,
    );
    echo_selected(view, cx);
}

/// Shell-side `document.selected` writes must reach the preview's own state —
/// the canvas paints its accent frame off the preview's copy. A structure
/// click otherwise selects in the panel but never highlights on canvas.
fn echo_selected(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let path = parse_path("document.selected").unwrap();
    let value = get_path(view.state(), &path).cloned().unwrap_or(Json::Null);
    let preview = view.preview("canvas", cx);
    preview.update(cx, |p, cx| {
        if get_path(p.state(), &path) != Some(&value) {
            p.update_state(&path, value.clone(), cx);
        }
    });
}

// ============================================================================
// THE CATALOG EDITOR — `*.catalog.yaml` opens as a form. `studio.cat_*`
// state mirrors the manifest. `cat_apply` checks and writes it back.
// ============================================================================

const CAT_TYPES: &[&str] = &[
    "string",
    "number",
    "length",
    "bool",
    "color",
    "icon",
    "enum",
    "map",
    "list<string>",
    "list<number>",
];

const CAT_CHILDREN_OPTS: &[&str] = &["none", "any", "list"];

fn cat_rows(view: &ForgeView, key: &str) -> Vec<Json> {
    view.state()["studio"][key]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn cat_get(view: &ForgeView, key: &str) -> Json {
    view.state()["studio"][key].clone()
}

fn cat_set(view: &mut ForgeView, key: &str, value: Json, cx: &mut Context<ForgeView>) {
    view.update_state(&parse_path(&format!("studio.{key}")).unwrap(), value, cx);
}

/// Prop type → the `type` field's word plus the enum `values` field.
fn cat_prop_fields(ty: &catalog::PropType) -> (String, String) {
    match ty {
        catalog::PropType::Enum(values) => ("enum".to_owned(), values.join(", ")),
        catalog::PropType::List(item) => (format!("list<{item}>"), String::new()),
        other => (other.to_string(), String::new()),
    }
}

/// A `default:` back to its scalar spelling — mirrors `catalog::to_yaml`'s.
fn cat_default_field(value: &Value) -> String {
    match value {
        Value::String(s) | Value::Enum(s) => s.clone(),
        Value::Number { value, unit } => match unit {
            Some(unit) => format!("{value}{}", unit.as_str()),
            None => value.to_string(),
        },
        Value::Bool(b) => b.to_string(),
        Value::Color(c) => c.to_string(),
        Value::List(items) => items
            .iter()
            .map(cat_default_field)
            .collect::<Vec<_>>()
            .join(", "),
        other => format!("{other:?}"),
    }
}

/// Loads `path` into the Rack tab. Returns false when the file does not
/// parse as a catalog manifest — the caller falls back to the text route.
fn catalog_open(view: &mut ForgeView, path: &std::path::Path, cx: &mut Context<ForgeView>) -> bool {
    let Ok(src) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(cat) = catalog::from_yaml(&src) else {
        return false;
    };
    mark_open(view, "catalog", path, cx);
    let elements: Vec<Json> = cat
        .elements
        .iter()
        .enumerate()
        .map(|(i, el)| {
            let (children, child_list) = match &el.children {
                catalog::Children::None => ("none", String::new()),
                catalog::Children::Any => ("any", String::new()),
                catalog::Children::Only(names) => ("list", names.join(", ")),
            };
            json!({
                "id": format!("el-{i}"),
                "name": el.name,
                "summary": el.summary.as_deref().unwrap_or(""),
                "icon": el.icon.as_deref().unwrap_or(""),
                "group": el.group.as_deref().unwrap_or(""),
                "component": el.component.as_deref().unwrap_or(""),
                "content": el.content.as_deref().unwrap_or(""),
                "children": children,
                "child_list": child_list,
                "canvas": el.canvas.as_ref().map(|c| c.element.clone()).unwrap_or_default(),
                "feature": el.feature.as_deref().unwrap_or(""),
                "props": el.props.iter().enumerate().map(|(j, p)| {
                    let (ty, values) = cat_prop_fields(&p.ty);
                    json!({
                        "id": format!("p-{i}-{j}"),
                        "name": p.name,
                        "type": ty,
                        "values": values,
                        "default": p.default.as_ref().map(cat_default_field).unwrap_or_default(),
                        "required": p.required,
                        "bindable": p.bindable,
                        "summary": p.summary.as_deref().unwrap_or(""),
                    })
                }).collect::<Vec<_>>(),
                "events": el.events.iter().enumerate().map(|(j, ev)| json!({
                    "id": format!("e-{i}-{j}"),
                    "name": ev.name,
                    "payload": ev.payload.as_deref().unwrap_or(""),
                    "summary": ev.summary.as_deref().unwrap_or(""),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let bases = cat
        .bases
        .iter()
        .map(|(id, req)| format!("{id}: {req}"))
        .collect::<Vec<_>>()
        .join("\n");
    cat_set(view, "cat_path", path.display().to_string().into(), cx);
    cat_set(view, "cat_dirty", false.into(), cx);
    cat_set(view, "cat_library", cat.library.clone().into(), cx);
    cat_set(view, "cat_name", cat.name.unwrap_or_default().into(), cx);
    cat_set(view, "cat_version", cat.version.into(), cx);
    cat_set(
        view,
        "cat_license",
        cat.license.unwrap_or_default().into(),
        cx,
    );
    cat_set(view, "cat_bases", bases.into(), cx);
    cat_set(view, "cat_seq", Json::from(cat.elements.len()), cx);
    cat_set(
        view,
        "cat_types",
        CAT_TYPES
            .iter()
            .map(|t| Json::from(*t))
            .collect::<Vec<_>>()
            .into(),
        cx,
    );
    cat_set(
        view,
        "cat_children_opts",
        CAT_CHILDREN_OPTS
            .iter()
            .map(|t| Json::from(*t))
            .collect::<Vec<_>>()
            .into(),
        cx,
    );
    cat_set(view, "cat_elements", Json::Array(elements), cx);
    cat_sort(view, cx);
    // `if:`-gated tabs leave no pane slot. Catalog is last — index 8
    // when the Workbench tab is hidden, index 9 when it shows.
    let tab = if cat_get(view, "project")
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        8
    } else {
        9
    };
    view.update_state(&parse_path("studio.tab").unwrap(), Json::from(tab), cx);
    true
}

/// The next row id — `cat_seq` counts every row ever added.
fn cat_next_id(view: &mut ForgeView, prefix: &str, cx: &mut Context<ForgeView>) -> String {
    let seq = cat_get(view, "cat_seq").as_u64().unwrap_or_default() + 1;
    cat_set(view, "cat_seq", Json::from(seq), cx);
    format!("{prefix}-{seq}")
}

/// Sorts `cat_elements` by name — the sidebar stays alphabetical as the
/// user adds and renames rows.
fn cat_sort(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let mut rows = cat_rows(view, "cat_elements");
    rows.sort_by_key(|r| r["name"].as_str().unwrap_or_default().to_lowercase());
    cat_set(view, "cat_elements", Json::Array(rows), cx);
}

fn cat_changed(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    // Field binds write straight into `cat_elements` — a rename relabels
    // the element's nav page on the next render. Mark dirty only.
    cat_sort(view, cx);
    cat_set(view, "cat_dirty", true.into(), cx);
}

fn cat_el_add(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let id = cat_next_id(view, "el", cx);
    let mut rows = cat_rows(view, "cat_elements");
    rows.push(json!({
        "id": id,
        "name": "NewElement",
        "summary": "", "icon": "", "group": "", "component": "", "content": "",
        "children": "none", "child_list": "", "canvas": "", "feature": "",
        "props": [], "events": [],
    }));
    cat_set(view, "cat_elements", Json::Array(rows), cx);
    cat_changed(view, cx);
}

fn cat_el_remove(view: &mut ForgeView, args: &[String], cx: &mut Context<ForgeView>) {
    let Some(id) = args.first() else { return };
    let mut rows = cat_rows(view, "cat_elements");
    rows.retain(|r| r["id"].as_str() != Some(id.as_str()));
    cat_set(view, "cat_elements", Json::Array(rows), cx);
    cat_changed(view, cx);
}

/// Pushes a blank row onto element `el_id`'s `props` or `events` list.
fn cat_row_add(view: &mut ForgeView, kind: &str, args: &[String], cx: &mut Context<ForgeView>) {
    let Some(el_id) = args.first() else { return };
    let row_id = cat_next_id(view, "row", cx);
    let mut rows = cat_rows(view, "cat_elements");
    let Some(el) = rows
        .iter_mut()
        .find(|r| r["id"].as_str() == Some(el_id.as_str()))
    else {
        return;
    };
    let mut list = el[kind].as_array().cloned().unwrap_or_default();
    list.push(if kind == "props" {
        json!({
            "id": row_id, "name": "", "type": "string", "values": "",
            "default": "", "required": false, "bindable": false, "summary": "",
        })
    } else {
        json!({"id": row_id, "name": "", "payload": "", "summary": ""})
    });
    el[kind] = Json::Array(list);
    cat_set(view, "cat_elements", Json::Array(rows), cx);
    cat_changed(view, cx);
}

/// Drops row `row_id` from element `el_id`'s `props` or `events` list.
fn cat_row_remove(view: &mut ForgeView, kind: &str, args: &[String], cx: &mut Context<ForgeView>) {
    let (Some(el_id), Some(row_id)) = (args.first(), args.get(1)) else {
        return;
    };
    let mut rows = cat_rows(view, "cat_elements");
    let Some(el) = rows
        .iter_mut()
        .find(|r| r["id"].as_str() == Some(el_id.as_str()))
    else {
        return;
    };
    let mut list = el[kind].as_array().cloned().unwrap_or_default();
    list.retain(|r| r["id"].as_str() != Some(row_id.as_str()));
    el[kind] = Json::Array(list);
    cat_set(view, "cat_elements", Json::Array(rows), cx);
    cat_changed(view, cx);
}

/// `type`/`values` field pair → `PropType`. `enum` needs values.
fn cat_prop_type(ty: &str, values: &str) -> Result<catalog::PropType, String> {
    use catalog::PropType as T;
    match ty {
        "string" => Ok(T::String),
        "number" => Ok(T::Number),
        "length" => Ok(T::Length),
        "bool" => Ok(T::Bool),
        "color" => Ok(T::Color),
        "icon" => Ok(T::Icon),
        "map" => Ok(T::Map),
        "enum" => {
            let vals: Vec<String> = values
                .split([',', ' ', '\n'])
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .collect();
            if vals.is_empty() {
                Err("`enum` needs values".to_owned())
            } else {
                Ok(T::Enum(vals))
            }
        }
        other => match other
            .strip_prefix("list<")
            .and_then(|t| t.strip_suffix('>'))
        {
            Some(inner) => cat_prop_type(inner, "").map(|t| T::List(Box::new(t))),
            None => Err(format!("unknown prop type `{other}`")),
        },
    }
}

/// Rebuilds the manifest from `studio.cat_*` state.
fn cat_collect(view: &ForgeView) -> Result<Catalog, String> {
    let library = cat_get(view, "cat_library")
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if library.is_empty() {
        return Err("`library` is required".to_owned());
    }
    let bases: Vec<(String, String)> = cat_get(view, "cat_bases")
        .as_str()
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(id, req)| (id.trim().to_owned(), req.trim().to_owned()))
        .filter(|(id, _)| !id.is_empty())
        .collect();
    if bases.is_empty() {
        return Err("`bases` needs at least one `id: requirement` line".to_owned());
    }
    let mut elements = Vec::new();
    for row in cat_rows(view, "cat_elements") {
        let text = |key: &str| -> Option<String> {
            row[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let name = text("name").unwrap_or_default();
        if name.is_empty() {
            return Err("an element needs a name".to_owned());
        }
        let children = match row["children"].as_str().unwrap_or("none") {
            "any" => catalog::Children::Any,
            "list" => catalog::Children::Only(
                row["child_list"]
                    .as_str()
                    .unwrap_or_default()
                    .split([',', ' ', '\n'])
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            _ => catalog::Children::None,
        };
        let canvas = text("canvas").map(|element| catalog::CanvasMap {
            element,
            props: Default::default(),
        });
        let mut props = Vec::new();
        for p in row["props"].as_array().cloned().unwrap_or_default() {
            let field = |key: &str| p[key].as_str().unwrap_or_default().trim().to_owned();
            let ty = cat_prop_type(&field("type"), &field("values"))
                .map_err(|e| format!("{}: {e}", field("name")))?;
            let default_text = field("default");
            let default = if default_text.is_empty() {
                None
            } else {
                match gpui_forge_runtime::forge_spec::value::parse_value(
                    &default_text,
                    gpui_forge_runtime::forge_spec::value::Quoting::Plain,
                ) {
                    Ok(v) => Some(v),
                    Err(e) => return Err(format!("{}: {e}", field("name"))),
                }
            };
            props.push(catalog::PropDef {
                name: field("name"),
                ty,
                default,
                required: p["required"].as_bool().unwrap_or_default(),
                bindable: p["bindable"].as_bool().unwrap_or_default(),
                summary: p["summary"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            });
        }
        let events = row["events"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|e| {
                let field = |key: &str| {
                    e[key]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                };
                catalog::EventDef {
                    name: e["name"].as_str().unwrap_or_default().trim().to_owned(),
                    payload: field("payload"),
                    summary: field("summary"),
                }
            })
            .collect();
        elements.push(catalog::ElementDef {
            name,
            summary: text("summary"),
            component: text("component"),
            content: text("content"),
            icon: text("icon"),
            group: text("group"),
            canvas,
            feature: text("feature"),
            props,
            events,
            children,
        });
    }
    let opt = |key: &str| {
        cat_get(view, key)
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Ok(Catalog {
        library,
        name: opt("cat_name"),
        version: opt("cat_version").unwrap_or_else(|| "0.1.0".to_owned()),
        license: opt("cat_license"),
        bases,
        elements,
    })
}

/// Checks the serialized manifest, then writes it back to `cat_path`.
fn cat_apply_editor(view: &mut ForgeView, cx: &mut Context<ForgeView>) {
    let cat = match cat_collect(view) {
        Ok(cat) => cat,
        Err(e) => {
            status(view, &format!("catalog: {e}"), cx);
            return;
        }
    };
    let out = catalog::to_yaml(&cat);
    if let Err(errs) = catalog::from_yaml(&out) {
        let first = errs
            .0
            .first()
            .map(|d| d.message.clone())
            .unwrap_or_default();
        status(view, &format!("catalog did not validate — {first}"), cx);
        return;
    }
    let path = cat_get(view, "cat_path")
        .as_str()
        .unwrap_or_default()
        .to_owned();
    match std::fs::write(&path, &out) {
        Ok(()) => {
            cat_set(view, "cat_dirty", false.into(), cx);
            status(view, "catalog saved", cx);
        }
        Err(e) => status(view, &format!("catalog: {e}"), cx),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        add_document, base_icon, doc_base, patch_manifest, project_apps, project_groups,
        project_items,
    };
    use gpui_forge_runtime::base::BASE_ID;
    use serde_json::json;

    /// A foreign-base document must check against its own catalog — the
    /// ratatui showcase otherwise reports a bogus base mismatch and loses
    /// real diagnostics.
    #[test]
    fn doc_base_follows_the_document() {
        let ratatui = "forge: \"1.0\"\nbase: ratatui\nroot:\n  Text:\n  text: \"hi\"\n";
        assert_eq!(doc_base(ratatui, BASE_ID), "ratatui");
        let default = "forge: \"1.0\"\nroot:\n  Text:\n  text: \"hi\"\n";
        assert_eq!(doc_base(default, BASE_ID), BASE_ID);
        // Mid-edit garbage keeps the last-known base instead of flickering.
        assert_eq!(doc_base("root:\n  Text: [", "ratatui"), "ratatui");
    }

    /// `forge.document` leads, `[[apps]]` entries follow — the sidebar order
    /// matches `forge skeleton`'s window order. `package.name` names the
    /// primary app. `name` or the file stem names the rest.
    #[test]
    fn project_apps_lists_document_then_apps() {
        let src = "[package]\nname = \"studio\"\n\n[forge]\ndocument = \"app.forge.yaml\"\n\n[[apps]]\nname = \"console\"\ndocument = \"console.forge.yaml\"\n\n[[apps]]\ndocument = \"kiosk.forge.yaml\"\n";
        assert_eq!(
            project_apps(src),
            vec![
                ("studio".to_owned(), "app.forge.yaml".to_owned()),
                ("console".to_owned(), "console.forge.yaml".to_owned()),
                ("kiosk".to_owned(), "kiosk.forge.yaml".to_owned()),
            ]
        );
        // No `forge.document` — the first `[[apps]]` block is the entry.
        let only_apps = "[[apps]]\ndocument = \"a.forge.yaml\"\n";
        assert_eq!(
            project_apps(only_apps),
            vec![("a".to_owned(), "a.forge.yaml".to_owned())]
        );
        assert!(project_apps("[forge]\nbase = \"gpui-kit\"\n").is_empty());
    }

    #[test]
    fn patch_manifest_writes_fields_and_keeps_comments() {
        let src = "# header comment\n\n[package]\nname = \"old\"\n\n[forge]\ndocument = \"a.forge.yaml\"\n\n[[apps]]\ndocument = \"b.forge.yaml\"\n";
        let studio = json!({
            "proj_name": "new-name",
            "proj_version": "1.2.3",
            "proj_id": "", "proj_title": "", "proj_icon": "", "proj_binary": "",
            "proj_base": "ratatui",
            "proj_document": "main.forge.yaml",
            "proj_watch": true,
            "proj_documents": "docs/a.forge.yaml\ndocs/b.forge.yaml",
            "proj_docs": "guide.md\nnotes.md",
            "proj_apps": "console = c.forge.yaml\nk.forge.yaml",
            "proj_assets_dir": "res",
            "proj_themes_dir": "",
            "proj_iconset": "",
        });
        let out = patch_manifest(src, &studio);
        assert!(out.contains("# header comment"));
        assert!(out.contains("name = \"new-name\""));
        assert!(out.contains("version = \"1.2.3\""));
        assert!(out.contains("base = \"ratatui\""));
        assert!(out.contains("document = \"main.forge.yaml\""));
        assert!(out.contains("watch = true"));
        assert!(out.contains("docs/a.forge.yaml") && out.contains("docs/b.forge.yaml"));
        assert!(out.contains("docs = [\"guide.md\", \"notes.md\"]"));
        assert!(out.contains("name = \"console\"") && out.contains("k.forge.yaml"));
        assert!(out.contains("dir = \"res\""));
        // The patch replaces the old `[[apps]]` block — not appends to it.
        assert!(!out.contains("document = \"b.forge.yaml\""));
    }

    #[test]
    fn add_document_appends_and_creates_the_list() {
        // Existing list — the new path appends, old members stay.
        let src = "[forge]\ndocuments = [\"a.forge.yaml\"]\n";
        let out = add_document(src, "docs/b.forge.yaml");
        assert!(out.contains("\"a.forge.yaml\"") && out.contains("\"docs/b.forge.yaml\""));
        // No list at all — the code creates the key under `[forge]`.
        let out = add_document("[forge]\nbase = \"gpui-kit\"\n", "c.forge.yaml");
        assert!(out.contains("documents") && out.contains("\"c.forge.yaml\""));
    }

    /// App glyphs: the base's default unless a spec icon exists —
    /// `meta.icon` on the window doc, `package.icon` for the primary app.
    /// A spec path only wins when the file sits under the project root.
    #[test]
    fn project_groups_resolves_app_icons() {
        let dir = std::env::temp_dir().join(format!("forge-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("main.forge.yaml"),
            "forge: \"1.0\"\nbase: ratatui\nmeta:\n  icon: app.svg\nroot:\n  Text:\n  text: hi\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("console.forge.yaml"),
            "forge: \"1.0\"\nroot:\n  Text:\n  text: c\n",
        )
        .unwrap();
        std::fs::write(dir.join("app.svg"), "<svg/>").unwrap();
        // `meta.icon` (doc-relative) beats the ratatui default.
        let src = "[package]\nname = \"demo\"\n\n[forge]\ndocument = \"main.forge.yaml\"\n\n[[apps]]\ndocument = \"console.forge.yaml\"\n";
        let (apps, _, _, _, _) = project_groups(&dir, src);
        assert_eq!(apps[0].icon, "app.svg");
        // No spec icon — the manifest's `[forge] base` picks the glyph.
        assert_eq!(apps[1].icon, base_icon("gpui-kit"));
        // `package.icon` fills the primary app's gap when `meta.icon` is absent.
        let src = "[package]\nname = \"demo\"\nicon = \"pkg.png\"\n\n[forge]\ndocument = \"console.forge.yaml\"\n";
        std::fs::write(dir.join("pkg.png"), "png").unwrap();
        let (apps, _, _, _, _) = project_groups(&dir, src);
        assert_eq!(apps[0].icon, "pkg.png");
        // A spec icon outside the project can't resolve — base glyph wins.
        let src = "[package]\nname = \"demo\"\nicon = \"../outside.png\"\n\n[forge]\ndocument = \"console.forge.yaml\"\n";
        let (apps, _, _, _, _) = project_groups(&dir, src);
        assert_eq!(apps[0].icon, base_icon("gpui-kit"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_groups_claims_members_and_leaves_strays() {
        let dir = std::env::temp_dir().join(format!("forge-proj-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(
            dir.join("main.forge.yaml"),
            "forge: \"1.0\"\nmeta:\n  title: Main\nroot:\n  Text:\n  text: hi\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("docs/dialog.forge.yaml"),
            "forge: \"1.0\"\nmeta:\n  window: ../main.forge.yaml\nroot:\n  Text:\n  text: d\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("stray.forge.yaml"),
            "forge: \"1.0\"\nroot:\n  Text:\n  text: s\n",
        )
        .unwrap();
        let src = "[package]\nname = \"demo\"\n\n[forge]\ndocument = \"main.forge.yaml\"\n";
        let (apps, unassigned, links, _, _) = project_groups(&dir, src);
        // `project_groups` returns canonical paths — strip the canonical
        // root, since temp_dir() may resolve through a symlink (macOS /var).
        let root = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        let base = |v: &[std::path::PathBuf]| -> Vec<String> {
            v.iter()
                .map(|p| {
                    p.strip_prefix(&root)
                        .unwrap_or(p)
                        .display()
                        .to_string()
                        .replace('\\', "/")
                })
                .collect()
        };
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "demo");
        assert_eq!(
            base(&apps[0].docs),
            vec!["main.forge.yaml", "docs/dialog.forge.yaml"]
        );
        // The stray doc becomes its own app — a doc nothing references
        // is almost always an entry point.
        assert_eq!(apps[1].name, "stray");
        assert_eq!(base(&apps[1].docs), vec!["stray.forge.yaml"]);
        assert_eq!(base(&unassigned), vec!["stray.forge.yaml"]);
        // `links` names each shown doc's declarer — the manifest for the
        // entry, the window target for `meta.window` members, the doc
        // itself for a stray's implicit app.
        let rel = |p: &std::path::Path| {
            p.strip_prefix(&root)
                .unwrap_or(p)
                .display()
                .to_string()
                .replace('\\', "/")
        };
        assert_eq!(
            rel(links
                .get(&dir.join("main.forge.yaml").canonicalize().unwrap())
                .unwrap()),
            "forge.toml"
        );
        assert_eq!(
            rel(links
                .get(&dir.join("docs/dialog.forge.yaml").canonicalize().unwrap())
                .unwrap()),
            "main.forge.yaml"
        );
        assert_eq!(
            rel(links
                .get(&dir.join("stray.forge.yaml").canonicalize().unwrap())
                .unwrap()),
            "stray.forge.yaml"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_items_groups_referenced_and_discovered_catalogs() {
        let dir = std::env::temp_dir().join(format!("forge-cats-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("cats")).unwrap();
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        let cat = |lib: &str| {
            format!("catalog: \"1.0\"\nlibrary: {lib}\nversion: 0.1.0\nbases:\n  gpui-kit: \"*\"\n")
        };
        std::fs::write(dir.join("cats/proj.catalog.yaml"), cat("proj-lib")).unwrap();
        std::fs::write(dir.join("docs/doc.catalog.yaml"), cat("doc-lib")).unwrap();
        std::fs::write(dir.join("cats/spare.catalog.yaml"), cat("spare-lib")).unwrap();
        std::fs::write(
            dir.join("main.forge.yaml"),
            "forge: \"1.0\"\ncatalogs:\n  - docs/doc.catalog.yaml\nroot:\n  Text:\n  text: hi\n",
        )
        .unwrap();
        let src = "[package]\nname = \"demo\"\n\n[forge]\ndocument = \"main.forge.yaml\"\ncatalogs = [\"cats/proj.catalog.yaml\"]\n";
        let items = project_items(&dir, src, false);
        // Project resources nest under the `forge.toml` row now.
        let toml_row = items
            .iter()
            .find(|i| i["name"].as_str() == Some("forge.toml"))
            .expect("forge.toml row");
        let cat_folder = toml_row["children"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"].as_str() == Some("Catalogs"))
            .expect("Catalogs folder");
        let kids = cat_folder["children"].as_array().unwrap();
        let names: Vec<&str> = kids.iter().filter_map(|k| k["name"].as_str()).collect();
        assert!(names.contains(&"proj.catalog.yaml"), "{names:?}");
        assert!(names.contains(&"doc.catalog.yaml"), "{names:?}");
        let discovered = kids
            .iter()
            .find(|k| k["name"].as_str() == Some("Discovered"))
            .expect("Discovered subfolder");
        let found: Vec<&str> = discovered["children"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|k| k["name"].as_str())
            .collect();
        assert_eq!(found, vec!["spare.catalog.yaml"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `wizard_scan` feeds the last step's flags: a top-level
    /// `*.forge.yaml` or `forge.toml` marks an existing project, the
    /// `<name>` file marks a collision, and nested docs fill `found`.
    #[test]
    fn wizard_scan_flags_existing_collision_and_nested_docs() {
        let dir = std::env::temp_dir().join(format!("forge-wiz-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("other.forge.yaml"), "forge: \"1.0\"\n").unwrap();
        std::fs::write(dir.join("my-app.forge.yaml"), "forge: \"1.0\"\n").unwrap();
        std::fs::write(dir.join("sub/deep.forge.yaml"), "forge: \"1.0\"\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let scan = super::wizard_scan(&dir, &["my-app".to_owned()]);
        assert!(scan.non_empty);
        assert!(scan.existing);
        assert!(scan.collision);
        assert_eq!(scan.found.len(), 3);
        // A fresh name in a folder that holds only unrelated docs — no
        // collision, still existing.
        let scan = super::wizard_scan(&dir, &["fresh".to_owned()]);
        assert!(scan.existing);
        assert!(!scan.collision);
        // The manifest alone counts as an existing project too.
        std::fs::write(dir.join("forge.toml"), "[package]\nname = \"x\"\n").unwrap();
        let scan = super::wizard_scan(&dir, &["fresh".to_owned()]);
        assert!(scan.existing);
        let _ = std::fs::remove_dir_all(&dir);
        // An empty folder asks nothing — `wizard_create` writes straight in.
        let dir = std::env::temp_dir().join(format!("forge-wiz-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let scan = super::wizard_scan(&dir, &["app".to_owned()]);
        assert!(!scan.non_empty);
        assert!(!scan.existing);
        assert!(scan.found.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A depth-1 emit marks folders `lazy` with no children — the
    /// `expand` event's host half fills them on demand.
    #[test]
    fn scan_depth_one_marks_dirs_lazy() {
        let dir = std::env::temp_dir().join(format!("forge-lazy-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        std::fs::write(dir.join("sub/inner.txt"), "y").unwrap();
        let mut budget = 400usize;
        let items = gpui_forge_runtime::render::scan_files(&dir, &[], 1, false, &mut budget);
        let sub = items
            .iter()
            .find(|i| i["name"].as_str() == Some("sub"))
            .expect("sub dir");
        assert_eq!(sub["lazy"].as_bool(), Some(true));
        assert_eq!(sub["children"].as_array().unwrap().len(), 0);
        assert_eq!(sub["expanded"].as_bool(), Some(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `merge_lazy_children` fills a folder's stub and clears `lazy`.
    /// `carry_fetched_dirs` re-scans populated folders into a fresh emit
    /// so a re-emit does not wipe expanded contents.
    #[test]
    fn lazy_children_merge_and_carry() {
        let dir = std::env::temp_dir().join(format!("forge-carry-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub/deep")).unwrap();
        std::fs::write(dir.join("sub/inner.txt"), "y").unwrap();
        std::fs::write(dir.join("sub/deep/leaf.txt"), "z").unwrap();
        let mut budget = 400usize;
        let mut listing = gpui_forge_runtime::render::scan_files(&dir, &[], 1, false, &mut budget);
        // The expand handler loads one level of `sub`.
        let sub_path = dir.join("sub").display().to_string();
        let mut kids =
            gpui_forge_runtime::render::scan_files(&dir.join("sub"), &[], 1, false, &mut budget);
        super::decorate_file_icons(&mut kids);
        assert!(super::merge_lazy_children(&mut listing, &sub_path, &kids));
        let sub = listing
            .iter()
            .find(|i| i["name"].as_str() == Some("sub"))
            .unwrap();
        assert_eq!(sub["lazy"].as_bool(), Some(false));
        let names: Vec<&str> = sub["children"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|k| k["name"].as_str())
            .collect();
        assert!(
            names.contains(&"inner.txt") && names.contains(&"deep"),
            "{names:?}"
        );
        // A re-emit ships fresh stubs. Carry restores the populated level.
        let mut fresh = gpui_forge_runtime::render::scan_files(&dir, &[], 1, false, &mut budget);
        super::carry_fetched_dirs(&mut fresh, &listing, false);
        let sub = fresh
            .iter()
            .find(|i| i["name"].as_str() == Some("sub"))
            .unwrap();
        assert_eq!(sub["lazy"].as_bool(), Some(false));
        assert!(
            sub["children"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k["name"].as_str() == Some("inner.txt"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Forge-file icons — name conventions first, then a head sniff
    /// marks a content-detected catalog and a theme-set json.
    #[test]
    fn forge_file_icon_names_and_sniffs() {
        let dir = std::env::temp_dir().join(format!("forge-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = |n: &str| {
            let p = dir.join(n);
            std::fs::write(&p, "x").unwrap();
            p
        };
        assert_eq!(super::forge_file_icon(&name("forge.toml")), Some("package"));
        assert_eq!(
            super::forge_file_icon(&name("app.forge.yaml")),
            Some("app-window")
        );
        assert_eq!(
            super::forge_file_icon(&name("kit.catalog.yaml")),
            Some("library")
        );
        assert_eq!(
            super::forge_file_icon(&name("gpui.base.yaml")),
            Some("layers")
        );
        // No conventional suffix — the head sniff decides.
        let cat = dir.join("manifest.yaml");
        std::fs::write(&cat, "catalog: \"1.0\"\nlibrary: x\n").unwrap();
        assert_eq!(super::forge_file_icon(&cat), Some("library"));
        let settings = dir.join("shared.yaml");
        std::fs::write(&settings, "use: [widgets]\nmeta:\n").unwrap();
        assert_eq!(super::forge_file_icon(&settings), Some("file-cog"));
        let theme = dir.join("tokyo.json");
        std::fs::write(&theme, "{\"name\": \"t\", \"themes\": []}").unwrap();
        assert_eq!(super::forge_file_icon(&theme), Some("palette"));
        // Plain data files keep the extension-table glyph.
        let plain = dir.join("data.yaml");
        std::fs::write(&plain, "items: [1]\n").unwrap();
        assert_eq!(super::forge_file_icon(&plain), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
