---
type: Preference
title: Authoring .forge.yaml documents
description: Indentation, named slots and binding rules for Forge documents. These rules cost the
  most debugging time when they are wrong.
tags:
- gpui-forge
- forge-yaml
- preference
sources:
- id: schema
  resource: https://github.com/skamansam/gpui-forge/blob/main/crates/forge-spec/src/yaml_schema.rs
  title: crates/forge-spec/src/yaml_schema.rs
- id: demos
  resource: https://github.com/skamansam/gpui-forge/blob/main/examples/demos/adabraka-demo.forge.yaml
  title: examples/demos/adabraka-demo.forge.yaml
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

Rules that are easy to get wrong when writing `.forge.yaml` documents.[^schema]

# Indentation

An element's props sit at the **same** indentation as the element key, not
nested under it.

```yaml
- adabraka.Textarea:
  placeholder: Notes        # same indent as the element key
  value: $ta
  children:
    - Text: extra
```

Nesting a prop under the element key makes the parser read it as node content.
`forge check` reports it as "an element key holds the node's content, not its
props".[^demos]

# Named slots

`Child#name:` routes a child into a composite widget's named area. Examples:
`Text#expanded` feeds `ExpandableCard`'s expanded part, `FABAction#id` names a
FAB action, `Dialog#id` lets hooks address it.[^schema]

# Props and bindings

- The element's catalog entry declares every prop a document may use. See [the
  catalog contract](catalog-contract.md).
- `on <event>:` keys wire hooks, for example `on click:` or `on change:`.
- A `$name` value binds to `state:`. Bound widgets write changes back. Literal
  values push into cached widget state when they differ.
- `state:` type strings are freeform. `list<string>` and `list<number>` are
  valid.

[^schema]: `crates/forge-spec/src/yaml_schema.rs`
[^demos]: `examples/demos/adabraka-demo.forge.yaml`
