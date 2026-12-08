# Multi-base architecture — design RFC (#71)

Status: **shipped** — all six registered bases have render twins, preview
hosts, `forge build` templates, and `xtask` dispatch. `use:` adapters work
(`forge-lib-ely`). WASM canvas bundles exist for the four wasm-capable
bases (#99).

## Goal

A Forge document renders against a **base component system** — pick your
widget stack, keep your document. The shipped bases are gpui-kit
(default), guise (vanilla GPUI 0.2.2), Bezel (Zed f16f96), adabraka-ui,
ratatui (TUI), and iced (Elm-style). Third-party **libraries** (gpui-video-player, zorite widgets, Ely components…)
bolt onto a base through adapter crates with their own element namespaces.

## What exists

- **Base selection is a compile-time Cargo feature.** `gpui-forge-runtime` has
  `base-*` features. Exactly one must be enabled for render consumers
  (feature-free is legal for non-render consumers like `check`).
  `base.rs` exposes `BASE_ID` and re-exports the base crate (`kit`).
- **Four render models.** GPUI bases implement `Render`/`AnyElement`. Ratatui
  draws via `render(&mut Frame)`. Iced returns `view()`/`update()`. The WASM
  canvases use the same `ForgeView` contract through a `cdylib` per base.
- **Per-base preview hosts** (`forge-preview-<base>`): Studio spawns the host
  that matches the doc's `base:` and drives it over a shared JSON-lines
  protocol. The same `HostMsg`/`emit`/`spawn_reader` code serves every base.
- **Nested workspaces** contain `links` conflicts. `hosts/adabraka/` has its
  own `Cargo.lock` because adabraka-gpui 0.5 is a separate gpui fork — its
  types can't mix with gpui-pre in one binary. A `[patch]` + vendored crate
  fixes the upstream bug locally without touching the root graph. Yes, it's
  as fun as it sounds. Separately,
  `vendor/adabraka-ui` retargets the widget crate at gpui-pre, so
  `use: adabraka` renders inside the gpui-kit base.
- **WASM canvas bundles** (#99): `forge-web-canvas` builds
  `canvas-<base>.wasm` per wasm-capable base. The bundles are gpui-kit
  (28MB, nightly), bezel (14MB, nightly, vendored upstream `wasm_thread`
  fix), iced (5.1MB, stable), and ratatui (xterm.js in the browser). The
  site's `?base=`
  routes to the right bundle.
- **Documents declare a base** via `base: gpui-kit` or inherit it from
  `forge.toml`. Validation rejects unknown bases.
- **Namespaces + imports:** `use:` maps an alias to a library id + version.
  `ely.VideoPlayer` resolves through `Import.alias`. Import aliases are unique
  and cannot shadow the base namespace.
- **Per-library catalogs** (`catalogs/*.catalog.yaml`) describe props, children
  rules and snippets. Validation runs across the base + imported catalogs.
- **Per-base runtime builds** (#93): feature-gated compilation, base-guards CI
  job verifies unsupported bases fail fast.

## Decisions

1. **One base per binary.** A compiled app targets exactly one base — the base
   is a Cargo feature, not a runtime switch. Static linking keeps the binary
   small and lets adapters use the base's types directly. Studio and the web
   canvas can embed several runtimes via out-of-process preview hosts (#97).
2. **Adapter contract.** An adapter crate for library `L` on base `B` provides:
   - a **catalog manifest** declaring L's elements, props (with Forge types),
     content roles, children rules, snippets and a `base:` compatibility list.
   - a **render shim** mapping `(element, props, style, children)` to L's
     native components, built against B's component API.
   - optional **theme-token mappings** bridging L's styling to B's theme.
   `forge-spec` verifies elements/props from the manifest. The shim only runs
   when Forge compiles the matching base feature.
3. **Library pinning.** `use:` entries carry semver reqs. `forge.toml`
   `[libraries]` passes them to the generated app's Cargo.toml as real deps.
   The resolved adapter crates' versions get recorded in the build manifest.
4. **Compatibility is a data problem.** Bases and libraries declare supported
   combinations in their catalogs (`base:` lists). `forge check` errors on an
   incompatible document before any build. The compatibility matrix for docs
   (#80) builds from catalog data, not hand-maintained.
5. **Migration is mechanical.** `forge migrate --base <b>` (#101) rewrites
   `base:`, prunes/re-maps props the target base doesn't support, and emits a
   diagnostics report for elements with no equivalent — it doesn't guess.

## Open

- **Base manifest format + registry** (#91): today only `BASE_ID` exists.
  The manifest is where per-base metadata (elements, theme keys, platform
  constraints) should live.
- **Adapter SDK** (#81): the `ForgeLibrary` trait landed (#74) —
  `alias()` + `catalog()` + `render()`. `forge-lib-ely` is the reference
  implementation (all 37 catalog elements), `forge-lib-template` is the
  authoring template.
- **License policy** (#82): GPL-marked libraries (zorite) stay opt-in. The
  compiler emits a license report at build time.
- **Porting tracker** (#83): libraries that fit no existing base get ported
  upstream rather than shimmed forever.
