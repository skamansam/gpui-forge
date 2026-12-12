#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
//! `forge-preview-bezel` — the out-of-process preview host for the bezel base
//! (crates.io bezel-gpui + bezel-ui). Same wire protocol as `forge-preview`.
//! Studio spawns this binary for `base: bezel` documents (#96).

use bezel::gpui::prelude::*;
use bezel::gpui::*;
use gpui_forge_runtime::check;
use gpui_forge_runtime::render::ForgeView;
use serde_json::json;
use std::sync::mpsc;

mod protocol;
use protocol::{HostMsg, emit, spawn_reader};

fn main() {
    gpui_forge_runtime::ensure_main_stack();
    // Control channel — stdin JSON lines → the render thread.
    let (tx, rx) = mpsc::channel::<HostMsg>();
    spawn_reader(tx);

    Application::with_platform(bezel::gpui_platform::current_platform(false)).run(move |cx| {
        let bounds = Bounds::centered(None, size(px(800.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                app_id: Some("forge-preview-bezel".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Forge Preview · bezel".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(move |cx| {
                    let mut view = ForgeView::new(check::catalogs());
                    view.set_dnd(true, cx);
                    // Fired hooks and state writes go out over stdout — same
                    // contract as the gpui-kit host.
                    view.set_sinks(
                        std::rc::Rc::new(|call, _, _| {
                            emit(json!({"event":"call","call": call}));
                        }),
                        std::rc::Rc::new(|state, _, _| {
                            emit(json!({"event":"state","state": state}));
                        }),
                    );
                    cx.spawn(async move |view, cx| {
                        loop {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(50))
                                .await;
                            let mut msgs = Vec::new();
                            while let Ok(m) = rx.try_recv() {
                                msgs.push(m);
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
                                        HostMsg::Error { token, message } => {
                                            view.push_error(&token, &message, cx);
                                        }
                                        HostMsg::Theme { dark, .. } => {
                                            // bezel's appearance is a global
                                            // dark/light toggle only — it has no
                                            // custom-color API to map the wire
                                            // palette onto.
                                            if dark {
                                                bezel::theme::appearance::init(
                                                    bezel::theme::appearance::AppearanceMode::Dark,
                                                    cx,
                                                );
                                            } else {
                                                bezel::theme::appearance::init(
                                                    bezel::theme::appearance::AppearanceMode::Light,
                                                    cx,
                                                );
                                            }
                                        }
                                        HostMsg::Raise => {
                                            cx.defer(|cx| {
                                                for handle in cx.windows() {
                                                    let _ = handle.update(cx, |_, window, _| {
                                                        window.activate_window()
                                                    });
                                                }
                                            });
                                        }
                                        HostMsg::FrameRect { x, y, w, h, .. } => {
                                            // #120 Phase 1 — PlatformWindow only
                                            // exposes `resize`. Size the host
                                            // window to the canvas slot.
                                            cx.defer(move |cx| {
                                                for handle in cx.windows() {
                                                    let _ = handle.update(cx, |_, window, _| {
                                                        window.resize(::bezel::gpui::size(
                                                            ::bezel::gpui::px(w as f32),
                                                            ::bezel::gpui::px(h as f32),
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
                                        // `open-window` is gpui-kit-only — the
                                        // bezel host has no window factory.
                                        HostMsg::OpenWindow { .. } => {}
                                        HostMsg::Quit => quit = true,
                                    }
                                }
                            });
                            if quit {
                                let _ = cx.update(|cx| cx.quit());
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

/// #120 — the X11 position escape for position (PlatformWindow only has
/// `resize`). `HasWindowHandle` gives the XID, `x11rb` moves the window.
#[cfg(target_os = "linux")]
fn x11_move(window: &mut ::bezel::gpui::Window, x: f64, y: f64) {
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
