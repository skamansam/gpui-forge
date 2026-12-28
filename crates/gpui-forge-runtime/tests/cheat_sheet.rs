//! The docs cheat sheets must be real files that work out of the box.
//! `docs/cheatsheet/*.md` each carry one complete file in a fenced block —
//! a `.forge.yaml`, a `forge.toml` and a `*.catalog.yaml`. This test lifts
//! the fences into a temp dir and runs `check_dir` on the document, so the
//! published examples stay valid: `extends:` resolves the manifest, the
//! manifest's catalogs and `[libraries]` pins resolve `use:`, and every
//! element and prop validates against its catalog.

use gpui_forge_runtime::{check, forge_spec};
use std::path::{Path, PathBuf};

/// The fenced code block of `lang` in a markdown page — the cheat sheets
/// each carry exactly one.
fn fence(md: &str, lang: &str) -> String {
    let open = format!("```{lang}\n");
    let start = md
        .find(&open)
        .unwrap_or_else(|| panic!("no `{lang}` fence in page"));
    let body = &md[start + open.len()..];
    let end = body.find("\n```").expect("unclosed fence");
    body[..end].to_string()
}

fn page(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/cheatsheet")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// `myApp.forge.yaml` + `my.project.toml` + `myWidgets.catalog.yaml`, extracted into a
/// fresh temp dir. The counter keeps each call's dir unique — tests run in
/// parallel and a sibling test would wipe a shared dir mid-read.
fn materialize() -> (PathBuf, String, String, String) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("forge-cheat-sheet-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let app = fence(&page("myApp.forge.yaml.md"), "yaml");
    let manifest = fence(&page("my.project.toml.md"), "toml");
    let catalog = fence(&page("myWidgets.catalog.yaml.md"), "yaml");
    std::fs::write(dir.join("myApp.forge.yaml"), &app).unwrap();
    std::fs::write(dir.join("my.project.toml"), &manifest).unwrap();
    std::fs::write(dir.join("myWidgets.catalog.yaml"), &catalog).unwrap();
    (dir, app, manifest, catalog)
}

#[test]
fn cheat_sheet_catalog_parses() {
    let (_dir, _app, _manifest, catalog) = materialize();
    let parsed = forge_spec::catalog::from_yaml(&catalog)
        .unwrap_or_else(|e| panic!("cheat catalog failed to parse: {e:?}"));
    assert_eq!(parsed.library.as_str(), "my-widgets");
}

#[test]
fn cheat_sheet_document_checks_clean() {
    let (dir, app, _manifest, _catalog) = materialize();
    let (doc, diags) = check::check_dir(&app, "gpui-kit", &check::catalogs(), &dir, |p| {
        std::fs::read_to_string(p).map_err(|e| e.to_string())
    });
    let errors: Vec<_> = diags
        .iter()
        .filter(|d| d.severity != forge_spec::diagnostic::Severity::Info)
        .collect();
    assert!(
        errors.is_empty(),
        "cheat sheet diagnostics: {}",
        errors
            .iter()
            .map(|d| format!("{}:{}: {}", d.pos.line, d.pos.col, d.message))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(doc.is_some(), "cheat sheet document failed to parse");
}

#[test]
fn cheat_sheet_manifest_supplies_the_pin() {
    // `extends: my.project.toml` must fill `use: my-widgets: my-widgets` with the
    // manifest's `[libraries] my-widgets` pin — the end-to-end proof the
    // three files form a working project.
    let (dir, app, _manifest, _catalog) = materialize();
    let (doc, _) = check::check_dir(&app, "gpui-kit", &check::catalogs(), &dir, |p| {
        std::fs::read_to_string(p).map_err(|e| e.to_string())
    });
    let doc = doc.expect("document parses");
    let resolved = gpui_forge_runtime::forge_spec::extends::resolve(&doc, &dir, |p| {
        std::fs::read_to_string(p).map_err(|e| e.to_string())
    });
    assert!(
        resolved.error.is_none() && resolved.cycle.is_none(),
        "extends chain failed: {:?}",
        resolved.error
    );
    let mut effective = doc.clone();
    let added = resolved
        .layers
        .iter()
        .map(|l| forge_spec::extends::inherit(&mut effective, l, &dir))
        .sum::<usize>();
    assert!(added > 0, "extends supplied nothing — dead extends");
    let import = effective
        .imports
        .iter()
        .find(|i| i.alias.as_str() == "my-widgets")
        .expect("my-widgets import present");
    assert!(
        import.version.is_some(),
        "manifest pin did not fill the my-widgets import"
    );
}
