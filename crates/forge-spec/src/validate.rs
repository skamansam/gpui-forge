//! Document validation against catalog manifests.
//!
//! Rules that need no catalog (syntax, value micro-syntax, duplicate keys) happen while
//! reading. This pass validates what depends on the selected base and imported libraries.

use std::collections::HashMap;

use crate::catalog::{Catalog, Children, ElementDef, PropDef};
use crate::diagnostic::{Diagnostic, Pos};
use crate::model::{Control, Document, ElementRef, Node, Value};
use crate::source_map::{NodeSpans, SourceMap};
use crate::style;
use crate::value::is_two_way;

/// Validates `doc` for the project's `base` against the installed `catalogs`.
///
/// `base` is the project's base (from `forge.toml`). A document that declares a different
/// `base:` is reported and not validated further. The base library is the catalog whose `library`
/// id equals `base`. Without a source map,
/// diagnostics point at `1:1`.
pub fn validate(
    doc: &Document,
    base: &str,
    catalogs: &[Catalog],
    map: Option<&SourceMap>,
) -> Vec<Diagnostic> {
    let mut v = Validator {
        map,
        diags: Vec::new(),
        base: None,
        imports: HashMap::new(),
        ids: HashMap::new(),
    };
    v.document(doc, base, catalogs);
    v.diags.sort_by_key(|d| d.pos);
    v.diags
}

struct Validator<'a> {
    map: Option<&'a SourceMap>,
    diags: Vec<Diagnostic>,
    imports: HashMap<&'a str, &'a Catalog>,
    ids: HashMap<&'a str, Pos>,
    base: Option<&'a Catalog>,
}

impl<'a> Validator<'a> {
    fn error(&mut self, pos: Pos, message: impl Into<String>) {
        self.diags.push(Diagnostic::new(pos, message));
    }

    fn hint(&mut self, pos: Pos, message: impl Into<String>, hint: impl Into<String>) {
        self.diags
            .push(Diagnostic::new(pos, message).with_hint(hint));
    }

    fn document(&mut self, doc: &'a Document, base: &str, catalogs: &'a [Catalog]) {
        if let Some(declared) = &doc.base
            && declared != base
        {
            let pos = self.map.and_then(|m| m.base).unwrap_or_else(Pos::start);
            self.hint(
                pos,
                format!("document declares base `{declared}` but the project uses `{base}`"),
                "change `base:` in the document or the project's base in forge.toml",
            );
            return;
        }
        let Some(base_catalog) = catalogs.iter().find(|c| c.library == base) else {
            self.error(
                Pos::start(),
                format!("no catalog installed for base `{base}`"),
            );
            return;
        };
        for import in &doc.imports {
            // A `use:` path target whose file failed to load stays empty —
            // the load diagnostic already reported it.
            if import.library.is_empty() {
                continue;
            }
            let pos = self
                .map
                .and_then(|m| {
                    m.imports
                        .get(&import.alias)
                        .or_else(|| m.imports.get(&import.library))
                        .or_else(|| import.path.as_ref().and_then(|p| m.imports.get(p)))
                        .copied()
                })
                .unwrap_or_else(Pos::start);
            match catalogs.iter().find(|c| c.library == import.library) {
                None => self.hint(
                    pos,
                    format!("unknown library `{}`", import.library),
                    "no catalog manifest is installed for it",
                ),
                Some(catalog) if !catalog.supports_base(base) => {
                    let bases: Vec<&str> = catalog.bases.iter().map(|(b, _)| b.as_str()).collect();
                    self.hint(
                        pos,
                        format!("`{}` does not support the `{base}` base", import.library),
                        format!("it supports: {}", bases.join(", ")),
                    );
                }
                Some(catalog) => {
                    // The alias wins the namespace — advise when it also
                    // names a different library in the search set
                    // (docs/design/imports.md).
                    if import.alias != import.library
                        && catalogs
                            .iter()
                            .any(|c| c.library == import.alias && c.library != import.library)
                    {
                        self.diags.push(
                            Diagnostic::info(
                                pos,
                                format!(
                                    "import alias `{}` shadows library `{}`",
                                    import.alias, import.alias
                                ),
                            )
                            .with_hint(format!(
                                "`{}.Name` resolves to `{}` — pick an alias that is no library id",
                                import.alias, import.library
                            )),
                        );
                    }
                    if self.imports.insert(&import.alias, catalog).is_some() {
                        self.error(pos, format!("duplicate import alias `{}`", import.alias));
                    }
                }
            }
        }
        self.base = Some(base_catalog);
        self.node(&doc.root, base_catalog, &mut Vec::new());
        // `Dialog#name:` bodies validate like any other node. The source map
        // only indexes `root` descendants, so dialogs start at an unreachable
        // path — span lookups miss and positions fall back to `1:1`.
        for (i, dialog) in doc.dialogs.iter().enumerate() {
            self.node(
                dialog,
                base_catalog,
                &mut vec![crate::model::PathStep::Child(usize::MAX - i)],
            );
        }
    }

    fn spans(&self, path: &[crate::model::PathStep]) -> Option<&'a NodeSpans> {
        self.map.and_then(|m| m.nodes.get(path))
    }

    fn node(&mut self, node: &'a Node, base: &'a Catalog, path: &mut Vec<crate::model::PathStep>) {
        let spans = self.spans(path);
        let at = spans.map_or_else(Pos::start, |s| s.element);
        if let Some(id) = &node.id {
            if let Some(first) = self.ids.get(id.as_str()) {
                let message = format!("duplicate id `{id}` (first used at {first})");
                self.error(at, message);
            } else {
                self.ids.insert(id, at);
            }
        }
        // Bare control blocks carry a `forge.X` sentinel element — no catalog
        // validation. Their meaning lives in `control`.
        if !node.is_block()
            && let Some((catalog, def)) = self.element(node, base, at)
        {
            self.check(node, catalog, def, spans, at, path);
        }
        self.style(node, spans, at);
        for (i, child) in node.children.iter().enumerate() {
            path.push(crate::model::PathStep::Child(i));
            self.node(child, base, path);
            path.pop();
        }
        // `else:`/`case` children sit at `e`/`c` path steps — the same paths
        // `node_at` and `forge.Outline` use.
        match &node.control {
            Some(Control::Match {
                cases, otherwise, ..
            }) => {
                for (c, case) in cases.iter().enumerate() {
                    for (i, child) in case.children.iter().enumerate() {
                        path.push(crate::model::PathStep::Case(c, i));
                        self.node(child, base, path);
                        path.pop();
                    }
                }
                for (i, child) in otherwise.iter().enumerate() {
                    path.push(crate::model::PathStep::Else(i));
                    self.node(child, base, path);
                    path.pop();
                }
            }
            Some(Control::If { otherwise, .. }) | Some(Control::For { otherwise, .. }) => {
                for (i, child) in otherwise.iter().enumerate() {
                    path.push(crate::model::PathStep::Else(i));
                    self.node(child, base, path);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    fn element(
        &mut self,
        node: &Node,
        base: &'a Catalog,
        at: Pos,
    ) -> Option<(&'a Catalog, &'a ElementDef)> {
        let catalog = match &node.element.namespace {
            None => base,
            Some(alias) => match self.imports.get(alias.as_str()) {
                Some(catalog) => catalog,
                None => {
                    self.hint(
                        at,
                        format!("unknown library alias `{alias}`"),
                        format!("import it under `use:`, e.g. `{alias}: <library-id>`"),
                    );
                    return None;
                }
            },
        };
        let def = catalog
            .element(&node.element.name)
            .map(|def| (catalog, def));
        if def.is_none() {
            self.error(
                at,
                format!(
                    "`{}` is not an element of `{}`",
                    node.element.name, catalog.library
                ),
            );
        }
        def
    }

    fn check(
        &mut self,
        node: &Node,
        catalog: &Catalog,
        def: &ElementDef,
        spans: Option<&NodeSpans>,
        at: Pos,
        path: &[crate::model::PathStep],
    ) {
        let element = &node.element;
        let content_prop = def.content.as_deref().and_then(|c| def.prop(c));
        if let Some(content) = &node.content {
            let pos = spans.and_then(|s| s.content).unwrap_or(at);
            match content_prop {
                None => self.error(pos, format!("`{element}` takes no content")),
                Some(prop) => {
                    if node.props.iter().any(|(name, _)| *name == prop.name) {
                        self.error(
                            pos,
                            format!(
                                "`{element}` sets `{}` both as content and as a prop",
                                prop.name
                            ),
                        );
                    }
                    self.value(element, prop, content, pos);
                }
            }
        }
        for (name, value) in &node.props {
            let pos = spans.and_then(|s| s.props.get(name)).copied().unwrap_or(at);
            match def.prop(name) {
                Some(prop) => self.value(element, prop, value, pos),
                // `tooltip`, `token` and `panel` are universal props —
                // `token` echoes in every event the element emits (#180),
                // `panel` names the dock pane a `Dock` child fills (#183).
                None if matches!(name.as_str(), "tooltip" | "token" | "panel") => {}
                None => {
                    let known: Vec<&str> = def.props.iter().map(|p| p.name.as_str()).collect();
                    self.hint(
                        pos,
                        format!("`{element}` has no prop `{name}`"),
                        known_list("props", &known),
                    );
                }
            }
        }
        for prop in def.props.iter().filter(|p| p.required) {
            let via_content = node.content.is_some() && content_prop == Some(prop);
            if !via_content && !node.props.iter().any(|(name, _)| *name == prop.name) {
                self.error(at, format!("`{element}` requires `{}`", prop.name));
            }
        }
        for event in &node.events {
            // `error` is the universal host→doc channel — the host pushes
            // errors and the binding fires with `(token, message)` (#180).
            if event.event != "error" && def.event(&event.event).is_none() {
                let pos = spans
                    .and_then(|s| s.events.get(&event.event))
                    .copied()
                    .unwrap_or(at);
                let known: Vec<&str> = def.events.iter().map(|e| e.name.as_str()).collect();
                self.hint(
                    pos,
                    format!("`{element}` has no event `{}`", event.event),
                    known_list("events", &known),
                );
            }
        }
        self.children(node, catalog, def, path);
    }

    /// Library id of the catalog an element reference resolves to.
    fn library_of(&self, element: &ElementRef) -> Option<&'a str> {
        let catalog = match &element.namespace {
            None => self.base,
            Some(alias) => self.imports.get(alias.as_str()).copied(),
        };
        catalog.map(|c| c.library.as_str())
    }

    fn children(
        &mut self,
        node: &Node,
        catalog: &Catalog,
        def: &ElementDef,
        path: &[crate::model::PathStep],
    ) {
        let map = self.map;
        let child_pos = |i: usize| {
            let mut child = path.to_vec();
            child.push(crate::model::PathStep::Child(i));
            map.and_then(|m| m.nodes.get(&child))
                .map_or_else(Pos::start, |s| s.element)
        };
        match &def.children {
            Children::Any => {}
            Children::None => {
                if !node.children.is_empty() {
                    let pos = child_pos(0);
                    self.error(pos, format!("`{}` cannot have children", node.element));
                }
            }
            Children::Only(allowed) => {
                for (i, child) in node.children.iter().enumerate() {
                    // Control blocks are transparent — their own children are
                    // validated when recursed into.
                    if child.is_block() {
                        continue;
                    }
                    let Some(library) = self.library_of(&child.element) else {
                        continue;
                    };
                    // Unqualified entries name the parent's own library. Others are `<library-id>.Element`.
                    let ok = allowed.iter().any(|entry| match entry.rsplit_once('.') {
                        Some((lib, name)) => lib == library && name == child.element.name,
                        None => catalog.library == library && *entry == child.element.name,
                    });
                    if !ok {
                        let pos = child_pos(i);
                        self.hint(
                            pos,
                            format!("`{}` cannot contain `{}`", node.element, child.element),
                            format!("allowed children: {}", allowed.join(", ")),
                        );
                    }
                }
            }
        }
    }

    fn value(&mut self, element: &ElementRef, prop: &PropDef, value: &Value, pos: Pos) {
        if nested_two_way(value) {
            self.error(
                pos,
                format!(
                    "`{element}.{}` cannot contain two-way bindings inside a list",
                    prop.name
                ),
            );
        } else if is_two_way(value) && !prop.bindable {
            self.error(
                pos,
                format!(
                    "`{element}.{}` does not accept two-way bindings; use `$path` instead",
                    prop.name
                ),
            );
        } else if !prop.ty.accepts(value) {
            self.error(
                pos,
                format!("`{element}.{}` must be {}", prop.name, prop.ty),
            );
        }
    }
}

impl Validator<'_> {
    fn style(&mut self, node: &Node, spans: Option<&NodeSpans>, at: Pos) {
        for (key, value) in &node.style {
            let pos = spans.and_then(|s| s.style.get(key)).copied().unwrap_or(at);
            match style::key_type(key) {
                None => match style::closest_key(key) {
                    Some(close) => self.hint(
                        pos,
                        format!("unknown style property `{key}`"),
                        format!("did you mean `{close}`?"),
                    ),
                    None => self.error(pos, format!("unknown style property `{key}`")),
                },
                Some(_) if is_two_way(value) || nested_two_way(value) => self.error(
                    pos,
                    format!("style `{key}` cannot use a two-way binding; use `$path` instead"),
                ),
                Some(ty) if !ty.accepts(value) => {
                    self.error(pos, format!("style `{key}` must be {ty}"));
                }
                Some(_) => {}
            }
        }
    }
}

fn nested_two_way(value: &Value) -> bool {
    matches!(value, Value::List(items) if items.iter().any(|i| is_two_way(i) || nested_two_way(i)))
}

fn known_list(what: &str, names: &[&str]) -> String {
    if names.is_empty() {
        format!("it has no {what}")
    } else {
        format!("known {what}: {}", names.join(", "))
    }
}
