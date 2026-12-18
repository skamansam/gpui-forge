//! Events a [`Session`](crate::Session) broadcasts to subscribers.
//!
//! The drain thread translates `alacritty_terminal::event::Event`s into
//! these. Protocol-reply events (`PtyWrite`, `ColorRequest`,
//! `TextAreaSizeRequest`) are answered inside the session and never reach
//! subscribers.

use std::sync::Arc;

/// Which clipboard an OSC 52 read or write targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardTarget {
    /// The regular clipboard (`c`).
    Clipboard,
    /// The primary selection (`p`, X11 only).
    Selection,
}

pub struct ClipboardRead {
    pub target: ClipboardTarget,
    /// Format the clipboard contents into the escape sequence the child
    /// expects, then `session.write` the result back.
    pub respond: Arc<dyn Fn(&str) -> String + Sync + Send>,
}

impl std::fmt::Debug for ClipboardRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipboardRead")
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

/// A terminal event the app or an agent may care about.
#[derive(Debug, Clone)]
pub enum SessionEvent {
    /// The grid changed and the session's snapshot is fresh.
    Wakeup,
    /// OSC 0/1/2 title set by the child.
    Title(String),
    /// Title stack popped back to default.
    ResetTitle,
    /// BEL rung.
    Bell,
    /// OSC 52 clipboard write. Whether to honor it is the app's policy.
    ClipboardStore {
        target: ClipboardTarget,
        text: String,
    },
    /// OSC 52 clipboard read. Reply via `session.write(respond(text))` —
    /// or don't, that's the app's call.
    ClipboardLoad(ClipboardRead),
    /// The child process exited.
    ChildExit(Option<i32>),
    /// The event loop is shutting down.
    Exited,
}

// ClipboardRead carries a non-Clone-safe payload only in name — the Arc
// makes it cheap, so implement Clone by hand on the wrapper.
impl Clone for ClipboardRead {
    fn clone(&self) -> Self {
        Self {
            target: self.target,
            respond: self.respond.clone(),
        }
    }
}
