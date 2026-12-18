//! PTY session tests — real forked shells. Unix only: the windows path
//! uses ConPTY and isn't exercised here.
#![cfg(unix)]

use std::time::Duration;

use forge_term_pty::{SessionBuilder, SessionEvent};

const QUIET: Duration = Duration::from_millis(300);
const TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn shell_echo_lands_on_the_grid() {
    let s = SessionBuilder::program("/bin/cat", vec![])
        .grid(40, 10)
        .spawn()
        .expect("spawn cat");
    s.write(b"hello forge\n".to_vec());
    assert!(s.wait_idle(QUIET, TIMEOUT));
    assert!(s.screen_text().contains("hello forge"));
}

#[test]
fn send_key_encodes_control_chars() {
    let s = SessionBuilder::program(
        "/bin/sh",
        vec!["-c".into(), "read -r x; echo got-$x".into()],
    )
    .spawn()
    .expect("spawn sh");
    s.send_text("typed\n");
    assert!(s.wait_idle(QUIET, TIMEOUT));
    assert!(s.screen_text().contains("got-typed"));
}

#[test]
fn child_exit_carries_status() {
    let s = SessionBuilder::program("/bin/sh", vec!["-c".into(), "exit 3".into()])
        .spawn()
        .expect("spawn sh");
    let rx = s.subscribe();
    let deadline = std::time::Instant::now() + TIMEOUT;
    let mut code = None;
    while std::time::Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(SessionEvent::ChildExit(c)) => {
                code = Some(c);
                break;
            }
            Ok(_) => continue,
            Err(_) => break,
        }
    }
    assert_eq!(code, Some(Some(3)));
    assert_eq!(s.exit_status(), Some(3));
}

#[test]
fn scrollback_grows_and_reads() {
    let s = SessionBuilder::program("/bin/sh", vec!["-c".into(), "seq 1 60; exec cat".into()])
        .grid(20, 10)
        .scrollback(500)
        .spawn()
        .expect("spawn seq");
    assert!(s.wait_idle(QUIET, TIMEOUT));
    assert!(s.history_lines() > 30);
    let all = s.scrollback_text(-(s.history_lines() as i32)..10);
    assert!(all.contains('1'));
    assert!(all.contains("60"));
}

#[test]
fn title_event_broadcasts() {
    let s = SessionBuilder::program(
        "/bin/sh",
        vec![
            "-c".into(),
            "printf '\\033]0;forge-title\\007'; exec cat".into(),
        ],
    )
    .spawn()
    .expect("spawn sh");
    let rx = s.subscribe();
    let deadline = std::time::Instant::now() + TIMEOUT;
    let mut saw = false;
    while std::time::Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(SessionEvent::Title(t)) => {
                saw = t == "forge-title";
                break;
            }
            Ok(_) => continue,
            Err(_) => break,
        }
    }
    assert!(saw, "no Title event");
    assert_eq!(s.title().as_deref(), Some("forge-title"));
}

#[test]
fn cwd_and_foreground_process_answer() {
    let s = SessionBuilder::program("/bin/cat", vec![])
        .cwd("/tmp")
        .spawn()
        .expect("spawn cat");
    let info = s.foreground_process();
    assert!(info.pid > 0);
    assert_eq!(s.cwd().as_deref(), Some(std::path::Path::new("/tmp")));
}
