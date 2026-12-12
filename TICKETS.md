# Tickets

Planned work — not bugs, not in progress.

## AI-driven UI automation (#191)

Let AI agents drive Forge Studio: inspect the UI, click, type, read state,
take screenshots. So an agent can walk the app, exercise features, and
report/reproduce bugs without a human at the keyboard.

**Shipped.** `FORGE_DRIVE=1` (or `ro`) binds a loopback socket and writes
a token-scoped discovery file. `forge drive` sends `tree`, `query`,
`set`, `key`, `fire`, `call`, `open-window`, `screenshot` and `quit`.
Studio, both preview hosts and the generated app templates answer it.
The ratatui screenshot is a text capture. The gpui-kit side reports that
live windows cannot be captured through gpui.

**Approach — debug socket + CLI front-end (recommended).** Studio exposes a
localhost control surface (UNIX socket or loopback HTTP) with a small
automation API:

- `screenshot` → PNG of the current window
- `tree` → serialized element/node dump (the Forge document tree + resolved
  state is already inspectable — `studio.*` state, diagnostics)
- `click` / `type` / `key` → synthetic input at an element id or coordinates
- `query <path>` → read any `studio.*`/`editor.*` state key
- `eval` / `do` → fire a forge event handler (`select`, `change`, …)

A `forge drive <cmd>` subcommand becomes the thin client — any agent (or
shell script, or test harness) drives the app with plain commands:

```sh
forge studio examples/demos/iconify-demo.forge.yaml &   # launch
forge drive screenshot /tmp/shot.png
forge drive click "Tab: Icons"
forge drive query studio.iconset
```

Why this first: no external protocol deps, testable headlessly in CI, and
an MCP server can wrap the same socket later if we want it. MCP is just a
thin protocol shim over the same primitives, not a design commitment now.

**Not now**: embedding an LLM inside studio (model/key management, heavy),
or shipping a raw MCP server directly (extra dep tree, auth surface).

**Open questions**

- Element addressing: `id:` works, and `0.2.1` positional paths cover the
  unnamed case. Stable "automation id"s are still open if docs prove
  unstable across edits.
- Synthetic input path: drive goes through the Forge event layer
  (`fire`, `key`, `call`), not injected window events. Pixel-level
  clicking stays open — `tree` bounds give the coordinates for OS-level
  injection if it ever becomes necessary.
- Security: loopback-only plus an opt-in env var plus a 0600 token —
  shipped. Read-only mode via `FORGE_DRIVE=ro` — shipped.
- Scope: the doc-level layer shipped, uniform across every app that
  wires `drive::listen`. Studio-chrome commands remain unscoped.

## acpilot TUI and desktop on Forge (#175 — closed)

Evaluate Forge as the builder for acpilot's terminal and desktop clients.
Closed: every mechanism shipped. acpilot's adoption is its own P17 work —
Forge stays independent and files new issues only for real gaps it finds.
acpilot ships a hand-written ratatui TUI and a hand-written gpui app. Both
must show the same panes, the same keys and the same theme. The design is
acpilot/skamansam#431, the client side is acpilot/skamansam#332, and the
parent issue is gpui-forge#175. The web client stays out of scope — it is
Svelte and CodeMirror, and Forge builds native clients.

Forge is the builder only. The daemon, the transport, the sessions and the
files stay in acpilot. The rule for every item: Forge owns mechanisms
(windows, keys, marks, tokens, batching). acpilot owns semantics (vim, ACP
rows, etags, sessions, diffs). Domain elements ship as `ForgeLibrary`
plugins under `use:`, not in a base catalog.

**The surface to reproduce.** File tree, editor, transcript, composer,
terminal attach, source control with hunk actions, stats bar, command
palette, session tree, permission prompt and status line. The TUI adds vim
modes and a keymap that the person edits.

**Tags.** `[forge]` = work inside this repo. `[acpilot]` = work in acpilot,
usually a `ForgeLibrary` or a host binding over an existing mechanism. The
`[acpilot]` items moved to the acpilot tracker under P17. This file keeps
them as context for the Forge-side parent #175.

- [x] **[forge] #176 Window per profile.** The runtime opens no window from
  a document, and acpilot forwards several launches. A `windows:` key
  declares them, and each window gets its own state root. acpilot chooses
  the profiles and the timing.
- [x] **[forge] #177 Keymap with modes.** The TUI is modal, and Forge binds
  per element. A document cannot bind one key to two actions by mode. Needs
  a `keymap:` block and a resolution order. The keymap contents live in the
  acpilot document.
- [x] **[forge] #178 ratatui code editor.** That base has `Input` and
  `Terminal`, no editor. Needs a cursor, a selection, scroll and the same
  `change` event as the gpui-kit `Editor`, from the same props. Vim
  emulation stays in the document's `keymap:`, not the element.
- [x] **[forge] #179 Git gutter.** The gpui-kit `Editor` draws diagnostic
  squiggles, not added, changed and removed marks. Needs a `marks:` input
  and marks that do not move the text. acpilot computes the diff.
- [x] **[forge] #180 Save token.** A save must carry the `etag` that the
  read returned, and the `change` event carries text only. Needs a `token:`
  prop that returns unchanged in every event, plus a host error channel to
  the document. The etag protocol itself is acpilot's.
- [ ] **[acpilot → acpilot#435] Transcript element.** Moved to the acpilot
  tracker. One ACP turn streams deltas, tool calls, diffs and approvals
  into a list of thousands of rows. The element ships as a `ForgeLibrary`
  under `use: acpilot`. Forge side is done: `List`/`VirtualList`
  virtualizes row templates and `update_state_batch` folds bursts.
- [ ] **[acpilot → acpilot#436] Terminal attach.** Moved to the acpilot
  tracker. `forge-term` is transport-free on purpose — bytes in, cell grid
  out. Socket attach, resize, a resume cursor and reattach are the acpilot
  transport's job. Forge side is done: `feed_term_frame` takes external
  byte frames and `Terminal.text` is bindable.
- [x] **[forge] #183 Dock panel registry.** `Dock` has no catalog entry and
  the reference says it needs a registry. The desktop app declares about 12
  panes and a profile chooses which ones show.
- [x] **[forge] #184 Batched state updates.** `set_state` and
  `update_state` notify once per call, and GPUI already coalesces repaints
  per frame. The real cost is rebuild churn on a token stream. A batch
  scope that renders once is cheap and generic.
- [x] **[forge] #185 Headless document tests.** acpilot gates UI work with
  nextest. Needs a harness that sends keys and reads the tree without a
  window. The harness is Forge's. The suites are acpilot's.
- [x] **[forge] #186 Menus and shortcuts from the document.** acpilot
  declares native menus and per-context keys. Forge leaves both to the host
  app, so they drift.
- [ ] **[acpilot → acpilot#437] Theme token bridge live path.** Moved to
  the acpilot tracker. The token layer and the per-library bridges shipped
  here. The live path from acpilot's theme cascade to a save on every
  client is acpilot's work.

**Done when** one document renders the TUI's panes, keys and theme, and the
desktop app opens one window per profile from that same document.
