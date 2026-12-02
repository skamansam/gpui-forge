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
}
