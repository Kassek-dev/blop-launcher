#!/usr/bin/env python3
"""Walidacja schematów JSON i przykładów w schemas/ (uruchamiane lokalnie i w CI).

    python3 tools/schemas.py check

Sprawdza: poprawność schematów (draft 2020-12), zgodność przykładów ze schematami,
sha256 manifestu wskazanego w katalogu oraz podpis Ed25519 katalogu (jeśli dostępny `node`).
"""
import hashlib, json, subprocess, sys, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCHEMAS = ROOT / "schemas"
EX = SCHEMAS / "examples"

PAIRS = [  # (przykład, schemat)
    ("catalog.json", "catalog.schema.json"),
    ("catalog.json.sig", "signature.schema.json"),
    ("manifest.json", "manifest.schema.json"),
    ("instance.json", "instance.schema.json"),
    ("settings.json", "launcher-settings.schema.json"),
    ("pack.toml", "pack-source.schema.json"),
    ("local-pack.json", "local-pack.schema.json"),
    ("shared-pack.json", "shared-pack.schema.json"),
]


def load(p: Path):
    return tomllib.loads(p.read_text()) if p.suffix == ".toml" else json.loads(p.read_text())


def main() -> int:
    try:
        from jsonschema import Draft202012Validator
        from referencing import Registry, Resource
    except ImportError:
        print("Brak pakietu jsonschema (pip install jsonschema)")
        return 2

    schemas = {p.name: json.loads(p.read_text()) for p in SCHEMAS.glob("*.schema.json")}
    registry = Registry().with_resources(
        (s["$id"], Resource.from_contents(s)) for s in schemas.values()
    )
    errors = 0
    for name, s in schemas.items():
        try:
            Draft202012Validator.check_schema(s)
        except Exception as e:  # noqa: BLE001
            print(f"BŁĄD schemat {name}: {e}")
            errors += 1

    for ex, sch in PAIRS:
        v = Draft202012Validator(schemas[sch], registry=registry,
                                 format_checker=Draft202012Validator.FORMAT_CHECKER)
        for err in v.iter_errors(load(EX / ex)):
            print(f"BŁĄD {ex}: {'/'.join(map(str, err.absolute_path))}: {err.message}")
            errors += 1

    catalog_bytes = (EX / "catalog.json").read_bytes()
    catalog = json.loads(catalog_bytes)
    man = catalog["packs"][0]["manifest"]
    mb = (EX / "manifest.json").read_bytes()
    if hashlib.sha256(mb).hexdigest() != man["sha256"] or len(mb) != man["size"]:
        print("BŁĄD: sha256/size manifestu nie zgadza się z katalogiem")
        errors += 1

    pub = (EX / "example-public-key.txt").read_text().split("\n")[1].strip()
    sig = json.loads((EX / "catalog.json.sig").read_text())["sig"]
    js = (
        "const c=require('crypto'),fs=require('fs');"
        "const raw=Buffer.from(process.argv[1],'base64');"
        "const k=c.createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),raw]),format:'der',type:'spki'});"
        "process.exit(c.verify(null,fs.readFileSync(process.argv[3]),k,Buffer.from(process.argv[2],'base64'))?0:1)"
    )
    try:
        r = subprocess.run(["node", "-e", js, pub, sig, str(EX / "catalog.json")])
        if r.returncode != 0:
            print("BŁĄD: podpis catalog.json.sig nieprawidłowy")
            errors += 1
    except FileNotFoundError:
        print("uwaga: brak node — pominięto weryfikację podpisu")

    print(f"{len(schemas)} schematów, {len(PAIRS)} przykładów; błędy: {errors}")
    return 1 if errors else 0


if __name__ == "__main__":
    if sys.argv[1:] != ["check"]:
        print(__doc__)
        sys.exit(2)
    sys.exit(main())
