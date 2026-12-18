//! `forge-term-pty` — the PTY session layer for `forge-term`.
//!
//! `forge-term` stays pure: bytes in, styled grid out, no I/O. This crate
//! adds the session a real terminal needs — `Session::spawn` forks a shell
//! on a PTY, alacritty's `EventLoop` drives the emulator on its own I/O
//! thread, and a drain thread turns events into a [`SessionEvent`] stream
//! plus a fresh [`GridSnapshot`].
//!
//! The introspection half is the agent surface: `screen_text`,
//! `scrollback_text`, `wait_idle`, `subscribe`, `cwd`,
//! `foreground_process`. An agent loop reads `write` → `wait_idle` →
//! `screen_text` without rendering anything.

pub mod events;
pub mod process;
mod session;

pub use events::{ClipboardRead, ClipboardTarget, SessionEvent};
pub use process::ProcessInfo;
pub use session::{Session, SessionBuilder};
