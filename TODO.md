# TODO

Źródło prawdy o postępie. Etapy zgodne z `CLAUDE.md`. Aktualizuj na koniec każdej sesji.
Legenda: `[ ]` do zrobienia · `[~]` w toku · `[x]` zrobione · 🧑 wymaga decyzji/akcji właściciela.

---

## Teraz (następna sesja)

1. [ ] 🧑 Runda discovery (`/discovery-loop`) — pytania bazowe: systemy docelowe graczy, loadery w planowanych paczkach, tryb serwera gry (online/offline), znajomość technologii.
2. [ ] Etap 1/2: zweryfikować strony `draft` agentami `wiki-researcher` (równolegle: auth MS, Java runtime, launch process, loadery, Modrinth, CurseForge).
3. [ ] 🧑 Licencja projektu (repo publiczne, brak `LICENSE`).
4. [ ] 🧑 Sprawdzić i rozpocząć procedurę rejestracji aplikacji Azure + wniosek do Mojang o dostęp do Minecraft API (długi czas oczekiwania).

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
- [ ] Nowa strona: authlib-injector + Drasl (jeśli wybierzemy tę ścieżkę dla offline)
- [ ] Nowa strona: biblioteki do wykorzystania (`@xmcl/*`, crate'y Rust) — po wstępnym kierunku technologii
- [ ] 🧑 Lista planowanych paczek właściciela (wersja MC, loader, przybliżona liczba modów)

## Etap 3 — Biblioteka stylów i typografii
- [ ] 🧑 `/discovery-loop design`: referencje, klimat, motyw, kolory, typografia
- [ ] Zapisać referencje (zrzuty w `wiki/05-design/refs/`)
- [ ] Opracować `design-tokens.json` + uzupełnić `design-system.md`

## Etap 4 — Wybór technologii
- [ ] 🧑 Pytania: kompetencje, systemy, priorytety (rozmiar vs szybkość developmentu), framework UI
- [ ] Spike porównawczy (opcjonalnie): minimalne okno Tauri vs Electron z uruchomieniem procesu Java
- [ ] ADR-0002: stos technologiczny

## Etap 5 — Widoki i funkcjonalności (pętla Q&A)
- [ ] 🧑 `/discovery-loop views` — zatwierdzić/uzupełnić V-01…V-09 i pomysły
- [ ] 🧑 `/discovery-loop features` — priorytety F-xx, nowe funkcje
- [ ] Przepływy użytkownika (onboarding, pierwsza instalacja, aktualizacja paczki)

## Etap 6 — MVP
- [ ] 🧑 ADR-0003: zakres MVP (funkcje, loadery, platformy)

## Etap 7 — Projekt graficzny (artefakt)
- [ ] Makiety kluczowych widoków jako artefakt HTML
- [ ] Kopia w `wiki/05-design/mockups/` (lokalnie)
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
