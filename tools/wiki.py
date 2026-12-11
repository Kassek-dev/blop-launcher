#!/usr/bin/env python3
"""Blop Launcher wiki tool.

Usage:
  python3 tools/wiki.py check                       Validate all wiki pages
  python3 tools/wiki.py index                       Regenerate index in wiki/README.md and wiki/GRAPH.md
  python3 tools/wiki.py new <folder> <id> "<Title>" [--adr]
                                                    Create a page from template

No third-party dependencies. Frontmatter format is restricted: `key: value` or `key: [a, b]`.
"""
from __future__ import annotations

import datetime as dt
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WIKI = ROOT / "wiki"
TEMPLATES = WIKI / "_templates"
META_FILES = {"README.md", "CONVENTIONS.md", "GRAPH.md"}

FOLDER_CATEGORY = {
    "01-project": "project",
    "01-project/decisions": "decision",
    "02-minecraft": "minecraft",
    "03-modding": "modding",
    "04-launcher": "launcher",
    "05-design": "design",
    "06-tech": "tech",
    "07-product": "product",
    "08-architecture": "architecture",
}
PAGE_STATUSES = {"stub", "draft", "verified"}
ADR_STATUSES = {"proposed", "accepted", "rejected", "superseded"}
REQUIRED = ["id", "title", "category", "status", "updated", "depends_on", "related", "sources"]
LIST_FIELDS = {"depends_on", "related", "sources"}
REQUIRED_SECTIONS_PAGE = ["Kontekst", "Szczegóły", "Wpływ na launcher", "Otwarte pytania", "Powiązane"]
REQUIRED_SECTIONS_ADR = ["Kontekst", "Opcje", "Decyzja", "Konsekwencje", "Powiązane"]
STATUS_ICON = {"stub": "⚪", "draft": "🟡", "verified": "🟢",
               "proposed": "🟡", "accepted": "🟢", "rejected": "🔴", "superseded": "⚫"}

INDEX_START = "<!-- INDEX:START -->"
INDEX_END = "<!-- INDEX:END -->"
LINK_RE = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")


@dataclass
class Page:
    path: Path
    meta: dict
    body: str
    errors: list[str] = field(default_factory=list)

    @property
    def rel(self) -> str:
        return self.path.relative_to(WIKI).as_posix()

    @property
    def folder(self) -> str:
        return self.path.parent.relative_to(WIKI).as_posix()


def parse_frontmatter(text: str) -> tuple[dict | None, str]:
    if not text.startswith("---\n"):
        return None, text
    end = text.find("\n---", 4)
    if end == -1:
        return None, text
    raw, body = text[4:end], text[end + 4:].lstrip("\n")
    meta: dict = {}
    for line in raw.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if ":" not in line:
            continue
        key, val = line.split(":", 1)
        key, val = key.strip(), val.strip()
        if val.startswith("[") and val.endswith("]"):
            inner = val[1:-1].strip()
            meta[key] = [v.strip().strip("'\"") for v in inner.split(",") if v.strip()] if inner else []
        else:
            meta[key] = val.strip("'\"")
    return meta, body


def load_pages() -> list[Page]:
    pages = []
    for p in sorted(WIKI.rglob("*.md")):
        rel = p.relative_to(WIKI)
        if rel.parts[0].startswith("_") or rel.name in META_FILES or "mockups" in rel.parts:
            continue
        meta, body = parse_frontmatter(p.read_text(encoding="utf-8"))
        page = Page(p, meta or {}, body)
        if meta is None:
            page.errors.append("brak frontmatter")
        pages.append(page)
    return pages


def check(pages: list[Page]) -> int:
    ids: dict[str, Page] = {}
    for pg in pages:
        pid = pg.meta.get("id")
        if pid:
            if pid in ids:
                pg.errors.append(f"duplikat id '{pid}' (także {ids[pid].rel})")
            ids[pid] = pg
    warnings: list[str] = []
    for pg in pages:
        m = pg.meta
        if not m:
            continue
        for k in REQUIRED:
            if k not in m:
                pg.errors.append(f"brak pola '{k}'")
        for k in LIST_FIELDS & m.keys():
            if not isinstance(m[k], list):
                pg.errors.append(f"pole '{k}' musi być listą [..]")
        if m.get("id") and m["id"] != pg.path.stem:
            pg.errors.append(f"id '{m['id']}' != nazwa pliku '{pg.path.stem}'")
        expected_cat = FOLDER_CATEGORY.get(pg.folder)
        if expected_cat is None:
            pg.errors.append(f"nieznany folder '{pg.folder}' (zob. CONVENTIONS.md)")
        elif m.get("category") != expected_cat:
            pg.errors.append(f"category '{m.get('category')}' != '{expected_cat}' dla folderu {pg.folder}")
        is_adr = m.get("category") == "decision"
        allowed = ADR_STATUSES if is_adr else PAGE_STATUSES
        if m.get("status") not in allowed:
            pg.errors.append(f"status '{m.get('status')}' spoza {sorted(allowed)}")
        if m.get("updated") and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", m["updated"]):
            pg.errors.append("updated musi mieć format YYYY-MM-DD")
        for k in ("depends_on", "related"):
            for ref in m.get(k, []) if isinstance(m.get(k), list) else []:
                if ref not in ids:
                    pg.errors.append(f"{k}: nieistniejąca strona '{ref}'")
                elif ref == m.get("id"):
                    pg.errors.append(f"{k}: strona odwołuje się do siebie")
        headings = set(re.findall(r"^##\s+(.+?)\s*$", pg.body, re.M))
        for sec in REQUIRED_SECTIONS_ADR if is_adr else REQUIRED_SECTIONS_PAGE:
            if sec not in headings:
                pg.errors.append(f"brak sekcji '## {sec}'")
        for link in LINK_RE.findall(pg.body):
            if re.match(r"^[a-z]+:", link) or link.startswith("#"):
                continue
            target = (pg.path.parent / link.split("#", 1)[0]).resolve()
            if not target.exists():
                pg.errors.append(f"martwy link '{link}'")
        # every depends_on/related should be linked in body
        linked_stems = {Path(l.split("#", 1)[0]).stem for l in LINK_RE.findall(pg.body)}
        for k in ("depends_on", "related"):
            for ref in m.get(k, []) if isinstance(m.get(k), list) else []:
                if ref in ids and ref not in linked_stems:
                    warnings.append(f"{pg.rel}: '{ref}' z {k} nie jest podlinkowane w treści")
        if m.get("status") == "verified" and not m.get("sources"):
            pg.errors.append("status verified wymaga niepustego 'sources'")

    total_err = 0
    for pg in pages:
        for e in pg.errors:
            print(f"BŁĄD  {pg.rel}: {e}")
            total_err += 1
    for w in warnings:
        print(f"UWAGA {w}")
    stats: dict[str, int] = {}
    for pg in pages:
        stats[pg.meta.get("status", "?")] = stats.get(pg.meta.get("status", "?"), 0) + 1
    summary = ", ".join(f"{k}: {v}" for k, v in sorted(stats.items()))
    print(f"\n{len(pages)} stron ({summary}); błędy: {total_err}, uwagi: {len(warnings)}")
    return 1 if total_err else 0


def build_index(pages: list[Page]) -> None:
    by_id = {p.meta.get("id"): p for p in pages if p.meta.get("id")}
    used_by: dict[str, list[str]] = {i: [] for i in by_id}
    for p in pages:
        for d in p.meta.get("depends_on", []) or []:
            if d in used_by:
                used_by[d].append(p.meta["id"])

    def link(pid: str) -> str:
        pg = by_id.get(pid)
        return f"[{pid}]({pg.rel})" if pg else pid

    lines = [INDEX_START, "", "_Sekcja generowana przez `python3 tools/wiki.py index` — nie edytuj ręcznie._", ""]
    for folder, cat in FOLDER_CATEGORY.items():
        group = [p for p in pages if p.folder == folder]
        if not group:
            continue
        lines += [f"### `{folder}/` — {cat}", "",
                  "| Strona | Status | Zależy od | Używane przez |",
                  "|--------|--------|-----------|---------------|"]
        for p in group:
            m = p.meta
            st = m.get("status", "?")
            deps = ", ".join(link(d) for d in m.get("depends_on", []) or []) or "—"
            used = ", ".join(link(u) for u in sorted(used_by.get(m.get("id"), []))) or "—"
            lines.append(f"| [{m.get('title', p.path.stem)}]({p.rel}) | {STATUS_ICON.get(st, '')} {st} | {deps} | {used} |")
        lines.append("")
    lines.append(INDEX_END)
    block = "\n".join(lines)

    readme = WIKI / "README.md"
    text = readme.read_text(encoding="utf-8")
    if INDEX_START in text and INDEX_END in text:
        pre, rest = text.split(INDEX_START, 1)
        post = rest.split(INDEX_END, 1)[1]
        text = pre + block + post
    else:
        text = text.rstrip() + "\n\n## Indeks stron\n\n" + block + "\n"
    readme.write_text(text, encoding="utf-8")

    def node(pid: str) -> str:
        return re.sub(r"[^A-Za-z0-9_]", "_", pid)

    g = ["# Graf zależności wiki", "",
         "_Generowany przez `python3 tools/wiki.py index`. Strzałka A → B oznacza: A zależy od B (`depends_on`)._",
         "", "```mermaid", "graph LR"]
    for folder, cat in FOLDER_CATEGORY.items():
        group = [p for p in pages if p.folder == folder and p.meta.get("id")]
        if not group:
            continue
        g.append(f"  subgraph {node(cat)}[{folder}]")
        for p in group:
            g.append(f"    {node(p.meta['id'])}[\"{p.meta['id']}\"]")
        g.append("  end")
    for p in pages:
        for d in p.meta.get("depends_on", []) or []:
            if d in by_id:
                g.append(f"  {node(p.meta['id'])} --> {node(d)}")
    g += ["```", ""]
    (WIKI / "GRAPH.md").write_text("\n".join(g), encoding="utf-8")
    print(f"Zaktualizowano wiki/README.md i wiki/GRAPH.md ({len(pages)} stron)")


def new_page(folder: str, pid: str, title: str, adr: bool) -> int:
    folder = folder.strip("/")
    if folder.startswith("wiki/"):
        folder = folder[5:]
    cat = FOLDER_CATEGORY.get(folder)
    if cat is None:
        print(f"Nieznany folder '{folder}'. Dozwolone: {', '.join(FOLDER_CATEGORY)}")
        return 1
    target = WIKI / folder / f"{pid}.md"
    if target.exists():
        print(f"Strona już istnieje: {target.relative_to(ROOT)}")
        return 1
    tpl = (TEMPLATES / ("adr.md" if adr or cat == "decision" else "page.md")).read_text(encoding="utf-8")
    content = (tpl.replace("{{id}}", pid).replace("{{title}}", title)
               .replace("{{category}}", cat).replace("{{date}}", dt.date.today().isoformat()))
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content, encoding="utf-8")
    print(f"Utworzono {target.relative_to(ROOT)}")
    return 0


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[1] in {"-h", "--help"}:
        print(__doc__)
        return 0
    cmd = argv[1]
    if cmd == "check":
        return check(load_pages())
    if cmd == "index":
        build_index(load_pages())
        return 0
    if cmd == "new":
        args = [a for a in argv[2:] if a != "--adr"]
        if len(args) != 3:
            print('Użycie: wiki.py new <folder> <id> "<Tytuł>" [--adr]')
            return 1
        return new_page(args[0], args[1], args[2], "--adr" in argv)
    print(f"Nieznana komenda '{cmd}'")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
