#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
//! `forge-preview` — an out-of-process preview host for a Forge document.
//!
//! One host per component-system base (#97): Studio spawns the binary for the
//! document's base and talks JSON-RPC-ish lines on stdin/stdout — the base's
//! own GPUI graph renders in this process, so bases on foreign pins (vanilla
//! gpui 0.2, Bezel, adabraka) are each a host binary, not a linked adapter.
//!
//! Protocol (newline-delimited JSON on stdin):
//!   {"cmd":"load","doc":"<path>"}      → renders the document
//!   {"cmd":"source","src":"<yaml>"}    → live-synced source
//!   {"cmd":"pick","on":<bool>}         → element-picker mode
//!   {"cmd":"place","on":<bool>}        → click-to-place mode
//!   {"cmd":"dnd","on":<bool>}          → node drags / drop targets
//!   {"cmd":"select","path":"<path>"}   → mirrors Studio's outline selection
//!   {"cmd":"theme","name":"<name>"}    → applies a registry theme by name
//!   {"cmd":"theme","dark":<bool>}      → light/dark mode with current theme
//!   {"cmd":"raise"}                    → focuses the host window
//!   {"cmd":"quit"}                     → exits
//! stdout replies:
//!   {"event":"ready","base":"<id>"}
//!   {"event":"diagnostics","items":[...]}
//!   {"event":"call","call":"name(args)"}  — a hook fired in the previewed doc
//!   {"event":"state","state":{...}}       — the view state after a write

use gpui_forge_runtime::check;
use gpui_forge_runtime::render::ForgeView;
use gpui_kit::component::theme::{Theme, ThemeColor, ThemeMode, ThemeRegistry};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use std::sync::mpsc;

mod embedded_themes {
    include!(concat!(env!("OUT_DIR"), "/themes.rs"));
}
mod protocol;
use protocol::{HostMsg, emit, spawn_reader};

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    // Control channel — stdin JSON lines → the render thread.
    let (tx, rx) = mpsc::channel::<HostMsg>();
    spawn_reader(tx);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // Same theme catalog as Studio — `theme` commands resolve
            // names against the embedded set, so installed hosts list
            // more than the two bundled defaults.
            for content in embedded_themes::THEMES {
                let _ = ThemeRegistry::global_mut(cx).load_themes_from_str(content);
            }
            let bounds = Bounds::centered(None, size(px(800.0), px(600.0)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    app_id: Some("forge-preview".into()),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Forge Preview".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                cx,
                move |_, cx| {
                    cx.new(move |cx| {
                        let mut view = ForgeView::new(check::catalogs());
                        // Same adapter set as the Studio shell — `alias.Name`
                        // elements render in the remote preview too.
                        view.register_library(forge_lib_ely::Ely::new());
                        view.register_library(forge_lib_video::VideoPlayer::new());
                        view.register_library(forge_lib_zorite::Pdf::new());
                        view.register_library(forge_lib_zorite::Whiteboard::new());
                        view.register_library(forge_lib_zorite::Math::new());
                        view.register_library(forge_lib_hig::Hig::new());
                        view.register_library(forge_lib_base::Base::new());
                        view.register_library(forge_lib_flow::Flow::new());
                        view.register_library(forge_lib_adabraka::Adabraka::new());
                        // Node drags/drop targets match Studio's embedded preview.
                        view.set_dnd(true, cx);
                        // Everything the view would tell an in-process host —
                        // fired hooks and state writes — goes out over stdout.
                        // Studio sees pick/drop/doc events exactly like the
                        // embedded `forge.Preview` sinks deliver them.
                        view.set_sinks(
                            std::rc::Rc::new(|call, _, _| {
                                emit(json!({"event":"call","call": call}));
                            }),
                            std::rc::Rc::new(|state, _, _| {
                                emit(json!({"event":"state","state": state}));
                            }),
                        );
                        // `forge drive` (#191): FORGE_DRIVE binds the
                        // automation socket. `view.drive` turns on zone
                        // recording so `tree` replies carry bounds.
                        let drive = gpui_forge_runtime::drive::listen("forge-preview");
                        if drive.is_some() {
                            view.drive = true;
                        }
                        // Control channel polled on a timer — doc syncs and
                        // quit commands arrive after window creation too.
                        cx.spawn(async move |view, cx| {
                            // `drive` keeps the listener alive for the app's
                            // lifetime — its `Drop` removes the discovery file.
                            let _drive = drive;
                            loop {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(50))
                                    .await;
                                let mut msgs = Vec::new();
                                while let Ok(m) = rx.try_recv() {
                                    msgs.push(m);
                                }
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
                                if msgs.is_empty() {
                                    continue;
                                }
                                let mut quit = false;
                                let _ = view.update(cx, |view: &mut ForgeView, cx| {
                                    for msg in msgs.drain(..) {
                                        match msg {
                                            HostMsg::Source { src, dir } => {
                                                if let Some(dir) = dir {
                                                    view.set_base_dir(dir);
                                                }
                                                let catalogs = view.catalogs.clone();
                                                let (doc, diags) = check::check(
                                                    &src,
                                                    gpui_forge_runtime::base::BASE_ID,
                                                    &catalogs,
                                                );
                                                emit(json!({"event":"diagnostics","items":
                                                check::diagnostics_json(&diags)}));
                                                if let Some(doc) = doc {
                                                    // `meta.title` names the
                                                    // window — the identity the
                                                    // skeleton bakes into its
                                                    // app template.
                                                    if let Some(title) = doc
                                                        .meta
                                                        .iter()
                                                        .find(|(k, _)| k == "title")
                                                        .map(|(_, v)| v.clone())
                                                        && !title.is_empty()
                                                        && let Some(h) = cx.windows().first()
                                                    {
                                                        let _ = h.update(cx, |_, w, _| {
                                                            w.set_window_title(&title)
                                                        });
                                                    }
                                                    view.set_document(doc, cx);
                                                }
                                            }
                                            HostMsg::Pick(on) => view.set_pick(on, cx),
                                            HostMsg::Place(on) => view.set_placing(on, cx),
                                            HostMsg::Dnd(on) => view.set_dnd(on, cx),
                                            HostMsg::Select(path) => view.update_state(
                                                &gpui_forge_runtime::forge_spec::value::parse_path(
                                                    "document.selected",
                                                )
                                                .unwrap(),
                                                serde_json::Value::String(path),
                                                cx,
                                            ),
                                            HostMsg::StateBatch(writes) => {
                                                use gpui_forge_runtime::forge_spec::value::parse_path;
                                                let writes: Vec<_> = writes
                                                    .iter()
                                                    .filter_map(|(k, v)| {
                                                        parse_path(k).ok().map(|p| (p, v.clone()))
                                                    })
                                                    .collect();
                                                view.update_state_batch(&writes, cx);
                                            }
                                            HostMsg::Error { token, message } => {
                                                view.push_error(&token, &message, cx);
                                            }
                                            HostMsg::Theme { name, dark, colors } => {
                                                let config = name.as_deref().and_then(|n| {
                                                    ThemeRegistry::global(cx)
                                                        .themes()
                                                        .get(n)
                                                        .cloned()
                                                });
                                                match config {
                                                    Some(config) => Theme::update(cx, |t| {
                                                        t.apply_config(&config)
                                                    }),
                                                    // The wire palette *is*
                                                    // ThemeColor's schema — an
                                                    // exact color match even
                                                    // when the name doesn't
                                                    // resolve in this host's
                                                    // registry.
                                                    None => {
                                                        match serde_json::from_value::<ThemeColor>(
                                                            serde_json::Value::Object(colors),
                                                        ) {
                                                            Ok(colors) => Theme::update(cx, |t| {
                                                                t.colors = colors;
                                                            }),
                                                            Err(_) => Theme::change(
                                                                if dark {
                                                                    ThemeMode::Dark
                                                                } else {
                                                                    ThemeMode::Light
                                                                },
                                                                None,
                                                                cx,
                                                            ),
                                                        }
                                                    }
                                                }
                                            }
                                            HostMsg::OpenWindow { name } => {
                                                view.open_doc_windows(name.as_deref(), cx);
                                            }
                                            HostMsg::Raise => {
                                                // Deferred — a window update from
                                                // inside the entity update would
                                                // hit the leased slot.
                                                cx.defer(|cx| {
                                                    for handle in cx.windows() {
                                                        let _ = handle
                                                            .update(cx, |_, window, _| {
                                                                window.activate_window()
                                                            });
                                                    }
                                                });
                                            }
                                            HostMsg::FrameRect { x, y, w, h, .. } => {
                                                // #120 — the X11 escape for
                                                // position: `HasWindowHandle`
                                                // gives the XID, `x11rb` moves it.
                                                #[cfg(not(target_os = "linux"))]
                                                let _ = (x, y);
                                                cx.defer(move |cx| {
                                                    for handle in cx.windows() {
                                                        let _ =
                                                            handle.update(cx, |_, window, _| {
                                                                window.resize(gpui_kit::size(
                                                                    gpui_kit::px(w as f32),
                                                                    gpui_kit::px(h as f32),
                                                                ));
                                                                #[cfg(target_os = "linux")]
                                                                x11_move(window, x, y);
                                                            });
                                                    }
                                                });
                                            }
                                            // `key`/`mouse` commands are for terminal hosts —
                                            // windowed hosts get input from the window system.
                                            HostMsg::Key(_) | HostMsg::Mouse { .. } => {}
                                            HostMsg::Quit => quit = true,
                                        }
                                    }
                                });
                                if quit {
                                    cx.update(|cx| cx.quit());
                                    return;
                                }
                            }
                        })
                        .detach();
                        view
                    })
                },
            )
            .expect("failed to open preview window");
        });
}

/// #120 Phase 1 — the X11 position escape: `PlatformWindow` has no
/// `set_position`, but `HasWindowHandle` gives the XID. `x11rb` moves it.
#[cfg(target_os = "linux")]
fn x11_move(window: &mut gpui_kit::Window, x: f64, y: f64) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt};
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let Some(xid) = (match handle.as_raw() {
        RawWindowHandle::Xcb(h) => Some(h.window.get()),
        RawWindowHandle::Xlib(h) => Some(h.window as u32),
        _ => None,
    }) else {
        return;
    };
    if let Ok((conn, _)) = x11rb::connect(None) {
        let aux = ConfigureWindowAux::new().x(x as i32).y(y as i32);
        let _ = conn.configure_window(xid, &aux);
        let _ = conn.flush();
    }
}
