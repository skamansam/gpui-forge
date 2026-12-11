//! WASM canvas for the iced base — `iced::application` with the twin's
//! `view()`/`update()` split, the same `forgeHook`/`forgeState` JS contract
//! as the gpui-kit canvas (#99).

use forge_spec::catalog::Catalog;
use gpui_forge_runtime::check;
use gpui_forge_runtime::render::{ForgeView, Message as ForgeMessage};
use iced::futures::channel::mpsc;
use iced::{Element, Subscription, Task};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

pub const BASE: &str = "iced";

thread_local! {
    static CATALOGS: Vec<Catalog> = check::catalogs();
    // The JS exports feed the running app through this channel. `ForgeView`
    // moves into `App` at boot, so an mpsc subscription is the only way
    // documents, state and hook fires reach it.
    static FEED_TX: RefCell<Option<mpsc::UnboundedSender<Feed>>> = const { RefCell::new(None) };
    static FEED_RX: RefCell<Option<mpsc::UnboundedReceiver<Feed>>> = const { RefCell::new(None) };
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = globalThis, js_name = forgeHook)]
    fn forge_hook(call: &str);
    #[wasm_bindgen(js_namespace = globalThis, js_name = forgeState)]
    fn forge_state(json: &str);
    #[wasm_bindgen(js_namespace = globalThis, js_name = forgeReady)]
    fn forge_ready();
}

#[cfg(not(target_family = "wasm"))]
fn forge_hook(_: &str) {}
#[cfg(not(target_family = "wasm"))]
fn forge_state(_: &str) {}
#[cfg(not(target_family = "wasm"))]
fn forge_ready() {}

#[derive(Debug, Clone)]
enum Feed {
    Document(forge_spec::Document),
    State(serde_json::Value),
    StateBatch(Vec<(forge_spec::Path, serde_json::Value)>),
    Fire(String, Vec<String>),
    Error(String, String),
    Theme(iced::Theme),
}

#[derive(Debug, Clone)]
enum Message {
    Forge(ForgeMessage),
    Feed(Feed),
    Tick,
}

struct App {
    view: ForgeView,
    theme: iced::Theme,
}

impl App {
    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Forge(m) => self.view.update(m),
            Message::Feed(feed) => match feed {
                Feed::Document(doc) => {
                    self.view.set_document(doc);
                }
                Feed::State(state) => self.view.set_state(state),
                Feed::StateBatch(writes) => self.view.update_state_batch(&writes),
                Feed::Fire(name, args) => self.view.fire_call(&name, args),
                Feed::Error(token, message) => self.view.push_error(&token, &message),
                Feed::Theme(theme) => {
                    self.theme = theme.clone();
                    self.view.theme = theme;
                }
            },
            Message::Tick => {}
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        self.view.view().map(Message::Forge)
    }
}

/// Starts the iced canvas — iced renders into its own compositor surface.
#[wasm_bindgen]
pub fn start(_dark: bool, _assets: String) {
    console_error_panic_hook::set_once();
    let (tx, rx) = mpsc::unbounded();
    FEED_TX.with(|t| *t.borrow_mut() = Some(tx));
    FEED_RX.with(|r| *r.borrow_mut() = Some(rx));
    // iced 0.14 — `application` takes the boot fn directly and `run_with`
    // folded into it. The title moved to a builder method.
    iced::application(
        || {
            let mut view = ForgeView::new(CATALOGS.with(|c| c.clone()));
            view.set_sinks(
                Rc::new(|call, _| forge_hook(call)),
                Rc::new(|state, _| forge_state(&serde_json::to_string(state).unwrap_or_default())),
            );
            // The wasm platform has no system fonts — load the canvas's bundled
            // faces so text glyphs rasterize.
            let fonts = Task::batch([
                iced::font::load(include_bytes!("../fonts/Inter-Regular.ttf").as_slice()).discard(),
                iced::font::load(include_bytes!("../fonts/IBMPlexSans-Regular.ttf").as_slice())
                    .discard(),
                iced::font::load(include_bytes!("../fonts/JetBrainsMono-Regular.ttf").as_slice())
                    .discard(),
            ]);
            (
                App {
                    view,
                    theme: iced::Theme::Dark,
                },
                Task::batch([fonts, Task::done(Message::Tick)]),
            )
        },
        App::update,
        App::view,
    )
    .title("Forge Preview · iced")
    .theme(|app: &App| app.theme.clone())
    .subscription(|_| {
        Subscription::run(|| {
            FEED_RX
                .with(|r| r.borrow_mut().take())
                .expect("feed receiver")
        })
        .map(Message::Feed)
    })
    .run()
    .ok();
    forge_ready();
}

/// Reads, validates and (when it parses) renders `yaml`. Diagnostics as JSON —
/// the same `render` contract the canvas page calls on every base.
#[wasm_bindgen]
pub fn render(yaml: &str) -> String {
    let catalogs = CATALOGS.with(|c| c.clone());
    let (doc, diagnostics) = check::check(yaml, BASE, &catalogs);
    if let Some(doc) = doc {
        feed(Feed::Document(doc));
    }
    check::to_json(&diagnostics)
}

/// Replaces the view state that bindings read from and write to — the page
/// calls this `set_state` on every base.
#[wasm_bindgen]
pub fn set_state(json: &str) {
    if let Ok(state) = serde_json::from_str(json) {
        feed(Feed::State(state));
    }
}

/// Applies several state writes in one batch — `{"path.to.key": value}`.
#[wasm_bindgen]
pub fn update_state_batch(json: &str) {
    use forge_spec::value::parse_path;
    if let Ok(obj) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(json) {
        let writes: Vec<(forge_spec::Path, serde_json::Value)> = obj
            .into_iter()
            .filter_map(|(k, v)| parse_path(&k).ok().map(|p| (p, v)))
            .collect();
        feed(Feed::StateBatch(writes));
    }
}

/// The page calls this after a render — iced repaints on its own scheduler.
#[wasm_bindgen]
pub fn refresh() {}

/// The page calls this on theme toggles.
#[wasm_bindgen]
pub fn set_theme(dark: bool) {
    feed(Feed::Theme(if dark {
        iced::Theme::Dark
    } else {
        iced::Theme::Light
    }));
}

/// Maps a gpui-kit theme variant name onto iced's builtin themes. The
/// playground's theme editor posts theme files. The iced canvas picks the
/// closest builtin by name, or falls back to the variant's mode.
fn builtin_theme(name: &str, dark: bool) -> iced::Theme {
    let n = name.to_lowercase();
    let find = |needle: &str| n.contains(needle);
    if find("frapp") {
        iced::Theme::CatppuccinFrappe
    } else if find("macchiato") {
        iced::Theme::CatppuccinMacchiato
    } else if find("mocha") {
        iced::Theme::CatppuccinMocha
    } else if find("latte") {
        iced::Theme::CatppuccinLatte
    } else if find("nord") {
        iced::Theme::Nord
    } else if find("dracula") {
        iced::Theme::Dracula
    } else if find("solarized") {
        if dark {
            iced::Theme::SolarizedDark
        } else {
            iced::Theme::SolarizedLight
        }
    } else if find("gruvbox") {
        if dark {
            iced::Theme::GruvboxDark
        } else {
            iced::Theme::GruvboxLight
        }
    } else if find("tokyo") && find("storm") {
        iced::Theme::TokyoNightStorm
    } else if find("tokyo") {
        if dark {
            iced::Theme::TokyoNight
        } else {
            iced::Theme::TokyoNightLight
        }
    } else if find("oxocarbon") {
        iced::Theme::Oxocarbon
    } else if find("ferra") {
        iced::Theme::Ferra
    } else if find("moonfly") {
        iced::Theme::Moonfly
    } else if find("nightfly") {
        iced::Theme::Nightfly
    } else if dark {
        iced::Theme::Dark
    } else {
        iced::Theme::Light
    }
}

/// The theme editor posts a gpui-kit theme file or a single variant —
/// iced picks the closest builtin theme by name and mode.
#[wasm_bindgen]
pub fn apply_theme_json(json: &str) -> Result<(), JsValue> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let variant = value["themes"]
        .as_array()
        .and_then(|ts| ts.first())
        .unwrap_or(&value);
    let name = variant["name"].as_str().unwrap_or("");
    let dark = variant["mode"].as_str() == Some("dark");
    feed(Feed::Theme(builtin_theme(name, dark)));
    Ok(())
}

/// Fires a `on click:`/`on change:` call by name — the host's inspector.
#[wasm_bindgen]
pub fn fire(name: &str, args: &str) {
    feed(Feed::Fire(
        name.to_owned(),
        args.split(',').map(|s| s.trim().to_owned()).collect(),
    ));
}

/// Pushes a host error into the document — fires `on error:` bindings on
/// the `token:`-matched node, else the root's (#180).
#[wasm_bindgen]
pub fn push_error(token: &str, message: &str) {
    feed(Feed::Error(token.to_owned(), message.to_owned()));
}

/// The bundled catalog, for palettes and inspectors on the page.
#[wasm_bindgen]
pub fn catalog_yaml() -> String {
    include_str!("../../../catalogs/iced.catalog.yaml").to_owned()
}

fn feed(msg: Feed) {
    FEED_TX.with(|t| {
        if let Some(tx) = t.borrow_mut().as_mut() {
            // Unbounded — a render burst queues instead of dropping.
            let _ = tx.unbounded_send(msg);
        }
    });
}
