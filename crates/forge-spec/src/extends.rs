//! `extends:` — document-level settings inheritance (docs/design/extends.md).
//!
//! A doc names a `forge.toml` or settings yaml it inherits from. The doc
//! wins every key it declares. The target supplies the rest. Yaml targets
//! may `extends:` onward — `forge.toml` is terminal. A declared chain
//! replaces positional manifest fallback entirely.

use crate::model::{Document, Import, Keymap, MenuDecl};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The inheritable settings a file supplies — the shared shape of a
/// settings yaml and the doc-facing sections of `forge.toml`.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub base: Option<String>,
    /// `use:` aliases → library specs. `forge.toml`'s `[libraries]` maps
    /// in as `alias = library id`.
    pub imports: Vec<Import>,
    /// Catalog paths relative to the file that declared them. `resolve`
    /// joins each onto its declaring dir, so downstream `dir.join(path)`
    /// lands on the real file either way.
    pub catalogs: Vec<String>,
    pub meta: Vec<(String, String)>,
    pub state: Vec<(String, String)>,
    pub menus: Vec<MenuDecl>,
    pub keymap: Option<Keymap>,
    /// A yaml target's own `extends:` — the chain's next hop.
    pub next: Option<String>,
}

/// What `resolve` found — the chain's layers plus any problem hit while
/// walking.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    /// One layer per chain hop, nearest ancestor first — apply them in
    /// order so a nearer file's keys fill gaps before a farther file's.
    pub layers: Vec<Settings>,
    /// Canonical path of every target visited, in chain order.
    pub chain: Vec<PathBuf>,
    /// An unreadable target — the caller reports it on the doc's
    /// `extends:` entry, whose position only it knows.
    pub error: Option<String>,
    pub error_hint: Option<String>,
    /// A loop in the chain — advisory only. The layers collected before
    /// the loop still merge. Each file contributes its keys once. A
    /// `forge.toml` target is terminal, so a project's `[[apps]]` /
    /// `documents` claim on the doc can never form one.
    pub cycle: Option<String>,
    pub cycle_hint: Option<String>,
}

/// Fills `doc`'s missing leaves from `parent` — doc keys win. `doc_dir`
/// grounds the catalog-path comparison, so the same file named two ways
/// (`shared/x.yaml` in the doc, `/proj/shared/x.yaml` in a parent) counts
/// once. Returns the number of leaves the parent supplied. 0 means
/// `extends:` gave nothing.
pub fn inherit(doc: &mut Document, parent: &Settings, doc_dir: &Path) -> usize {
    let mut added = 0usize;
    if doc.base.is_none() && parent.base.is_some() {
        doc.base = parent.base.clone();
        added += 1;
    }
    // Aliases the parent adds — plus version pins it fills onto libraries
    // the doc already imports unversioned (`[libraries]`'s real role).
    let aliases: HashSet<&str> = doc.imports.iter().map(|i| i.alias.as_str()).collect();
    let new_imports: Vec<Import> = parent
        .imports
        .iter()
        .filter(|i| !aliases.contains(i.alias.as_str()))
        .cloned()
        .collect();
    added += new_imports.len();
    doc.imports.extend(new_imports);
    for import in &mut doc.imports {
        // Path imports take no requirement — pins fill library targets only.
        if import.path.is_none()
            && import.version.is_none()
            && !import.library.is_empty()
            && let Some(pin) = parent
                .imports
                .iter()
                .find(|p| p.library == import.library && p.version.is_some())
        {
            import.version = pin.version.clone();
            added += 1;
        }
    }
    // Same file, two spellings — compare joined, normalized paths.
    let have: HashSet<PathBuf> = doc
        .catalogs
        .iter()
        .map(|c| normalize(&doc_dir.join(c)))
        .collect();
    let new_catalogs: Vec<String> = parent
        .catalogs
        .iter()
        .filter(|p| !have.contains(&normalize(&doc_dir.join(p))))
        .cloned()
        .collect();
    added += new_catalogs.len();
    doc.catalogs.extend(new_catalogs);
    let meta_keys: HashSet<&str> = doc.meta.iter().map(|(k, _)| k.as_str()).collect();
    let new_meta: Vec<(String, String)> = parent
        .meta
        .iter()
        .filter(|(k, _)| !meta_keys.contains(k.as_str()))
        .cloned()
        .collect();
    added += new_meta.len();
    doc.meta.extend(new_meta);
    let state_keys: HashSet<&str> = doc.state.iter().map(|(k, _)| k.as_str()).collect();
    let new_state: Vec<(String, String)> = parent
        .state
        .iter()
        .filter(|(k, _)| !state_keys.contains(k.as_str()))
        .cloned()
        .collect();
    added += new_state.len();
    doc.state.extend(new_state);
    let menu_labels: HashSet<&str> = doc.menus.iter().map(|m| m.label.as_str()).collect();
    let new_menus: Vec<MenuDecl> = parent
        .menus
        .iter()
        .filter(|m| !menu_labels.contains(m.label.as_str()))
        .cloned()
        .collect();
    added += new_menus.len();
    doc.menus.extend(new_menus);
    match (&doc.keymap, &parent.keymap) {
        (None, Some(p)) => {
            doc.keymap = Some(p.clone());
            added += 1;
        }
        (Some(d), Some(p)) => {
            let take_mode = d.mode.is_none() && p.mode.is_some();
            let bound: HashSet<(&Option<String>, &str)> = d
                .bindings
                .iter()
                .map(|b| (&b.mode, b.key.as_str()))
                .collect();
            let new_bindings: Vec<_> = p
                .bindings
                .iter()
                .filter(|b| !bound.contains(&(&b.mode, b.key.as_str())))
                .cloned()
                .collect();
            added += new_bindings.len() + take_mode as usize;
            let keymap = doc.keymap.as_mut().expect("matched Some");
            keymap.bindings.extend(new_bindings);
            if take_mode {
                keymap.mode = p.mode.clone();
            }
        }
        _ => {}
    }
    added
}

/// Walks `doc.extends` — yaml targets chain onward, `forge.toml` is
/// terminal. `read` owns the IO so wasm hosts answer from memory. A cycle
/// stops the walk with `cycle` set. An unreadable file sets `error` instead.
pub fn resolve(
    doc: &Document,
    doc_dir: &Path,
    mut read: impl FnMut(&Path) -> Result<String, String>,
) -> Resolved {
    let mut out = Resolved::default();
    let Some(first) = doc.extends.clone() else {
        return out;
    };
    let mut visited = HashSet::new();
    let mut path = normalize(&doc_dir.join(&first));
    loop {
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !visited.insert(canon.clone()) {
            out.cycle = Some(format!("`extends` cycle at {}", canon.display()));
            out.cycle_hint = Some("the chain loops back to an earlier file".to_owned());
            break;
        }
        out.chain.push(canon);
        let src = match read(&path) {
            Ok(s) => s,
            Err(e) => {
                out.error = Some(format!("cannot read `extends` target `{}`", path.display()));
                out.error_hint = Some(e);
                break;
            }
        };
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if path.extension().is_some_and(|e| e == "toml") {
            out.layers.push(manifest_settings(&src, &dir));
            break;
        }
        let mut layer = crate::yaml::settings(&src);
        let next = layer.next.take().map(|n| normalize(&dir.join(n)));
        // Catalog paths resolve against the file that declared them —
        // join now so `dir.join(path)` lands correctly downstream.
        layer.catalogs = layer
            .catalogs
            .iter()
            .map(|p| normalize(&dir.join(p)).display().to_string())
            .collect();
        out.layers.push(layer);
        match next {
            Some(p) => path = p,
            None => break,
        }
    }
    out
}

/// Collapses `.` and `..` components lexically — no filesystem access, so
/// it works on paths that do not exist yet. `..` above the root stays.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// `forge.toml`'s doc-facing sections — `[forge] catalogs` joins the
/// catalog pool, `[libraries]` ids become `use:` imports. Sections that
/// describe the project (`[[apps]]`, `package.*`) do not flow down.
/// `dir` is the manifest's directory for joining catalog paths.
pub fn manifest_settings(src: &str, dir: &Path) -> Settings {
    let mut out = Settings::default();
    for entry in section_list(src, "forge", "catalogs") {
        out.catalogs
            .push(normalize(&dir.join(&entry)).display().to_string());
    }
    for (id, ver) in section_map(src, "libraries") {
        out.imports.push(Import {
            alias: id.clone(),
            library: id,
            version: Some(ver),
            path: None,
        });
    }
    out
}

/// A `[section] key = ["a", "b"]` list — inline or spread across lines.
/// Same line-scan approach `forge-studio`'s manifest reader uses: the
/// manifest format is flat enough to read without a TOML dependency.
fn section_list(src: &str, section: &str, key: &str) -> Vec<String> {
    let body = section_body(src, section);
    let mut lines = body.lines().map(str::trim);
    let mut text = String::new();
    for l in lines.by_ref() {
        let Some(v) = l
            .strip_prefix(key)
            .and_then(|r| r.trim_start().strip_prefix('='))
        else {
            continue;
        };
        text.push_str(v);
        if !v.contains(']') {
            for l in lines.by_ref() {
                text.push_str(l);
                if l.contains(']') {
                    break;
                }
            }
        }
        break;
    }
    let mut items = Vec::new();
    let mut rest = text.as_str();
    while let Some(open) = rest.find('"') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('"') else {
            break;
        };
        items.push(rest[..close].to_owned());
        rest = &rest[close + 1..];
    }
    items
}

/// A `[section]`'s `key = "value"` pairs — `[libraries]`'s id → version
/// map. Bare values read as their text (`true`, `1`).
fn section_map(src: &str, section: &str) -> Vec<(String, String)> {
    section_body(src, section)
        .lines()
        .map(str::trim)
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(v);
            (!v.is_empty()).then(|| (k.trim().to_owned(), v.to_owned()))
        })
        .collect()
}

/// The lines between `[section]` and the next `[` header.
fn section_body<'a>(src: &'a str, section: &str) -> &'a str {
    let body = src
        .split(&format!("\n[{section}]"))
        .nth(1)
        .or_else(|| src.strip_prefix(&format!("[{section}]")))
        .unwrap_or_default();
    body.split("\n[").next().unwrap_or_default()
}
