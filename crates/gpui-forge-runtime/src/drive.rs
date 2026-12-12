//! `forge drive` — the agent/automation control socket (#191).
//!
//! A host that opts in binds a loopback TCP listener and writes a discovery
//! file. `forge drive <cmd>` finds the file, connects, sends one JSON line
//! and prints the reply. Any Forge app gets the surface by calling
//! [`listen`] once and draining the channel on its render thread — the same
//! commands drive every base, because they run against `ForgeView`, not the
//! toolkit.
//!
//! Opt-in: `FORGE_DRIVE=1` (or any non-empty value) starts a read/write
//! session. `FORGE_DRIVE=ro` starts a read-only one — `tree` and `query`
//! answer, everything that mutates replies `{"ok":false}`. No variable, no
//! socket.
//!
//! Discovery: `$FORGE_DRIVE_DIR`, else `$XDG_RUNTIME_DIR/forge-drive`, else
//! the temp dir. One file per app: `<app>-<pid>.json` with the port, an auth
//! token, and the mode. The token lives only in the file (mode 0600 on
//! unix) so another local process cannot drive the app just by guessing the
//! ephemeral port.

use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

/// One command on the wire — `forge drive` maps subcommands 1:1.
#[derive(Debug, Clone, PartialEq)]
pub enum DriveMsg {
    /// Liveness + identity.
    Ping,
    /// The document tree — element, `id:`, event names and bounds per node.
    Tree,
    /// `query a.b.c` → the resolved state value at that path.
    Query { path: String },
    /// One state write.
    Set { path: String, value: Json },
    /// Batched state writes — one notify for the whole map.
    State { writes: Vec<(String, Json)> },
    /// A logical key (`Ctrl-s`, `Tab`) through the document's `keymap:` and
    /// `menus:` accelerators.
    Key { key: String },
    /// Fire one node's `on <event>:` binding, addressed by its `id:`.
    Fire { id: String, event: String },
    /// Call a hook/built-in directly — `fire_call` without a node.
    Call { name: String, args: Vec<String> },
    /// Open `windows:` profiles — all of them or one by name.
    OpenWindow { name: Option<String> },
    /// Ask the host for a window capture at `path`.
    Screenshot { path: Option<String> },
    /// Quit the app.
    Quit,
}

impl DriveMsg {
    /// True when the command mutates the app — a read-only session rejects it.
    pub fn is_write(&self) -> bool {
        matches!(
            self,
            DriveMsg::Set { .. }
                | DriveMsg::State { .. }
                | DriveMsg::Key { .. }
                | DriveMsg::Fire { .. }
                | DriveMsg::Call { .. }
                | DriveMsg::OpenWindow { .. }
                | DriveMsg::Quit
        )
    }
}

/// A parsed command plus the channel its reply travels back on.
pub struct DriveReq {
    pub msg: DriveMsg,
    pub reply: mpsc::Sender<Json>,
}

/// The server's half — `listen` hands the host one of these. `Drop` removes
/// the discovery file, so a clean shutdown never leaves a stale entry.
pub struct Drive {
    /// Requests arrive here. The render thread drains and replies.
    pub rx: mpsc::Receiver<DriveReq>,
    /// False under `FORGE_DRIVE=ro` — `is_write` commands get an error reply.
    pub writable: bool,
    file: PathBuf,
}

impl Drop for Drive {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// `{"cmd":…}` → `DriveMsg`. The auth field is checked by the caller first —
/// this only shapes the command.
pub fn parse(v: &Json) -> Result<DriveMsg, String> {
    match v["cmd"].as_str() {
        Some("ping") => Ok(DriveMsg::Ping),
        Some("tree") => Ok(DriveMsg::Tree),
        Some("query") => Ok(DriveMsg::Query {
            path: v["path"].as_str().unwrap_or_default().to_owned(),
        }),
        Some("set") => Ok(DriveMsg::Set {
            path: v["path"].as_str().unwrap_or_default().to_owned(),
            value: v["value"].clone(),
        }),
        Some("state") => {
            let Some(writes) = v["writes"].as_object() else {
                return Err("state needs a `writes` object".into());
            };
            Ok(DriveMsg::State {
                writes: writes
                    .iter()
                    .map(|(k, val)| (k.clone(), val.clone()))
                    .collect(),
            })
        }
        Some("key") => Ok(DriveMsg::Key {
            key: v["key"].as_str().unwrap_or_default().to_owned(),
        }),
        Some("fire") => Ok(DriveMsg::Fire {
            id: v["id"].as_str().unwrap_or_default().to_owned(),
            event: v["event"].as_str().unwrap_or_default().to_owned(),
        }),
        Some("call") => Ok(DriveMsg::Call {
            name: v["name"].as_str().unwrap_or_default().to_owned(),
            args: v["args"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|v| v.as_str().unwrap_or_default().to_owned())
                        .collect()
                })
                .unwrap_or_default(),
        }),
        Some("open-window") => Ok(DriveMsg::OpenWindow {
            name: v["name"].as_str().map(str::to_owned),
        }),
        Some("screenshot") => Ok(DriveMsg::Screenshot {
            path: v["path"].as_str().map(str::to_owned),
        }),
        Some("quit") => Ok(DriveMsg::Quit),
        Some(other) => Err(format!("unknown command `{other}`")),
        None => Err("missing `cmd`".into()),
    }
}

/// The directory discovery files land in — overridable for tests and
/// nonstandard setups.
pub fn drive_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FORGE_DRIVE_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("forge-drive");
    }
    std::env::temp_dir().join("forge-drive")
}

/// The auth token — secret enough that only a process that can read the
/// 0600 discovery file can drive the app. `std` has no RNG, so this mixes
/// time, pid and an address. The threat model is a same-user process, not a
/// remote attacker.
fn token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    h.write_u32(std::process::id());
    h.write_usize(&h as *const _ as usize);
    format!("{:016x}", h.finish())
}

/// Bind the socket and publish the discovery file. `None` when `FORGE_DRIVE`
/// is unset — the default build has no listener at all.
pub fn listen(app: &str) -> Option<Drive> {
    let mode = std::env::var("FORGE_DRIVE").ok()?;
    let writable = !matches!(mode.as_str(), "ro" | "read" | "readonly");
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let token = token();
    let dir = drive_dir();
    // A fresh discovery dir is born 0700 — the default under a shared temp
    // root must not be writable by other users.
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .ok()?;
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("{app}-{}.json", std::process::id()));
    let doc = json!({
        "app": app,
        "pid": std::process::id(),
        "port": port,
        "token": token,
        "writable": writable,
    });
    // Other users must not read the token — the file is born 0600, not
    // chmodded after the fact, so no window exists where it is readable.
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&file)
            .and_then(|mut f| f.write_all(doc.to_string().as_bytes()))
            .ok()?;
    }
    #[cfg(not(unix))]
    std::fs::write(&file, doc.to_string()).ok()?;
    let (tx, rx) = mpsc::channel::<DriveReq>();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            let token = token.clone();
            std::thread::spawn(move || conn(stream, tx, &token));
        }
    });
    Some(Drive { rx, writable, file })
}

/// One connection — one JSON line in, one reply line out. Read times out so
/// a connect-and-hang probe cannot leak threads.
fn conn(stream: TcpStream, tx: mpsc::Sender<DriveReq>, token: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut writer = match stream.try_clone() {
        Ok(w) => w,
        Err(_) => return,
    };
    // The token check rides on the request line itself, so the line read
    // caps at 64 KiB — an unauthenticated client cannot grow the buffer.
    let mut line = String::new();
    let reply = match BufReader::new(stream.take(64 * 1024)).read_line(&mut line) {
        Ok(0) | Err(_) => return,
        Ok(_) if line.len() == 64 * 1024 && !line.ends_with('\n') => {
            json!({"ok": false, "error": "request exceeds the 64 KiB limit"})
        }
        Ok(_) => {
            let v = serde_json::from_str::<Json>(&line);
            match v {
                Err(_) => json!({"ok": false, "error": "not JSON"}),
                Ok(v) if v["auth"].as_str() != Some(token) => {
                    json!({"ok": false, "error": "bad auth"})
                }
                Ok(v) => match parse(&v) {
                    Err(e) => json!({"ok": false, "error": e}),
                    Ok(msg) => {
                        let (rtx, rrx) = mpsc::channel();
                        if tx.send(DriveReq { msg, reply: rtx }).is_err() {
                            json!({"ok": false, "error": "host is gone"})
                        } else {
                            // A `fire` may run a slow hook — 30s, not 5.
                            rrx.recv_timeout(Duration::from_secs(30))
                                .unwrap_or_else(|_| json!({"ok": false, "error": "reply timeout"}))
                        }
                    }
                },
            }
        }
    };
    let _ = writeln!(writer, "{reply}");
}

/// A discovered app — one discovery file, decoded.
#[derive(Debug, Clone)]
pub struct Target {
    pub app: String,
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub writable: bool,
    pub file: PathBuf,
}

/// Every app currently advertising a socket — files that do not parse or no
/// longer accept a connection are pruned, not listed.
pub fn targets() -> Vec<Target> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(drive_dir()) else {
        return out;
    };
    for entry in entries.flatten() {
        let file = entry.path();
        if file.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(v) = std::fs::read_to_string(&file)
            .and_then(|s| serde_json::from_str::<Json>(&s).map_err(|e| e.into()))
        else {
            continue;
        };
        let (Some(port), Some(token)) = (v["port"].as_u64(), v["token"].as_str()) else {
            continue;
        };
        // A dead app's file lingers when it was killed — prune by probing.
        if TcpStream::connect_timeout(
            &format!("127.0.0.1:{port}").parse().unwrap(),
            Duration::from_millis(200),
        )
        .is_err()
        {
            let _ = std::fs::remove_file(&file);
            continue;
        }
        out.push(Target {
            app: v["app"].as_str().unwrap_or_default().to_owned(),
            pid: v["pid"].as_u64().unwrap_or(0) as u32,
            port: port as u16,
            token: token.to_owned(),
            writable: v["writable"].as_bool().unwrap_or(true),
            file,
        });
    }
    out
}

/// Client half — send one command, read one reply line.
pub fn send(target: &Target, cmd: Json) -> Result<Json, String> {
    let addr = format!("127.0.0.1:{}", target.port);
    let mut stream = TcpStream::connect_timeout(
        &addr.parse().map_err(|_| "bad address".to_owned())?,
        Duration::from_secs(2),
    )
    .map_err(|e| {
        // Connection refused means the file outlived the app — clean it.
        let _ = std::fs::remove_file(&target.file);
        format!("cannot reach {}: {e}", target.app)
    })?;
    let mut cmd = cmd;
    cmd["auth"] = Json::String(target.token.clone());
    writeln!(stream, "{cmd}").map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(35)));
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&line).map_err(|e| format!("bad reply: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_round_trip() {
        assert_eq!(parse(&json!({"cmd":"tree"})).unwrap(), DriveMsg::Tree);
        assert_eq!(
            parse(&json!({"cmd":"query","path":"a.b"})).unwrap(),
            DriveMsg::Query { path: "a.b".into() }
        );
        assert_eq!(
            parse(&json!({"cmd":"key","key":"Ctrl-s"})).unwrap(),
            DriveMsg::Key {
                key: "Ctrl-s".into()
            }
        );
        assert_eq!(
            parse(&json!({"cmd":"fire","id":"b","event":"click"})).unwrap(),
            DriveMsg::Fire {
                id: "b".into(),
                event: "click".into()
            }
        );
        assert_eq!(
            parse(&json!({"cmd":"call","name":"save","args":["a","1"]})).unwrap(),
            DriveMsg::Call {
                name: "save".into(),
                args: vec!["a".into(), "1".into()]
            }
        );
        assert_eq!(
            parse(&json!({"cmd":"state","writes":{"a.b":1,"c":"x"}})).unwrap(),
            DriveMsg::State {
                writes: vec![("a.b".into(), json!(1)), ("c".into(), json!("x")),]
            }
        );
        assert!(parse(&json!({"cmd":"nope"})).is_err());
        assert!(parse(&json!({})).is_err());
    }

    #[test]
    fn write_classification() {
        assert!(!DriveMsg::Tree.is_write());
        assert!(
            !DriveMsg::Query {
                path: String::new()
            }
            .is_write()
        );
        assert!(!DriveMsg::Screenshot { path: None }.is_write());
        assert!(DriveMsg::Quit.is_write());
        assert!(DriveMsg::Key { key: String::new() }.is_write());
        assert!(
            DriveMsg::Set {
                path: String::new(),
                value: Json::Null
            }
            .is_write()
        );
    }
}
