//! The rendered-node map `forge drive` and pick mode read — what painted,
//! not what the document declared. `for:`/`if:`/`match:` expansion happens
//! before recording, and `bake_scope` has already resolved event args, so a
//! `fire` on a recorded path fires exactly what the user would click.

use forge_spec::model::{EventBinding, Node};
use serde_json::{Value as Json, json};

/// One painted node's identity — element name, `id:` and its baked event
/// bindings. Children and props stay out, so the per-frame map stays cheap.
#[derive(Clone)]
pub struct RenderedNode {
    pub element: String,
    pub id: Option<String>,
    /// The resolved `token:` prop — event args lead with it (#180).
    pub token: String,
    pub events: Vec<EventBinding>,
}

impl RenderedNode {
    pub fn of(node: &Node, token: String) -> Self {
        Self {
            element: match &node.element.namespace {
                Some(ns) => format!("{ns}.{}", node.element.name),
                None => node.element.name.clone(),
            },
            id: node.id.clone(),
            token,
            events: node.events.clone(),
        }
    }
}

/// Finds `sel` in the paint list — an exact path first (`0.2.1`), then a
/// declared `id:`. Rows a `for:` expanded all share the template's `id`, so
/// an id lookup returns the first painted row.
pub fn find<'a>(nodes: &'a [(String, RenderedNode)], sel: &str) -> Option<&'a RenderedNode> {
    nodes
        .iter()
        .find(|(path, _)| path == sel)
        .or_else(|| nodes.iter().find(|(_, n)| n.id.as_deref() == Some(sel)))
        .map(|(_, n)| n)
}

/// Nests the flat paint list into the `tree` reply. A parent resolves by
/// the longest recorded path prefix. Expansion keys may contain dots, and
/// a control node that paints nothing leaves no segment to attach to.
pub fn assemble_tree(nodes: &[(String, RenderedNode)], bounds: &dyn Fn(&str) -> Json) -> Json {
    let parent = |i: usize| -> Option<usize> {
        let path = &nodes[i].0;
        (0..i)
            .filter(|&j| {
                let p = &nodes[j].0;
                path.len() > p.len()
                    && path.starts_with(p.as_str())
                    && path.as_bytes()[p.len()] == b'.'
            })
            .max_by_key(|&j| nodes[j].0.len())
    };
    let mut children = vec![Vec::new(); nodes.len()];
    let mut roots = Vec::new();
    for i in 0..nodes.len() {
        match parent(i) {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
    }
    fn build(
        nodes: &[(String, RenderedNode)],
        i: usize,
        children: &[Vec<usize>],
        bounds: &dyn Fn(&str) -> Json,
    ) -> Json {
        let (path, node) = &nodes[i];
        json!({
            "path": path,
            "element": node.element,
            "id": node.id,
            "events": node.events.iter().map(|e| e.event.clone()).collect::<Vec<_>>(),
            "bounds": bounds(path),
            "children": children[i].iter().map(|&c| build(nodes, c, children, bounds)).collect::<Vec<_>>(),
        })
    }
    let mut built: Vec<Json> = roots
        .iter()
        .map(|&r| build(nodes, r, &children, bounds))
        .collect();
    if built.len() == 1 {
        built.pop().unwrap()
    } else {
        // Several painted roots — a control at the document root expanded.
        json!({"path": "0", "element": "root", "id": Json::Null,
               "events": [], "bounds": bounds("0"), "children": built})
    }
}
