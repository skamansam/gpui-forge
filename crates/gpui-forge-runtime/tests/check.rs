//! `check_dir` — a document's own `catalogs:` paths layer onto the pool.

const CATALOG: &str = r#"catalog: "1.0"
library: w-widgets
name: Widgets
version: 0.1.0
bases:
  gpui-kit: "*"

elements:
  Gauge:
    group: Data
    summary: A gauge.
    props:
      value: number
"#;

const DOC: &str = r#"forge: "1.0"
base: gpui-kit
catalogs:
  - w.catalog.yaml
use:
  w: w-widgets

root:
  w.Gauge:
  value: 3
"#;

#[test]
fn doc_catalogs_resolve_against_the_doc_dir() {
    // The declared path joins the doc's dir. The reader owns the IO.
    let (doc, diags) = gpui_forge_runtime::check::check_dir(
        DOC,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |p| {
            assert_eq!(p, std::path::Path::new("/doc/w.catalog.yaml"));
            Ok(CATALOG.to_string())
        },
    );
    assert!(doc.is_some());
    assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn missing_catalog_path_gets_a_diagnostic() {
    let (doc, diags) = gpui_forge_runtime::check::check_dir(
        DOC,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Err("no such file".to_string()),
    );
    assert!(doc.is_some());
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("cannot read catalog `w.catalog.yaml`")),
        "{diags:?}"
    );
    // The `use:` still reports unknown — the declared catalog never loaded.
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("unknown library `w-widgets`")),
        "{diags:?}"
    );
}

#[test]
fn invalid_catalog_gets_a_diagnostic() {
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        DOC,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Ok("not: a catalog".to_string()),
    );
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("invalid catalog `w.catalog.yaml`")),
        "{diags:?}"
    );
}

#[test]
fn doc_catalogs_shadow_the_pool() {
    // A declared catalog whose `library` id collides with a bundled one
    // wins the lookup — the doc's version is what `use:` resolves.
    let shadow = CATALOG.replace("library: w-widgets", "library: gpui-kit");
    let doc_src = DOC
        .replace("w-widgets", "gpui-kit")
        .replace("w.Gauge", "Gauge");
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        &doc_src,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Ok(shadow.clone()),
    );
    assert!(
        !diags.iter().any(|d| d.message.contains("unknown")),
        "{diags:?}"
    );
}
