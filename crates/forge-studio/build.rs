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
}
