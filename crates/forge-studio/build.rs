// `RUST_MIN_STACK` sizes spawned threads, but the main-thread reserve is a
// link-time PE field. `ForgeView::render_node` recurses with a large frame,
// and the MSVC default of 1 MiB overflows on real documents. Give the gpui
// binaries the same headroom the threads get.
fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os == "windows" && env == "msvc" {
        println!("cargo:rustc-link-arg=/STACK:67108864");
    } else if os == "windows" && env == "gnu" {
        println!("cargo:rustc-link-arg=-Wl,--stack,67108864");
    }

    // Embed every theme JSON so installed builds carry the catalog. The
    // filesystem lookup only sees a dev checkout — `CARGO_MANIFEST_DIR`
    // bakes the CI path into the binary.
    let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let themes_dir = root.join("../../themes");
    println!("cargo:rerun-if-changed={}", themes_dir.display());
    let mut table = String::from("pub static THEMES: &[&str] = &[\n");
    let mut entries: Vec<_> = std::fs::read_dir(&themes_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();
    for path in entries {
        let abs = std::fs::canonicalize(&path).unwrap();
        table.push_str(&format!("    include_str!(r\"{}\"),\n", abs.display()));
    }
    table.push_str("];\n");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("themes.rs"), table).unwrap();

    // The showcase and demo docs a `forge.Preview doc:` renders — keyed by
    // repo-relative path. Installed builds read them from the table. The
    // filesystem wins when the checkout is there so dev edits apply.
    let mut docs = String::from("pub static DOCS: &[(&str, &[u8])] = &[\n");
    for group in ["examples/showcases", "examples/demos", "examples/templates"] {
        let dir = root.join("../..").join(group);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("yaml"))
            .collect();
        files.sort();
        for path in files {
            let abs = std::fs::canonicalize(&path).unwrap();
            docs.push_str(&format!(
                "    (\"{}/{}\", include_bytes!(r\"{}\")),\n",
                group,
                path.file_name().unwrap().to_string_lossy(),
                abs.display()
            ));
        }
    }
    docs.push_str("];\n");

    // The bundled help library — `docs/**/*.md` recursively, keyed by
    // `docs/<relpath>`. The help browser materializes them under
    // `~/.gpui-forge/docs/` when no checkout is around.
    let docs_dir = root.join("../../docs");
    println!("cargo:rerun-if-changed={}", docs_dir.display());
    let mut help = String::from("pub static HELP: &[(&str, &[u8])] = &[\n");
    let mut stack = vec![docs_dir.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
                let abs = std::fs::canonicalize(&path).unwrap();
                let rel = path.strip_prefix(&docs_dir).unwrap().to_string_lossy();
                help.push_str(&format!(
                    "    (\"docs/{}\", include_bytes!(r\"{}\")),\n",
                    rel.replace('\\', "/"),
                    abs.display()
                ));
            }
        }
    }
    help.push_str("];\n");
    std::fs::write(out.join("docs.rs"), format!("{docs}{help}")).unwrap();
}
