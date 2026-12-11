# TODO

Źródło prawdy o postępie. Etapy zgodne z `CLAUDE.md`. Aktualizuj na koniec każdej sesji.
Legenda: `[ ]` do zrobienia · `[~]` w toku · `[x]` zrobione · 🧑 wymaga decyzji/akcji właściciela.

---

## Teraz (następna sesja)

1. [ ] 🧑 Etap 6: `/discovery-loop mvp` — podział F-01…F-28 na MVP / później, platformy i loadery w MVP → ADR-0005.
2. [ ] Etap 7: makiety v2 — Dashboard „Start” (V-10), zakładki paczki (V-04/V-06), powitanie/zaproszenie (V-01), crash (V-09); aktualizacja makiety V-03 o zakładki.
3. [ ] Etap 1/2: zweryfikować strony `draft` agentami `wiki-researcher` (równolegle: Drasl usage/API + OIDC Microsoft, Forge 1.12.2 + processory, Java runtime, launch process, Modrinth, CurseForge).
4. [ ] 🧑 Licencja projektu (repo publiczne, brak `LICENSE`).
5. [ ] 🧑 Spike Drasl na VPS: instalacja, `RequireInvite`, OIDC z Microsoft Entra (consumers), serwer testowy z authlib-injector.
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
- [ ] 🧑 ADR-0003: zakres MVP (funkcje, loadery, platformy)

## Etap 7 — Projekt graficzny (artefakt)
- [x] 3 propozycje logo (v1)
- [x] Makieta ekranu głównego V-03 (v1) + kopia w `wiki/05-design/mockups/v1-home/`
- [x] Wybór logo → A „Kropla”
- [ ] Eksport logo do SVG/ICO/PNG (ikony aplikacji Tauri)
- [ ] Makiety pozostałych widoków (onboarding/zaproszenie, logowanie, ustawienia paczki, postęp/błędy)
- [ ] 🧑 Iteracje i akceptacja

## Etap 8 — Architektura i luki
- [ ] ADR: finalny format manifestu + JSON Schema (`catalog`, `manifest`, `instance.json`)
- [ ] Struktura folderów `app/` i moduły (`app-structure.md`)
- [ ] Architektura VPS + narzędzie admina (pack builder)
- [ ] CI/CD: build, podpis, GitHub Releases, metadane aktualizacji
- [ ] Przegląd luk: lista brakujących rzeczy przed implementacją

## Etap 9 — Wdrożenie
- [ ] Szkielet aplikacji + CI
- [ ] Moduły wg kolejności MVP (download → meta → java → launch vanilla → auth → loaders → packs/sync → updater → UI)
- [ ] Narzędzie admina + publikacja pierwszej paczki na VPS
- [ ] Testy z znajomymi (beta)
