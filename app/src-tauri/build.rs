// Build-time configuration (ci-release.md):
//   BLOP_CATALOG_URL      catalog address (default: dev stack https://packs.localhost/catalog.json)
//   BLOP_CATALOG_PUBKEYS  trusted catalog keys, base64 raw Ed25519, comma-separated
// Dev convenience: without BLOP_CATALOG_PUBKEYS the key from `server/dev.sh pack keygen` in server/data/secrets is used.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-env-changed=BLOP_CATALOG_URL");
    println!("cargo:rerun-if-env-changed=BLOP_CATALOG_PUBKEYS");
    let dev_pub =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/data/secrets/catalog-signing.pub");
    println!("cargo:rerun-if-changed={}", dev_pub.display());

    let url = env::var("BLOP_CATALOG_URL")
        .unwrap_or_else(|_| "https://packs.localhost/catalog.json".into());
    let keys = env::var("BLOP_CATALOG_PUBKEYS")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .unwrap_or_else(|| {
            fs::read_to_string(&dev_pub)
                .map(|t| {
                    t.lines()
                        .filter(|l| !l.starts_with('#'))
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default()
        });
    println!("cargo:rustc-env=BLOP_CATALOG_URL={url}");
    println!("cargo:rustc-env=BLOP_CATALOG_PUBKEYS={}", keys.trim());

    tauri_build::build()
}
