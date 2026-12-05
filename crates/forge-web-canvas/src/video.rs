//! `video.*` on the wasm canvas — `video.Player` syncs a DOM `<video>`
//! overlay to the element's painted bounds. GStreamer is native-only, so the
//! browser decodes instead. `index.html` sweeps overlays the current doc no
//! longer paints, using the `data-stamp` timestamp each paint refreshes.

use gpui_forge_runtime::base::kit::*;
use gpui_forge_runtime::forge_spec::catalog::{self, Catalog};
use gpui_forge_runtime::forge_spec::{Node, Value};
use gpui_forge_runtime::render::{ForgeLibrary, ForgeView, get_path};
use std::sync::OnceLock;
#[cfg(target_family = "wasm")]
use wasm_bindgen::{JsCast, JsValue};

/// `video.*` adapter — register with `view.register_library(Video)`.
pub struct Video;

impl ForgeLibrary for Video {
    fn alias(&self) -> &'static str {
        "video"
    }

    fn catalog(&self) -> Option<&Catalog> {
        static CAT: OnceLock<Catalog> = OnceLock::new();
        Some(CAT.get_or_init(|| {
            catalog::from_yaml(include_str!("../../../catalogs/video.catalog.yaml"))
                .expect("video catalog parses")
        }))
    }

    fn render(
        &self,
        node: &Node,
        key: &str,
        view: &ForgeView,
        _window: &mut Window,
        _cx: &mut Context<ForgeView>,
    ) -> Option<AnyElement> {
        match node.element.name.as_str() {
            "Player" => {
                let src = prop_str(node, "src", view)?;
                // Doc-controlled URL — keep it to schemes a <video> can
                // fully use: http(s), blob: and relative paths.
                if !allowed_src(&src) {
                    return None;
                }
                let playing = prop_bool(node, "playing", view, true);
                let volume = prop_num(node, "volume", view).unwrap_or(1.0);
                let muted = prop_bool(node, "muted", view, false);
                let looping = prop_bool(node, "looping", view, false);
                let id = format!("forge-video-{}", sanitize(key));
                let mut el = canvas(
                    |bounds, _, _| bounds,
                    move |bounds, _, _, _| {
                        sync_overlay(&id, &src, bounds, playing, volume, muted, looping);
                    },
                );
                if let Some(w) = prop_num(node, "width", view).filter(|v| v.is_finite()) {
                    el = el.w(px(w as f32));
                }
                if let Some(h) = prop_num(node, "height", view).filter(|v| v.is_finite()) {
                    el = el.h(px(h as f32));
                }
                Some(el.into_any_element())
            }
            _ => None,
        }
    }
}

/// Create or move the `<video>` overlay to `bounds`. Called every paint so
/// resizes track live. `data-stamp` proves the node still exists — a render
/// that drops the player stops stamping and `index.html` removes it.
#[cfg(target_family = "wasm")]
fn sync_overlay(
    id: &str,
    src: &str,
    bounds: Bounds<Pixels>,
    playing: bool,
    volume: f64,
    muted: bool,
    looping: bool,
) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let el = match document.get_element_by_id(id) {
        Some(el) => el,
        None => {
            let Ok(el) = document.create_element("video") else {
                return;
            };
            el.set_id(id);
            el.set_attribute("data-forge-video", "1").ok();
            el.set_attribute("playsinline", "").ok();
            if let Some(body) = document.body() {
                body.append_child(&el).ok();
            }
            el
        }
    };
    let video: &web_sys::HtmlVideoElement = el.unchecked_ref();
    if video.get_attribute("src").as_deref() != Some(src) {
        video.set_src(src);
    }
    video.set_loop(looping);
    video.set_muted(muted);
    if volume.is_finite() {
        video.set_volume(volume.clamp(0.0, 1.0));
    }
    let stamp = web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or_default();
    let style = format!(
        "position:fixed;left:{}px;top:{}px;width:{}px;height:{}px;\
         z-index:10;background:#000;object-fit:fill;",
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    );
    if el.get_attribute("style").as_deref() != Some(style.as_str()) {
        el.set_attribute("style", &style).ok();
    }
    el.set_attribute("data-stamp", &stamp.to_string()).ok();
    // Call play()/pause() only on a transition — each paint would otherwise
    // allocate a fresh catch closure.
    let want = if playing { "1" } else { "0" };
    if el.get_attribute("data-playing").as_deref() != Some(want) {
        el.set_attribute("data-playing", want).ok();
        if playing {
            if let Ok(promise) = video.play() {
                // An unmuted autoplay rejects on a strict policy — swallow it.
                REJECT.with(|f| {
                    let _ = promise.catch(f);
                });
            }
        } else {
            let _ = video.pause();
        }
    }
}

#[cfg(target_family = "wasm")]
thread_local! {
    /// One shared rejection handler — allocating a fresh `Closure` per
    /// `play()` leaked one per call.
    static REJECT: wasm_bindgen::closure::Closure<dyn FnMut(JsValue)> =
        wasm_bindgen::closure::Closure::new(|_| ());
}

#[cfg(not(target_family = "wasm"))]
fn sync_overlay(
    _id: &str,
    _src: &str,
    _bounds: Bounds<Pixels>,
    _playing: bool,
    _volume: f64,
    _muted: bool,
    _looping: bool,
) {
}

/// HTML5 ids only ban whitespace — keep key characters verbatim so `a/b`
/// and `a-b` never collide onto one element.
fn sanitize(key: &str) -> String {
    key.chars()
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .collect()
}

/// Schemes a `<video>` element can usefully load — http(s), blob: and
/// relative paths. `data:`/`javascript:`/`file:` stay out.
fn allowed_src(src: &str) -> bool {
    if !src.contains(':') {
        return true;
    }
    src.starts_with("http://") || src.starts_with("https://") || src.starts_with("blob:")
}

fn prop<'a>(node: &'a Node, name: &str) -> Option<&'a Value> {
    node.props.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn prop_str(node: &Node, name: &str, view: &ForgeView) -> Option<String> {
    match prop(node, name)? {
        Value::String(s) | Value::Enum(s) => Some(s.clone()),
        Value::Number { value, .. } => Some(value.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Binding { path, .. } => get_path(view.state(), path).map(|j| match j {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }),
        _ => None,
    }
}

fn prop_bool(node: &Node, name: &str, view: &ForgeView, fallback: bool) -> bool {
    match prop(node, name) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Binding { path, .. }) => get_path(view.state(), path)
            .and_then(|j| j.as_bool())
            .unwrap_or(fallback),
        _ => fallback,
    }
}

fn prop_num(node: &Node, name: &str, view: &ForgeView) -> Option<f64> {
    match prop(node, name) {
        Some(Value::Number { value, .. }) => Some(*value),
        Some(Value::Binding { path, .. }) => get_path(view.state(), path).and_then(|j| j.as_f64()),
        _ => None,
    }
}
