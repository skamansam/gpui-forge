# Tickets

Planned work — not bugs, not in progress.

## AI-driven UI automation

Let AI agents drive Forge Studio: inspect the UI, click, type, read state,
take screenshots. So an agent can walk the app, exercise features, and
report/reproduce bugs without a human at the keyboard.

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

- Element addressing: node `id`/`key` stability across renders. Inspector
  paths may be enough — or expose a stable "automation id".
- Synthetic input path: does gpui-pre let us inject window events? Or do we
  drive at the Forge event layer (`fire`) and leave pixel-level clicking to
  coordinate queries?
- Security: bind localhost-only, opt-in flag (`--drive` or environment variable), read-only
  mode vs. full input.
- Scope: drive Forge documents (uniform for ALL forge apps) vs. studio
  chrome specifically. The doc-level layer generalizes to every app built
  on gpui-forge-runtime.

## Terminal component: forge-term + forge-term-pty

Ship a real embedded terminal so apps don't rebuild one. Full spec:
`docs/notes/forge-terminal.md`.

**Landed.** `forge-term` has `snapshot.rs` (`GridSnapshot`, `ModeFlags`,
`TerminalModel`) and `input.rs` (key/mouse/paste encoding). New crate
`forge-term-pty` has `Session`/`SessionBuilder`: `alacritty_terminal::tty`
spawn, `EventLoop` on its own I/O thread, a drain thread with Zed-style
4 ms event batching, and the write path (`write`, `send_text`, `send_key`,
`resize` → TIOCSWINSZ, `kill`, `exit_status`).

Introspection lives on `Session`: `screen_text`, `scrollback_text`,
`snapshot`, `modes`, `title`, `cwd`, `foreground_process`,
`history_lines`, `wait_idle`, `subscribe`. `wait_idle` is the agent
primitive — write, wait for quiet, read the screen. `TermHost` in
`forge-term::view` adds focus, input, drag selection (auto-copy), wheel
scrollback and mouse-report forwarding over any `TerminalModel`.

**Still open**

- OSC 7/133 command records need a vendored alacritty patch — stock 0.26
  doesn't expose them.
- IME composition. The view needs a real `InputHandler` for CJK input.
- `SHLVL` can't be stripped on stock alacritty (its `Options` has no
  `env_remove`). Shells start one level deep.
- Windows ConPTY lacks testing on every forge app.
- `forge-term` is Apache-2.0. Zed's `terminal`/`terminal_view` are GPL-3.0.
  Mirror their design, don't copy their code.
