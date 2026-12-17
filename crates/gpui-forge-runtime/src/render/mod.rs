//! Per-base `ForgeView` — the module is selected by the `base-*` feature so
//! each base compiles its own element renderer against its own UI toolkit.
//! JSON state-path helpers are toolkit-agnostic and shared below.

#[cfg(feature = "base-gpui-kit")]
mod gpui_kit;
#[cfg(feature = "base-gpui-kit")]
pub use gpui_kit::*;
#[cfg(all(test, feature = "base-gpui-kit"))]
mod bind_salt_tests;

#[cfg(all(feature = "base-guise", not(feature = "base-gpui-kit")))]
mod guise;
#[cfg(all(feature = "base-guise", not(feature = "base-gpui-kit")))]
pub use guise::*;

#[cfg(all(
    feature = "base-bezel",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-adabraka")
))]
mod bezel;
#[cfg(all(
    feature = "base-bezel",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-adabraka")
))]
pub use bezel::*;

#[cfg(any(
    all(
        feature = "base-ratatui",
        not(feature = "base-gpui-kit"),
        not(feature = "base-guise"),
        not(feature = "base-bezel"),
        not(feature = "base-adabraka")
    ),
    feature = "ratatui-embed"
))]
pub mod ratatui;
#[cfg(all(
    feature = "base-ratatui",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-bezel"),
    not(feature = "base-adabraka")
))]
pub use ratatui::*;

#[cfg(all(
    feature = "base-iced",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-bezel"),
    not(feature = "base-adabraka"),
    not(feature = "base-ratatui")
))]
mod iced;
#[cfg(all(
    feature = "base-iced",
    not(feature = "base-gpui-kit"),
    not(feature = "base-guise"),
    not(feature = "base-bezel"),
    not(feature = "base-adabraka"),
    not(feature = "base-ratatui")
))]
pub use iced::*;

use forge_spec::{Color, Path, PathSegment, Value};
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

/// A process-unique `ForgeView` id — adapter caches partition by it so a
/// keyed entity from one view can never serve another.
pub fn next_view_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A keyed entity cache with a frame-end sweep. Lookups mark the key live.
/// `sweep` drops every entry its view's render pass did not touch. Keys are
/// `(view, node-key)` pairs — `ForgeView` ids partition one shared map so a
/// key reused across views never collides.
pub struct KeyedCache<T> {
    entries: HashMap<(u64, String), T>,
    touched: HashSet<(u64, String)>,
}

impl<T> Default for KeyedCache<T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            touched: HashSet::new(),
        }
    }
}

impl<T> KeyedCache<T> {
    /// Marks `key` live for this pass and returns its entry — inserting
    /// `f`'s value when absent.
    pub fn get_or_insert(&mut self, view: u64, key: &str, f: impl FnOnce() -> T) -> &mut T {
        self.touched.insert((view, key.to_owned()));
        self.entries.entry((view, key.to_owned())).or_insert_with(f)
    }

    /// Marks `key` live and returns the shared entry.
    pub fn get(&mut self, view: u64, key: &str) -> Option<&T> {
        if self.entries.contains_key(&(view, key.to_owned())) {
            self.touched.insert((view, key.to_owned()));
        }
        self.entries.get(&(view, key.to_owned()))
    }

    /// Marks `key` live and returns the mutable entry.
    pub fn get_mut(&mut self, view: u64, key: &str) -> Option<&mut T> {
        if self.entries.contains_key(&(view, key.to_owned())) {
            self.touched.insert((view, key.to_owned()));
        }
        self.entries.get_mut(&(view, key.to_owned()))
    }

    /// `true` when `key` has an entry — also marks it live.
    pub fn contains_key(&mut self, view: u64, key: &str) -> bool {
        if self.entries.contains_key(&(view, key.to_owned())) {
            self.touched.insert((view, key.to_owned()));
            true
        } else {
            false
        }
    }

    /// Inserts or replaces `key`'s entry and marks it live.
    pub fn insert(&mut self, view: u64, key: impl Into<String>, value: T) -> Option<T> {
        let key = key.into();
        self.touched.insert((view, key.clone()));
        self.entries.insert((view, key), value)
    }

    /// Removes `key`'s entry, returning it for teardown.
    pub fn remove(&mut self, view: u64, key: &str) -> Option<T> {
        self.touched.remove(&(view, key.to_owned()));
        self.entries.remove(&(view, key.to_owned()))
    }

    /// Drops every entry of `view` the last pass did not touch, handing each
    /// to `f` — a pty kill, a player stop, a `release()`.
    pub fn sweep_with(&mut self, view: u64, mut f: impl FnMut(&str, T)) {
        let dead: Vec<String> = self
            .entries
            .keys()
            .filter(|(v, k)| *v == view && !self.touched.contains(&(*v, k.clone())))
            .map(|(_, k)| k.clone())
            .collect();
        for k in dead {
            if let Some(v) = self.entries.remove(&(view, k.clone())) {
                f(&k, v);
            }
        }
        self.touched.retain(|(v, _)| *v != view);
    }

    /// `sweep_with` without teardown.
    pub fn sweep(&mut self, view: u64) {
        self.sweep_with(view, |_, _| {});
    }

    /// `sweep_with` but keeps untouched entries `keep` accepts. A preview
    /// holding a document survives its node leaving the tree — tab switches
    /// drop the node, not the host-loaded document or its wiring.
    pub fn sweep_keep(&mut self, view: u64, keep: impl Fn(&T) -> bool, mut f: impl FnMut(&str, T)) {
        let dead: Vec<String> = self
            .entries
            .iter()
            .filter(|((v, k), val)| {
                *v == view && !self.touched.contains(&(*v, k.clone())) && !keep(val)
            })
            .map(|((_, k), _)| k.clone())
            .collect();
        for k in dead {
            if let Some(v) = self.entries.remove(&(view, k.clone())) {
                f(&k, v);
            }
        }
        self.touched.retain(|(v, _)| *v != view);
    }

    /// Drops every entry of `view` — the document or state was replaced, so
    /// nothing from before is valid. Returns the dropped values.
    pub fn reset(&mut self, view: u64) -> Vec<T> {
        self.touched.retain(|(v, _)| *v != view);
        let keys: Vec<String> = self
            .entries
            .keys()
            .filter(|(v, _)| *v == view)
            .map(|(_, k)| k.clone())
            .collect();
        keys.into_iter()
            .filter_map(|k| self.entries.remove(&(view, k)))
            .collect()
    }

    /// Drops the whole map.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.touched.clear();
    }

    /// Live entry count — tests and bounds checks.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` when the map is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A node's bound props as a salt string. Cache keys append it so a sibling
/// reuse of the positional key cannot serve a widget bound to a different
/// path. Sorted so prop order does not matter.
#[cfg(any(
    feature = "base-gpui-kit",
    all(feature = "base-guise", not(feature = "base-gpui-kit")),
    all(
        feature = "base-bezel",
        not(feature = "base-gpui-kit"),
        not(feature = "base-guise"),
        not(feature = "base-adabraka")
    )
))]
pub(crate) fn bind_salt(node: &forge_spec::Node) -> String {
    let mut bound = node
        .props
        .iter()
        .filter_map(|(name, value)| match value {
            forge_spec::Value::Binding { path, .. } => Some(format!("{name}={path}")),
            _ => None,
        })
        .collect::<Vec<_>>();
    if let Some(forge_spec::Value::Binding { path, .. }) = &node.content {
        bound.push(format!("*={path}"));
    }
    bound.sort();
    bound.join("&")
}

/// Reads `path` out of a JSON state tree — `a.b` walks objects, `a.0` indexes
/// arrays (the binding path syntax the document writes).
pub fn get_path<'a>(json: &'a Json, path: &Path) -> Option<&'a Json> {
    let mut current = json;
    for segment in &path.0 {
        current = match segment {
            PathSegment::Field(field) => current.get(field.as_str())?,
            PathSegment::Index(index) => current.get(index)?,
        };
    }
    Some(current)
}

/// Binding lookup with the `meta` namespace: `meta.*` paths read the document
/// meta object. Anything else reads view state.
pub fn lookup_path<'a>(meta: &'a Json, state: &'a Json, path: &Path) -> Option<&'a Json> {
    let (root, segments) = match path.0.first() {
        Some(PathSegment::Field(name)) if name == "meta" => (meta, &path.0[1..]),
        _ => (state, &path.0[..]),
    };
    segments.iter().try_fold(root, |j, s| match s {
        PathSegment::Field(f) => j.get(f.as_str()),
        PathSegment::Index(i) => j.get(i),
    })
}

/// A document's `meta:` map as a JSON object — `{$meta.k}` bindings resolve
/// against it.
pub fn doc_meta(doc: &forge_spec::Document) -> Json {
    Json::Object(
        doc.meta
            .iter()
            .map(|(k, v)| (k.clone(), Json::String(v.clone())))
            .collect(),
    )
}

/// A `style_changed` write's `Json` as a style `Value` — `null`, `""` and
/// the `[none]` Select sentinel all remove the entry (`None`). Bools/numbers
/// map to real `Value`s instead of being flattened to strings. Strings go
/// through the Forge value lexer (`8px` → length, `true` → bool, `row` →
/// enum, `$theme.x` → token) — before this, a `gap: "8"` typed in the
/// Inspector stored `Value::String`, which every style arm silently dropped.
pub fn style_edit_value(json: &Json) -> Option<Value> {
    if json.is_null() || json.as_str().is_some_and(|s| s.is_empty() || s == "[none]") {
        return None;
    }
    Some(match json {
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Number {
            value: n.as_f64().unwrap_or_default(),
            unit: None,
        },
        Json::String(s) => Color::parse_hex(s)
            .map(Value::Color)
            .or_else(|| forge_spec::value::parse_value(s, forge_spec::value::Quoting::Plain).ok())
            .unwrap_or_else(|| Value::String(s.clone())),
        _ => Value::String(json.as_str().unwrap_or_default().to_owned()),
    })
}

/// Writes `value` at `path` in a JSON state tree, creating objects/arrays as
/// needed — the inverse of `get_path`.
pub fn set_path(state: &mut Json, path: &Path, value: Json) {
    let mut target = state;
    for segment in &path.0 {
        target = match segment {
            PathSegment::Field(name) => {
                if !target.is_object() {
                    *target = Json::Object(Default::default());
                }
                target
                    .as_object_mut()
                    .expect("just made an object")
                    .entry(name.clone())
                    .or_insert(Json::Null)
            }
            PathSegment::Index(i) => {
                // Doc/state paths are untrusted — a giant index would pad a
                // vector with gigabytes of nulls (or overflow `i + 1` on
                // usize::MAX). Past the cap the write is dropped.
                if *i > 4096 {
                    return;
                }
                if !target.is_array() {
                    *target = Json::Array(Vec::new());
                }
                let items = target.as_array_mut().expect("just made an array");
                if items.len() <= *i {
                    items.resize(*i + 1, Json::Null);
                }
                &mut items[*i]
            }
        };
    }
    *target = value;
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_spec::model::Unit;

    #[test]
    fn style_edit_lexes_typed_strings() {
        // Numbers with units become real lengths — `Value::String("8")` was
        // silently dropped by every style arm before the lexer existed.
        assert_eq!(
            style_edit_value(&Json::String("8px".into())),
            Some(Value::Number {
                value: 8.0,
                unit: Some(Unit::Px)
            })
        );
        assert_eq!(
            style_edit_value(&Json::String("2".into())),
            Some(Value::Number {
                value: 2.0,
                unit: None
            })
        );
        assert_eq!(
            style_edit_value(&Json::String("true".into())),
            Some(Value::Bool(true))
        );
        assert_eq!(
            style_edit_value(&Json::String("row".into())),
            Some(Value::Enum("row".into()))
        );
        assert!(matches!(
            style_edit_value(&Json::String("#3b82f6".into())),
            Some(Value::Color(_))
        ));
        // Removal sentinels.
        assert_eq!(style_edit_value(&Json::Null), None);
        assert_eq!(style_edit_value(&Json::String(String::new())), None);
        assert_eq!(style_edit_value(&Json::String("[none]".into())), None);
    }
}
