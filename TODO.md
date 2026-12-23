# TODO

Źródło prawdy o postępie. Etapy zgodne z `CLAUDE.md`. Aktualizuj na koniec każdej sesji.
Legenda: `[ ]` do zrobienia · `[~]` w toku · `[x]` zrobione · 🧑 wymaga decyzji/akcji właściciela.

---

## Teraz (następna sesja)

**Stan (2026-12-23):** wydane **1.0.4** (latest). Lokalnie gotowe (commit, bez pushu) **1.0.5: F-61 mody z pliku**
([ADR-0021](wiki/01-project/decisions/ADR-0021.md)): „Wgraj plik…” / „Podmień plik…” w panelu, `blopctl pack add-file|replace-file`,
import `.mrpack` z plikami z GitHuba/GitLaba i jarami z overrides; CurseForge usunięty z kodu, schematów i dokumentacji.
Opis wydania: `docs/release-notes/1.0.5.md`. Po wydaniu: `gh_wiki.py publish`, na serwerze `sudo blopctl update`.
Produkcja `bloppo.pl` (VPS aarch64 za systemowym Caddy, tryb proxy `127.0.0.1:8480`) podaje panel 1.0.4 pod `admin.bloppo.pl`.
Paczki w katalogu: `initial-pack` 1.0.3 (NeoForge 1.21.1) i `test-pack` 2.0.0 (NeoForge 26.3), obie z adresem `mc.bloppo.pl`.
Stary `~/blop-launcher` na VPS — plan awaryjny, do usunięcia.

**Od czego zacząć:** zapytać właściciela o zgodę na wydanie 1.0.5 (push → CI → tag); push i wydanie dopiero po jego zgodzie na tę
wersję (procedura: [ci-release](wiki/08-architecture/ci-release.md)). Podgląd zmian bez serwera i konta:
`server/scripts/panel-local.py` (panel), `tools/ui-check/launcher.js` (launcher).

**Czeka na sprawdzenie przez właściciela** (nie testowane poza atrapami i dev-stackiem):
- [ ] 🧑 zmiana hasła w zainstalowanym launcherze (F-59);
- [ ] 🧑 „Nowe hasło” gracza w panelu (przycisk; sama operacja sprawdzona przez `blopctl user password`);
- [ ] 🧑 „Zmień…” przy modzie → wydanie → mod u gracza i na serwerze gry (F-60);
- [ ] 🧑 auto-łączenie na 26.3 po wydaniu `test-pack` 2.0.0 z prawdziwym adresem (F-56);
- [ ] 🧑 ikona aplikacji na Linuksie po instalacji skryptem;
- [ ] 🧑 po 1.0.5: „Wgraj plik…” z prawdziwym modem spoza Modrinth → wydanie → mod u gracza i na serwerze gry (F-61).

1. [ ] 🧑 Kopia poza VPS: `sudo blopctl config set backup.remote …` + `sudo blopctl backup` (konta, paczki i świat na jednej maszynie).
2. [ ] 🧑 Kopia kluczy `~/.tauri` (podpis aktualizacji launchera + `blopctl-release.key`) poza komputer.
3. [ ] 🧑 Test na dwóch kontach: „Dołącz”, zaproszenie z zasobnika, powiadomienia przy schowanym oknie (F-35/F-36).
4. [ ] 🧑 Testy ręczne z 0.3.0: F-40 przeniesienie folderu danych na inny dysk (Windows), okno awarii gry, limit pobierania.
5. [x] **0.5.0** wydane 2026-12-13 (latest), wiki GitHuba opublikowana (`tools/gh_wiki.py publish`);
   🧑 na serwerze: `sudo blopctl update`, potem galeria z `server/gallery/README.md`:
   - [x] F-41 ikony paczek (2026-12-13): generowany pikselowy przedmiot z animacją po najechaniu (`packIcon.ts`, `PackIcon.svelte`) + `blopctl pack icon|banner <paczka> <plik>|--remove`; stara zielona ikona pomijana;
   - [x] F-22 peleryny (2026-12-13, ADR-0014): hasło przy zmianie (API Drasla v3), własny PNG 64×32 + galeria `blopctl cape`; galeria skinów `blopctl skin`; gotowe 6+6 w `server/gallery/`; 🧑 test ręczny w launcherze, 🧑 wgranie galerii na serwer po wydaniu 0.5.0 (README);
   - [x] loader **Forge** od 1.12.2 (2026-12-13): wspólny instalator z NeoForge (`loaders::forge`), natywne biblioteki LWJGL < 1.19, pack-builder `--loader forge`; sprawdzone 1.12.2 / 1.16.5 / 1.20.1 do menu na Linuksie, instalacja na Windows (`spike-install`, run 49107863904); 🧑 test paczki Forge w launcherze;
   - [x] ~~pakiet AUR~~ → odrzucony przez właściciela; zamiast niego **skrypt `install-launcher.sh`** (2026-12-13, ADR-0008): AppImage + skrót w menu + ikony, aktualizuje się sam; test w CI (job `installer`);
   - [x] `blopctl pack`/`announce` natywnie w Rust (2026-12-13): `server/blopctl/src/pack/`, jako uid 1000, zgodność z TS sprawdzona w obie strony; wersja TS usunięta, dev-stack przez `./dev.sh pack` (decyzja właściciela);
6. [x] **0.6.0 lokalne paczki gracza** (wydane 2026-12-14, latest; 🧑 `sudo blopctl update` na serwerze) — ustalenia ✅ (pętla 2026-12-13, ADR-0010 pkt 9–19): F-30 (Fabric/NeoForge/Forge/vanilla,
   mody + resourcepacki + shadery z Modrinth, singiel + dowolny serwer, aktualizacje ręczne, wersja stała), F-33 (kopia, światy
   opcjonalnie), F-32 („własna”), F-42 Duplikuj, F-43 wyłączanie modów, F-44 nazwa/ikona; F-31, F-37 → 0.7.0. Dalej:
   - [x] makieta V-12 (kreator, Przegląd z menu, zakładka Mody z panelem „Dodaj zawartość”, okna, pasek boczny) → strona „v3” kanwy + `wiki/05-design/mockups/v3-local-packs/` (2026-12-13);
   - [x] architektura → **ADR-0015** + `schemas/local-pack.schema.json` (2026-12-13);
   - [ ] implementacja, kolejno: (a) ✅ `blop-core::modrinth` (2026-12-13; testy na atrapie + `live` z `--ignored`); (b) ✅ `local` (pack.json, create,
     add/remove/enable, zależności, update, copy/duplicate/delete) + `Paths`/`relocate`; (c) ✅ `play::prepare_local` (vanilla
     i loadery, Quick Play); (d) ✅ hub: obecność `local`/`server`/`fingerprint` + zgłoszenia; (e) ✅ UI: pasek boczny, kreator,
     Przegląd, Zawartość z panelem i kartą moda, ustawienia, okna, „Dołącz” do paczki lokalnej; (f) wiki GitHuba ✅ (strona `Wlasne-paczki`, do publikacji po wydaniu); testy ręczne właściciela ✅; wydanie 0.6.0 ✅ (2026-12-13); 🧑 `sudo blopctl update` na serwerze.
7. [x] Przegląd PR-ów Dependabota (2026-12-13): #1–#5 do scalenia przez właściciela; #4 (tauri-action 1.0) poprawiony (`uploadUpdaterJson`) i zaktualizowany z `main`; 🧑 scalić, potem próbne wydanie sprawdzi `latest.json`.
8. [x] **0.7.0 — paczki ze znajomymi** — ustalenia ✅ (pętla 2026-12-14, **ADR-0016**): F-37 udostępnianie przez hub
   (Modrinth + `config/`, kilku znajomym, 7 dni), F-45 Dodaj/Odrzuć z podglądem, kopia niezależna, F-46 pochodzenie,
   F-31 propozycja dla admina przez hub + `blopctl pack proposals|import`; „Dołącz” bez zmian. Dalej:
   - [x] makieta → strona „v4” kanwy + `wiki/05-design/mockups/v4-friends-packs/` (2026-12-14); pytania z notatki zamknięte (ADR-0016 pkt 6a, 9a);
   - [x] architektura → **ADR-0017** (proposed) + `schemas/shared-pack.schema.json`, `local-pack` z `origin.sharedBy` i `own` (2026-12-14); 🧑 akceptacja;
   - [ ] implementacja wg ADR-0017 (accepted 2026-12-14): (a) ✅ hub (`shares.ts`: `/v1/shares`, `/v1/proposals`, `shares` w `/v1/friends`, CLI `proposals|proposal|proposal-remove`, sprzątanie co godzinę); (b) ✅ `blop-core::share` (opis, zip configów, bezpieczne rozpakowanie) + `local` (`new_shared`, `apply_shared`, `shared_diff`, `own`) + klient huba; (c) ✅ `blopctl pack proposals [--remove N]|import <nr> <id>` (mody przypięte do wersji gracza, configi w `overrides/config`); (d) ✅ Tauri (`local_share_info|local_share|local_propose|share_preview|share_accept|share_update|share_decline`, `shares` w `social_get`, powiadomienie F-36) + UI (ShareDialog, ShareAccept, ShareUpdate, „Udostępnione Tobie”, „Od: …”); (e) ✅ wiki GitHuba; „Zagraj ze mną” z paczki lokalnej ✅ (ADR-0016 pkt 10); test na dev-stacku ✅; wydanie 0.7.0 ✅ (2026-12-14); 🧑 `sudo blopctl update` na serwerze.
9. [x] **0.8.0** — ustalenia ✅ (pętla 2026-12-14, **ADR-0018**):
   - [x] weryfikacja stron `draft` wiki (37 `verified`; `mc-logs-crashes` zostaje `draft`) + strony `secrets-storage`, `mc-logs-crashes` (2026-12-14);
   - [x] `blop-core`: parser `.mrpack` + tworzenie paczki lokalnej (tylko pliki z Modrinth, overrides bez jarów), wyszukiwanie modpacków;
   - [x] launcher: kreator „Z pliku .mrpack” / „Modpack z Modrinth”, podsumowanie pominiętych, postęp (sprawdzony w przeglądarce na atrapie);
   - [x] `blopctl`: `pack import-mrpack <plik|slug[@wersja]> <id>`, `pack proposal <nr>`, `pack release --dry-run`, gracze w `status` (`stats` huba);
   - [x] logo „Kropla” (`brand/`, `tools/brand.py`, ikony aplikacji), logo z napisem, grafika GitHuba, licencje w „O launcherze” (`licenses/`); 🧑 wgrać `brand/png/social-preview.png` w Settings → Social preview repo;
   - [x] wiki GitHuba, wydanie 0.8.0 (2026-12-14); `sudo blopctl update` na serwerze ✅;
   - [x] drobne błędy z weryfikacji wiki: wzorzec awarii Mixina, czytelny log gry (XML Log4j → linie), `launcher.log`, NeoForge 1.20.1 ukryty; auto-łączenie MC < 1.20 — bez zmian (właściciel: 1.12.2 działa).
10. [x] **0.9.0 — panel www admina (F-48)** — ustalenia ✅ (pętla 2026-12-14, **ADR-0019** accepted 2026-12-14):
   - [x] makieta: pulpit, gracze i zaproszenia, paczki (zawartość, configi, aktualizacje, podgląd wydania), ogłoszenia
     i galeria, serwery gry z konsolą, dziennik, logowanie — komputer + telefon → strona „v5” kanwy +
     `wiki/05-design/mockups/v5-admin-panel/` (2026-12-14); 🧑 przegląd makiety ✅ (właściciel 2026-12-14);
   - [x] ADR architektury → **ADR-0020** accepted 2026-12-14 (dwa procesy `blop-panel` + `blop-agent`, TOTP wymagany,
     `panel enable`, zdalne serwery gry tylko w podglądzie, SQLite, axum + SSE, `server/panel/` budowany w CI);
   - [x] implementacja (2026-12-14, commity lokalne): rdzeń + logowanie TOTP + dziennik (A), API (B), strona
     `server/panel/` (C), jednostki systemd, Caddy `admin.`, `panel enable|disable|status`, `setup`/`doctor`, kopie,
     CI (D); wiki [admin-panel](wiki/08-architecture/admin-panel.md), wiki GitHuba „Panel www”;
   - [x] CI zielone, **wydanie 0.9.0** (2026-12-14, latest), wiki GitHuba opublikowana;
   - [x] 🧑 DNS `admin.bloppo.pl`, `update`, `panel enable`, systemowy Caddy, pierwsze logowanie z kodem (2026-12-14, działa);
   - [x] F-25: zakładka „Serwer” zamknięta — dane serwera zostają w Przeglądzie (właściciel, 2026-12-14).
11. [x] **0.9.1 — poprawki panelu (uwagi właściciela 2026-12-14) + F-49 ikona paczki**:
   - [x] kafelki paczek + strona paczki z górnymi zakładkami, przeglądarka Modrinth, wersje MC z listy, główki graczy,
     wybór animowanej ikony (`icon_item` → katalog `iconItem` → launcher), usuwanie paczki z archiwum 30 dni (`pack delete/removed/restore`) — commity lokalne;
   - [x] push → CI → wydanie 0.9.1 opublikowane (2026-12-15), wiki GitHuba opublikowana;
   - [x] 🧑 na serwerze `sudo blopctl update` (panel 0.9.1) — „wszystko wydaje się działać” (2026-12-15).
12. [~] **1.0.0** — bez Microsoft (właściciel 2026-12-15):
   - [x] 3 ikony paczek, 3 skiny, 3 peleryny, ikony modów w panelu;
   - [x] czas gry (F-50) i opis nowej wersji w launcherze (F-51); reszta pomysłów w [features](wiki/07-product/features.md);
   - [x] push → CI → wydanie 1.0.0 opublikowane (2026-12-15), wiki GitHuba opublikowana;
   - [ ] 🧑 po wydaniu: test „nowy gracz” < 10 min, beta 2–3 osób, „Czas gry” z prawdziwą grą;
   - [ ] 🧑 wgranie nowych skinów i peleryn na serwer (`server/gallery/README.md`).
13. [x] **1.0.1** — menu pod prawym przyciskiem (F-52), usuwanie paczek serwera (F-53), Zainstaluj/Zaktualizuj (F-54), ikona w instalatorze na Linuksa; wydane 2026-12-15.
14. [x] **1.0.2** — wybór wersji moda (F-55), adres serwera w panelu (F-56), przeglądarka modów jak w panelu (F-57), zapis czasu gry; wydane 2026-12-15. Prawdziwy adres w `test-pack` ✅.
15. [x] **1.0.3** (wydane 2026-12-16) — zmiana hasła w launcherze (F-59), beta/alfa w panelu (F-58), „Odśwież stronę” po aktualizacji, `blopctl admin rotate-token`.
16. [x] **1.0.4** (wydane 2026-12-16) — ustawienia moda w paczce (F-60), reset hasła gracza unieważnia jego token API. Serwer zaktualizowany (sprawdzone 2026-12-17).
17. [~] **1.0.5** — F-61 mody z pliku (ADR-0021, właściciel 2026-12-23), bez CurseForge; kod, testy, wiki gotowe lokalnie; 🧑 zgoda na wydanie.
   - [ ] F-63 globalny RAM dla paczek serwera (błąd: `play.rs` bierze `recommended_mb` z manifestu) + suwak z oznaczeniami w ustawieniach paczki;
   - [ ] F-65 wyszukiwarka modpacków jak przeglądarka modów (filtry, „Pokaż więcej”, karta modpacka) — launcher (dziś 20 wyników) i panel (dziś tylko pole na slug);
   - [ ] F-64 propozycja w panelu: pełna lista, informacje, configi, zgodność, różnice z paczką serwera (sprawdzić, czy launcher wysyła id paczki-źródła kopii — inaczej nowe pole w `shared-pack`);
   - [ ] F-62 skin 3D (skinview3d, MIT) w Koncie i w galerii panelu.
   - [ ] F-66 zmiana nicku (ADR-0022): hub (limit 30 dni, rezerwacje, historia, „dawniej”), wykonanie tokenem admina Drasla (który proces — do ustalenia), `AllowChangingPlayerName = false` (sprawdzić, czy admin dalej może), launcher (logowanie nickiem, okno zmiany), panel (Gracze), `blopctl user rename`.
18. [ ] Po 1.0.0: F-12, F-15/F-16 Microsoft (OIDC).

Historia wcześniejszej listy „Teraz” (etapy 1–8, M0–M6) — w sekcjach etapów niżej i w `CHANGES.md`.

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
- [x] Zweryfikować instalację NeoForge/Forge (processory wykonywane samodzielnie; 2026-12-11 / 2026-12-13)
- [ ] Zweryfikować Modrinth API (rate limit, `version_files/update`)
- [ ] Nowa strona: packwiz jako wzorzec dla źródła paczki (`pack.toml`)
- [x] Nowa strona: Drasl (`drasl-auth-server.md`) — draft
- [x] Forge 1.12.2: launchwrapper, Java 8 — aktualne buildy mają nowy format instalatora (2026-12-13)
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
- [ ] Po MVP — plan (pętla 2026-12-12): **0.2.0: `blopctl`** (niżej); potem serwer gry + `pack-builder export-server`; F-35 „Dołącz do znajomego”, F-36 powiadomienia ✅ (0.4.1); lokalne paczki F-30/F-33/F-31/F-32/F-37
      (ADR-0010: najpierw architektura + makieta V-12); F-15/F-16 Microsoft (spike); Forge, F-12, peleryny — gdy potrzebne
- [x] **F-40 folder danych** (2026-12-12): `blop-core::paths::{inspect_target, relocate}` (ten sam dysk: rename z wycofaniem; inny dysk: kopia → przełączenie → usunięcie), Ustawienia → Gra „Zmień…”/„Przywróć domyślny”; 🧑 do sprawdzenia ręcznie na Windows (przeniesienie na inny dysk).
- [x] **0.4.0 F-35 „Dołącz do znajomego”** (wydane 2026-12-13) ([ADR-0013](wiki/01-project/decisions/ADR-0013.md), pętla 2026-12-12): hub ✅ (2026-12-12: `join` przy znajomym, `/v1/play-invites`, raport co 30 s w `blopctl`); launcher ✅ (2026-12-12) — „Dołącz” (Start, Znajomi), okno z rozmiarem, start z połączeniem, pasek zaproszenia + powiadomienie systemowe, „Zaproś do gry” w menu zasobnika; 🧑 test ręczny na dwóch kontach. Bez zasobnika: przycisk „Zaproś” w widoku Znajomi (0.4.1, decyzja 2026-12-13).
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
      (7) ✅ przeprowadzka `bloppo.pl` (`prod.sh backup` → `blopctl setup --restore`, 2026-12-13); później panel www.
- [x] Instrukcja wdrożenia, `prod.sh` (backup/restore/update), próba produkcji `rehearsal.sh` w CI, rozdzielenie dev/wydania launchera (2026-12-12) — [deployment](wiki/08-architecture/deployment.md)
- [x] Wdrożenie stacku na prawdziwy VPS — `bloppo.pl` na `blopctl` (2026-12-13); 🧑 miejsce na kopie poza VM (`backup.remote`)
