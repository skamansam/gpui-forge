---
type: Preference
title: The catalog contract
description: A library catalog declares the legal props, events, children and component path for
  every element. The schema and the drift check both enforce it.
tags:
- gpui-forge
- catalog
- preference
sources:
- id: catalog
  resource: https://github.com/skamansam/gpui-forge/blob/main/catalogs/adabraka.catalog.yaml
  title: catalogs/adabraka.catalog.yaml
- id: schema
  resource: https://github.com/skamansam/gpui-forge/blob/main/crates/forge-spec/src/yaml_schema.rs
  title: crates/forge-spec/src/yaml_schema.rs
generated:
  by: devin/swe-2
  at: '2026-12-05T18:54:45Z'
---

The catalog is the contract between documents and adapters. Document props
pass the schema check against it. The drift check resolves its `component:`
paths against the vendored upstream source.[^catalog]

# What the schema allows

A document node may use only props declared in the element's `props:` map. It
may also use `children`, `style`, `tooltip` and `on <event>` keys.[^schema] A
prop the catalog does not declare fails the check for every document that uses
it.

# Composite children

Item children get their own catalog element so they pass the check (`Tab`,
`AccordionItem`, `DropdownItem`). Their props feed the parent widget. A
`children:` list on the parent names which item elements it accepts.[^catalog]

# The component path

`component:` must resolve to a real item in the upstream crate
(`adabraka_ui::components::dropdown::DropdownItem`). The `drift` CI job runs
`cargo xtask components --check` and fails on paths that do not resolve. When an
element has no dedicated upstream type, point it at the parent component —
`FABAction` points at `FloatingActionButton`, `SegmentedItem` at
`SegmentedNav`.[^catalog]

# Canvas analogues

`canvas:` names the gpui-kit element an adapter should mirror. Mirror its prop
names where the upstream builder maps cleanly — `selected` index bindings,
`layout` enums, `page` for pagination.

[^catalog]: `catalogs/adabraka.catalog.yaml`
[^schema]: `crates/forge-spec/src/yaml_schema.rs`
