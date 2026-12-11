# CHANGES

Dziennik prac nad Blop Launcher. Najnowsze wpisy na górze. Format wpisu: data · etap · co zrobiono · decyzje · otwarte kwestie.

---

## 2026-12-11 · Etap 0 — nazwa i repozytorium

### Zrobione
- Nazwa produktu: **Blop Launcher**, identyfikator techniczny `blop-launcher` (repo, User-Agent, foldery danych,
  `${launcher_name}`). Zaktualizowano wiki, CLAUDE.md, skille i agenta. Lokalny folder pozostaje `mcblop/`.
- Dodano `README.md` w katalogu głównym.
- `git init` (gałąź `main`), pierwszy commit, publiczne repozytorium `Kassek-dev/blop-launcher` na GitHub.

### Otwarte kwestie
- Brak pliku `LICENSE` — publiczne repo bez licencji oznacza „wszystkie prawa zastrzeżone”. Decyzja przy etapie 4 (zależna od użycia bibliotek GPL).

---

## 2026-12-11 · Etap 0 — przygotowanie projektu

### Zrobione
- Utworzono pliki zarządzania projektem: `CLAUDE.md` (jak działa projekt i zasady pracy), `CHANGES.md`, `TODO.md`, `.gitignore`.
- Utworzono foldery `wiki/` (baza wiedzy) i `app/` (kod — pusty do etapu 9, tylko `README.md`).
- Ustalono strukturę wiki: 8 obszarów (`01-project` … `08-architecture`), frontmatter z zależnościami
  (`depends_on`, `related`), stałe sekcje stron, statusy `stub/draft/verified` — `wiki/CONVENTIONS.md`, szablony w `wiki/_templates/`.
- Narzędzie `tools/wiki.py` (bez zależności): `check` (walidacja frontmatter, id, kategorii, zależności, martwych linków,
  sekcji), `index` (generuje indeks w `wiki/README.md` i graf mermaid w `wiki/GRAPH.md`), `new` (strona z szablonu).
- Wiki — 28 stron startowych:
  - **01-project**: wizja, wymagania (R-01…R-10, N-01…N-05 z założeń właściciela), słownik, ADR-0001 (struktura wiki).
  - **02-minecraft** (draft): manifest wersji / version JSON, pliki gry, Java runtime, proces uruchamiania,
    logowanie Microsoft, konta offline.
  - **03-modding** (draft): loadery (Fabric/Quilt/Forge/NeoForge), Modrinth API, CurseForge API, formaty paczek
    (.mrpack, CF), **szkic manifestu paczki mcblop** (`catalog.json` + `manifest.json`).
  - **04-launcher** (draft): synchronizacja paczki, ustawienia instancji, self-update, referencje istniejących launcherów.
  - **05–08** (głównie stub): referencje designu, design system, opcje technologii, widoki (V-01…V-09),
    funkcje (F-01…F-12), MVP, architektura (diagram kontekstu), VPS, struktura aplikacji.
- Automatyzacja wiki dla Claude Code:
  - skill `/wiki` — tworzenie/aktualizacja strony wg konwencji + indeks + walidacja,
  - skill `/discovery-loop` — pętla pytań z właścicielem (styl, technologia, widoki, funkcje, MVP) z zapisem do wiki,
  - agent `wiki-researcher` — research jednego tematu w sieci i weryfikacja strony (można odpalać równolegle).

### Decyzje
- ADR-0001 (accepted): wiki jako Markdown + frontmatter + skrypt walidujący.

### Ważne ustalenia / ryzyka wykryte podczas przygotowania
- **Logowanie Microsoft wymaga rejestracji aplikacji w Azure i zatwierdzenia client ID przez Mojang** — potencjalnie
  najdłuższy element ścieżki krytycznej; warto złożyć wniosek wcześnie (do weryfikacji aktualnej procedury).
- **CurseForge**: klucz API nie powinien trafić do launchera → rekomendacja: rozwiązywanie URL-i na VPS w narzędziu admina;
  część modów ma wyłączoną dystrybucję przez API (`allowModDistribution=false`).
- **Konta offline** wymagają `online-mode=false` na serwerze gry → potrzebne zabezpieczenie (mod logowania lub
  własny serwer Yggdrasil, np. Drasl, + authlib-injector).
- Treść stron 02–04 pochodzi z wiedzy modelu — status `draft`, fakty oznaczone `⚠️ do weryfikacji`.

### Otwarte kwestie
- Systemy docelowe graczy, technologia, styl wizualny, loadery w planowanych paczkach — zob. „Otwarte pytania” na stronach wiki i `TODO.md`.
- Repozytorium nie jest jeszcze repozytorium git.
