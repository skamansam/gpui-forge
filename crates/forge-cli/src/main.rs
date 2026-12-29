//! `forge` — the Forge toolchain.
//!
//! `forge check doc.forge.yaml`  — parse + validate a document
//! `forge build doc.forge.yaml`  — scaffold a native app crate and compile it

use gpui_forge_runtime::check;
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// `meta:<key>` from a parsed document — doc-level app identity.
fn doc_meta<'a>(doc: &'a gpui_forge_runtime::forge_spec::Document, key: &str) -> Option<&'a str> {
    doc.meta
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

/// The app's docs → the runtime Cargo features their elements need (#196).
/// Base-library elements (no namespace) resolve through catalogs that
/// support the app's base — a `feature:` on the element def names the
/// crate. `use:`-imported elements link through `lib_wiring` instead.
/// Returns the features formatted for `APP_TOML`'s feature array.
/// `declared` unions in flags the manifest's `[forge] features` names.
fn widget_features<'a>(
    docs: impl Iterator<Item = &'a gpui_forge_runtime::forge_spec::Document>,
    catalogs: &[gpui_forge_runtime::forge_spec::catalog::Catalog],
    base_id: &str,
    declared: &std::collections::BTreeSet<String>,
) -> String {
    use gpui_forge_runtime::forge_spec::{Control, Node};
    use std::collections::BTreeSet;
    fn walk<'b>(node: &'b Node, names: &mut BTreeSet<&'b str>) {
        if node.element.namespace.is_none()
            && !node.element.is_control_sentinel()
            && !node.element.name.is_empty()
        {
            names.insert(node.element.name.as_str());
        }
        for c in &node.children {
            walk(c, names);
        }
        match &node.control {
            Some(Control::If { otherwise, .. } | Control::For { otherwise, .. }) => {
                for c in otherwise {
                    walk(c, names);
                }
            }
            Some(Control::Match {
                cases, otherwise, ..
            }) => {
                for c in cases.iter().flat_map(|c| &c.children).chain(otherwise) {
                    walk(c, names);
                }
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    for doc in docs {
        walk(&doc.root, &mut names);
        for d in &doc.dialogs {
            walk(d, &mut names);
        }
        for w in &doc.windows {
            if let Some(r) = &w.root {
                walk(r, &mut names);
            }
        }
        for (_, r) in &doc.refs {
            walk(r, &mut names);
        }
    }
    let mut feats = declared.clone();
    for cat in catalogs.iter().filter(|c| c.supports_base(base_id)) {
        for n in &names {
            if let Some(f) = cat.element(n).and_then(|e| e.feature.as_deref()) {
                feats.insert(f.to_string());
            }
        }
    }
    feats.into_iter().map(|f| format!(", \"{f}\"")).collect()
}

/// `[forge] features` flags this app's base declares — `libraries:`
/// `feature:` entries. Flags the base doesn't know get a skip note, so a
/// GUI+TUI project's TUI picks don't error the GUI app.
fn declared_features(
    manifest: &ForgeToml,
    base: &gpui_forge_runtime::forge_spec::base::Base,
) -> std::collections::BTreeSet<String> {
    manifest
        .forge
        .features
        .iter()
        .filter(|f| {
            let known = base.library_features.iter().any(|(_, flag)| flag == *f);
            if !known {
                eprintln!(
                    "forge: base `{}` declares no feature `{f}` — skipped",
                    base.id
                );
            }
            known
        })
        .cloned()
        .collect()
}

/// Canonicalizes `p` where possible — the raw path when it cannot resolve.
fn canon(p: &std::path::Path) -> std::path::PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// Loads `[forge] catalogs` — paths relative to the manifest dir. Each bad
/// entry gets one eprintln and drops out of the pool.
fn project_catalogs(
    m_dir: &std::path::Path,
    manifest: &ForgeToml,
) -> Vec<(
    std::path::PathBuf,
    gpui_forge_runtime::forge_spec::catalog::Catalog,
)> {
    manifest
        .forge
        .catalogs
        .iter()
        .filter_map(|entry| {
            let path = m_dir.join(entry);
            match std::fs::read_to_string(&path) {
                Err(e) => {
                    eprintln!("forge: cannot read catalog {}: {e}", path.display());
                    None
                }
                Ok(src) => match gpui_forge_runtime::forge_spec::catalog::from_yaml(&src) {
                    Ok(cat) => Some((path, cat)),
                    Err(errs) => {
                        let first = errs
                            .0
                            .first()
                            .map(|d| d.message.clone())
                            .unwrap_or_default();
                        eprintln!("forge: invalid catalog {}: {first}", path.display());
                        None
                    }
                },
            }
        })
        .collect()
}

/// `meta:<key>` as a path list — `meta.include` style values, comma- or
/// whitespace-separated.
fn doc_meta_list<'a>(doc: &'a gpui_forge_runtime::forge_spec::Document, key: &str) -> Vec<&'a str> {
    doc_meta(doc, key)
        .map(|v| {
            v.split([',', '\n'])
                .flat_map(str::split_whitespace)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// `forge.toml` — a Forge project manifest.
#[allow(dead_code)]
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct ForgeToml {
    package: Package,
    forge: ForgeSection,
    hooks: Hooks,
    assets: Assets,
    themes: Assets,
    libraries: std::collections::HashMap<String, String>,
    /// `[[apps]]` — the project's applications. Each names a base-window
    /// document. Absent means the single app `[forge] document` describes.
    apps: Vec<AppEntry>,
}

/// One `[[apps]]` entry — an application's base-window document.
#[allow(dead_code)]
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct AppEntry {
    /// Application name — the skeleton's crate dir and `--app` selector.
    /// Defaults to the document's file stem.
    name: String,
    /// Base-window document, relative to the manifest.
    document: String,
}

#[allow(dead_code)]
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Package {
    name: String,
    version: String,
    /// Application/bundle id, e.g. `dev.example.my-app`.
    id: String,
    icon: String,
    title: String,
    /// Package an existing workspace binary instead of a generated app
    /// (e.g. `binary = "forge-studio"` builds `-p forge-studio`).
    binary: String,
}

#[allow(dead_code)]
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct ForgeSection {
    base: String,
    /// Entry document, relative to the manifest.
    document: String,
    /// Explicit document set for `forge skeleton` — relative to the
    /// manifest. Absent or empty builds the entry document alone. The app
    /// never gets documents that weren't listed.
    documents: Vec<String>,
    /// `gpui-forge-runtime` feature flags to enable — the wizard's
    /// feature-marked library picks land here. Each app keeps the flags
    /// its base declares (`libraries: <id>: {feature: …}`) and skips the rest.
    features: Vec<String>,
    /// Project-level catalog manifests — paths relative to the manifest.
    /// Their libraries resolve `use:` ids below doc-level `catalogs:` and
    /// above the bundled set.
    catalogs: Vec<String>,
}

#[allow(dead_code)]
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Hooks {
    /// Path to a Rust crate that registers hook handlers.
    krate: String,
}

#[allow(dead_code)]
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Assets {
    /// Directory of files the app ships — `[assets]` bundles them into the
    /// package. `[themes]` (same shape) names the project's gpui-kit theme
    /// JSONs.
    dir: String,
}

/// Reads `dir/forge.toml` when it exists — nothing more. A project is
/// explicit: the caller names a directory or manifest, and `forge` never
/// climbs parent directories looking for one.
fn load_manifest(dir: &Path) -> Option<(PathBuf, ForgeToml)> {
    let candidate = dir.join("forge.toml");
    if !candidate.exists() {
        return None;
    }
    match std::fs::read_to_string(&candidate)
        .ok()
        .map(|s| toml::from_str::<ForgeToml>(&s))
    {
        Some(Ok(m)) => Some((dir.to_path_buf(), m)),
        Some(Err(e)) => {
            eprintln!("forge: {}: {e}", candidate.display());
            None
        }
        None => None,
    }
}

/// `ForgeView::render_node` recurses on the main thread — generated apps
/// need the same Windows stack reserve the workspace's gpui binaries get.
const APP_BUILD_RS: &str = r#"fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os == "windows" && env == "msvc" {
        println!("cargo:rustc-link-arg=/STACK:67108864");
    } else if os == "windows" && env == "gnu" {
        println!("cargo:rustc-link-arg=-Wl,--stack,67108864");
    }
}
"#;

const APP_MAIN: &str = r#"use gpui_forge_runtime::render::ForgeView;
use gpui_kit::prelude::*;
use gpui_kit::*;

mod themes;
{LIB_USE}

const SRC: &str = include_str!("../app.forge.yaml");

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            for (_, json) in themes::THEMES {
                let _ = gpui_kit::component::theme::ThemeRegistry::global_mut(cx)
                    .load_themes_from_str(json);
            }
            let catalogs = gpui_forge_runtime::check::catalogs();
            let (doc, diagnostics) = gpui_forge_runtime::check::check(
                SRC, "{BASE_ID}", &catalogs);
            for d in &diagnostics {
                eprintln!("app.forge.yaml:{}:{}: {}", d.pos.line, d.pos.col, d.message);
            }
            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            let options = WindowOptions {
                app_id: Some("{APP_ID}".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("{TITLE}".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_owns_titlebar_drag: true,
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |_, cx| {
                use gpui_kit::WindowAppearance;
                use gpui_kit::component::theme::{Theme, ThemeMode};
                Theme::change(
                    match cx.window_appearance() {
                        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
                        _ => ThemeMode::Light,
                    },
                    None,
                    cx,
                );
                let catalogs = catalogs.clone();
                let doc = doc.clone();
                cx.new(move |cx| {
                    let mut view = ForgeView::new(catalogs);
{LIB_REGISTER}
                    if let Some(doc) = doc {
                        view.set_document(doc, cx);
                    }
                    // `forge drive` — FORGE_DRIVE binds the automation
                    // socket. `view.drive` turns on zone recording so `tree`
                    // replies carry bounds.
                    let drive = gpui_forge_runtime::drive::listen(env!("CARGO_PKG_NAME"));
                    if drive.is_some() {
                        view.drive = true;
                    }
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
                                            let reply =
                                                view.drive_request(req.msg, writable, cx);
                                            let _ = req.reply.send(reply);
                                        }
                                    });
                                }
                            }
                        }
                    })
                    .detach();
                    view
                })
            })
            .expect("failed to open window");
        });
}
"#;

/// The guise app's bootstrap: crates.io `gpui` + guise, `Theme::init` for the
/// guise global the components panic without (#96).
const APP_MAIN_GUISE: &str = r#"use gpui_forge_runtime::render::ForgeView;
use gpui::prelude::*;
use gpui::*;

{LIB_USE}

const SRC: &str = include_str!("../app.forge.yaml");

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    Application::new().run(|cx| {
        let catalogs = gpui_forge_runtime::check::catalogs();
        let (doc, diagnostics) = gpui_forge_runtime::check::check(
            SRC, "{BASE_ID}", &catalogs);
        for d in &diagnostics {
            eprintln!("app.forge.yaml:{}:{}: {}", d.pos.line, d.pos.col, d.message);
        }
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let options = WindowOptions {
            app_id: Some("{APP_ID}".into()),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("{TITLE}".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        cx.open_window(options, move |_, cx| {
            guise::theme::Theme::dark().init(cx);
            let catalogs = catalogs.clone();
            let doc = doc.clone();
            cx.new(move |cx| {
                let mut view = ForgeView::new(catalogs);
{LIB_REGISTER}
                if let Some(doc) = doc {
                    view.set_document(doc, cx);
                }
                view
            })
        })
        .expect("failed to open window");
    });
}
"#;

/// The bezel app's bootstrap: `bezel::gpui` (the Zed f16f96 fork) takes a
/// caller-provided platform. Bezel's appearance global does the theming (#94).
const APP_MAIN_BEZEL: &str = r#"use gpui_forge_runtime::render::ForgeView;
use bezel::gpui::prelude::*;
use bezel::gpui::*;

{LIB_USE}

const SRC: &str = include_str!("../app.forge.yaml");

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    Application::with_platform(bezel::gpui_platform::current_platform(false))
        .run(|cx| {
        let catalogs = gpui_forge_runtime::check::catalogs();
        let (doc, diagnostics) = gpui_forge_runtime::check::check(
            SRC, "{BASE_ID}", &catalogs);
        for d in &diagnostics {
            eprintln!("app.forge.yaml:{}:{}: {}", d.pos.line, d.pos.col, d.message);
        }
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let options = WindowOptions {
            app_id: Some("{APP_ID}".into()),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("{TITLE}".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        cx.open_window(options, move |_, cx| {
            bezel::theme::appearance::init(
                bezel::theme::appearance::AppearanceMode::Dark, cx);
            let catalogs = catalogs.clone();
            let doc = doc.clone();
            cx.new(move |cx| {
                let mut view = ForgeView::new(catalogs);
{LIB_REGISTER}
                if let Some(doc) = doc {
                    view.set_document(doc, cx);
                }
                view
            })
        })
        .expect("failed to open window");
    });
}
"#;

/// The `main.rs` template for the document's base — one bootstrap per base
/// family (#100): each links its own GPUI/toolkit stack.
/// The ratatui app's bootstrap: no window — a crossterm event loop draws the
/// document into `ratatui::Frame`s on the alternate screen (#112). Keys and
/// mouse/wheel events reach `view.on_key`/`view.on_mouse` so focus, input and
/// scroll regions work in the generated app.
const APP_MAIN_RATATUI: &str = r#"use ratatui::crossterm::{execute, terminal};
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use gpui_forge_runtime::render::ForgeView;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io::stdout;
use std::time::Duration;

const SRC: &str = include_str!("../app.forge.yaml");

/// A crossterm `KeyEvent` as the name `ForgeView::on_key` expects —
/// `Ctrl-`/`Alt-`/`Shift-`/`Super-` prefixes plus the key name, the same
/// vocabulary `keymap:` and `menus:` bind against. `None` means "no Forge
/// meaning" — release repeats and dead keys drop here.
fn key_name(k: &event::KeyEvent) -> Option<String> {
    if k.code == KeyCode::BackTab {
        // Crossterm reports shift-tab as its own code — no modifiers.
        return Some("BackTab".into());
    }
    let base: String = match k.code {
        KeyCode::Tab => "Tab".into(),
        KeyCode::Enter => "Enter".into(),
        KeyCode::Esc => "Esc".into(),
        KeyCode::Up => "Up".into(),
        KeyCode::Down => "Down".into(),
        KeyCode::Left => "Left".into(),
        KeyCode::Right => "Right".into(),
        KeyCode::PageUp => "PageUp".into(),
        KeyCode::PageDown => "PageDown".into(),
        KeyCode::Home => "Home".into(),
        KeyCode::End => "End".into(),
        KeyCode::Backspace => "Backspace".into(),
        KeyCode::Delete => "Delete".into(),
        KeyCode::Insert => "Insert".into(),
        KeyCode::F(n) => format!("F{n}"),
        KeyCode::Char(c) => c.to_string(),
        _ => return None,
    };
    // Crossterm folds shift into printable chars already — `Shift-` only
    // prefixes named keys, or `Shift-A` would type `Shift-A`.
    let shift = k.modifiers.contains(KeyModifiers::SHIFT)
        && !matches!(k.code, KeyCode::Char(_));
    Some(format!(
        "{}{}{}{}{}",
        if k.modifiers.contains(KeyModifiers::CONTROL) { "Ctrl-" } else { "" },
        if k.modifiers.contains(KeyModifiers::ALT) { "Alt-" } else { "" },
        if shift { "Shift-" } else { "" },
        if k.modifiers.contains(KeyModifiers::SUPER) { "Super-" } else { "" },
        base
    ))
}

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    let catalogs = gpui_forge_runtime::check::catalogs();
    let (doc, diagnostics) = gpui_forge_runtime::check::check(
        SRC, "{BASE_ID}", &catalogs);
    for d in &diagnostics {
        eprintln!("app.forge.yaml:{}:{}: {}", d.pos.line, d.pos.col, d.message);
    }
    let mut view = ForgeView::new(catalogs);
    if let Some(doc) = doc {
        view.set_document(doc);
    }
    let _ = terminal::enable_raw_mode();
    let mut out = stdout();
    // Mouse capture is what turns the wheel and clicks into events — a
    // plain alternate screen never reports them.
    let _ = execute!(out, terminal::EnterAlternateScreen, event::EnableMouseCapture);
    let mut term = Terminal::new(CrosstermBackend::new(out)).expect("terminal");
    // `forge drive` — FORGE_DRIVE binds the automation socket; the loop
    // drains requests and replies on each request's own channel.
    let drive = gpui_forge_runtime::drive::listen(env!("CARGO_PKG_NAME"));
    'outer: loop {
        if let Some(d) = drive.as_ref() {
            while let Ok(req) = d.rx.try_recv() {
                use gpui_forge_runtime::drive::DriveMsg;
                // The host-level arms bypass `drive_request`'s writable
                // check — test `is_write` here or a read-only client quits.
                let reply = if !d.writable && req.msg.is_write() {
                    serde_json::json!({"ok": false, "error": "read-only drive session"})
                } else {
                    match req.msg {
                    // The host owns the Terminal — a TestBackend draw is the
                    // text capture.
                    DriveMsg::Screenshot { .. } => {
                        let size = term.size().unwrap_or_default();
                        let mut shot = Terminal::new(
                            ratatui::backend::TestBackend::new(size.width, size.height),
                        )
                        .expect("shot terminal");
                        let _ = shot.draw(|f| view.render(f));
                        let buf = shot.backend().buffer();
                        let text = (0..buf.area.height)
                            .map(|y| {
                                (0..buf.area.width)
                                    .map(|x| buf[(x, y)].symbol())
                                    .collect::<String>()
                                    .trim_end()
                                    .to_owned()
                            })
                            .collect::<Vec<_>>()
                            .join("\n");
                        serde_json::json!({"ok": true, "cols": buf.area.width, "rows": buf.area.height, "text": text})
                    }
                    DriveMsg::Quit => {
                        let _ = req.reply.send(serde_json::json!({"ok": true}));
                        break 'outer;
                    }
                    msg => view.drive_request(msg, d.writable),
                    }
                };
                let _ = req.reply.send(reply);
            }
        }
        let _ = term.draw(|f| view.render(f));
        if !event::poll(Duration::from_millis(50)).unwrap_or(false) {
            continue;
        }
        match event::read() {
            Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => {
                if let Some(name) = key_name(&k) {
                    // A document `keymap:`/`menus:` binding wins over the
                    // reserved keys — Esc and Ctrl-c quit only unclaimed.
                    if view.claims_key(&name) {
                        view.on_key(&name);
                    } else if name == "Esc" || name == "Ctrl-c" {
                        break;
                    } else {
                        view.on_key(&name);
                    }
                }
            }
            Ok(Event::Mouse(m)) => {
                let kind = match m.kind {
                    MouseEventKind::Down(MouseButton::Left) => "down",
                    MouseEventKind::Up(MouseButton::Left) => "up",
                    MouseEventKind::ScrollUp => "scroll-up",
                    MouseEventKind::ScrollDown => "scroll-down",
                    _ => continue,
                };
                view.on_mouse(kind, m.column, m.row);
            }
            _ => {}
        }
    }
    let _ = execute!(stdout(), event::DisableMouseCapture, terminal::LeaveAlternateScreen);
    let _ = terminal::disable_raw_mode();
}
"#;

/// The iced app's bootstrap: `iced::application` with the view's Elm split —
/// `update` routes `Message`s into the twin, `view` produces its tree (#113).
const APP_MAIN_ICED: &str = r#"use gpui_forge_runtime::render::{ForgeView, Message};
use iced::{Element, Task};

const SRC: &str = include_str!("../app.forge.yaml");

struct App {
    view: ForgeView,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let catalogs = gpui_forge_runtime::check::catalogs();
        let (doc, diagnostics) = gpui_forge_runtime::check::check(
            SRC, "{BASE_ID}", &catalogs);
        for d in &diagnostics {
            eprintln!("app.forge.yaml:{}:{}: {}", d.pos.line, d.pos.col, d.message);
        }
        let mut view = ForgeView::new(catalogs);
        if let Some(doc) = doc {
            view.set_document(doc);
        }
        (Self { view }, Task::none())
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        self.view.update(msg);
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        self.view.view()
    }
}

fn main() -> iced::Result {
    gpui_forge_runtime::ensure_main_stack();
    iced::application("{TITLE}", App::update, App::view)
        .run_with(App::new)
}
"#;

fn app_main(base_id: &str) -> &'static str {
    match base_id {
        "guise" => APP_MAIN_GUISE,
        "bezel" => APP_MAIN_BEZEL,
        "ratatui" => APP_MAIN_RATATUI,
        "iced" => APP_MAIN_ICED,
        _ => APP_MAIN,
    }
}

const APP_TOML: &str = r#"[package]
name = "{NAME}"
version = "0.1.0"
edition = "2024"

[dependencies]
{LIBS}
{LIB_DEPS}
forge-spec = { path = "{ROOT}/crates/forge-spec" }
gpui-forge-runtime = { path = "{ROOT}/crates/gpui-forge-runtime", features = ["{BASE_FEATURE}"{WIDGET_FEATURES}], default-features = false }
{BASE_LIB_DEP}
{BASE_GPUI_DEP}
serde_json = "1"

# A generated app sits inside the gpui-forge checkout but is its own workspace.
[workspace]
"#;

/// `forge skeleton`'s gpui-kit main — same bootstrap as `APP_MAIN` but the
/// document comes from `docs::DOCS` and state seeds from `store::seed()`.
const SKELETON_MAIN: &str = r#"use gpui_forge_runtime::render::ForgeView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::rc::Rc;

mod docs;
mod store;
mod themes;
{LIB_USE}

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            for (_, json) in themes::THEMES {
                let _ = gpui_kit::component::theme::ThemeRegistry::global_mut(cx)
                    .load_themes_from_str(json);
            }
            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            let options = WindowOptions {
                app_id: Some("{APP_ID}".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("{TITLE}".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_owns_titlebar_drag: true,
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |_, cx| {
                use gpui_kit::WindowAppearance;
                use gpui_kit::component::theme::{Theme, ThemeMode};
                Theme::change(
                    match cx.window_appearance() {
                        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
                        _ => ThemeMode::Light,
                    },
                    None,
                    cx,
                );
                cx.new(move |cx| {
                    let mut view = ForgeView::new(gpui_forge_runtime::check::catalogs());
{LIB_REGISTER}
                    // Every `state:` declaration across the docs, seeded.
                    view.set_state(store::seed(), cx);
                    // Doc events (`on foo: bar(...)`) reach this sink —
                    // register real handlers with `view.set_hook(name, ...)`.
                    view.set_sinks(
                        Rc::new(|call, _view, _cx| {
                            eprintln!("unhandled doc call: {call}");
                        }),
                        Rc::new(|_state, _view, _cx| {}),
                    );
                    if let Some(doc) = docs::load(docs::PRIMARY) {
                        view.set_document(doc, cx);
                    }
                    // `forge drive` — FORGE_DRIVE binds the automation
                    // socket. `view.drive` turns on zone recording so `tree`
                    // replies carry bounds.
                    let drive = gpui_forge_runtime::drive::listen(env!("CARGO_PKG_NAME"));
                    if drive.is_some() {
                        view.drive = true;
                    }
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
                                            let reply =
                                                view.drive_request(req.msg, writable, cx);
                                            let _ = req.reply.send(reply);
                                        }
                                    });
                                }
                            }
                        }
                    })
                    .detach();
                    view
                })
            })
            .expect("failed to open window");
        });
}
"#;

/// `forge skeleton`'s `src/docs.rs` — the project's documents, embedded.
const DOCS_RS: &str = r#"//! Generated by `forge skeleton` — the project's documents, embedded.

use gpui_forge_runtime::forge_spec::Document;

/// `(name, source)` — every `*.forge.yaml` the skeleton found, keyed by
/// file stem. `PRIMARY` is the forge.toml `document`.
pub const DOCS: &[(&str, &str)] = &[
{ENTRIES}
];

/// `(file, source)` — catalog manifests the project and its docs declared
/// (`catalogs:` entries, `[forge] catalogs`).
pub const CATALOGS: &[(&str, &str)] = &[
{CATALOG_ROWS}
];

pub const PRIMARY: &str = "{PRIMARY}";

/// The check pool: declared catalogs ahead of the bundled set — they
/// shadow it on duplicate `library` ids.
pub fn catalogs() -> Vec<gpui_forge_runtime::forge_spec::catalog::Catalog> {
    let mut pool: Vec<gpui_forge_runtime::forge_spec::catalog::Catalog> = CATALOGS
        .iter()
        .filter_map(|(_, s)| gpui_forge_runtime::forge_spec::catalog::from_yaml(s).ok())
        .collect();
    pool.extend(gpui_forge_runtime::check::catalogs());
    pool
}

/// Parse + validate a document by `DOCS` name. Diagnostics print to
/// stderr; the model comes back ready for `view.set_document`.
pub fn load(name: &str) -> Option<Document> {
    let (_, src) = DOCS.iter().find(|(n, _)| *n == name)?;
    // `catalogs:` paths in the embedded docs point into the original
    // project tree. The resolver answers them from `CATALOGS` by file
    // name — the skeleton copies each declared catalog alongside `docs/`.
    let (doc, diagnostics) = gpui_forge_runtime::check::check_dir(
        src,
        gpui_forge_runtime::base::BASE_ID,
        &catalogs(),
        std::path::Path::new(""),
        |p| {
            let want = p.file_name().unwrap_or_default();
            CATALOGS
                .iter()
                .find(|(n, _)| std::path::Path::new(n).file_name() == Some(want))
                .map(|(_, s)| (*s).to_string())
                .ok_or_else(|| format!("catalog `{}` was not embedded", p.display()))
        },
    );
    for d in &diagnostics {
        eprintln!("{name}.forge.yaml:{}:{}: {}", d.pos.line, d.pos.col, d.message);
    }
    doc
}
"#;

/// `forge skeleton`'s `src/store.rs` — the merged `state:` store.
const STORE_RS: &str = r#"//! Generated by `forge skeleton` — the merged `state:` store.

use serde_json::{json, Value};

/// `(doc, path, declared-type)` for every `state:` entry across the docs.
/// `forge check` validates `bind $path` and `$path` references against
/// these names — a lookup table for app code, not all entries need use.
#[allow(dead_code)]
pub const VARS: &[(&str, &str, &str)] = &[
{VARS}
];

/// Initial app state — recognized type names seed type defaults
/// (`string`→"", `bool`→false, `number`→0, `list`→[], `object`→{});
/// anything else stays a literal value. First doc wins a colliding path.
pub fn seed() -> Value {
    json!({SEED})
}
"#;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        usage();
        std::process::exit(2);
    };
    let rest: Vec<String> = args.collect();
    let code = match cmd.as_str() {
        "new" => new_cmd(&rest),
        "package" => package_cmd(&rest),
        "hooks" => hooks_cmd(&rest),
        "license" => license_cmd(&rest),
        "bases" => bases_cmd(),
        "migrate" => migrate_cmd(&rest),
        "check" | "validate" => check_cmd(&rest),
        "schema" => schema_cmd(&rest),
        "convert" => convert_cmd(&rest),
        "fmt" => fmt_cmd(&rest),
        "build" => build_cmd(&rest),
        "skeleton" => skeleton_cmd(&rest),
        "preview" => preview_cmd(&rest),
        "drive" => drive_cmd(&rest),
        "studio" | "run" => {
            // `forge studio` — launch Forge Studio (the editor app).
            let status = Command::new("cargo")
                .args(["run", "-p", "forge-studio"])
                .args(&rest)
                .status();
            status.ok().and_then(|s| s.code()).unwrap_or(1)
        }
        _ => {
            usage();
            2
        }
    };
    std::process::exit(code);
}

fn usage() {
    eprintln!("usage:");
    eprintln!("  forge studio                          launch Forge Studio");
    eprintln!("  forge run                             alias for `forge studio`");
    eprintln!("  forge new <name> [--base <id>]        scaffold a project (forge.toml + doc)");
    eprintln!("  forge bases                           registered widget-set bases (JSON)");
    eprintln!("  forge check|validate <doc.forge.yaml>   parse + validate");
    eprintln!("  forge migrate --base <id> <doc>       re-target a document to another base");
    eprintln!("  forge build <doc.forge.yaml> [opts]     compile a native app");
    eprintln!("      -o <path>       output binary path (default: ./<name>)");
    eprintln!("      --release       release profile (default: dev)");
    eprintln!("      --codegen       compile the document to Rust, not embedded YAML");
    eprintln!("      --dir <path>    scaffold dir (default: <doc>/.forge-build/<name>)");
    eprintln!("      --app <name>    build the named `[[apps]]` application's window doc");
    eprintln!(
        "  forge skeleton [--dir <path>] [--app <name>] [--force]  keep app crates — one per application"
    );
    eprintln!("  forge fmt <doc.forge.yaml>              canonical reformat (stdout or -w)");
    eprintln!("  forge convert <file>                  between .forge.yaml and JSON");
    eprintln!("      --from yaml|json  input format (else detected by extension/content)");
    eprintln!("      --to yaml|json    output format (default: the other one)");
    eprintln!("      -o <path>         output file (default: stdout; `-` reads stdin)");
    eprintln!("  forge schema                          JSON Schema for the document model (JSON)");
    eprintln!("  forge schema --yaml [--base <id>]     JSON Schema for .forge.yaml — base-aware");
    eprintln!("  forge hooks <doc>                     hook manifest (JSON) the doc requires");
    eprintln!(
        "  forge license <doc>                   license report for base + imported libraries"
    );
    eprintln!("  forge package                         build --release + bundle for this OS");
    eprintln!("  forge preview <doc.forge.yaml>        build + launch the app");
    eprintln!("  forge drive <cmd> [args]              drive a FORGE_DRIVE-enabled app");
    eprintln!("      list | ping | tree | query <path> | set <path> <json>");
    eprintln!("      key <name> | fire <id> <event> | call <name> [args…]");
    eprintln!("      open-window [name] | screenshot [path] | quit");
    eprintln!("      --pid <n> | --app <name>   pick a target when several run");
}

/// The gpui-forge workspace root — this crate sits at `<root>/crates/forge-cli`.
/// `GPUI_FORGE_ROOT` overrides the compile-time path. Installed builds need
/// it since their manifest dir points at the CI checkout that built them.
fn workspace_root() -> PathBuf {
    if let Ok(dir) = std::env::var("GPUI_FORGE_ROOT") {
        return PathBuf::from(dir);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

/// True when `root` is a live checkout, not a dead CI path baked into an
/// installed binary. Scaffolded apps path-dep on `crates/`, so commands
/// that generate code must refuse instead of emitting a broken project.
fn workspace_ok(root: &Path) -> bool {
    root.join("crates/forge-cli/Cargo.toml").is_file()
}

/// `workspace_root` plus the installed-build guard — call sites that write
/// path deps bail with an actionable message rather than scaffold a crate
/// that can never compile.
fn live_workspace_root() -> Option<PathBuf> {
    let root = workspace_root()
        .canonicalize()
        .unwrap_or_else(|_| workspace_root());
    if workspace_ok(&root) {
        Some(root)
    } else {
        eprintln!("forge: no gpui-forge checkout found — set GPUI_FORGE_ROOT to a clone");
        None
    }
}

/// `forge schema` — JSON Schema emission. Bare `forge schema` prints the
/// document-*model* schema (the `.forge.json` form). `--yaml` prints the
/// `.forge.yaml` surface-syntax schema generated from the catalogs, scoped
/// to one base with `--base <id>` or generic without.
fn schema_cmd(rest: &[String]) -> i32 {
    if !rest.iter().any(|a| a == "--yaml") {
        print!("{}", gpui_forge_runtime::forge_spec::json::schema());
        return 0;
    }
    let bases = gpui_forge_runtime::check::bases();
    let base = opt_value(rest, "--base").map(|id| match bases.iter().find(|b| b.id == id) {
        Some(b) => b.clone(),
        None => {
            eprintln!(
                "forge: unknown base `{id}` — registered: {}",
                bases
                    .iter()
                    .map(|b| b.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            std::process::exit(2);
        }
    });
    let schema = gpui_forge_runtime::forge_spec::yaml_schema::document_schema(
        base.as_ref(),
        &bases,
        &gpui_forge_runtime::check::catalogs(),
    );
    print!(
        "{}",
        gpui_forge_runtime::forge_spec::yaml_schema::to_json(&schema)
    );
    0
}

/// The document or project argument — the first existing non-flag path that
/// is not a flag's own value (`--dir`, `-o`, `--app`, `--base`, `--from`,
/// `--to` each consume the next argument).
fn doc_path(rest: &[String]) -> Option<PathBuf> {
    const VALUE_FLAGS: &[&str] = &["--dir", "-o", "--app", "--base", "--from", "--to"];
    let mut i = 0;
    while i < rest.len() {
        let arg = &rest[i];
        if arg.starts_with('-') {
            i += if VALUE_FLAGS.contains(&arg.as_str()) {
                2
            } else {
                1
            };
            continue;
        }
        let path = PathBuf::from(arg);
        if path.exists() {
            return Some(path);
        }
        i += 1;
    }
    None
}

fn opt_value<'a>(rest: &'a [String], flag: &str) -> Option<&'a str> {
    rest.iter()
        .position(|a| a == flag)
        .and_then(|i| rest.get(i + 1))
        .map(String::as_str)
}

/// Scaffold a project: forge.toml + app.forge.yaml in ./<name>.
fn new_cmd(rest: &[String]) -> i32 {
    let Some(name) = rest.iter().find(|a| !a.starts_with('-')).cloned() else {
        usage();
        return 2;
    };
    // `--base <id>` picks the component system — validated against the
    // shipped registry (#91/#98).
    let base = rest
        .windows(2)
        .find(|w| w[0] == "--base")
        .map(|w| w[1].clone())
        .unwrap_or_else(|| "gpui-kit".into());
    let known = gpui_forge_runtime::check::bases();
    if !known.iter().any(|b| b.id == base) {
        eprintln!(
            "forge: unknown base `{base}` — registered: {}",
            known
                .iter()
                .map(|b| b.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 1;
    }
    let dir = PathBuf::from(&name);
    if dir.exists() {
        eprintln!("forge: {} already exists", dir.display());
        return 1;
    }
    let _ = std::fs::create_dir_all(&dir);
    write(
        &dir.join("forge.toml"),
        &format!(
            r#"[package]
name = "{name}"
version = "0.1.0"
id = "dev.forge.{name}"

[forge]
base = "{base}"
document = "app.forge.yaml"
# Multi-doc apps list every document explicitly — `forge skeleton` builds
# exactly this set (the entry `document` is always included):
# documents = ["app.forge.yaml", "docs/settings.forge.yaml"]

# Several applications in one project — each names its base-window doc.
# `forge skeleton` emits one crate per app. A document can also declare
# membership with `meta.window: <entry doc>` and pull siblings in with
# `meta.include: "<docs>"`.
# [[apps]]
# name = "main"
# document = "app.forge.yaml"
# [[apps]]
# document = "console.forge.yaml"

# [assets]
# dir = "assets"

# [themes]
# Project theme JSONs merge into the shipped catalog — same-named files win.
# dir = "themes"

# [libraries]
# ely-core = "^0.2"
"#
        ),
    );
    let year = {
        // Days since epoch → civil year (Howard Hinnant's algorithm).
        let days = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 86_400)
            .unwrap_or(0) as i64;
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let month = mp + if mp < 10 { 3 } else { -9 };
        era * 400 + yoe + i64::from(month <= 2)
    };
    write(
        &dir.join("app.forge.yaml"),
        &format!(
            r#"$schema: {}
forge: "1.0"
base: {base}

meta:
  title: {name}

root:
  VStack:
  style:
    padding: 16px
    gap: 8px
  children:
    - Text: Hello, Forge!
    - Button: About {name}
      on click: open_dialog("about")

# The app's About window — update the copyright line, and the icon
# attribution when `[icons] set` or a vendored `assets/icons/<set>/` adds
# another iconset (iconify licenses mostly require it).
Dialog#about:
  title: About {name}
  style:
    padding: 24px
    gap: 8px
    radius: 8px
    background: $theme.background
  children:
    - VStack:
      style:
        gap: 4px
      children:
        - Text: "{name}"
          style: {{size: xl, weight: semibold}}
        - Text: "Version 0.1.0"
          style: {{size: sm, color: $theme.muted_foreground}}
        - Text: "© {year} {name} contributors"
          style: {{size: sm, color: $theme.muted_foreground}}
        - Separator:
        - Text: "Icons"
          style: {{size: sm, weight: semibold}}
        - Text: "Lucide Icons — ISC License — https://lucide.dev"
          style: {{size: xs, color: $theme.muted_foreground}}
"#,
            gpui_forge_runtime::forge_spec::yaml_schema::schema_url(&base)
        ),
    );
    println!(
        "forge: created {} — `forge build` inside it compiles a native app",
        dir.display()
    );
    0
}

fn check_cmd(rest: &[String]) -> i32 {
    let Some(path) = doc_path(rest) else {
        usage();
        return 2;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("forge: cannot read {}: {e}", path.display());
            return 1;
        }
    };
    // A forge.toml in the cwd adds its `[forge] catalogs` to the pool —
    // project context is explicit, never climbed for. The document's own
    // `catalogs:` still resolves first inside `check_dir` (#216).
    let mut catalogs: Vec<gpui_forge_runtime::forge_spec::catalog::Catalog> =
        load_manifest(&std::env::current_dir().unwrap_or_default())
            .map(|(m_dir, manifest)| {
                project_catalogs(&m_dir, &manifest)
                    .into_iter()
                    .map(|(_, c)| c)
                    .collect()
            })
            .unwrap_or_default();
    catalogs.extend(gpui_forge_runtime::check::catalogs());
    // The document's own `base:` is the validation context (the compiled
    // base when undeclared), so foreign-base documents are still checkable.
    let base = gpui_forge_runtime::forge_spec::yaml::from_str(&src)
        .ok()
        .and_then(|d| d.base)
        .unwrap_or_else(|| gpui_forge_runtime::base::BASE_ID.to_string());
    // Doc-level `catalogs:` paths resolve against the document's directory.
    let dir = path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let (doc, diagnostics) =
        gpui_forge_runtime::check::check_dir(&src, &base, &catalogs, &dir, |p| {
            std::fs::read_to_string(p).map_err(|e| e.to_string())
        });
    let name = path.display();
    for d in &diagnostics {
        let sev = match d.severity {
            gpui_forge_runtime::forge_spec::diagnostic::Severity::Info => "info: ",
            _ => "",
        };
        eprintln!("{name}:{}:{}: {sev}{}", d.pos.line, d.pos.col, d.message);
    }
    if doc.is_none() {
        eprintln!("forge: {name}: not a valid Forge document");
        return 1;
    }
    // Info diagnostics print but do not fail validation — they are
    // advisory (docs/design/extends.md).
    let has_error = diagnostics
        .iter()
        .any(|d| d.severity == gpui_forge_runtime::forge_spec::diagnostic::Severity::Error);
    if diagnostics.is_empty() {
        println!("{name}: ok");
    }
    if has_error { 1 } else { 0 }
}

/// `forge hooks <doc>` — the hook manifest: every `on <event>` binding in the
/// document, grouped by handler name with its events and argument shapes.
/// Emitted as JSON so a hooks crate knows what to implement.
fn hooks_cmd(rest: &[String]) -> i32 {
    let Some(path) = doc_path(rest) else {
        usage();
        return 2;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("forge: cannot read {}: {e}", path.display());
            return 1;
        }
    };
    let catalogs = gpui_forge_runtime::check::catalogs();
    let dir = path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf();
    let (doc, _) = gpui_forge_runtime::check::check_dir(
        &src,
        gpui_forge_runtime::base::BASE_ID,
        &catalogs,
        &dir,
        |p| std::fs::read_to_string(p).map_err(|e| e.to_string()),
    );
    let Some(doc) = doc else {
        eprintln!("forge: {} does not parse", path.display());
        return 1;
    };
    use gpui_forge_runtime::forge_spec::Node;
    // handler -> sorted (event -> count). Keep signature args of last use.
    let mut map: std::collections::BTreeMap<String, (Vec<String>, Vec<String>)> =
        std::collections::BTreeMap::new();
    fn walk(n: &Node, map: &mut std::collections::BTreeMap<String, (Vec<String>, Vec<String>)>) {
        for e in &n.events {
            let entry = map.entry(e.handler.name.clone()).or_default();
            if !entry.0.contains(&e.event) {
                entry.0.push(e.event.clone());
            }
            entry.1 = e.handler.args.iter().map(|v| format!("{v:?}")).collect();
        }
        for c in &n.children {
            walk(c, map);
        }
    }
    for d in &doc.dialogs {
        walk(d, &mut map);
    }
    walk(&doc.root, &mut map);
    let hooks: Vec<serde_json::Value> = map
        .into_iter()
        .map(|(name, (mut events, args))| {
            events.sort();
            serde_json::json!({ "name": name, "events": events, "args": args })
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "document": path.display().to_string(),
            "hooks": hooks,
        }))
        .unwrap_or_default()
    );
    0
}

/// `forge license <doc>` — the license report: every library the document
/// links (base + `use:` imports) with its declared license, flagging copyleft
/// licenses that the app's packaging must account for (#82).
fn license_cmd(rest: &[String]) -> i32 {
    let Some(path) = doc_path(rest) else {
        usage();
        return 2;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("forge: cannot read {}: {e}", path.display());
            return 1;
        }
    };
    let catalogs = gpui_forge_runtime::check::catalogs();
    let dir = path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf();
    let (doc, _) = gpui_forge_runtime::check::check_dir(
        &src,
        gpui_forge_runtime::base::BASE_ID,
        &catalogs,
        &dir,
        |p| std::fs::read_to_string(p).map_err(|e| e.to_string()),
    );
    let Some(doc) = doc else {
        eprintln!("forge: {} does not parse", path.display());
        return 1;
    };
    // `extends:` merges parent `use:`/`catalogs:` — license lookups need
    // the effective pool, not the declared-only one.
    let doc = gpui_forge_runtime::check::resolve_doc(&doc, &dir, |p| {
        std::fs::read_to_string(p).map_err(|e| e.to_string())
    });
    let mut pool =
        gpui_forge_runtime::check::doc_pool(&doc, &dir, |p| std::fs::read_to_string(p).ok());
    pool.extend(catalogs);
    let find = |id: &str| pool.iter().find(|c| c.library == id);
    let mut libs: Vec<serde_json::Value> = Vec::new();
    let mut warnings = 0;
    let mut push = |id: String, role: &str| {
        let (license, name) = find(&id)
            .map(|c| {
                (
                    c.license.clone(),
                    c.name.clone().unwrap_or_else(|| id.clone()),
                )
            })
            .unwrap_or((None, id.clone()));
        let copyleft = license.as_deref().is_some_and(|l| {
            let l = l.to_uppercase();
            l.contains("GPL") || l.contains("AGPL")
        });
        if copyleft {
            warnings += 1;
        }
        libs.push(serde_json::json!({
            "library": id, "name": name, "role": role,
            "license": license, "copyleft": copyleft,
        }));
    };
    push(
        doc.base.clone().unwrap_or_else(|| "gpui-kit".into()),
        "base",
    );
    for i in &doc.imports {
        if !i.library.is_empty() {
            push(i.library.clone(), "import");
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "document": path.display().to_string(),
            "libraries": libs,
            "copyleft_warnings": warnings,
        }))
        .unwrap_or_default()
    );
    if warnings > 0 {
        eprintln!("forge: {warnings} copyleft license(s) — packaging must keep these opt-in");
    }
    0
}

/// `forge bases` — the registered component-system bases (id, GPUI pin,
/// platforms, theme system) a document's `base:` can target.
fn bases_cmd() -> i32 {
    let out: Vec<serde_json::Value> = gpui_forge_runtime::check::bases()
        .iter()
        .map(|b| {
            serde_json::json!({
                "id": b.id, "name": b.name,
                "gpui": format!("{} {}", b.gpui_crate, b.gpui_version),
                "library": format!("{} {}", b.library_crate, b.library_version),
                "toolchain": b.toolchain, "platforms": b.platforms,
                "wasm": b.wasm, "theme": b.theme, "catalog": b.catalog,
                "license": b.license, "libraries": b.libraries,
            })
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    0
}

/// `forge migrate --base <id> <doc>` — point a document at another base. It rewrites
/// `base:` (preserving the file when the writer can). It then reports
/// elements missing from the target's catalog and imports the base doesn't
/// list as compatible (#101).
fn migrate_cmd(rest: &[String]) -> i32 {
    let Some(base) = rest
        .windows(2)
        .find(|w| w[0] == "--base")
        .map(|w| w[1].clone())
    else {
        usage();
        return 2;
    };
    // Last positional is the doc — `--base`'s value is a positional too.
    let Some(path) = rest
        .iter()
        .rfind(|a| !a.starts_with('-'))
        .map(PathBuf::from)
        .filter(|p| p.exists())
    else {
        usage();
        return 2;
    };
    let bases = gpui_forge_runtime::check::bases();
    let Some(target) = bases.iter().find(|b| b.id == base) else {
        eprintln!(
            "forge: unknown base `{base}` — registered: {}",
            bases
                .iter()
                .map(|b| b.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 1;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("forge: cannot read {}: {e}", path.display());
            return 1;
        }
    };
    let catalogs = gpui_forge_runtime::check::catalogs();
    let dir = path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf();
    let (doc, _) = gpui_forge_runtime::check::check_dir(&src, &base, &catalogs, &dir, |p| {
        std::fs::read_to_string(p).map_err(|e| e.to_string())
    });
    let Some(mut doc) = doc else {
        eprintln!("forge: {} does not parse", path.display());
        return 1;
    };
    let from = doc.base.clone().unwrap_or_default();
    doc.base = Some(base.clone());
    let target_cat = catalogs.iter().find(|c| c.library == target.catalog);
    // Elements whose names aren't in the target's catalog.
    let mut missing: Vec<String> = Vec::new();
    if let Some(cat) = target_cat {
        let mut stack = vec![doc.root.clone()];
        while let Some(n) = stack.pop() {
            for c in &n.children {
                if c.element.namespace.is_none() && cat.element(&c.element.name).is_none() {
                    missing.push(c.element.name.clone());
                }
            }
            stack.extend(n.children.clone());
        }
    }
    // Imports the target doesn't list as compatible.
    let incompatible: Vec<String> = doc
        .imports
        .iter()
        .filter(|i| !i.library.is_empty() && !target.libraries.contains(&i.library))
        .map(|i| i.library.clone())
        .collect();
    let out = gpui_forge_runtime::forge_spec::yaml::to_string_preserving(
        &doc,
        &gpui_forge_runtime::forge_spec::yaml::WriteOptions::default(),
    );
    if let Err(e) = std::fs::write(&path, &out) {
        eprintln!("forge: cannot write {}: {e}", path.display());
        return 1;
    }
    println!("forge: {} → base {base} (was {from})", path.display());
    if !missing.is_empty() {
        missing.sort();
        missing.dedup();
        eprintln!(
            "forge: elements missing from {base}: {}",
            missing.join(", ")
        );
    }
    if !incompatible.is_empty() {
        eprintln!(
            "forge: imports not listed compatible with {base}: {}",
            incompatible.join(", ")
        );
    }
    0
}

/// `.forge.yaml` <-> JSON. The extension picks the format, then the content.
/// `--from`/`--to` override. `-` as the input reads stdin.
fn convert_cmd(rest: &[String]) -> i32 {
    let file = rest
        .iter()
        .find(|a| !a.starts_with('-') && *a != "--from" && *a != "--to" && *a != "-o");
    let src = if file.map(|f| f.as_str()) == Some("-") {
        use std::io::Read;
        let mut buf = String::new();
        if std::io::stdin().read_to_string(&mut buf).is_err() {
            eprintln!("forge: cannot read stdin");
            return 1;
        }
        buf
    } else {
        let Some(file) = file else {
            usage();
            return 2;
        };
        match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("forge: cannot read {file}: {e}");
                return 1;
            }
        }
    };
    let ext_json = file
        .and_then(|f| Path::new(f).extension())
        .is_some_and(|e| e == "json");
    let mut from = opt_value(rest, "--from").unwrap_or_else(|| {
        if ext_json || src.trim_start().starts_with('{') {
            "json"
        } else {
            "yaml"
        }
    });
    if from == "forge" {
        from = "yaml";
    }
    let to = opt_value(rest, "--to").unwrap_or(if from == "json" { "yaml" } else { "json" });
    let out = match (from, to) {
        ("yaml", "yaml") | ("json", "json") => src.clone(),
        ("yaml", "json") => {
            match gpui_forge_runtime::forge_spec::yaml::from_str_with_source_map(&src) {
                Ok((doc, _)) => gpui_forge_runtime::forge_spec::json::to_string(&doc),
                Err(e) => {
                    eprintln!("forge: YAML parse failed: {e:?}");
                    return 1;
                }
            }
        }
        ("json", "yaml") => match gpui_forge_runtime::forge_spec::json::from_str(&src) {
            Ok(doc) => gpui_forge_runtime::forge_spec::yaml::to_string(
                &doc,
                &gpui_forge_runtime::forge_spec::yaml::WriteOptions::default(),
            ),
            Err(e) => {
                eprintln!("forge: JSON parse failed: {e}");
                return 1;
            }
        },
        (f, t) => {
            eprintln!("forge: unknown format conversion {f} -> {t} (supported: yaml, json)");
            return 2;
        }
    };
    if let Some(path) = opt_value(rest, "-o") {
        if let Err(e) = std::fs::write(path, &out) {
            eprintln!("forge: cannot write {path}: {e}");
            return 1;
        }
        println!("forge: wrote {path}");
    } else {
        print!("{out}");
    }
    0
}

/// `forge package` — release-build, then wrap for the host OS. On Linux it emits an
/// AppDir (+AppImage when the host has appimagetool, else a tarball).
/// For other platforms it emits .app/.nsi scaffolding.
fn package_cmd(rest: &[String]) -> i32 {
    let Some(root) = live_workspace_root() else {
        return 1;
    };
    // Binary mode: the manifest names a workspace crate (e.g. forge-studio) —
    // release-build it directly instead of scaffolding a generated app.
    let dir = doc_path(rest)
        .map(|p| {
            if p.is_dir() {
                p
            } else {
                p.parent().unwrap_or(Path::new(".")).to_path_buf()
            }
        })
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    if let Some((m_dir, manifest)) =
        load_manifest(&dir).filter(|(_, m)| !m.package.binary.is_empty())
    {
        let name = manifest.package.name.clone();
        eprintln!("forge: building {} (release)", manifest.package.binary);
        let ok = Command::new("cargo")
            .args([
                "build",
                "--release",
                "--locked",
                "-p",
                &manifest.package.binary,
            ])
            .current_dir(&root)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return 1;
        }
        let binary = root.join("target/release").join(&manifest.package.binary);
        let entry_doc = m_dir.join(&manifest.forge.document);
        return bundle(&m_dir, &manifest, &name, &binary, &entry_doc);
    }
    let mut build_args: Vec<String> = rest.to_vec();
    build_args.push("--release".into());
    if build_cmd(&build_args) != 0 {
        return 1;
    }
    let Some((m_dir, manifest, doc, name)) = project(rest) else {
        return 2;
    };
    let (doc, name) = match opt_value(rest, "--app") {
        Some(n) => match app_document(&manifest, &m_dir, n) {
            Some(p) => (p, n.to_owned()),
            None => {
                eprintln!("forge: no application `{n}` in this project");
                return 1;
            }
        },
        None => (doc, name),
    };
    let binary = root.join("target/forge-apps/release").join(&name);
    if !binary.exists() {
        eprintln!("forge: {} not found after build", binary.display());
        return 1;
    }
    bundle(&m_dir, &manifest, &name, &binary, &doc)
}

/// Wraps a built binary for the host OS into `<manifest-dir>/dist/`.
fn bundle(m_dir: &Path, manifest: &ForgeToml, name: &str, binary: &Path, entry_doc: &Path) -> i32 {
    // The entry document's `meta:` carries app identity — read it when the
    // manifest names a document.
    let doc = std::fs::read_to_string(entry_doc).ok().and_then(|src| {
        gpui_forge_runtime::check::check(
            &src,
            gpui_forge_runtime::base::BASE_ID,
            &gpui_forge_runtime::check::catalogs(),
        )
        .0
    });
    let meta = |key: &str| {
        doc.as_ref()
            .and_then(|d| doc_meta(d, key))
            .map(str::to_owned)
    };
    let title = meta("title").unwrap_or_else(|| {
        if manifest.package.title.is_empty() {
            name.replace('-', " ")
        } else {
            manifest.package.title.clone()
        }
    });
    let out_dir = m_dir.to_path_buf().join("dist");
    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = std::fs::create_dir_all(&out_dir);

    if std::env::consts::OS == "linux" {
        let appdir = out_dir.join(format!("{name}.AppDir"));
        let _ = std::fs::create_dir_all(appdir.join("usr/bin"));
        let _ = std::fs::copy(binary, appdir.join("usr/bin").join(name));
        // `meta.assets` on the entry doc, else `[assets] dir` — copied next
        // to the binary so document-relative paths like `assets/logo.png`
        // resolve against the AppRun cwd.
        let assets = meta("assets")
            .map(|d| entry_doc.parent().unwrap_or(m_dir).join(d))
            .or_else(|| {
                (!manifest.assets.dir.is_empty()).then(|| m_dir.join(&manifest.assets.dir))
            });
        if let Some(assets) = assets {
            let dest = assets.file_name().map(|n| appdir.join("usr/bin").join(n));
            if assets.is_dir()
                && let Some(dest) = dest
            {
                let _ = copy_dir(&assets, &dest);
            }
        }
        write(
            &appdir.join("AppRun"),
            &format!(
                r#"#!/bin/sh
cd "$(dirname "$0")/usr/bin"
exec "./{name}" "$@"
"#
            ),
        );
        let _ = Command::new("chmod")
            .args(["+x", &appdir.join("AppRun").to_string_lossy()])
            .status();
        let mut desktop = format!(
            "[Desktop Entry]\nType=Application\nName={title}\nExec={name}\nCategories=Development;\nTerminal=false\n"
        );
        // `meta.icon` resolves relative to the document. The manifest's
        // `package.icon` relative to `forge.toml`.
        let icon = meta("icon")
            .map(|i| entry_doc.parent().unwrap_or(m_dir).join(&i))
            .or_else(|| {
                (!manifest.package.icon.is_empty()).then(|| m_dir.join(&manifest.package.icon))
            });
        if let Some(icon) = icon
            && let Some(base) = icon.file_name().map(|n| n.to_string_lossy().into_owned())
            && icon.exists()
        {
            let _ = std::fs::copy(&icon, appdir.join(&base));
            // Icon= wants the file's name without its extension.
            let name = base
                .rsplit_once('.')
                .map(|(s, _)| s.to_string())
                .unwrap_or(base);
            desktop.push_str(&format!("Icon={name}\n"));
        }
        write(&appdir.join(format!("{name}.desktop")), &desktop);
        if Command::new("appimagetool")
            .arg(&appdir)
            .arg(out_dir.join(format!("{name}-{}.AppImage", std::env::consts::ARCH)))
            .status()
            .is_ok()
        {
            println!("forge: packaged {}", out_dir.display());
            return 0;
        }
        let tar = out_dir.join(format!("{name}.tar.gz"));
        let ok = Command::new("tar")
            .arg("-czf")
            .arg(&tar)
            .arg("-C")
            .arg(&out_dir)
            .arg(appdir.file_name().unwrap())
            .status()
            .is_ok_and(|s| s.success());
        println!(
            "forge: appimagetool not found — packed AppDir to {}",
            tar.display()
        );
        return if ok { 0 } else { 1 };
    }
    if std::env::consts::OS == "macos" {
        let app = out_dir.join(format!("{name}.app/Contents"));
        let _ = std::fs::create_dir_all(app.join("MacOS"));
        let _ = std::fs::copy(binary, app.join("MacOS").join(name));
        let id = if manifest.package.id.is_empty() {
            format!("dev.forge.{name}")
        } else {
            manifest.package.id.clone()
        };
        write(
            &app.join("Info.plist"),
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>{name}</string>
  <key>CFBundleIdentifier</key><string>{id}</string>
  <key>CFBundleName</key><string>{title}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{}</string>
</dict></plist>"#,
                manifest.package.version
            ),
        );
        println!("forge: packaged {}", app.parent().unwrap().display());
        return 0;
    }
    if std::env::consts::OS == "windows" {
        let zip = out_dir.join(format!("{name}.zip"));
        write(
            &out_dir.join(format!("{name}.nsi")),
            &format!(
                r#"Name "{title}"
OutFile "{name}-setup.exe"
InstallDir "$PROGRAMFILES\{title}"
Section
  SetOutPath $INSTDIR
  File "{}"
  CreateShortcut "$DESKTOP\{title}.lnk" "$INSTDIR\{name}.exe"
SectionEnd
"#,
                binary.display()
            ),
        );
        let _ = Command::new("zip").arg("-j").arg(&zip).arg(binary).status();
        println!("forge: binary zip + {name}.nsi in {}", out_dir.display());
        return 0;
    }
    eprintln!("forge: no packager for {}", std::env::consts::OS);
    1
}

/// Canonical reformat — the explicit formatter (not the preserving writer,
/// which is for faithful writes after edits).
fn fmt_cmd(rest: &[String]) -> i32 {
    let Some(path) = doc_path(rest) else {
        usage();
        return 2;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("forge: cannot read {}: {e}", path.display());
            return 1;
        }
    };
    let Ok((doc, _)) = gpui_forge_runtime::forge_spec::yaml::from_str_with_source_map(&src) else {
        eprintln!("forge: {}: not a valid Forge document", path.display());
        return 1;
    };
    let out = gpui_forge_runtime::forge_spec::yaml::to_string(
        &doc,
        &gpui_forge_runtime::forge_spec::yaml::WriteOptions::default(),
    );
    if rest.iter().any(|a| a == "-w" || a == "--write") {
        if let Err(e) = std::fs::write(&path, &out) {
            eprintln!("forge: cannot write {}: {e}", path.display());
            return 1;
        }
        println!("forge: formatted {}", path.display());
    } else {
        print!("{out}");
    }
    0
}

/// Build then launch — a compiled preview of the document.
fn preview_cmd(rest: &[String]) -> i32 {
    let code = build_cmd(rest);
    if code != 0 {
        return code;
    }
    // `--app <name>` built that application's window doc — the binary is
    // named for the app, not the entry document.
    let Some((m_dir, manifest, path, name)) = project(rest) else {
        return 2;
    };
    let (path, name) = match opt_value(rest, "--app") {
        Some(n) => match app_document(&manifest, &m_dir, n) {
            Some(p) => (p, n.to_owned()),
            None => {
                eprintln!("forge: no application `{n}` in this project");
                return 1;
            }
        },
        None => (path, name.replace('.', "-")),
    };
    let path = path.canonicalize().unwrap_or(path);
    let out = opt_value(rest, "-o")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")).join(&name));
    match Command::new(&out).spawn() {
        Ok(_) => {
            println!("forge: launched {}", out.display());
            0
        }
        Err(e) => {
            eprintln!("forge: cannot launch {}: {e}", out.display());
            1
        }
    }
}

/// `forge drive` (#191) — the thin client over the automation socket. One
/// subcommand → one JSON line → one reply, printed verbatim so an agent can
/// pipe it.
fn drive_cmd(rest: &[String]) -> i32 {
    use gpui_forge_runtime::drive;
    // One pass: `--pid`/`--app` consume their value into the target picks.
    // `--` ends flags. Every other arg is positional — the first is the
    // command word, the rest its operands. An operand may repeat the
    // command word or lead with `-`. A literal `--pid` after `--` stays an
    // operand too.
    let mut positional = Vec::new();
    let mut pid: Option<String> = None;
    let mut app: Option<String> = None;
    let mut it = rest.iter().peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--pid" => pid = it.next().cloned(),
            "--app" => app = it.next().cloned(),
            "--" => {
                positional.extend(it.by_ref().cloned());
                break;
            }
            s if s.starts_with("--") => {
                eprintln!("forge drive: unknown flag `{s}`");
                return 2;
            }
            _ => positional.push(a.clone()),
        }
    }
    let Some(cmd) = positional.first().cloned() else {
        eprintln!("forge drive: need a command — see `forge` usage");
        return 2;
    };
    if cmd == "list" {
        let targets = drive::targets();
        if targets.is_empty() {
            println!("forge: no driven apps — launch one with FORGE_DRIVE=1");
            return 1;
        }
        for t in targets {
            let mode = if t.writable { "rw" } else { "ro" };
            println!("{}\tpid {}\t{}\t{}", t.app, t.pid, mode, t.file.display());
        }
        return 0;
    }
    let args = &positional[1..];
    let targets = drive::targets();
    let target = match (pid, app, targets.len()) {
        (Some(pid), _, _) => targets
            .iter()
            .find(|t| t.pid == pid.parse().unwrap_or(0))
            .cloned(),
        (None, Some(app), _) => targets.iter().find(|t| t.app == app).cloned(),
        (None, None, 1) => targets.into_iter().next(),
        (None, None, 0) => {
            eprintln!("forge drive: no driven apps — launch one with FORGE_DRIVE=1");
            return 1;
        }
        (None, None, _) => {
            eprintln!("forge drive: several apps driven — pick one with --pid or --app:");
            for t in &targets {
                eprintln!("  {} (pid {})", t.app, t.pid);
            }
            return 2;
        }
    };
    let Some(target) = target else {
        eprintln!("forge drive: no matching app");
        return 1;
    };
    let wire = match cmd.as_str() {
        "ping" => json!({"cmd": "ping"}),
        "tree" => json!({"cmd": "tree"}),
        "query" => match args.first() {
            Some(path) => json!({"cmd": "query", "path": path}),
            None => return usage_err("query <path>"),
        },
        "set" => match (args.first(), args.get(1)) {
            (Some(path), Some(value)) => match serde_json::from_str::<Json>(value) {
                Ok(value) => json!({"cmd": "set", "path": path, "value": value}),
                Err(e) => {
                    eprintln!("forge drive: bad json `{value}`: {e}");
                    return 2;
                }
            },
            _ => return usage_err("set <path> <json>"),
        },
        "key" => match args.first() {
            Some(key) => json!({"cmd": "key", "key": key}),
            None => return usage_err("key <name>"),
        },
        "fire" => match (args.first(), args.get(1)) {
            (Some(id), Some(event)) => json!({"cmd": "fire", "id": id, "event": event}),
            _ => return usage_err("fire <id> <event>"),
        },
        "call" => match args.first() {
            Some(name) => json!({"cmd": "call", "name": name, "args": &args[1..]}),
            None => return usage_err("call <name> [args…]"),
        },
        "open-window" => json!({"cmd": "open-window", "name": args.first()}),
        "screenshot" => json!({"cmd": "screenshot", "path": args.first()}),
        "quit" => json!({"cmd": "quit"}),
        other => {
            eprintln!("forge drive: unknown command `{other}` — see `forge` usage");
            return 2;
        }
    };
    match drive::send(&target, wire) {
        Ok(reply) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&reply).unwrap_or_default()
            );
            if reply["ok"].as_bool().unwrap_or(true) {
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("forge drive: {e}");
            1
        }
    }
}

fn usage_err(usage: &str) -> i32 {
    eprintln!("forge drive: usage is `{usage}`");
    2
}

/// Emits `src/doc.rs`: the document as compiled Rust instead of a runtime
/// YAML parse — the "codegen" alternative to embed mode.
fn codegen_doc(doc: &gpui_forge_runtime::forge_spec::Document) -> String {
    use gpui_forge_runtime::forge_spec::*;
    fn path(p: &Path) -> String {
        let segs =
            p.0.iter()
                .map(|s| match s {
                    PathSegment::Field(f) => format!("PathSegment::Field({f:?}.into())"),
                    PathSegment::Index(i) => format!("PathSegment::Index({i})"),
                })
                .collect::<Vec<_>>()
                .join(", ");
        format!("forge_spec::Path(vec![{segs}])")
    }
    fn value(v: &Value) -> String {
        match v {
            Value::String(t) => format!("Value::String({t:?}.into())"),
            Value::Number { value: n, unit } => {
                let u = unit
                    .map(|u| format!("Some(Unit::{u:?})"))
                    .unwrap_or("None".into());
                format!("Value::Number {{ value: {n:?}, unit: {u} }}")
            }
            Value::Bool(b) => format!("Value::Bool({b})"),
            Value::Enum(t) => format!("Value::Enum({t:?}.into())"),
            Value::Color(c) => format!(
                "Value::Color(Color {{ r: {}, g: {}, b: {}, a: {} }})",
                c.r, c.g, c.b, c.a
            ),
            Value::Token(p) => format!("Value::Token({})", path(p)),
            Value::List(items) => {
                format!(
                    "Value::List(vec![{}])",
                    items.iter().map(value).collect::<Vec<_>>().join(", ")
                )
            }
            Value::Map(entries) => {
                format!(
                    "Value::Map(vec![{}])",
                    entries
                        .iter()
                        .map(|(k, v)| format!("({k:?}.into(), {})", value(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
            Value::Binding { path: p, mode } => {
                format!(
                    "Value::Binding {{ path: {}, mode: BindingMode::{mode:?} }}",
                    path(p)
                )
            }
            Value::Interpolated(segs) => {
                format!(
                    "Value::Interpolated(vec![{}])",
                    segs.iter()
                        .map(|s| match s {
                            Segment::Text(t) => format!("Segment::Text({t:?}.into())"),
                            Segment::Binding(p) => format!("Segment::Binding({})", path(p)),
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
    }
    fn entries(es: &Entries) -> String {
        format!(
            "vec![{}]",
            es.iter()
                .map(|(k, v)| format!("({k:?}.into(), {})", value(v)))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
    fn node(n: &Node) -> String {
        let ns = n
            .element
            .namespace
            .as_ref()
            .map(|s| format!("Some({s:?}.into())"))
            .unwrap_or("None".into());
        let id =
            n.id.as_ref()
                .map(|s| format!("Some({s:?}.into())"))
                .unwrap_or("None".into());
        let content = n
            .content
            .as_ref()
            .map(|v| format!("Some({})", value(v)))
            .unwrap_or("None".into());
        let events = n.events.iter().map(|e| format!(
            "EventBinding {{ event: {:?}.into(), handler: HandlerRef {{ name: {:?}.into(), args: vec![{}] }} }}",
            e.event, e.handler.name, e.handler.args.iter().map(value).collect::<Vec<_>>().join(", ")
        )).collect::<Vec<_>>().join(", ");
        let kids = n.children.iter().map(node).collect::<Vec<_>>().join(", ");
        let control = match &n.control {
            None => "None".to_string(),
            Some(Control::If {
                when,
                test,
                otherwise,
            }) => {
                let test = match test {
                    None => "None".to_string(),
                    Some(Compare::Is(v)) => format!("Some(Compare::Is({}))", value(v)),
                    Some(Compare::Not(v)) => format!("Some(Compare::Not({}))", value(v)),
                };
                let els = otherwise.iter().map(node).collect::<Vec<_>>().join(", ");
                format!(
                    "Some(Control::If {{ when: {}, test: {test}, otherwise: vec![{els}] }})",
                    value(when)
                )
            }
            Some(Control::For {
                source,
                each,
                index,
                key,
                otherwise,
            }) => {
                let index = index
                    .as_ref()
                    .map(|i| format!("Some({i:?}.into())"))
                    .unwrap_or("None".into());
                let key = key
                    .as_ref()
                    .map(|p| {
                        let segs =
                            p.0.iter()
                                .map(|s| match s {
                                    PathSegment::Field(f) => {
                                        format!("PathSegment::Field({f:?}.into())")
                                    }
                                    PathSegment::Index(i) => format!("PathSegment::Index({i})"),
                                })
                                .collect::<Vec<_>>()
                                .join(", ");
                        format!("Some(Path(vec![{segs}]))")
                    })
                    .unwrap_or("None".into());
                let els = otherwise.iter().map(node).collect::<Vec<_>>().join(", ");
                format!(
                    "Some(Control::For {{ source: {}, each: {each:?}.into(), index: {index}, key: {key}, otherwise: vec![{els}] }})",
                    value(source)
                )
            }
            Some(Control::With { source, name }) => format!(
                "Some(Control::With {{ source: {}, name: {name:?}.into() }})",
                value(source)
            ),
            Some(Control::Match {
                source,
                cases,
                otherwise,
            }) => {
                let cases = cases
                    .iter()
                    .map(|c| {
                        let kids = c.children.iter().map(node).collect::<Vec<_>>().join(", ");
                        format!(
                            "Case {{ value: {}, children: vec![{kids}] }}",
                            value(&c.value)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let els = otherwise.iter().map(node).collect::<Vec<_>>().join(", ");
                format!(
                    "Some(Control::Match {{ source: {}, cases: vec![{cases}], otherwise: vec![{els}] }})",
                    value(source)
                )
            }
        };
        format!(
            "Node {{ element: ElementRef {{ namespace: {ns}, name: {:?}.into() }}, id: {id}, content: {content}, props: {}, style: {}, events: vec![{events}], children: vec![{kids}], control: {control} }}",
            n.element.name,
            entries(&n.props),
            entries(&n.style)
        )
    }
    let dialogs = doc.dialogs.iter().map(node).collect::<Vec<_>>().join(", ");
    let schema = doc
        .schema
        .as_ref()
        .map(|s| format!("Some({s:?}.into())"))
        .unwrap_or("None".into());
    let base = doc
        .base
        .as_ref()
        .map(|s| format!("Some({s:?}.into())"))
        .unwrap_or("None".into());
    let imports = doc
        .imports
        .iter()
        .map(|i| {
            format!(
                "Import {{ alias: {:?}.into(), library: {:?}.into(), version: {:?}, path: {} }}",
                i.alias,
                i.library,
                i.version,
                i.path
                    .as_ref()
                    .map(|p| format!("Some({p:?}.into())"))
                    .unwrap_or_else(|| "None".into())
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let meta = doc
        .meta
        .iter()
        .map(|(k, v)| format!("({k:?}.into(), {v:?}.into())"))
        .collect::<Vec<_>>()
        .join(", ");
    let state = doc
        .state
        .iter()
        .map(|(k, v)| format!("({k:?}.into(), {v:?}.into())"))
        .collect::<Vec<_>>()
        .join(", ");
    // Collect every state path the document references — `Token`/`Binding`/
    // `Interpolated` props + `update_state`/`set_path` handler args — so the
    // generated app's `view.set_state` boilerplate lists the vars it needs.
    let mut vars: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    fn collect(n: &Node, vars: &mut std::collections::BTreeSet<String>) {
        let from_value = |v: &Value, vars: &mut std::collections::BTreeSet<String>| match v {
            Value::Token(p) | Value::Binding { path: p, .. } => {
                vars.insert(
                    p.0.iter()
                        .map(|s| match s {
                            PathSegment::Field(f) => f.clone(),
                            PathSegment::Index(i) => i.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join("."),
                );
            }
            Value::Interpolated(segs) => {
                for s in segs {
                    if let Segment::Binding(p) = s {
                        vars.insert(
                            p.0.iter()
                                .map(|s| match s {
                                    PathSegment::Field(f) => f.clone(),
                                    PathSegment::Index(i) => i.to_string(),
                                })
                                .collect::<Vec<_>>()
                                .join("."),
                        );
                    }
                }
            }
            _ => {}
        };
        for (_, v) in n.props.iter().chain(n.style.iter()) {
            from_value(v, vars);
        }
        if let Some(c) = &n.content {
            from_value(c, vars);
        }
        for e in &n.events {
            for a in &e.handler.args {
                from_value(a, vars);
                // `update_state('path')`/`set_path('path')` — the arg is a
                // `Value::String` of a state path.
                if matches!(e.handler.name.as_str(), "update_state" | "set_path")
                    && let Value::String(p) = a
                {
                    vars.insert(p.clone());
                }
            }
        }
        match &n.control {
            Some(Control::If { when, test, .. }) => {
                from_value(when, vars);
                if let Some(t) = test {
                    from_value(
                        match t {
                            Compare::Is(v) | Compare::Not(v) => v,
                        },
                        vars,
                    );
                }
            }
            Some(Control::For { source, .. })
            | Some(Control::With { source, .. })
            | Some(Control::Match { source, .. }) => from_value(source, vars),
            None => {}
        }
        for kid in n.children.iter().chain(
            n.control
                .as_ref()
                .into_iter()
                .flat_map(|c| c.otherwise().iter()),
        ) {
            collect(kid, vars);
        }
        if let Some(Control::Match { cases, .. }) = &n.control {
            for case in cases {
                from_value(&case.value, vars);
                for kid in &case.children {
                    collect(kid, vars);
                }
            }
        }
    }
    collect(&doc.root, &mut vars);
    for d in &doc.dialogs {
        collect(d, &mut vars);
    }
    for (_, fragment) in &doc.refs {
        collect(fragment, &mut vars);
    }
    let state_vars: Vec<String> = vars.into_iter().collect();
    let set_state = if state_vars.is_empty() {
        "// no state vars referenced".to_string()
    } else {
        // emit `view.set_state(json!({...}))` — every path initialized to
        // null. The user fills in the real types/values.
        format!(
            "view.set_state(serde_json::json!({{{}}}), cx);",
            state_vars
                .iter()
                .map(|p| format!("{p:?}: null"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "use forge_spec::*;

pub fn document() -> Document {{
    Document {{
        schema: {schema},
        version: {:?}.into(),
        base: {base},
        extends: None,
        imports: vec![{imports}],
        meta: vec![{meta}],
        state: vec![{state}],
        dialogs: vec![{dialogs}],
        root: {},
        raw: None,
    }}
}}

/// The state vars the document references — `bind`/`$path`/`{{$path}}`/
/// `update_state`/`set_path` — so the generated app knows which paths to
/// initialize before `set_document`.
pub fn set_state(view: &mut ForgeView, cx: &mut gpui::Context<ForgeView>) {{
    {set_state}
}}
",
        doc.version,
        node(&doc.root)
    )
}

/// Drops the top-level `extends:` line from a doc's source — `extends:`
/// sits at column 0 by spec, so a line scan removes exactly it.
fn strip_extends(src: &str) -> String {
    let mut out = src
        .lines()
        .filter(|l| !l.starts_with("extends:"))
        .collect::<Vec<_>>()
        .join("\n");
    if src.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Resolves the project: a forge.toml named on the command line, in the arg
/// dir, or in the cwd — never a parent directory. Adds the entry document
/// and package name. A document argument alone is document context.
fn project(rest: &[String]) -> Option<(PathBuf, ForgeToml, PathBuf, String)> {
    let manifest_path = doc_path(rest)
        .filter(|p| p.is_dir() || p.file_name() == Some(std::ffi::OsStr::new("forge.toml")));
    let manifest = manifest_path
        .as_deref()
        .map(|p| {
            if p.is_dir() {
                p.to_path_buf()
            } else {
                p.parent().unwrap_or(Path::new(".")).to_path_buf()
            }
        })
        .map(|d| load_manifest(&d))
        .unwrap_or_else(|| load_manifest(&std::env::current_dir().unwrap_or_default()));
    let (manifest_dir, manifest) =
        manifest.unwrap_or_else(|| (PathBuf::new(), ForgeToml::default()));
    let path = doc_path(rest)
        .filter(|p| p.is_file() && p.file_name() != Some(std::ffi::OsStr::new("forge.toml")))
        .or_else(|| {
            if manifest.forge.document.is_empty() {
                manifest
                    .apps
                    .first()
                    .map(|a| manifest_dir.join(&a.document))
            } else {
                Some(manifest_dir.join(&manifest.forge.document))
            }
        });
    let path = path.filter(|p| p.is_file())?;
    let path = path.canonicalize().unwrap_or(path);
    let name = if manifest.package.name.is_empty() {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .replace('.', "-")
    } else {
        manifest.package.name.clone()
    };
    Some((manifest_dir, manifest, path, name))
}

/// `use:` library → (Cargo dep line, `use` line, `register_library` line)
/// for the generated crate. Shared by `forge build`'s single-doc scaffold
/// and `forge skeleton`'s multi-doc crate. `None` = no adapter crate known.
fn lib_wiring(library: &str, root: &Path, base_id: &str) -> Option<(String, String, String)> {
    let r = |p: &str| root.join(p).display().to_string();
    Some(match library {
        "ely-core" => (
            format!(
                "forge-lib-ely = {{ path = \"{}\" }}",
                r("crates/forge-lib-ely")
            ),
            "use forge_lib_ely::Ely;".to_string(),
            "    view.register_library(Ely::new());".to_string(),
        ),
        "base-gpui" => (
            format!(
                "forge-lib-base = {{ path = \"{}\" }}",
                r("crates/forge-lib-base")
            ),
            "use forge_lib_base::Base;".to_string(),
            "    view.register_library(Base::new());".to_string(),
        ),
        "adabraka" => (
            format!(
                "forge-lib-adabraka = {{ path = \"{}\" }}",
                r("crates/forge-lib-adabraka")
            ),
            "use forge_lib_adabraka::Adabraka;".to_string(),
            "    view.register_library(Adabraka::new());".to_string(),
        ),
        "gpui-flow" => (
            format!(
                "forge-lib-flow = {{ path = \"{}\" }}",
                r("crates/forge-lib-flow")
            ),
            "use forge_lib_flow::Flow;".to_string(),
            "    view.register_library(Flow::new());".to_string(),
        ),
        "template-lib" => (
            format!(
                "forge-lib-template = {{ path = \"{}\" }}",
                r("crates/forge-lib-template")
            ),
            "use forge_lib_template::Template;".to_string(),
            "    view.register_library(Template);".to_string(),
        ),
        "gpui-video-player" => {
            // Two variants (#77): the adapter's base feature selects
            // the crate's gpui-pre or crates.io-gpui-0.2 build.
            (
                format!(
                    "forge-lib-video = {{ path = \"{}\", default-features = false, features = [\"base-{base_id}\"] }}",
                    r("crates/forge-lib-video")
                ),
                "use forge_lib_video::VideoPlayer;".to_string(),
                "    view.register_library(VideoPlayer::new());".to_string(),
            )
        }
        "gpui-pdf" => (
            format!(
                "forge-lib-zorite = {{ path = \"{}\", default-features = false, features = [\"pdf\"] }}",
                r("crates/forge-lib-zorite")
            ),
            "use forge_lib_zorite::Pdf;".to_string(),
            "    view.register_library(Pdf::new());".to_string(),
        ),
        "gpui-whiteboard" => (
            format!(
                "forge-lib-zorite = {{ path = \"{}\", default-features = false, features = [\"whiteboard\"] }}",
                r("crates/forge-lib-zorite")
            ),
            "use forge_lib_zorite::Whiteboard;".to_string(),
            "    view.register_library(Whiteboard::new());".to_string(),
        ),
        "ratex-gpui" => (
            format!(
                "forge-lib-zorite = {{ path = \"{}\", default-features = false, features = [\"math\"] }}",
                r("crates/forge-lib-zorite")
            ),
            "use forge_lib_zorite::Math;".to_string(),
            "    view.register_library(Math::new());".to_string(),
        ),
        "gpui-apple-hig" => (
            format!(
                "forge-lib-hig = {{ path = \"{}\" }}",
                r("crates/forge-lib-hig")
            ),
            "use forge_lib_hig::Hig;".to_string(),
            "    view.register_library(Hig::new());".to_string(),
        ),
        "ferrum-flow" => (
            format!(
                "forge-lib-guise = {{ path = \"{}\", features = [\"ferrum\"] }}",
                r("crates/forge-lib-guise")
            ),
            "use forge_lib_guise::Ferrum;".to_string(),
            "    view.register_library(Ferrum::new());".to_string(),
        ),
        "rhythm-gpui" => (
            format!(
                "forge-lib-guise = {{ path = \"{}\", features = [\"rhythm\"] }}",
                r("crates/forge-lib-guise")
            ),
            "use forge_lib_guise::Rhythm;".to_string(),
            "    view.register_library(Rhythm::new());".to_string(),
        ),
        "gpui-symbols" => (
            format!(
                "forge-lib-guise = {{ path = \"{}\", features = [\"symbols\"] }}",
                r("crates/forge-lib-guise")
            ),
            "use forge_lib_guise::Symbols;".to_string(),
            "    view.register_library(Symbols);".to_string(),
        ),
        _ => return None,
    })
}

/// Whether a `use:` import may link against `base`. The base manifest's
/// `libraries` list covers bundled adapter crates. A catalog in the
/// document's effective pool — project or `catalogs:`-declared — answers
/// compatibility through its own `bases:` map instead (#216).
fn lib_compatible(
    base: &gpui_forge_runtime::forge_spec::base::Base,
    pool: &[gpui_forge_runtime::forge_spec::catalog::Catalog],
    library: &str,
) -> bool {
    base.libraries.iter().any(|l| l == library)
        || pool
            .iter()
            .find(|c| c.library == library)
            .is_some_and(|c| c.supports_base(&base.id))
}

/// `--app <name>` in project context — resolves the `[[apps]]` entry whose
/// name, or document file stem, matches.
fn app_document(manifest: &ForgeToml, m_dir: &Path, name: &str) -> Option<PathBuf> {
    manifest
        .apps
        .iter()
        .find(|a| {
            a.name == name
                || Path::new(&a.document)
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().trim_end_matches(".forge") == name)
        })
        .map(|a| m_dir.join(&a.document))
}

fn build_cmd(rest: &[String]) -> i32 {
    let release = rest.iter().any(|a| a == "--release");
    let Some((m_dir, manifest, path, name)) = project(rest) else {
        usage();
        return 2;
    };
    // `--app <name>` swaps the entry document for that application's base
    // window — the single-doc scaffold builds the window alone.
    let (path, name) = match opt_value(rest, "--app") {
        Some(n) => match app_document(&manifest, &m_dir, n) {
            Some(p) => (p, n.to_owned()),
            None => {
                eprintln!("forge: no application `{n}` in this project");
                return 1;
            }
        },
        None => (path, name),
    };
    let dir = opt_value(rest, "--dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            path.parent()
                .unwrap_or(Path::new("."))
                .join(".forge-build")
                .join(&name)
        });
    let out = opt_value(rest, "-o")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")).join(&name));

    // Scaffold a minimal app crate: Cargo.toml with path deps back into this
    // workspace, a generated main.rs and the document itself (embedded).
    // Guard the workspace before touching the disk — installed builds
    // bail here, and they should not leave a half-made `src/` behind.
    let Some(root) = live_workspace_root() else {
        return 1;
    };
    let src_dir = dir.join("src");
    if let Err(e) = std::fs::create_dir_all(&src_dir) {
        eprintln!("forge: cannot create {}: {e}", dir.display());
        return 1;
    }
    // Wire the document's `use:` imports to adapter crates: path dep +
    // register_library call per known library (#loose-ends). The pool
    // layers the manifest's `[forge] catalogs` ahead of the bundled
    // set, and `check_dir` adds the document's own `catalogs:` on top.
    let project_cats = project_catalogs(&m_dir, &manifest);
    let mut check_pool: Vec<gpui_forge_runtime::forge_spec::catalog::Catalog> =
        project_cats.iter().map(|(_, c)| c.clone()).collect();
    check_pool.extend(gpui_forge_runtime::check::catalogs());
    let doc_src = std::fs::read_to_string(&path).unwrap_or_default();
    let doc_dir = path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let (built_doc, _) = gpui_forge_runtime::check::check_dir(
        &doc_src,
        gpui_forge_runtime::base::BASE_ID,
        &check_pool,
        &doc_dir,
        |p| std::fs::read_to_string(p).map_err(|e| e.to_string()),
    );
    // `extends:` — generated code embeds the effective doc (merged
    // `use:`/`state:`/`meta:`), not the declared-only one.
    let built_doc = built_doc.map(|d| {
        gpui_forge_runtime::check::resolve_doc(&d, &doc_dir, |p| {
            std::fs::read_to_string(p).map_err(|e| e.to_string())
        })
    });
    // App identity: the document's `meta:` wins, `forge.toml [package]`
    // falls back, the file stem is the last resort.
    let meta = |key: &str| {
        built_doc
            .as_ref()
            .and_then(|d| doc_meta(d, key).map(str::to_owned))
    };
    let title = meta("title").unwrap_or_else(|| {
        if manifest.package.title.is_empty() {
            name.replace('-', " ")
        } else {
            manifest.package.title.clone()
        }
    });
    let app_id = meta("id").unwrap_or_else(|| {
        if manifest.package.id.is_empty() {
            name.clone()
        } else {
            manifest.package.id.clone()
        }
    });
    let libs = manifest
        .libraries
        .iter()
        .map(|(n, v)| format!("{n} = \"{v}\""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut lib_deps = Vec::new();
    let mut lib_uses = Vec::new();
    let mut lib_register = Vec::new();
    let doc_base = built_doc
        .as_ref()
        .and_then(|d| d.base.clone())
        .unwrap_or_else(|| gpui_forge_runtime::base::BASE_ID.to_string());
    // The base manifest drives the generated crate: its library pin and the
    // runtime `base-<id>` feature fill Cargo.toml. Its toolchain lands in
    // rust-toolchain.toml (#100).
    let bases = gpui_forge_runtime::check::bases();
    let Some(base) = bases.iter().find(|b| b.id == doc_base) else {
        eprintln!(
            "forge: document targets unknown base `{doc_base}` — registered: {}",
            bases
                .iter()
                .map(|b| b.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 1;
    };
    if let Some(doc) = &built_doc {
        let doc_dir = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let mut pool =
            gpui_forge_runtime::check::doc_pool(doc, &doc_dir, |p| std::fs::read_to_string(p).ok());
        pool.extend(check_pool.iter().cloned());
        for import in &doc.imports {
            // Only adapter libraries the base manifest marks compatible link
            // into a foreign-base app (#100). Declared catalogs answer
            // through their own `bases:` map (#216).
            if import.library.is_empty() {
                continue;
            }
            if !lib_compatible(base, &pool, &import.library) {
                eprintln!(
                    "forge: `{}` is not compatible with base `{}` — skipped",
                    import.library, base.id
                );
                continue;
            }
            match lib_wiring(&import.library, &root, &base.id) {
                Some((dep, use_, register)) => {
                    lib_deps.push(dep);
                    lib_uses.push(use_);
                    lib_register.push(register);
                }
                None => eprintln!(
                    "forge: no adapter crate known for `{}` — skipped",
                    import.library
                ),
            }
        }
    }
    write(
        &dir.join("Cargo.toml"),
        &APP_TOML
            .replace("{NAME}", &name)
            .replace("{ROOT}", &root.display().to_string())
            .replace("{LIBS}", &libs)
            .replace(
                "{LIB_DEPS}",
                &lib_deps.join(
                    "
",
                ),
            )
            .replace("{BASE_FEATURE}", &format!("base-{}", base.id))
            .replace(
                "{WIDGET_FEATURES}",
                &widget_features(
                    built_doc.iter(),
                    &gpui_forge_runtime::check::catalogs(),
                    &base.id,
                    &declared_features(&manifest, base),
                ),
            )
            .replace(
                "{BASE_LIB_DEP}",
                &format!("{} = \"{}\"", base.library_crate, base.library_version),
            )
            .replace(
                "{BASE_GPUI_DEP}",
                // Non-GPUI bases declare the toolkit once (`library` == `gpui`
                // stack) — a second line would be a duplicate key.
                &if base.gpui_crate == base.library_crate {
                    String::new()
                } else {
                    format!("{} = \"={}\"", base.gpui_crate, base.gpui_version)
                },
            ),
    );
    if !base.toolchain.is_empty() {
        write(
            &dir.join("rust-toolchain.toml"),
            &format!("[toolchain]\nchannel = \"{}\"\n", base.toolchain),
        );
    }
    write(&dir.join("build.rs"), APP_BUILD_RS);
    write(
        &src_dir.join("main.rs"),
        &app_main(&base.id)
            .replace("{APP_ID}", &app_id)
            .replace("{BASE_ID}", &doc_base)
            .replace("{TITLE}", &title)
            .replace(
                "{LIB_USE}",
                &lib_uses.join(
                    "
",
                ),
            )
            .replace(
                "{LIB_REGISTER}",
                &lib_register.join(
                    "
",
                ),
            ),
    );
    write(
        &dir.join("app.forge.yaml"),
        &std::fs::read_to_string(&path).unwrap_or_default(),
    );
    // Declared catalogs copy next to the doc and embed into the generated
    // pool — the document's `catalogs:` first, then `[forge] catalogs`.
    let mut cat_rows = String::new();
    {
        let mut cat_paths: Vec<PathBuf> = Vec::new();
        if let Some(d) = &built_doc {
            for c in &d.catalogs {
                let p = canon(&path.parent().unwrap_or(Path::new(".")).join(c));
                if p.is_file() && !cat_paths.contains(&p) {
                    cat_paths.push(p);
                }
            }
        }
        cat_paths.extend(project_cats.iter().map(|(p, _)| canon(p)));
        cat_paths.dedup();
        if !cat_paths.is_empty() {
            let cats_dir = dir.join("catalogs");
            if let Err(e) = std::fs::create_dir_all(&cats_dir) {
                eprintln!("forge: cannot create {}: {e}", cats_dir.display());
                return 1;
            }
            let mut used = std::collections::HashSet::new();
            for p in &cat_paths {
                let mut fname = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let mut n = 2;
                while !used.insert(fname.clone()) {
                    let stem = p
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .trim_end_matches(".catalog")
                        .to_owned();
                    fname = format!("{stem}-{n}.catalog.yaml");
                    n += 1;
                }
                match std::fs::read_to_string(p) {
                    Ok(s) => {
                        write(&cats_dir.join(&fname), &s);
                        cat_rows += &format!(
                            "\n                ({fname:?}, include_str!(\"../catalogs/{fname}\")),"
                        );
                    }
                    Err(e) => eprintln!("forge: cannot read catalog {}: {e}", p.display()),
                }
            }
            // Splice the declared-catalog rows into the generated pool.
            let main = std::fs::read_to_string(src_dir.join("main.rs")).unwrap_or_default();
            let patched = main.replace(
                "let catalogs = gpui_forge_runtime::check::catalogs();",
                &format!(
                    "let mut catalogs: Vec<gpui_forge_runtime::forge_spec::catalog::Catalog> = vec![{cat_rows}\n            ].iter().filter_map(|(_, s)| gpui_forge_runtime::forge_spec::catalog::from_yaml(s).ok()).collect();\n            catalogs.extend(gpui_forge_runtime::check::catalogs());"
                ),
            );
            write(&src_dir.join("main.rs"), &patched);
        }
    }
    // Bundle every shipped theme — assets live in the binary, not on disk.
    // Only gpui-kit apps read the theme registry. Other bases theme their own
    // way (#96).
    if base.theme == "gpui-kit" {
        emit_themes(&root, &m_dir, &manifest, &dir, &src_dir);
    }
    if rest.iter().any(|a| a == "--codegen") {
        let src = std::fs::read_to_string(&path).unwrap_or_default();
        if let Ok((doc, _)) = gpui_forge_runtime::forge_spec::yaml::from_str_with_source_map(&src) {
            write(&src_dir.join("doc.rs"), &codegen_doc(&doc));
            let main = std::fs::read_to_string(src_dir.join("main.rs"))
                .unwrap_or_default()
                .replace(
                    r#"const SRC: &str = include_str!("../app.forge.yaml");"#,
                    "mod doc;",
                )
                .replace(
                    r#"let (doc, diagnostics) = gpui_forge_runtime::check::check(
                SRC, gpui_forge_runtime::base::BASE_ID, &catalogs);"#,
                    &format!(
                        "{}\n            doc::set_state(&mut view, cx);",
                        r#"let (doc, diagnostics): (
                Option<gpui_forge_runtime::forge_spec::Document>,
                Vec<gpui_forge_runtime::forge_spec::Diagnostic>,
            ) = (Some(doc::document()), Vec::new());"#
                    ),
                );
            write(&src_dir.join("main.rs"), &main);
        }
    }

    let profile = if release { "release" } else { "debug" };
    eprintln!("forge: building {name} ({profile}) in {}", dir.display());
    let mut cmd = Command::new("cargo");
    cmd.arg("build")
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        // Reuse the workspace's already-compiled dependency graph.
        .env("CARGO_TARGET_DIR", root.join("target/forge-apps"));
    if release {
        cmd.arg("--release");
    }
    let status = match cmd.status() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("forge: cannot run cargo: {e}");
            return 1;
        }
    };
    if !status.success() {
        eprintln!("forge: cargo build failed");
        return 1;
    }
    let binary = root.join("target/forge-apps").join(profile).join(&name);
    if let Err(e) = std::fs::copy(&binary, &out) {
        eprintln!(
            "forge: cannot copy {} -> {}: {e}",
            binary.display(),
            out.display()
        );
        return 1;
    }
    println!("forge: built {}", out.display());
    0
}

fn write(path: &Path, contents: &str) {
    if let Err(e) = std::fs::write(path, contents) {
        eprintln!("forge: cannot write {}: {e}", path.display());
        std::process::exit(1);
    }
}

/// A `.forge.yaml` file pulled into a build — parsed once, grouped into an
/// application afterwards.
struct DocFile {
    /// Canonical path — `meta:` relative paths resolve against its parent.
    path: PathBuf,
    src: String,
    doc: gpui_forge_runtime::forge_spec::Document,
}

/// One application — the base-window document plus its member documents.
/// `files` indexes into the collected doc set, the window first.
struct App {
    name: String,
    window: usize,
    files: Vec<usize>,
}

/// Reads and parses `seed` files, then chases `meta.include` transitively.
/// `included_by` remembers which document pulled each file so membership
/// without an explicit `meta.window` follows the including document's app.
/// The base argument to `check` only steers validation. Membership resolves
/// before any application has a known base, so this pass parses with the
/// compiled base. Per-app diagnostics come afterwards.
fn collect_docs(
    seed: Vec<PathBuf>,
    catalogs: &[gpui_forge_runtime::forge_spec::catalog::Catalog],
) -> (Vec<DocFile>, std::collections::HashMap<PathBuf, PathBuf>) {
    use std::collections::{HashMap, HashSet, VecDeque};
    let mut files: Vec<DocFile> = Vec::new();
    let mut included_by: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut queue: VecDeque<PathBuf> = VecDeque::new();
    for p in seed {
        if seen.insert(p.clone()) {
            queue.push_back(p);
        }
    }
    while let Some(path) = queue.pop_front() {
        let src = std::fs::read_to_string(&path).unwrap_or_default();
        let dir = path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        let (doc, _) = check::check_dir(
            &src,
            gpui_forge_runtime::base::BASE_ID,
            catalogs,
            &dir,
            |p| std::fs::read_to_string(p).map_err(|e| e.to_string()),
        );
        let Some(doc) = doc else {
            eprintln!("forge: {} doesn't parse — skipped", path.display());
            continue;
        };
        // `extends:` — grouping, lib wiring and generated code read the
        // effective doc. `src` stays the file's own text either way.
        let doc = check::resolve_doc(&doc, &dir, |p| {
            std::fs::read_to_string(p).map_err(|e| e.to_string())
        });
        for inc in doc_meta_list(&doc, "include") {
            let dir = path.parent().unwrap_or(Path::new("."));
            let p = dir.join(inc);
            if !p.exists() {
                eprintln!(
                    "forge: {}: `meta.include` names `{inc}` — no such file",
                    path.display()
                );
                continue;
            }
            let p = p.canonicalize().unwrap_or(p);
            if seen.insert(p.clone()) {
                included_by.insert(p.clone(), path.clone());
                queue.push_back(p);
            }
        }
        files.push(DocFile { path, src, doc });
    }
    (files, included_by)
}

/// Groups the collected files into applications. `windows` lists the
/// declared base windows in order — the entry document first, then
/// `[[apps]]` entries. A `meta.window` back-pointer pulls its target into
/// the doc set when it was not listed. Unclaimed files follow their
/// `meta.include` chain, then land on the primary app.
fn group_apps(
    files: &mut Vec<DocFile>,
    included_by: &std::collections::HashMap<PathBuf, PathBuf>,
    windows: &[(String, PathBuf)],
    catalogs: &[gpui_forge_runtime::forge_spec::catalog::Catalog],
) -> Vec<App> {
    use std::collections::{HashMap, HashSet};
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    // Window membership: file path → the base-window path it belongs to.
    let mut member_of: HashMap<PathBuf, PathBuf> = HashMap::new();
    // The window set: declared windows plus every `meta.window` target.
    let mut window_paths: HashSet<PathBuf> = windows.iter().map(|(_, p)| p.clone()).collect();
    for f in files.iter() {
        let Some(window) = doc_meta(&f.doc, "window").map(str::to_owned) else {
            continue;
        };
        if window_paths.contains(&f.path) {
            // A declared window stays a window even with a stray pointer.
            continue;
        }
        let dir = f.path.parent().unwrap_or(Path::new("."));
        let target = canon(&dir.join(&window));
        if !target.exists() {
            eprintln!(
                "forge: {}: `meta.window` names `{window}` — no such file, skipped",
                f.path.display()
            );
            continue;
        }
        member_of.insert(f.path.clone(), target);
    }
    // Pull `meta.window` targets that nobody listed into the doc set.
    let mut added: Vec<PathBuf> = Vec::new();
    for target in member_of.values() {
        if !files.iter().any(|f| &f.path == target) && !added.contains(target) {
            let src = std::fs::read_to_string(target).unwrap_or_default();
            let (doc, _) = check::check(&src, gpui_forge_runtime::base::BASE_ID, catalogs);
            match doc {
                Some(doc) => {
                    files.push(DocFile {
                        path: target.clone(),
                        src,
                        doc,
                    });
                    added.push(target.clone());
                }
                None => eprintln!("forge: {} doesn't parse — skipped", target.display()),
            }
        }
    }
    window_paths.extend(member_of.values().cloned());
    // Resolve every file's window: explicit pointer first, then the include
    // chain, then the primary app.
    let index: HashMap<PathBuf, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.path.clone(), i))
        .collect();
    let primary = windows.first().map(|(_, p)| p.clone());
    let window_of = |f: &DocFile| -> PathBuf {
        let mut at = f.path.clone();
        let mut seen = HashSet::new();
        loop {
            if window_paths.contains(&at) {
                return at;
            }
            if let Some(w) = member_of.get(&at)
                && window_paths.contains(w)
            {
                return w.clone();
            }
            match included_by.get(&at) {
                Some(up) if seen.insert(up.clone()) => at = up.clone(),
                _ => return primary.clone().unwrap_or_else(|| f.path.clone()),
            }
        }
    };
    let mut order: Vec<PathBuf> = windows.iter().map(|(_, p)| p.clone()).collect();
    for w in &added {
        if !order.contains(w) {
            order.push(w.clone());
        }
    }
    // Names: `[[apps]] name`, else the window's file stem.
    let mut apps: Vec<App> = Vec::new();
    for w in &order {
        let name = windows
            .iter()
            .find(|(_, p)| p == w)
            .map(|(n, _)| n.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| {
                w.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .trim_end_matches(".forge")
                    .to_owned()
            });
        if let Some(&wi) = index.get(w) {
            apps.push(App {
                name,
                window: wi,
                files: vec![wi],
            });
        }
    }
    for (i, f) in files.iter().enumerate() {
        let w = window_of(f);
        if w == f.path {
            continue;
        }
        if let Some(app) = apps.iter_mut().find(|a| files[a.window].path == w) {
            app.files.push(i);
        }
    }
    apps
}

/// `forge skeleton [--dir <path>] [--app <name>] [--force]` — emit a *kept*
/// app crate per application. Each base window's doc set becomes a
/// `docs::DOCS` registry. The union of their `state:` declarations becomes
/// `store::seed()`, and each `use:` wires adapter deps. Unlike `forge build`
/// nothing compiles — the crates themselves are the launching pad.
fn skeleton_cmd(rest: &[String]) -> i32 {
    let Some((m_dir, manifest, path, _name)) = project(rest) else {
        usage();
        return 2;
    };
    // The document set is the entry document plus `forge.documents` and
    // `[[apps]]` windows resolved against the manifest — never a directory
    // scan. `meta.include` members join through `collect_docs`.
    let path_c = path.canonicalize().unwrap_or_else(|_| path.clone());
    let mut seed = vec![path_c.clone()];
    let mut windows: Vec<(String, PathBuf)> = vec![(String::new(), path_c.clone())];
    for app in &manifest.apps {
        let p = m_dir.join(&app.document);
        if !p.exists() {
            eprintln!("forge: `apps` names {} — no such file", p.display());
            return 1;
        }
        let p = p.canonicalize().unwrap_or(p);
        windows.push((app.name.clone(), p.clone()));
        if !seed.contains(&p) {
            seed.push(p);
        }
    }
    for entry in &manifest.forge.documents {
        let doc = m_dir.join(entry);
        if !doc.exists() {
            eprintln!("forge: `documents` names {} — no such file", doc.display());
            return 1;
        }
        let doc = doc.canonicalize().unwrap_or(doc);
        if !seed.contains(&doc) {
            seed.push(doc);
        }
    }
    // Project catalogs sit ahead of the bundled pool — a document's own
    // `catalogs:` entries still resolve first inside `check_dir`.
    let project_cats = project_catalogs(&m_dir, &manifest);
    let mut catalogs: Vec<gpui_forge_runtime::forge_spec::catalog::Catalog> =
        project_cats.iter().map(|(_, c)| c.clone()).collect();
    catalogs.extend(gpui_forge_runtime::check::catalogs());
    let (mut files, included_by) = collect_docs(seed, &catalogs);
    let apps = group_apps(&mut files, &included_by, &windows, &catalogs);
    let apps = match opt_value(rest, "--app") {
        Some(name) => match apps.into_iter().find(|a| a.name == name) {
            Some(a) => vec![a],
            None => {
                eprintln!("forge: no application `{name}` in this project");
                return 1;
            }
        },
        None => apps,
    };
    if apps.is_empty() {
        eprintln!("forge: no usable documents — every listed file failed to parse");
        return 1;
    }
    let Some(root) = live_workspace_root() else {
        return 1;
    };
    let libs = manifest
        .libraries
        .iter()
        .map(|(n, v)| format!("{n} = \"{v}\""))
        .collect::<Vec<_>>()
        .join("\n");
    let bases = check::bases();
    let out_parent = opt_value(rest, "--dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| m_dir.join("app"));
    let multi = apps.len() > 1;
    let force = rest.iter().any(|a| a == "--force");
    let mut rc = 0;
    for (ai, app) in apps.iter().enumerate() {
        let out = if multi {
            out_parent.join(&app.name)
        } else {
            out_parent.clone()
        };
        if out.join("src/main.rs").exists() && !force {
            eprintln!(
                "forge: {} already has src/main.rs — pass --force to overwrite",
                out.display()
            );
            rc = 1;
            continue;
        }
        let window = &files[app.window];
        // The application's base: the base window's `base:` wins, the
        // manifest's `forge.base` fills the gap, the compiled default covers
        // the rest.
        let doc_base = window
            .doc
            .base
            .clone()
            .filter(|b| !b.is_empty())
            .or_else(|| (!manifest.forge.base.is_empty()).then(|| manifest.forge.base.clone()))
            .unwrap_or_else(|| gpui_forge_runtime::base::BASE_ID.to_string());
        let Some(base) = bases.iter().find(|b| b.id == doc_base) else {
            eprintln!(
                "forge: {} targets unknown base `{doc_base}` — registered: {}",
                window.path.display(),
                bases
                    .iter()
                    .map(|b| b.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            rc = 1;
            continue;
        };
        // Per doc: (stem, source, model). Stems dedup per app for
        // `docs::DOCS` keys.
        let mut docs: Vec<(String, String, gpui_forge_runtime::forge_spec::Document)> = Vec::new();
        let mut stems = std::collections::HashMap::<String, usize>::new();
        let mut lib_deps = Vec::new();
        let mut lib_uses = Vec::new();
        let mut lib_register = Vec::new();
        // Catalog files to embed: each doc's `catalogs:` first — the
        // narrowest scope — then the manifest's `[forge] catalogs`.
        let mut cat_paths: Vec<PathBuf> = Vec::new();
        for &i in &app.files {
            let file = &files[i];
            let raw_stem = file
                .path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .trim_end_matches(".forge")
                .to_owned();
            let n = stems.entry(raw_stem.clone()).or_insert(0);
            *n += 1;
            let stem = if *n == 1 {
                raw_stem
            } else {
                format!("{raw_stem}-{n}")
            };
            let (_, d) = check::check_dir(
                &file.src,
                &doc_base,
                &catalogs,
                &file
                    .path
                    .parent()
                    .map(std::path::Path::to_path_buf)
                    .unwrap_or_default(),
                |p| std::fs::read_to_string(p).map_err(|e| e.to_string()),
            );
            for diag in &d {
                eprintln!(
                    "{}:{}:{}: {}",
                    file.path.display(),
                    diag.pos.line,
                    diag.pos.col,
                    diag.message
                );
            }
            // Members on a different base than their application's window
            // can't share the binary — the validation above flags it.
            if file.doc.base.as_deref().is_some_and(|b| b != doc_base) {
                eprintln!(
                    "forge: {} targets base `{}`, not `{doc_base}` — skipped",
                    file.path.display(),
                    file.doc.base.as_deref().unwrap_or_default()
                );
                continue;
            }
            let mut pool = gpui_forge_runtime::check::doc_pool(
                &file.doc,
                &file
                    .path
                    .parent()
                    .map(std::path::Path::to_path_buf)
                    .unwrap_or_default(),
                |p| std::fs::read_to_string(p).ok(),
            );
            pool.extend(catalogs.iter().cloned());
            for import in &file.doc.imports {
                if import.library.is_empty() {
                    continue;
                }
                if !lib_compatible(base, &pool, &import.library) {
                    eprintln!(
                        "forge: `{}` is not compatible with base `{}` — skipped",
                        import.library, base.id
                    );
                    continue;
                }
                match lib_wiring(&import.library, &root, &base.id) {
                    Some((dep, use_, register)) if !lib_deps.contains(&dep) => {
                        lib_deps.push(dep);
                        lib_uses.push(use_);
                        lib_register.push(register);
                    }
                    Some(_) => {}
                    None => eprintln!(
                        "forge: no adapter crate known for `{}` — skipped",
                        import.library
                    ),
                }
            }
            // The generated crate embeds the merged result and cannot
            // reach the parent file — the `extends:` line would only
            // produce a spurious read diagnostic at load.
            docs.push((stem, strip_extends(&file.src), file.doc.clone()));
            for c in &file.doc.catalogs {
                let p = canon(
                    &file
                        .path
                        .parent()
                        .unwrap_or(std::path::Path::new("."))
                        .join(c),
                );
                if p.is_file() && !cat_paths.contains(&p) {
                    cat_paths.push(p);
                }
            }
        }
        for c in &manifest.forge.catalogs {
            let p = canon(&m_dir.join(c));
            if p.is_file() && !cat_paths.contains(&p) {
                cat_paths.push(p);
            }
        }
        if docs.is_empty() {
            eprintln!("forge: {} has no usable documents", app.name);
            rc = 1;
            continue;
        }
        // App identity: the base window's `meta:` wins, `forge.toml
        // [package]` falls back, the file stem is the last resort.
        let meta = |key: &str| {
            doc_meta(&window.doc, key)
                .or_else(|| docs.iter().find_map(|(_, _, d)| doc_meta(d, key)))
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        // The crate name: `[[apps]] name` or the window's stem, with the
        // project's package name keeping its claim on the default app.
        let name = if ai == 0 && !manifest.package.name.is_empty() {
            manifest.package.name.clone()
        } else {
            app.name.clone()
        };
        let title = meta("title").unwrap_or_else(|| {
            if manifest.package.title.is_empty() {
                name.replace('-', " ")
            } else {
                manifest.package.title.clone()
            }
        });
        let app_id = meta("id").unwrap_or_else(|| {
            if manifest.package.id.is_empty() {
                name.clone()
            } else {
                manifest.package.id.clone()
            }
        });
        let primary_stem = docs[0].0.clone();
        // Copy the docs next to the crate so include_str! paths are stable,
        // then emit src/{main,docs,store}.rs + Cargo.toml.
        let src_dir = out.join("src");
        let docs_dir = out.join("docs");
        if let Err(e) =
            std::fs::create_dir_all(&src_dir).and_then(|_| std::fs::create_dir_all(&docs_dir))
        {
            eprintln!("forge: cannot create {}: {e}", out.display());
            rc = 1;
            continue;
        }
        let mut entries = String::new();
        for (stem, src, _) in &docs {
            write(&docs_dir.join(format!("{stem}.forge.yaml")), src);
            entries += &format!("    ({stem:?}, include_str!(\"../docs/{stem}.forge.yaml\")),\n");
        }
        // Declared catalogs copy next to the docs and embed as
        // `docs::CATALOGS` rows — the generated crate validates standalone.
        let mut cat_entries = String::new();
        if !cat_paths.is_empty() {
            let cats_dir = out.join("catalogs");
            if let Err(e) = std::fs::create_dir_all(&cats_dir) {
                eprintln!("forge: cannot create {}: {e}", cats_dir.display());
                rc = 1;
                continue;
            }
            let mut used = std::collections::HashSet::new();
            for p in &cat_paths {
                let mut fname = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let mut n = 2;
                while !used.insert(fname.clone()) {
                    let stem = p
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .trim_end_matches(".catalog")
                        .to_owned();
                    fname = format!("{stem}-{n}.catalog.yaml");
                    n += 1;
                }
                match std::fs::read_to_string(p) {
                    Ok(s) => {
                        write(&cats_dir.join(&fname), &s);
                        cat_entries +=
                            &format!("    ({fname:?}, include_str!(\"../catalogs/{fname}\")),\n");
                    }
                    Err(e) => eprintln!("forge: cannot read catalog {}: {e}", p.display()),
                }
            }
        }
        write(
            &src_dir.join("docs.rs"),
            &DOCS_RS
                .replace("{ENTRIES}", &entries)
                .replace("{CATALOG_ROWS}", &cat_entries)
                .replace("{PRIMARY}", &primary_stem),
        );
        // The store: every doc's `state:` merges flat (bindings resolve
        // against one state object), first doc wins on colliding paths.
        let mut seed = serde_json::Map::new();
        let mut vars = String::new();
        for (stem, _, doc) in &docs {
            for (path, ty) in &doc.state {
                vars += &format!("    ({stem:?}, {path:?}, {ty:?}),\n");
                seed_path(&mut seed, path, decl_seed(ty));
            }
        }
        write(
            &src_dir.join("store.rs"),
            &STORE_RS.replace("{VARS}", &vars).replace(
                "{SEED}",
                &serde_json::to_string_pretty(&Json::Object(seed)).unwrap_or_default(),
            ),
        );
        write(
            &out.join("Cargo.toml"),
            &APP_TOML
                .replace("{NAME}", &name)
                .replace("{ROOT}", &root.display().to_string())
                .replace("{LIBS}", &libs)
                .replace("{LIB_DEPS}", &lib_deps.join("\n"))
                .replace("{BASE_FEATURE}", &format!("base-{}", base.id))
                .replace(
                    "{WIDGET_FEATURES}",
                    &widget_features(
                        docs.iter().map(|(_, _, d)| d),
                        &catalogs,
                        &base.id,
                        &declared_features(&manifest, base),
                    ),
                )
                .replace(
                    "{BASE_LIB_DEP}",
                    &format!("{} = \"{}\"", base.library_crate, base.library_version),
                )
                .replace(
                    "{BASE_GPUI_DEP}",
                    &if base.gpui_crate == base.library_crate {
                        String::new()
                    } else {
                        format!("{} = \"={}\"", base.gpui_crate, base.gpui_version)
                    },
                ),
        );
        if !base.toolchain.is_empty() {
            write(
                &out.join("rust-toolchain.toml"),
                &format!("[toolchain]\nchannel = \"{}\"\n", base.toolchain),
            );
        }
        // gpui-kit gets the full multi-doc main. Other bases get their
        // normal app_main with the docs/store modules appended for manual
        // wiring.
        let main = if base.id == "gpui-kit" {
            SKELETON_MAIN.to_string()
        } else {
            // Non-gpui-kit bases keep their single-doc app_main — it embeds
            // `../app.forge.yaml`, so the primary doc also lands at the root.
            if let Some((_, src, _)) = docs.iter().find(|(s, _, _)| s == &primary_stem) {
                write(&out.join("app.forge.yaml"), src);
            }
            format!(
                "{}\n// `forge skeleton` extras — the doc registry and merged\n// state store. Wire them in where this base's main needs them.\nmod docs;\nmod store;\n",
                app_main(&base.id)
            )
        };
        write(
            &src_dir.join("main.rs"),
            &main
                .replace("{APP_ID}", &app_id)
                .replace("{BASE_ID}", &doc_base)
                .replace("{TITLE}", &title)
                .replace("{LIB_USE}", &lib_uses.join("\n"))
                .replace("{LIB_REGISTER}", &lib_register.join("\n")),
        );
        if base.theme == "gpui-kit" {
            emit_themes(&root, &m_dir, &manifest, &out, &src_dir);
        }
        println!(
            "forge: skeleton {} — {} doc{} under docs/, `cargo run` inside it",
            out.display(),
            docs.len(),
            if docs.len() == 1 { "" } else { "s" },
        );
        for (stem, _, _) in &docs {
            println!("  docs::{stem}");
        }
    }
    rc
}

/// A `state:` entry's seed value — recognized type names get type defaults.
/// anything else is a literal (`sel: gpui-kit` seeds `"gpui-kit"`,
/// `count: 0` seeds `0`).
fn decl_seed(ty: &str) -> Json {
    match ty {
        "string" | "color" | "multiline" => Json::String(String::new()),
        "bool" | "boolean" => Json::Bool(false),
        "number" | "int" | "float" => Json::from(0),
        "list" | "array" => Json::Array(vec![]),
        "object" | "map" | "json" => Json::Object(serde_json::Map::new()),
        t if t.starts_with("enum") => t
            .strip_prefix("enum")
            .and_then(|s| s.strip_prefix('('))
            .and_then(|s| s.strip_suffix(')'))
            .and_then(|s| s.split('|').next())
            .map(|v| Json::String(v.trim().to_owned()))
            .unwrap_or(Json::Null),
        _ => ty
            .parse::<f64>()
            .map(Json::from)
            .ok()
            .or_else(|| match ty {
                "true" => Some(Json::Bool(true)),
                "false" => Some(Json::Bool(false)),
                _ => None,
            })
            .unwrap_or_else(|| Json::String(ty.to_owned())),
    }
}

/// Set `path`'s leaf inside `seed`, splitting on `.` into nested objects —
/// first writer wins, so colliding declarations keep the earliest doc's.
fn seed_path(seed: &mut serde_json::Map<String, Json>, path: &str, val: Json) {
    let mut cur = seed;
    let mut parts = path.split('.').peekable();
    while let Some(p) = parts.next() {
        if parts.peek().is_none() {
            cur.entry(p.to_owned()).or_insert(val);
            return;
        }
        cur = match cur
            .entry(p.to_owned())
            .or_insert_with(|| Json::Object(serde_json::Map::new()))
        {
            Json::Object(m) => m,
            _ => return, // a scalar already claimed this prefix
        };
    }
}

/// Recursive directory copy for bundling `assets.dir`.
fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let dest = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// Bundles theme JSONs into a gpui-kit app crate: the workspace `themes/`
/// catalog first, then the project's `[themes] dir` (or `<manifest>/themes`
/// by convention). Project files overwrite same-named shipped ones, so a
/// project can restyle a stock theme by name. Emits the `themes/` copies
/// and `src/themes.rs` with an `include_str!` row per file.
fn emit_themes(root: &Path, m_dir: &Path, manifest: &ForgeToml, out_dir: &Path, src_dir: &Path) {
    let themes_out = out_dir.join("themes");
    let _ = std::fs::create_dir_all(&themes_out);
    let project_themes = if manifest.themes.dir.is_empty() {
        m_dir.join("themes")
    } else {
        m_dir.join(&manifest.themes.dir)
    };
    let mut theme_list = Vec::new();
    for dir_in in [root.join("themes"), project_themes] {
        let Ok(entries) = std::fs::read_dir(&dir_in) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.ends_with(".json")
                && std::fs::copy(e.path(), themes_out.join(&name)).is_ok()
                && !theme_list.contains(&name)
            {
                theme_list.push(name);
            }
        }
    }
    let themes_rs = format!(
        "pub const THEMES: &[(&str, &str)] = &[\n{}\n];\n",
        theme_list
            .iter()
            .map(|n| format!(
                "    ({:?}, include_str!(\"../themes/{}\")),",
                n.trim_end_matches(".json"),
                n
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
    write(&src_dir.join("themes.rs"), &themes_rs);
}

#[cfg(test)]
mod tests {
    use super::lib_wiring;
    use std::path::Path;

    /// Every catalog-advertised library id resolves to build wiring —
    /// a missing arm means `forge build` silently drops the `use:` import.
    #[test]
    fn lib_wiring_covers_registered_libraries() {
        let root = Path::new("/repo");
        for (id, dep, import) in [
            ("ely-core", "forge-lib-ely", "use forge_lib_ely::Ely;"),
            ("base-gpui", "forge-lib-base", "use forge_lib_base::Base;"),
            (
                "adabraka",
                "forge-lib-adabraka",
                "use forge_lib_adabraka::Adabraka;",
            ),
            ("gpui-flow", "forge-lib-flow", "use forge_lib_flow::Flow;"),
            (
                "template-lib",
                "forge-lib-template",
                "use forge_lib_template::Template;",
            ),
            (
                "gpui-video-player",
                "forge-lib-video",
                "use forge_lib_video::VideoPlayer;",
            ),
            ("gpui-pdf", "forge-lib-zorite", "use forge_lib_zorite::Pdf;"),
            (
                "gpui-whiteboard",
                "forge-lib-zorite",
                "use forge_lib_zorite::Whiteboard;",
            ),
            (
                "ratex-gpui",
                "forge-lib-zorite",
                "use forge_lib_zorite::Math;",
            ),
            ("gpui-apple-hig", "forge-lib-hig", "use forge_lib_hig::Hig;"),
            (
                "ferrum-flow",
                "forge-lib-guise",
                "use forge_lib_guise::Ferrum;",
            ),
            (
                "rhythm-gpui",
                "forge-lib-guise",
                "use forge_lib_guise::Rhythm;",
            ),
            (
                "gpui-symbols",
                "forge-lib-guise",
                "use forge_lib_guise::Symbols;",
            ),
        ] {
            let Some((dep_line, use_line, register)) = lib_wiring(id, root, "gpui-kit") else {
                panic!("{id} has no wiring");
            };
            assert!(dep_line.contains(dep), "{id}: {dep_line}");
            assert_eq!(use_line, import, "{id}");
            assert!(register.contains("register_library"), "{id}: {register}");
        }
        assert!(lib_wiring("no-such-lib", root, "gpui-kit").is_none());
    }
}
