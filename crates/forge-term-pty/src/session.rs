//! [`Session`]: a spawned PTY child wired through alacritty's `EventLoop`.
//!
//! Same three-hop model as Zed's terminal: the `EventLoop` owns an I/O
//! thread that polls the PTY and feeds the vte parser into `Term`. Events
//! cross a channel into a drain thread, which answers protocol replies,
//! refreshes the shared [`GridSnapshot`], and broadcasts
//! [`SessionEvent`]s. All reads lock the `FairMutex` briefly — painting
//! and introspection never wait on the byte stream longer than a copy.

use std::{
    borrow::Cow,
    collections::HashMap,
    io,
    ops::Range,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event, EventListener, Notify, WindowSize},
    event_loop::{EventLoop, Msg, Notifier},
    grid::{Dimensions, Scroll},
    sync::FairMutex,
    term::Config,
    tty,
};
use std::sync::mpsc::RecvTimeoutError;

use forge_term::{
    GridSize,
    snapshot::{self, CellPoint, GridSnapshot, ModeFlags, TerminalModel},
};

use crate::events::{ClipboardRead, ClipboardTarget, SessionEvent};
use crate::process::{self, ProcessInfo};

/// Forwards alacritty events onto the session's event channel.
struct PtyListener {
    tx: Sender<Event>,
}

impl EventListener for PtyListener {
    fn send_event(&self, event: Event) {
        let _ = self.tx.send(event);
    }
}

/// How long output bursts coalesce before the snapshot refreshes. Matches
/// Zed's 4 ms batch window.
const BATCH_WINDOW: Duration = Duration::from_millis(4);

/// Cap on events handled per batch — a runaway output stream can't starve
/// the drain loop.
const BATCH_MAX: usize = 100;

/// What a session spawns: shell or program, cwd, env, grid size.
#[derive(Debug, Clone)]
pub struct SessionBuilder {
    program: Option<(String, Vec<String>)>,
    env: HashMap<String, String>,
    cwd: Option<PathBuf>,
    cols: u16,
    rows: u16,
    scrollback: usize,
    drain_on_exit: bool,
    /// Cell pixel size reported to the child via TIOCSWINSZ. Zero = unset.
    cell_px: (u16, u16),
}

impl Default for SessionBuilder {
    fn default() -> Self {
        let mut env = HashMap::new();
        env.insert("TERM".to_string(), "xterm-256color".to_string());
        env.insert("COLORTERM".to_string(), "truecolor".to_string());
        env.insert("TERM_PROGRAM".to_string(), "gpui-forge".to_string());
        Self {
            program: None,
            env,
            cwd: None,
            cols: 80,
            rows: 24,
            scrollback: 10_000,
            drain_on_exit: true,
            cell_px: (0, 0),
        }
    }
}

impl SessionBuilder {
    /// The user's default shell (`$SHELL`, or the platform default).
    pub fn system_shell() -> Self {
        Self::default()
    }

    /// A specific program + args instead of a shell.
    pub fn program(path: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            program: Some((path.into(), args)),
            ..Self::default()
        }
    }

    /// Override the program on an existing builder.
    pub fn with_program(mut self, path: impl Into<String>, args: Vec<String>) -> Self {
        self.program = Some((path.into(), args));
        self
    }

    /// Set one env var for the child (overlays inherited env).
    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(key.into(), value.into());
        self
    }

    /// Replace the env map outright.
    pub fn envs(mut self, vars: HashMap<String, String>) -> Self {
        self.env.extend(vars);
        self
    }

    pub fn cwd(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    pub fn grid(mut self, cols: u16, rows: u16) -> Self {
        self.cols = cols;
        self.rows = rows;
        self
    }

    /// Scrollback lines kept (default 10_000).
    pub fn scrollback(mut self, lines: usize) -> Self {
        self.scrollback = lines;
        self
    }

    /// Keep reading output after the child exits (default true).
    pub fn drain_on_exit(mut self, on: bool) -> Self {
        self.drain_on_exit = on;
        self
    }

    /// Cell pixel size for TIOCSWINSZ ws_xpixel/ws_ypixel.
    pub fn cell_px(mut self, w: u16, h: u16) -> Self {
        self.cell_px = (w, h);
        self
    }

    /// Spawn the PTY, start the event-loop I/O thread and the drain
    /// thread, return the session handle.
    pub fn spawn(self) -> io::Result<Session> {
        let (tx, rx) = channel();
        let listener = PtyListener { tx: tx.clone() };

        let config = Config {
            scrolling_history: self.scrollback,
            ..Config::default()
        };
        let dims = GridSize::new(self.cols, self.rows);
        let term = Arc::new(FairMutex::new(alacritty_terminal::term::Term::new(
            config, &dims, listener,
        )));

        let options = tty::Options {
            shell: self
                .program
                .map(|(program, args)| tty::Shell::new(program, args)),
            working_directory: self.cwd.clone(),
            drain_on_exit: self.drain_on_exit,
            env: self.env.clone(),
            #[cfg(target_os = "windows")]
            escape_args: false,
        };

        let pty = tty::new(&options, window_size(&dims, self.cell_px), 0)?;

        #[cfg(unix)]
        let pty_fd = {
            use std::os::fd::AsRawFd;
            pty.file().as_raw_fd()
        };
        #[cfg(not(unix))]
        let pty_fd = -1;

        #[cfg(unix)]
        let child_pid = pty.child().id();
        #[cfg(windows)]
        let child_pid = pty.child_watcher().pid().map_or(0, |p| p.get());

        let listener2 = PtyListener { tx };
        let event_loop = EventLoop::new(term.clone(), listener2, pty, self.drain_on_exit, false)?;
        let pty_tx = event_loop.channel();
        // Dropping this JoinHandle detaches the I/O thread — `kill()`
        // sends Msg::Shutdown and it exits on its own.
        let _io_thread = event_loop.spawn();

        let inner = Arc::new(Inner {
            term,
            notifier: Notifier(pty_tx),
            snapshot: Mutex::new(GridSnapshot::default()),
            last_activity: Mutex::new(Instant::now()),
            exit: Mutex::new(None),
            stop: AtomicBool::new(false),
            title: Mutex::new(None),
            subscribers: Mutex::new(Vec::new()),
            drain_thread: Mutex::new(None),
            pty_fd,
            child_pid,
            cell_px: Mutex::new(self.cell_px),
            cwd0: self.cwd.clone(),
        });

        let drain_inner = inner.clone();
        let drain = std::thread::Builder::new()
            .name("forge-term-pty drain".to_string())
            .spawn(move || drain_inner.drain(rx))?;
        *inner.drain_thread.lock().unwrap() = Some(drain);

        Ok(Session { inner })
    }
}

fn window_size(dims: &GridSize, cell_px: (u16, u16)) -> WindowSize {
    WindowSize {
        num_lines: dims.rows,
        num_cols: dims.cols,
        cell_width: cell_px.0,
        cell_height: cell_px.1,
    }
}

struct Inner {
    term: Arc<FairMutex<alacritty_terminal::term::Term<PtyListener>>>,
    notifier: Notifier,
    snapshot: Mutex<GridSnapshot>,
    last_activity: Mutex<Instant>,
    /// `Some(code)` once the child exits. `None` inside while it runs.
    exit: Mutex<Option<Option<i32>>>,
    /// Tells the drain loop to quit — set by `kill()` and `Event::Exit`.
    /// The event listeners keep the channel open, so a plain `recv()`
    /// would park the drain thread forever on session drop.
    stop: AtomicBool,
    title: Mutex<Option<String>>,
    subscribers: Mutex<Vec<Sender<SessionEvent>>>,
    drain_thread: Mutex<Option<JoinHandle<()>>>,
    pty_fd: i32,
    child_pid: u32,
    cell_px: Mutex<(u16, u16)>,
    /// Spawn cwd — the fallback when process inspection can't answer.
    cwd0: Option<PathBuf>,
}

impl Inner {
    /// The drain loop: first event handled at once for latency, then a
    /// 4 ms window batches the rest, coalescing wakeups into one refresh.
    /// `recv_timeout` also gives `stop` a poll point — the channel stays
    /// open as long as `Term` holds its listener.
    fn drain(&self, rx: Receiver<Event>) {
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(first) => {
                    self.handle(first);
                    let deadline = Instant::now() + BATCH_WINDOW;
                    let mut wake = false;
                    let mut n = 0;
                    loop {
                        let left = deadline.saturating_duration_since(Instant::now());
                        match rx.recv_timeout(left) {
                            Ok(Event::Wakeup) => wake = true,
                            Ok(ev) => self.handle(ev),
                            Err(_) => break,
                        }
                        n += 1;
                        if n > BATCH_MAX {
                            break;
                        }
                    }
                    if wake {
                        self.handle(Event::Wakeup);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                }
            }
        }
    }

    fn handle(&self, ev: Event) {
        *self.last_activity.lock().unwrap() = Instant::now();
        match ev {
            Event::Wakeup | Event::CursorBlinkingChange | Event::MouseCursorDirty => {
                self.refresh();
                self.broadcast(SessionEvent::Wakeup);
            }
            Event::Title(t) => {
                *self.title.lock().unwrap() = Some(t.clone());
                self.broadcast(SessionEvent::Title(t));
            }
            Event::ResetTitle => {
                *self.title.lock().unwrap() = None;
                self.broadcast(SessionEvent::ResetTitle);
            }
            Event::Bell => self.broadcast(SessionEvent::Bell),
            Event::PtyWrite(s) => self.notifier.notify(s.into_bytes()),
            Event::ColorRequest(ix, fmt) => {
                if let Some(rgb) = self.term.lock().colors()[ix] {
                    self.notifier.notify(fmt(rgb).into_bytes());
                }
            }
            Event::TextAreaSizeRequest(fmt) => {
                let (cols, rows, cell) = {
                    let t = self.term.lock();
                    (
                        t.columns() as u16,
                        t.screen_lines() as u16,
                        *self.cell_px.lock().unwrap(),
                    )
                };
                self.notifier.notify(
                    fmt(WindowSize {
                        num_lines: rows,
                        num_cols: cols,
                        cell_width: cell.0,
                        cell_height: cell.1,
                    })
                    .into_bytes(),
                );
            }
            Event::ClipboardStore(ty, text) => {
                self.broadcast(SessionEvent::ClipboardStore {
                    target: clipboard_target(ty),
                    text,
                });
            }
            Event::ClipboardLoad(ty, respond) => {
                self.broadcast(SessionEvent::ClipboardLoad(ClipboardRead {
                    target: clipboard_target(ty),
                    respond,
                }));
            }
            Event::ChildExit(status) => {
                let code = status.code();
                *self.exit.lock().unwrap() = Some(code);
                self.broadcast(SessionEvent::ChildExit(code));
            }
            Event::Exit => {
                self.stop.store(true, Ordering::SeqCst);
                self.broadcast(SessionEvent::Exited);
            }
        }
    }

    fn refresh(&self) {
        let snap = snapshot::snapshot_term(&self.term.lock());
        *self.snapshot.lock().unwrap() = snap;
    }

    fn broadcast(&self, ev: SessionEvent) {
        self.subscribers
            .lock()
            .unwrap()
            .retain(|tx| tx.send(ev.clone()).is_ok());
    }
}

fn clipboard_target(ty: alacritty_terminal::term::ClipboardType) -> ClipboardTarget {
    match ty {
        alacritty_terminal::term::ClipboardType::Clipboard => ClipboardTarget::Clipboard,
        _ => ClipboardTarget::Selection,
    }
}

/// A live PTY session. Clone it freely — every handle shares the child.
pub struct Session {
    inner: Arc<Inner>,
}

impl Clone for Session {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl Session {
    // ---- write path ---------------------------------------------------

    /// Raw bytes to the child (the event loop's input queue).
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        // A queued write is pending activity — without the bump, a session
        // already quiet past `wait_idle`'s window reports settled before
        // the input's echo round-trips.
        *self.inner.last_activity.lock().unwrap() = Instant::now();
        self.inner.notifier.notify(bytes);
    }

    /// Paste text — wraps in bracketed-paste markers when the child
    /// enabled them.
    pub fn send_text(&self, text: &str) {
        let bracketed = self.modes().contains(ModeFlags::BRACKETED_PASTE);
        self.write(forge_term::input::paste_bytes(text, bracketed));
    }

    /// One keystroke by name + modifiers (`"c"`, `"enter"`, `"f5"`).
    /// Returns false when the key has no terminal encoding.
    pub fn send_key(&self, key: &str, ctrl: bool, alt: bool, shift: bool) -> bool {
        let mods = forge_term::input::KeyMods { ctrl, alt, shift };
        let app_cursor = self.modes().contains(ModeFlags::APP_CURSOR);
        match forge_term::input::encode_key(key, None, &mods, app_cursor) {
            Some(bytes) => {
                self.write(bytes);
                true
            }
            None => false,
        }
    }

    /// Resize the grid and propagate `TIOCSWINSZ` to the child.
    pub fn resize(&self, cols: u16, rows: u16) {
        self.inner.term.lock().resize(GridSize::new(cols, rows));
        let (cw, ch) = *self.inner.cell_px.lock().unwrap();
        let _ = self.inner.notifier.0.send(Msg::Resize(WindowSize {
            num_lines: rows,
            num_cols: cols,
            cell_width: cw,
            cell_height: ch,
        }));
    }

    /// Cell pixel size used for `TIOCSWINSZ` — the view's measured pitch.
    pub fn set_cell_px(&self, w: u16, h: u16) {
        *self.inner.cell_px.lock().unwrap() = (w, h);
    }

    /// Ask the event loop to shut down. The child dies with it.
    pub fn kill(&self) {
        self.inner.stop.store(true, Ordering::SeqCst);
        let _ = self.inner.notifier.0.send(Msg::Shutdown);
    }

    /// Exit code once the child exits, if it reported one. `None` means
    /// still running (or status unknown).
    pub fn exit_status(&self) -> Option<i32> {
        self.inner.exit.lock().unwrap().flatten()
    }

    /// True once the event loop said goodbye.
    pub fn is_exited(&self) -> bool {
        self.inner.stop.load(Ordering::SeqCst) || self.inner.exit.lock().unwrap().is_some()
    }

    // ---- read path: the agent surface ---------------------------------

    /// The shared snapshot the drain thread refreshes on every wakeup.
    /// Cheap: no lock on the live term.
    pub fn snapshot(&self) -> GridSnapshot {
        self.inner.snapshot.lock().unwrap().clone()
    }

    /// Viewport as plain text.
    pub fn screen_text(&self) -> String {
        self.snapshot().text()
    }

    /// Plain text over grid lines — `0..screen_lines` is the viewport,
    /// negatives reach into scrollback history.
    pub fn scrollback_text(&self, range: Range<i32>) -> String {
        snapshot::term_text(&self.inner.term.lock(), range)
    }

    /// Current mode flags from the last snapshot.
    pub fn modes(&self) -> ModeFlags {
        self.inner.snapshot.lock().unwrap().modes
    }

    /// OSC title, if the child set one.
    pub fn title(&self) -> Option<String> {
        self.inner.title.lock().unwrap().clone()
    }

    /// Scrollback lines retained.
    pub fn history_lines(&self) -> usize {
        self.inner.snapshot.lock().unwrap().history_lines
    }

    /// Foreground process-group pid (TIOCGPGRP). Falls back to the
    /// spawned child's pid.
    pub fn foreground_pid(&self) -> u32 {
        process::foreground_pid(self.inner.pty_fd, self.inner.child_pid)
    }

    /// The spawned child's pid (the shell — not the foreground job).
    pub fn child_pid(&self) -> u32 {
        self.inner.child_pid
    }

    /// Foreground process info: pid, cwd, program name.
    pub fn foreground_process(&self) -> ProcessInfo {
        process::inspect(self.inner.pty_fd, self.inner.child_pid)
    }

    /// The foreground process's cwd — `/proc` on Linux, else the spawn
    /// directory, else `None`.
    pub fn cwd(&self) -> Option<PathBuf> {
        let fg = self.foreground_process();
        fg.cwd.or_else(|| self.inner.cwd0.clone())
    }

    /// True when no PTY event has arrived for `quiet`. The agent
    /// primitive: write, wait for quiet, read the screen.
    pub fn is_idle(&self, quiet: Duration) -> bool {
        self.inner.last_activity.lock().unwrap().elapsed() >= quiet
    }

    /// Wait for `quiet` of silence, up to `timeout`. Returns false on
    /// timeout — the child may still be running. A dead child goes quiet
    /// on its own, so there's no early exit here. Its last output still
    /// needs the quiet window to count as settled.
    pub fn wait_idle(&self, quiet: Duration, timeout: Duration) -> bool {
        let start = Instant::now();
        loop {
            if self.is_idle(quiet) {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(
                Duration::from_millis(5)
                    .min(quiet / 4)
                    .max(Duration::from_millis(1)),
            );
        }
    }

    /// Subscribe to the event stream. Wakeups are already debounced by
    /// the drain thread.
    pub fn subscribe(&self) -> Receiver<SessionEvent> {
        let (tx, rx) = channel();
        self.inner.subscribers.lock().unwrap().push(tx);
        rx
    }
}

impl TerminalModel for Session {
    fn snapshot(&self) -> GridSnapshot {
        Session::snapshot(self)
    }

    fn scroll_lines(&self, delta: i32) {
        let mut term = self.inner.term.lock();
        term.scroll_display(Scroll::Delta(delta));
        let snap = snapshot::snapshot_term(&term);
        drop(term);
        *self.inner.snapshot.lock().unwrap() = snap;
    }

    fn modes(&self) -> ModeFlags {
        Session::modes(self)
    }

    fn select_text(&self, start: CellPoint, end: CellPoint) -> Option<String> {
        self.snapshot().range_text(start, end)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Only the last handle shuts the session down.
        if Arc::strong_count(&self.inner) == 1 {
            self.kill();
            if let Some(t) = self.inner.drain_thread.lock().unwrap().take() {
                let _ = t.join();
            }
        }
    }
}
