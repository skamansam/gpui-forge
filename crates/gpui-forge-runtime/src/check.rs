//! Parsing and validation, kept free of GPUI so it is testable on any target.

use forge_spec::base::Base;
use forge_spec::catalog::{self, Catalog};
use forge_spec::diagnostic::Pos;
use forge_spec::{Diagnostic, Document, validate, yaml};

/// The catalogs bundled with this build: the active base's library plus the
/// Forge runtime library (`forge.` elements such as `forge.Preview`).
#[cfg(feature = "base-gpui-kit")]
pub fn catalogs() -> Vec<Catalog> {
    use forge_spec::catalog;
    vec![
        catalog::from_yaml(include_str!("../../../catalogs/gpui-kit.catalog.yaml"))
            .expect("bundled gpui-kit catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/forge.catalog.yaml"))
            .expect("bundled forge catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/ely.catalog.yaml"))
            .expect("bundled ely catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/guise.catalog.yaml"))
            .expect("bundled guise catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/adabraka.catalog.yaml"))
            .expect("bundled adabraka catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel.catalog.yaml"))
            .expect("bundled bezel catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/ratatui.catalog.yaml"))
            .expect("bundled ratatui catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/iced.catalog.yaml"))
            .expect("bundled iced catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/video.catalog.yaml"))
            .expect("bundled video catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/pdf.catalog.yaml"))
            .expect("bundled pdf catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/whiteboard.catalog.yaml"))
            .expect("bundled whiteboard catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/math.catalog.yaml"))
            .expect("bundled math catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-chart.catalog.yaml"))
            .expect("bundled bezel-chart catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-editor.catalog.yaml"))
            .expect("bundled bezel-editor catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-canvas.catalog.yaml"))
            .expect("bundled bezel-canvas catalog is valid"),
        catalog::from_yaml(include_str!(
            "../../../catalogs/bezel-markdown.catalog.yaml"
        ))
        .expect("bundled bezel-markdown catalog is valid"),
        catalog::from_yaml(include_str!(
            "../../../catalogs/bezel-terminal.catalog.yaml"
        ))
        .expect("bundled bezel-terminal catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-icons.catalog.yaml"))
            .expect("bundled bezel-icons catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-motion.catalog.yaml"))
            .expect("bundled bezel-motion catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/ferrum.catalog.yaml"))
            .expect("bundled ferrum catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/rhythm.catalog.yaml"))
            .expect("bundled rhythm catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/symbols.catalog.yaml"))
            .expect("bundled symbols catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/hig.catalog.yaml"))
            .expect("bundled hig catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/base.catalog.yaml"))
            .expect("bundled base catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/gflow.catalog.yaml"))
            .expect("bundled gflow catalog is valid"),
    ]
}

/// The guise build's catalogs: its own library plus the Forge intrinsics and
/// the libraries compatible with this base (video, #77).
#[cfg(all(feature = "base-guise", not(feature = "base-gpui-kit")))]
pub fn catalogs() -> Vec<Catalog> {
    use forge_spec::catalog;
    vec![
        catalog::from_yaml(include_str!("../../../catalogs/guise.catalog.yaml"))
            .expect("bundled guise catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/forge.catalog.yaml"))
            .expect("bundled forge catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/video.catalog.yaml"))
            .expect("bundled video catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/ferrum.catalog.yaml"))
            .expect("bundled ferrum catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/rhythm.catalog.yaml"))
            .expect("bundled rhythm catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/symbols.catalog.yaml"))
            .expect("bundled symbols catalog is valid"),
    ]
}

/// The Bezel build's catalogs: its own library plus the Forge intrinsics.
#[cfg(all(
    feature = "base-bezel",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-adabraka")
))]
pub fn catalogs() -> Vec<Catalog> {
    use forge_spec::catalog;
    vec![
        catalog::from_yaml(include_str!("../../../catalogs/bezel.catalog.yaml"))
            .expect("bundled bezel catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/forge.catalog.yaml"))
            .expect("bundled forge catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-chart.catalog.yaml"))
            .expect("bundled bezel-chart catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-editor.catalog.yaml"))
            .expect("bundled bezel-editor catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-canvas.catalog.yaml"))
            .expect("bundled bezel-canvas catalog is valid"),
        catalog::from_yaml(include_str!(
            "../../../catalogs/bezel-markdown.catalog.yaml"
        ))
        .expect("bundled bezel-markdown catalog is valid"),
        catalog::from_yaml(include_str!(
            "../../../catalogs/bezel-terminal.catalog.yaml"
        ))
        .expect("bundled bezel-terminal catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-icons.catalog.yaml"))
            .expect("bundled bezel-icons catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/bezel-motion.catalog.yaml"))
            .expect("bundled bezel-motion catalog is valid"),
    ]
}

/// The ratatui build's catalogs: its own library plus the Forge intrinsics.
#[cfg(all(
    feature = "base-ratatui",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-bezel"),
    not(feature = "base-adabraka")
))]
pub fn catalogs() -> Vec<Catalog> {
    use forge_spec::catalog;
    vec![
        catalog::from_yaml(include_str!("../../../catalogs/ratatui.catalog.yaml"))
            .expect("bundled ratatui catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/forge.catalog.yaml"))
            .expect("bundled forge catalog is valid"),
    ]
}

/// The iced build's catalogs: its own library plus the Forge intrinsics.
#[cfg(all(
    feature = "base-iced",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-bezel"),
    not(feature = "base-adabraka"),
    not(feature = "base-ratatui")
))]
pub fn catalogs() -> Vec<Catalog> {
    use forge_spec::catalog;
    vec![
        catalog::from_yaml(include_str!("../../../catalogs/iced.catalog.yaml"))
            .expect("bundled iced catalog is valid"),
        catalog::from_yaml(include_str!("../../../catalogs/forge.catalog.yaml"))
            .expect("bundled forge catalog is valid"),
    ]
}

/// Reads and validates `src` for `base`. The caller gets the document whenever it parses, even with
/// validation errors, so a canvas can keep showing as much as it can.
/// The bases shipped with this build — the registry `base:` validates against
/// and the CLI/Studio/compiler pick from (#91).
pub fn bases() -> Vec<Base> {
    vec![
        Base::from_yaml(include_str!("../../../bases/gpui-kit.base.yaml"))
            .expect("bundled gpui-kit base manifest is valid"),
        Base::from_yaml(include_str!("../../../bases/guise.base.yaml"))
            .expect("bundled guise base manifest is valid"),
        Base::from_yaml(include_str!("../../../bases/adabraka.base.yaml"))
            .expect("bundled adabraka base manifest is valid"),
        Base::from_yaml(include_str!("../../../bases/bezel.base.yaml"))
            .expect("bundled bezel base manifest is valid"),
        Base::from_yaml(include_str!("../../../bases/ratatui.base.yaml"))
            .expect("bundled ratatui base manifest is valid"),
        Base::from_yaml(include_str!("../../../bases/iced.base.yaml"))
            .expect("bundled iced base manifest is valid"),
    ]
}

pub fn check(src: &str, base: &str, catalogs: &[Catalog]) -> (Option<Document>, Vec<Diagnostic>) {
    match yaml::from_str_with_source_map(src) {
        Ok((doc, map)) => {
            let diagnostics = validate::validate(&doc, base, catalogs, Some(&map));
            (Some(doc), diagnostics)
        }
        Err(errors) => (None, errors.0),
    }
}

/// Like `check`, plus the document's own `catalogs:` paths. Each declared path
/// joins `dir` and loads through `read` — the caller owns the IO so wasm hosts
/// can answer from memory. A path that fails to read or parse becomes a
/// diagnostic on its `catalogs:` entry. Loaded catalogs sit ahead of the
/// passed pool, so they shadow it on duplicate `library` ids.
pub fn check_dir(
    src: &str,
    base: &str,
    catalogs: &[Catalog],
    dir: &std::path::Path,
    read: impl Fn(&std::path::Path) -> Result<String, String>,
) -> (Option<Document>, Vec<Diagnostic>) {
    match yaml::from_str_with_source_map(src) {
        Ok((doc, map)) => {
            let mut pool = Vec::with_capacity(doc.catalogs.len() + catalogs.len());
            let mut diags = Vec::new();
            for p in &doc.catalogs {
                let at = map.catalogs.get(p).copied().unwrap_or_else(Pos::start);
                match read(&dir.join(p)) {
                    Err(e) => diags.push(
                        Diagnostic::new(at, format!("cannot read catalog `{p}`")).with_hint(e),
                    ),
                    Ok(text) => match catalog::from_yaml(&text) {
                        Ok(cat) => pool.push(cat),
                        Err(errs) => {
                            let first = errs
                                .0
                                .first()
                                .map(|d| d.message.clone())
                                .unwrap_or_default();
                            diags.push(
                                Diagnostic::new(at, format!("invalid catalog `{p}`"))
                                    .with_hint(first),
                            );
                        }
                    },
                }
            }
            pool.extend(catalogs.iter().cloned());
            diags.extend(validate::validate(&doc, base, &pool, Some(&map)));
            (Some(doc), diags)
        }
        Err(errors) => (None, errors.0),
    }
}

/// Loads the catalogs `doc` declares through `catalogs:`, joined against `dir`
/// and read through `read`. Unreadable or invalid paths drop out silently —
/// `check_dir` already reported them. Callers that already validated a document
/// use this to get the same merged pool for follow-up lookups.
pub fn doc_pool(
    doc: &Document,
    dir: &std::path::Path,
    read: impl Fn(&std::path::Path) -> Option<String>,
) -> Vec<Catalog> {
    doc.catalogs
        .iter()
        .filter_map(|p| read(&dir.join(p)))
        .filter_map(|text| catalog::from_yaml(&text).ok())
        .collect()
}

/// Diagnostics as a JSON array of `{line, col, message, hint}` — the shape the
/// web canvas, the preview hosts and Studio's `studio.markers` all share (#128).
pub fn diagnostics_json(diagnostics: &[Diagnostic]) -> serde_json::Value {
    serde_json::Value::Array(
        diagnostics
            .iter()
            .map(|d| {
                serde_json::json!({
                    "line": d.pos.line,
                    "col": d.pos.col,
                    "message": d.message,
                    "hint": d.hint,
                })
            })
            .collect(),
    )
}

/// Diagnostics as a JSON array of `{line, col, message, hint}` for the page.
pub fn to_json(diagnostics: &[Diagnostic]) -> String {
    diagnostics_json(diagnostics).to_string()
}
