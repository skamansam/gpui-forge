//! `cargo xtask` — the project's task runner (the matklad convention).
//! Wraps the base-matrix feature flags and per-base host builds so nobody
//! memorizes `--no-default-features --features base-<id>` incantations.

mod components;

use std::path::Path;
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn root() -> std::path::PathBuf {
    Path::new(ROOT).join("../..").canonicalize().unwrap()
}

/// `base:` ids shipped in `bases/*.base.yaml` — drives `host`/`check-bases`.
fn bases() -> Vec<String> {
    let dir = root().join("bases");
    let mut ids: Vec<String> = std::fs::read_dir(dir)
        .expect("bases/ directory")
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_string_lossy()
                .strip_suffix(".base.yaml")
                .map(str::to_owned)
        })
        .collect();
    ids.sort();
    ids
}

/// Feature flags selecting one base: gpui-kit is the default build, every
/// other base is `--no-default-features --features base-<id>`.
/// The `cargo clippy` argv for `check-base` — adabraka routes through its
/// nested-workspace manifest instead of the root's `compile_error` base guard.
fn check_base_cmd(base: &str) -> Vec<String> {
    if base == "adabraka" {
        // The nested host is a scaffold — verify it compiles, don't gate
        // warnings on staged widget helpers.
        return vec![
            "check".into(),
            "--manifest-path".into(),
            "hosts/adabraka/Cargo.toml".into(),
            "--all-targets".into(),
        ];
    }
    let mut cargo = vec!["clippy".into(), "-p".into(), "gpui-forge-runtime".into()];
    for f in base_flags(base) {
        cargo.push(f);
    }
    cargo.extend(["--".into(), "-D".into(), "warnings".into()]);
    cargo
}

fn base_flags(base: &str) -> Vec<String> {
    if base == "gpui-kit" {
        Vec::new()
    } else {
        vec![
            "--no-default-features".into(),
            "--features".into(),
            format!("base-{base}"),
        ]
    }
}

fn run(args: &[&str]) -> bool {
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root())
        .status()
        .expect("spawn cargo");
    status.success()
}

/// Prose files the STE gate never lints: vendored upstream trees and build
/// output. The AGENTS.md rule applies when a change touches a file, so the
/// gate lints each changed file in full — docs whole, sources through their
/// comments.
fn prose_excluded(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.starts_with("LICENSE")
        || name.starts_with("OFL")
        || name.starts_with("COPYING")
        || name.starts_with("NOTICE")
        || path == "scripts/ste-lint.py"
        || path.starts_with("styles/config/vocabularies/")
        || path.starts_with("vendor/")
        || path.starts_with("target/")
        || path.contains("/vendor/")
        || path.contains("node_modules")
}

/// `git <args>` as a list of changed paths — empty when the ref is absent, so a
/// clone with no `origin/main` still lints untracked files.
fn git_prose_files(args: &[&str]) -> Vec<String> {
    Command::new("git")
        .args(args)
        .current_dir(root())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// `xtask ste [base]` — `git diff <base>...HEAD` plus untracked files, then
/// `ste-comments.py` on the set: docs lint whole, sources lint through their
/// comments. A missing base ref degrades to untracked files only, so a fresh
/// clone with no origin/main still lints new docs.
fn ste(base: &str) -> bool {
    let mut files = git_prose_files(&[
        "diff",
        "--name-only",
        "--diff-filter=ACM",
        &format!("{base}...HEAD"),
    ]);
    files.extend(git_prose_files(&[
        "ls-files",
        "--others",
        "--exclude-standard",
    ]));
    files.retain(|f| !prose_excluded(f));
    files.sort();
    files.dedup();
    if files.is_empty() {
        println!("ste: no prose files changed");
        return true;
    }
    println!("ste: linting {} file(s): {}", files.len(), files.join(" "));
    for python in ["python3", "python"] {
        let status = Command::new(python)
            .arg("scripts/ste-comments.py")
            .args(&files)
            .current_dir(root())
            .status();
        match status {
            Ok(s) => return s.success(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => panic!("spawn {python}: {e}"),
        }
    }
    eprintln!("ste: no python3/python on PATH — the prose gate cannot run");
    false
}

fn usage() -> ! {
    eprintln!("cargo xtask — project tasks");
    eprintln!("  xtask build              workspace build (gpui-kit)");
    eprintln!("  xtask test               workspace tests");
    eprintln!("  xtask check              fmt + clippy -D warnings + ste (CI parity)");
    eprintln!("  xtask ci                 check + test");
    eprintln!("  xtask ste [base]         lint prose changed vs base (default origin/main)");
    eprintln!("  xtask studio             run Forge Studio");
    eprintln!("  xtask cli <args..>       run the `forge` binary");
    eprintln!("  xtask bases              list registered bases");
    eprintln!("  xtask host [base..]      build forge-preview[-<base>] (default: all)");
    eprintln!("  xtask example <doc>      run the base's render example");
    eprintln!("      [--base <id>]        (default gpui-kit)");
    eprintln!("  xtask check-base <base>  clippy the runtime under a base feature");
    eprintln!("  xtask check-bases        check-base for every registered base");
    eprintln!("  xtask schemas [--check]  regenerate site/static/schema/1.0/*.json");
    eprintln!("  xtask components         upstream-drift report (versions + components)");
    eprintln!("      [--check] [--format github] [--report <path>]");
    std::process::exit(2)
}

/// `xtask schemas` — regenerate the `.forge.yaml` JSON Schemas editors load
/// (`site/static/schema/1.0/<base>.json` + `generic.json`) via
/// `forge schema --yaml`. `--check` verifies they're current without writing.
fn schemas_cmd(args: &[String]) -> ! {
    let check = args.iter().any(|a| a == "--check");
    let out_dir = root().join("site/static/schema/1.0");
    let mut slugs: Vec<Option<String>> = bases().iter().cloned().map(Some).collect();
    slugs.push(None);

    let mut stale = Vec::new();
    for slug in &slugs {
        let name = slug.clone().unwrap_or_else(|| "generic".into());
        let mut forge = vec![
            "run".into(),
            "-q".into(),
            "-p".into(),
            "forge-cli".into(),
            "--".into(),
            "schema".into(),
            "--yaml".into(),
        ];
        if let Some(id) = slug {
            forge.extend(["--base".into(), id.clone()]);
        }
        let output = Command::new("cargo")
            .args(&forge)
            .current_dir(root())
            .output()
            .expect("spawn cargo");
        if !output.status.success() {
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
            std::process::exit(1);
        }
        let path = out_dir.join(format!("{name}.json"));
        if check {
            let current = std::fs::read(&path).unwrap_or_default();
            if current != output.stdout {
                stale.push(name);
            }
        } else {
            std::fs::create_dir_all(&out_dir).expect("schema output dir");
            std::fs::write(&path, &output.stdout).expect("write schema");
            println!("==> {}", path.display());
        }
    }
    // `site/static/themes.json` — the playground's theme editor reads the
    // bundled gpui-kit theme files through the site, same regeneration
    // contract as the schemas.
    let themes_path = root().join("site/static/themes.json");
    let mut files: Vec<serde_json::Value> = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(root().join("themes"))
        .expect("themes dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();
    for path in entries {
        let content = std::fs::read_to_string(&path).expect("read theme");
        let doc: serde_json::Value = serde_json::from_str(&content).expect("parse theme");
        files.push(serde_json::json!({
            "file": path.file_stem().unwrap().to_string_lossy(),
            "doc": doc,
        }));
    }
    let themes_json = serde_json::to_string(&files).expect("themes serialize");
    if check {
        if std::fs::read(&themes_path).unwrap_or_default() != themes_json.as_bytes() {
            stale.push("themes.json".into());
        }
    } else {
        std::fs::write(&themes_path, &themes_json).expect("write themes.json");
        println!("==> {}", themes_path.display());
    }
    if check && !stale.is_empty() {
        eprintln!(
            "schemas out of date: {} — run `cargo xtask schemas`",
            stale.join(", ")
        );
        std::process::exit(1);
    }
    std::process::exit(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("build") => {
            std::process::exit(!run(&["build", "--workspace"]) as i32);
        }
        Some("test") => {
            std::process::exit(!run(&["test", "--workspace"]) as i32);
        }
        Some("check") => {
            let ok = run(&["fmt", "--", "--check"])
                && run(&[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ])
                && ste("origin/main");
            std::process::exit(!ok as i32);
        }
        Some("ci") => {
            let ok = run(&["fmt", "--", "--check"])
                && run(&[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ])
                && ste("origin/main")
                && run(&["test", "--workspace"]);
            std::process::exit(!ok as i32);
        }
        Some("ste") => {
            let base = args.get(1).map(String::as_str).unwrap_or("origin/main");
            std::process::exit(!ste(base) as i32);
        }
        Some("studio") => {
            // Proof in Host needs the sibling forge-preview binary — a
            // `cargo run` on forge-studio alone never builds it.
            let mut ok = run(&["build", "-p", "forge-preview"]);
            ok &= run(&["run", "-p", "forge-studio"]);
            std::process::exit(!ok as i32);
        }
        Some("cli") | Some("forge") | Some("run") => {
            let mut cargo = vec!["run", "-p", "forge-cli", "--"];
            cargo.extend(args[1..].iter().map(String::as_str));
            std::process::exit(!run(&cargo) as i32);
        }
        Some("canvas") => {
            let base = args.get(1).cloned().unwrap_or_else(|| "gpui-kit".into());
            let flags = base_flags(&base);
            let mut cmd = vec![
                "build",
                "-p",
                "forge-web-canvas",
                "--release",
                "--target",
                "wasm32-unknown-unknown",
            ];
            cmd.extend(flags.iter().map(String::as_str));
            println!("==> canvas-{base}.wasm (needs wasm32 target + wasm-bindgen-cli)");
            std::process::exit(!run(&cmd) as i32);
        }
        Some("bases") => {
            for b in bases() {
                println!("{b}");
            }
        }
        Some("schemas") => schemas_cmd(&args[1..]),
        Some("components") | Some("drift") => components::run(&args[1..]),
        Some("host") => {
            let requested: Vec<&str> = args[1..].iter().map(String::as_str).collect();
            let targets: Vec<String> = if requested.is_empty() {
                bases()
            } else {
                requested.iter().map(|s| s.to_string()).collect()
            };
            let mut ok = true;
            for base in &targets {
                // Bases with a links-conflicting graph live in nested
                // workspaces — their host builds via their own manifest (#95).
                let flags = base_flags(base);
                let cargo = if base == "adabraka" {
                    vec!["build", "--manifest-path", "hosts/adabraka/Cargo.toml"]
                } else {
                    let mut cargo = vec!["build", "-p", "forge-preview"];
                    cargo.extend(flags.iter().map(String::as_str));
                    cargo
                };
                println!("==> forge-preview ({base})");
                ok &= run(&cargo);
            }
            std::process::exit(!ok as i32);
        }
        Some("example") => {
            let mut base = "gpui-kit".to_string();
            let mut doc = None;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--base" {
                    base = args.get(i + 1).cloned().unwrap_or_default();
                    i += 2;
                } else {
                    doc = Some(args[i].clone());
                    i += 1;
                }
            }
            let Some(doc) = doc else { usage() };
            let example = match base.as_str() {
                "guise" => "render_guise",
                _ => "render",
            };
            let mut cargo = vec!["run", "-p", "gpui-forge-runtime"];
            let flags = base_flags(&base);
            cargo.extend(flags.iter().map(String::as_str));
            cargo.extend(["--example", example, "--", &doc]);
            if base != "gpui-kit" && std::env::var_os("WSL_DISTRO_NAME").is_some() {
                eprintln!(
                    "hint: upstream gpui may reject WSLg's Wayland — try\n  env -u WAYLAND_DISPLAY LIBGL_ALWAYS_SOFTWARE=1 cargo xtask example {doc} --base {base}"
                );
            }
            std::process::exit(!run(&cargo) as i32);
        }
        Some("check-base") => {
            let Some(base) = args.get(1) else { usage() };
            let cargo = check_base_cmd(base);
            let argv: Vec<&str> = cargo.iter().map(String::as_str).collect();
            std::process::exit(!run(&argv) as i32);
        }
        Some("check-bases") => {
            let mut ok = true;
            for base in bases() {
                println!("==> {base}");
                let cargo = check_base_cmd(&base);
                let argv: Vec<&str> = cargo.iter().map(String::as_str).collect();
                ok &= run(&argv);
            }
            std::process::exit(!ok as i32);
        }
        _ => usage(),
    }
}
