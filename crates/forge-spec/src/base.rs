//! Base manifest (`bases/<id>.base.yaml`) — which GPUI stack a document
//! targets. See docs/design/multi-base.md and docs/how-to/adapters.md.

use saphyr::{LoadableYamlNode, Yaml};

/// A registered base (component system) — the `base:` field a document sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Base {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// The GPUI crate + pin this base links (e.g. gpui-pre 0.3.10).
    pub gpui_crate: String,
    pub gpui_version: String,
    /// The component library crate + pin (e.g. gpui-kit 0.8).
    pub library_crate: String,
    pub library_version: String,
    pub toolchain: String,
    pub platforms: Vec<String>,
    pub wasm: bool,
    /// Why there is no wasm canvas — shown in web previews.
    pub wasm_note: Option<String>,
    /// Theme system + base catalog ids.
    pub theme: String,
    pub catalog: String,
    pub license: Option<String>,
    /// Library ids known compatible with this base (`use: alias: lib`).
    /// Entries marked `feature:` are runtime feature flags, not adapter
    /// libraries — they stay out of this list.
    pub libraries: Vec<String>,
    /// Compatible library ids with their `version` pins — `lib → "^0.2"`.
    /// Feature-marked entries carry the wrapped crate's version.
    pub library_versions: Vec<(String, String)>,
    /// Entries with `feature:` — `id → runtime flag`. Checking one enables
    /// the flag on `gpui-forge-runtime` instead of adding a dependency.
    pub library_features: Vec<(String, String)>,
}

impl Base {
    fn text(node: &Yaml, key: &str) -> String {
        node[key].as_str().unwrap_or_default().to_string()
    }

    pub fn from_yaml(src: &str) -> Result<Base, String> {
        let docs = Yaml::load_from_str(src).map_err(|e| e.to_string())?;
        let root = docs.into_iter().next().ok_or("empty base manifest")?;
        let gpui = &root["gpui"];
        let library = &root["library"];
        let feature_of = |v: &Yaml| {
            v.as_mapping().and_then(|m| {
                m.iter()
                    .find(|(k, _)| k.as_str() == Some("feature"))
                    .and_then(|(_, v)| v.as_str().map(str::to_owned))
            })
        };
        let libs: Vec<String> = root["libraries"]
            .as_mapping()
            .map(|m| {
                m.iter()
                    .filter(|(_, v)| feature_of(v).is_none())
                    .filter_map(|(k, _)| k.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let lib_features: Vec<(String, String)> = root["libraries"]
            .as_mapping()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| {
                        let id = k.as_str()?.to_owned();
                        Some((id, feature_of(v)?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let lib_versions: Vec<(String, String)> = root["libraries"]
            .as_mapping()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| {
                        let id = k.as_str()?.to_owned();
                        let version = v["version"].as_str().unwrap_or_default().to_owned();
                        Some((id, version))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let platforms: Vec<String> = root["platforms"]
            .as_vec()
            .map(|s| {
                s.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        if root["id"].as_str().is_none() {
            return Err("base manifest is missing `id`".into());
        }
        if root["catalog"].as_str().is_none() {
            return Err("base manifest is missing `catalog`".into());
        }
        Ok(Base {
            id: Self::text(&root, "id"),
            name: Self::text(&root, "name"),
            description: Self::text(&root, "description").into(),
            gpui_crate: Self::text(gpui, "crate"),
            gpui_version: Self::text(gpui, "version"),
            library_crate: Self::text(library, "crate"),
            library_version: Self::text(library, "version"),
            toolchain: Self::text(&root, "toolchain"),
            platforms,
            wasm: root["wasm"].as_bool().unwrap_or(false),
            wasm_note: root
                .as_mapping()
                .and_then(|m| m.iter().find(|(k, _)| k.as_str() == Some("wasm_note")))
                .and_then(|(_, v)| v.as_str().map(str::to_owned)),
            theme: Self::text(&root, "theme"),
            catalog: Self::text(&root, "catalog"),
            license: Self::text(&root, "license").into(),
            libraries: libs,
            library_versions: lib_versions,
            library_features: lib_features,
        })
    }
}
