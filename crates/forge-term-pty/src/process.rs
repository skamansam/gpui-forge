//! Foreground-process inspection: which process group holds the terminal,
//! and where its cwd points.
//!
//! Stock `alacritty_terminal` doesn't surface OSC 7, so cwd comes from
//! process inspection — `/proc/<pid>/cwd` on Linux — the same approach as
//! Zed's `pty_info.rs`.

use std::path::PathBuf;

/// What the terminal's foreground process looks like right now.
#[derive(Debug, Clone)]
pub struct ProcessInfo {
    /// Foreground process-group leader's pid.
    pub pid: u32,
    /// Its current working directory, when the platform can tell.
    pub cwd: Option<PathBuf>,
    /// Its program name, when the platform can tell.
    pub name: Option<String>,
}

/// The foreground process group's pid on a unix PTY master fd
/// (`TIOCGPGRP`). Falls back to the spawned child's pid — right for a
/// shell with no jobs running.
#[cfg(unix)]
pub fn foreground_pid(pty_fd: i32, child_pid: u32) -> u32 {
    // Reopen the master fd through procfs (or /dev/fd off-Linux) so rustix
    // gets a real `AsFd`. The workspace forbids `unsafe`, which rules out
    // `BorrowedFd::borrow_raw`. A reopened fd names the same open file
    // description, so tcgetpgrp answers for the same tty.
    let reopened = std::fs::File::open(format!("/proc/self/fd/{pty_fd}"))
        .or_else(|_| std::fs::File::open(format!("/dev/fd/{pty_fd}")));
    let Ok(file) = reopened else {
        return child_pid;
    };
    rustix::termios::tcgetpgrp(&file)
        .map(|pid| pid.as_raw_nonzero().get() as u32)
        .unwrap_or(child_pid)
}

/// Non-unix platforms get the spawned child pid — ConPTY doesn't expose a
/// foreground-group concept the same way.
#[cfg(not(unix))]
pub fn foreground_pid(_pty_fd: i32, child_pid: u32) -> u32 {
    child_pid
}

/// The foreground process's cwd. Linux reads `/proc/<pid>/cwd`. Other
/// platforms return `None` for now.
#[cfg(target_os = "linux")]
pub fn cwd_of(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The foreground process's program name. Linux reads `/proc/<pid>/comm`.
#[cfg(target_os = "linux")]
pub fn name_of(pid: u32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn cwd_of(_pid: u32) -> Option<PathBuf> {
    None
}

#[cfg(not(target_os = "linux"))]
pub fn name_of(_pid: u32) -> Option<String> {
    None
}

/// Bundle the three lookups.
pub fn inspect(pty_fd: i32, child_pid: u32) -> ProcessInfo {
    let pid = foreground_pid(pty_fd, child_pid);
    ProcessInfo {
        pid,
        cwd: cwd_of(pid),
        name: name_of(pid),
    }
}
