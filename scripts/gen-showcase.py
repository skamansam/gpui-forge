#!/usr/bin/env python3
"""Generate minimal instances for every catalog element.

Reads a catalog manifest and a Forge document. Finds elements the document
does not exercise. Prints YAML child entries to append under the root
`children:` list. Elements declared via `children: [X]` nest inside their
parents instead of appearing standalone.

Usage: gen-showcase.py <catalog.yaml> <doc.forge.yaml> [--prefix NAME]
"""

import re
import sys

import yaml

TYPE_DEFAULTS = {
    "string": '"sample"',
    "number": "42",
    "bool": "true",
    "color": '"#3b82f6"',
}

# Bool props that make elements visible/checked — only applied when the
# catalog types the prop as bool.
VISIBILITY_PROPS = {"open", "visible", "checked"}


def prop_type(spec):
    """`open: bool` shorthand and `open: {type: bool}` both yield 'bool'."""
    if isinstance(spec, str):
        return spec
    if isinstance(spec, dict):
        return spec.get("type", "string")
    return "string"


def prop_value(name, spec):
    t = prop_type(spec)
    if t == "enum":
        values = spec.get("values") or []
        if isinstance(values, dict):
            values = list(values)
        return values[0] if values else "Default"
    if t and t.startswith("list<"):
        return "[]"
    return TYPE_DEFAULTS.get(t, '"x"')


def element_entry(name, spec, elements, indent, prefix, emitted, path):
    """Emit one YAML node for an element. Returns list of lines."""
    pad = " " * indent
    prop_pad = " " * (indent + 2)
    child_pad = " " * (indent + 4)
    lines = []
    content = spec.get("content")
    props = spec.get("props") or {}
    children_spec = spec.get("children")

    # Item children nest inside every parent that declares them. `path`
    # holds ancestors and stops cycles such as FileNode nesting itself.
    item_children = []
    if isinstance(children_spec, list):
        item_children = [c for c in children_spec if c in elements]

    required = {
        k: v for k, v in props.items() if isinstance(v, dict) and v.get("required")
    }
    prop_lines = []
    emitted_props = set()
    for k, v in required.items():
        val = prop_value(k, v)
        if val is not None:
            prop_lines.append(f"{prop_pad}{k}: {val}")
            emitted_props.add(k)
    # Set visibility props so the element shows something.
    for k, v in props.items():
        if k in VISIBILITY_PROPS and k not in emitted_props:
            val = "true" if prop_type(v) == "bool" else (prop_value(k, v) or "0")
            prop_lines.append(f"{prop_pad}{k}: {val}")
            emitted_props.add(k)

    full_name = f"{prefix}.{name}" if prefix else name
    has_body = bool(prop_lines) or item_children or children_spec == "any"
    if content and not has_body:
        lines.append(f"{pad}- {full_name}: \"a {name}\"")
    else:
        lines.append(f"{pad}- {full_name}:")
        # Content routes through its named prop when other keys follow.
        if content and content not in emitted_props:
            prop_lines.insert(0, f'{prop_pad}{content}: "a {name}"')
    lines.extend(prop_lines)

    fresh_items = [c for c in item_children if c not in path]
    if fresh_items:
        lines.append(f"{prop_pad}children:")
        for item_name in fresh_items:
            emitted.add(item_name)
            lines.extend(
                element_entry(
                    item_name, elements[item_name], elements,
                    indent + 4, prefix, emitted, path | {name},
                )
            )
    elif children_spec == "any" and content is None:
        # Containers get a Text child so they are not empty.
        if name != "Text":
            lines.append(f"{prop_pad}children:")
            lines.append(f'{child_pad}    - Text: "in a {name}"')
    return lines


def used_elements(doc_text, elements):
    """Element names referenced anywhere as `- Name:` / `  Name:` keys."""
    found = set()
    for m in re.finditer(r"(?:^|\n)\s*-?\s*(?:[a-z_][\w]*\.)?([A-Z][\w]*)[#\s:]", doc_text):
        found.add(m.group(1))
    return found & set(elements)


def main():
    catalog_path, doc_path = sys.argv[1], sys.argv[2]
    prefix = None
    if "--prefix" in sys.argv:
        prefix = sys.argv[sys.argv.index("--prefix") + 1]

    catalog = yaml.safe_load(open(catalog_path))
    elements = catalog["elements"]
    doc_text = open(doc_path).read()

    used = used_elements(doc_text, elements)
    missing = [n for n in elements if n not in used]
    print(f"# {len(used)}/{len(elements)} present, {len(missing)} missing",
          file=sys.stderr)

    emitted = set()
    lines = []
    for name in elements:
        if name in used or name in emitted:
            continue
        spec = elements[name]
        lines.extend(element_entry(name, spec, elements, 0, prefix, emitted, set()))
    print("\n".join(lines))


if __name__ == "__main__":
    main()
