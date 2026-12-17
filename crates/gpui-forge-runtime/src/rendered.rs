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
    /// The node's path split on the renderer's segment separator. A `for:`
    /// row key may itself contain dots — `guide.md` — so ancestry compares
    /// segments, never the joined display path.
    pub segments: Vec<String>,
    pub element: String,
    pub id: Option<String>,
    /// The resolved `token:` prop — event args lead with it (#180).
    pub token: String,
    pub events: Vec<EventBinding>,
}

impl RenderedNode {
    pub fn of(node: &Node, token: String, segments: Vec<String>) -> Self {
        Self {
            segments,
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
/// an id lookup returns the first painted row. Path matches search
/// backwards — an alias arm (`DropdownButton` → `DropdownMenu`) records its
/// mapped widget last at the same path, and `fire` belongs to what painted.
pub fn find<'a>(nodes: &'a [(String, RenderedNode)], sel: &str) -> Option<&'a RenderedNode> {
    nodes
        .iter()
        .rev()
        .find(|(path, _)| path == sel)
        .or_else(|| nodes.iter().find(|(_, n)| n.id.as_deref() == Some(sel)))
        .map(|(_, n)| n)
}

/// Nests the flat paint list into the `tree` reply. A parent resolves by
/// the longest recorded segment prefix. A control node that paints
/// nothing leaves no segment to attach to.
pub fn assemble_tree(nodes: &[(String, RenderedNode)], bounds: &dyn Fn(&str) -> Json) -> Json {
    // Paint order is not document order — a child can record before its
    // parent, so every entry is a candidate. Strict segment prefix is what
    // makes `guide` and `guide.md` siblings, not parent and child.
    // Alias arms render a renamed clone under the same path — the original
    // and the mapping both record. The later entry is what painted, so an
    // earlier record at an identical path drops out of the tree.
    let shadowed = |i: usize| -> bool {
        (i + 1..nodes.len()).any(|j| nodes[j].1.segments == nodes[i].1.segments)
    };
    let parent = |i: usize| -> Option<usize> {
        let mine = &nodes[i].1.segments;
        (0..nodes.len())
            .filter(|&j| {
                j != i
                    && !shadowed(j)
                    && nodes[j].1.segments.len() < mine.len()
                    && mine.starts_with(&nodes[j].1.segments)
            })
            .max_by_key(|&j| nodes[j].1.segments.len())
    };
    let mut children = vec![Vec::new(); nodes.len()];
    let mut roots = Vec::new();
    for i in 0..nodes.len() {
        if shadowed(i) {
            continue;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rn(segments: &[&str]) -> RenderedNode {
        RenderedNode {
            segments: segments.iter().map(|s| s.to_string()).collect(),
            element: "Div".into(),
            id: None,
            token: String::new(),
            events: vec![],
        }
    }

    /// Children paint before their parent under gpui — the flat list is not
    /// document-ordered, so ancestry must scan the whole list.
    #[test]
    fn assemble_tree_nests_child_first_records() {
        let nodes = vec![
            ("0.0".to_owned(), rn(&["0", "0"])),
            ("0".to_owned(), rn(&["0"])),
        ];
        let tree = assemble_tree(&nodes, &|_| Json::Null);
        assert_eq!(tree["path"], "0");
        assert_eq!(tree["children"][0]["path"], "0.0");
    }

    /// A `for:` row key may contain dots — `guide.md` stays a sibling of
    /// `guide`, not its child, because ancestry compares segments.
    #[test]
    fn assemble_tree_dotted_keys_stay_siblings() {
        let nodes = vec![
            ("0.1.guide".to_owned(), rn(&["0", "1", "guide"])),
            ("0.1.guide.md".to_owned(), rn(&["0", "1", "guide.md"])),
            ("0.1".to_owned(), rn(&["0", "1"])),
            ("0".to_owned(), rn(&["0"])),
        ];
        let tree = assemble_tree(&nodes, &|_| Json::Null);
        let kids = &tree["children"][0]["children"];
        assert_eq!(kids.as_array().unwrap().len(), 2);
        assert_eq!(kids[0]["path"], "0.1.guide");
        assert_eq!(kids[1]["path"], "0.1.guide.md");
        assert!(kids[1]["children"].as_array().unwrap().is_empty());
    }

    /// Alias arms (`DropdownButton` → `DropdownMenu`) record the original and
    /// the mapped clone at one path — the tree keeps only what painted last,
    /// and `find` resolves to it.
    #[test]
    fn alias_records_keep_the_last_widget() {
        let mut original = rn(&["0", "1"]);
        original.element = "DropdownButton".into();
        let mut mapped = rn(&["0", "1"]);
        mapped.element = "DropdownMenu".into();
        let nodes = vec![
            ("0".to_owned(), rn(&["0"])),
            ("0.1".to_owned(), original),
            ("0.1".to_owned(), mapped),
            ("0.1.0".to_owned(), rn(&["0", "1", "0"])),
        ];
        let tree = assemble_tree(&nodes, &|_| Json::Null);
        let kids = tree["children"].as_array().unwrap();
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0]["element"], "DropdownMenu");
        assert_eq!(kids[0]["children"][0]["path"], "0.1.0");
        assert_eq!(find(&nodes, "0.1").unwrap().element, "DropdownMenu",);
    }
}
