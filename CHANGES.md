# CHANGES

Dziennik prac nad Blop Launcher. Najnowsze wpisy na górze. Format wpisu: data · etap · co zrobiono · decyzje · otwarte kwestie.

---

## 2026-12-23 · Implementacja F-62…F-66 (1.0.5, lokalnie)
- **F-63 RAM**: `play::pack_memory_mb` (własne → globalne → zalecane, nie mniej niż minimum); Ustawienia: „Według paczki”
  (`defaultMemoryMb: null`); suwak paczki ze znacznikiem „globalne” i „Jak globalne”. Uwaga: kto zapisał kiedyś Ustawienia,
  ma zapisane 4 GB jako globalne — teraz to działa też na paczki serwera (minimum paczki zostaje).
- **F-65 modpacki**: `blop-core::modrinth::ModpackQuery` (MC, loader, kategorie, sortowanie), `Project` z `body`,
  `downloads`, `followers`; launcher: przeglądarka z filtrami w szerokim oknie kreatora, karta modpacka, podgląd
  zawartości (`modpack_preview`: `.mrpack` zostaje w `.modpacks/`, import go nie pobiera drugi raz); panel: strona
  `#/modpacki`, `/api/modrinth/modpacks`, `…/{projekt}`, `…/modpack-preview`.
- **F-64 propozycje**: `SharedPack.basedOn` (launcher, schemat, hub); panel: `proposal_view` (lista configów z podglądem,
  różnice z migawką wydania), `/proposals/{nr}/check` (wersje usunięte z Modrinth), okno `ProposalDialog`.
- **F-66 nick** (ADR-0022): hub `names.ts` (historia, loginy, prośby, limit 30 dni, rezerwacja 30 dni, „dawniej” 14 dni,
  hasło przez Drasla), plik zlecenia → `blop-agent` (`rename.rs`: weryfikacja tokenu, `rename-claim`, admin PATCH,
  `rename-done`); `blopctl user rename`, panel Gracze (zmiana, historia), launcher (logowanie nickiem → login z huba,
  okno „Zmień nick…”, „dawniej” u znajomych); Drasl `AllowChangingPlayerName = false` (sprawdzone na czystym 4.0.2:
  gracz 400, admin 200); test huba `names.test.ts`, krok CI z prawdziwym agentem.
- **F-62 skin 3D**: `Skin3D.svelte` (skinview3d 3.4.2, MIT; ładowany dopiero w Koncie), animacje, peleryna/elytra,
  podgląd skina z pliku i galerii przed zapisem; panel: podgląd 3D w galerii (kopia komponentu, osobny plik JS).
- Naprawione po drodze: testy `blop-core` nie kompilowały się po commicie F-65 (nowe pola `Project` w danych testowych).
- Sprawdzone: testy wszystkich modułów, `panel-local.py` + Playwright (modpacki, propozycje z podstawionymi danymi,
  galeria 3D), `tools/ui-check` (modpacki, nick, skin 3D). Niesprawdzone poza CI: zmiana nicku przez agenta.

## 2026-12-23 · Pętla ustaleń: skin 3D, propozycje w panelu, RAM, modpacki
- Analiza: podgląd skina jest płaski (2D, tylko przód); okno propozycji w panelu pokazuje tylko tekstową listę; globalny RAM
  nie działa dla paczek serwera (błąd w `play.rs`); wyszukiwarka modpacków w launcherze zwraca 20 wyników bez filtrów,
  w panelu jej nie ma (pole na slug).
- Zmiana nicku (F-66, **ADR-0022** accepted): test na czystym Draslu 4.0.2 — nick zmienia `PATCH /players/{uuid}`, loginu się
  nie da; logowanie do gry starym loginem i nowym nickiem działa, API `login` tylko loginem; Drasl nie ma limitu. Decyzja:
  zmiana przez serwer Blop (limit 30 dni, rezerwacja 30 dni, „dawniej” 14 dni, historia w panelu), launcher loguje nickiem.
- Ustalenia (2 rundy) → `features.md` F-62…F-65, do 1.0.5 razem z F-61. Odrzucone: zapamiętywanie wyszukiwania modpacków,
  przybliżanie w podglądzie 3D.

## 2026-12-23 · F-61 mody z pliku, bez CurseForge (1.0.5, lokalnie)
- Decyzja właściciela: drugie zewnętrzne źródło odpada (warunki API), mody spoza Modrinth wgrywa admin jako pliki →
  **ADR-0021** (accepted), F-61. Pętla pytań: tylko paczki serwera (panel + `blopctl`), dane z pliku, „Podmień plik”,
  import `.mrpack` pobiera pliki spoza Modrinth na serwer.
- `blopctl`: `jarmeta.rs` (fabric.mod.json, neoforge.mods.toml, mods.toml, mcmod.info, pack.mcmeta, shaders/);
  `pack add-file` / `replace-file` (plik czyta root, stdin do uid 1000); wpisy `direct` z `id` → klucz `direct:<id>`
  (starsze `direct:files/…` działają, dostają `id` przy podmianie); `remove` usuwa nieużywany plik z `files/`;
  publikacja pod `files/<sha1[0..16]>/<nazwa>`; wersja i strona (Fabric `environment`) z pliku w lockfile.
- `blopctl pack import-mrpack`: pliki z `github.com`, `raw.githubusercontent.com`, `gitlab.com` (sha1 z indeksu) i jary
  z `*/mods` w overrides dodawane jako pliki z serwera (`blop-core::mrpack` ma `external`; launcher bez zmian).
- Panel: `POST|PUT /api/packs/{id}/mod-file`, „Wgraj plik…”, upuszczanie na listę, „Podmień plik…”, „Według pliku moda”;
  sprawdzone na `panel-local.py` (wgranie, ostrzeżenie o loaderze, zła nazwa, podmiana → changelog „1.1 → 1.2”, wydanie,
  `pack verify`).
- CurseForge usunięty: `Source::Curseforge` (blop-core, blopctl), schematy (`manifest`, `pack-source` bez `replaces`),
  przykłady (przykładowy katalog podpisany nowym jednorazowym kluczem `ec01d510b5dd71a8`), launcher (ModsList, Tauri),
  CI (krok `cf:123` → test `add-file`/`replace-file` przez sudo), wiki (strona `curseforge-api` usunięta), CLAUDE.md.
  Historia w CHANGES zostaje.
- Testy: `cargo test` blopctl (76) i blop-core, `npm test` + `check` w `app/` i `server/panel/`, `schemas.py check`,
  `wiki.py check`, `gh_wiki.py gen`. Opis wydania `docs/release-notes/1.0.5.md`.
- Otwarte: zgoda właściciela na wydanie 1.0.5; test z prawdziwym modem po wydaniu.

## 2026-12-17 · Zamknięcie sesji, narzędzia do podglądu
- `server/scripts/panel-local.py`: panel na atrapie Drasla w folderze tymczasowym (wypisuje ciasteczko sesji i `BLOP_ROOT`).
- `tools/ui-check/launcher.js`: interfejs launchera w przeglądarce na danych przykładowych (Playwright). Oba były dotąd tylko w `/tmp`.
- Sprawdzone z zewnątrz: produkcja podaje panel 1.0.4, `test-pack` ma adres `mc.bloppo.pl`. Lista do sprawdzenia przez właściciela
  jest w TODO („Teraz”).

## 2026-12-16 · Wydanie 1.0.4
- Wydane i opublikowane **1.0.4** (F-60, reset hasła gracza z unieważnieniem tokenu API); wiki GitHuba opublikowana.
- Do zrobienia przez właściciela: `sudo blopctl update` na VPS.

## 2026-12-16 · Ustawienia moda w paczce, reset hasła gracza (F-60, 1.0.4)
- Panel: „Wersja…” → **„Zmień…”**: wersja, gdzie trafia mod (nowe: „Gracze i serwer gry”) i opcjonalność; te same pola przy dodawaniu.
  W terminalu `pack set` i `pack add --both-sides`.
- Sama zmiana ustawień nie była dotąd widoczna jako zmiana (te same pliki); teraz jest w „niewydanych” i w changelogu.
- Gdy mod „tylko serwer” trafia do graczy, jego zależności trzymane tylko na serwerze idą z nim. Projekt oznaczony na Modrinth jako
  „ani klient, ani serwer” nie blokuje już dodania (traktowany jak obie strony).
- Nowe hasło ustawione graczowi przez admina unieważnia stary token API gracza (luka opisana przy 1.0.3).
- Sprawdzone: lokalny panel z Modrinth (1.21.1 Fabric, dwa wydania, manifest), reset hasła na Draslu z dev-stacku.

## 2026-12-16 · Wydanie 1.0.3
- Wydane i opublikowane **1.0.3** (F-58, F-59, `blopctl admin rotate-token`); wiki GitHuba opublikowana. CI sprawdza wymianę
  tokenu na prawdziwej instalacji.
- Do zrobienia przez właściciela: `sudo blopctl update` na VPS.

## 2026-12-16 · Zmiana hasła w launcherze (F-59, 1.0.3)
- Konto → „Zmień hasło…” (`auth/password.rs`, `PasswordDialog`). Drasl kasuje przy tym wszystkie sesje, więc launcher loguje się
  ponownie sam; przy uruchomionej grze lub pobieraniu zmiana jest zablokowana.
- Token API admina zostaje (używa go `blopctl` na serwerze); wymienia go nowa komenda `blopctl admin rotate-token`, a launcher
  podpowiada ją po zmianie hasła na koncie admina (uwaga z przeglądu bezpieczeństwa); u pozostałych graczy stare tokeny API są kasowane.
- Test na żywym Draslu z dev-stacku (`live_change`) i okno sprawdzone w przeglądarce.

## 2026-12-16 · Beta i alfa w panelu (F-58, 1.0.3)
- `modrinth::newest`: wydanie → beta → alfa, jedna zasada dla dodawania, zależności, aktualizacji i wydania (panel i `blopctl`).
- Właściciel nie widział wyboru wersji w panelu, choć serwer podaje już stronę 1.0.2 — prawdopodobnie karta sprzed
  aktualizacji. Panel wykrywa teraz nową stronę i pokazuje „Odśwież stronę”.
- Sprawdzone w lokalnym panelu na 26.3: Simple Voice Chat i TerraBlender (tylko beta), Better Advancements (alfa).

## 2026-12-15 · Wydanie 1.0.2
- Wydane i opublikowane **1.0.2** (F-55, F-56, F-57, zapis czasu gry); wiki GitHuba opublikowana. Właściciel: „wygląda w porządku”.
- Otwarte: aktualizacja serwera do 1.0.2 i prawdziwy adres w `test-pack`.

## 2026-12-15 · Przeglądarka modów w launcherze jak w panelu (F-57, lokalnie, do 1.0.2)
- Zakładka „+ Dodaj zawartość” (`ModBrowser.svelte`) i okno moda (`ModDialog.svelte`) zamiast `ModrinthPanel.svelte`.
- Kategorie z `local_categories` (Modrinth), polskie nazwy wspólne z panelem: `app/src/lib/design/modrinthCategories.ts`.

## 2026-12-15 · Wersja moda do wyboru, adres serwera w panelu (lokalnie, do 1.0.2)
- **Auto-łączenie na 26.3**: Quick Play działa; `test-pack` została wydana z przykładowym adresem `mc.example.com` z szablonu
  `pack.toml` (log gry: `Unknown host "mc.example.com"`). **F-56**: formularz „Serwer gry” w panelu, ostrzeżenie na stronie
  paczki, blokada wydania z adresem przykładowym, szablon bez przykładu. Do zrobienia przez właściciela: poprawić adres i wydać.
- **F-55**: `commands::set_version`, `GET/PUT /packs/{id}/mod-versions` (panel); `local::set_version`, pole `pinned` w
  `local-pack.schema.json` (launcher). Panel od razu zapisuje `pack.lock.json`, więc nowy mod ma widoczną wersję przed wydaniem.
- Poprawka: zapis czasu gry z dwóch miejsc naraz gubił plik tymczasowy (ostrzeżenie w logu) — jeden zapis na raz.
- Sprawdzone na prawdziwym Modrinth dla 26.3 (`live_set_version`, lokalny panel) i w przeglądarce; nie w oknie launchera.

## 2026-12-15 · Wydanie 1.0.1
- Wydane i opublikowane **1.0.1** (F-52, F-53, F-54, ikona w instalatorze na Linuksa); wiki GitHuba opublikowana.
  Właściciel sprawdził w launcherze: „wydaje się działać”.

## 2026-12-15 · Usuwanie paczek serwera, przycisk Zainstaluj / Zaktualizuj (lokalnie, do 1.0.1)
- **F-53**: `instance::uninstall` + `pack_uninstall`; najpierw znika `instance.json`, więc przerwane usuwanie = „nie zainstalowano”.
  Domyślnie zostają `saves/`, `screenshots/` i `playtime.json`. Wejście: Ustawienia paczki, menu pod prawym przyciskiem.
- **F-54**: główny przycisk instaluje lub aktualizuje bez uruchamiania gry; przy liście offline zostaje „Graj”.
  `last_played` zapisuje się dopiero po starcie gry (wcześniej także po „Napraw pliki”).
- „Zainstaluj”/„Zaktualizuj” czcionką Inter: „Z” w Pixelify Sans wygląda jak „2”.

## 2026-12-15 · Własne menu pod prawym przyciskiem (lokalnie, do 1.0.1)
- **F-52**: `ContextMenu.svelte` blokuje menu WebView (Wstecz, Odśwież, Zbadaj) i pokazuje własne, zależne od miejsca
  (`data-ctx="server:<id>" | "local:<id>"` na kartach, w pasku bocznym i widoku paczki). Klawiatura: strzałki, Esc, klawisz Menu.
- „Wklej” czyta schowek po stronie Rust (`clipboard_read`, `tauri-plugin-clipboard-manager`), bo WebView na to nie pozwala.
- W buildzie deweloperskim Shift + prawy przycisk otwiera menu WebView (Zbadaj).

## 2026-12-15 · Instalator na Linuksa: ikona aplikacji (podmieniony w wydaniu 1.0.0)
- `install-launcher.sh`: ikona jest wbudowana w skrypt i zapisywana obok AppImage, a wpis w menu wskazuje **plik** zamiast
  nazwy z motywu (działająca Plasma mogła nie zauważyć nowej ikony w motywie; właściciel: brak ikony po instalacji 1.0.0).
  Nie zależy już od rozpakowania AppImage. Skrypt nie tworzy `icon-theme.cache`, gdy go nie było (ukrywałby ikony
  dodawane później przez inne programy w GTK).

## 2026-12-15 · Wydanie 1.0.0
- Wydane i opublikowane **1.0.0** (latest), wiki GitHuba opublikowana. `latest.json` ma już opis z `docs/release-notes/`.
- CI: job `server` padł raz na zajętym porcie 443 runnera; ponowienie przeszło bez zmian w kodzie.
- Otwarte: aktualizacja serwera i wgranie skinów/peleryn (🧑), test „nowy gracz”, czas gry z prawdziwą grą.

## 2026-12-15 · 1.0.0: czas gry i opis nowej wersji (lokalnie)
- **Czas gry (F-50)**: `playtime.rs` → `playtime.json` obok `.minecraft`, zapis co minutę i na końcu; sesje krótsze niż
  60 s się nie liczą. Launcher zamknięty w trakcie gry: koniec sesji z czasu ostatniego wpisu `logs/latest.log`.
  Kafelek w Przeglądzie (serwerowe i własne paczki) + suma w banerze.
- **Co nowego (F-51)**: okno w launcherze zamiast strony GitHuba. Opis wydania piszemy przed tagiem w
  `docs/release-notes/<wersja>.md`; `tools/release_notes.py` robi z niego treść wydania i `latest.json` (wcześniej trafiał
  tam pusty szablon). Bez pliku wydanie staje w `check`. Opis 1.0.0 gotowy. Gracze zobaczą okno dopiero przy
  aktualizacji **z** 1.0.0 do następnej wersji (0.9.1 otwiera jeszcze GitHuba).
- Odłożone pomysły zapisane w [features](wiki/07-product/features.md): cofnięcie wydania paczki, kopie światów, galeria
  zrzutów, Discord.

## 2026-12-15 · Przygotowanie 1.0.0: grafiki, ikony modów w panelu (lokalnie)
- **Microsoft (F-15/F-16) odłożony** przez właściciela: wymaga konta Azure z kartą; ustalenia w
  [drasl-auth-server](wiki/02-minecraft/drasl-auth-server.md).
- **3 ikony paczek**: `gear`, `crown`, `mushroom` → 15 przedmiotów × 8 kolorów. Domyślna ikona z id paczki losuje
  nadal z pierwszych 12 (`HASHED_ITEMS`), więc istniejące paczki nie zmieniają ikon (test). Launchery 0.9.1 pokażą
  zamiast nowych ikonę wybraną z tekstu.
- **3 skiny** (Pirat, Astronauta, Lisica — Slim) i **3 peleryny** (Zorza, Kwitnąca wiśnia, Obwód): `server/gallery/make.py`.
- **Panel — ikony modów** w zawartości paczki i na liście aktualizacji: `GET /api/packs/{id}/mod-icons` (Modrinth
  `/v2/projects`, pamiętane 1 h), osobno od danych paczki; bez odpowiedzi lub dla plików spoza Modrinth — kafelek z literą.
  Niewydany mod pokazuje pełną nazwę zamiast sluga.
- Poprawki: po ustawieniu ikony panel nie odświeżał strony (`null` z serwera brany za błąd, od 0.9.1; `act()` w
  `ui.svelte.ts`); tabela modów mieści się na telefonie.

## 2026-12-15 · Wersja 0.9.1 wydana
- `bump_version.py 0.9.1`: poprawki panelu www (uwagi właściciela), F-49 ikona paczki (launcher), usuwanie paczek
  z archiwum 30 dni. Właściciel zgodził się na push i publikację.
- CI: dwa poprawione błędy — panel nie może importować `.svelte` launchera (svelte-check ładuje `app/svelte.config.js`;
  panel ma kopię `PackIcon.svelte`, test pilnuje zgodności) ani używać jego tsconfig (`vite.config.ts`: `tsconfig`);
  `cargo fmt` w teście kontraktu. Trzecie CI zielone → tag `v0.9.1` → release zielony → opublikowane jako latest
  (`latest.json` = 0.9.1), wiki GitHuba opublikowana.
- 🧑 Na serwerze: `sudo blopctl update`; gracze dostaną launcher 0.9.1 automatycznie.

## 2026-12-14 · Panel www: uwagi właściciela (0.9.1, lokalnie)
- Właściciel (5 uwag): wybór paczki nieintuicyjny, brak przeglądarki modów, brak wyboru animowanej ikony, wersja MC
  jako pole tekstowe, kolorowe kwadraty zamiast główek. Decyzje (AskUserQuestion): **kafelki + strona paczki**
  z górnymi zakładkami; ikona jako **nowe pole w katalogu** (F-49).
- **Paczki**: `#/paczki` = kafelki (ikona, loader, wersja, wydanie, niewydane zmiany) + „Nowa paczka”; strona paczki
  z „← Paczki” i zakładkami Zawartość · Dodaj mody · Configi · Wydania · Ustawienia.
- **Dodaj mody**: przeglądarka Modrinth jak w launcherze — mody/resourcepacki/shadery/datapacki, kategorie z Modrinth
  w grupach (po polsku), sortowanie, „Pokaż więcej”; na telefonie filtry zwinięte. Poprawka: wyszukiwanie
  resourcepacków i shaderów filtrowało po loaderze i nic nie znajdowało.
- **Nowa paczka**: Minecraft z listy (Mojang), loadery tylko te, które mają wybraną wersję (1.20.1 → bez NeoForge,
  1.12.2 → tylko Forge).
- **F-49 ikona**: `pack.toml` `icon_item = "przedmiot-kolor"` → katalog `iconItem` (schematy `pack-source`,
  `catalog`, `blop-core`) → launcher rysuje animowany przedmiot (`packIcon.ts` rozpoznaje `przedmiot-kolor`);
  panel: siatka 12 przedmiotów × 8 kolorów; `blopctl pack icon <id> --item <przedmiot-kolor>`.
- **Główki graczy** (gracze, serwery gry, pulpit, menu): `GET /api/head/{nick}` — skin z Drasla przez loopback.
- **Usuwanie paczki** (uwagi właściciela po przeglądzie): `blopctl pack delete <id>` i w panelu Ustawienia →
  „Usuń paczkę…” (wpisanie id + hasło). Katalog podpisany bez paczki i bez przypiętych ogłoszeń → znika graczom;
  odmowa, gdy paczka ma serwer gry na tej maszynie. Pliki do archiwum `packs-src/.removed/` na **30 dni** (właściciel:
  „archiwum, które się czyści po X dniach… z możliwością przywrócenia albo pobrania”), **poza kopią zapasową**;
  panel: sekcja „Usunięte paczki” (Przywróć — z wpisem katalogu, bez nowego wydania; Pobierz .zip), CLI
  `pack removed` / `pack restore`. Sprawdzone w piaskownicy: usunięcie, zip, przywrócenie, `pack verify`,
  `tar --exclude` w obrazie kopii.
- **Wersja**: właściciel nie chce 0.10.0 dla tych poprawek — wydanie jako **0.9.1** (kolejne paczki poprawek: 0.9.2, …).
- Poprawka: lista wydań przy równym czasie plików sortowana po wersji (pokazywała najstarszą jako ostatnią).
- Sprawdzone w przeglądarce na piaskownicy (komputer + telefon), wydanie z `iconItem` w podpisanym katalogu.
- Testy: `cargo test` blopctl 67 ✓, `blop-core` contract 9 ✓ (nowy `catalog_icon_item`), launcher vitest ✓ (ikona
  `przedmiot-kolor`), panel svelte-check 0 / vitest ✓, `schemas.py check` ✓.

## 2026-12-14 · Wydanie 0.9.0
- `bump_version.py 0.9.0`: panel www admina `admin.<domena>` (F-48, ADR-0019/0020). Launcher bez zmian funkcji.
- CI zielone (5. przebieg, run 49396497934; `app`/`core` z 1. przebiegu, bez zmian potem) → tag `v0.9.0`,
  `release.yml` zielony (run 49397823139), wydanie opublikowane (latest, `latest.json` = 0.9.0), wiki GitHuba opublikowana (strona „Panel www”).
- Poprawki po CI: dziennik akceptuje plik należący do samego procesu (testy jako uid ≠ 1000); `reset-2fa` i `restore`
  oddają pliki bazy panelu użytkownikowi aplikacji (`O_NOFOLLOW`, jeden link, `fchown` — po przeglądzie bezpieczeństwa).
- **F-25 zamknięte** (właściciel): zakładka „Serwer” niepotrzebna, adres, stan i gracze są w Przeglądzie.

## 2026-12-14 · 0.9.0: panel www admina — implementacja (etapy A–D, lokalnie, bez wydania)
- **Rdzeń** (`server/blopctl/src/panel/`, `agent.rs`, `audit.rs`): `blopctl panel serve` (axum, uid 1000) +
  ukryty `blopctl agent` (root, `/run/blop/agent.sock`, SO_PEERCRED, zamknięta lista operacji, zadania dla długich
  operacji). Logowanie: hasło w Draslu → TOTP (QR rysowany w przeglądarce, 8 kodów zapasowych), sesje 12 h / 1 h,
  ponowne sprawdzenie admina co 10 min, blokada 5 prób / 15 min, Origin = Host, CSP. `panel reset-2fa <nick>`.
- **Dziennik działań**: `/var/lib/blop/audit/RRRR-MM.jsonl` — panel, agent i komendy `sudo blopctl …` zmieniające stan.
- **API** (`panel/manage.rs`, `pack/panel.rs`): gracze i zaproszenia, paczki (Modrinth, aktualizacje, configi z
  edytorem i zipem, podgląd i wydanie z hasłem, import `.mrpack`, propozycje), ogłoszenia, galeria, serwery gry
  (konsola, logi, kopie świata), kopie zapasowe, `doctor`, zgłoszenia awarii; hub: `players`, `reports-json`, `report-remove`.
- **Strona** `server/panel/` (Svelte 5 + Vite, tokeny launchera, PWA) wbudowana w binarkę (`include_dir`); sprawdzona
  w przeglądarce na lokalnym stacku (logowanie z TOTP, Modrinth, configi, wydanie `blop-neo`, telefon).
- **Instalacja** (etap D): `blop-panel.service` (uid 1000, utwardzona) + `blop-agent.service`; panel słucha na
  gnieździe `/var/lib/blop/panel-sock/panel.sock`, montowanym do Caddy; `sites/admin.caddy` (import w Caddyfile)
  z `header_up X-Real-IP {client_ip}`. `panel enable|disable|status`, `setup` pyta o panel (`--panel`), `doctor`
  sprawdza DNS/HTTPS `admin.` i jednostki, kopie zawierają `panel/` i `audit/` (przywrócenie czyści sesje).
- **CI/wydanie**: strona budowana przed `blopctl` (`BLOPCTL_REQUIRE_PANEL`), test na runnerze z systemd
  `server/scripts/panel-smoke.py` przez prawdziwy Caddy (także po przywróceniu kopii). Skrypt sprawdzony lokalnie
  przez tymczasowy Caddy z lokalnym CA.
- Przeglądy bezpieczeństwa w trakcie: dowiązania w dzienniku (symlink, hardlink, chown), podrabiany adres IP,
  reset hasła admina z panelu, sesja przy niedostępnym agencie, limit rozpakowania zipa — poprawione.
- Zmiany względem ADR-0020 (zapisane w ADR): dziennik JSONL zamiast SQLite, odpytywanie co 3 s zamiast SSE,
  gniazdo unixowe zamiast `127.0.0.1:8490`. Nowa strona wiki [admin-panel](wiki/08-architecture/admin-panel.md),
  wiki GitHuba „Panel www”.
- Testy: `cargo test` 65 ✓, clippy 0, hub 15 ✓, panel svelte-check 0 / vitest 3 ✓.
- Otwarte: jeden przebieg CI po wysłaniu (commity lokalne), potem podbicie wersji i wydanie 0.9.0; 🧑 rekord DNS
  `admin.bloppo.pl` przed `panel enable`, w trybie proxy `admin.` w systemowym Caddy.

## 2026-12-14 · ADR-0020: architektura panelu www
- [ADR-0020](wiki/01-project/decisions/ADR-0020.md) **accepted**. Właściciel wybrał rekomendacje we wszystkich punktach:
  - dwa procesy: `blop-panel` (HTTP, uid 1000) + `blop-agent` (root, gniazdo unixowe, zamknięta lista operacji);
  - logowanie: hasło sprawdzane w Draslu + **wymagany kod TOTP** (kody zapasowe, `panel reset-2fa`);
  - włączanie komendą `sudo blopctl panel enable` (nie przy `update`);
  - zdalne serwery gry w 0.9.0 tylko w podglądzie.
- Rekomendacje techniczne: SQLite `/var/lib/blop/panel/` (sesje, próbki co 5 min przez 90 dni, dziennik przez rok),
  axum + tokio tylko w `panel`, SSE dla konsoli i postępu, strona `server/panel/` (Svelte 5) budowana w CI
  i wbudowana w binarkę, PWA bez push.
- Makieta: plansza logowania ma kroki „Dalej → kod z aplikacji” i „Pierwsze logowanie” z kodem QR.
- Dalej: implementacja 0.9.0 (najpierw spike logowania Drasl + agent, potem API i strona).

## 2026-12-14 · Makieta panelu www admina (0.9.0)
- [ADR-0019](wiki/01-project/decisions/ADR-0019.md) **accepted** (właściciel: „Akceptuje, zaczynaj”).
- Kanwa Design, strona „v5 — panel www admina (0.9.0)”: 10 plansz + komponent `AdminNav` — logowanie, pulpit,
  gracze i zaproszenia, paczka (zawartość z aktualizacjami, configi z edytorem, propozycja gracza), podgląd wydania
  (potwierdzenie hasłem, odliczanie restartu), serwer gry z konsolą, ogłoszenia i galeria, serwer i kopie ze
  zgłoszeniami awarii, dziennik działań, telefon z dolnym paskiem. Plansze interaktywne (zakładki, okna, konsola).
- Kopia: `wiki/05-design/mockups/v5-admin-panel/`. Dane przykładowe.
- Poprawki po sprawdzeniu w środowisku kanwy: apostrof w logu psuł skrypt planszy Serwer gry i Serwer i kopie (konsola,
  wybór zgłoszenia, „Sprawdź serwer” nie działały); ikony w `AdminNav` i miniatury galerii bez wartości w atrybutach SVG;
  pierwsza kolumna tabel miała styl nagłówka; menu „⋯” gracza otwierało się w złym miejscu.
- Dalej: przegląd makiety przez właściciela → ADR architektury panelu → implementacja.

## 2026-12-14 · Pętla ustaleń 0.9.0: panel www admina
- [ADR-0019](wiki/01-project/decisions/ADR-0019.md) (proposed), F-48, nowe **R-24**: panel `admin.<domena>` jako usługa
  `blopctl panel` (ten sam kod co komendy, strona Svelte wbudowana w binarkę), logowanie kontem admina Blop (12 h /
  1 h bezczynności, hasło przy wydaniu i usuwaniu konta), styl launchera, po polsku, komputer + telefon + PWA.
- Pełne zmiany w czterech obszarach: gracze i zaproszenia; paczki (zawartość, configi z edytorem, aktualizacje modów,
  wydanie zawsze przez podgląd, modpacki, propozycje); ogłoszenia i galeria; serwer i serwery gry (pełna konsola).
  Do tego pulpit z wykresami, znaczniki „Do przejrzenia”, dziennik działań. W terminalu zostają `setup`, `update`,
  `restore`, `config`, `uninstall`. Odrzucone: kod QR zaproszenia.
- F-28 „start z systemem” odrzucony; F-25 (zakładka „Serwer”) — decyzja po panelu, właściciel prosi o wyjaśnienie.
- Dalej: makieta (komputer + telefon) → ADR architektury → implementacja.

## 2026-12-14 · Wydanie 0.8.0
- `bump_version.py 0.8.0`, tag `v0.8.0`: import modpacków `.mrpack` (launcher i `blopctl`), `pack proposal`,
  `release --dry-run`, gracze w `status`, logo i licencje, czytelny log gry, `launcher.log`, NeoForge 1.20.1 ukryty.
- Przed tagiem pełne CI (`workflow_dispatch`, run 49353773915) zielone, w tym `core` na Windowsie.
- `release.yml` zielone (run 49354920672): NSIS, AppImage, .deb, `blopctl` x86_64/aarch64 (`--version` 0.8.0), obraz huba
  `0.8.0`; `latest.json` 0.8.0 dla wszystkich platform, `SHA256SUMS` zgodne, `install-launcher.sh` = repo. Wydanie
  opublikowane jako „latest”, wiki GitHuba opublikowana. 🧑 `sudo blopctl update` na serwerze.

## 2026-12-14 · 0.8.0: import modpacków, blopctl, logo, licencje, weryfikacja wiki
- **Import `.mrpack` w launcherze (F-47)**: `blop-core::mrpack` (parser, limity rozmiaru, bezpieczne ścieżki — także
  końcowa kropka/spacja i `:` na Windowsie), `local::import_mrpack` (sha1 → Modrinth, overrides bez jarów, sprzątanie
  przy błędzie), wyszukiwarka modpacków; kreator „Nowa paczka” → zakładka **Modpack** (wyszukiwarka, wersja, plik,
  podgląd, pominięte pliki), w paczce „Z modpacka …”. Test na Fabulously Optimized: 40/40 modów z Modrinth, 51 plików
  overrides; UI sprawdzony w przeglądarce na atrapie Tauri.
- **`blopctl`**: `pack import-mrpack <plik|slug[@wersja]> <id>` (paczka serwera z modpacka, mody przypięte do wersji),
  `pack proposal <nr>` (szczegóły propozycji), `pack release --dry-run` (podgląd zmian i NOTES bez zapisu), sekcja
  „Gracze” w `status` (nowe `stats` w CLI huba; starszy hub pomijany). Wiki GitHuba: `Paczki-modow.md`, komendy.
- **Logo i licencje**: `tools/brand.py` rysuje z jednej mapy pikseli logo (SVG/PNG/ICO), logo z napisem „Blop”
  (kontury Pixelify Sans), grafikę podglądu repo 1280×640 i ikony Tauri (`brand/`, wynik powtarzalny); nagłówki README i
  wiki GitHuba. Ustawienia → O launcherze → **Licencje** (biblioteki z `cargo metadata`/`package.json`, tekst OFL fontów);
  `licenses/README.md` (w tym authlib-injector AGPL-3.0, pobierany w czasie działania).
- **Wiki**: 8 agentów `wiki-researcher` zweryfikowało strony `draft` (37 `verified`); nowe `secrets-storage`,
  `mc-logs-crashes` (`draft`). Poprawka z weryfikacji: rozpoznawanie awarii Mixina (`FAILED during APPLY`,
  `MixinApplyError`, `MixinTransformerError`).
- **Poprawki po weryfikacji** (decyzje właściciela 2026-12-14):
  - log gry czytelny: zdarzenia Log4j XML ze stdout zamieniane przy zapisie `game-<paczka>.log` na
    `[HH:MM:SS] [wątek/POZIOM]: …` + stos wyjątku (`launch::log4j`) — okno awarii i zgłoszenia bez XML-a;
  - `logs/launcher.log` (+ `launcher.1.log`): zdarzenia rdzenia, błędy komend, panic, sprawdzanie aktualizacji;
  - NeoForge 1.20.1 ukryty: lista wersji modpacka go pomija, `.mrpack` → komunikat „wybierz Forge”, `blopctl`
    podpowiada `--loader forge`;
  - auto-łączenie dla MC < 1.20 — bez zmian (na 1.12.2 działa).
- CI: przebiegi na push do `main` nie anulują się (inaczej kod omijał testy przez filtr ścieżek); ręczne pełne CI.
- 🧑 Wgrać `brand/png/social-preview.png` jako podgląd repo; `sudo blopctl update`.

## 2026-12-14 · Pętla ustaleń 0.8.0
- Zakres 0.8.0 ([ADR-0018](wiki/01-project/decisions/ADR-0018.md), accepted): import `.mrpack` (F-47) z pliku i z Modrinth
  w launcherze oraz `blopctl pack import-mrpack` — tylko pliki z Modrinth, reszta pomijana z ostrzeżeniem, `overrides/`
  bez jarów, po imporcie niezależna paczka; `blopctl`: `pack proposal <nr>`, podgląd przed wydaniem, rozszerzony `status`;
  logo (pliki, wersja z napisem, grafika GitHuba), licencje w „O programie”; weryfikacja całej wiki + strona o tokenach.
- Przed 1.0.0: panel www (F-48). Po 1.0.0: F-12, F-15, F-16. Odrzucone: własne jary w paczce lokalnej, kopia na nowszą
  wersję MC, status udostępnienia, `pack unpin`, kontrast WCAG AA.
- R-20 i `modpack-formats` zaktualizowane (import `.mrpack` od 0.8.0).

## 2026-12-14 · Wydanie 0.7.0
- `bump_version.py 0.7.0`, tag `v0.7.0`: paczki ze znajomymi — udostępnianie paczek lokalnych przez hub (F-37, F-45,
  F-46), aktualizacja kopii, propozycje dla admina i `blopctl pack proposals|import` (F-31), „Zagraj ze mną” z paczki
  lokalnej, poprawiony tekst paska zaproszenia.
- `release.yml` zielone (run 49249527084): NSIS, AppImage, .deb, blopctl x86_64/aarch64, obraz huba `0.7.0`; sprawdzone
  `latest.json` 0.7.0 (Windows + Linux), `SHA256SUMS` (blopctl, `install.sh`), `install-launcher.sh` = plik z repo.
  Opublikowane jako „latest” 2026-12-14 z opisem; wiki GitHuba opublikowana.
- 🧑 Na serwerze: `sudo blopctl update` (nowy hub: tabele udostępnień i propozycji, zaproszenia z paczek lokalnych).

## 2026-12-14 · 0.7.0: „Zagraj ze mną” z paczki lokalnej
- Na prośbę właściciela dołączone do 0.7.0 (ADR-0016 pkt 10, F-35):
  - hub: zaproszenie z paczki lokalnej z adresem serwera (bez adresu: `local_no_server`), ważne dopóki nadawca gra
    w ten sam zestaw modów (`local:<fingerprint>`), w zaproszeniu `local`, `server`, `fingerprint`;
  - rdzeń: `LocalServer::parse` (adres od znajomego), `prepare_local(…, join_server)` — Quick Play na adres nadawcy;
  - launcher: zasobnik i przycisk „Zaproś” także przy paczce lokalnej z serwerem; pasek zaproszenia z „Dołącz” dla
    mojej paczki o tym samym odcisku (bez niej: nieaktywne, „poproś o udostępnienie”); „Dołącz” przy znajomym łączy
    teraz z jego adresem, a nie z adresem zapisanym w mojej paczce.
- Poprawiony błąd z 0.4.1: pasek zaproszenia pokazywał tylko „Zaproś” (klucz `join.invite` nadpisany tekstem
  przycisku) — teraz `join.invited`: „{nick} zaprasza Cię do gry: {paczka}”.
- Testy: hub 15/15 (nowy przypadek), rdzeń 69+8, Tauri 4, UI 6, svelte-check 0/0, blopctl 41; na dev-stacku 5/5
  (odmowa bez adresu, zaproszenie u odbiorcy, adres do Quick Play, znika po zmianie modów, odrzucenie); pasek obejrzany
  na atrapie Tauri; konta testowe usunięte.

## 2026-12-14 · 0.7.0: test end-to-end na dev-stacku
- Hub w dev-stacku przebudowany (`./dev.sh up`). Dwa konta testowe w Drasl (znajomi na hubie); kod `blop-core` (jak w
  launcherze) na prawdziwym hubie i Modrinth — 18/18 sprawdzeń:
  - A: paczka Fabric 1.21.1 (Sodium, Lithium, Fresh Animations, configi), eksport, udostępnienie B, propozycja dla admina;
  - B: udostępnienie w `/v1/friends`, opis, pobranie configów, `new_shared` + `apply_shared` — 3 pozycje na dysku,
    configi rozpakowane, bez `options.txt`, ten sam fingerprint co u A (działa „Dołącz”), pochodzenie z nickiem A,
    udostępnienie zdjęte po dodaniu;
  - B dodaje Iris (`own`), A usuwa Lithium, dodaje FerriteCore, zmienia configi i udostępnia ponownie → B rozpoznaje
    aktualizację kopii, różnice +FerriteCore −Lithium, po aktualizacji Iris zostaje, nowe configi, stare w `config-backups/`.
- Admin: `hub cli proposals` → `blopctl pack import 1 e2e-import` (przez `dev.sh pack`, propozycja na stdin): `pack.toml`
  z nazwą, loaderem 0.16.14, modami przypiętymi do wersji gracza, configi w `overrides/config/`; `pack update` rozwiązuje
  lock (Java 21).
- Posprzątane: propozycja, paczka testowa, konta testowe; program testowy nie trafił do repo.

## 2026-12-14 · 0.7.0 (d): launcher — udostępnianie w UI
- Tauri (`commands/shares.rs`): `local_share_info` (co pójdzie: mody, resourcepacki/shadery, rozmiar configów, pominięte
  pliki spoza Modrinth), `local_share`, `local_propose`, `share_preview` (lista pozycji, przy nowej wersji mojej kopii —
  różnice), `share_accept` (nowa paczka; przy błędzie usuwana), `share_update` (opcje: zostaw moje dodatki, weź configi),
  `share_decline`; `Social.shares` z `copyId` (moja kopia od tego nadawcy). Zip configów liczony poza wątkiem async.
- Powiadomienie systemowe o udostępnionej paczce (F-36, raz na uruchomienie, stare bez powiadomienia).
- UI wg makiety v4: menu paczki „Udostępnij znajomym…” / „Zaproponuj adminowi…” (`ShareDialog`), sekcja „Udostępnione
  Tobie” w Znajomych z „Podgląd i dodaj” (`ShareAccept`, postęp pobierania) i „Pokaż zmiany”, panel nowej wersji w
  Przeglądzie kopii (`ShareUpdate`, „Później” do końca uruchomienia), baner „Od znajomego” + „Od: <nick> · data” (F-46),
  plakietka Znajomych liczy też udostępnienia; tłumaczenia pl/en.
- `instance::rfc3339(secs)` wydzielone z `now_rfc3339`.
- Sprawdzone: svelte-check 0/0, vitest 6/6, rdzeń 68+8, Tauri 4, clippy czysto; ekrany obejrzane na atrapie Tauri.

## 2026-12-14 · 0.7.0 (c): `blopctl pack proposals|import`
- `blopctl pack proposals` — lista propozycji od graczy (numer, gracz, nazwa, MC, loader, liczba pozycji, configi,
  komentarz; tekst gracza oczyszczony ze znaków sterujących); `--remove <nr>` usuwa propozycję.
- `blopctl pack import <nr> <id>` — proces główny czyta propozycję z CLI huba, a tworzenie `packs-src/<id>` idzie jak inne
  komendy paczek w procesie użytkownika aplikacji (propozycja na stdin). Powstaje `pack.toml` z nazwą, MC, wersją loadera
  i serwerem gracza (pierwsza linia: komentarz „Proposal #N from …”), mody dodane przez `pack add` przypięte do wersji
  gracza (najpierw zależności; nowa opcja `skip_present`), configi rozpakowane przez `blop_core::share::unpack_configs`
  do `overrides/config/` (te same kontrole co w launcherze; zły zip = nic nie zostaje). Pozycje, których nie da się dodać,
  są wypisane jako pominięte.
- Testy: 3 nowe (import, zły zip/id, lista); blopctl 41/41, clippy czysto; `Komendy-blopctl.md` zregenerowana.

## 2026-12-14 · 0.7.0 (b): rdzeń launchera — paczki od znajomych
- `blop-core::share`: opis paczki (`describe`: włączone pozycje z Modrinth, pominięte pliki spoza Modrinth, ikona-przedmiot
  zamiast własnego obrazka, adres serwera), `export` z deterministycznym zipem `config/` (tylko zwykłe pliki, bez dowiązań;
  5 MB / 20 MB / 2000 plików / 5 MB na plik; przekroczenie → bez configów), `check` (te same reguły co hub),
  `unpack_configs` (sha256, tylko ścieżki względne bez `..`/`\\`, bez dowiązań i duplikatów, limity liczone na prawdziwych
  bajtach, przy błędzie nic nie zostaje).
- `local`: `Origin::Shared`, pole `own` (ustawiane przy dodawaniu w paczce od znajomego), `new_shared`, `apply_shared`
  (pierwsza instalacja = aktualizacja pustej paczki; usunięte przez nadawcę zostają, gdy potrzebuje ich dodatek odbiorcy —
  wtedy jako `own`; stan wyłączenia zachowany; configi przez `config-backups/<czas>/`, 3 ostatnie), `shared_diff`,
  `find_shared`; `Api::versions_by_id` (`GET /versions?ids=`, po 100).
- `hub.rs`: `shares` w `Friends`, `IncomingShare`, `Share`, `share`, `propose`, `get_share`, `share_configs` (limit 5 MB),
  `drop_share`, dłuższy limit czasu dla wysyłki; nowe kody `error.hub.*` i `error.local.{badShare,badConfigs,shareVersion}`.
- Tauri: `LocalDetails.sharedBy/sharedAt` (F-46).
- Testy: 5 nowych (opis, walidacja, zip w obie strony, złośliwe zipy, pełny cykl paczki od znajomego), rdzeń 67 + 8;
  clippy czysto.

## 2026-12-14 · 0.7.0 (a): hub — udostępnienia i propozycje
- ADR-0017 zaakceptowany przez właściciela.
- `server/hub/src/shares.ts`: walidacja i przebudowa opisu paczki (`checkPack`), zipy configów w `/data/shares/<sha256>.zip`
  (sygnatura zip, rozmiar, sha256, limity 50 MB na gracza i 1 GB łącznie), `POST /v1/shares` (tylko znajomi, ≤20, zastępowanie
  po `(from, to, sourceId)`, 7 dni), `GET /v1/shares/<id>`, `GET /v1/shares/<id>/configs`, `DELETE /v1/shares/<id>`,
  `POST /v1/proposals` (bez vanilli, 3 na gracza, 100 łącznie), limit 10 wysyłek na godzinę; `shares` w `GET /v1/friends`;
  sprzątanie co godzinę (wygasłe, zipy bez odwołań, pliki tymczasowe).
- Tabele `pack_shares`, `pack_proposals`, `share_sends` (nowe, `CREATE TABLE IF NOT EXISTS` — bez migracji).
- CLI huba: `proposals`, `proposal <nr>` (zip w base64), `proposal-remove <nr>`.
- Po przeglądzie bezpieczeństwa: odczyt udostępnienia tylko między znajomymi (usunięcie ze znajomych wycofuje udostępnienia
  w obie strony); zip zawsze przesyłany i sprawdzany, także gdy taki sam już leży na serwerze (sam hash nie wystarcza);
  opis do 256 KB i najwyżej 100 aktywnych udostępnień na nadawcę.
- Testy: `test/shares.test.ts` (8), razem 15/15; `tsc --noEmit` czysto.

## 2026-12-14 · Architektura 0.7.0 (ADR-0017, proposed)
- **ADR-0017**: opis paczki `schemas/shared-pack.schema.json` (+ przykład, `tools/schemas.py`); zip `config/` osobno
  (5 MB / 20 MB / 2000 plików), w hubie jako `/data/shares/<sha256>.zip`; tabele `pack_shares` (zastępowanie po
  `(from, to, sourceId)`, 7 dni, limity) i `pack_proposals` (3 na gracza, 100 łącznie, bez wygasania, bez vanilli);
  endpointy `/v1/shares`, `/v1/proposals`, pole `shares` w `/v1/friends`; CLI huba `proposals|proposal|proposal-remove`,
  `blopctl pack proposals|import`; `local::create_shared|shared_diff|update_shared`, bezpieczne rozpakowanie configów,
  komendy Tauri i UI wg makiety v4. Kolejność prac (a)–(e).
- `local-pack.schema.json`: `origin` od znajomego (`sharedBy`, `sharedByName`, `sourceId`, `at`), pozycja `own`.
- Decyzje właściciela do makiety (pkt 6a, 9a ADR-0016) zapisane; notatka na kanwie zamknięta.

## 2026-12-14 · Makieta v4: paczki ze znajomymi (0.7.0)
- Strona „v4 — paczki ze znajomymi (0.7.0)” na kanwie (artefakt 797bBfb71u1nx9zeuwtdwV), kopia w
  `wiki/05-design/mockups/v4-friends-packs/`:
  - `ShareDialog`: menu paczki z „Udostępnij znajomym…” i „Zaproponuj adminowi…”; okno z listą znajomych (online
    i offline), „Co dostaną”, ostrzeżenie o pominiętym `custom-tweaks.jar`, ważność 7 dni;
  - `ShareIncoming`: Znajomi u odbiorcy, sekcja „Udostępnione Tobie” (nowa paczka: Odrzuć / Podgląd i dodaj; nowa wersja
    posiadanej kopii: Pokaż zmiany), podgląd z nazwą u odbiorcy, listą modów i rozmiarem, pasek pobierania po dodaniu;
  - `ShareReceived`: paczka od znajomego, „Od: Kassek · 14 grudnia” (forma „Od: <nazwa>” bez odmiany nicku), panel nowej
    wersji (dodane / usunięte / aktualizacje, „Zostaw moje dodatki”, „Weź configi od …”);
  - `ProposeAdmin`: okno propozycji z komentarzem i terminal z `blopctl pack proposals`, `pack import`, `--remove`.
- `LocalBanner`: prop `subtitle` (domyślny tekst jak w v3).
- Pytania z notatki zamknięte przez właściciela (ADR-0016 pkt 6a, 9a): dodatki odbiorcy zostają, configi od nadawcy
  (stare do kopii zapasowej), propozycja dla admina bez informacji zwrotnej.

## 2026-12-14 · Pętla ustaleń 0.7.0 (paczki ze znajomymi)
- **ADR-0016** (accepted): F-37 udostępnianie paczki lokalnej przez hub — włączone projekty Modrinth + spakowany
  `config/` (5 MB), bez wyłączonych modów, `options.txt` i jarów spoza Modrinth (ostrzeżenie); kilku znajomym naraz, ważne
  7 dni; F-45 Dodaj/Odrzuć z podglądem; kopia niezależna (ponowne udostępnienie = propozycja aktualizacji); F-46
  „Od Kuby · data”; F-31 „Zaproponuj adminowi” przez hub + `blopctl pack proposals|import`.
- Bez zmian: „Dołącz” bez pasującej paczki nieaktywne. Poza 0.7.0: „Zagraj ze mną” z paczki lokalnej, import
  `.mrpack`/jarów, kopia na nowszą wersję MC; odrzucone: status udostępnienia u wysyłającego.
- `features.md` (F-31, F-37, nowe F-45, F-46, zamknięte pytania), ADR-0010 (link), TODO (kolejne kroki: makieta,
  architektura).

## 2026-12-13 · Wydanie 0.6.0
- `bump_version.py 0.6.0`, tag `v0.6.0`: paczki lokalne graczy (V-12, ADR-0010, ADR-0015) — tworzenie od zera
  i z paczki serwera, Modrinth (wyszukiwarka, karta moda, zależności, kontrola jarów), włącz/wyłącz, aktualizacje,
  duplikat, nazwa i ikona, usuwanie, „Dołącz” do paczki lokalnej znajomego; hub z obecnością i zgłoszeniami
  z paczek lokalnych.
- `release.yml` zielone (run 49164290638): NSIS, AppImage, .deb, blopctl x86_64/aarch64, obraz huba; sprawdzone `latest.json`
  0.6.0 (Windows + Linux), `SHA256SUMS`, `install-launcher.sh` = plik z repo. Opublikowane jako „latest” 2026-12-14 z opisem;
  wiki GitHuba opublikowana (nowa strona `Wlasne-paczki`).
- 🧑 Na serwerze: `sudo blopctl update` (nowy hub — migracja bazy sama dopisuje kolumny).

## 2026-12-13 · 0.6.0: poprawki przed wydaniem (po teście właściciela)
- Błędy paczek lokalnych z kodem: `Error::Local { code, name }` (`local.alreadyIn`, `notAllowed`, `noVersion`,
  `incompatible`, `badName`, `badIcon`, `missingFile`, `noLoaderBuild`), tłumaczone w UI z nazwą moda — zamiast
  angielskiego tekstu z rdzenia.
- Start: paczka lokalna grana później niż paczki serwera zajmuje „Ostatnio grane”; nowa sekcja „Twoje paczki”
  (karty z ikoną, loaderem, liczbą modów) z kartą „Nowa paczka”.
- Wyszukiwarka Modrinth: chipy kategorii (po kilka na rodzaj, łączone „i”, maks. 3), komenda `local_search` przyjmuje
  `categories` (walidowane).
- Nadal poza zakresem (0.7.0): „Zagraj ze mną” z paczki lokalnej, wysyłanie paczki znajomemu (F-37), własne pliki /
  `.mrpack`.

## 2026-12-13 · 0.6.0 (e): interfejs paczek lokalnych
- Tauri `commands/local.rs` (20 komend): lista/szczegóły, wersje MC dla loadera, tworzenie, kopia paczki serwera,
  duplikat, statystyki, usuwanie, nazwa i ikona (ziarno albo własny PNG 64×64 przeskalowany w UI), adres serwera,
  ustawienia, wyszukiwanie i karta projektu Modrinth, dodawanie (z zależnościami i kontrolą jarów), usuwanie (proponuje
  usunięcie osieroconych zależności), włącz/wyłącz, aktualizacje, Graj/Napraw, folder.
- Wspólne `watch_game` (obecność, analiza awarii, `GameExited`) dla paczek serwera i lokalnych; obecność w huba jako
  `Presence`; zgłoszenie awarii z paczki lokalnej (`local:<id>`) czyta jej log i folder.
- Znajomi: `local`, `server`, `matchingLocal` (moja paczka o tym samym odcisku) → „Dołącz” tylko z adresem i pasującą
  paczką; na listach „Nazwa (własna) · adres/singiel”.
- UI (wg makiet v3): sekcja paczek w pasku bocznym + „Nowa paczka”, kreator (Od zera / Kopia paczki serwera), baner,
  Przegląd (zawartość, aktualizacje, gra wieloosobowa), Zawartość (filtry, aktualizacje, przełączniki, panel Modrinth
  z kartą moda i galerią), Ustawienia (RAM, JVM, rozdzielczość), menu ⋯ i okna dialogowe; vanilla: wyjaśnienia w Modach
  i Shaderach. Zakładka nazywa się „Zawartość” (mody, resourcepacki i shadery razem).
- Sprawdzone: `svelte-check` bez uwag, testy, clippy; zrzuty ekranów w przeglądarce z atrapą komend Tauri (wszystkie
  ekrany, przewijanie z panelem, menu, okna). Pełny test w prawdziwym oknie — krok (f).

## 2026-12-13 · 0.6.0 (d): hub — obecność i zgłoszenia z paczek lokalnych
- blop-hub:
  - `presence` przyjmuje `local: true` + `packName` + `server` (host[:port], walidowany) + `fingerprint` (sha256),
    bez `packId`;
  - `friends` zwraca `local`, `server`, `fingerprint` (tylko znajomym), `online` zwraca `local`; wyjście z gry
    czyści pola;
  - zgłoszenia awarii z `local` i `packName` (znaki sterujące usunięte); CLI admina pokazuje „lokalna:<nazwa>”;
  - migracja addytywna (`ALTER TABLE ADD COLUMN`, sprawdzona na bazie w starym schemacie i przy ponownym otwarciu).
- `blop-core::hub`: `Presence::PlayingLocal`, nowe pola `Friend`/`OnlinePlayer`/`CrashReport` (zgodne ze starszym hubem).
- Testy: nowy test huba (obecność lokalna, walidacja, powrót do paczki serwera) + zgłoszenie lokalne.
- **Po wydaniu 0.6.0 serwer potrzebuje `sudo blopctl update`** (nowy hub).

## 2026-12-13 · 0.6.0 (c): uruchamianie paczek lokalnych, wersje loaderów, kontrola zależności z jarów
- `play::prepare_local`: MC + loader (albo vanilla), sprawdzenie i naprawa plików, Quick Play z adresem paczki,
  RAM z ustawień paczki lub domyślny.
- `loaders::versions`: wersje MC obsługiwane przez Fabric, NeoForge i Forge oraz najnowszy stabilny build; obsługuje
  numerację NeoForge `YY.B.C.D` dla MC 26.x. Lista wersji: tylko pełne wydania.
- `blop-core::modmeta` + `local::missing_dependencies`/`add_missing`: zależności czytane z metadanych jarów (też
  osadzonych). Powód: Moonlight i Supplementaries na Fabric nie deklarują w Modrinth Fabric API. Braki są dociągane
  z Modrinth automatycznie.
- `--example local`: narzędzie deweloperskie (create/search/add/toggle/updates/copy/duplicate/delete/play).
- Sprawdzone end-to-end na prawdziwych danych:
  - Fabric 1.21.1: Supplementaries+Moonlight, Complementary→Iris→Sodium, Jade → automatycznie Fabric API;
  - usunięty mod pobrany ponownie przy „Graj”; instalacja Java + MC + Fabric; komenda startu zbudowana;
  - NeoForge 1.21.1: Supplementaries+Moonlight.

  Okna gry nie uruchamiałem (test ręczny).

## 2026-12-13 · 0.6.0 (b): moduł paczek lokalnych w blop-core
- Shadery także na Forge (decyzja właściciela): Oculus zamiast Irisa (na 1.20.1 dociąga Embeddium); zakładki Mody/
  Resourcepacki/Shadery zawsze widoczne, w vanilli z wyjaśnieniem (ADR-0015 §4).
- `blop-core::local`:
  - typy `pack.json` zgodne ze schematem (przykład przechodzi w obie strony); `Paths::local_packs()`;
  - `create`, `list`/`load`/`save` (atomowo), blokada per paczka;
  - `copy_server_pack` (z manifestu w cache: Modrinth → pozycje do aktualizacji, reszta `file`; bez `saves/`, `logs/`,
    `screenshots/`, opcjonalnie bez `options.txt` i resourcepacków/shaderów);
  - `duplicate`, `stats`/`delete`;
  - `rename`/`set_icon` (PNG do 1 MB)/`set_server`/`set_settings`;
  - `add` (staging → sha1 → przeniesienie), `remove` (zwraca osierocone zależności), `set_enabled` (`.disabled`);
  - `check_updates` (osobno dla modów, resourcepacków i shaderów; bez alpha) i `apply_updates` (z nowymi wymaganymi
    zależnościami); `check_files`/`repair` przed „Graj”; odcisk zestawu modów.
- 7 nowych testów (bez sieci: `Downloader` pomija pliki już zgodne z haszem).

## 2026-12-13 · 0.6.0 (a): klient Modrinth w blop-core
- `blop-core::modrinth`:
  - wyszukiwanie (facets: typ, wersja MC, loader, Iris dla shaderów, kategorie; sortowanie), projekt ze szczegółami;
  - wybór wersji (najnowsza release, inaczej beta; nigdy alpha);
  - `resolve` (zależności `required` rekurencyjnie, przypięte `version_id`, pomijanie tego, co już jest w paczce,
    błąd przy `incompatible` z paczką lub między nowymi plikami, limit głębokości 8, shader → Iris, vanilla bez modów);
  - `updates` (`POST /version_files/update`). Dostęp przez trait `Api`, więc logika jest testowana na atrapie.
- `Http::post_json` z tymi samymi ponowieniami co `get`.
- Testy: 7 jednostkowych + `live` (ręcznie, `--ignored`). Na prawdziwym API: Supplementaries → Moonlight;
  Complementary → Iris (beta) → Sodium; Fresh Animations; aktualizacje po sha1.

## 2026-12-13 · Architektura paczek lokalnych (ADR-0015)
- **ADR-0015**:
  - folder `local-packs/<id>/` z `pack.json` (nowy schemat `local-pack.schema.json` + przykład, sprawdzane w
    `tools/schemas.py`); zawartość zmieniana od razu przy akcji gracza, „Graj” tylko sprawdza i naprawia;
  - wyłączanie modów przez sufiks `.disabled`; nowy klient `blop-core::modrinth` (wyszukiwanie, szczegóły, wybór wersji
    release→beta, zależności `required`, aktualizacje jednym `POST /version_files/update`, Iris dla shaderów);
  - listy wersji MC/loaderów w kreatorze;
  - hub: obecność `local` + `server` + odcisk zestawu modów, „Dołącz” tylko przy pasującej paczce u znajomego;
    zgłoszenia awarii z oznaczeniem paczki lokalnej.
- `app-structure.md`, `modrinth-api.md` uzupełnione; plan implementacji (a)–(f) w TODO.

## 2026-12-13 · Makiety V-12: ikony modów i podgląd moda
- Na prośbę właściciela: w zakładce Mody i w panelu „Dodaj zawartość” ikony projektów (w makiecie własne pikselowe
  zastępniki; w aplikacji `icon_url` z Modrinth) zamiast liter; karta szczegółów moda w panelu (ikona, autor, kategorie,
  galeria, wersja dla loadera/MC, strona klient/serwer, zależności, opis) z „Dodaj do paczki” i linkiem „Modrinth ↗”;
  otwierana z wyniku wyszukiwania i z nazwy moda na liście. Zapis: `features.md`, ADR-0010 pkt 20.

## 2026-12-13 · Makiety V-12: paczki lokalne
- Nowa strona „v3 — paczki lokalne (0.6.0)” na kanwie projektu (artefakt 797bBfb71u1nx9zeuwtdwV), kopia w
  `wiki/05-design/mockups/v3-local-packs/`:
  - kreator „Nowa paczka”: tryb od zera (nazwa, ikona generowana/losowana/obrazek, loader, wersja MC, tylko pełne wydania)
    i kopia paczki serwera (co skopiować: ustawienia gry, resourcepacki i shadery, światy — domyślnie bez);
  - Przegląd: zawartość, „Dostępne aktualizacje (N)”, adres serwera i podgląd tego, co widzą znajomi; menu „⋯”: Duplikuj,
    Zmień nazwę i ikonę, Otwórz folder, Usuń;
  - Mody: filtr typu, pasek aktualizacji, przełączniki wyłączania (F-43), wysuwany panel „Dodaj zawartość” (Modrinth,
    zakładki Mody/Resourcepacki/Shadery, kategorie, sortowanie, „W paczce”, zależności dodawane same);
  - okna: usuwanie (liczba światów, rozmiar), zmiana nazwy i ikony (8 ikon-przedmiotów + własny obrazek), „Teraz online”
    z dopiskiem „(własna)” i „Dołącz” tylko przy adresie serwera.
- Komponenty: nowy `LocalBanner`; `Sidebar` z opcjonalną sekcją paczek lokalnych (prop `local`, domyślnie wyłączony — v2 bez zmian).

## 2026-12-13 · Pętla ustaleń: lokalne paczki gracza (0.6.0)
- Trzy rundy z właścicielem (ADR-0010 „Runda 2”, pkt 9–19; `features.md`, `views.md` V-12, R-20):
  - zakres 0.6.0: F-30 tworzenie + mody, F-33 kopia paczki serwera, F-32 widoczność u znajomych; F-31 „Zaproponuj adminowi”
    i F-37 „Udostępnij znajomemu” → 0.7.0;
  - loadery: Fabric, NeoForge, Forge + vanilla (zmiana pkt 8: vanilla jako opcja kreatora); tylko pełne wydania MC;
    wersja MC i loader stałe od utworzenia;
  - z Modrinth także resourcepacki i shadery; bez własnych `.jar` i `.mrpack`; singiel + dowolny serwer (adres w ustawieniach);
  - aktualizacje modów ręczne z podpowiedzią „Dostępne aktualizacje (N)”;
  - kopia paczki serwera: mody, configi, `options.txt`, resourcepacki, shadery; światy na życzenie;
  - przeglądarka: wysuwany panel „+ Dodaj zawartość” w zakładce Mody; znajomi widzą nazwę z dopiskiem „własna”;
  - usuwanie paczki po potwierdzeniu (liczba światów, rozmiar).
- Przyjęte propozycje: F-42 Duplikuj, F-43 wyłączanie modów bez usuwania, F-44 zmiana nazwy i ikony.
- Dalej: makieta V-12, architektura, implementacja (TODO pkt 6).

## 2026-12-13 · Przegląd PR-ów Dependabota
- #1 setup-node 5→7.2 (v6: automatyczny cache tylko dla npm — mamy `cache: npm` jawnie), #2 paths-filter 3→4 (runtime
  node24), #3 setup-python 6→7 (usunięte `pip-install` — nieużywane), #5 checkout 5→7 (dane logowania w osobnym pliku,
  blokada checkoutu forków przy `pull_request_target` — nie używamy, `git push` w workflow brak): bez zmian u nas.
- #4 tauri-action 0.6.2→1.0.0 — **łamie wydania**: `includeUpdaterJson` → `uploadUpdaterJson` (stara nazwa ignorowana =
  brak `latest.json`, launchery przestałyby się aktualizować). Dopisany commit z nową nazwą na gałęzi PR + scalenie
  `main` (konflikt w `release.yml`). Inne zmiany v1: adresy w `latest.json` przez API GitHuba (`tauri-plugin-updater`
  2.14.1 wysyła `Accept: application/octet-stream` — działa; pobranie aktualizacji liczy się do limitu API 60/h na IP),
  akcja nadpisuje nazwę i opis istniejącego wydania (opis i tak ustawiamy po buildzie).
- Checki CI na tych PR-ach to głównie pominięte joby (filtr ścieżek) — nie dowodzą działania; `release.yml` sprawdzi
  dopiero najbliższe wydanie. Nowe joby dodane po otwarciu #5/#1 nadal mają `@v5` — Dependabot zaproponuje je osobno.

## 2026-12-13 · Wydanie 0.5.0
- `bump_version.py 0.5.0`, tag `v0.5.0`: Forge, ikony-przedmioty, peleryny + galerie skinów/peleryn, natywne
  `blopctl pack`/`announce`, skrypt instalacyjny dla Linuksa, opisy w pomocy `blopctl`. Wiki GitHuba publikowana razem z wydaniem
  (właściciel utworzył pierwszą stronę).
- `release.yml` zielone (run dla 4a4435c); sprawdzone: `SHA256SUMS` + podpis (`self-verify`), `latest.json` 0.5.0 (Windows,
  AppImage, .deb), `install-launcher.sh` = plik z repo. Opis wydania z sekcjami launcher / Linux / serwer / aktualizacja;
  opublikowane jako „latest”. Wiki: 12 stron w `blop-launcher.wiki.git`. Skrypt instalacyjny sprawdzony na opublikowanym
  wydaniu (podstawiony `HOME`).
- 🧑 Na serwerze: `sudo blopctl update` (0.4.1 → 0.5.0), potem galerie z `server/gallery/README.md`.

## 2026-12-13 · README od nowa + wiki na GitHubie
- README: funkcje, instalacja launchera (Windows, skrypt Linux, AppImage/.deb), instalacja serwera (`install.sh`,
  kreator, pierwsza paczka, serwer gry, zaproszenie), uwaga o własnym buildzie launchera, rozwój, linki do wiki.
- Wiki GitHuba: źródło w `docs/github-wiki/` (Home, Instalacja launchera, Pierwsze kroki, Instalacja serwera, Paczki
  modów, Serwer gry, Gracze i ogłoszenia, Kopie i aktualizacje, Rozwiązywanie problemów, Rozwój projektu, pasek boczny).
  `Komendy-blopctl.md` generowana z `blopctl --help` (`tools/gh_wiki.py gen`, stała szerokość 100; CI `--check`
  w jobie `blopctl`); `tools/gh_wiki.py publish` wypycha strony do `blop-launcher.wiki.git`.
- `blopctl`: opisy wszystkich argumentów w pomocy (wcześniej gołe `<PACK>`, `<NAME>`, `-y`…), bez wewnętrznych
  odnośników (F-10, ADR-0012); `pack add <slug>` bez prefiksu = Modrinth (jak w `pack remove`).
- CLAUDE.md: `docs/github-wiki/`, `tools/gh_wiki.py` i obowiązek aktualizacji wiki przy zmianach komend.
- Otwarte: repozytorium wiki powstaje dopiero po zapisaniu pierwszej strony w przeglądarce (właściciel) — potem `publish`.

## 2026-12-13 · 0.5.0 skrypt instalacyjny dla Linuksa zamiast AUR
- Decyzja właściciela: bez AUR; instalacja „jak Discord/Steam” — wybrany skrypt (opcje: skrypt, własne repo APT/DNF,
  Flatpak). Zapis w ADR-0008 („Zmiana 2026-12-13”), self-update, ci-release, mvp, README (sekcja Instalacja).
- `app/packaging/install-launcher.sh` (wydanie: `releases/latest/download/install-launcher.sh`, `curl … | bash`):
  bez roota; AppImage z najnowszego wydania (API GitHuba, suma `digest` sprawdzana) → `~/.local/opt/blop-launcher/`,
  podmiana przez `rename`; ikony z wnętrza AppImage; `blop-launcher.desktop` (Gry, `StartupWMClass`, `blop://`);
  `~/.local/bin/blop-launcher`; bez FUSE — `APPIMAGE_EXTRACT_AND_RUN=1` i podpowiedź `fuse3`. `--uninstall` zostawia
  dane, `--purge` usuwa je po wpisaniu „usuń” (z folderem przeniesionym przez F-40). `BLOP_APPIMAGE` = plik lokalny.
- Sprawdzone lokalnie w podstawionym `HOME`: instalacja z prawdziwego wydania 0.4.1 (plik identyczny z wydaniem),
  aktualizacja, odinstalowanie, odmowa `--purge` bez potwierdzenia, błędne repozytorium; `desktop-file-validate` OK.
  Wydanie 0.4.1 ma statyczny runtime AppImage (wystarcza `fusermount`, bez `libfuse2`).
- CI: job `installer` (shellcheck + `test-install-launcher.sh` z atrapą AppImage); `release.yml` dołącza skrypt
  do wydania i podaje polecenie w opisie. Komentarze o AUR usunięte z updatera.

## 2026-12-13 · 0.5.0 dev-stack na `blopctl pack`, pack-builder (TS) usunięty
- Decyzja właściciela: jedna implementacja narzędzia paczek. `tools/pack-builder/` usunięty razem z jobem CI
  i obrazem `blop-pack-builder` w wydaniach (stare wersje 0.2–0.4 mają swoje obrazy w GHCR).
- `server/scripts/pack.sh <data> <domena> pack|announce …` — buduje `blopctl` (cargo albo `BLOPCTL_BIN`) i uruchamia
  go na folderze danych przez tę samą zmienną `BLOPCTL_PACK_ENV`, co proces potomny roota; odmawia jako root.
  `./dev.sh pack|announce …`, `./prod.sh pb|keygen` z niego korzystają; usługa `pack-builder` zniknęła z `compose.yaml`.
- CI `server`: dev-stack wydaje paczkę i ogłoszenie przez `./dev.sh pack`, więc smoke sprawdza też `packs.localhost`.
- Dokumentacja: strona wiki narzędzia paczek przepisana pod `blopctl pack` (id `pack-builder` bez zmian), README,
  CLAUDE.md, ci-release, vps-server, deployment, opisy schematów, ADR-0011 p. 12 oznaczony jako zrealizowany.
- AUR: właściciel rezygnuje (wymaga publikacji w oficjalnym repozytorium) — zamiast tego skrypt instalacyjny (następny wpis).

## 2026-12-13 · 0.5.0 `blopctl pack`/`announce` natywnie w Rust
- Port `tools/pack-builder` (TS) do `server/blopctl/src/pack/` 1:1: `list`, `init`, `add` (Modrinth z zależnościami,
  `direct:`, `--optional/--off`, `--server-only/--client-only`), `remove`, `set-server`, `update`, `release` (lockfile,
  pliki direct, overrides z zasadami, changelog z migawki, ikona/baner, katalog z serialem, ogłoszenie „nowa wersja”),
  `verify`, `keygen`; `announce add|list|remove`. Schematy JSON wbudowane w binarkę (crate `jsonschema`), podpis Ed25519
  z kluczem PKCS#8 PEM (zgodny z kluczami z Node), `serde_json` z `preserve_order` (kolejność pól jak w TS).
- Uprawnienia: jako root `blopctl` uruchamia sam siebie jako uid 1000 (`BLOPCTL_PACK_ENV`) — prawa dawnego kontenera;
  `icon`/`banner` bez zmian. `setup` tworzy klucz natywnie, `game add` ustawia adres natywnie.
- Compose bez usługi `pack-builder`; `images.pack_builder` czytane ze starych configów i pomijane przy zapisie,
  `setup --pack-builder-image` ignorowana (stare polecenia działają). Podkomendy z polską pomocą w clap.
- Zgodność sprawdzona lokalnie na prawdziwym Modrinth: Rust 1.0.0 → TS 1.0.1 → Rust 1.1.0 na tym samym stanie, każde
  zweryfikowane drugą implementacją; te same pola manifestu/katalogu. Testy: 38 w `blopctl` (glob, wersje, edycje
  `pack.toml`, ogłoszenia, podpis + przykładowy katalog podpisany przez TS, wersje loaderów z atrapą HTTP).
- CI (job `blopctl`): bez budowania obrazu pack-buildera; nowe: pliki publiczne należą do uid 1000, klucz 0600,
  `pack verify`, `announce add/list/remove` widoczne w katalogu przez HTTPS, odrzucenie `cf:`.
- Otwarte: czy usunąć wersję TS (dev-stack nadal jej używa) — pytanie do właściciela.

## 2026-12-13 · 0.5.0 F-41: ikony-przedmioty zamiast bloków
- Prośba właściciela: bloki „ruda” się nie podobają → pikselowe przedmioty 16×16 (własna grafika, bez tekstur Mojanga):
  miecz, kilof, mikstura, klejnot, jabłko, klucz, księga, tarcza × 8 kolorów materiału, wybór z id paczki (FNV-1a +
  mieszanie fmix32 — same niskie bity FNV dawały powtórki). Przedmiot przezroczysty, 40 px na kaflu 48 px podbarwionym
  kolorem materiału.
- Animacja po najechaniu (ikona lub przycisk w pasku bocznym): podskok o 1 piksel grafiki + przechył −8° (`steps(2)`),
  jednorazowy błysk przesuwający się po kształcie przedmiotu (maska z tego samego SVG); `prefers-reduced-motion` wyłącza.
  Własne ikony z `blopctl pack icon` bez zmian.
- Dodane na prośbę właściciela: siekierka, pochodnia (płomień w kolorze materiału), łuk ze strzałą (grot w kolorze
  materiału), kwiatek-tulipan (płatki w kolorze materiału) → 12 przedmiotów × 8 kolorów. Uwaga: wybór przedmiotu zależy
  od liczby przedmiotów, więc istniejące paczki dostały inne ikony (np. `initial-pack` → mikstura).

## 2026-12-13 · 0.5.0 loader Forge (od 1.12.2)
- Inspekcja instalatorów (tylko odczyt) 1.12.2-14.23.5.2860, 1.16.5-36.2.39, 1.20.1-47.3.0: wszystkie w nowym formacie
  (`install_profile.json` + `version.json` + `maven/`); 1.12.2 bez processorów (launchwrapper, Java 8), 1.16.5 — 4
  processory MCP, 1.20.1 — jak NeoForge. Jedna ścieżka zamiast planowanych dwóch; stare instalatory z `versionInfo` →
  czytelny błąd.
- `blop-core`: `loaders::neoforge` → `loaders::forge` z `Flavor {Forge, NeoForge}` (Maven, nazwa profilu
  `<mc>-forge-<v>`, wersja krótka lub pełna); rozpakowanie `maven/` z instalatora do `libraries/` (bez `..`); biblioteki
  z pustym `url` zostają na classpath (sprawdzane po processorach).
- Natywne biblioteki sprzed 1.19 (`natives` + `classifiers`): `Library::native`, pobieranie w `install_vanilla`,
  `launch::extract_natives` przed startem (z `extract.exclude`). Dotąd odrzucane — teraz działa też czysta wanilia 1.12.2–1.18.
- Błąd w `merge_onto`: deduplikacja w obrębie listy wanilii gubiła `lwjgl-glfw` 3.2.2 w 1.16.5 (wpis 3.2.1 tylko dla
  macOS był pierwszy) — teraz tylko „loader nad rodzicem”, test regresji.
- Znalezisko: na CachyOS/Arch (`zlib-ng-compat`) Java Mojanga używa systemowego `libz`, więc jarsplitter daje inne sha1
  niż w `outputs` instalatora (sprawdzone: niezależne od strefy czasowej). Niezgodność wyjścia processora = ostrzeżenie
  w `install.log` (`!!`), brak pliku = błąd.
- Sprawdzone lokalnie: Forge 1.12.2, 1.16.5, 1.20.1 i NeoForge 1.21.1 — instalacja i start do menu głównego.
- pack-builder: `init --loader forge`, `latest` z `promotions_slim.json` (recommended → latest), `1.20.1-47.3.0` →
  `47.3.0` (itzg `FORGE_VERSION`), Forge < 1.12.2 odrzucany; testy. Crash: wzorce wyjątków Forge. UI: `loaderName()`
  (Forge w chipach). `spike-install.yml`: kroki Forge (Windows do sprawdzenia ręcznym uruchomieniem).

## 2026-12-13 · 0.5.0 galeria skinów + gotowe skiny i peleryny
- Prośba właściciela: galeria skinów jak peleryn. `blopctl` `capes.rs` → `gallery.rs` (rodzaj cape/skin):
  `blopctl skin add <id> <plik> [--name] [--slim]|list|remove`, `skins/index.json` (`slim` tylko gdy prawda); Caddy:
  `skins/index.json` bez cache. Rdzeń: `auth::gallery` (wspólne `list`/`image` z kontrolą sha256 i formatu), Tauri
  `gallery_get(kind)` (zamiast `cape_gallery`), `GalleryItemView.slim`. UI: galeria pod skinem w Konto (miniatury
  `SkinPreview`, zaznaczenie bieżącego, jedno kliknięcie — bez hasła).
- `server/gallery/`: 6 skinów (Odkrywca, Górnik, Rycerz, Czarodziejka-slim, Ninja, Robot) i 6 peleryn (Blop, Nocne niebo,
  Ogień, Las, Ocean, Tęcza) — własna grafika pikselowa CC0 z `make.py` (bez zależności; peleryny z obszarem elytry),
  README z komendami wgrania (pobranie z GitHuba + `blopctl skin|cape add`). Gotowych skinów z sieci nie pobierano
  (niejasne licencje, zasoby Mojanga).
- CI (job `blopctl`): galeria skinów z plikami z repo, `--slim` w indeksie, odrzucenie złego rozmiaru i `--slim` dla peleryny.

## 2026-12-13 · 0.5.0 F-22 peleryny (ADR-0014)
- Research + test na własnym kontenerze Drasl 4.0.2: API Minecraft Services Drasla nie przyjmuje peleryn (profil zawsze
  `capes: []`); działa tylko `PATCH /drasl/api/v3/players/{uuid}` (`capeBase64`/`deleteCape`) z tokenem API z
  `POST /drasl/api/v3/login`. Zwykły gracz: tylko własny gracz, 64×32, bez `capeUrl`; `textures.CAPE.url` w serwerze sesji.
  Token API jest stały i nieunieważnialny przez API.
- Decyzje właściciela (ADR-0014): hasło przy każdej zmianie (nic nie zapisujemy), własny plik + galeria admina.
- `blop-core::auth::cape` (`check_png` 64×32 ≤ 64 KB, `set`, `gallery` z `capes/index.json` obok katalogu, `gallery_image`
  z kontrolą sha256), `Error::Cape` (`cape.badFile|noPlayer|rejected`), `Skin.cape` z serwera sesji, `skin::cape_texture`.
- Tauri: `SkinView.cape`, `cape_set(pngBase64|null, password)`, `cape_gallery`. UI: `CapePanel` w widoku Konto (podgląd
  zewnętrznej strony, wgrywanie, usuwanie, galeria z zaznaczeniem bieżącej, formularz hasła), teksty PL/EN.
- `blopctl cape add|list|remove` (`capes.rs`, zapis jako uid 1000 jak `pack icon`); Caddy: `capes/index.json` bez cache.
  CI (job `blopctl`): odrzucenie złego rozmiaru, dodanie, `index.json` i PNG przez HTTPS (suma się zgadza), usunięcie.
- 🧑 Do sprawdzenia ręcznie w launcherze: wgranie/usunięcie peleryny i wybór z galerii (GUI poza CI).

## 2026-12-13 · 0.5.0 F-41 ikony paczek
- Przyczyna „zielonego boxa”: `pack-builder init` zapisywał zastępczą ikonę 32×32 w kolorze szmaragdu, a launcher pokazywał
  ją jak prawdziwą. Teraz `init` jej nie tworzy (`icon` w szablonie zakomentowane z podpowiedzią), `pack release` pomija
  plik o jej sha256, a launcher (`pack_assets`, `has_icon`) traktuje go jak brak ikony — istniejące paczki (np.
  `initial-pack`) dostaną nową ikonę od razu po aktualizacji launchera, bez ponownego wydania.
- Launcher: `app/src/lib/design/packIcon.ts` — ikona 16×16 z id paczki (FNV-1a + mulberry32): kamień (stone/deepslate/tuff)
  w 4 odcieniach, 4–6 bryłek rudy (8 kolorów: szmaragd, diament, złoto, redstone, lapis, ametyst, miedź, kwarc) z jasnym
  lewym-górnym i ciemnym prawym-dolnym pikselem + cień na kamieniu, krawędź bloku; SVG `data:` z cache. `PackIcon.svelte`
  bierze `id`. Testy: deterministyczność, różne paczki → różne ikony.
- `blopctl pack icon|banner <paczka> <plik>|--remove` (nowy `packimg.rs`): sprawdzenie formatu/rozmiaru, kopia do
  `packs-src/<id>/` (uid 1000), klucz w `[pack]` pack.toml (edycja tekstowa z zachowaniem reszty pliku); `pack --help`
  dopisuje te komendy. CI (job `blopctl`): brak ikony po `init`, odrzucenie nie-PNG, ustawienie ikony, `icon` w katalogu po wydaniu.
- Poprawka bezpieczeństwa (przegląd automatyczny): `packs-src` należy do uid 1000 (na obrazach Ubuntu to też zwykły
  użytkownik `ubuntu`) — podłożone dowiązanie zamiast `icon.png`/`pack.toml` pozwoliłoby rootowi nadpisać, oddać lub
  ujawnić dowolny plik. Teraz `pack icon|banner` czyta i zapisuje `packs-src` procesem z uid/gid 1000 (bez grup roota),
  a nazwa paczki jest sprawdzana jak w `pack init` (bez `../`).

## 2026-12-13 · Plan 0.5.0
- Właściciel ustalił zakres 0.5.0: F-41 ikony paczek (nowe: generowany blok MC w launcherze — wariant A, + `blopctl pack
  icon|banner`), F-22 peleryny, loader Forge, pakiet AUR, natywne `pack`/`announce` w `blopctl`. Wpis F-41 w `features.md`,
  plan w `TODO.md` „Teraz” pkt 5. Lokalne paczki gracza przesunięte za 0.5.0.

## 2026-12-13 · Wydanie 0.4.1 + zamknięcie sesji
- `bump_version.py 0.4.1`, tag `v0.4.1` (F-36 powiadomienia, „Zaproś” bez zasobnika); `release.yml` zielone, sprawdzone `SHA256SUMS` + podpis, `install.sh`, `latest.json`, obrazy GHCR 0.4.1; opublikowane jako „latest”. Serwer bez zmian.
- Stan na koniec sesji: produkcja `bloppo.pl` na `blopctl` (hub 0.4.0, serwer gry `initial-pack` z `auto_connect`),
  launcher 0.4.1. `deployment.md` — adnotacja o przeprowadzce i planie awaryjnym; `TODO.md` „Teraz” przepisane pod
  następną sesję (zadania właściciela: kopia poza VPS, kopia `~/.tauri`, test na dwóch kontach, testy ręczne 0.3.0;
  następna funkcja: lokalne paczki F-30…F-33/F-37 od pętli pytań).
- Lekcje z przeprowadzki: placeholder w komendzie (`blop-XXXX`) wkleja się dosłownie — w instrukcjach dawać polecenie
  wyliczające ścieżkę; ręczna edycja `pack.toml` potrafi zdublować `[server]` (pack-builder zgłasza błąd TOML, nic nie
  publikuje).

## 2026-12-13 · F-36 powiadomienia + „Zaproś” bez zasobnika (ADR-0013)
- Nowy moduł `src-tauri/src/notify.rs`: powiadomienia systemowe tylko przy schowanym/zminimalizowanym oknie (w widoku
  launcher pokazuje to samo: pasek zaproszenia, plakietki, ogłoszenia na Start). Każda rzecz raz na uruchomienie;
  zaproszenia do znajomych, ogłoszenia i wersje paczek z pierwszego sprawdzenia tylko zapamiętywane (start launchera
  nie powtarza starych wiadomości), zaproszenia do gry — od razu (wygasają po 30 min).
  - pętla obecności: zaproszenie do gry, zaproszenie do znajomych, przyjęte zaproszenie (znajomy, który przy
    poprzednim sprawdzeniu był wysłanym zaproszeniem);
  - przy ładowaniu katalogu (`catalog_get`, co 10 min z UI): ważne ogłoszenie (`level = important`), nowa wersja
    zainstalowanej paczki.
- Zdarzenie `PlayInvitesChanged` → `FriendsChanged` (UI odświeża znajomych także po zaproszeniu do znajomych).
- ADR-0013, otwarte pytanie zamknięte (decyzja właściciela): bez zasobnika przycisk „Zaproś” (`InviteButton`) przy
  znajomym online w widoku Znajomi w trakcie gry; `SystemInfo.tray` → `app.tray`.
- 🧑 Do sprawdzenia ręcznie (GUI): powiadomienia przy schowanym oknie (zaproszenie do znajomych, przyjęcie, ważne
  ogłoszenie `blopctl announce … --important`, nowa wersja paczki).

## 2026-12-13 · Wydanie 0.4.0
- `bump_version.py 0.4.0`, tag `v0.4.0`, `release.yml` zielone; sprawdzone: `SHA256SUMS` + podpis, `install.sh`, `latest.json`,
  obrazy GHCR 0.4.0. Opublikowane jako „latest” (F-35 „Dołącz do znajomego”, zaproszenia, poprawka `game add`).
- Produkcja `bloppo.pl` działa już na `blopctl` z serwerem gry `initial-pack` (auto-połączenie przez `[server] auto_connect`).
- 🧑 Dalej: `sudo blopctl update` na VPS, test na dwóch kontach.

## 2026-12-12 · Przeprowadzka `bloppo.pl` na `blopctl` + poprawka `game add`
- Właściciel przeniósł produkcję: `prod.sh backup` → `blopctl setup --restore … --role both` (VPS aarch64, za systemowym Caddy).
- Błąd: `game add` zapisywał serwer i włączał `blop-game-watch.timer` przed wzięciem blokady — timer zaczynał instalację
  pierwszy, a `game add` czekał bez żadnego komunikatu. Teraz blokada jest brana przed zapisem konfiguracji, a każde czekanie
  na blokadę wypisuje, na co czeka (i jak podejrzeć `journalctl -u blop-game-watch -f`).

## 2026-12-12 · 0.4.0 F-35: launcher („Dołącz”, zaproszenia, powiadomienia)
- `blop-core`: `Friend.join`, `Friends.play_invites` (stary hub → puste), `HubClient::invite|drop_invite`, kody
  `hub.not_friend|not_on_server|not_found` (poprawka: `game_servers` na starym hubie faktycznie daje pustą listę);
  `prepare_pack(…, connect)` — połączenie z serwerem paczki niezależnie od auto-połączenia.
- Tauri: `pack_play(…, join)`, `play_invite_send|drop`, `Social.playInvites`, `FriendView.join`; pętla obecności pobiera
  zaproszenia (zdarzenie `PlayInvitesChanged` + powiadomienie systemowe przy schowanym oknie, `tauri-plugin-notification`),
  podmenu „Zaproś do gry” w zasobniku w trakcie gry (potwierdzenie powiadomieniem). Nowe zależności zbus 6 sprawdzone
  (`zruntime`, `zocket`, `zcheapstr` — autor zbus, organizacja z-galaxy).
- UI: `JoinButton` (Znajomi, Start), `JoinDialog` z rozmiarem, pasek zaproszenia, teksty PL/EN.
- Do sprawdzenia ręcznie na dwóch kontach (GUI poza CI).

## 2026-12-12 · 0.4.0 F-35: hub („Dołącz” i zaproszenia)
- Hub: `join` przy grającym znajomym (`ok|singleplayer|restarting|serverDown|noServer` z raportów serwerów gry),
  `playInvites` w `GET /v1/friends`, `POST /v1/play-invites` (tylko znajomi, tylko z serwera, limit), `DELETE` (odrzucenie);
  ważność 30 min i tylko dopóki nadawca gra tę paczkę. Testy: 6/6.
- `blopctl`: `blop-game-report.timer` co 30 s (`game report`) — lista graczy w hubie bez czekania na 2-minutowy cykl aktualizacji.
- `seed/join.ts --stay N`: gracz zostaje w grze, odpowiada na keep-alive (sprawdzone lokalnie 45 s); CI sprawdza, że hub
  widzi gracza na serwerze.

## 2026-12-12 · Pętla F-35 „Dołącz do znajomego” → ADR-0013
- Ustalenia właściciela (3 rundy): dołączanie na **serwer gry paczki** znajomego; „Dołącz” przy znajomym (Start „Teraz online”,
  Znajomi) aktywne tylko, gdy znajomy jest na serwerze (wg raportu serwera gry), nieaktywne, gdy sam grasz; zaproszenie
  „Graj ze mną” wysyłane z menu w zasobniku, ważne dopóki zapraszający gra (max 30 min), dociera paskiem w launcherze
  i powiadomieniem systemowym (kawałek F-36), bez informacji zwrotnej; tylko znajomi; brak paczki → pytanie z rozmiarem.
- ADR-0013 `accepted`, F-35 → 0.4.0. Otwarte: wysyłanie zaproszeń na systemach bez zasobnika.

## 2026-12-12 · Decyzja: bez mapy świata (F-39)
- Właściciel rezygnuje z mapy BlueMap jako części aplikacji (zbędny dodatek). Kto chce mapę, dodaje BlueMap do paczki sam
  (`blopctl pack add <paczka> modrinth:bluemap --server-only`) i sam wystawia jego port. F-39 odrzucone, ADR-0012 pkt 11–12 wycofane.

## 2026-12-12 · Wydanie 0.3.0
- `bump_version.py 0.3.0`, tag `v0.3.0`; `release.yml` zielone (launcher Windows/Linux, `blopctl` x86_64/aarch64, obrazy GHCR).
- Sprawdzone przed publikacją: `SHA256SUMS` + podpis (`blopctl self-verify`), `install.sh` = kopia z repo, `latest.json` 0.3.0,
  obrazy `blop-hub`/`blop-pack-builder:0.3.0` dostępne. Opublikowane jako „latest” z notatkami (serwery gry, zapowiedź
  restartu, folder danych). Zainstalowane launchery i `blopctl update` dostaną 0.3.0 same.

## 2026-12-12 · 0.3.0 krok 5: wejście gracza w CI
- `server/seed/join.ts`: minimalny klient Minecraft Java (protokół 769 = 1.21.4) — konto Blop → Drasl Yggdrasil → dołączenie
  do sesji → szyfrowanie i kompresja → konfiguracja → stan gry; `--skip-session` sprawdza, że serwer odrzuca gracza bez sesji.
- CI (job `blopctl`): `CiPlayer` wchodzi na serwer `demo` z modami (log „joined the game”), bez sesji dostaje `unverified_username`.
- Sprawdzone lokalnie na serwerze gry z dev-stacku (kontener testowy usunięty po próbie).
- Hub: lista serwerów dla graczy zawiera tylko liczbę graczy (bez nicków — uwaga z przeglądu bezpieczeństwa: nicki omijały
  „widoczny tylko dla znajomych”).

## 2026-12-12 · 0.3.0 krok 4: raport serwera gry do huba + zapowiedź restartu
- Hub: tabela `game_servers`, `PUT /v1/game-servers/<pack>` (token maszyn gry z `<data>/game-token`, porównanie w stałym
  czasie), `GET /v1/game-servers` dla graczy, CLI `game-servers|game-report|game-remove`; raport bez świeżości > 10 min = `unknown`.
- `blopctl`: moduł `report` — puls przy każdym `watch`, `updating` z `restartAt` przy odliczaniu, raport po aktualizacji i po
  nieudanym starcie; lokalnie przez CLI huba, z innej maszyny HTTPS z tokenem; `game token` (pokaż / ustaw), pytanie o token
  w kreatorze roli `game` (`--hub-token`), `status` na ServerA pokazuje serwery z innych maszyn, `game remove` czyści wpis.
- Launcher: `HubClient::game_servers` (stary hub bez endpointu → pusta lista), `Social.servers`, komunikat w banerze serwera
  (restart za N min z wersją / nieudany start), teksty PL/EN.
- CI: e2e sprawdza token i raport `demo` 1.0.1 `running` w hubie.

## 2026-12-12 · F-40 zmiana folderu danych + poprawka `blopctl game`
- Decyzje właściciela: jeden „Folder danych” (Java, pliki gry, instancje razem), istniejące pliki przenoszone, docelowo tylko
  pusty folder lub folder z danymi Blop (cudze pliki odrzucane) — F-40, notka w ADR-0008.
- `blop-core`: `Paths::at_base` czyta wskaźnik `data-location.json` w domyślnym folderze; `inspect_target` (ścieżka
  bezwzględna, nie ten sam / zagnieżdżony, pusty albo Blop) i `relocate` (rename z wycofaniem; między dyskami kopia z postępem,
  przełączenie, dopiero potem usunięcie oryginałów; powrót do domyślnego usuwa wskaźnik); `Error::DataDir`; test e2e na plikach.
- Aplikacja: komendy `data_dir_get|pick|check|move` (wybór folderu przez `tauri-plugin-dialog`, blokada przy grze/zadaniu,
  zdarzenie `DataMoveProgress`, restart po sukcesie), sekcja w Ustawieniach, teksty PL/EN; buildy debug liczą folder `-dev`
  od domyślnego folderu, nie od przeniesionego.
- `blopctl game`: komendy RCON (`op`, `say`, `console`, `whitelist`, `pregen`…) czekają, aż serwer startujący po aktualizacji
  będzie zdrowy (CI padało na `pregen` tuż po aktualizacji). CI zielone, w tym pełny test serwera gry.
- Otwarte: ręczny test przeniesienia między dyskami na Windows.

## 2026-12-12 · 0.3.0 krok 3: `blopctl game` (serwery gry)
- Spike'i: `op`/`whitelist add` przez RCON działają dla kont Drasl przed pierwszym wejściem; adres wewnętrzny Drasla nie pomaga
  (Drasl przekierowuje authlib-injector na publiczny BaseURL) → `https://auth.<domena>` przez aliasy Caddy w sieci Dockera,
  dla `*.localhost` truststore z lokalnym CA; obraz itzg przypięty `2026.12.0-java{8..25}`.
- `blopctl`: rola `game` (kreator: usługi / usługi + gra / tylko gra z kluczem katalogu), `config set role`, komendy
  `game add|list|status|start|stop|restart|logs|console|say|op|deop|whitelist|allow|deny|config|update|backup|restore|pregen|remove`,
  timer `blop-game-watch` (co 2 min; po `pack release` od razu), aktualizacja: staging z weryfikacją sum → odliczanie → kopia
  świata → podmiana → zdrowie; nieudany start = serwer wyłączony, wersja nie ponawiana. `status`/`doctor` wg ról, klucz katalogu
  w `status`, kopie światów w `blopctl backup`. pack-builder: `set-server`.
- CI (job `blopctl`, rola `both`): serwer gry z authlib-injector przez Caddy, op/say/config/kopia, nowe wydanie z modem
  tylko-serwerowym instalowane przez timer, `pregen`.
- Zostało (krok 4): raport stanu do huba + ogłoszenie o restarcie w launcherze.

## 2026-12-12 · 0.3.0 krok 2: mody serwera w manifeście i pack-builderze
- ADR-0012 runda 4: nieudany start po aktualizacji → **serwer się wyłącza, bez cofania modów**; **raport stanu serwera gry do huba**
  (widoczny na ServerA, ogłoszenie o restarcie także dla osobnej maszyny).
- Schematy: `side` przy pliku manifestu, `serverFiles[]`, `serverOverrides[]` (zgodne wstecz, `schemaVersion` 1); `side`
  (`client|server|both`) przy modzie w `pack.toml`.
- pack-builder: `add` przyjmuje mody tylko-serwerowe (wcześniej błąd), `--server-only`/`--client-only`; strona z Modrinth w
  `pack.lock.json` (stare lockfile uzupełniane przy `release`); folder `server-overrides/` (tworzony przez `init`); `verify`
  sprawdza też pliki serwera. Testy 13/13.
- `blop-core`: `Side`, `FileEntry.side`, `Manifest.server_files/server_overrides`, `player_files()` (używane przez synchronizację
  launchera) i `game_server_files()`; ścieżki plików serwera walidowane. Testy 34 + 8 (+ test stron), clippy czysty (app, blopctl).

## 2026-12-12 · Architektura serwera gry (`wiki/08-architecture/game-server.md`)
- Mody serwera z **tego samego podpisanego manifestu** co launcher: `side: "client"` przy wpisach `files[]` (serwer pomija),
  nowe `serverFiles[]` i `serverOverrides[]` (stare launchery ich nie widzą) — zgodne wstecz, `schemaVersion` 1; zastępuje
  osobny `export-server`. pack-builder: `side` w `pack.toml` (domyślnie z Modrinth), `--server-only`/`--client-only`.
- `blop-game-watch` (co 2 min + od razu po `pack release` lokalnie): staging z weryfikacją sum → czekanie na graczy (RCON) →
  kopia świata (`save-off`) → podmiana → start i sprawdzenie zdrowia. ServerB: domena ServerA + klucz publiczny katalogu w kreatorze.
- Komendy `blopctl game …`, `[[game]]` w `blop.toml`, porty 25565+, op/whitelista przez RCON (spike: konta Drasl).
- Otwarte dla właściciela: automatyczny powrót po nieudanej aktualizacji; raport stanu ServerB → ServerA.

## 2026-12-12 · Pętla ustaleń: serwer gry (ADR-0012, 0.3.0)
- Trzy rundy → **ADR-0012 (accepted)**, R-23, F-38 (0.3.0), F-39 (0.3.x): serwer **na paczkę** przez `blopctl game`, maszyna
  jeszcze niewybrana (oba warianty: ta sama co usługi / osobna), aktualizacja przy wydaniu paczki (pusty — od razu, ktoś gra —
  czat + restart po 5 min, kopia świata przed, ogłoszenie w launcherze), zawsze włączony, mody tylko-serwerowe w paczce, RAM
  proponowany wg maszyny, kopie świata, konsola/`say`/`op` (admin automatycznie + wybrani), whitelista, ustawienia, statystyki,
  pre-generacja; mapa BlueMap tylko dla zalogowanych — po 0.3.0.
- Plan 0.3.0 w `TODO.md`; następny krok: strona architektury serwera gry.

## 2026-12-12 · Wydanie 0.2.0 (`blopctl`)
- Klucz wydań serwera wygenerowany (`tools/release_sign.mjs keygen`), sekret `BLOPCTL_SIGNING_KEY` i zmienna `BLOPCTL_RELEASE_PUBKEY`
  ustawione (sekret przez stdin), oryginał u właściciela `~/.tauri/blopctl-release.key` (0600) — 🧑 kopia zapasowa.
- **0.2.0 opublikowane**: launcher bez zmian + serwer (`install.sh`, `blopctl` x86_64/aarch64, `SHA256SUMS(.sig)`, obrazy GHCR
  multi-arch). Sprawdzone: sumy i podpis pobranych plików, `self-verify`, anonimowe pobieranie obrazów (publiczne bez zmian
  ustawień), `latest.json` = 0.2.0, opublikowany instalator z `releases/latest` instaluje `blopctl` 0.2.0.

## 2026-12-12 · Etap 9 — `blopctl` (0.2.0): instalator i program zarządzania serwerem
- Decyzja właściciela: **jedna wersja** dla launchera i serwera (ADR-0011 pkt 16, tag `vX.Y.Z`).
- Spike API Drasla 4.0.2 (czysty kontener): pierwsze konto admina przez `POST /drasl/api/v3/users` z kodem z logu pierwszego startu
  + `requestApiToken` → token admina; dostępne `users`, `invites`, `PATCH /users/:uuid` (hasło, `isLocked`), `DELETE`.
- Nowy crate **`server/blopctl`** (Rust, osobny `Cargo.lock`): kreator `setup` (pytania albo flagi, wykrywanie zajętych 80/443 →
  tryb proxy z gotową konfiguracją, instalacja Dockera, konto admina przez API, klucz katalogu, `doctor` na końcu), `status`, `doctor`
  (kontenery, DNS + Cloudflare, lokalny port w trybie proxy, HTTPS, podpis katalogu, dysk, kopie, token, nowa wersja),
  `start/stop/restart/logs`, `invite`, `user` (ban/unban/hasło/usuń, admin chroniony), `admin login`, `pack`/`announce`/`reports`
  (przez obecne obrazy), `backup` (+ rsync/rclone, timer systemd) / `restore` (też kopie z `prod.sh`), `config show|get|set|apply`,
  `update` (lista zmian, kopia, podpisana binarka, automatyczny powrót) / `--rollback`, `uninstall [--purge]`, podpowiadanie i man.
  Konfiguracja `/etc/blop/blop.toml`, dane `/var/lib/blop` (nazwy jak `server/data/`), generowany `compose.yaml` z tym samym
  Caddyfile i szablonem Drasla co dev-stack (test pilnuje zgodności obrazów). `BLOP_ROOT`/`BLOP_PROJECT` — próby bez roota.
- `server/install.sh` (pobranie, suma, podpis przez `blopctl self-verify`, kreator z `/dev/tty`), `tools/release_sign.mjs`
  (klucz i podpis Ed25519 `SHA256SUMS`), `release.yml`: joby `blopctl` (musl x86_64 + natywny aarch64), `images` (GHCR multi-arch),
  `server-assets`; `ci.yml`: job `blopctl` z pełnym testem instalacji jako root z systemd; `bump_version.py` obejmuje `blopctl`.
- `blop-core`: feature `client` (domyślny) dla `keyring`/`auth::store` — `blopctl` bez D-Bus; `#[allow(deprecated)]` dla `ring` w nowszym rustls.
- Sprawdzone lokalnie (piaskownica obok dev-stacku): setup od zera, zaproszenia, konta, paczki/ogłoszenia, kopia, przywrócenie kopii
  z `prod.sh`, przeprowadzka `uninstall --purge` → `setup --restore`, `install.sh` z podpisem (i odrzucenie podrobionego), statyczna binarka
  (4,4 MB). Naprawione po drodze: zawieszanie `docker compose` na odziedziczonym stdin, puste foldery „odkładane” przy przywracaniu,
  rozpoznanie `static-pie` w wydaniu.
- Dokumentacja: [blopctl](wiki/08-architecture/blopctl.md) (stan implementacji), ci-release (sekrety `BLOPCTL_*`), ADR-0011, notki
  w deployment/server-setup-guide, `server/README.md`.
- Przegląd bezpieczeństwa (automatyczny) → poprawione: przywracanie kopii jako root sprawdza i rozpakowuje archiwum **tym samym
  parserem** (crate `tar`: tylko pliki i foldery w znanych katalogach, bez dowiązań, ścieżek bezwzględnych i `..`, bez kopiowania
  praw i właścicieli; `lchown` zamiast `chown -R`), `ensure_dir` nie zmienia praw przez dowiązanie; z ustawień kopii przechodzą tylko
  domena, admin, sieć i liczba kopii — obrazy nigdy, `backup.remote` po potwierdzeniu albo z `--remote`. Testy na spreparowanych archiwach.
- 🧑 Przed wydaniem 0.2.0: klucz wydań serwera; po wydaniu: pakiety GHCR publiczne.

## 2026-12-12 · Wydanie 0.1.2 + projekt `blopctl` (start 0.2.0)
- **0.1.2 opublikowane**: ogłoszenia (F-34), stan „pobieranie w tle” w UI aktualizacji, rejestracja `blop://` w AppImage.
  Wydanie zbudowane w CI (Windows NSIS, AppImage, .deb), `latest.json` = 0.1.2.
- Nowa strona [blopctl](wiki/08-architecture/blopctl.md): instalator (`install.sh` → `self-verify` → `setup`), pytania kreatora,
  układ plików i `blop.toml`, komendy 0.2.0 (setup, status, doctor, update, invite, user, backup/restore; `pack` przez obecny
  pack-builder do 0.3.0), crate `server/blopctl` + feature `client` w `blop-core`, test CI `server-e2e` zamiast `rehearsal.sh`.
- Do decyzji: **jedna wersja** dla launchera i serwera (tag `vX.Y.Z`) zamiast `server-v*` (rekomendacja); spike API Drasla.

## 2026-12-12 · Pętla ustaleń: instalator i zarządzanie serwerem (ADR-0011)
- Właściciel: instalacja serwera (`git clone`, budowanie obrazów, edycja plików, `prod.sh`) ma za dużo ręcznych kroków
  i pobiera kod launchera. Trzy rundy pytań → **ADR-0011 (accepted)**, wymaganie **R-22**:
  - monorepo zostaje; tag `server-vX.Y.Z` → gotowe obrazy w GHCR + binarka `blopctl` + `install.sh` w GitHub Releases;
  - `blopctl` w Rust (komendy, pomoc, podpowiadanie, man), instalacja `curl … releases/latest/download/install.sh | sudo sh`
    → kreator `blopctl setup` (Docker, DNS/porty/proxy, role: usługi Blop / serwer gry / obie);
  - układ jak usługi systemowe: `/etc/blop/blop.toml`, `/var/lib/blop/`, `/var/backups/blop/`, `blop.service`, journald; usługi w Dockerze
    z konfiguracją generowaną przez `blopctl`;
  - zakres: status/start/stop/logi, `doctor`, `update` (z listą zmian i kopią przed), paczki i ogłoszenia (pack-builder przepisany
    do Rusta), gracze i zaproszenia (API Drasla), kopie z timerem, serwer gry na dowolnej maszynie; później panel www;
  - bez `blopctl migrate`: `bloppo.pl` przejdzie przez backup → restore przy przeprowadzce.
- Plan etapów w `TODO.md`; kolejność względem innych funkcji do potwierdzenia przez właściciela.

## 2026-12-12 · Etap 9 — F-34 ogłoszenia + `blop://` w AppImage (do 0.1.2)
- Katalog: opcjonalne `announcements` (id, level info/important, tekst PL/EN, `packId`, `url`, `published`, `until`; max 20) — schemat,
  `blop-core` (`Announcement`, test kontraktu), widok `AnnouncementView` w `catalog_get`.
- pack-builder: `announce add|list|remove` (źródło `packs-src/announcements.json`, każda zmiana podpisuje katalog z `serial + 1`),
  `release` dodaje auto-ogłoszenie „Nowa wersja …” przy paczce na 7 dni (`--no-announce`), wygasłe znikają przy publikacji;
  wspólny `writeCatalog` dla `release` i ogłoszeń. Testy (13) i próba na dev-stacku (add → verify → serwowany katalog → remove).
- Launcher: komponent `Announcements` — globalne na Start, przypięte w widoku paczki; „Ważne” wyróżnione, link „Więcej” (tylko https),
  zamknięte pamiętane lokalnie; wygasanie co 30 s, katalog odświeżany co 10 min (poza zadaniem). Sprawdzone w przeglądarce z atrapą IPC.
- AppImage: plugin deep-link przerywał rejestrację `blop://` na `update-desktop-database` (biblioteki z AppImage) → `xdg-mime default`
  nie było wywoływane, linki zaproszeń nie otwierały launchera na świeżej instalacji. Obejście: ponowienie obu poleceń bez zmiennych
  wskazujących do AppImage; odtworzone i sprawdzone w rozpakowanym AppImage.

## 2026-12-12 · Etap 5 (powrót) — pętla funkcji po wydaniu 0.1.x
- **ADR-0010 (accepted, właściciel):** lokalne paczki gracza — R-16 („tylko paczki z VPS”) zmienione na R-20: wersja MC + loader +
  mody z Modrinth (F-30), niezależna kopia paczki serwera (F-33), „Zaproponuj adminowi” → `pack.toml` (F-31), gra widoczna u znajomych
  (F-32), udostępnianie znajomemu przez hub (F-37); UI: ikony pod serwerami w pasku bocznym + „+” (V-12). Bez importu .mrpack/zip.
- **R-21 / F-34 ogłoszenia** (do 0.1.2): globalne na Start + przypięte do paczki, info/ważne, wygasanie, zamykanie przez gracza,
  w podpisanym katalogu; `pb release` dodaje auto-ogłoszenie nowej wersji (wyłączane flagą).
- Backlog: F-35 „Dołącz do znajomego”, F-36 powiadomienia (zaproszenia, ważne ogłoszenia, nowa wersja paczki).
- Na teraz nie: import paczek, czysta vanilla, Discord RPC, galeria zrzutów, „znajomy zaczął grać”.

## 2026-12-12 · Etap 9 — test aktualizacji 0.1.0 → 0.1.1
- Windows (NSIS): aktualizacja zadziałała. Linux (AppImage): też zadziałała — plik na Pulpicie (nazwa bez zmian, `…0.1.0…AppImage`)
  ma rozmiar wydania 0.1.1 i został podmieniony przy zamknięciu launchera. Mylący był interfejs: w trakcie pobierania w tle
  (AppImage ≈ 85 MB) Ustawienia pokazywały „Dostępna 0.1.1” z przyciskiem „Pobierz”, który otwiera stronę wydania.
- Poprawka: `UpdateInfo.downloading`; Ustawienia pokazują „Pobieranie 0.1.1 w tle…” (przycisk nieaktywny), pasek na Start
  „pobiera się w tle”; nieudane pobranie wysyła zdarzenie, więc wraca przycisk ręcznego pobrania. Log: `update: checking / up to date /
  available / downloaded`. Sprawdzone lokalnie buildem udającym 0.1.0 (pobranie i weryfikacja 0.1.1, widok Ustawień).

## 2026-12-12 · Etap 9 — wydanie 0.1.1 (poprawki po teście 0.1.0; opublikowane, `latest.json` → 0.1.1)
- Błąd „Lista serwerów ma nieprawidłowy podpis” u właściciela: wydanie odziedziczyło stary folder danych wersji dev
  (zapamiętany numer katalogu 5 > produkcyjny 1 → ochrona przed cofnięciem). Dane przeniesione do `blop-launcher-dev`;
  cofnięcie katalogu ma teraz osobny kod i komunikat (`rollback`) zamiast „zły podpis”.
- Podgląd skina nie przełączał classic ↔ slim (model czytany tylko w `img.onload`, więc efekt Svelte go nie śledził) — poprawione,
  plus pomijanie spóźnionego rysowania starego obrazka.
- „Napraw pliki” uruchamiało grę: `pack_play` ma parametr `launch`; samodzielne „Napraw pliki” (widok serwera, komunikat błędu)
  tylko sprawdza i poprawia pliki, potem komunikat „Pliki naprawione — poprawiono N” / „wszystko w porządku”.
  „Napraw i graj” w oknie awarii działa jak dotąd.
- „Sprawdź” (aktualizacje) bez widocznego efektu, gdy wersja jest aktualna → krótki komunikat „Sprawdzono — masz najnowszą wersję”.

## 2026-12-12 · Etap 9 — M6: pierwsze wydanie 0.1.0 (szkic)
- Tag `v0.1.0` → pierwsze uruchomienie `release.yml` zatrzymała nowa kontrola: GitHub Actions dostawał 403 od `packs.bloppo.pl`
  (rekordy w trybie proxy Cloudflare blokującym centra danych — groziło to też sprawdzaniem logowania przez serwer gry).
  Właściciel przełączył `auth`/`packs`/`hub` na „DNS only”; ponowne uruchomienie: check ✅, Windows NSIS ✅, Linux AppImage + .deb ✅.
- Szkic wydania z `latest.json` (Windows, AppImage, .deb) i podpisami; binarka z .deb zawiera tylko `https://packs.bloppo.pl/catalog.json`
  i produkcyjny klucz katalogu (brak adresów dev). Opublikowane przez Claude na prośbę właściciela (opis wydania: nowości + instalacja); `releases/latest/download/latest.json` → 200.

## 2026-12-12 · Etap 9 — M6: serwer produkcyjny działa (`bloppo.pl`)
- Właściciel postawił stack na publicznym VPS za systemowym Caddy (`BEHIND_PROXY`) — **tymczasowo**, docelowo inny serwer
  (decyzja właściciela); opis przeniesienia w `deployment` („Przeniesienie na inny serwer”: backup → restore → DNS, launchery bez zmian).
- Sprawdzone z zewnątrz: `auth.`/`packs.`/`hub.bloppo.pl` → 200, katalog serial 1 (`initial-pack`) z `authServer`/`hubServer`,
  podpis zgodny z `BLOP_CATALOG_PUBKEYS` (keyId `42c7ff88c5681795`).
- Poprawka: zmienna GitHub `BLOP_CATALOG_URL` miała przykładową domenę z instrukcji → `https://packs.bloppo.pl/catalog.json`.
  `release.yml` (job `check`) pobiera teraz katalog spod `BLOP_CATALOG_URL` i weryfikuje podpis kluczami `BLOP_CATALOG_PUBKEYS` —
  zła domena lub klucz zatrzymują wydanie przed budowaniem.

## 2026-12-12 · Etap 9 — M6: tryb „za innym proxy” (pierwsze wdrożenie)
- Pierwsze `./prod.sh up` na serwerze właściciela: porty 80/443 zajmuje systemowy Caddy, który obsługuje już inne strony
  (przez WireGuard). Zamiast go wyłączać: nowy tryb `BEHIND_PROXY=<host:port>` w `.env` → `prod.sh` dołącza `compose.proxy.yaml`,
  Caddy Blop słucha tylko tam na zwykłym HTTP (`SITE_SCHEME=http://` w tym samym Caddyfile), ufa `X-Forwarded-*` z adresów prywatnych;
  zewnętrzny proxy robi TLS i `reverse_proxy` dla `auth.`/`packs.`/`hub.`.
- Sprawdzone lokalnie z zewnętrznym Caddy (TLS) obok działającego dev-stacku: rejestracja w Draslu, Yggdrasil, hub, podpisany katalog
  z adresami `https://`; dev smoke bez błędów. CI: walidacja Caddyfile w obu trybach i start stacku w trybie proxy.
- `server-setup-guide`: wariant C (4.5), wiersze w rozwiązywaniu problemów, zapora Oracle Cloud; `deployment`, `vps-server`, `server/README`, `.env.example`.
- Otwarte (🧑): docelowe miejsce stacku — ten publiczny serwer czy VM w domu (ADR-0007 zakładał VM w domu).

## 2026-12-12 · Etap 9 — M6: instrukcja serwera od czystego Ubuntu Server
- Nowa strona wiki `server-setup-guide`: krok po kroku od instalacji Ubuntu Server w Proxmoxie (dysk LVM, stały adres, SSH na klucze,
  UFW, unattended-upgrades), Docker z oficjalnego repozytorium, DNS (`auth.`, `packs.`, `hub.`, `mc.`), sieć (przekierowanie
  na routerze albo wzorzec VPS + WireGuard z DNAT — do weryfikacji), `.env`, `prod.sh init/up/status/admin/keygen`, pierwsza paczka,
  kopie zapasowe (cron, kopia poza VM, test odtworzenia), zmienne GitHub i wydanie, serwer gry, rozwiązywanie problemów, mapa plików
  i lista danych do przekazania po wdrożeniu (tylko publiczne; czego nie wysyłać).
- `deployment` linkuje nową stronę; `vps-server`: dane huba w `data/hub` (nie w wolumenie), polecenia `prod.sh`.
- Otwarte (🧑): topologia publicznego punktu wejścia (router czy VPS + WireGuard).

## 2026-12-12 · Etap 9 — M6: wdrożenie, kopie zapasowe, próba produkcji
- Prośba właściciela: zachować lokalny stack Dockera do dalszego rozwoju, a wydania mają same brać produkcyjne domeny i klucze.
  Odpowiedź: tak już działa — `release.yml` po tagu wstrzykuje zmienne GitHub przy budowaniu (`build.rs`), adresy `auth.`/`hub.`
  przychodzą z podpisanego katalogu; nic w kodzie nie jest podmieniane. Opis: nowa strona wiki `deployment`.
- `server/prod.sh` (init, up, status, admin, keygen, pb, reports, backup, restore, update, logs) i `server/rehearsal.sh`
  (ten sam proces na `*.prod.localhost`, projekt `blop-rehearsal`, `data-rehearsal/`); `compose.yaml` z `DATA_DIR` i `HUB_USER`,
  dane huba w `data/hub` zamiast wolumenu (prostsza kopia); `.dockerignore` wyklucza `server/data*`, `server/backups*`.
- Kopia zapasowa: krótki stop Drasla i huba (spójne SQLite), tar w kontenerze (pliki Drasla należą do roota), 600, 14 ostatnich.
- Próba produkcji przeprowadzona: init → up → admin (link z logu) → keygen → `pb release` → launcher zbudowany jak w wydaniu
  (tylko adres i klucz próby w binarce, brak śladów dev) zalogował się, pobrał katalog, hub działał → backup → skasowanie danych →
  restore → gracz loguje się, klucz katalogu ten sam → update. Próba dołączona do CI (job `server`).
- Launcher: wersja debug ma osobny folder danych `blop-launcher-dev`, identyfikator `….dev` i tytuł „Blop Launcher Dev” (`npm run app`),
  znacznik „· DEV” w pasku; rejestruje `blop://` tylko z `BLOP_DEV_DEEPLINK=1` — nie zabiera linków zainstalowanemu wydaniu.
- Poprawka: pusty komunikat w karcie „Znajomi online” zawijany zamiast ucinany.
- Otwarte (🧑): miejsce kopii poza VM; dalej infrastruktura i pierwsze wydanie.

## 2026-12-11 · Etap 9 — po MVP: znajomi i „Teraz online” (F-21), skiny (F-22), wysyłka logów (F-26)
- **ADR-0009** (zakres: właściciel; szczegóły: Claude, do przeglądu): nowa usługa **blop-hub** (`server/hub/`, TypeScript na Node 24,
  `node:http` + `node:sqlite`, zero zależności) pod `hub.<domena>`; gracza uwierzytelnia jego token Drasla sprawdzany w Draslu.
  Zbadane na Drasl 4.0.2: profil `minecraftservices/minecraft/profile`, upload/reset skina, wyszukiwanie po nicku.
- Hub: obecność (heartbeat 60 s / offline po 150 s), znajomi (zaproszenie po nicku, wzajemne łączą się same, akceptuj/odrzuć/usuń),
  „Teraz online” z ustawieniem widoczności (paczkę widzą tylko znajomi), zgłoszenia awarii z kodem `BLOP-XXXX-XXXX` (gzip, 5/h, 30 dni),
  CLI admina (`./dev.sh reports`, `./dev.sh report <KOD>`). 4 testy `node:test`; w compose, Caddy (`hub.{$DOMAIN}`), smoke i CI.
- Katalog: opcjonalne pole `hubServer` (schemat, przykład, pack-builder `PB_HUB_URL`, `blop-core`). Przykładowy katalog podpisany
  nowym jednorazowym kluczem (`keyId` 8e646969fad3880f; prywatny wyrzucony).
- `blop-core`: `hub` (klient), `auth::skin` (odczyt/upload/reset, skin dowolnego gracza z sessionservera, walidacja PNG 64×64/64×32),
  `crash::read_tail` publiczne; przykład `social` (sprawdzony z dev-stackiem: zaproszenie → akceptacja → „gra w Blop Neo”, skin slim widoczny dla innych, reset, zgłoszenie).
- Launcher: `commands/social.rs` (znajomi, widoczność, skiny z cache 10 min, zgłoszenia — log skracany do ~ zamiast katalogu domowego),
  pętla obecności w Rust (wie, w co gracz gra; bez odświeżania tokenu w tle), offline przy wylogowaniu i zamknięciu.
- UI: widok **Znajomi** (dodawanie, zaproszenia, lista ze statusem, wysłane, „Teraz online” + przełącznik widoczności), karta
  „Znajomi online” na Start (jak w makiecie), przycisk w pasku bocznym z licznikiem, widok **Konto** (podgląd skina z przodu, wgrywanie PNG,
  Classic/Slim, przywróć domyślny), awatary z twarzy skina, „Wyślij log” w oknie awarii z kodem do skopiowania. Sprawdzone wizualnie (Playwright + atrapa IPC).
- Po przeglądzie bezpieczeństwa: cache tokenów w hubie skrócony do 60 s i czyszczony przy wylogowaniu; pola metadanych zgłoszeń
  ograniczone do bezpiecznych znaków, CLI admina usuwa znaki sterujące terminala.
- Właściciel przetestował i potwierdził (widoczność domyślnie „wszyscy”).
- Otwarte: peleryny; powiadomienia o nowych zaproszeniach (np. w zasobniku).

## 2026-12-11 · Etap 9 — M6: klucze wydań · po MVP: zakładka Mody, zasobnik
- Decyzje właściciela: beta jako zwykłe wydania `0.x`; klucz podpisu aktualizacji generuje Claude.
- Klucz updatera (minisign, z losowym hasłem) wygenerowany w `~/.tauri/blop-updater.key` (+ `.pub`, `.password`, prawa 0600, poza repo),
  sprawdzony podpisem testowym; ustawione `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (sekrety) i
  `TAURI_UPDATER_PUBKEY` (zmienna) w repo GitHub. Właściciel musi zrobić kopię zapasową tych plików.
- `release.yml`: akcje przypięte do SHA, Dependabot dla akcji (otworzył 5 PR-ów z głównymi wersjami — nie scalone).
- F-25 zakładka „Mody”: wszystkie pliki paczki z wyszukiwarką, filtrem typu, źródłem (Modrinth/CurseForge/Blop), rozmiarem, stanem
  opcjonalnych i linkiem do strony projektu (URL tylko z bezpiecznych identyfikatorów, test).
- F-23 zasobnik: ikona z menu Pokaż/Zakończ, „Po uruchomieniu gry: schowaj do zasobnika” (okno wraca po zamknięciu gry),
  „Zamknięcie okna: schowaj do zasobnika / zakończ” (`onClose` ze schematu); drugie uruchomienie pokazuje ukryte okno; bez zasobnika
  (Linux bez StatusNotifier) opcje są ukryte. Sprawdzone na żywo (KDE Wayland/XWayland).
- `features.md`: F-09, F-11 oznaczone jako zrobione (były w M3/M5).

## 2026-12-11 · Etap 9 — M6 (w toku): self-update i pipeline wydań
- Updater (`src-tauri/src/updater.rs`, `tauri-plugin-updater` 2.14): sprawdzanie przy starcie i co 6 h, pobieranie w tle
  (AppImage, NSIS), instalacja po „Uruchom ponownie” lub przy zamknięciu launchera; .deb/AUR — tylko informacja z linkiem do
  release; buildy dev i bez klucza — wyłączony. `requireSignedVersion` (podpis obejmuje wersję → brak downgrade'u podmienionym
  `latest.json`). Komendy `update_info/check/restart`, zdarzenie `UpdateChanged`.
- UI: pasek „Blop Launcher X jest gotowy… / Uruchom ponownie” na Start (wg makiety), wiersz w „O launcherze” (sprawdź, pobierz,
  uruchom ponownie); otwieranie linków przez plugin opener.
- `.github/workflows/release.yml`: tag `vX.Y.Z` → sprawdzenie wersji i konfiguracji → `tauri-action` (Windows NSIS, Linux AppImage + .deb,
  podpisy, `latest.json`) → szkic release. `tools/bump_version.py` (ustaw/sprawdź wersję we wszystkich plikach).
- S-7 ✅ (Linux): lokalnie, bez publikacji — jednorazowy klucz w scratchpadzie, AppImage 0.1.0 → 0.1.1 przez lokalny `latest.json`,
  podmiana pliku przy zamknięciu okna, nowa wersja startuje. Uwaga z testu: AppImage przy starcie rejestruje `blop://` na swoją ścieżkę
  (oczekiwane); wpis testowy usunięty.
- Decyzja techniczna do potwierdzenia: beta jako zwykłe wydania `0.x` (updater bierze „latest”, pre-release go nie dostaje).
- Otwarte (🧑): klucz updatera i sekrety GitHub, infrastruktura (domena, VM, produkcyjny klucz katalogu), NSIS update na Windows, AUR.

## 2026-12-11 · Etap 9 — M5 ✅ (domknięcie)
- Właściciel potwierdził widoki M5 w aplikacji.
- V-09 okno awarii: `blop-core::crash` (czysta analiza logu gry i crash-reportu z tego uruchomienia → podpowiedź
  `memory`/`mods`/`java`/`graphics`, ostatnie 80 linii logu; testy), `GameExited` niesie czas gry i `CrashInfo`;
  dialog wg makiety Crash: przyczyna (z porównaniem RAM do zalecanego), raport, log do podglądu/skopiowania, „Otwórz raporty”
  (`pack_open_crash_reports`), akcja zależna od przyczyny. Wysyłka logów i kod zgłoszenia (F-26) — po MVP.
- Limit prędkości pobierania: `download::RateLimit` (GCRA, wspólny dla równoległych pobrań, test), `download.limitKBps`
  w ustawieniach i w V-07; liczba równoległych pobrań z ustawień faktycznie trafia do downloadera.

## 2026-12-11 · Etap 9 — M5 UI wg makiet v2 · M4 ✅
- M4 zamknięty: właściciel potwierdził działanie NeoForge w aplikacji.
- Rdzeń: `blop-core::status` (Server List Ping, F-19; przykład `--example ping`), `packs::fetch_asset`/`fetch_manifest`
  (assety katalogu weryfikowane sha256 i cache'owane po hashu w `cache/assets/` — działa offline), `Settings` z polami
  `language`, `afterLaunch`, `download` (zgodnie z `launcher-settings.schema.json`); liczba równoległych pobrań z ustawień.
  `--example pack -- info <id>` sprawdza manifest, ikony i status na dev-stacku.
- Aplikacja (Tauri): komendy `pack_details`, `pack_settings_set` (RAM, JVM, rozdzielczość, auto-connect), `pack_assets`
  (ikony/banery jako `data:` PNG/WebP/JPEG — bez SVG), `server_status`, `pack_open_folder` (F-29, plugin opener),
  `settings_get/set`, `system_info` (RAM komputera, `sysinfo`), `invite_pending`; zdarzenie `InviteLink`.
  Deep link `blop://invite/<kod>` (S-9): `tauri-plugin-deep-link` + `single-instance`. MSRV podniesione do 1.92 (wymóg pluginów).
- UI (Svelte 5): widoki Welcome, Login, Register (walidacja, podgląd gracza), Start (ostatnio grane + siatka kart),
  Server (baner z GRAJ/postępem/statusem, zakładki Przegląd/Zmiany/Ustawienia, kroki instalacji z „Anuluj”), Settings (V-07).
  Sidebar 72 px (zaznaczenie, kropka aktualizacji, wskaźnik działającej gry). Zastępczy krajobraz pikselowy, gdy paczka nie ma banera.
  Po starcie gry okno się minimalizuje (ustawienie: minimalizuj / zostaw / zamknij); awaria gry przywraca okno z komunikatem
  i przyciskiem „Napraw pliki”. Status serwerów odświeżany co 30 s.
- i18n: własne, reaktywne (`state.svelte.ts`), PL/EN, formatowanie rozmiarów i dat; usunięte klucze M0–M3.
- Sprawdzone: clippy, `cargo test --workspace`, svelte-check, vitest (4), zrzuty widoków w przeglądarce z atrapą IPC.
- Otwarte: test właściciela w aplikacji; V-09 (pełny widok awarii z logiem); limit prędkości pobierania; Windows — rejestracja `blop://` przy instalatorze (M6).

## 2026-12-11 · Etap 9 — M4 (w toku)
- `blop-core::loaders::neoforge`: instalator NeoForge pobierany z Mavena (sha1), `install_profile.json` + `version.json` czytane z jara,
  biblioteki obu profili, własne wykonanie processorów klienta (dane `[maven]`/`'literał'`/`/plik`, zmienne wbudowane, Main-Class z manifestu),
  log `shared/versions/neoforge-<v>/install.log`, znacznik zakończonej instalacji, tryb offline; hardlink jara klienta pod nazwą profilu
  (`ignoreList` NeoForge). Nowy kod błędu `loader`.
- pack-builder: loader `latest` dla NeoForge (Maven API, prefiks z wersji MC).
- **S-6 ✅ (Linux)**: paczka `blop-neo` (NeoForge 21.1.268, MC 1.21.1, Sodium + FerriteCore) — instalacja 66 s z pobraniem gry, potem 1,7 s; gra dochodzi do menu.
- Workflow `spike-install`: dodatkowo instalacja Fabric i NeoForge na Windows i Linuksie; przykład `vanilla` ma `--loader fabric:<v>|neoforge:<v>`.
- Windows (CI `spike-install`): NeoForge z processorami 38 s, Fabric 2,5 s ✅.
- Do zrobienia: test w aplikacji (właściciel), okno gry na Windows.

---

## 2026-12-11 · Etap 9 — M3 ✅ (przetestowane przez właściciela)
- `blop-core`: `loaders::fabric` (profil z meta.fabricmc.net, sha1 loadera z Mavena, cache profilu offline), pole `jar` w scalonej wersji;
  `instance` (`instance.json`), `settings` (`seenCatalogSerial`), `sync` (planer + skan + wykonanie przez staging),
  `packs::load_catalog` (anty-rollback, kopia offline, względne URL-e w katalogu), `play::prepare_pack` (cały „Graj”: katalog → manifest →
  MC + Fabric → sync → RAM/JVM/auto-połączenie z manifestu i ustawień gracza → authlib-injector).
- Aplikacja: komendy `catalog_get`, `pack_play` (zwraca changelog, wyjście gry jako zdarzenie `game-exited`), `pack_optional_get/set`,
  `job_cancel`; lista serwerów z „Graj / Aktualizuj / Napraw”, postępem, „Co nowego” i modami opcjonalnymi. Usunięty panel dev vanilla.
- Sprawdzone end-to-end (Linux, dev-stack): `blop-test` 1.1.0 instaluje się w 2,1 s i z 56 modami Fabric wchodzi kontem Drasl na testowy serwer;
  pack-builder `release --minor` → 1.2.0, launcher aktualizuje (−Lithium, +FerriteCore, changelog); naprawa uszkodzonego moda, usunięcie
  obcego jara, wyłączenie/włączenie moda opcjonalnego, zachowanie configów zmienionych przez gracza; gra offline z kopii katalogu.
- Narzędzia dev: `--example pack -- list | play <id> [--full] [--no-launch] | optional …`.
- Anty-rollback „fail closed” (uwaga z przeglądu bezpieczeństwa): serial także w `cache/catalog.serial`, liczy się wyższy; nieczytelny `settings.json` nie jest nadpisywany.
- Do zrobienia: test w aplikacji (właściciel), Windows; wspólny cache modów — po MVP.

---

## 2026-12-11 · Etap 9 — M2 ✅ (przetestowane przez właściciela)
- `blop-core::auth`: rejestracja z kodem/linkiem zaproszenia (Drasl API v3), logowanie Yggdrasil, `validate`/`refresh`/`invalidate`,
  kody błędów `auth.invalid|invite|taken|rules|expired|rejected`; `store`: `account.json` + token w keyringu (`keyring` 3.6), fallback `account.token` 0600;
  `authlib`: authlib-injector 1.2.8 (sha1/rozmiar przypięte) + prefetch metadanych. `play::prepare_vanilla` — wspólne przygotowanie startu.
- `packs::fetch_catalog` — adres serwera kont z podpisanego katalogu.
- Aplikacja: komendy `session_get`, `auth_login`, `auth_register`, `auth_logout`; `dev_play_vanilla(version, server)` gra kontem Blop;
  formularz logowania/rejestracji (PL/EN); debug sam ustawia certyfikaty dev-stacku.
- `server/dev.sh ca` tworzy też `data/dev-truststore.p12` (Java gry ufa lokalnemu CA).
- **S-3 ✅**: klient uruchomiony przez launcher wchodzi kontem Drasla na testowy serwer. **S-8 ✅** (Linux): KWallet, a bez D-Bus plik 0600.
- Do zrobienia: test formularza i gry na serwerze w aplikacji (właściciel), Windows (Credential Manager).

---

## 2026-12-11 · Etap 9 — M1 ✅
- `blop-core`: `http` (rustls+ring, retry), `download` (równoległe, sha1, `.part` → rename, anulowanie), `meta` (manifest v2, version JSON,
  reguły, scalanie `inheritsFrom`, assety), `java` (runtime Mojanga z all.json, linki), `launch` (komenda, offline UUID, proces z logiem), `install`.
- **S-4 ✅ / S-5 ✅ (Linux)**: Java 21 (137 plików) + 1.21.4 (4113 plików) w 47 s; gra startuje (dźwięk, tekstury), wyjście kodem 0; ponowna weryfikacja 3 s.
- Aplikacja: komenda `dev_play_vanilla` + `job_cancel`, zdarzenie `job-progress`, panel DevPlay (nie klikany jeszcze ręcznie).
- Fallback Adoptium (`java::adoptium`, sha256, tar.gz/zip z obcięciem folderu głównego) — sprawdzony na Linuksie (Temurin 21.0.13.1).
- Ścieżki względne (Maven, runtime, manifest) składane segmentami (`paths::join_rel`) — natywne separatory na Windows (poprawka testu z CI).
- Workflow `spike-install` (ręczny): instalacja Javy i 1.21.4 + komenda startu na Windows i Linuksie.
- Wiki: wyniki S-4/S-5 (`implementation-readiness`), szczegóły formatów (`mc-java-runtime`, `mc-launch-process`; log gry w XML log4j).
- Windows (CI, `spike-install`): Java Mojanga + gra w 23 s, ponowna weryfikacja 2,3 s, Adoptium zip ✅.
- Rozpakowywanie tar: odrzucamy dowiązania wychodzące poza folder runtime (uwaga z przeglądu bezpieczeństwa).
- ✅ Właściciel przetestował panel „Uruchom vanilla (dev)” — działa.
- Ustalenie: folder danych bez zmian (`%APPDATA%\blop-launcher`, `~/.local/share/blop-launcher`), podfolder `instances/`; nowa funkcja F-29 „Otwórz folder paczki”.

---

## 2026-12-11 · Etap 9 — M0 (środowisko i szkielet)

### Zrobione
- **Infrastruktura niepotrzebna do M0–M5**: subdomeny, VM, porty i serwer gry dopiero przed betą (M6), klucz CurseForge od M3 —
  poprawione w `implementation-readiness.md` (tabela „potrzebne od”), `TODO.md`, `vps-server.md`.
- **`server/`**: `compose.yaml` (produkcja: Caddy 2.11, Drasl 4.0.2 przypięty, pack-builder w profilu `tools`), `compose.dev.yaml` + `dev.sh`
  (`up/game/seed/smoke/ca/down/reset`), `caddy/Caddyfile` (wspólny dla prod i dev — `*.localhost` = lokalne CA), szablon konfiguracji Drasla
  + `scripts/init.sh`, `game/compose.yaml` (itzg + authlib-injector 1.2.8 z sha256), `seed/seed.ts`, `seed/smoke.ts`.
- **`tools/pack-builder/`**: CLI TS bez kompilacji (Node 24): `keygen/init/add/remove/update/release/verify/list`, Modrinth z automatycznymi
  zależnościami, pliki `direct`, overrides z politykami, changelog z migawek lockfile, atomowa publikacja, podpis Ed25519; 11 testów `vitest`
  z atrapą API; obraz Dockera. Przetestowane na żywym Modrinth: dwa wydania serwera `blop-test` (5 modów, opcjonalne, overrides) w dev-stacku.
- **`app/`**: workspace Cargo; `blop-core` (paths wg ADR-0008, events, error z `code`, `packs`: typy kontraktu, podpis, `serial`, sha256 manifestu,
  bezpieczne ścieżki) — 8 testów, w tym kontraktowe na `schemas/examples`; `src-tauri` (Tauri 2.13, tauri-specta rc.30, `app_info`,
  single-instance, okno bez dekoracji); UI Svelte 5 (TitleBar wg makiety, tokeny z `tools/design_tokens.py`, lokalne fonty, i18n PL/EN);
  ikony z logo A. Debug build uruchomiony na Linuksie (CachyOS, Wayland).
- **CI**: `.github/workflows/ci.yml` (docs, core Linux+Windows, app, pack-builder, server ze smoke testem dev-stacku); `.gitattributes`
  (przykłady w `schemas/examples` bajt w bajt — podpisy).
- Wiki: wyniki S-1/S-3 (`implementation-readiness`), Drasl 4.0.2 (`drasl-auth-server`), stan M0 w `pack-builder`, `vps-server`,
  `app-structure`, `ci-release`; `mc-game-files`: `runtimes/` i `logs/` bezpośrednio w `<data>` (zgodnie z ADR-0008).

### Wyniki spike'ów
- **S-1 ✅** Drasl 4.0.2: rejestracja z kodem bez tokenu admina; bez kodu 400; kod jednorazowy; Yggdrasil i API login działają.
- **S-3 🟡** serwer gry z authlib-injector startuje, `join` → `hasJoined` działa; wejście prawdziwym klientem w M2.
  Odkrycie: Drasl przekierowuje authlib-injector (nagłówek ALI) na `BaseURL` → serwer gry musi mieć dostęp do `https://auth.<domena>`.

### Decyzje techniczne (bez ADR)
- Identyfikator Tauri `io.github.kassek-dev.blop-launcher`; minimalne okno 960×600 (token `layout.window-min`).
- i18n: własny lekki moduł na M0 (wybór biblioteki nadal w M5); TypeScript 6 w `app/` (svelte-check), TS 7 w pack-builderze.
- CurseForge w pack-builderze i `latest` dla NeoForge — świadomie odłożone do M3/M4.

### CI
- Pierwszy przebieg na GitHubie zielony: docs, core (Linux + Windows), app, pack-builder, server (smoke dev-stacku na runnerze).
- Uwaga: `dorny/paths-filter@v3` działa na Node 20 (ostrzeżenie o deprecjacji) — podbić, gdy wyjdzie wersja na Node 24.

---

## 2026-12-11 · Etap 8 — architektura (3 rundy pytań)

### Decyzje (ADR, accepted)
- **ADR-0006** — format v1: podpisany Ed25519 `catalog.json` (`serial`, `authServer`) wskazujący manifesty po sha256; manifest w ścieżce wersjonowanej,
  tylko pliki klienta, `memory.minMb` (jedyne wymuszane ustawienie), overrides z polityką, strukturalny changelog, teksty PL/EN. Brak rollbacku po stronie gracza.
- **ADR-0007** — monorepo (`app/`, `server/`, `tools/pack-builder/`, `schemas/`); serwer Blop = VM na **Proxmoxie w domu** przez **WireGuard**,
  TLS w naszym Caddy (`auth.`, `packs.`); serwer gry na osobnej maszynie z authlib-injector.
- **ADR-0008** — Linux **AppImage + .deb + AUR**, Windows NSIS; Java z runtime Mojanga, fallback Adoptium; stałe foldery danych; tokeny w keyringu;
  rejestracja w launcherze przez `POST /drasl/api/v3/users` (bez tokenu admina — zweryfikowane w kodzie Drasla `master`).

### Zrobione
- `schemas/`: 7 schematów JSON (2020-12) + przykłady (z prawdziwym podpisem Ed25519 kluczem przykładowym); `tools/schemas.py check`
  (schematy, przykłady, sha256 manifestu, podpis — test z podmienionym katalogiem wykrywa zmianę).
- Strony 08-architecture: `app-structure` (drzewo `app/`, `blop-core`, kontrakt komend/zdarzeń), `vps-server` (topologia, `server/`, Caddy, Drasl),
  nowe: `pack-builder`, `data-flows`, `ci-release`, `implementation-readiness` (spike'i S-1…S-10, plan M0).
- Zamknięte pytania w: modpack-manifest, mod-sync, instance-settings, self-update, mc-game-files, mc-java-runtime, modrinth-api, drasl-auth-server, mvp.
- CLAUDE.md (struktura repo, kluczowe założenia), `.gitignore` (`server/data/`).

### Otwarte
- Spike'i M0: S-1 Drasl 4.x API, S-2 ingress WireGuard + Let's Encrypt, S-3 authlib-injector klient/serwer.
- 🧑 Przygotowanie infrastruktury (subdomeny, VM, przekierowanie portów, klucz CurseForge, maszyna serwera gry).

---

## 2026-12-11 · Etap 7 — typografia docelowa i makiety v2 wszystkich widoków

### Zrobione
- **Typografia v0.2** (`design-tokens.json`, `design-system.md`): 13 tokenów złożonych (display-xl…mono),
  JetBrains Mono jako mono, zasady użycia (Pixelify tylko ≥20 px, Inter min. 12 px, wersaliki tylko overline/GRAJ, tabular-nums).
- **Kanwa artefaktu** (ten sam artefakt co v1, nowa strona „v2”): Typografia, V-01 Powitanie, V-01 Rejestracja z kodem,
  V-02 Logowanie (Microsoft jako „wkrótce”), V-10 Start z paskiem aktualizacji launchera (V-08), V-03/V-04 Serwer:
  Przegląd i Zmiany, V-06 Ustawienia serwera (interaktywny suwak RAM z rekomendacją, mody opcjonalne, zaawansowane),
  V-05 Instalacja (kroki + lista plików), V-07 Ustawienia launchera, V-09 Crash i V-11 Konto (oznaczone „po MVP”).
- Wspólne komponenty kanwy: `TitleBar`, `Sidebar` (prop `active`), `ServerBanner` (props `tab`, `phase`); ekrany są połączone linkami (klikalny prototyp).
- Kopia lokalna: `wiki/05-design/mockups/v2-views/`.

### Otwarte
- Uwagi właściciela do makiet v2.
- Eksport logo A do SVG/ICO/PNG (przy M0).
- Monocraft (konsola, po MVP): sprawdzić polskie znaki.

---

## 2026-12-11 · Przegląd luk w wiedzy (3 rundy pytań)

### Ustalenia
- Słowo w UI: paczka = **„Serwer”** (EN „Server”); w kodzie/wiki zostaje `Pack`.
- Ikony: **Lucide** + pikselowe grafiki serwerów/logo/awatarów. RAM: **suwak z rekomendacją**.
- Widoczność: **wszyscy widzą wszystkie serwery**; bez kanałów stable/beta.
- Pierwsza paczka do bety: **Fabric, najnowsza 1.21.x**. VPS: **ma domenę i Dockera**.
- CurseForge: **klucz tylko na VPS**, mody bez dystrybucji → zamienniki z Modrinth lub pominięcie.
- Licencja **MIT** (dodano `LICENSE`, właściciel praw: Kassek-dev). Bez certyfikatu podpisu kodu Windows na razie.
- Skala: **do 10 graczy**.
- Pixelify Sans zweryfikowany: OFL + komplet polskich znaków.

### Pozostałe otwarte (techniczne — do rozstrzygnięcia w etapie 8)
Źródło Javy (Mojang vs Adoptium), lokalizacja folderu danych, podpis manifestu, monorepo, format `pack.toml`,
pakiety Linux, szczegóły Drasl (API, OIDC), wersje 26.x, OS i reverse proxy na VPS.

---

## 2026-12-11 · Etap 6 — zakres MVP (2 rundy pytań)

### Decyzja: ADR-0005 (accepted)
- Platformy **Windows + Linux**; loadery **Fabric + NeoForge** (Forge 1.13+ i 1.12.2 po MVP).
- Do MVP z „Should/Could”: dashboard F-24, mody opcjonalne F-10, status serwera F-19, ustawienia launchera F-28,
  zakładki Przegląd/Zmiany/Ustawienia (F-25 częściowo).
- Po MVP: Microsoft OIDC (F-15/F-16), zasobnik + crash + logi (F-23/F-26), zakładki Mody/Serwer, znajomi online,
  skiny, naprawa, auto-połączenie, wiele kont.
- Narzędzie admina: **CLI pack-builder w TypeScript/Node**; kontrakt z launcherem przez JSON Schema.
- Wydanie: **zamknięta beta 2–3 osób** (GitHub pre-release) → 1.0.
- Nowe wymaganie **R-19**: lokalne **środowisko Docker symulujące VPS** (Caddy, Drasl, pack-builder, testowy serwer MC).

### Zmiany w wiki
- `mvp.md` (stub → draft): zakres, lista po MVP, kamienie milowe M0–M6, kryteria „gotowe”.
- `features.md`: kolumna MVP; `vps-server.md`: skład stacku Docker; CLAUDE.md: skrót MVP.

---

## 2026-12-11 · Etap 5 — runda widoków (3 rundy pytań)

### Ustalenia (właściciel)
- **Logo: wariant A „Kropla”**.
- V-01 onboarding: ekran powitalny z 2 drogami („Mam zaproszenie” / „Mam już konto”).
- V-10 **Dashboard „Start” jako ekran startowy** (karty paczek, znajomi online, ostatnio grane); klik → V-03 baner paczki.
- V-04/V-06: **zakładki pod banerem** Przegląd / Mody / Zmiany / Serwer / Ustawienia.
- V-05: postęp instalacji/aktualizacji **w miejscu przycisku GRAJ**.
- V-09: launcher **chowa się do zasobnika** podczas gry; crash → okno + „Wyślij log” **na VPS** (R-17, F-26).
- V-07: domyślny RAM i Java, limit pobierania, zachowanie okna; folder danych stały.
- V-08: self-update **w tle, instalacja przy restarcie**.
- Język: **PL + EN** (R-18). Mody opcjonalne: **tak**, przełączniki w ustawieniach paczki (F-10 → Should).
- Pomysły przyjęte: znajomi online (F-21), zmiana skina (F-22, V-11), dashboard (F-24). Odrzucone: newsy, screenshoty, backupy światów.

### Zmiany w wiki
- `views.md` (stub → draft): V-01…V-11 + mapa nawigacji; `features.md` (stub → draft): F-21…F-28;
  R-17, R-18; endpoint logów i status serwera w `vps-server.md`; zamknięte pytania w self-update, mc-game-files,
  mc-launch-process, instance-settings, app-structure.

---

## 2026-12-11 · Etap 7 — makieta ekranu głównego i logo (v1)

### Zrobione
- Artefakt (kanwa Design): https://claude.ai/artifact/797bBfb71u1nx9zeuwtdwV
  - **Ekran główny V-03** (1200×720, interaktywny): własna belka tytułowa, pasek boczny 72 px z pikselowymi ikonami paczek
    (zaznaczenie, kropka aktualizacji), baner paczki (slot na screenshot + gradient, chipy loader/wersja/status serwera F-19,
    nazwa Pixelify 48 px, opis, przycisk GRAJ z poświatą → stan „Aktualizowanie… 42%”), panel „Co nowego” (F-17) i kafelki Mody/RAM/Rozmiar.
    Kliknięcie ikony paczki przełącza baner (3 przykładowe paczki: Fabric, Forge 1.12.2, NeoForge).
  - **Logo — 3 propozycje**: A Kropla, B Kostka, C Napis („o” jako kropla); każda w 48/16 px i na tle akcentu.
- Kopia lokalna: `wiki/05-design/mockups/v1-home/` + `mockups/README.md`.

### Otwarte
- Wybór logo (A/B/C) i uwagi do ekranu głównego.

---

## 2026-12-11 · Etap 3 — styl i design system (3 rundy pytań)

### Ustalenia (właściciel)
- Klimat **nowoczesny z akcentem Minecrafta**, **tylko ciemny motyw**, akcent **szmaragd/slime**.
- Ekran główny: **duży baner wybranej paczki + wąski pasek boczny z ikonami paczek**; **własna belka tytułowa**.
- Tło: **statyczny obraz per paczka** + subtelne animacje. Kształt: promienie **6–8 px**.
- Typografia: **Pixelify Sans** (display) + Inter (body); Monocraft w konsoli. Logo: propozycje w etapie 7.
- Przyjęte propozycje funkcji: F-18 kod/link zaproszenia `blop://invite/…`, F-19 status serwera na banerze,
  F-20 automatyczne usuwanie obcych plików z `mods/`.

### Decyzje
- **ADR-0004 (accepted)**: framework UI **Svelte 5 + TS + Vite** — decyzja delegowana przez właściciela („dopasuj do stylu”).

### Pliki
- Nowy `wiki/05-design/design-tokens.json` (kolory, fonty, odstępy, promienie, cienie, ruch, layout).
- `design-system.md` (stub → draft): zasady, tabela tokenów, typografia z licencjami, szkic układu okna, lista komponentów.
- `design-references.md` (stub → draft): tabela ustaleń; aktualizacje: views, features, mod-sync, ADR-0002, tech-stack-options.

### Otwarte
- Licencja i polskie znaki w Pixelify Sans; kontrast WCAG; zestaw ikon (Lucide vs pikselowe); logo.

---

## 2026-12-11 · Discovery — runda bazowa (3 rundy pytań)

### Ustalenia
- Systemy: **Windows + Linux**, macOS poza zakresem (N-01).
- Loadery: **Fabric, Forge od 1.12.2, NeoForge** (R-12) → dwie ścieżki instalacji Forge (legacy 1.12.2 i processory 1.13+).
- Stos: **Tauri 2 + TypeScript + Rust** — ADR-0002 (accepted). Framework UI do wyboru po ustaleniu stylu.
- Konta: **wszyscy gracze przez konta Blop (Drasl)** — ADR-0003 (accepted); rejestracja **z kodem zaproszenia** (R-14);
  życzenie: **połączenie konta Blop z Microsoft** jak w Modrinth (R-13).
- Aktualizacja paczki: **automatycznie przy „Graj” + changelog** (R-15).
- Zakres: **tylko paczki z VPS** — bez vanilli, własnych modów i importu (R-16).

### Research
- Drasl 4.0.0 (dokumentacja GitHub): `[[RegistrationOIDC]]` z łączeniem istniejącego konta, `RequireInvite`,
  `ImportExistingPlayer` + `RequireSkinVerification` (zachowanie UUID premium), `FallbackAPIServers`, `ForwardSkins`.
  → R-13 realizowalne przez OIDC Microsoft w Drasl, **bez zgody Mojang na Minecraft API** (do potwierdzenia spike'iem).
  Nowa strona: `wiki/02-minecraft/drasl-auth-server.md`.

### Zmiany w wiki
- Wymagania R-11…R-16; funkcje F-13…F-17; F-01 (pełny łańcuch MS) i F-02 (sam nick) → Won't (teraz).
- ADR-0002, ADR-0003; zamknięte pytania na stronach: vision, requirements, mod-loaders, mc-auth-*, tech-stack-options,
  self-update, mc-java-runtime, mod-sync, modpack-formats.

### Otwarte
- Microsoft (consumers) jako dostawca OIDC w Drasl; jak launcher loguje konto powiązane z OIDC (hasło wyłączone).
- Pliki niezarządzane w `mods/` — usuwać czy ignorować; rollback paczki.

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
