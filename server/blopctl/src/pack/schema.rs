//! JSON Schema validation with the repository's contracts (schemas/), built into the binary.

use anyhow::{Result, anyhow, bail};
use serde_json::Value;

const BASE: &str = "https://blop.invalid/schemas/";
const FILES: [(&str, &str); 5] = [
    (
        "common",
        include_str!("../../../../schemas/common.schema.json"),
    ),
    (
        "catalog",
        include_str!("../../../../schemas/catalog.schema.json"),
    ),
    (
        "manifest",
        include_str!("../../../../schemas/manifest.schema.json"),
    ),
    (
        "signature",
        include_str!("../../../../schemas/signature.schema.json"),
    ),
    (
        "pack-source",
        include_str!("../../../../schemas/pack-source.schema.json"),
    ),
];

pub struct Schemas {
    validators: Vec<(&'static str, jsonschema::Validator)>,
}

impl Schemas {
    pub fn load() -> Result<Self> {
        let mut registry = jsonschema::Registry::new();
        let mut parsed = Vec::new();
        for (name, text) in FILES {
            let v: Value = serde_json::from_str(text)?;
            registry = registry
                .add(format!("{BASE}{name}.schema.json"), v.clone())
                .map_err(|e| anyhow!("schema {name}: {e}"))?;
            parsed.push((name, v));
        }
        // The CLI lives briefly; the prepared registry is borrowed by every validator.
        let registry: &'static _ = Box::leak(Box::new(
            registry.prepare().map_err(|e| anyhow!("schemas: {e}"))?,
        ));
        let mut validators = Vec::new();
        for (name, v) in parsed.into_iter().filter(|(n, _)| *n != "common") {
            let val = jsonschema::options()
                .with_registry(registry)
                .should_validate_formats(true)
                .build(&v)
                .map_err(|e| anyhow!("schema {name}: {e}"))?;
            validators.push((name, val));
        }
        Ok(Self { validators })
    }

    /// Error listing every violation.
    pub fn assert(&self, name: &str, value: &Value, label: &str) -> Result<()> {
        let v = self
            .validators
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
            .ok_or_else(|| anyhow!("schema {name} not found"))?;
        let errs: Vec<String> = v
            .iter_errors(value)
            .map(|e| {
                let p = e.instance_path().to_string();
                format!("  {} {e}", if p.is_empty() { "/" } else { &p })
            })
            .collect();
        if !errs.is_empty() {
            bail!(
                "{label} does not match schemas/{name}.schema.json:\n{}",
                errs.join("\n")
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_signature_and_example_catalog() {
        let s = Schemas::load().unwrap();
        let sig = serde_json::json!({"alg": "ed25519", "keyId": "0123456789abcdef", "sig": format!("{}==", "A".repeat(86))});
        s.assert("signature", &sig, "sig").unwrap();
        assert!(
            s.assert("signature", &serde_json::json!({"alg": "rsa"}), "sig")
                .is_err()
        );
        let cat: Value =
            serde_json::from_str(include_str!("../../../../schemas/examples/catalog.json"))
                .unwrap();
        s.assert("catalog", &cat, "catalog").unwrap();
    }
}
