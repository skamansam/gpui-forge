//! Per-run log file under `~/.gpui-forge/logs/`. Windows builds carry no
//! console (`windows_subsystem = "windows"`), so diagnostics that would
//! reach stderr land here instead. The `logln!` macro mirrors `eprintln!`
//! and also appends to the file. File names carry the start timestamp —
//! `finish()` writes the end timestamp as the last line.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};

use jiff::Zoned;

struct Log {
    writer: BufWriter<File>,
    path: PathBuf,
}

static LOG: OnceLock<Option<Mutex<Log>>> = OnceLock::new();

/// `~/.gpui-forge/logs/` — the same tree `settings.toml` lives under.
pub fn dir() -> PathBuf {
    crate::home_dir().join(".gpui-forge").join("logs")
}

/// Opens the run's log file and installs the panic hook. Call once at
/// startup. Returns the file's path.
pub fn init() -> Option<PathBuf> {
    let slot = LOG.get_or_init(|| {
        let dir = dir();
        if fs::create_dir_all(&dir).is_err() {
            return None;
        }
        let name = format!(
            "forge-studio-{}.log",
            Zoned::now().strftime("%Y-%m-%d_%H-%M-%S")
        );
        let path = dir.join(name);
        let file = OpenOptions::new().create(true).append(true).open(&path);
        let Ok(file) = file else {
            return None;
        };
        Some(Mutex::new(Log {
            writer: BufWriter::new(file),
            path: path.clone(),
        }))
    });
    let log = slot.as_ref()?;
    let path = log.lock().ok()?.path.clone();
    write(&format!(
        "forge-studio {} started",
        env!("CARGO_PKG_VERSION")
    ));
    install_panic_hook();
    Some(path)
}

/// The current run's log path — `None` when `init` could not create it.
pub fn path() -> Option<PathBuf> {
    LOG.get()?.as_ref()?.lock().ok().map(|l| l.path.clone())
}

/// Every log file in the dir, newest first — the Logs dialog lists these.
pub fn list() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "log"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files.reverse();
    files
}

/// Appends one line, prefixed with the time. Never panics — a poisoned or
/// closed log drops the line.
pub fn write(line: &str) {
    let Some(log) = LOG.get().and_then(|s| s.as_ref()) else {
        return;
    };
    if let Ok(mut log) = log.lock() {
        let ts = Zoned::now().strftime("%H:%M:%S%.3f");
        let _ = writeln!(log.writer, "[{ts}] {line}");
        let _ = log.writer.flush();
    }
}

/// Writes the end-of-run line and flushes. Called on app quit.
pub fn finish() {
    write("forge-studio ended");
}

/// The log path of the newest file — used to preselect it in the dialog.
pub fn newest() -> Option<PathBuf> {
    list().into_iter().next()
}

fn install_panic_hook() {
    // Caught widget panics fire again on every render. Log each unique
    // panic once per run so a storm of repeats cannot bury the file.
    static SEEN: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let line = format!("PANIC: {info}");
        let fresh = SEEN
            .lock()
            .map(|mut seen| seen.insert(line.clone()))
            .unwrap_or(true);
        if fresh {
            write(&line);
            default(info);
        }
    }));
}

/// Prints to stderr (a terminal run still shows it) and appends to the
/// per-run log file. Drop-in for `eprintln!` inside Studio.
#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => {{
        let line = format!($($arg)*);
        eprintln!("{line}");
        $crate::studio_log::write(&line);
    }};
}

/// Reads a log file's text for the dialog's preview pane.
pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
