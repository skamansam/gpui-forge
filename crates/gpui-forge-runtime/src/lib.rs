//! The Forge Runtime.
//!
//! Compiled once per base component system. Select the base with exactly one
//! `base-*` Cargo feature. `base-gpui-kit` is the default.

const _: () = {
    let bases = cfg!(feature = "base-gpui-kit") as usize
        + cfg!(feature = "base-bezel") as usize
        + cfg!(feature = "base-adabraka") as usize
        + cfg!(feature = "base-guise") as usize
        + cfg!(feature = "base-ratatui") as usize
        + cfg!(feature = "base-iced") as usize;
    assert!(
        bases <= 1,
        "gpui-forge-runtime: enable at most one base feature: \
         base-gpui-kit, base-bezel, base-adabraka, base-guise, base-ratatui or base-iced. \
         Use `default-features = false` when selecting a non-default base; \
         no base is valid for consumers that only need check/base/forge_spec."
    );
};

pub mod base;
pub mod check;
#[cfg(feature = "base-adabraka")]
compile_error!(
    "gpui-forge-runtime: the adabraka-ui base needs its own workspace — adabraka-ui's tree-sitter 0.25 hard-dep conflicts with gpui-kit's 0.26 via links (#95)"
);

#[cfg(any(
    feature = "base-gpui-kit",
    feature = "base-guise",
    feature = "base-bezel",
    feature = "base-ratatui",
    feature = "base-iced"
))]
pub mod render;

/// Headless document testing (#185) — the GPUI-free bases expose a
/// `Harness` that feeds events and reads state without a window.
#[cfg(any(feature = "base-ratatui", feature = "base-iced"))]
pub mod harness;

/// `forge drive` (#191) — the loopback automation socket and its client
/// helpers. Base-agnostic: a host of any base calls `drive::listen` and
/// answers `DriveMsg`s against its `ForgeView`. No sockets on wasm.
#[cfg(not(target_arch = "wasm32"))]
pub mod drive;

/// The rendered-node map — what painted per frame. `forge drive` reads it
/// for `tree`/`fire`. Pick mode will read the same truth for hit-testing.
pub mod rendered;

/// Iconify catalog browsing + vendoring — gpui-kit only (needs `http_client`).
#[cfg(feature = "base-gpui-kit")]
pub mod iconify;

pub use forge_spec;

/// Re-exported so `ForgeLibrary` adapters reach the emulator a
/// `term_pane` accessor returns without adding `forge-term` to their
/// own manifest (#194).
#[cfg(feature = "forge-term")]
pub use forge_term;

/// Rendered documents lay the element tree out recursively on the main
/// thread. Debug frames are fat enough that a ~20-deep document needs
/// ~10MB, past the default 8MB Linux stack. The main thread's stack is
/// fixed at exec time. Binaries that render `ForgeView` should call
/// this as their first statement: on Linux it re-execs once under
/// `ulimit -s 65536`. Skipped when `/proc/self/limits` already reports a
/// soft limit that high, and `FORGE_STACKED` guards against a re-exec
/// loop if the raise failed. No-op on other platforms.
pub fn ensure_main_stack() {
    #[cfg(target_os = "linux")]
    {
        const WANT: u64 = 64 * 1024 * 1024;
        if std::env::var_os("FORGE_STACKED").is_some() {
            return;
        }
        // `Max stack size` soft column — `unlimited` counts as raised. An
        // unreadable /proc falls through to the re-exec (harmless fork).
        let soft = std::fs::read_to_string("/proc/self/limits")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("Max stack size"))?
                    .split_whitespace()
                    .nth(3)
                    .map(str::to_owned)
            });
        match soft.as_deref() {
            Some("unlimited") => return,
            Some(v) if v.parse::<u64>().is_ok_and(|n| n >= WANT) => return,
            _ => {}
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let code = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!(
                "ulimit -s {} 2>/dev/null; exec \"$0\" \"$@\"",
                WANT / 1024
            ))
            .arg(exe)
            .args(std::env::args().skip(1))
            .env("FORGE_STACKED", "1")
            .status()
            .ok()
            .and_then(|s| s.code())
            .unwrap_or(1);
        std::process::exit(code);
    }
}
