# CLAUDE.md — Blop Launcher

Instrukcja dla Claude (i ludzi) pracujących w tym repozytorium. Czytaj w całości na początku każdej sesji.

## Czym jest projekt

**Blop Launcher** (repo: `blop-launcher`) to desktopowy launcher do **Minecraft: Java Edition**, który służy jako hub dla grupy znajomych:
gracz instaluje launcher, loguje się (konto premium Microsoft **lub** konto non-premium/offline), wybiera
paczkę modów i gra. Lista paczek i ich zawartość (mody, wersje, configi) jest publikowana na **VPS właściciela**
w postaci manifestów JSON. Mody są pobierane z **Modrinth** albo bezpośrednio z VPS (pliki wgrane przez admina, ADR-0021).
Launcher sam się aktualizuje na podstawie wydań na **GitHub Releases**.

Pełna wizja i wymagania: [wiki/01-project/vision.md](wiki/01-project/vision.md), [wiki/01-project/requirements.md](wiki/01-project/requirements.md).

## Struktura repozytorium

```
blop-launcher/        (lokalny folder: mcblop/)
├── CLAUDE.md          ← ten plik: jak działa projekt i jak w nim pracować
├── CHANGES.md         ← dziennik zmian (co zrobiono, w której sesji) — najnowsze na górze
├── TODO.md            ← etapy prac i najbliższe zadania (źródło prawdy o postępie)
├── wiki/              ← baza wiedzy: wszystko, co potrzebne do zaprojektowania i zbudowania launchera
│   ├── README.md      ← indeks wiki (sekcja indeksu generowana przez tools/wiki.py)
│   ├── CONVENTIONS.md ← zasady pisania stron wiki (obowiązkowe)
│   ├── GRAPH.md       ← graf zależności stron (generowany)
│   ├── _templates/    ← szablony stron (page.md, adr.md)
│   ├── 01-project/    ← wizja, wymagania, słownik, decyzje (ADR)
│   ├── 02-minecraft/  ← vanilla: wersje, pliki gry, Java, uruchamianie, logowanie
│   ├── 03-modding/    ← loadery, Modrinth, formaty paczek, nasz manifest
│   ├── 04-launcher/   ← mechanizmy launchera: synchronizacja modów, ustawienia instancji, self-update
│   ├── 05-design/     ← referencje wizualne, design system (kolory, typografia, komponenty)
│   ├── 06-tech/       ← wybór technologii
│   ├── 07-product/    ← widoki, funkcjonalności, zakres MVP
│   └── 08-architecture/ ← architektura aplikacji, serwera VPS, przepływy danych
├── app/               ← kod launchera: Tauri 2 + Svelte 5, crate `blop-core` (etap 9; struktura: wiki/08-architecture/app-structure.md)
├── server/            ← stack serwera: docker compose (Caddy, Drasl, blop-hub, dev: serwer MC); lokalnie `server/dev.sh up|seed|smoke|game|pack`, produkcja `server/blopctl/` (Rust: instalacja, paczki `blopctl pack`, serwer gry), dawny `server/prod.sh`, próba `server/rehearsal.sh` (ADR-0007, ADR-0011)
├── schemas/           ← JSON Schema kontraktów (catalog, manifest, podpis, instance, settings, pack.toml) + examples/ (ADR-0006)
├── docs/github-wiki/  ← źródło wiki na GitHubie (dla graczy i adminów); Komendy-blopctl.md generowana
├── docs/release-notes/ ← opis każdego wydania (`<wersja>.md`): GitHub Release + „Co nowego” w launcherze; pisać przed tagiem
├── tools/release_notes.py ← treść wydania z powyższego pliku (release.yml)
├── tools/gh_wiki.py   ← wiki GitHuba: gen [--check] (pomoc blopctl → Komendy-blopctl.md) / publish
├── tools/wiki.py      ← narzędzie do wiki: check / index / new
├── tools/schemas.py   ← walidacja schematów i przykładów: check
├── tools/design_tokens.py ← generuje app/src/lib/design/tokens.css z wiki/05-design/design-tokens.json (--check w CI)
├── tools/ui-check/launcher.js ← interfejs launchera w przeglądarce na danych przykładowych (Playwright); panel www: `server/scripts/panel-local.py`
├── .github/workflows/ci.yml ← testy: docs, core (Linux+Windows), app, server (smoke dev-stacku), blopctl
└── .claude/
    ├── skills/wiki/            ← skill: tworzenie i aktualizacja stron wiki wg konwencji
    ├── skills/discovery-loop/  ← skill: pętla pytań i odpowiedzi (widoki, funkcje, design)
    └── agents/wiki-researcher.md ← agent: research tematu w sieci → strona wiki
```

## Etapy projektu

| # | Etap | Gdzie trafia wynik |
|---|------|--------------------|
| 1 | Baza wiedzy (Minecraft, launcher, auth) | `wiki/02-minecraft/`, `wiki/04-launcher/` |
| 2 | Biblioteka wiedzy: skrypty, mody, wersje | `wiki/03-modding/` |
| 3 | Biblioteka stylów i typografii | `wiki/05-design/` |
| 4 | Wybór technologii | `wiki/06-tech/` + ADR |
| 5 | Widoki i funkcjonalności (pętla Q&A) | `wiki/07-product/views.md`, `features.md` |
| 6 | Zakres MVP | `wiki/07-product/mvp.md` |
| 7 | Artefakt z projektem graficznym | artefakt + kopia HTML w `wiki/05-design/mockups/` |
| 8 | Architektura plików, folderów, relacji; luki | `wiki/08-architecture/` |
| 9 | Wdrożenie | `app/` (+ narzędzia serwerowe) |

Aktualny stan i kolejne kroki: **zawsze w [TODO.md](TODO.md)**.

## Zasady pracy

1. **Język**: dokumentacja, komentarze w wiki i komunikacja — po polsku. Kod, identyfikatory, nazwy plików,
   commity — po angielsku.
2. **Na początku sesji**: przeczytaj `TODO.md` (sekcja „Teraz”) i ostatni wpis `CHANGES.md`.
3. **Na końcu sesji** (lub po zamknięciu większego kawałka pracy):
   - dopisz wpis na górze `CHANGES.md` (data, co zrobiono, decyzje, otwarte kwestie),
   - zaktualizuj `TODO.md` (odhacz, przesuń, dodaj nowe),
   - uruchom `python3 tools/wiki.py index && python3 tools/wiki.py check` — musi przejść bez błędów;
     przy zmianach w `schemas/` także `python3 tools/schemas.py check`; przy zmianach w kodzie — testy danego modułu
     (`cargo test -p blop-core`, `npm test` w `app/` i `server/hub/`, `cargo test` w `server/blopctl/`);
     przy zmianach komend `blopctl` lub tego, jak gracz/admin coś robi — `python3 tools/gh_wiki.py gen` i strony w
     `docs/github-wiki/` (po wydaniu: `python3 tools/gh_wiki.py publish`).
4. **Decyzje** (technologia, format manifestu, zakres MVP itp.) zapisuj jako ADR w
   `wiki/01-project/decisions/` (szablon `wiki/_templates/adr.md`). Nie podejmuj decyzji należących do
   właściciela bez pytania — przedstaw opcje z rekomendacją.
5. **Wiedza** zawsze trafia do wiki, nie zostaje tylko w rozmowie. Fakty z zewnątrz → podaj źródło w `sources`.
   Fakty z pamięci modelu → status `draft` i adnotacja „do weryfikacji”.
6. **Wszystko lokalnie**: pliki projektu żyją w tym folderze. Artefakty (np. projekt graficzny) publikujemy,
   ale zawsze zapisujemy też ich kopię w repo (`wiki/05-design/mockups/`).
7. **Kod** (`app/`) powstaje dopiero w etapie 9, na podstawie `wiki/08-architecture/`. Wyjątek: małe
   prototypy/spike'i dla weryfikacji (np. logowanie MS) — w `app/spikes/`, opisane w CHANGES.md.
8. **Bezpieczeństwo**: żadnych sekretów w repo (Azure client secret, klucze podpisu
   aktualizacji). Trzymaj je w `.env` / sekretach CI; `.env` musi być w `.gitignore`.

## Wiki — jak działa

- Każda strona ma **frontmatter** (`id`, `title`, `category`, `status`, `updated`, `depends_on`, `related`, `sources`)
  i **stałe sekcje** (TL;DR, Kontekst, Szczegóły, Wpływ na launcher, Otwarte pytania, Powiązane).
  Szczegóły: [wiki/CONVENTIONS.md](wiki/CONVENTIONS.md).
- `id` = nazwa pliku bez `.md`, unikalne w całej wiki.
- `depends_on` = co trzeba rozumieć, żeby ta strona miała sens; `related` = luźne powiązania.
  Z tych pól generowany jest indeks (`wiki/README.md`) i graf (`wiki/GRAPH.md`).
- Statusy stron: `stub` (szkielet) → `draft` (treść, niezweryfikowana) → `verified` (sprawdzone w źródłach).
  ADR: `proposed` → `accepted` / `rejected` / `superseded`.

### Narzędzie `tools/wiki.py`

```bash
python3 tools/wiki.py check                     # walidacja frontmatter, id, zależności, linków
python3 tools/wiki.py index                     # regeneracja indeksu w wiki/README.md i wiki/GRAPH.md
python3 tools/wiki.py new 03-modding quilt-loader "Quilt Loader"   # nowa strona z szablonu
python3 tools/wiki.py new 01-project/decisions ADR-0002 "Wybór stosu technologicznego" --adr
```

### Skille i agenci

- **`/wiki`** (`.claude/skills/wiki/`) — tworzenie/aktualizacja strony wiki zgodnie z konwencją, wraz z
  podlinkowaniem i odświeżeniem indeksu.
- **`/discovery-loop`** (`.claude/skills/discovery-loop/`) — prowadzenie pętli pytań z właścicielem
  (widoki, funkcje, styl) i zapisywanie odpowiedzi w wiki.
- **agent `wiki-researcher`** (`.claude/agents/`) — research jednego tematu w sieci i zapis/aktualizacja strony
  wiki ze źródłami. Dobry do równoległego weryfikowania stron `draft`.

## Kluczowe założenia (skrót — szczegóły w wiki)

- Tylko **Java Edition**, systemy **Windows + Linux**.
- Stos: **Tauri 2 + Svelte 5/TypeScript (UI) + Rust (rdzeń)** — ADR-0002, ADR-0004.
- Styl: ciemny, nowoczesny z akcentem MC, akcent szmaragd `#2fd66b`, Pixelify Sans + Inter — tokeny w `wiki/05-design/design-tokens.json`.
- Konta: **wszyscy przez konta Blop** na serwerze Drasl (VPS), rejestracja z kodem zaproszenia, opcjonalne połączenie z Microsoft przez OIDC — ADR-0003.
- Loadery: **Fabric, Forge (od 1.12.2), NeoForge**. Launcher pokazuje **tylko paczki z VPS**.
- **MVP** (ADR-0005): Windows + Linux, Fabric + NeoForge, kamienie M0–M6 w `wiki/07-product/mvp.md`; serwer = Caddy + Drasl + blop-hub + `blopctl pack` (do 0.4.x pack-builder w TS) + testowy MC, lokalnie w docker-compose (R-19).
- Paczki modów definiowane na VPS: manifest JSON z listą modów (źródło: Modrinth albo plik wgrany na VPS — `blopctl pack add-file` / „Wgraj plik” w panelu),
  wersjami, hashami, loaderem i domyślnymi ustawieniami (RAM, argumenty JVM).
- Launcher synchronizuje mody z manifestem (dodaje, aktualizuje, usuwa), weryfikując hashe — przycisk „Zainstaluj” / „Zaktualizuj” / „Graj” (F-54), z changelogiem.
- Ustawienia per paczka: RAM, argumenty JVM, Java, rozdzielczość itd.
- Self-update z GitHub Releases (Windows NSIS, Linux AppImage, też przez skrypt `install-launcher.sh`; .deb bez auto-update; AUR odrzucony) — ADR-0008.
- Kontrakt serwer → launcher: podpisany Ed25519 `catalog.json` + manifesty po sha256; schematy w `schemas/` (ADR-0006).
- Serwer Blop: VM na Proxmoxie w domu przez WireGuard, TLS w Caddy (`auth.`, `packs.`); serwer gry osobno z authlib-injector (ADR-0007).
- Java: runtime Mojanga, fallback Adoptium; dane: `%APPDATA%\blop-launcher` / `~/.local/share/blop-launcher` (ADR-0008).
