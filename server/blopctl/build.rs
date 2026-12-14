//! The admin panel's page (server/panel, built by `npm run build`) is compiled in when it exists (ADR-0020 pt 4).
fn main() {
    println!("cargo::rustc-check-cfg=cfg(panel_dist)");
    println!("cargo::rerun-if-changed=../panel/dist");
    if std::path::Path::new("../panel/dist/index.html").exists() {
        println!("cargo::rustc-cfg=panel_dist");
    }
}
