# Terminal component spec

A shared terminal for Forge apps: `forge-term` keeps the pure emulation core,
a new `forge-term-pty` crate adds the PTY session layer. The design mirrors
Zed's `terminal`/`terminal_view` split. It does not copy Zed's code. Their
crates are GPL-3.0. Ours stay Apache-2.0 on top of `alacritty_terminal`.

Status: phases 1-4 landed. `forge-term` has `snapshot.rs` (shared
`GridSnapshot`/`ModeFlags`/`TerminalModel`) and `input.rs` (key/mouse/paste
encoding). `forge-term-pty` has `Session`/`SessionBuilder`, the EventLoop
drain, process inspection, and unix tests. The interactive `TermHost` view
covers focus, input, selection, scroll and mouse reporting. The emulator
and view build on wasm32 through `vendor/alacritty-terminal` — the site
replays ANSI frames into `mode: stream` preview panes (see
`studio-preview.md`'s live demo). Remaining: OSC 133, IME, search UI.

## Why

Every Forge app that wants a terminal rebuilds the same three layers today:
emulation, PTY plumbing, and a painter. `forge-term` already covers the first
and third for byte streams. It can't spawn a shell, take input, or answer an
agent asking "what did the command print". The session layer closes that gap.

The second driver is agent access. The AI-driven UI automation ticket wants
`forge drive` to read app state. A terminal that exposes its grid, events,
and idle state as plain function calls gives agents the Devin loop.
Write input, wait for quiet, read the screen.

## Reference architecture

Zed runs three hops between the child process and the screen:

1. `alacritty_terminal::event_loop::EventLoop` owns an I/O thread. It polls
   the PTY, feeds bytes through the vte parser into `Term`, and raises
   `Event`s.
2. A listener implementing `EventListener` pushes events onto a channel.
   Writes to the child travel back through the `Notifier`/`Msg` channel.
3. A GPUI task drains the channel. It processes the first event at once for
   latency, then batches up to 100 more per 4 ms window. `Wakeup` means the
   grid changed.

`Term` sits behind `Arc<FairMutex<..>>`. On `Wakeup`, the model locks it
briefly and snapshots `renderable_content()`. Painting never holds the lock.

Zed's view batches same-style cells into one `shape_line` call per run and
paints box-drawing and block chars as quads on a subcell grid. `TermView`
already does the quad half. It shapes per cell instead of batching. That's a
correctness choice, not a gap.

## Crate layout

```
forge-term        pure. wasm-clean. no I/O threads.
  emulator.rs     Emulator — manual byte feed. Exists today.
  snapshot.rs     GridSnapshot, ModeFlags — the shared read model. New.
  input.rs        keystroke → escape bytes, mouse → report bytes. New.
  palette.rs      exists.
  view.rs         TermView/GridView — gains focus, selection, scrollback.

forge-term-pty    native only. depends on forge-term.
  session.rs      Session, SessionBuilder — tty + EventLoop + event drain.
  events.rs       SessionEvent enum.
  process.rs      child pid / cwd / foreground-process lookups.
```

Input encoding stays in `forge-term`. It's pure table lookups, and replay
hosts want it without a PTY. The view takes a byte-sink callback. It never
imports `forge-term-pty`.

## Session API sketch

```rust
pub struct SessionBuilder { /* private fields */ }

impl SessionBuilder {
    pub fn system_shell() -> Self;
    pub fn program(path: impl Into<String>, args: Vec<String>) -> Self;
    pub fn env(self, key: impl Into<String>, val: impl Into<String>) -> Self;
    pub fn cwd(self, dir: impl Into<PathBuf>) -> Self;
    pub fn grid(self, cols: u16, rows: u16) -> Self;
    pub fn scrollback(self, lines: usize) -> Self;
    pub fn drain_on_exit(self, on: bool) -> Self;
    /// Spawns the PTY, starts the EventLoop thread, returns the handle.
    pub fn spawn(self) -> io::Result<Session>;
}
```

Write path:

```rust
impl Session {
    /// Raw bytes to the child. The EventLoop's Notifier queue.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>);
    /// Paste with bracketed-paste wrapping when the child enabled it.
    pub fn send_text(&self, text: &str);
    /// Grid + TIOCSWINSZ. The view calls this on layout.
    pub fn resize(&self, cols: u16, rows: u16);
    /// Ask the EventLoop to shut down and reap the child.
    pub fn kill(&self);
    /// Exit status once the child exits. `None` while it runs.
    pub fn exit_status(&self) -> Option<i32>;
}
```

Read path — the agent surface. All reads lock the term briefly and copy:

```rust
impl Session {
    /// Viewport as plain text, trailing blanks trimmed per row.
    pub fn screen_text(&self) -> String;
    /// Scrollback + viewport as plain text. `range` indexes grid lines,
    /// negatives reach into history like alacritty's Point::line.
    pub fn scrollback_text(&self, range: Range<i32>) -> String;
    /// Styled cells for callers that want colors, not text.
    pub fn snapshot(&self) -> GridSnapshot;
    pub fn cursor(&self) -> Option<CursorSnapshot>;
    /// Alt screen, app keypad, app cursor, mouse reporting.
    pub fn modes(&self) -> ModeFlags;
    pub fn title(&self) -> Option<String>;
    /// Foreground process cwd via process inspection, not OSC 7.
    pub fn cwd(&self) -> Option<PathBuf>;
    /// Foreground child pid and program name.
    pub fn foreground_process(&self) -> Option<ProcessInfo>;
    pub fn history_lines(&self) -> usize;
    /// True once the PTY stays quiet for `quiet`. The agent primitive:
    /// write, `wait_idle`, `screen_text` — that's the command loop.
    pub fn wait_idle(&self, quiet: Duration, timeout: Duration) -> bool;
    /// Events stream. Wakeups are debounced like Zed's 4 ms batch.
    pub fn subscribe(&self) -> Receiver<SessionEvent>;
}
```

The view gets paint access through `snapshot()` or a shared snapshot cell the
session refreshes on `Wakeup`. Same trick as Zed's `last_content`: the copy
holds the lock, the paint never does.

```rust
pub enum SessionEvent {
    /// Grid changed. The session already refreshed its snapshot.
    Wakeup,
    Title(String),
    ResetTitle,
    Bell,
    /// OSC 52 clipboard write. The app's policy decides what happens.
    ClipboardStore { target: ClipboardTarget, text: String },
    /// Child wants clipboard contents. Response goes to `write`.
    ClipboardLoad(ClipboardTarget),
    /// Child exited. Carries the status.
    ChildExit(i32),
    /// Foreground process name changed, from process inspection.
    ForegroundChanged(String),
}
```

The session drain answers `PtyWrite`, `ColorRequest`, and
`TextAreaSizeRequest` itself. They're protocol plumbing, not app events.

## What the app configures

- Full palette: 16 ANSI colors plus default fg/bg, cursor, selection.
  `TermStyle` grows these fields.
- Font family, size, line-height multiplier, cell padding.
- Scrollback cap, scroll multiplier, alternate-scroll on/off.
- Cursor shape and blink. Bell policy.
- Policy hooks the app owns, not the crate:
  - `on_link_open(uri)` — OSC 8 and URL regex matches.
  - `on_clipboard_store(text) -> bool` — OSC 52 is a security surface.
  - `on_title`, `on_cwd` — app chrome updates.
- Env the session injects: `TERM=xterm-256color`, `COLORTERM=truecolor`,
  `TERM_PROGRAM=gpui-forge`. Children adapt their output to these. `SHLVL`
  gets stripped like Zed does so shells start at 1.

## Stock alacritty limits

Zed pins a git fork of `alacritty_terminal`. Crates.io 0.26 doesn't surface
OSC 7 (cwd) or OSC 133 (command boundaries with exit codes). Consequences:

- `cwd()` and `foreground_process()` use process inspection instead —
  `/proc/<pid>/cwd` on Linux, `proc_pidinfo` on macOS, the ConPTY toolchain
  on Windows. Zed's `pty_info.rs` does the same.
- The spec gates `last_command() -> Option<CommandRecord>`. It needs a
  vendored alacritty_terminal with OSC 133 dispatch, or an upstream patch.
  `wait_idle` covers the common agent case without it.
- If we fork later, the repo's `vendor/` + `[patch.crates-io]` pattern
  already supports it. Don't fork on day one.

## View upgrades in scope

`TermView`/`GridView` paint today. A session-driven view also needs:

- Focus handling and IME cursor bounds.
- Selection: drag to select, double/triple-click semantics, copy to clipboard.
- Scrollback scrolling: wheel → display offset, scrollbar geometry from
  `history_lines()`.
- Input wiring through `input.rs` tables into the app's byte sink.
- Resize → `metrics_sink` already publishes cell pitch. The app divides the
  px bounds by it and calls `session.resize`.

The view stays `IntoElement`-style (canvas). Focus/input needs an
`Element`-level implementation like Zed's `TerminalElement`. That part is
new work, not an extension of the current canvas.

## Phases

1. `snapshot.rs` + `input.rs` in `forge-term`. Pure, testable now.
2. `forge-term-pty` session: spawn, write, resize, kill, event drain,
   `screen_text`, `wait_idle`, `subscribe`. Enough for a demo app that
   spawns a shell and a headless harness that drives it.
3. View input path: focus, selection, scrollback, byte-sink wiring.
4. Process inspection for `cwd`/`foreground_process`.
5. Optional: vendored alacritty for OSC 7/133. Decide after phase 2 lands.

## Non-goals

- No shell-integration script injection (Zed's activation scripts). Apps can
  write their own init bytes through `session.write`.
- No search-in-scrollback UI. `RegexSearch` exists upstream if an app wants
  it. Keep the crate surface small.
- No session persistence/reattach. Restart means respawn.
- No remote/SSH transport. A `Session` is a local PTY. A remote byte source
  can feed `Emulator` directly today.

## Open questions

- Event drain inside `forge-term-pty`: a std thread + channel is enough for
  phase 2. gpui executor wiring can come when a view consumes it.
- `GridSnapshot` size: copy the full viewport on every `Wakeup` (simple,
  matches Zed) or diff rows (cheaper for 200-col grids). Start with copy.
- Windows ConPTY testing. The crate compiles there via alacritty's `tty`,
  but nobody's verified a forge app on Windows.
