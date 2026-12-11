# Konwencje wiki

Obowiązują dla każdej strony w `wiki/` (poza plikami meta: `README.md`, `CONVENTIONS.md`, `GRAPH.md`,
katalogiem `_templates/`). Zgodność sprawdza `python3 tools/wiki.py check`.

## 1. Plik i identyfikator

- Jedna strona = jeden temat. Nazwa pliku w `kebab-case`, np. `modrinth-api.md`.
- `id` w frontmatterze **musi** być równe nazwie pliku bez `.md` i unikalne w całej wiki.
- Prefiksy ułatwiające orientację: `mc-` (vanilla Minecraft), `ADR-NNNN` (decyzje). Reszta bez prefiksu.
- Strona leży w folderze swojej kategorii:

| Folder | `category` | Zawartość |
|--------|-----------|-----------|
| `01-project/` | `project` | wizja, wymagania, słownik |
| `01-project/decisions/` | `decision` | ADR — zapis decyzji |
| `02-minecraft/` | `minecraft` | vanilla: wersje, pliki, Java, uruchamianie, konta |
| `03-modding/` | `modding` | loadery, API platform modów, formaty paczek |
| `04-launcher/` | `launcher` | mechanizmy launchera (sync, ustawienia, self-update) |
| `05-design/` | `design` | referencje, design system, makiety |
| `06-tech/` | `tech` | technologie, biblioteki, porównania |
| `07-product/` | `product` | widoki, funkcjonalności, MVP |
| `08-architecture/` | `architecture` | architektura aplikacji i serwera |

## 2. Frontmatter

Format ograniczony (parsowany bez biblioteki YAML): `klucz: wartość` albo `klucz: [a, b, c]`.

```yaml
---
id: modrinth-api
title: Modrinth API
category: modding
status: draft
updated: 2026-12-11
depends_on: [mod-loaders]
related: [curseforge-api, modpack-formats]
sources: [https://docs.modrinth.com/api/]
---
```

| Pole | Znaczenie |
|------|-----------|
| `depends_on` | strony, które trzeba znać, żeby zrozumieć tę (twarda zależność, buduje graf) |
| `related` | luźne powiązania (zobacz też) |
| `sources` | URL-e / odnośniki do źródeł; pusta lista = wiedza z pamięci modelu → status max `draft` |
| `status` | strony: `stub` · `draft` · `verified`; ADR: `proposed` · `accepted` · `rejected` · `superseded` |
| `updated` | data ostatniej merytorycznej zmiany `YYYY-MM-DD` |

## 3. Sekcje (w tej kolejności)

```markdown
# Tytuł

> **TL;DR:** 1–3 zdania: co to jest i co z tego wynika dla launchera.

## Kontekst          — dlaczego ten temat jest ważny dla projektu
## Szczegóły         — fakty, formaty, endpointy, przykłady (podsekcje ###)
## Wpływ na launcher — konkretne wnioski / wymagania implementacyjne (lista)
## Otwarte pytania   — lista `- [ ]`; zamknięte → `- [x]` + odpowiedź lub link do ADR
## Powiązane         — linki do stron z depends_on/related + krótki opis relacji
```

ADR ma własny układ (zob. `_templates/adr.md`): Kontekst → Opcje → Decyzja → Konsekwencje → Powiązane.

## 4. Linkowanie

- Linki między stronami — **relatywne ścieżki markdown**, np. `[Modrinth API](../03-modding/modrinth-api.md)`.
- Każda strona z `depends_on`/`related` musi mieć do nich link w sekcji „Powiązane”.
- Odwołania do wymagań: `R-01`…, do funkcji: `F-01`…, do decyzji: `ADR-0001` — zawsze jako link.
- Fakty niezweryfikowane oznaczaj `⚠️ do weryfikacji`.

## 5. Cykl życia strony

1. `stub` — szkielet z pytaniami (tworzony gdy wiemy, że temat będzie potrzebny).
2. `draft` — treść gotowa, ale nie wszystko potwierdzone w źródłach.
3. `verified` — kluczowe fakty sprawdzone, `sources` uzupełnione.
4. Po każdej zmianie: `python3 tools/wiki.py index && python3 tools/wiki.py check`.
