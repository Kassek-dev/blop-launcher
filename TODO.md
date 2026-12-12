# TODO

Źródło prawdy o postępie. Etapy zgodne z `CLAUDE.md`. Aktualizuj na koniec każdej sesji.
Legenda: `[ ]` do zrobienia · `[~]` w toku · `[x]` zrobione · 🧑 wymaga decyzji/akcji właściciela.

---

## Teraz (następna sesja)

1. [x] Etap 8: architektura — ADR-0006/0007/0008, `schemas/` + `tools/schemas.py`, app-structure, vps-server, pack-builder, data-flows, ci-release, implementation-readiness.
2. [x] M0 (2026-12-11): szkielet `app/` (Tauri 2 + Svelte 5 + `blop-core`), `server/` (dev-stack `dev.sh`), pack-builder, `ci.yml` — CI zielone (Linux + Windows), S-1 ✅, S-3 🟡.
3. [x] M1 — S-4 ✅ (Mojang + Adoptium) i S-5 ✅ na Linuksie i Windows; panel dev przetestowany przez właściciela (2026-12-11). Zakres: `blop-core` http/download/meta/java/launch, spike'i S-4 (runtime Mojanga) i S-5 (uruchomienie 1.21.4) — plan w `implementation-readiness.md`.
3a. [ ] 🧑 Infrastruktura — **niepotrzebna do M0–M5** (dev w `compose.dev.yaml`): klucz API CurseForge od M3 (tylko mody z CF); subdomeny `auth.`/`packs.`/`hub.`, VM Ubuntu Server + Docker, TCP 80/443 przez WireGuard i maszyna serwera gry przed M6 (beta) — instrukcja krok po kroku: `wiki/08-architecture/server-setup-guide.md` (na końcu lista danych do przekazania).
4. [x] Etap 7: typografia v0.2 + makiety v2 wszystkich widoków (kanwa, strona „v2”; kopia `wiki/05-design/mockups/v2-views/`). Właściciel: bez uwag (2026-12-11).
5. [ ] Etap 1/2: zweryfikować strony `draft` agentami `wiki-researcher` (równolegle: Drasl usage/API + OIDC Microsoft, Forge 1.12.2 + processory, Java runtime, launch process, Modrinth, CurseForge).
6. [ ] Spike Drasl/Entra OIDC (po MVP, F-15); spike'i M1–M6 w implementation-readiness (S-2, S-4…S-10; S-3 klientem w M2).
- [x] ~~Wniosek do Mojang o Minecraft API~~ — niepotrzebny przy ADR-0003 (logowanie MS przez OIDC w Drasl).

---

## Etap 0 — Przygotowanie projektu
- [x] CLAUDE.md, CHANGES.md, TODO.md, .gitignore
- [x] Foldery `wiki/`, `app/`
- [x] Konwencje wiki, szablony, `tools/wiki.py`
- [x] Skille `/wiki`, `/discovery-loop`, agent `wiki-researcher`
- [x] Strony startowe wiki (28)
- [x] Nazwa: Blop Launcher (`blop-launcher`)
- [x] `git init` + pierwszy commit + publiczne repo GitHub `Kassek-dev/blop-launcher`

## Etap 1 — Baza wiedzy (Minecraft, launcher)
- [~] `02-minecraft/*` — treść draft, do weryfikacji źródłami
- [ ] Zweryfikować: łańcuch auth MS, procedura zatwierdzenia client ID przez Mojang, obsługa Game Pass
- [ ] Zweryfikować: manifest Java runtime Mojang, wymagania Javy dla 26.x
- [ ] Zweryfikować: natives (od której wersji nowy format), `user_type` dla offline, Quick Play
- [ ] Nowa strona: przechowywanie sekretów/tokenów per OS (keychain itd.)
- [ ] Nowa strona: wykrywanie crashy i logi gry
- [ ] Podnieść strony do `verified`

## Etap 2 — Biblioteka wiedzy: skrypty, mody, wersje
- [~] `03-modding/*` — treść draft
- [ ] Zweryfikować instalację NeoForge/Forge (processory, tryb headless instalatora)
- [ ] Zweryfikować Modrinth API (rate limit, `version_files/update`) i CurseForge API (ID loaderów, ToS klucza)
- [ ] Nowa strona: packwiz jako wzorzec dla źródła paczki (`pack.toml`)
- [x] Nowa strona: Drasl (`drasl-auth-server.md`) — draft
- [ ] Forge 1.12.2: format legacy, launchwrapper, Java 8
- [ ] Nowa strona: biblioteki do wykorzystania (`@xmcl/*`, crate'y Rust) — po wstępnym kierunku technologii
- [ ] 🧑 Lista planowanych paczek właściciela (wersja MC, loader, przybliżona liczba modów)

## Etap 3 — Biblioteka stylów i typografii
- [x] `/discovery-loop design`: klimat, motyw, akcent, układ, typografia, kształt, tło
- [x] `design-tokens.json` + `design-system.md` (draft)
- [x] ADR-0004: Svelte 5
- [ ] Potwierdzić licencję Pixelify Sans + polskie znaki; pobrać fonty lokalnie z licencjami
- [ ] Kontrast WCAG AA (przy makietach)
- [ ] Zestaw ikon

## Etap 4 — Wybór technologii
- [x] Pytania bazowe: kompetencje (TS), systemy (Win + Linux)
- [x] ADR-0002: Tauri 2 + TypeScript + Rust
- [x] Framework UI — Svelte 5 (ADR-0004)
- [ ] Biblioteki Rust (HTTP, zip, keyring, hash) i TS (UI, state) — lista w wiki

## Etap 5 — Widoki i funkcjonalności (pętla Q&A)
- [x] `/discovery-loop views` — V-01…V-11, mapa nawigacji, pomysły (2026-12-11)
- [x] Funkcje F-21…F-28 (priorytety wstępne)
- [ ] Przepływy użytkownika (onboarding, pierwsza instalacja, aktualizacja paczki)

## Etap 6 — MVP
- [x] ADR-0005: zakres MVP (Win + Linux, Fabric + NeoForge, kamienie M0–M6)

## Etap 7 — Projekt graficzny (artefakt)
- [x] 3 propozycje logo (v1)
- [x] Makieta ekranu głównego V-03 (v1) + kopia w `wiki/05-design/mockups/v1-home/`
- [x] Wybór logo → A „Kropla”
- [ ] Eksport logo do SVG/ICO/PNG (ikony aplikacji Tauri)
- [x] Typografia docelowa v0.2 + makiety v2 wszystkich widoków V-01…V-11 (`mockups/v2-views/`)
- [ ] 🧑 Iteracje i akceptacja

## Etap 8 — Architektura i luki
- [x] ADR-0006: format katalogu/manifestu v1 + podpis Ed25519; JSON Schema w `schemas/` (catalog, manifest, signature, instance, launcher-settings, pack-source) + `tools/schemas.py`
- [x] Struktura folderów `app/` i moduły (`app-structure.md`)
- [x] Architektura serwera (ADR-0007, `vps-server.md`) + narzędzie admina (`pack-builder.md`)
- [x] CI/CD: `ci-release.md` (ADR-0008: NSIS, AppImage, .deb, AUR)
- [x] Przepływy danych (`data-flows.md`)
- [x] Przegląd luk: `implementation-readiness.md` (spike'i S-1…S-10 przypisane do kamieni)

## Etap 9 — Wdrożenie (kamienie z `wiki/07-product/mvp.md`)
- [x] M0 Środowisko: docker-compose VPS (Caddy, Drasl, pack-builder, serwer MC + authlib-injector), szkielet Tauri + Svelte, CI Win/Linux (2026-12-11)
- [x] M1 Rdzeń vanilla: meta, pobieranie z hashami, Java, uruchomienie
- [x] M2 Konta: Drasl login/rejestracja z kodem, authlib-injector — S-3/S-8 ✅, przetestowane przez właściciela (2026-12-11)
- [x] M3 Paczki + Fabric: catalog, manifest, sync, mody opcjonalne, pack-builder end-to-end — przetestowane przez właściciela (2026-12-11)
- [x] M4 NeoForge (processory) — instalator NeoForge (processory) ✅ na Linuksie i Windows, S-6 ✅, potwierdzone w aplikacji (2026-12-11)
- [~] M5 UI wg makiet: Welcome/Login/Register, sidebar, Start, baner + zakładki (Przegląd/Zmiany/Ustawienia), postęp, ustawienia launchera, status serwera (F-19), deep link (F-18), PL/EN — zrobione i potwierdzone przez właściciela (2026-12-11); domknięte: okno awarii V-09 (analiza logu/crash-reportu, bez wysyłki — F-26 po MVP), limit prędkości pobierania; 🧑 szybki test okna awarii i limitu
- [~] M6 Wydanie: updater w aplikacji (AppImage/NSIS w tle + instalacja przy restarcie/zamknięciu, .deb/AUR informacja), pasek aktualizacji, `release.yml`, `tools/bump_version.py` — zrobione; S-7 ✅ Linux lokalnie (2026-12-11). klucz podpisu aktualizacji + sekrety GitHub ustawione (2026-12-11); beta = zwykłe wydania 0.x (decyzja właściciela). serwer produkcyjny działa (`bloppo.pl`, tymczasowo na VPS za systemowym Caddy, 2026-12-12), klucz katalogu i zmienne `BLOP_CATALOG_URL`/`BLOP_CATALOG_PUBKEYS` ustawione i sprawdzone; wydania 0.1.0, 0.1.1 i 0.1.2 opublikowane (2026-12-12); samoczynna aktualizacja 0.1.0 → 0.1.1 sprawdzona na Windows i AppImage (2026-12-12); 🧑 kopie z crona + kopia poza VPS, serwer gry; później przeniesienie na docelowy serwer; 🧑 kopia zapasowa `~/.tauri/blop-updater.*`; AUR później; PR-y Dependabota (główne wersje akcji) — przejrzeć przy pierwszym wydaniu
- [~] Po MVP — zrobione: F-25 zakładka Mody, F-23 zasobnik, F-26 wysyłka logów, F-22 skiny, F-21 znajomi + „Teraz online” (blop-hub, ADR-0009) (2026-12-11); dalej do ustalenia: F-12 wiele kont, F-15 Microsoft (OIDC), peleryny, powiadomienia o zaproszeniach
  - [x] ADR-0009 potwierdzony przez właściciela, widoczność domyślnie „wszyscy” (2026-12-11)
  - [x] 🧑 Na produkcji: rekord DNS `hub.` i `PB_HUB_URL`
- [x] 0.1.2 (2026-12-12): F-34 ogłoszenia, pobieranie aktualizacji w tle, `blop://` w AppImage.
- [ ] Po MVP — plan (pętla 2026-12-12): **0.2.0: `blopctl`** (niżej); potem serwer gry + `pack-builder export-server`; F-35 „Dołącz do znajomego”, F-36 powiadomienia ✅ (0.4.1, kod); lokalne paczki F-30/F-33/F-31/F-32/F-37
      (ADR-0010: najpierw architektura + makieta V-12); F-15/F-16 Microsoft (spike); CurseForge, Forge, F-12, peleryny — gdy potrzebne
- [x] **F-40 folder danych** (2026-12-12): `blop-core::paths::{inspect_target, relocate}` (ten sam dysk: rename z wycofaniem; inny dysk: kopia → przełączenie → usunięcie), Ustawienia → Gra „Zmień…”/„Przywróć domyślny”; 🧑 do sprawdzenia ręcznie na Windows (przeniesienie na inny dysk).
- [x] **0.4.0 F-35 „Dołącz do znajomego”** (wydane 2026-12-13) ([ADR-0013](wiki/01-project/decisions/ADR-0013.md), pętla 2026-12-12): hub ✅ (2026-12-12: `join` przy znajomym, `/v1/play-invites`, raport co 30 s w `blopctl`); launcher ✅ (2026-12-12) — „Dołącz” (Start, Znajomi), okno z rozmiarem, start z połączeniem, pasek zaproszenia + powiadomienie systemowe, „Zaproś do gry” w menu zasobnika; 🧑 test ręczny na dwóch kontach (po wdrożeniu huba 0.4.0). 🧑 otwarte: wysyłanie zaproszeń bez zasobnika.
- [x] **0.3.0 serwer gry** (wydane 2026-12-12) (ADR-0012, R-23, F-38): (1) ✅ strona architektury `game-server.md` (2026-12-12) (kontener itzg + authlib-injector,
      porty, `export-server` i mody tylko-serwerowe, wykrywanie nowej wersji z katalogu, odliczanie, RCON, kopie świata);
      (2) ✅ manifest `side`/`serverFiles`/`serverOverrides` + pack-builder (`--server-only`/`--client-only`, strona z Modrinth w lockfile) + `blop-core` (2026-12-12); (3) ✅ (2026-12-12) `blopctl game add|list|start|stop|status|
      console|say|op|deop|allow|deny|config|pregen|backup|restore|update` + rola „serwer gry” w `setup`; (4) aktualizacja z odliczaniem
      + ogłoszenie, nieudany start → serwer wyłączony (bez cofania), raport stanu do huba (ADR-0012 pkt 14–15) ✅ (2026-12-12: hub `PUT|GET /v1/game-servers`, token `game token`, `status` na ServerA, komunikat w banerze serwera); (5) ✅ CI: serwer gry z paczką testową, wejście gracza (`server/seed/join.ts`, 2026-12-12). 🧑 wybór maszyny przy wdrożeniu.
      ~~0.3.x: F-39 mapa~~ — odrzucona przez właściciela (2026-12-12); BlueMap ewentualnie ręcznie jako mod `--server-only`.
- [x] **0.2.0 `blopctl`** (wydane 2026-12-12) (ADR-0011, R-22) — instalator jedną komendą + program zarządzania serwerem ([blopctl](wiki/08-architecture/blopctl.md)):
      (1) ✅ architektura, jedna wersja projektu, spike API Drasla (2026-12-12);
      (2) ✅ `release.yml`: binarki musl x86_64/aarch64, obrazy GHCR, `SHA256SUMS` + podpis, `install.sh`; CI job `blopctl` (install → setup → komendy → backup → restore);
      (3)–(4) ✅ `setup`, `status`, `doctor`, `start/stop/restart/logs`, `update`/`--rollback`, `invite`, `user`, `admin login`, `backup`/`restore` (+ kopie z `prod.sh`), `config`, `uninstall`, timer kopii;
      `pack`/`announce` przez obraz pack-buildera — sprawdzone lokalnie w piaskownicy (2026-12-12);
      ✅ klucz wydań ustawiony (sekret `BLOPCTL_SIGNING_KEY`, zmienna `BLOPCTL_RELEASE_PUBKEY`; kopia u właściciela `~/.tauri/blopctl-release.key`, 2026-12-12) — 🧑 kopia zapasowa poza komputer;
      obrazy GHCR publiczne od razu (dziedziczą widoczność repo); 🧑 próba `install.sh` na czystej VM (np. docelowy serwer).
      0.3.0: (5) `pack`/`announce` natywnie w Rust (pack-builder TS → Rust); (6) `game` (serwer gry, authlib-injector, mody z paczki);
      (7) przeprowadzka `bloppo.pl` (`prod.sh backup` → `blopctl setup --restore`); później panel www.
- [x] Instrukcja wdrożenia, `prod.sh` (backup/restore/update), próba produkcji `rehearsal.sh` w CI, rozdzielenie dev/wydania launchera (2026-12-12) — [deployment](wiki/08-architecture/deployment.md)
- [ ] Wdrożenie stacku na prawdziwy VPS (kroki 1–11 w deployment.md); 🧑 miejsce na kopie poza VM
