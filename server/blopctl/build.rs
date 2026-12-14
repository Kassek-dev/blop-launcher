//! The admin panel's page (server/panel, built by `npm run build`) is compiled in when it exists (ADR-0020 pt 4).
use std::path::Path;

fn watch(dir: &Path) {
    // Every file: include_dir does not tell cargo, and vite replaces files with new hashed names.
    println!("cargo::rerun-if-changed={}", dir.display());
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            watch(&p);
        } else {
            println!("cargo::rerun-if-changed={}", p.display());
        }
    }
}

fn main() {
    println!("cargo::rustc-check-cfg=cfg(panel_dist)");
    let dist = Path::new("../panel/dist");
    watch(dist);
    println!("cargo::rerun-if-env-changed=BLOPCTL_REQUIRE_PANEL");
    if dist.join("index.html").exists() {
        println!("cargo::rustc-cfg=panel_dist");
    } else if std::env::var_os("BLOPCTL_REQUIRE_PANEL").is_some() {
        // Release builds: a blopctl without its panel page must not ship.
        panic!("server/panel/dist is missing: run `npm ci && npm run build` in server/panel first");
    }
}
