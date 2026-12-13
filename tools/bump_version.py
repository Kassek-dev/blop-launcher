#!/usr/bin/env python3
"""Project version (launcher + blopctl, ADR-0011: one version) in one place per file (ci-release.md).

    python3 tools/bump_version.py 0.2.0     # sets the version everywhere (then commit + tag v0.2.0)
    python3 tools/bump_version.py --check v0.2.0   # CI: tag matches every file (exit 1 otherwise)
    python3 tools/bump_version.py --show     # prints the versions found
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO = ROOT / "app/Cargo.toml"
LOCK = ROOT / "app/Cargo.lock"
PACKAGE = ROOT / "app/package.json"
PACKAGE_LOCK = ROOT / "app/package-lock.json"
TAURI = ROOT / "app/src-tauri/tauri.conf.json"
SEMVER = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$")
CRATES = ("blop-core", "blop-launcher")
CTL = ROOT / "server/blopctl/Cargo.toml"
CTL_LOCK = ROOT / "server/blopctl/Cargo.lock"
CTL_CRATES = ("blopctl", "blop-core")


def read() -> dict[str, str]:
    cargo = re.search(r'(?m)^\[workspace\.package\][^\[]*?^version = "([^"]+)"', CARGO.read_text())
    lock = LOCK.read_text()
    found = {
        "Cargo.toml": cargo.group(1) if cargo else "?",
        "package.json": json.loads(PACKAGE.read_text())["version"],
        "package-lock.json": json.loads(PACKAGE_LOCK.read_text())["version"],
        "tauri.conf.json": json.loads(TAURI.read_text())["version"],
    }
    for crate in CRATES:
        m = re.search(rf'name = "{crate}"\nversion = "([^"]+)"', lock)
        found[f"Cargo.lock:{crate}"] = m.group(1) if m else "?"
    ctl = re.search(r'(?ms)^\[package\][^\[]*?^version = "([^"]+)"', CTL.read_text())
    found["blopctl/Cargo.toml"] = ctl.group(1) if ctl else "?"
    ctl_lock = CTL_LOCK.read_text()
    for crate in CTL_CRATES:
        m = re.search(rf'name = "{crate}"\nversion = "([^"]+)"', ctl_lock)
        found[f"blopctl/Cargo.lock:{crate}"] = m.group(1) if m else "?"
    return found


def write(version: str) -> None:
    text = CARGO.read_text()
    text = re.sub(r'(?ms)(^\[workspace\.package\][^\[]*?^version = ")[^"]+(")', rf"\g<1>{version}\2", text, count=1)
    CARGO.write_text(text)
    lock = LOCK.read_text()
    for crate in CRATES:
        lock = re.sub(rf'(name = "{crate}"\nversion = ")[^"]+(")', rf"\g<1>{version}\2", lock)
    LOCK.write_text(lock)
    text = CTL.read_text()
    text = re.sub(r'(?ms)(^\[package\][^\[]*?^version = ")[^"]+(")', rf"\g<1>{version}\2", text, count=1)
    CTL.write_text(text)
    lock = CTL_LOCK.read_text()
    for crate in CTL_CRATES:
        lock = re.sub(rf'(name = "{crate}"\nversion = ")[^"]+(")', rf"\g<1>{version}\2", lock)
    CTL_LOCK.write_text(lock)
    for path in (PACKAGE, TAURI):
        data = json.loads(path.read_text())
        data["version"] = version
        path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    data = json.loads(PACKAGE_LOCK.read_text())
    data["version"] = version
    data["packages"][""]["version"] = version
    PACKAGE_LOCK.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")


def main(argv: list[str]) -> int:
    if argv[:1] == ["--show"]:
        for k, v in read().items():
            print(f"{k:28} {v}")
        return 0
    if argv[:1] == ["--check"] and len(argv) == 2:
        want = argv[1].removeprefix("refs/tags/").removeprefix("v")
        bad = {k: v for k, v in read().items() if v != want}
        for k, v in bad.items():
            print(f"version mismatch: {k} = {v}, tag = {want}", file=sys.stderr)
        return 1 if bad else 0
    if len(argv) == 1 and SEMVER.match(argv[0].removeprefix("v")):
        write(argv[0].removeprefix("v"))
        for k, v in read().items():
            print(f"{k:28} {v}")
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
