//! Parsing and validation, kept free of GPUI so it is testable on any target.

use forge_spec::base::Base;
use forge_spec::catalog::{self, Catalog};
use forge_spec::diagnostic::{Pos, Severity};
use forge_spec::{Diagnostic, Document, extends, validate, yaml};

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
            // `extends:` — resolve the declared chain and validate the
            // merged clone. The returned doc stays pristine so writers that
            // re-serialize it never leak inherited keys into the file.
            let mut effective = doc.clone();
            let mut diags = Vec::new();
            if doc.extends.is_some() {
                let at = map.extends.unwrap_or_else(Pos::start);
                let resolved = extends::resolve(&doc, dir, |p| read(p));
                if let Some(message) = &resolved.error {
                    let mut d = Diagnostic::new(at, message.clone());
                    if let Some(hint) = &resolved.error_hint {
                        d = d.with_hint(hint.clone());
                    }
                    diags.push(d);
                }
                // A loop is advisory — the walked layers still merge, each
                // file contributing its keys once. A `forge.toml` target
                // is terminal, so a project claiming the doc can never
                // complete the loop.
                if let Some(message) = &resolved.cycle {
                    let mut d = Diagnostic::info(at, message.clone());
                    if let Some(hint) = &resolved.cycle_hint {
                        d = d.with_hint(hint.clone());
                    }
                    diags.push(d);
                }
                let mut added = 0usize;
                for layer in &resolved.layers {
                    added += extends::inherit(&mut effective, layer, dir);
                }
                if added == 0 && resolved.error.is_none() && resolved.cycle.is_none() {
                    diags.push(
                        Diagnostic::info(
                            at,
                            "`extends` supplies nothing the doc does not already declare",
                        )
                        .with_hint("remove the `extends:` line"),
                    );
                }
            }
            // `catalogs:` paths and `use:` file targets load the same way —
            // first into the pool wins (docs/design/imports.md).
            let paths: Vec<String> = effective
                .catalogs
                .iter()
                .cloned()
                .chain(effective.imports.iter().filter_map(|i| i.path.clone()))
                .collect();
            let mut pool = Vec::with_capacity(paths.len() + catalogs.len());
            let mut by_path: std::collections::HashMap<std::path::PathBuf, usize> =
                std::collections::HashMap::new();
            for p in &paths {
                let at = map
                    .catalogs
                    .get(p)
                    .or_else(|| map.imports.get(p))
                    .or(map.extends.as_ref())
                    .copied()
                    .unwrap_or_else(Pos::start);
                match read(&dir.join(p)) {
                    Err(e) => diags.push(
                        Diagnostic::new(at, format!("cannot read catalog `{p}`")).with_hint(e),
                    ),
                    Ok(text) => match catalog::from_yaml(&text) {
                        Ok(cat) => {
                            by_path.insert(dir.join(p), pool.len());
                            pool.push(cat);
                        }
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
            // Deferred `use:` path targets take the loaded catalog's
            // `library:` as their identity and, unless the entry carried an
            // alias, as their namespace.
            for import in &mut effective.imports {
                let Some(p) = &import.path else { continue };
                if let Some(cat) = by_path.get(&dir.join(p)).map(|i| &pool[*i]) {
                    if import.library.is_empty() {
                        import.library = cat.library.clone();
                    }
                    if import.alias.is_empty() {
                        import.alias = cat.library.clone();
                    }
                }
            }
            diags.extend(validate::validate(&effective, base, &pool, Some(&map)));
            (Some(doc), diags)
        }
        Err(errors) => (None, errors.0),
    }
}

/// `check_dir`'s merged-doc half without the validation — for build paths
/// that need the effective `use:`/`state:`/`meta:` set
/// (docs/design/extends.md). Chain errors drop: callers that want them
/// run `check_dir`.
pub fn resolve_doc(
    doc: &Document,
    dir: &std::path::Path,
    read: impl Fn(&std::path::Path) -> Result<String, String>,
) -> Document {
    let mut effective = doc.clone();
    for layer in &extends::resolve(doc, dir, |p| read(p)).layers {
        extends::inherit(&mut effective, layer, dir);
    }
    // `use:` path targets take the loaded catalog's `library:` — build
    // paths need the real id for adapter wiring (docs/design/imports.md).
    for import in &mut effective.imports {
        if let Some(p) = &import.path
            && let Ok(text) = read(&dir.join(p))
            && let Ok(cat) = catalog::from_yaml(&text)
        {
            if import.library.is_empty() {
                import.library = cat.library.clone();
            }
            if import.alias.is_empty() {
                import.alias = cat.library.clone();
            }
        }
    }
    effective
}

/// Loads the catalogs `doc` declares — through `catalogs:` and `use:` path
/// targets — joined against `dir` and read through `read`. Unreadable or
/// invalid paths drop out silently — `check_dir` already reported them.
/// Callers that already validated a document use this to get the same
/// merged pool for follow-up lookups.
pub fn doc_pool(
    doc: &Document,
    dir: &std::path::Path,
    read: impl Fn(&std::path::Path) -> Option<String>,
) -> Vec<Catalog> {
    doc.catalogs
        .iter()
        .chain(doc.imports.iter().filter_map(|i| i.path.as_ref()))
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
                    "severity": match d.severity {
                        Severity::Error => "error",
                        Severity::Info => "info",
                    },
                })
            })
            .collect(),
    )
}

/// Diagnostics as a JSON array of `{line, col, message, hint}` for the page.
pub fn to_json(diagnostics: &[Diagnostic]) -> String {
    diagnostics_json(diagnostics).to_string()
}
