---
name: wiki
description: Create or update a page in the Blop Launcher wiki (wiki/) following the project conventions - frontmatter, fixed sections, cross-links, then regenerate index and validate. Use whenever knowledge about Minecraft, modding, launcher mechanics, design, tech, product or architecture should be recorded, or when the user says "dodaj do wiki", "zapisz w wiki", "zaktualizuj stronę wiki", "/wiki".
---

# Skill: strona wiki Blop Launcher

Cel: każda wiedza trafia do `wiki/` w jednolitym formacie i jest powiązana z resztą wiki.

## Kroki

1. **Przeczytaj konwencje**: `wiki/CONVENTIONS.md` (jeśli nie masz ich w kontekście).
2. **Sprawdź, czy strona już istnieje**: `grep -ril "<temat>" wiki/` oraz indeks w `wiki/README.md`.
   Wolisz aktualizować istniejącą stronę niż tworzyć duplikat. Jedna strona = jeden temat.
3. **Nowa strona** — utwórz z szablonu (nie pisz frontmattera ręcznie od zera):
   ```bash
   python3 tools/wiki.py new <folder> <id> "<Tytuł>"          # np. 03-modding quilt-loader "Quilt Loader"
   python3 tools/wiki.py new 01-project/decisions ADR-000N "<Tytuł>" --adr
   ```
   Folder wybierz wg tabeli kategorii z CONVENTIONS.md. ADR numeruj kolejno (sprawdź `ls wiki/01-project/decisions/`).
4. **Wypełnij treść** w stałych sekcjach:
   - `> **TL;DR:**` — 1–3 zdania, co z tego wynika dla launchera.
   - `## Kontekst` — dlaczego to ważne; odwołaj się do wymagań `R-xx` (link do `01-project/requirements.md`).
   - `## Szczegóły` — fakty, endpointy, formaty, przykłady JSON. Fakty niepewne oznacz `⚠️ do weryfikacji`.
   - `## Wpływ na launcher` — konkretne wnioski implementacyjne (lista).
   - `## Otwarte pytania` — `- [ ]`; po odpowiedzi właściciela `- [x] … → odpowiedź / link do ADR`.
   - `## Powiązane` — relatywne linki do każdej strony z `depends_on` i `related` + jedno zdanie o relacji.
5. **Frontmatter**: uzupełnij `depends_on` (twarde zależności), `related`, `sources` (URL-e, z których faktycznie
   korzystasz), `updated` = dzisiejsza data, `status`:
   - `stub` — tylko szkielet/pytania, `draft` — treść bez pełnej weryfikacji, `verified` — kluczowe fakty sprawdzone w źródłach (wymaga `sources`).
6. **Powiązania zwrotne**: dodaj nową stronę do `related` i sekcji „Powiązane” na 1–3 najbliższych istniejących
   stronach, żeby nie była sierotą.
7. **Wygeneruj indeks i zwaliduj**:
   ```bash
   python3 tools/wiki.py index && python3 tools/wiki.py check
   ```
   Napraw wszystkie `BŁĄD`; `UWAGA` napraw, jeśli to proste.
8. **Zapisz w CHANGES.md** (bieżący wpis sesji) jedną linię: która strona, co dodano/zmieniono.

## Zasady

- Po polsku; identyfikatory, kod, URL-e bez zmian.
- Nie kopiuj dużych fragmentów dokumentacji — streszczaj i linkuj.
- Decyzji należących do właściciela nie zapisuj jako `accepted` bez jego zgody — użyj ADR ze statusem `proposed`.
- Do researchu w sieci jednego tematu możesz użyć agenta `wiki-researcher` (kilka tematów → kilka agentów równolegle).
