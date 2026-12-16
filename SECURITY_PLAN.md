# Security remediation plan

This plan turns the findings in `SECURITY_REPORT.md` into a checklist. The report
covers three of the four planned scans. The Day 4 scan of the builder crates is
still open.

| Scan | Scope | High | Medium | Low |
|---|---|---|---|---|
| 1 | `forge-spec`, core runtime | 0 | 5 | 5 |
| 2 | Six base renderers | 2 | 5 | 2 |
| 3 | `use:` adapters | 4 | 10 | 4 |
| 4 | Builder crates | pending | pending | pending |

Three findings repeat across scans. The workstreams below fix each finding once.
Do the workstreams in this order. Each workstream is one pull request.

## W0. Local pre-checks

The report lists free checks that catch issues without a scan. Run them first.

- [ ] Run `cargo xtask components --check`.
- [ ] Run `cargo test --workspace`.
- [ ] Run `cargo clippy --workspace --all-targets`.
- [ ] Run `cargo audit` for known CVEs in the video, PDF and fork crates.

## W1. Gate the adapters that run document content

Findings: scan 3 H1 (`sfind-4ea3`), scan 3 H2 (`sfind-d549`), scan 3 medium
`sfind-f453` (Ely `ExternalLink`).

A document can make `ely.Terminal` run any program on first render. A document
can send any URL scheme into a GStreamer launch string. This is the worst
exposure in the report.

- [x] Add a spawn policy to `forge-lib-ely`. Done as `ForgeView::set_trusted` — previews and dialogs never inherit it.
- [x] Render a placeholder for `ely.Terminal` when the policy is off.
- [x] Enable the policy only for Studio's own shell YAML.
- [x] Allow only `http`, `https` and contained `file` paths in `video.Player` `src`.
- [x] Reject `video.Player` URLs that contain `"`.
- [x] Build the pipeline with `ElementFactory::make("playbin")` and `.property("uri", …)`. Do not use `parse::launch`.
- [x] Replace the `.expect()` in `Video`'s `Drop` with logging.
- [x] Allow only `http`, `https` and `mailto` in Ely `ExternalLink`. Render plain text for other schemes.

Files: `crates/forge-lib-ely/src/lib.rs`, `crates/forge-lib-video/src/lib.rs`.

## W2. Allow-list the TUI pane hook names

Finding: scan 1 M2 (`sfind-a075`).

`drain_tui_outbox` passes every document handler name to Studio's `fire_call`.
A crafted document can run Studio commands when the user clicks the preview.

- [x] Allow only `select_node`, `pane_drop_at`, `pane_key` and `pane_mouse` in `drain_tui_outbox`.
- [x] Apply the same allow-list in the gpui-kit canvas preview sink. Trusted previews (welcome, starters, generated docs) keep full access.
- [x] Drop every other name.

Files: `crates/gpui-forge-runtime/src/render/gpui_kit.rs`, `forge-studio/src/main.rs`.

## W3. Contain document paths

Finding: scan 3 medium group (`sfind-4632` plus five members).

`ForgeView::resolve_path` passes absolute paths through and allows `../`
escapes. Every document-driven loader then reads the file with no type or size
check. One helper fixes all six findings.

- [x] Add `ForgeView::resolve_contained(src) -> Option<PathBuf>` in `gpui_kit.rs`, `guise.rs`, `iced.rs` and `ratatui.rs`.
- [x] Reject absolute paths unless the host opts in. The opt-in is `set_trusted`.
- [x] Canonicalize the path. Require a `base_dir` or project-root prefix.
- [x] Require a regular file under a size cap, for example 4 MiB, or read through `take`.
- [x] Route every document-driven loader through it: `forge.Preview doc:`, `pdf.Viewer`, iced `Image`/`Svg`, ratatui `Image`, Ely `Image`/`UserChip`/`Lightbox`, base `Avatar`, the video `file` branch.
- [x] Cache decoded images per `(key, src, mtime)` in iced and ratatui.

## W4. Harden the drive protocol

Findings: scan 1 M1, L1, L2, L4.

The `FORGE_DRIVE` socket trusts the shared `/tmp/forge-drive` dir, compares the
token in non-constant time and caps nothing. One pass fixes all four findings.

- [x] Check that `drive_dir()` is a real directory owned by the uid with mode `0700`. Fall back to `forge-drive-<uid>` otherwise. The crate forbids `unsafe`, so ownership uses a probe file's uid, not `getuid`.
- [x] Open the discovery file with `create_new` plus `O_NOFOLLOW`.
- [x] Skip discovery files the uid does not own in `targets()`. Files compare against the verified dir's uid.
- [x] Replace `parse().unwrap()` and the `as u16` cast with `u16::try_from` and a direct `SocketAddr`.
- [x] Add `.take(LIMIT)` before `read_line` on client replies.
- [x] Cap active listener connections, for example 16, with an `AtomicUsize`. Add a total deadline per connection. Read and write timeouts bound every phase.
- [x] Compare the token with `subtle`. Make the token 128 bits or larger from `getrandom`. Back off after repeated failures.

File: `crates/gpui-forge-runtime/src/drive.rs`.

## W5. Bound the YAML parser

Findings: scan 1 M3, M4.

`tree::parse` has no depth, size or alias-byte budget. A small crafted document
can overflow the stack or exhaust memory.

- [x] Cap `src.len()`, for example 16 MB, in `tree::parse`.
- [x] Count nesting depth with a custom event receiver. Emit a `Diagnostic` above `MAX_DEPTH`, for example 256. `convert_at` enforces it again — aliases splice deeper than events show.
- [x] Lower `alias_limit` to a few thousand. `studio.forge.yaml` needs over 6k, so the cap is 16_384 — still 6× under saphyr's 100_000 default.
- [x] Add a byte budget for cloned alias text, for example 4× the input size.
- [x] Convert by reference to remove the extra `doc.clone()`.

File: `crates/forge-spec/src/yaml/tree.rs`.

## W6. Cap iconify downloads

Findings: scan 1 L5 (`sfind-c369`, same as scan 3 `sfind-cb36`), scan 2 L2
(`sfind-de26`, same as scan 3 `sfind-888c`).

- [x] Read response bodies through `reader.take(MAX + 1)`, about 64 MiB for sets, less for metadata. `get_body_capped` carries the cap — 64 MiB sets, 16 MiB metadata.
- [x] Reject responses with an oversized `Content-Length`.
- [x] Remove the download-progress entry after the stale-set refresh, on success and on error. A `ProgressGuard` inside `get_body_tracked` owns the entry for every caller.

File: `crates/gpui-forge-runtime/src/iconify.rs`.

## W7. Guard panics and unbounded values

Findings: scan 1 M5 and L3, scan 2 H2 (`sfind-883a`), scan 2 M5 (`sfind-5559`),
scan 3 medium `sfind-80a5` (`math.Tex`).

- [x] Add `if !hex.is_ascii() { return None; }` or use `hex.get(i..i+2)?` in the gpui-kit `parse_hex`. You can reuse `forge_spec::Color::parse_hex`.
- [x] Apply the same guard in guise `hsla_of`.
- [x] Parse each Vars row path once with `let Ok(p) = parse_path(&path) else { continue }`. Skip the row or make it read-only.
- [x] In the Vars add handler, show the parse error. Do not `unwrap`.
- [x] Add a shared `num_usize(node, name, fallback, max)` helper. Clamp `PinInput.length` and `Rating.count` before the `usize` cast in guise.
- [x] Clamp `math.Tex` `size` to a range such as 4–256. Cap the `src` length. Enforce a pixel budget. Cache the output by `(src, size, scale, color)`.

Files: `render/gpui_kit.rs`, `render/guise.rs`, `crates/forge-lib-zorite/src/lib.rs`.

## W8. Fix widget cache and subscription lifecycle

Findings: scan 2 M1–M4 and L1, scan 2 H1 (`sfind-574c`, same code site as scan
3 H4 `sfind-53e1`), scan 3 H3 (`sfind-a755` plus four members).

This is the largest workstream. Each base clears its caches in its own way, and
no base does it fully. Two shared mechanisms cover all findings.

- [x] Add a per-`ForgeView` `reset_widget_caches()` that clears every keyed entity cache with its subscriptions. Call it from `set_document` and `set_state`.
- [x] Store each `Subscription` with its entity, so removal drops the subscription.
- [x] Add a `KeyedCache<T>` with seen-key tracking and a `ForgeLibrary::end_frame`/`retain_keys` hook. Call it after each render pass and on `set_document`.
- [x] Adopt the sweep in every `forge-lib-*` adapter.
- [x] In guise, clear `views`, `subscriptions` and doc-scoped `previews` in `set_document` and `set_state`. Salt keys with element name and bind path.
- [x] In gpui-kit, also clear `resizables` and set `theme_select = None` on `set_state`. Key `reset_inputs` subscriptions by cache key.
- [x] In bezel, clear `inputs` and `subscriptions` in both calls. Implement `reset_inputs`.
- [x] In bezel `Input`, subscribe and seed content only inside `or_insert_with`. Seed only when `field.content() != text`. Skip `notify` in `write` when the value did not change.
- [x] In ely, stop orphaned ptys and child shells when their node leaves the tree.
- [x] In video, stop GStreamer players when their node leaves the tree.
- [x] In zorite, call `release()` on dropped PDF viewers.
- [x] In hig, move the thread-local `VIEWS`/`INPUTS` caches into the `Hig` struct.

Files: `crates/gpui-forge-runtime/src/render/{gpui_kit,guise,bezel}.rs`, the
`crates/forge-lib-*` crates, `forge-web-canvas/src/gpui_kit_impl.rs`.

## W9. Run the pending Day 4 scan

The report does not include the Day 4 scan. Run it before you close this plan.

- [ ] Run the Day 4 `/scan` prompt on `forge-studio`, `forge-preview`, `forge-term`, `forge-compiler` and `forge-cli`.
- [ ] Append the scan output to `SECURITY_REPORT.md`.
- [ ] Add new workstreams to this plan for any new findings.

## Verification

- `cargo check -p gpui-forge-runtime` after each workstream.
- `cargo test --workspace` before each pull request.
- Build the non-default bases alone. The gate runs `base-guise` and `base-bezel` feature checks.
- `cargo xtask ste` after you edit this plan or the report.
