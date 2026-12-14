//! Contract tests: the Rust types must read schemas/examples/* exactly as published by `blopctl pack` (ADR-0006).
//! A format change that breaks either side fails here and in tools/schemas.py.

use std::{fs, path::PathBuf};

use blop_core::packs::{self, Catalog, Manifest, TrustedKeys};

fn example(name: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../schemas/examples")
        .join(name);
    fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn keys() -> TrustedKeys {
    TrustedKeys::parse(std::str::from_utf8(&example("example-public-key.txt")).unwrap()).unwrap()
}

/// Deserialize → serialize must give back the same JSON value (no field silently dropped).
fn assert_roundtrip<T: serde::de::DeserializeOwned + serde::Serialize>(bytes: &[u8]) {
    let original: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    let typed: T = serde_json::from_slice(bytes).unwrap();
    assert_eq!(serde_json::to_value(&typed).unwrap(), original);
}

#[test]
fn example_key_id() {
    assert_eq!(keys().key_ids(), vec!["8e646969fad3880f".to_string()]);
}

#[test]
fn catalog_signature_and_chain() {
    let catalog_bytes = example("catalog.json");
    let catalog =
        packs::verify_catalog(&keys(), &catalog_bytes, &example("catalog.json.sig"), 0).unwrap();
    assert_eq!(catalog.serial, 42);
    let entry = &catalog.packs[0];
    let manifest = packs::verify_manifest(entry, &example("manifest.json")).unwrap();
    assert_eq!(manifest.memory.min_mb, 4096);
    assert_eq!(
        manifest
            .files
            .iter()
            .filter(|f| f.optional.is_some())
            .count(),
        2
    );
}

#[test]
fn rejects_tampering_rollback_and_unknown_keys() {
    let catalog_bytes = example("catalog.json");
    let sig = example("catalog.json.sig");
    let tampered = String::from_utf8(catalog_bytes.clone())
        .unwrap()
        .replace("\"serial\": 42", "\"serial\": 43");
    let err = packs::verify_catalog(&keys(), tampered.as_bytes(), &sig, 0).unwrap_err();
    assert_eq!(err.code(), "signature");

    let err = packs::verify_catalog(&keys(), &catalog_bytes, &sig, 43).unwrap_err();
    assert!(matches!(
        err,
        blop_core::Error::Rollback { got: 42, seen: 43 }
    ));
    assert_eq!(err.code(), "rollback");

    let other = TrustedKeys::parse("SvmJAxTjlGyf9xPHi+y1qCZhtiolOzfDZkhSy962Ykw=").unwrap();
    assert_eq!(
        packs::verify_catalog(&other, &catalog_bytes, &sig, 0)
            .unwrap_err()
            .code(),
        "signature"
    );
}

#[test]
fn manifest_hash_mismatch() {
    let catalog: Catalog = serde_json::from_slice(&example("catalog.json")).unwrap();
    let mut manifest = example("manifest.json");
    manifest[10] ^= 1;
    assert_eq!(
        packs::verify_manifest(&catalog.packs[0], &manifest)
            .unwrap_err()
            .code(),
        "hash"
    );
}

#[test]
fn examples_roundtrip() {
    assert_roundtrip::<Catalog>(&example("catalog.json"));
    assert_roundtrip::<Manifest>(&example("manifest.json"));
    assert_roundtrip::<packs::CatalogSignature>(&example("catalog.json.sig"));
}

#[test]
fn relative_asset_urls_resolve_against_the_catalog() {
    use blop_core::packs::resolve_url;
    let base = "https://packs.example.com/catalog.json";
    assert_eq!(
        resolve_url(base, "packs/a/1.0.0/manifest.json"),
        "https://packs.example.com/packs/a/1.0.0/manifest.json"
    );
    assert_eq!(
        resolve_url(base, "https://cdn.example.com/x.png"),
        "https://cdn.example.com/x.png"
    );
}

#[test]
fn damaged_settings_are_reported_not_reset() {
    let dir = tempfile::tempdir().unwrap();
    let paths = blop_core::paths::Paths::new(dir.path());
    std::fs::write(paths.settings_file(), b"{ broken").unwrap();
    assert!(blop_core::settings::Settings::load_checked(&paths).is_err());
    assert_eq!(std::fs::read(paths.settings_file()).unwrap(), b"{ broken");
}

#[test]
fn catalog_with_announcements_parses() {
    let json = r#"{"schemaVersion":1,"serial":3,"published":"2026-12-12T12:00:00Z","authServer":"https://auth.test",
      "announcements":[
        {"id":"a-1","level":"important","text":{"pl":"Restart","en":"Restart"},"published":"2026-12-12T12:00:00Z","until":"2026-12-13T12:00:00Z"},
        {"id":"release-demo-1-1-0","level":"info","text":"Nowa wersja","packId":"demo","url":"https://example.com","published":"2026-12-12T11:00:00Z"}
      ],"packs":[]}"#;
    let c: blop_core::packs::Catalog = serde_json::from_str(json).unwrap();
    assert_eq!(c.announcements.len(), 2);
    assert_eq!(
        c.announcements[0].level,
        blop_core::packs::AnnouncementLevel::Important
    );
    assert_eq!(c.announcements[1].pack_id.as_deref(), Some("demo"));
    assert_eq!(c.announcements[0].text.get("en"), "Restart");
    // Older catalogs without the field still parse.
    let old: blop_core::packs::Catalog = serde_json::from_str(
        r#"{"schemaVersion":1,"serial":1,"published":"x","authServer":"https://a","packs":[]}"#,
    )
    .unwrap();
    assert!(old.announcements.is_empty());
}

/// F-49: the built-in icon `iconItem` is read (0.9.1) and survives a round trip; old catalogs have none.
#[test]
fn catalog_icon_item() {
    let mut v: serde_json::Value = serde_json::from_slice(&example("catalog.json")).unwrap();
    assert!(
        serde_json::from_value::<Catalog>(v.clone()).unwrap().packs[0]
            .icon_item
            .is_none()
    );
    v["packs"][0]["iconItem"] = "sword-gold".into();
    let c: Catalog = serde_json::from_value(v).unwrap();
    assert_eq!(c.packs[0].icon_item.as_deref(), Some("sword-gold"));
    assert_roundtrip::<Catalog>(&serde_json::to_vec(&c).unwrap());
}
