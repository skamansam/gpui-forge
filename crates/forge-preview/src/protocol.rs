//! Shared wire protocol for every `forge-preview-<base>` host — newline-delimited
//! JSON on stdin/stdout, identical regardless of which GPUI graph renders.
//! Each host main maps `HostMsg` onto its own view/theme/window calls.

use serde_json::json;
use std::io::{BufRead, Write};
use std::sync::mpsc;

/// Commands Studio sends the host (see each binary's doc comment for the wire
/// shape).
pub enum HostMsg {
    Source {
        src: String,
        dir: Option<std::path::PathBuf>,
    },
    Pick(bool),
    Place(bool),
    Dnd(bool),
    Select(String),
    /// Batched state writes — `{"cmd":"state-batch","writes":{"a.b":1}}`.
    /// One sink call and one render for the whole batch.
    #[allow(dead_code)] // not every host maps it yet
    StateBatch(Vec<(String, serde_json::Value)>),
    /// A host-side error pushed into the document — fires `on error:`
    /// bindings on the `token:`-matched node, else the root's (#180).
    /// `{"cmd":"error","token":"<etag>","message":"<what happened>"}`.
    #[allow(dead_code)] // not every host maps it yet
    Error {
        token: String,
        message: String,
    },
    Theme {
        /// `dead_code`: protocol.rs compiles into every host binary — each
        /// host reads the fields it can map.
        #[allow(dead_code)]
        name: Option<String>,
        dark: bool,
        /// The sender's resolved palette as `{semantic-name: "#rrggbbaa"}` —
        /// hosts that can't resolve a Forge theme *name* can still paint with
        /// its actual colors. Empty when the sender has no palette.
        #[allow(dead_code)]
        colors: serde_json::Map<String, serde_json::Value>,
    },
    /// Open the `windows:` decls (#176) — `{"cmd":"open-window"}` opens
    /// all, `{"cmd":"open-window","name":"inspector"}` just that profile.
    #[allow(dead_code)] // only the gpui-kit host maps it yet
    OpenWindow {
        name: Option<String>,
    },
    Raise,
    /// #120 Phase 1 — the canvas slot's screen-space bounds. The host
    /// floats its window over them (fake-embed).
    #[allow(dead_code)]
    FrameRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        /// #156 — the sender's measured grid, when it knows its cell
        /// metrics. Present beats the host's own px-per-cell guess.
        cols: Option<u16>,
        rows: Option<u16>,
    },
    /// A logical key the sender forwards. Terminal hosts spawned by Studio
    /// have no `/dev/tty` to read, so keystrokes ride the wire as names
    /// (`"Tab"`, `"Enter"`, `"a"`, …).
    #[allow(dead_code)] // read only by hosts with no window-system input
    Key(String),
    /// A mouse event the sender forwards — `kind` is `down`, `up`,
    /// `scroll-up` or `scroll-down`, `col`/`row` zero-based cells.
    #[allow(dead_code)] // read only by hosts with no window-system input
    Mouse {
        kind: String,
        col: u16,
        row: u16,
    },
    Quit,
}

/// Parse a `#rrggbb`/`#rrggbbaa` wire color into floats — hosts convert into
/// their own color type from here.
#[allow(dead_code)] // protocol.rs compiles into every host binary — not all map colors.
pub fn parse_color(s: &str) -> Option<(f32, f32, f32, f32)> {
    let s = s.strip_prefix('#').unwrap_or(s);
    let v = u32::from_str_radix(s, 16).ok()?;
    let byte = |shift: u32| ((v >> shift) & 0xff) as f32 / 255.0;
    match s.len() {
        6 => Some((byte(16), byte(8), byte(0), 1.0)),
        8 => Some((byte(24), byte(16), byte(8), byte(0))),
        _ => None,
    }
}

/// `colors` lookup by Forge semantic name, parsed — `None` when absent or
/// not a hex string.
#[allow(dead_code)] // protocol.rs compiles into every host binary — not all map colors.
pub fn theme_color(
    colors: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<(f32, f32, f32, f32)> {
    colors.get(key)?.as_str().and_then(parse_color)
}

/// One JSON line on stdout — each `writeln!` locks stdout once, so lines from
/// the reader thread and the UI thread never interleave.
pub fn emit(value: serde_json::Value) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{value}");
    let _ = out.flush();
}

/// Spawns the stdin reader thread: `ready` first, then JSON lines → `HostMsg`
/// on the channel (a host polls the channel on its render thread).
pub fn spawn_reader(tx: mpsc::Sender<HostMsg>) {
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        emit(json!({"event":"ready","base": gpui_forge_runtime::base::BASE_ID}));
        for line in stdin.lock().lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            let on = v["on"].as_bool().unwrap_or(true);
            match v["cmd"].as_str() {
                Some("load") => {
                    if let Some(p) = v["doc"].as_str()
                        && let Ok(src) = std::fs::read_to_string(p)
                    {
                        let dir = std::path::Path::new(p).parent().map(|d| d.to_path_buf());
                        let _ = tx.send(HostMsg::Source { src, dir });
                    }
                }
                Some("source") => {
                    if let Some(src) = v["src"].as_str() {
                        let dir = v["dir"].as_str().map(std::path::PathBuf::from);
                        let _ = tx.send(HostMsg::Source {
                            src: src.to_string(),
                            dir,
                        });
                    }
                }
                Some("pick") => {
                    let _ = tx.send(HostMsg::Pick(on));
                }
                Some("place") => {
                    let _ = tx.send(HostMsg::Place(on));
                }
                Some("dnd") => {
                    let _ = tx.send(HostMsg::Dnd(on));
                }
                Some("select") => {
                    if let Some(path) = v["path"].as_str() {
                        let _ = tx.send(HostMsg::Select(path.to_string()));
                    }
                }
                Some("state-batch") => {
                    if let Some(writes) = v["writes"].as_object() {
                        let _ = tx.send(HostMsg::StateBatch(
                            writes
                                .iter()
                                .map(|(k, val)| (k.clone(), val.clone()))
                                .collect(),
                        ));
                    }
                }
                Some("error") => {
                    let _ = tx.send(HostMsg::Error {
                        token: v["token"].as_str().unwrap_or_default().to_owned(),
                        message: v["message"].as_str().unwrap_or_default().to_owned(),
                    });
                }
                Some("theme") => {
                    let _ = tx.send(HostMsg::Theme {
                        name: v["name"].as_str().map(str::to_owned),
                        dark: v["dark"].as_bool().unwrap_or_default(),
                        colors: v["colors"].as_object().cloned().unwrap_or_default(),
                    });
                }
                Some("open-window") => {
                    let _ = tx.send(HostMsg::OpenWindow {
                        name: v["name"].as_str().map(str::to_owned),
                    });
                }
                Some("raise") => {
                    let _ = tx.send(HostMsg::Raise);
                }
                Some("key") => {
                    if let Some(key) = v["key"].as_str() {
                        let _ = tx.send(HostMsg::Key(key.to_string()));
                    }
                }
                Some("mouse") => {
                    if let Some(kind) = v["kind"].as_str() {
                        let _ = tx.send(HostMsg::Mouse {
                            kind: kind.to_string(),
                            col: v["col"].as_u64().unwrap_or(0) as u16,
                            row: v["row"].as_u64().unwrap_or(0) as u16,
                        });
                    }
                }
                Some("quit") => {
                    let _ = tx.send(HostMsg::Quit);
                }
                Some("frame_rect") => {
                    let _ = tx.send(HostMsg::FrameRect {
                        x: v["x"].as_f64().unwrap_or(0.0),
                        y: v["y"].as_f64().unwrap_or(0.0),
                        w: v["w"].as_f64().unwrap_or(0.0),
                        h: v["h"].as_f64().unwrap_or(0.0),
                        cols: v["cols"].as_u64().map(|n| n as u16),
                        rows: v["rows"].as_u64().map(|n| n as u16),
                    });
                }
                _ => {}
            }
        }
    });
}
