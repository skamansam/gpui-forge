//! base-ratatui — the terminal twin compiled to WASM (#137). Renders a Forge
//! document into a `TestBackend` and hands the frame back as ANSI. The site's
//! `TuiCanvas` feeds it to xterm.js, so cell colors and modifiers behave like
//! a real terminal. The `term_*` exports keep one view alive across calls so
//! keyboard and pointer input mutate the session the docs embed drives.

use gpui_forge_runtime::{check, render::ForgeView};
use ratatui::{
    Terminal,
    backend::TestBackend,
    style::{Color, Modifier},
};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

thread_local! {
    /// Live terminal sessions keyed by the caller's id — `term_open` replaces
    /// its own entry, `term_key` and `term_mouse` mutate it and return the
    /// next frame. One page can host several terminals at once, so the id
    /// keeps them from stealing each other's view.
    static SESSIONS: RefCell<HashMap<String, (ForgeView, u16, u16)>> =
        RefCell::new(HashMap::new());
}

/// Terminal dims come from JS — clamp so a hostile or buggy caller cannot
/// allocate a giant backend buffer. Larger than any realistic viewport.
const MAX_COLS: u16 = 400;
const MAX_ROWS: u16 = 200;

/// `render_frame(yaml, state_json, width, height)` → a JSON string of
/// `{rows: [String], ansi: String, diagnostics: [...]}` — one terminal frame
/// of the document plus the same check diagnostics every canvas reports.
/// `rows` keeps the plain-text view. `ansi` carries styling for xterm.js.
#[wasm_bindgen]
pub fn render_frame(yaml: &str, state_json: &str, width: u16, height: u16) -> String {
    console_error_panic_hook::set_once();
    let (mut view, diagnostics) = build_view(yaml, state_json);
    let buffer = draw(&mut view, width, height);
    serde_json::json!({
        "rows": plain_rows(&buffer),
        "ansi": ansi(&buffer),
        "diagnostics": diagnostics,
    })
    .to_string()
}

/// `term_open(id, yaml, state_json, width, height)` → `{ansi, diagnostics}` —
/// starts or replaces the session under `id`. The component calls it again
/// whenever the document or its bindings change.
#[wasm_bindgen]
pub fn term_open(id: &str, yaml: &str, state_json: &str, width: u16, height: u16) -> String {
    console_error_panic_hook::set_once();
    let (mut view, diagnostics) = build_view(yaml, state_json);
    let ansi = ansi(&draw(&mut view, width, height));
    SESSIONS.with(|s| {
        s.borrow_mut().insert(id.to_owned(), (view, width, height));
    });
    serde_json::json!({
        "ansi": ansi,
        "diagnostics": diagnostics,
    })
    .to_string()
}

/// `term_key(id, name)` → `{ansi}` — feed a key to the session view. Names
/// match the runtime's `on_key` vocabulary: "Tab", "Enter", "Up", "x", …
#[wasm_bindgen]
pub fn term_key(id: &str, key: &str) -> String {
    with_session(id, |view, w, h| {
        view.on_key(key);
        ansi(&draw(view, w, h))
    })
}

/// `term_mouse(id, kind, col, row)` → `{ansi}` — "down"/"up"/"scroll-up"/
/// "scroll-down" against the session view's pointer-cell map.
#[wasm_bindgen]
pub fn term_mouse(id: &str, kind: &str, col: u16, row: u16) -> String {
    with_session(id, |view, w, h| {
        view.on_mouse(kind, col, row);
        ansi(&draw(view, w, h))
    })
}

/// `term_resize(id, width, height)` → `{ansi}`.
#[wasm_bindgen]
pub fn term_resize(id: &str, width: u16, height: u16) -> String {
    SESSIONS.with(|s| {
        let mut sessions = s.borrow_mut();
        let Some((view, w, h)) = sessions.get_mut(id) else {
            return "{}".to_owned();
        };
        *w = width.min(MAX_COLS);
        *h = height.min(MAX_ROWS);
        serde_json::json!({ "ansi": ansi(&draw(view, *w, *h)) }).to_string()
    })
}

/// `term_update_state_batch(id, json)` — applies several state writes in
/// one batch (`{"path.to.key": value}`), then returns `{ansi}`.
#[wasm_bindgen]
pub fn term_update_state_batch(id: &str, json: &str) -> String {
    use forge_spec::value::parse_path;
    with_session(id, |view, w, h| {
        if let Ok(obj) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(json) {
            let writes: Vec<(forge_spec::Path, serde_json::Value)> = obj
                .into_iter()
                .filter_map(|(k, v)| parse_path(&k).ok().map(|p| (p, v)))
                .collect();
            view.update_state_batch(&writes);
        }
        ansi(&draw(view, w, h))
    })
}

/// `term_push_error(id, token, message)` — fires `on error:` bindings on
/// the `token:`-matched node, else the root's (#180), then returns `{ansi}`.
#[wasm_bindgen]
pub fn term_push_error(id: &str, token: &str, message: &str) -> String {
    with_session(id, |view, w, h| {
        view.push_error(token, message);
        ansi(&draw(view, w, h))
    })
}

/// `term_close(id)` — drops the session so a destroyed component stops
/// holding its view.
#[wasm_bindgen]
pub fn term_close(id: &str) {
    SESSIONS.with(|s| {
        s.borrow_mut().remove(id);
    });
}

fn with_session(id: &str, f: impl FnOnce(&mut ForgeView, u16, u16) -> String) -> String {
    SESSIONS.with(|s| {
        let mut sessions = s.borrow_mut();
        let Some((view, w, h)) = sessions.get_mut(id) else {
            return "{}".to_owned();
        };
        let ansi = f(view, *w, *h);
        serde_json::json!({ "ansi": ansi }).to_string()
    })
}

fn build_view(yaml: &str, state_json: &str) -> (ForgeView, serde_json::Value) {
    let catalogs = check::catalogs();
    let (doc, diagnostics) = check::check(yaml, gpui_forge_runtime::base::BASE_ID, &catalogs);
    let mut view = ForgeView::new(catalogs);
    if let Some(doc) = doc {
        view.set_document(doc);
    }
    if let Ok(state) = serde_json::from_str::<serde_json::Value>(state_json)
        && !state.is_null()
    {
        view.set_state(state);
    }
    (view, check::diagnostics_json(&diagnostics))
}

fn draw(view: &mut ForgeView, width: u16, height: u16) -> ratatui::buffer::Buffer {
    let size = (width.clamp(20, MAX_COLS), height.clamp(5, MAX_ROWS));
    let mut term = Terminal::new(TestBackend::new(size.0, size.1)).expect("test backend");
    let _ = term.draw(|f| view.render(f));
    term.backend().buffer().clone()
}

/// Doc text reaches cells unsanitized — filter C0/C1 controls so an ESC or
/// OSC byte in the document cannot inject sequences into xterm.js.
fn push_symbol(out: &mut String, symbol: &str) {
    out.extend(
        symbol
            .chars()
            .map(|c| if c.is_control() { '\u{FFFD}' } else { c }),
    );
}

fn plain_rows(buffer: &ratatui::buffer::Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            let mut row = String::new();
            for x in 0..buffer.area.width {
                push_symbol(&mut row, buffer[(x, y)].symbol());
            }
            row.trim_end().to_owned()
        })
        .collect()
}

/// Serialize the buffer to SGR-escaped lines for xterm.js. Style runs emit a
/// full reset plus the active attributes, so a span never inherits the
/// previous run's modifiers.
fn ansi(buffer: &ratatui::buffer::Buffer) -> String {
    let mut out = String::new();
    for y in 0..buffer.area.height {
        let mut current: Option<(Color, Color, Modifier)> = None;
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            let style = (cell.fg, cell.bg, cell.modifier);
            if current != Some(style) {
                sgr(&mut out, cell.fg, cell.bg, cell.modifier);
                current = Some(style);
            }
            push_symbol(&mut out, cell.symbol());
        }
        out.push_str("\x1b[0m");
        if y + 1 < buffer.area.height {
            out.push_str("\r\n");
        }
    }
    out
}

fn sgr(out: &mut String, fg: Color, bg: Color, mods: Modifier) {
    let mut codes: Vec<String> = vec!["0".into()];
    if mods.contains(Modifier::BOLD) {
        codes.push("1".into());
    }
    if mods.contains(Modifier::DIM) {
        codes.push("2".into());
    }
    if mods.contains(Modifier::ITALIC) {
        codes.push("3".into());
    }
    if mods.contains(Modifier::UNDERLINED) {
        codes.push("4".into());
    }
    if mods.contains(Modifier::REVERSED) {
        codes.push("7".into());
    }
    if mods.contains(Modifier::CROSSED_OUT) {
        codes.push("9".into());
    }
    codes.push(color_code(fg, 30, 90, "38"));
    codes.push(color_code(bg, 40, 100, "48"));
    out.push_str(&format!("\x1b[{}m", codes.join(";")));
}

fn color_code(c: Color, base: u8, bright: u8, ext: &str) -> String {
    match c {
        Color::Black => format!("{base}"),
        Color::Red => format!("{}", base + 1),
        Color::Green => format!("{}", base + 2),
        Color::Yellow => format!("{}", base + 3),
        Color::Blue => format!("{}", base + 4),
        Color::Magenta => format!("{}", base + 5),
        Color::Cyan => format!("{}", base + 6),
        Color::Gray => format!("{}", base + 7),
        Color::DarkGray => format!("{bright}"),
        Color::LightRed => format!("{}", bright + 1),
        Color::LightGreen => format!("{}", bright + 2),
        Color::LightYellow => format!("{}", bright + 3),
        Color::LightBlue => format!("{}", bright + 4),
        Color::LightMagenta => format!("{}", bright + 5),
        Color::LightCyan => format!("{}", bright + 6),
        Color::White => format!("{}", bright + 7),
        Color::Indexed(i) => format!("{ext};5;{i}"),
        Color::Rgb(r, g, b) => format!("{ext};2;{r};{g};{b}"),
        Color::Reset => format!("{}", base + 9),
    }
}
