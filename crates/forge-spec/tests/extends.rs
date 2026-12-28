//! `extends:` — parsing, chain resolution and merge semantics.

use forge_spec::extends;
use forge_spec::yaml;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A `read` closure backed by memory — `resolve` falls back to the raw
/// path when `canonicalize` fails, so fake paths stay stable keys.
fn files(map: &[(&str, &str)]) -> impl FnMut(&Path) -> Result<String, String> {
    let map: HashMap<PathBuf, String> = map
        .iter()
        .map(|(p, s)| (PathBuf::from(p), s.to_string()))
        .collect();
    move |p| {
        map.get(p)
            .cloned()
            .ok_or_else(|| format!("no such file {}", p.display()))
    }
}

#[test]
fn parses_and_writes_extends() {
    let (doc, map) =
        yaml::from_str_with_source_map("forge: \"1.0\"\nextends: forge.toml\nroot:\n  Text: hi\n")
            .unwrap();
    assert_eq!(doc.extends.as_deref(), Some("forge.toml"));
    assert_eq!(map.extends.unwrap().line, 2);
    let out = yaml::to_string(&doc, &yaml::WriteOptions::default());
    assert!(out.contains("extends: forge.toml"), "{out}");
}

#[test]
fn inherit_doc_wins_and_parent_fills() {
    let mut doc = yaml::from_str(
        r#"forge: "1.0"
base: gpui-kit
use:
  widgets: acme-widgets
state:
  theme: string
meta:
  name: Child
root:
  Text: hi
"#,
    )
    .unwrap();
    let parent = extends::Settings {
        base: Some("ratatui".into()),
        imports: vec![
            forge_spec::Import {
                alias: "widgets".into(),
                library: "parent-widgets".into(),
                version: None,
                path: None,
            },
            forge_spec::Import {
                alias: "charts".into(),
                library: "acme-charts".into(),
                version: None,
                path: None,
            },
        ],
        catalogs: vec!["shared.catalog.yaml".into()],
        meta: vec![
            ("name".into(), "Parent".into()),
            ("icon".into(), "star".into()),
        ],
        state: vec![
            ("theme".into(), "number".into()),
            ("lang".into(), "string".into()),
        ],
        menus: vec![forge_spec::MenuDecl {
            label: "View".into(),
            items: vec![],
        }],
        keymap: None,
        next: None,
    };
    let added = extends::inherit(&mut doc, &parent, Path::new("/doc"));
    // base, widgets-alias, name and theme all lose to the doc. Charts,
    // catalog, icon, lang and the View menu fill in.
    assert_eq!(added, 5);
    assert_eq!(doc.base.as_deref(), Some("gpui-kit"));
    assert_eq!(doc.imports[0].alias, "widgets");
    assert_eq!(doc.imports[0].library, "acme-widgets");
    assert_eq!(doc.imports[1].alias, "charts");
    assert_eq!(doc.catalogs, ["shared.catalog.yaml"]);
    assert_eq!(
        doc.meta.iter().find(|(k, _)| k == "name").unwrap().1,
        "Child"
    );
    assert_eq!(
        doc.state.iter().find(|(k, _)| k == "theme").unwrap().1,
        "string"
    );
    assert!(doc.menus.iter().any(|m| m.label == "View"));
}

#[test]
fn manifest_settings_maps_forge_and_libraries() {
    let s = extends::manifest_settings(
        r#"
[package]
name = "app"

[forge]
catalogs = [
  "catalogs/team.catalog.yaml",
]

[libraries]
ely-core = "^0.2"
"#,
        Path::new("/proj"),
    );
    assert_eq!(
        s.catalogs,
        [Path::new("/proj")
            .join("catalogs/team.catalog.yaml")
            .display()
            .to_string()
            .replace('\\', "/")]
    );
    assert_eq!(s.imports.len(), 1);
    assert_eq!(s.imports[0].alias, "ely-core");
    assert_eq!(s.imports[0].version.as_deref(), Some("^0.2"));
}

#[test]
fn resolve_chains_yaml_then_terminates_at_toml() {
    let doc =
        yaml::from_str("forge: \"1.0\"\nextends: shared/app.yaml\nroot:\n  Text: hi\n").unwrap();
    let read = files(&[
        (
            "/proj/shared/app.yaml",
            "extends: ../team/base.yaml\nuse:\n  w: app-widgets\n",
        ),
        (
            "/proj/team/base.yaml",
            "extends: ../forge.toml\nstate:\n  x: string\n",
        ),
        (
            "/proj/forge.toml",
            "[forge]\ncatalogs = [\"c/t.catalog.yaml\"]\n",
        ),
    ]);
    let resolved = extends::resolve(&doc, Path::new("/proj"), read);
    assert!(resolved.error.is_none(), "{:?}", resolved.error);
    assert_eq!(resolved.chain.len(), 3);
    assert_eq!(resolved.layers.len(), 3);
    assert_eq!(resolved.layers[0].imports[0].alias, "w");
    assert!(
        resolved.layers[2]
            .catalogs
            .iter()
            .any(|c| c.replace('\\', "/").ends_with("c/t.catalog.yaml"))
    );
}

#[test]
fn resolve_reports_cycle_and_missing_target() {
    let cyclic = yaml::from_str("forge: \"1.0\"\nextends: a.yaml\nroot:\n  Text: hi\n").unwrap();
    let read = files(&[
        ("/p/a.yaml", "extends: b.yaml\n"),
        ("/p/b.yaml", "extends: a.yaml\n"),
    ]);
    let resolved = extends::resolve(&cyclic, Path::new("/p"), read);
    assert!(resolved.cycle.unwrap().contains("cycle"));
    assert!(resolved.error.is_none());

    let missing =
        yaml::from_str("forge: \"1.0\"\nextends: gone.yaml\nroot:\n  Text: hi\n").unwrap();
    let resolved = extends::resolve(&missing, Path::new("/p"), files(&[]));
    assert!(resolved.error.unwrap().contains("cannot read"));
}

#[test]
fn a_project_manifest_can_never_cycle() {
    // A doc whose project lists it still ends the walk at the manifest —
    // `forge.toml` is terminal, so membership never forms a loop.
    let doc = yaml::from_str("forge: \"1.0\"\nextends: forge.toml\nroot:\n  Text: hi\n").unwrap();
    let read = files(&[(
        "/p/forge.toml",
        "[forge]\ndocuments = [\"app.forge.yaml\"]\n",
    )]);
    let resolved = extends::resolve(&doc, Path::new("/p"), read);
    assert!(resolved.cycle.is_none());
    assert!(resolved.error.is_none());
    assert_eq!(resolved.chain.len(), 1);
}

#[test]
fn nearest_layer_wins_over_farther() {
    let mut doc = yaml::from_str("forge: \"1.0\"\nroot:\n  Text: hi\n").unwrap();
    let near = extends::Settings {
        meta: vec![("k".into(), "near".into())],
        ..Default::default()
    };
    let far = extends::Settings {
        base: Some("ratatui".into()),
        meta: vec![("k".into(), "far".into()), ("only".into(), "far".into())],
        ..Default::default()
    };
    // Chain order is nearest first — apply in order, each fills gaps.
    assert_eq!(extends::inherit(&mut doc, &near, Path::new("/doc")), 1);
    assert_eq!(extends::inherit(&mut doc, &far, Path::new("/doc")), 2);
    assert_eq!(doc.meta.iter().find(|(k, _)| k == "k").unwrap().1, "near");
    assert_eq!(doc.base.as_deref(), Some("ratatui"));
}
