#!/usr/bin/env python3
"""Release body from docs/release-notes/<version>.md + the install footer (used by release.yml, ci-release.md).

    python3 tools/release_notes.py v1.0.0             # prints the body; exit 1 when the notes are missing or empty
    python3 tools/release_notes.py v1.0.0 --github F  # appends `body<<…` to F ($GITHUB_OUTPUT)

The launcher shows only the part before the first `---` line (app/src/lib/notes.ts).
"""
import re
import sys
import uuid
from pathlib import Path

NOTES = Path(__file__).resolve().parent.parent / "docs/release-notes"
INSTALL = """Instalacja: Windows — `Blop.Launcher_*_x64-setup.exe` (SmartScreen: „Więcej informacji” → „Uruchom mimo to”);
Linux — w terminalu: `curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install-launcher.sh | bash`
(skrót w menu, aktualizuje się sam); albo ręcznie `.AppImage` / `.deb`."""


def body(version: str) -> str:
    version = version.removeprefix("refs/tags/").removeprefix("v")
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?", version):
        raise ValueError(f"not a version: {version}")
    path = NOTES / f"{version}.md"
    if not path.is_file():
        raise ValueError(f"missing {path.relative_to(NOTES.parent.parent)}")
    text = path.read_text(encoding="utf-8").strip()
    players = re.split(r"(?m)^---\s*$", text)[0]
    if not re.search(r"(?m)^- \S", players):
        raise ValueError(f"{path.name}: no `- item` for players before `---`")
    return f"{text}\n\n---\n\n{INSTALL}\n"


def main(argv: list[str]) -> int:
    if len(argv) not in (1, 3) or (len(argv) == 3 and argv[1] != "--github"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        text = body(argv[0])
    except ValueError as e:
        print(f"release notes: {e}", file=sys.stderr)
        return 1
    if len(argv) == 1:
        sys.stdout.buffer.write(text.encode())
        return 0
    end = f"EOF_{uuid.uuid4().hex}"
    with open(argv[2], "a", encoding="utf-8", newline="\n") as f:
        f.write(f"body<<{end}\n{text}{end}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
