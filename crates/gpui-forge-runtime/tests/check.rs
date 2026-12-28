//! `check_dir` — a document's own `catalogs:` paths layer onto the pool.

// Windows joins emit `\` — normalize before matching fixture keys.
fn norm(p: &std::path::Path) -> String {
    p.to_str().unwrap().replace('\\', "/")
}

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

// ---- `extends:` (docs/design/extends.md) -------------------------------

const EXTENDED_DOC: &str = r#"forge: "1.0"
base: gpui-kit
extends: shared/settings.yaml

root:
  w.Gauge:
  value: 3
"#;

const SETTINGS: &str = r#"catalogs:
  - w.catalog.yaml
use:
  w: w-widgets
"#;

#[test]
fn extends_supplies_catalogs_and_imports() {
    let (doc, diags) = gpui_forge_runtime::check::check_dir(
        EXTENDED_DOC,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |p| match norm(p).as_str() {
            "/doc/shared/settings.yaml" => Ok(SETTINGS.to_string()),
            "/doc/shared/w.catalog.yaml" => Ok(CATALOG.to_string()),
            other => Err(format!("no such file {other}")),
        },
    );
    let doc = doc.expect("doc parses");
    assert!(diags.is_empty(), "{diags:?}");
    // The returned doc stays pristine — inherited keys never write back.
    assert!(doc.catalogs.is_empty());
    assert!(doc.imports.is_empty());
}

#[test]
fn extends_toml_feeds_libraries_and_catalogs() {
    // The doc keeps its own `use:` alias — the manifest supplies the
    // catalog pool plus a version pin, never an alias.
    let doc_src = EXTENDED_DOC
        .replace("extends: shared/settings.yaml", "extends: forge.toml")
        .replace("root:", "use:\n  w: w-widgets\n\nroot:");
    let manifest =
        "[forge]\ncatalogs = [\"shared/w.catalog.yaml\"]\n\n[libraries]\nw-widgets = \"^0.1\"\n";
    let read = |p: &std::path::Path| match norm(p).as_str() {
        "/doc/forge.toml" => Ok(manifest.to_string()),
        "/doc/shared/w.catalog.yaml" => Ok(CATALOG.to_string()),
        other => Err(format!("no such file {other}")),
    };
    let (doc, diags) = gpui_forge_runtime::check::check_dir(
        &doc_src,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        read,
    );
    let doc = doc.expect("doc parses");
    assert!(diags.is_empty(), "{diags:?}");
    // The effective doc picks up the manifest's version pin.
    let effective =
        gpui_forge_runtime::check::resolve_doc(&doc, std::path::Path::new("/doc"), read);
    assert_eq!(
        effective.imports[0].version.as_deref(),
        Some("^0.1"),
        "{:?}",
        effective.imports
    );
}

#[test]
fn dead_extends_is_info_not_error() {
    // The doc declares everything the target has — `extends:` supplies
    // nothing, which is advisory, not a failure.
    let doc_src = "forge: \"1.0\"\nbase: gpui-kit\nextends: shared/settings.yaml\ncatalogs:\n  - shared/w.catalog.yaml\nuse:\n  w: w-widgets\n\nroot:\n  w.Gauge:\n  value: 3\n";
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        doc_src,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |p| match norm(p).as_str() {
            "/doc/shared/settings.yaml" => Ok(SETTINGS.to_string()),
            "/doc/shared/w.catalog.yaml" => Ok(CATALOG.to_string()),
            other => Err(format!("no such file {other}")),
        },
    );
    assert!(
        diags
            .iter()
            .all(|d| d.severity == forge_spec::diagnostic::Severity::Info),
        "{diags:?}"
    );
    assert!(
        diags.iter().any(|d| d.message.contains("supplies nothing")),
        "{diags:?}"
    );
}

#[test]
fn extends_cycle_and_missing_target_are_errors() {
    let cyclic = EXTENDED_DOC.replace("shared/settings.yaml", "a.yaml");
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        &cyclic,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |p| match norm(p).as_str() {
            "/doc/a.yaml" => Ok("extends: b.yaml\n".to_string()),
            "/doc/b.yaml" => Ok("extends: a.yaml\n".to_string()),
            other => Err(format!("no such file {other}")),
        },
    );
    assert!(
        diags.iter().any(|d| d.message.contains("cycle")),
        "{diags:?}"
    );

    let (_, diags) = gpui_forge_runtime::check::check_dir(
        EXTENDED_DOC,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Err("no such file".to_string()),
    );
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("cannot read `extends` target")),
        "{diags:?}"
    );
}

const DOC_PATH_IMPORT: &str = r#"forge: "1.0"
base: gpui-kit
use:
  - w.catalog.yaml

root:
  w-widgets.Gauge:
  value: 3
"#;

#[test]
fn use_path_import_loads_and_namespaces_by_library() {
    // `- w.catalog.yaml` — the file's `library:` becomes the alias.
    let (doc, diags) = gpui_forge_runtime::check::check_dir(
        DOC_PATH_IMPORT,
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

const DOC_PATH_ALIAS: &str = r#"forge: "1.0"
base: gpui-kit
use:
  - foo: w.catalog.yaml

root:
  foo.Gauge:
  value: 3
"#;

#[test]
fn use_path_import_with_explicit_alias() {
    let (doc, diags) = gpui_forge_runtime::check::check_dir(
        DOC_PATH_ALIAS,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Ok(CATALOG.to_string()),
    );
    assert!(doc.is_some());
    assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn missing_use_path_reports_the_entry() {
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        DOC_PATH_IMPORT,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Err("no such file".to_string()),
    );
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("cannot read catalog `w.catalog.yaml`")),
        "{diags:?}"
    );
    // The element ref through the unloaded import reports too.
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("unknown library alias `w-widgets`")),
        "{diags:?}"
    );
}

const DOC_SHADOW: &str = r#"forge: "1.0"
base: gpui-kit
use:
  - gpui-kit: w.catalog.yaml

root:
  gpui-kit.Gauge:
  value: 3
"#;

#[test]
fn alias_shadowing_a_library_id_is_info() {
    // `gpui-kit:` bound to w-widgets' catalog — the alias shadows the real
    // gpui-kit library in the pool.
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        DOC_SHADOW,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |_| Ok(CATALOG.to_string()),
    );
    assert!(
        diags.iter().any(|d| {
            d.severity == forge_spec::diagnostic::Severity::Info
                && d.message.contains("shadows library `gpui-kit`")
        }),
        "{diags:?}"
    );
    // Advisory only — the element still resolves through the alias.
    assert!(
        !diags
            .iter()
            .any(|d| d.severity == forge_spec::diagnostic::Severity::Error),
        "{diags:?}"
    );
}

const DOC_DUP_ALIAS: &str = r#"forge: "1.0"
base: gpui-kit
use:
  - w.catalog.yaml
  - w-widgets: w-widgets

root:
  w-widgets.Gauge:
  value: 3
"#;

#[test]
fn duplicate_effective_alias_errors() {
    // The file's `library:` infers `w-widgets`. The explicit entry repeats it.
    let (_, diags) = gpui_forge_runtime::check::check_dir(
        DOC_DUP_ALIAS,
        "gpui-kit",
        &gpui_forge_runtime::check::catalogs(),
        std::path::Path::new("/doc"),
        |p| match norm(p).as_str() {
            "/doc/w.catalog.yaml" => Ok(CATALOG.to_string()),
            other => Err(format!("no such file {other}")),
        },
    );
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("duplicate import alias `w-widgets`")),
        "{diags:?}"
    );
}
