# Devin Pro 4-Day Code Scan Plan for `gpui-forge`

This is a security audit report for the gpui-forge project. Each section is the output from the devin /scan tool.

Gemini created this plan - https://share.google/aimode/zcfd839xZtPyerpqo


## Architecture Overview & Scope Rationale

`gpui-forge` spans multiple architectural layers:

* **Six UI Bases:** `gpui-kit`, `guise` (formerly `gpui02`), `Bezel`, `adabraka-ui`, `ratatui`, and `iced`.
* **Expanded `use:` Adapter Ecosystem:** Ely components (including B3 feedback widgets), `gpui-kit` (`gc` compat), video player, PDF, whiteboard, math, HIG, flow, and Base GPUI.
* **Core Workspace Crates & Tooling:** `forge-spec`, `gpui-forge-runtime`, `forge-cli`, `forge-studio`, `forge-compiler`, `forge-preview` (host protocol streaming for terminal/non-GPUI bases), `forge-term` (`alacritty_terminal`-backed emulator), `forge-web` (Svelte + WASM canvas), and `drift.toml` / `xtask` provenance checks.

`gpui-forge-runtime` is the only crate embedded into downstream desktop applications. It must safely handle all six bases plus every `use:` adapter compiled into WASM or native binaries. Splitting the audit into **four read-only daily scans** keeps each run inside a single **Devin Pro ($20/month)** daily quota while achieving full coverage.

---

## 4-Day Scan Schedule

| Day | Target Scope | Audit Focus | Expected Pro Quota Impact |
| :--- | :--- | :--- | :--- |
| **Day 1** | `crates/forge-spec` & `crates/gpui-forge-runtime` (Core Engine) | **Runtime Security & Trust Boundaries:** YAML/JSON loading (`saphyr` / `serde_json`), state store & hook/sink dispatch, asset path loading, and WASM/native parity boundaries. | **Low–Moderate** (fits comfortably in 1 daily quota) |
| **Day 2** | `crates/gpui-forge-runtime` (Base Renderers: `gpui-kit`, `guise`, `Bezel`, `adabraka-ui`, `ratatui`, `iced`) | **Cross-Base Runtime Stability:** Panic safety (`unwrap`/`expect`), theme/color mapping edge cases, and invalid prop handling across all six rendering bases. | **Moderate** (fits in 1 daily quota when excluding `examples/`) |
| **Day 3** | `crates/gpui-forge-runtime` (All `use:` Adapter Crates) | **Adapter & Parser Attack Surface:** Unsafe FFI, memory exhaustion/DoS, malformed media/document inputs, and unmount leaks across PDF, video, whiteboard, math, Ely, HIG, and flow adapters. | **Moderate–High** (fits in 1 daily quota) |
| **Day 4** | `forge-studio`, `forge-preview`, `forge-term`, `forge-compiler`, `forge-cli` | **Builder & Preview Stability:** Studio UI panics, host-process IPC framing (`forge-preview` / `forge-term`), file-watcher leaks, and `--codegen` / `skeleton` scaffolding edge cases. | **Moderate** (fits in 1 daily quota) |

---

## Copy-Pasteable `/scan` Prompts

> **Important:** Run each prompt in Devin Code Scans with **auto-fix PRs disabled**. That way you can triage findings first and avoid spending extra compute on low-priority pull requests.

### Day 1: Core Runtime & Spec Loading Security

```text
Scan crates/forge-spec and the core engine modules of crates/gpui-forge-runtime (excluding base-specific renderers, adapter submodules, examples/, forge-web/, and docs). Assume downstream host apps pass untrusted YAML/JSON documents, dynamic state payloads, and user-supplied file paths into gpui-forge-runtime. Audit for:

1. Security: Path traversal or arbitrary file access in asset loading and document resolution, unbounded recursion/allocation in saphyr YAML or JSON parsing, and unsafe state/hook injection.
2. Runtime Stability: Reachable .unwrap(), .expect(), or indexing panics, lock contention or deadlocks in store / ForgeView updates, and silent error swallowing.

Produce a severity-ranked report without opening fix PRs.
```

### Day 2: All Six Base Renderers (`gpui-kit`, `guise`, `Bezel`, `adabraka-ui`, `ratatui`, `iced`)

```text
Scan the six base renderer modules inside crates/gpui-forge-runtime (gpui-kit, guise, Bezel, adabraka-ui, ratatui, and iced). Exclude examples/ and docs. Assume downstream apps may target any of these six bases on native desktop or WASM. Audit for:

1. Reachable runtime panics (unwrap, expect, out-of-bounds slices) triggered by valid-schema .forge.yaml properties or unexpected state types.
2. Missing bounds checks, layout/rendering infinite loops, or uncleaned subscriptions/entities on view teardown.

Produce a severity-ranked report without opening fix PRs.
```

### Day 3: All `use:` Adapter Modules (Media, Documents & Component Libraries)

```text
Scan all use: adapter modules and crates used by gpui-forge-runtime (covering Ely components, gpui-kit/gc, video player, PDF, whiteboard, math, HIG, flow, and Base GPUI). Exclude examples/ and docs. Assume downstream developers can combine any compatible adapters in production desktop apps. Audit for:

1. Security: unsafe blocks, FFI memory safety issues, malicious URL/file loading, and DoS/OOM vectors when parsing untrusted PDFs, videos, or math/whiteboard payloads.
2. Stability: Unhandled Err/None states when media or external resources fail to load, and leaked threads/handles on widget unmount.

Produce a severity-ranked report without opening fix PRs.
```

### Day 4: Builder, Preview Hosts & Compiler Stability

```text
Scan crates/forge-studio, crates/forge-preview, crates/forge-term, crates/forge-compiler, and crates/forge-cli. Exclude examples/, forge-web/, and docs. Focus strictly on desktop builder stability and bug prevention:

1. UI thread panics or unhandled errors in forge-studio during live reload and mtime file-watching.
2. IPC protocol deserialization panics, zombie child processes, or buffer overflows in forge-preview and forge-term ANSI stream emulation.
3. Invalid Rust code emission or silent validation bypasses in forge-compiler (--codegen / skeleton) and forge check.

Produce a severity-ranked report without opening fix PRs.
```

---

## Free Local Pre-Checks (Save Devin Quota)

Run these workspace checks locally before Day 1 so Devin does not spend tokens reporting issues your existing tooling already catches:

```bash
# Verify component registry and upstream graft alignment
cargo xtask components --check

# Run full workspace test suite and lints
cargo test --workspace
cargo clippy --workspace --all-targets

# Check third-party dependencies (especially video, PDF, and fork crates) for known CVEs
cargo audit
```

-----

# Security & Stability Audit: forge-spec and gpui-forge-runtime

**Repo:** skamansam/gpui-forge · **Scan:** scan-3dfe6952736645ceb15ad27613cb5f91 · **Mode:** report only (no fix PRs)

## Summary

The scan audited `forge-spec` and `gpui-forge-runtime` for security flaws and runtime-stability defects. It found **10 open findings: 0 critical, 0 high, 5 medium, 5 low**. Runtime validation did not run, so every impact below comes from analysis, not a demonstrated exploit.

Three root causes account for 8 findings:

- **Drive protocol hardening (`drive.rs`, 4 findings).** The `FORGE_DRIVE` socket trusts the shared `/tmp/forge-drive` dir, uses a weak token compare and caps nothing. One hardening pass fixes all four.
- **Unbounded YAML parsing (`forge-spec/src/yaml/tree.rs`, 2 findings).** No depth, size or byte-alias budget. A small crafted `.forge.yaml` crashes Studio, the CLI or the preview host.
- **Byte-offset hex slicing (2 findings).** Non-ASCII color strings panic the renderer. A single `is_ascii()` guard per function fixes each one.

The worst issue reachable from an untrusted document is **hook dispatch from the embedded ratatui pane**. Any handler name in a document reaches Studio's command set.

## Breakdown

| Severity | Count |
|---|---|
| Critical | 0 |
| High | 0 |
| Medium | 5 |
| Low | 5 |

| Category | Class | Count | Severity |
|---|---|---|---|
| insecure-temp-file | Security | 1 | M |
| untrusted-hook-dispatch | Security | 1 | M |
| weak-authentication | Security | 1 | L |
| unbounded-resource-consumption | Security (DoS) | 1 | L |
| unbounded-yaml-nesting | Runtime Stability | 1 | M |
| yaml-alias-amplification | Runtime Stability | 1 | M |
| string-slice-panic | Runtime Stability | 2 | M, L |
| unchecked-untrusted-input | Runtime Stability | 1 | L |
| unbounded-network-read | Runtime Stability | 1 | L |

## Findings (severity-ranked)

### MEDIUM

#### M1. [Security] Drive discovery file trusts a shared temp dir, so an attacker can read the token and follow symlinks
`crates/gpui-forge-runtime/src/drive.rs` L150, 157, 187, 197, 201, 215, 220 · `sfind-d98e89605e8b43f994bbba340959453a`

**Root cause:** When `FORGE_DRIVE_DIR` and `XDG_RUNTIME_DIR` are unset, `drive_dir()` falls back to `/tmp/forge-drive`. `mode(0o700)` applies only when the dir is new, and nothing checks the owner or mode of an existing dir. The discovery file opens with `create+truncate` and no `create_new` or `O_NOFOLLOW`. **Impact:** Another local user can pre-create the dir, a file or a symlink. They then read the auth token and get full drive control (`set`, `state`, `call`, `fire`, `key`, `quit`). Through the symlink they can also overwrite any file the victim can write. The issue needs opt-in `FORGE_DRIVE` and a multi-user host. **Fix:** Check that the dir is a real directory owned by the uid with mode 0700, or fall back to `forge-drive-<uid>`. Open the file with `create_new` + `O_NOFOLLOW`. In `targets()`, skip files the uid does not own. *(This dir is also the vector for L1.)*

#### M2. [Security] Embedded ratatui pane forwards any document handler name to Studio shell hooks
`crates/gpui-forge-runtime/src/render/gpui_kit.rs` L385, 398, 400, 412, 1194, 1205 (also `forge-studio/src/main.rs` ~L736-760) · `sfind-a0759c0d621f49fab4d888ae69368bb3`

**Root cause:** `drain_tui_outbox` runs every queued pane call through the shell's `fire_call` with no allow-list. Handler names and arguments both come from the document. **Impact:** A crafted document previewed in Studio can run Studio commands when the user interacts with it. Examples: `files_new(dir)`, `files_reveal(path)` (spawns `xdg-open`), `open_path`, `save_document`, `install_update`, `quit`. The command set has bounds, so this is not arbitrary code execution. **Fix:** Allow-list the pane-control names (`select_node`, `pane_drop_at`, `pane_key`, `pane_mouse`) in `drain_tui_outbox` and in the gpui-kit canvas preview sink. Drop all other names.

#### M3. [Runtime Stability] Unbounded YAML nesting overflows the stack in recursive `convert()`
`crates/forge-spec/src/yaml/tree.rs` L54, 66, 67, 69, 85, 258, 275, 279, 285 · `sfind-66104d600ed24bc6b758384849390b82`

**Root cause:** saphyr builds the tree iteratively with no depth cap. `convert`, `walk_merges`, `walk_anchors`, the readers, the validator and `Drop` then recurse once per level. **Impact:** A deeply nested ~100-200 KB `.forge.yaml` aborts Studio, `forge check`, the CLI build or the preview host with a stack overflow. No diagnostic appears. Importing such a document has the same effect. **Fix:** Count nesting depth with a custom event receiver and emit a `Diagnostic` above `MAX_DEPTH` (for example 256). Cap `src.len()` (for example 16 MB).

#### M4. [Runtime Stability] Alias budget counts nodes, not bytes, so aliased scalars blow up memory
`crates/forge-spec/src/yaml/tree.rs` L66, 67, 68, 69, 85 · `sfind-7741edff85ad45ddb3dbdaf50acc8b1b`

**Root cause:** saphyr's default `alias_limit` of 100,000 charges 1 per scalar, whatever its length. `convert(doc.clone())` then doubles the tree. **Impact:** A ~1.6 MB document with one 1 MB anchor and 100k aliases asks for ~100 GB of memory, and the process is OOM-killed. **Fix:** *(Same entry point as M3. Fix both in `tree::parse`.)* Cap the input size and lower `alias_limit` to a few thousand. Preferably add a byte budget for cloned alias text (for example 4× the input size). Convert by reference to remove the extra clone.

#### M5. [Runtime Stability] `parse_hex` slices on byte offsets, so non-ASCII colors panic the render
`crates/gpui-forge-runtime/src/render/gpui_kit.rs` L10557-10605, 7984, 8028 · `sfind-8e7e7ff9e68b40189cc30b2979ee2abb`

**Root cause:** The length check counts bytes, and `&hex[i..i+2]` then slices inside a multi-byte character (for example `#€abc`). **Impact:** A document color, bound state (including a drive `set`) or a highlight spec panics the default gpui-kit renderer. Render is not in `catch_unwind`, so Studio or the preview host crashes. **Fix:** Add `if !hex.is_ascii() { return None; }` or use `hex.get(i..i+2)?`. You can also reuse `forge_spec::Color::parse_hex`. *(L3 has the same pattern.)*

### LOW

#### L1. [Runtime Stability] `forge drive` client panics or hangs on malformed discovery files and replies
`crates/gpui-forge-runtime/src/drive.rs` L307, 311, 312, 323, 348, 349, 350 · `sfind-13ef866a263c4b0395940454cb699108`

**Root cause:** `targets()` calls `parse().unwrap()` on `127.0.0.1:{port}` and casts the port with `as u16`. `send()` reads the reply with an unbounded `read_line`. **Impact:** A planted file (see M1) or a hostile peer can crash the CLI client or exhaust its memory. The app itself is not affected. **Fix:** Use `u16::try_from` and build the `SocketAddr` directly. Add `.take(LIMIT)` before `read_line`.

#### L2. [Security / DoS] Unauthenticated local peers can spawn unbounded long-lived threads on the drive listener
`crates/gpui-forge-runtime/src/drive.rs` L227-231, 240, 248 · `sfind-28e5c0e580ae41aaa9c75c07026fe561`

**Root cause:** The listener spawns one thread per connection before auth. The 5 s timeout applies per read, so a slow-trickle client holds its thread for hours. **Impact:** Any local process can exhaust threads or fds in forge-studio, forge-preview or forge-cli. A failed `thread::spawn` then panics and kills the drive listener. **Fix:** Cap active connections (for example 16) with an `AtomicUsize`, or serve connections one at a time. Add a total deadline per connection.

#### L3. [Runtime Stability] guise `hsla_of` slices hex by byte offset, so multi-byte input panics
`crates/gpui-forge-runtime/src/render/guise.rs` L661, 662, 663, 666, 668 · `sfind-f12a5b60102a483482f09f64ab7048ff`

**Root cause and impact:** The pattern is the same as M5. `&h[..6]` on input such as `a€€b` crashes guise-base hosts. This base builds only with the non-default `base-guise` feature. **Fix:** Add an `is_ascii()` guard or use `h.get(..6)?` / `h.get(6..)?`.

#### L4. [Security] Drive auth token compared with non-constant-time string equality
`crates/gpui-forge-runtime/src/drive.rs` L164, 176, 257 · `sfind-cafbd89bc8da40069fcf23f661c6cfb5`

**Root cause:** The check uses a short-circuit `!=` on a 64-bit SipHash-derived token, and failed attempts have no rate limit. **Impact:** Timing recovery of the token is theoretical, and confidence is low. A recovered token gives full drive write access. **Fix:** Use a constant-time compare (`subtle`), generate a 128-bit or larger token from `getrandom`, and back off after repeated failures.

#### L5. [Runtime Stability] Iconify reads set downloads into memory without a size cap
`crates/gpui-forge-runtime/src/iconify.rs` L627, 636, 648, 667, 677 · `sfind-c369378fb572418686ce2403bd63d360`

**Root cause:** `get_body` and `get_body_tracked` call `read_to_end` or run an unbounded chunk loop. Content-Length is not enforced. **Impact:** Only a compromised CDN or a TLS-intercepting proxy can send an oversized body, and the result is OOM. These downloads call fixed HTTPS endpoints. **Fix:** Use `reader.take(MAX+1)` (~64 MiB for sets, less for metadata) and reject responses whose Content-Length is too large.

## Recommended fix order

1. **Drive hardening.** One PR for M1, L1, L2 and L4 in `drive.rs`: per-user dir check, `create_new`/`O_NOFOLLOW`, bounded reads, a connection cap, a constant-time compare and a 128-bit token.
2. **YAML parse limits, one PR for M3 and M4 in `tree::parse`:** depth counter, size cap, alias byte budget.
3. **Hook allow-list for M2:** in `drain_tui_outbox` and the Studio canvas preview sink.
4. **Hex guards for M5 and L3:** one-line `is_ascii()` checks.
5. **Iconify body cap for L5.**

## Validation

Runtime validation did not run for this scan. All findings have `validation_result: null`. Each impact statement comes from static analysis, and the assumptions it depends on appear in that finding.

------------------------

# gpui-forge-runtime base renderers: safety and lifecycle audit

Scan `scan-9da7cdc249054ef19dffcff2cf5760cf` on `skamansam/gpui-forge`, crate `crates/gpui-forge-runtime`.

## Executive summary

The scan audited the six base renderers (gpui-kit, guise, Bezel, adabraka-ui, ratatui, iced) for panics, render loops, unbounded casts and subscription or cache lifecycle bugs.

- **9 open findings:** 2 high, 5 medium, 2 low. No critical findings.
- **Two high findings.** The Bezel `Input` renders in an endless notify→render loop. The gpui-kit `forge.Vars` panel panics on ordinary user input in Forge Studio.
- **One systemic pattern.** Each base clears its widget caches and subscriptions in its own way, and none does it fully. Five findings (guise, gpui-kit ×3, Bezel) come from this one root cause. A shared "reset widget caches and subscriptions" helper, called from `set_document` and `set_state`, fixes all five.
- **No findings** in the adabraka-ui, ratatui or iced bases.
- Runtime validation did not run. All impact statements come from code analysis. Each finding note records a manual check of the cited lines.

## Breakdown

| Severity | Count |
|---|---|
| Critical | 0 |
| High | 2 |
| Medium | 5 |
| Low | 2 |

| Category | Count | Findings |
|---|---|---|
| renderer-subscription-lifecycle | 4 | guise, gpui-kit, Bezel, iconify |
| subscription-cache-desync | 1 | gpui-kit |
| subscription-leak | 1 | gpui-kit |
| renderer-rerender-loop | 1 | Bezel |
| renderer-unwrap-expect | 1 | gpui-kit |
| renderer-numeric-cast | 1 | guise |

| Base | High | Medium | Low | Native / WASM |
|---|---|---|---|---|
| gpui-kit (default) | 1 | 2 | 1 (+1 iconify) | Native (Studio, preview). WASM through `forge-web-canvas` for the cache findings |
| guise (`base-guise`) | 0 | 2 | 0 | Native (forge-preview `main_guise`) |
| Bezel (`base-bezel`) | 1 | 1 | 0 | Native (forge-preview `main_bezel`) |
| adabraka-ui | 0 | 0 | 0 | — |
| ratatui | 0 | 0 | 0 | — |
| iced | 0 | 0 | 0 | — |

## High findings

### H1. Bezel `Input` subscribes and calls `set_content` on every render (infinite render loop)

- **Finding:** `sfind-574cd21cee6542c193a89eb57f23534f` (renderer-rerender-loop)
- **Location:** `crates/gpui-forge-runtime/src/render/bezel.rs` lines 753–774, 373–379
- **Applies to:** native, Bezel base (forge-preview `main_bezel`).

The `Input` arm caches the `TextField` per key. But on every render it pushes a new `cx.subscribe` and calls `field.set_content(text)` when the bound value is not empty. `set_content` emits `FieldEvent::Changed`. Each subscription calls `update_state`. `write` always calls `cx.notify()`, which schedules another render. Any document with `Input value: $path` and a non-empty value enters this loop on first paint. The result is a CPU spin and a `subscriptions` Vec that grows each frame, so per-event work grows too. Typing and undo also break, because `set_content` resets history and the cursor each frame.

**Fix:** Subscribe and seed the content only when the field is first inserted (inside `or_insert_with`). Optionally seed only when `field.content() != text`, and skip `notify` in `write` when the value did not change. This is in the same arm as M3 below.

### H2. `forge.Vars` panel unwraps `parse_path` on user-typed and state-derived paths (Studio panic)

- **Finding:** `sfind-883aee98ea2f4553a6385b9fc839d1b4` (renderer-unwrap-expect)
- **Location:** `crates/gpui-forge-runtime/src/render/gpui_kit.rs` lines 1690, 1713, 1743, 1793, 1838, 1871, 1887–1888, 2018
- **Applies to:** native, Forge Studio shell (`studio.forge.yaml` line 1059), gpui-kit base.

The Vars editor calls `parse_path(..).unwrap()` on the "new var" text and on every key flattened from live preview state. `parse_path` rejects segments that do not match `[A-Za-z_][A-Za-z0-9_-]*`. A typo such as `first name` or `2fa` in the add box crashes Studio. A JSON value with such a key makes the Vars tab panic on every frame until the state is reset. GPUI does not catch these panics.

**Fix:** Parse each row path once with `let Ok(p) = parse_path(&path) else { skip or show read-only; continue }`. In the add handler, show the parse error and do not unwrap.

## Systemic root cause: cache and subscription invalidation per base

One fix pattern covers these five findings. Add a per-`ForgeView` `reset_widget_caches()` that clears every keyed entity cache together with its subscriptions. Call it from both `set_document` and `set_state`. Better still, store each `Subscription` with its entity (`(Entity, Subscription)` or `HashMap<String, Subscription>`), so that removing an entry always drops its subscription.

| ID | Sev | Base | Location | Problem | Fix |
|---|---|---|---|---|---|
| M1 `sfind-1fdf1af841384e72845472c7a99251ad` | Medium | guise | `render/guise.rs` 149–150, 180–189, 1098–1120, 2959–2972, 3909 | `set_document`/`set_state` clear neither `views` nor `subscriptions`. After hot reload, stateful widgets keep old props, handlers and bind paths, and can render the old widget type. Old subscriptions write to old paths. | Clear `views`, `subscriptions` (and doc-scoped `previews`) in both calls. Salt keys with element name and bind path. |
| M2 `sfind-dbd2b08978b3458987224ef44c93555b` | Medium | gpui-kit | `render/gpui_kit.rs` 906–1019, 6037–6076, 8108–8118 | `set_document` keeps keyed caches. Subscriptions captured an old `node.clone()`, so edited `on:` handlers and `token:` do not take effect. Maps grow over a Studio session. Also applies to WASM web canvas reloads. | Factor the `set_state` clears into `reset_widget_caches()` and call it from `set_document`. |
| M3 `sfind-f74d8cd15f254d6aa59b1aeb7a0f784c` | Medium | Bezel | `render/bezel.rs` 161–184 | `set_document`/`set_state` clear neither `inputs` nor `subscriptions`. `reset_inputs` is a no-op. Reloaded inputs write to stale paths. | Clear both in both calls. Implement `reset_inputs`. |
| M4 `sfind-feb77dc8653e4b3b9ac7f0daff2bb296` | Medium | gpui-kit | `render/gpui_kit.rs` 997–1019, 8133–8162, 8343–8347 | `set_state` drops all subscriptions but keeps `theme_select` and `resizables`. After the first `set_state`, ThemeSwitcher stops changing the theme and Resizable stops notifying the view. Affects Studio and the WASM web canvas (`forge-web-canvas/src/gpui_kit_impl.rs` 111, 201), which calls `set_state` on each state feed. | Also clear `resizables` and set `theme_select = None`, or pair subscriptions with entities. |
| L1 `sfind-102893377b1b4cebbf560a59ae68d2ee` | Low | gpui-kit | `render/gpui_kit.rs` 1031–1035 | `reset_inputs` removes entities but not their subscriptions. One dead subscription builds up per Studio structural edit. Slow leak, no functional break. | Key subscriptions by cache key so that removal drops them. |

## Other medium and low findings

### M5. guise unclamped `PinInput.length` / `Rating.count` casts

- **Finding:** `sfind-5559a2d34c9748cb9cc589f8941b8231` (renderer-numeric-cast)
- **Location:** `crates/gpui-forge-runtime/src/render/guise.rs` lines 482, 1631, 2186–2188
- **Applies to:** native, guise base.

`num()` returns a raw f64 from a literal or bound state, and the base casts it to `usize` with only `.max(1)`. `length: 1e10` makes `Vec::resize` abort on OOM. A large `count` builds one div per star each frame and hangs the host. Bound state can trigger both.

**Fix:** Clamp before the cast, for example with a shared `num_usize(node, name, fallback, max)` helper.

### L2. iconify stale-set refresh leaks the download-progress entry

- **Finding:** `sfind-de2652ef840d47f1903b52d6ae0935cb` (renderer-subscription-lifecycle)
- **Location:** `crates/gpui-forge-runtime/src/iconify.rs` lines 642, 661, 674, 813–824
- **Applies to:** gpui-kit icon browser. The scan checked the native path only.

The stale-version refresh in `ensure_set` calls `fetch_set_blocking` directly and never removes the progress entry. The icon browser then shows "Downloading" until restart. This happens once per session for each changed cached set.

**Fix:** Remove the progress entry after the download, or route the refresh through `queue_fetch`.

## Validation

Runtime validation did not run for this scan. No finding has a validation result. The aggregation phase found and dismissed 6 duplicates.


-------------------------

# gpui-forge runtime & adapters — Security and Stability Audit

**Repo:** skamansam/gpui-forge · **Scan:** scan-84d4aaaf9e264a148750fcddb5baf82a · **Profile:** gpui-forge-runtime use: adapters security & stability audit

## Executive summary

The scan covered `gpui-forge-runtime` and its render bases (gpui-kit, bezel, iced, ratatui) plus the `forge-lib-*` adapters (ely, zorite, base, video, hig). The objective was to find security and stability defects in how adapters consume `.forge.yaml` documents.

The headline result is that **an untrusted `.forge.yaml` is treated as trusted code**. Two root causes explain 11 of the 18 findings:

1. **No unmount/eviction hook (5 findings, stability).** Render keys are positional and neither `ForgeView` nor the `ForgeLibrary` trait has an end-of-frame or retain hook. Because of this, every per-key entity cache only grows. One runtime fix (seen-key sweep + `ForgeLibrary::end_frame`/`retain_keys`) resolves all five. Ely ptys keep running and GStreamer videos keep playing after their node leaves the tree.
2. **No contained path resolver (7 findings, security).** `ForgeView::resolve_path` (`gpui_kit.rs:5358`, duplicated in `guise.rs:303`) passes absolute paths through and allows `../` escapes. Callers then read the file with no `is_file`/size check. One `resolve_contained()` helper resolves all seven. Any document can show arbitrary local files and hang/OOM the host via `/dev/zero` or a FIFO.

The most severe single issues are **`ely.Terminal` spawning arbitrary programs on first render** and **`video.Player` passing any URL scheme (with launch-string injection) into GStreamer**.

Runtime validation did not run. All impacts below come from static analysis.

## Totals

**18 open findings** — Critical 0 · High 4 · Medium 10 · Low 4

| Severity | Security | Stability | Total |
|---|---|---|---|
| High | 2 | 2 | 4 |
| Medium | 6 | 4 | 10 |
| Low | 2 | 2 | 4 |
| **Total** | **10** | **8** | **18** |

| Category | Count | Class |
|---|---|---|
| adapter-doc-path-loading / doc-path-traversal / uncontained-doc-path / adapter-fs-read | 6 | Security |
| adapter-keyed-cache-leak / keyed-cache-leak | 5 | Stability |
| unrestricted-url-scheme | 2 | Security |
| untrusted-doc-process-spawn | 1 | Security |
| unbounded-render-payload | 1 | Security (DoS) |
| subscription-accumulation | 1 | Stability |
| unbounded-network-read | 1 | Stability |
| task-lifecycle-leak | 1 | Stability |

## High severity

### [Security] H1 — `ely.Terminal` spawns any program named by the document
- **Crate/adapter:** `forge-lib-ely` · `crates/forge-lib-ely/src/lib.rs` lines 207, 231, 709–721, 3776 · `sfind-4ea36378d2b64a4682197f2c7d4bd607`
- **Problem/impact:** `Ely::render "Terminal"` → `launch_of(node)` reads the `command`/`cwd` props (or the login shell) → `Terminal::spawn` runs it on first render. No allowlist, opt-in, or confirmation exists. Studio (`main.rs:408`) and forge-preview (`main_gpui_kit.rs:77`) register `Ely::new()` for user documents. Opening or previewing a third-party `.forge.yaml` therefore runs code as the user.
- **Fix:** Gate pty spawning behind a host capability, e.g. `Ely::with_terminal_spawn(policy)` or a project trust flag (`[trust] terminal = true`). When the gate is off, render a placeholder. Enable the capability only for Studio's own shell YAML. Optionally ask for confirmation once per project.

### [Security] H2 — `video.Player` sends any URL/path into a GStreamer `playbin` launch string
- **Crate/adapter:** `forge-lib-video` · `crates/forge-lib-video/src/lib.rs` lines 44–46, 51, 57 · `sfind-d5499bc5308b4546b49d5719433794d4`
- **Problem/impact:** `src` is any parseable `Url` or an uncontained `resolve_path` result. It is formatted into `gst::parse::launch("playbin uri=\"{uri}\" ...")`. The result is render-time SSRF (`http://169.254.169.254`, `rtsp://`, `smb://`), reads of any local media, and possible property/element injection through `"` in opaque-path URLs (inferred, not executed). The `.expect()` in `Video`'s Drop can also panic the host.
- **Fix:** Allow only `http`/`https` and contained `file` paths, and reject URLs that contain `"`. Build the pipeline with `ElementFactory::make("playbin").property("uri", …)` in the vendored crate. Replace the Drop `expect` with logging.

### [Stability] H3 — Per-key entity caches are never evicted (root cause, 5 findings)
- **Primary:** `crates/gpui-forge-runtime/src/render/gpui_kit.rs` lines 602–616, 906, 1501, 6239, 6584–6635 · `sfind-a7559688c28c4d7ea03c5af217fcd4eb`
- **Problem/impact:** `previews`, `preview_srcs`, `preview_bounds`, `comboboxes`, `carousels`, `commands`, `questionnaires`, `diffs` and `tabs` are filled via `entry().or_insert_with`. They are never pruned, including in `set_document`. Keys are positional (`{key}/{i}`), so every sibling edit in Studio creates new entries. A stale entry can also come back under a reused key. Each leaked preview is a full nested `ForgeView`.
- **Grouped members (Medium, same fix):**

| Finding | Location | Extra impact |
|---|---|---|
| `sfind-de6993e9aff841a5b6119dfcd84fafbc` | `forge-lib-ely/src/lib.rs` 116–136, 214, 265–267 | Orphaned ptys and child shells keep running, and detached subscriptions keep firing |
| `sfind-e82ab81caac6479b956eb9c136184f05` | `forge-lib-video/src/lib.rs` 32, 47, 51 | Unmounted GStreamer players keep playing |
| `sfind-b4c0db08f4f84dfaa861c3ad16dec0a8` | `forge-lib-zorite/src/lib.rs` 45, 88–102, 282, 334–338 | PDF textures, whiteboards and math editors leak |
| `sfind-d95d428c2db04c06833e77c09f24791b` | `forge-lib-hig/src/lib.rs` 66, 68, 930–988 | Thread-local VIEWS/INPUTS serve stale node content |

- **Fix:** Add a frame-generation sweep in the runtime: a shared `KeyedCache<T>` with seen-key tracking, plus a `ForgeLibrary::end_frame(&seen_keys)`/`retain_keys` hook. Call it after each render pass and on `set_document`, then adopt it in every adapter. Call `release()` on dropped PDF viewers. HIG caches should move into the `Hig` struct. The guise/bezel caches and other `forge-lib-*` adapters likely share this pattern but were not scanned.

### [Stability] H4 — bezel `Input` subscribes to its TextField on every render
- **Crate/base:** `gpui-forge-runtime` (bezel) · `crates/gpui-forge-runtime/src/render/bezel.rs` lines 754–773 · `sfind-53e1bb86baf5488a9ec0ad9cab74f9b9`
- **Problem/impact:** `cx.subscribe(&field)` sits outside the `or_insert_with` guard. Every render therefore pushes a new subscription into `self.subscriptions`, which nothing ever clears. One keystroke then runs `update_state` N times (N = renders so far). Memory and CPU per keystroke grow linearly.
- **Fix:** Subscribe only when the entity is created. Store `(Entity<TextField>, Subscription)` together, seed content only on creation, and clear both maps on a new document.

## Medium severity

### [Security] Uncontained document path loading (root cause, 6 findings)
Primary: `sfind-4632f11a0b5046f48109e477f4cf81d3` — `forge.Preview doc:` in `gpui_kit.rs` lines 5358, 6611–6612 does a synchronous, unbounded `read_to_string` on the UI thread. With `/dev/zero` this leads to OOM, and with a FIFO it hangs.

| Finding | Sev | Location | Note |
|---|---|---|---|
| `sfind-b7fcff78ed5944ecacbe5f34cf3f6852` pdf.Viewer | Medium | `forge-lib-zorite/src/lib.rs` 84, 129–136 | Absolute paths and `../` |
| `sfind-b2a18eabc12e4ff4af12939bb7a575b2` iced Image/Svg | Medium | `render/iced.rs` 916–957 | Re-reads the file on every `view()` |
| `sfind-f59442154e3149318b392215baa541d4` ratatui Image | Medium | `render/ratatui.rs` 2980–2997 | Re-decodes the image every frame |
| `sfind-4474b58eea724372a18e5fb8c8413a1d` Ely Image/UserChip/Lightbox | Low | `forge-lib-ely/src/lib.rs` 1288, 3672, 4666–4667 | Bypasses `resolve_path` |
| `sfind-fb446b924b6e4ba19a37a69b011d0b54` base Avatar | Low | `forge-lib-base/src/lib.rs` 564–565 | — |

**Fix:** Add `ForgeView::resolve_contained(src) -> Option<PathBuf>`. It rejects absolute paths unless the host opts in. It then canonicalizes, requires a `base_dir`/project-root prefix, and requires a regular file under a size cap (e.g. 4 MiB, or read via `take`). Use it from every document-driven loader, including iced/ratatui and the video `file` branch. Cache decoded images per (key, src, mtime).

### [Security] `sfind-f4535c4cf7c34b26bf7d9d5c58f7b17f` — Ely ExternalLink opens any URL scheme
`forge-lib-ely/src/lib.rs` 4339–4344. Fix: allow only `http`/`https`/`mailto`. For any other scheme, render plain text and push a view error.

### [Security/DoS] `sfind-80a5b738b10c4a7b95ff9942f74fed36` — math.Tex rasterizes on every render with an unbounded size
`forge-lib-zorite/src/lib.rs` 318–329. Fix: clamp `size` (e.g. 4–256), cap the `src` length, and enforce a pixel budget. Cache the output by (src, size, scale, color).

### [Stability] Keyed-cache members
The Ely, video, zorite and HIG cache leaks are covered under H3.

## Low severity

| Finding | Class | Location | Fix |
|---|---|---|---|
| `sfind-cb36ac1faba843e7a9209899b0ec1723` Iconify responses read with no size cap | Stability | `gpui-forge-runtime/src/iconify.rs` 624–640, 664–678 | `.take(MAX_BYTES)` (e.g. 64 MiB), and reject an oversized Content-Length |
| `sfind-888c74f87d034ab0b4cc6225015bf561` Stale-set refresh leaves a permanent progress entry | Stability | `iconify.rs` 656–659, 822–827 | Remove the entry on success and on error (drop guard), or route through `queue_fetch` |
| `sfind-4474b58eea724372a18e5fb8c8413a1d`, `sfind-fb446b924b6e4ba19a37a69b011d0b54` | Security | see path group | `resolve_contained` |

## Validation

Runtime validation did not run for this scan. Every finding is unvalidated static analysis (`validation_result: null`). Confidence is as reported per finding.


-------------------------
