---
id: app-structure
title: Struktura aplikacji (moduły, foldery)
category: architecture
status: verified
updated: 2026-12-14
depends_on: [architecture-overview, ADR-0004, ADR-0008]
related: [tech-stack-options, mod-sync, mc-launch-process, data-flows, views, design-system, ADR-0015, ADR-0017]
sources: [https://github.com/specta-rs/tauri-specta, https://v2.tauri.app/plugin/updater/, https://v2.tauri.app/plugin/deep-linking/]
---

# Struktura aplikacji (moduły, foldery)

> **TL;DR:** `app/` = workspace Cargo + projekt Vite. Cała logika w czystym crate **`blop-core`** (bez Tauri, testowalny,
> współdzielony z `blopctl` bez feature `client`), cienka powłoka **`src-tauri`** wystawia komendy i zdarzenia, a UI w
> **Svelte 5** odpowiada za widoki. Typy TS generowane z Rusta (`tauri-specta`), teksty we własnym module i18n PL/EN.
> Stan zgodny z kodem wersji **0.7.0** (2026-12-14).

## Kontekst

Stos: Tauri 2 + Svelte 5 + TypeScript + Rust ([ADR-0002](../01-project/decisions/ADR-0002.md), [ADR-0004](../01-project/decisions/ADR-0004.md)).
MVP ([ADR-0005](../01-project/decisions/ADR-0005.md)) wymagało od początku abstrakcji loaderów, i18n, rozszerzalnych zakładek serwera
oraz miejsca na zasobnik, okno crasha i logi. Później doszły: hub i znajomi ([ADR-0009](../01-project/decisions/ADR-0009.md)), paczki
lokalne ([ADR-0015](../01-project/decisions/ADR-0015.md)) i udostępnianie ich znajomym ([ADR-0016](../01-project/decisions/ADR-0016.md),
[ADR-0017](../01-project/decisions/ADR-0017.md)).

## Szczegóły

### Drzewo folderów `app/` (stan 0.7.0)
```
app/
  Cargo.toml                 # [workspace] members = ["src-tauri", "crates/*"]; jedna wersja (workspace.package)
  package.json  vite.config.ts  svelte.config.js  tsconfig.json  index.html
  packaging/                 # install-launcher.sh (instalacja AppImage dla graczy na Linuksie) + test-install-launcher.sh
  crates/
    blop-core/               # cała logika, bez zależności od Tauri; feature `client` (domyślny) = keyring
      src/
        lib.rs               # lista modułów, VERSION
        paths.rs             # folder danych (ADR-0008), BLOP_DATA_DIR, przeniesienie danych (F-40: data-location.json, relocate)
        http.rs              # wspólny klient reqwest (rustls + magazyn certyfikatów systemu), retry z backoff, User-Agent
        hash.rs              # sha1/sha256 plików, file_matches
        download.rs          # równoległe pobieranie: .part → weryfikacja sha1/rozmiaru → rename; RateLimit (limit prędkości)
        events.rs            # trait EventSink + Phase/Progress (postęp do powłoki)
        error.rs             # Error + code() — stabilne kody dla UI
        auth/                # mod.rs (rejestracja Drasl API v3, Yggdrasil authenticate/validate/refresh/invalidate),
                             #   store.rs (account.json + token w keyringu, bez keyringa plik 0600), authlib.rs (agent jar + argumenty),
                             #   skin.rs (F-22), cape.rs (peleryna przez API Drasla, ADR-0014), gallery.rs (galerie admina)
        meta/                # manifest.rs (version manifest v2), version.rs (version JSON, inheritsFrom), rules.rs, assets.rs
        java/                # mod.rs ensure_java: mojang.rs (runtime Mojanga), adoptium.rs (fallback Temurin)
        install.rs           # instalacja wersji MC do shared/ (+ Java): fazy „Gra” i „Java”
        loaders/             # mod.rs install(); fabric.rs (profil z meta.fabricmc.net); forge.rs (Forge 1.12.2+ i NeoForge —
                             #   własne wykonanie processorów instalatora); versions.rs (wspierane wersje MC i najnowszy loader, kreator)
        packs/               # mod.rs (load_catalog: podpis + serial anty-rollback + kopia offline w cache/; manifest po sha256;
                             #   assety w cache/assets/<sha256>), signature.rs (Ed25519, keyId), types.rs (serde, zgodne ze schemas/)
        sync.rs              # plan() (czysta funkcja), scan(), apply() (.staging → przeniesienie), changes_since()
        instance.rs          # instances/<id>/instance.json (stan + ustawienia gracza), zapis atomowy
        play.rs              # prepare_vanilla (narzędzie dev), prepare_pack (ścieżka „Graj” dla paczki z serwera),
                             #   prepare_local (paczka lokalna, opcjonalnie join_server — „Zagraj ze mną”)
        launch/              # mod.rs (budowa komendy: argumenty gry/JVM, natives — czysta funkcja), process.rs (spawn, log, kod wyjścia)
        crash.rs             # V-09: analiza logu i crash-reportu → podpowiedź (memory/mods/java/graphics) + końcówka logu
        status.rs            # Server List Ping (F-19), bez SRV
        settings.rs          # settings.json (język, afterLaunch, onClose, download.parallel/limitKBps, domyślny RAM, lastPack,
                             #   seenCatalogSerial; nieznane pola zachowane w `extra`)
        hub.rs               # klient blop-hub (ADR-0009): me, presence (też z paczki lokalnej: local, server, fingerprint),
                             #   friends, online, game-servers, prośby, play-invites, reports, shares, proposals
        local.rs             # paczki lokalne (ADR-0015): local-packs/<id>/pack.json — create, copy_server_pack, duplicate,
                             #   rename/set_icon/set_server/set_settings, add/remove/set_enabled, check_updates/apply_updates,
                             #   missing_dependencies/add_missing, check_files/repair, stats/delete, lock();
                             #   kopie od znajomych (ADR-0017): find_shared, new_shared, shared_diff, apply_shared (config-backups/)
        modrinth.rs          # Modrinth API v2 dla paczek lokalnych: wyszukiwanie, projekt, wybór wersji, zależności required,
                             #   aktualizacje po hashach; trait Api (testy bez sieci)
        modmeta.rs           # metadane jara moda (fabric.mod.json, (neoforge.)mods.toml, jar-in-jar) — braki zależności
        share.rs             # udostępnianie (ADR-0016/0017): describe/export (opis shared-pack + zip config/ z limitami),
                             #   check (walidacja opisu), unpack_configs (bezpieczne rozpakowanie u odbiorcy)
      examples/              # account, local, pack, ping, social, vanilla — narzędzia dev/spike'ów (cargo run --example)
      tests/contract.rs      # testy kontraktowe na schemas/examples/*
  src-tauri/
    tauri.conf.json  tauri.dev.json (osobny identyfikator i nazwa „Dev”)  capabilities/  icons/  build.rs
    src/
      main.rs  lib.rs        # specta_builder (rejestr komend i zdarzeń), pluginy: single-instance (deep-link), deep-link,
                             #   opener, dialog, notification, updater; blop://invite/<kod> → InviteLink / invite_pending;
                             #   przy wyjściu: go_offline + instalacja pobranej aktualizacji; w debug: folder blop-launcher-dev,
                             #   certyfikaty dev-stacku, eksport bindings.ts
      state.rs               # AppState { paths, http, catalog_url, trusted_keys, job (jedno zadanie + CancellationToken),
                             #   auth_server, catalog (ostatni zweryfikowany, flaga offline) }
      events.rs              # TauriSink (EventSink → JobProgress), GameExited (+CrashInfo), InviteLink, DataMoveProgress,
                             #   FriendsChanged; invite_from_url
      updater.rs             # self-update: sprawdzanie przy starcie i co 6 h, pobieranie w tle, install_kind (AppImage/NSIS/inne)
      tray.rs                # zasobnik (F-23), ukrywanie okna, „Zaproś” z zasobnika
      notify.rs              # powiadomienia systemowe (F-36), tylko gdy okno ukryte/zminimalizowane, raz na uruchomienie
      commands/              # #[tauri::command] — cienkie wywołania blop-core:
        mod.rs               #   AppError { code, details }, app_info
        auth.rs              #   session_get, auth_login, auth_register, auth_logout
        packs.rs             #   catalog_get, pack_play (sync + launch jako jedno zadanie), pack_details, pack_assets,
                             #   pack_optional_get/set, pack_settings_set, server_status, job_cancel, pack_open_folder,
                             #   pack_open_crash_reports; watch_game (obecność, analiza crasha, GameExited)
        local.rs             #   local_* (lista, kreator, kopia z serwera, duplikat, wygląd, serwer, ustawienia, Modrinth:
                             #   search/project/add/remove/toggle/updates/update_apply, local_play, local_open_folder)
        shares.rs            #   local_share_info, local_share, local_propose, share_preview, share_accept, share_update, share_decline
        settings.rs          #   settings_get/set, system_info (RAM), data_dir_get/pick/check/move (F-40)
        social.rs            #   social_get, friend_*, play_invite_send/drop, social_visibility_set, crash_report_send,
                             #   skin_get/set/reset, cape_set, gallery_get, player_skin; pętla obecności (heartbeat 60 s)
  src/                       # UI (Svelte 5, runy)
    main.ts  App.svelte      # widok wg app.route; co 30 s: status serwerów, znajomi; co 10 min: katalog (poza zadaniem)
    lib/
      api/                   # bindings.ts (generowane), client.ts (wrappery, CoreError, atrapa poza Tauri), loader.ts
      state/app.svelte.ts    # jeden stan aplikacji: trasa, sesja, katalog, paczki lokalne, status serwerów, zadanie, gra, znajomi
      i18n/                  # pl.json, en.json, index.ts (własny moduł: t(), tx(), formatBytes/Date/Ago), state.svelte.ts, test
      design/                # tokens.css (generowane), base.css, components.css, packIcon.ts (+test); fonty lokalne (@fontsource)
      components/            # TitleBar, Sidebar, Logo, ServerBanner, ServerStatus, PackArt, PackIcon, Avatar, Ground, Changelog,
                             # InstallSteps, ModsList, Announcements (F-34), CrashDialog (V-09), UpdateBar (V-08), SkinPreview,
                             # CapePanel, InviteButton, JoinButton, JoinDialog (F-35); 0.6.0: LocalBanner, LocalIcon, LocalCreate,
                             # LocalDialogs, ModrinthPanel; 0.7.0: ShareDialog, ShareAccept, ShareUpdate
      views/                 # Welcome, Register, Login, Start, Server (Przegląd/Mody/Zmiany/Ustawienia), Local (Przegląd/Zawartość/
                             # Ustawienia), Settings, Friends (w tym „Udostępnione Tobie”), Account (skin, peleryna)
    assets/logo.svg
```
Plany z etapu 8, których kod **nie** ma (stan 0.7.0): osobne `download/{queue,verify,cache}.rs` (jest jeden `download.rs`,
cache assetów w `packs`), `java/detect.rs` (brak wykrywania systemowej Javy), `install_kind.rs` (jest w `src-tauri/src/updater.rs`),
`bindings.rs` (eksport w `lib.rs`), crate `blop-testkit` (testy używają traitów, np. `modrinth::Api`).

### Moduły i odpowiedzialności
| Moduł (`blop-core`) | Odpowiedzialność | Wiedza |
|---------------------|------------------|--------|
| `auth` | rejestracja (API v3), Yggdrasil, sesja w keyringu, skin, peleryna, galerie | [drasl-auth-server](../02-minecraft/drasl-auth-server.md), [ADR-0008](../01-project/decisions/ADR-0008.md), [ADR-0014](../01-project/decisions/ADR-0014.md) |
| `meta` | manifest wersji, version JSON, scalanie, reguły, assety | [mc-version-manifest](../02-minecraft/mc-version-manifest.md) |
| `download`, `hash`, `http` | pobieranie równoległe, hashe, retry, limit prędkości | [mc-game-files](../02-minecraft/mc-game-files.md) |
| `java` | runtime Mojanga, fallback Adoptium | [mc-java-runtime](../02-minecraft/mc-java-runtime.md) |
| `loaders` | Fabric, NeoForge, Forge 1.12.2+ (od 0.5.0); listy wersji | [mod-loaders](../03-modding/mod-loaders.md) |
| `packs` | katalog (podpis, serial, offline), manifest, assety | [modpack-manifest](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) |
| `sync` | planner (czysty) + executor (I/O, staging) | [mod-sync](../04-launcher/mod-sync.md) |
| `instance`, `settings` | `instance.json`, `settings.json` | [instance-settings](../04-launcher/instance-settings.md) |
| `install`, `play`, `launch` | instalacja gry, przygotowanie startu, komenda, proces, log | [mc-launch-process](../02-minecraft/mc-launch-process.md) |
| `crash`, `status` | analiza awarii (V-09), ping serwera (F-19) | [features](../07-product/features.md) |
| `hub` | znajomi, obecność, zaproszenia, zgłoszenia, udostępnienia, propozycje | [ADR-0009](../01-project/decisions/ADR-0009.md), [ADR-0017](../01-project/decisions/ADR-0017.md) |
| `local`, `modrinth`, `modmeta` | paczki lokalne i treść z Modrinth | [ADR-0015](../01-project/decisions/ADR-0015.md) |
| `share` | opis paczki dla znajomych + zip `config/` | [ADR-0017](../01-project/decisions/ADR-0017.md) |
| updater | `tauri-plugin-updater` w `src-tauri/src/updater.rs` | [self-update](../04-launcher/self-update.md) |

### Kontrakt UI ↔ rdzeń
- **Komendy** (asynchroniczne lub nie, zwracają `Result<T, AppError>`; pełna lista w `specta_builder` w `src-tauri/src/lib.rs`):
  `session_get`, `auth_login/register/logout`; `catalog_get`, `pack_play(packId, repair, launch, join)`, `pack_details`, `pack_assets`,
  `pack_optional_get/set`, `pack_settings_set`, `server_status`, `job_cancel`; `local_*`; `local_share_info`, `local_share`,
  `local_propose`, `share_preview/accept/update/decline`; `settings_get/set`, `system_info`, `data_dir_*`; `social_get`, `friend_*`,
  `play_invite_send/drop`, `crash_report_send`, `skin_*`, `cape_set`, `gallery_get`, `player_skin`; `invite_pending`;
  `update_info`, `update_check`, `update_restart`; `app_info`.
- **Zdarzenia** (nazwy nadaje `tauri-specta` w kebab-case): `job-progress {jobId, phase, done, total, bytesPerSec}`,
  `game-exited {packId, code, seconds, crash?}` (`packId` = id paczki albo `local:<id>`), `invite-link {code}`,
  `data-move-progress {doneMb, totalMb}`, `friends-changed {}`, `update-changed`.
  Nie ma osobnego zdarzenia „gra wystartowała” — `pack_play`/`local_play` zwracają podsumowanie po uruchomieniu procesu,
  a UI samo minimalizuje/ukrywa okno wg `afterLaunch`.
- **Błędy**: `AppError { code, details }`; kody z `blop_core::Error::code()`: `signature`, `rollback`, `hash`, `data`, `network`,
  `java`, `loader`, `game`, `auth.{invalid,invite,taken,rules,expired,rejected}`, `hub.*`, `skin`, kody peleryny, folderu danych
  i paczek lokalnych, `cancelled`, `io`; z powłoki np. `busy` (inne zadanie trwa). UI tłumaczy po `code` (i18n).

### Zasady
- `blop-core` nie zna Tauri: postęp przez `EventSink`, anulowanie przez `CancellationToken` → testy bez okna.
  `blopctl` używa `blop-core` z `default-features = false` (bez keyringa).
- Jedno aktywne zadanie „play/sync” na raz (`AppState.job`, błąd `busy`); operacje na jednej paczce lokalnej szeregowane
  `local::lock(id)`; single-instance plugin.
- Tokeny CSS generowane z `design-tokens.json` (`tools/design_tokens.py`), fonty dołączone lokalnie.
- Wszystkie teksty UI z `i18n/*.json` ([R-18](../01-project/requirements.md)).
- Logi gry: `<data>/logs/game-<nazwa>.log` (token zamaskowany); bez telemetrii. `blop-core` używa fasady `tracing`, ale powłoka
  **nie** konfiguruje subskrybenta — komunikaty launchera idą tylko na stderr (`eprintln!`), nie do pliku. Zgłoszenie awarii
  (F-26) idzie do huba (`POST /v1/reports`), nie na `packs.<domena>/api`, jak planowano.
- Bindings TS regeneruje `cargo test -p blop-launcher` (i build debug); CI sprawdza, że `bindings.ts` = commit.

### Folder danych (`blop-core::paths`)
`%APPDATA%\blop-launcher` / `$XDG_DATA_HOME/blop-launcher` (debug: `blop-launcher-dev`; `BLOP_DATA_DIR` nadpisuje):
`settings.json`, `account.json` (+ `account.token` bez keyringa), `shared/` (wersje, biblioteki, assety), `runtimes/`,
`instances/<id>/` (`instance.json`, `.minecraft/`), `local-packs/<id>/` (`pack.json`, `.minecraft/`, `config-backups/`),
`cache/` (`catalog.json` + `.sig`, `catalog.serial`, `assets/<sha256>`), `logs/`. Po przeniesieniu (F-40) w domyślnym folderze
zostaje tylko `data-location.json`.

### Historia (M0, 2026-12-11) — częściowo nieaktualne
- M0: workspace Cargo, `blop-core::{paths, events, error, packs}`, testy kontraktowe, powłoka Tauri z `app_info`, single-instance,
  okno bez dekoracji, tokeny CSS, fonty z `@fontsource-variable`, i18n PL/EN, ikony z logo A.
- `tauri-specta` 2.0.0-rc.30 (nadal przypięte w `src-tauri/Cargo.toml`, `specta` =2.0.0-rc.29): komendy wymagają tylko
  `#[tauri::command]`; błędy komend przychodzą jako odrzucona obietnica z `AppError` (wrapper `client.ts` → `CoreError`).
- Klucze katalogu i adres w czasie builda (`src-tauri/build.rs`: `BLOP_CATALOG_URL`, `BLOP_CATALOG_PUBKEYS`; w dev klucz z
  `server/data/secrets`).
- Identyfikator aplikacji: `io.github.kassek-dev.blop-launcher` (dev: `….dev`).
- UI używa TypeScript 6 (`typescript ^6.0.3` w `package.json`; svelte-check nie działał z natywnym TS 7).
- ~~Kolejność M1–M5 po modułach~~ — zrealizowana; plan „`trait Loader { resolve(), install() }`” zastąpiony funkcją
  `loaders::install` z `Flavor` dla Forge/NeoForge.

## Wpływ na launcher

- Testy kontraktowe w `crates/blop-core/tests/` czytają `schemas/examples/*` — zmiana formatu psuje testy po obu stronach
  (też `local-pack` i `shared-pack`).
- Nowa funkcja = moduł w `blop-core` + cienka komenda w `src-tauri/src/commands/` + rejestracja w `specta_builder` + regeneracja
  `bindings.ts`.
- `local.rs` (~2200 linii) i `commands/local.rs`/`packs.rs` (~900) są największe — kandydaci do podziału przy 0.8.0 (import `.mrpack`).

## Otwarte pytania

- [x] Mapowanie modułów na foldery → jak wyżej (zaktualizowane 2026-12-14 do kodu 0.7.0).
- [x] Format logów / telemetria → bez telemetrii; zgłoszenia awarii przez hub (F-26, ADR-0009).
- [x] Internacjonalizacja → **PL + EN** ([R-18](../01-project/requirements.md)); pliki `src/lib/i18n/pl.json`, `en.json`.
- [x] Biblioteka i18n → własny lekki moduł (decyzja M5, komentarz w `i18n/index.ts`).
- [ ] Czy dodać plik logu launchera (subskrybent `tracing` → `<data>/logs/launcher.log` z rotacją)? Dziś diagnostyka po stronie
      launchera to tylko stderr — przydałoby się przy zgłoszeniach awarii.
- [ ] Czy podzielić `local.rs` na podmoduły (`local/{pack,content,shared}.rs`)? Import `.mrpack` (0.8.0) dostał osobny `mrpack.rs` (parser, overrides) i `commands/modpacks.rs`; w `local.rs` zostało tylko tworzenie paczki z modpacka.

## Powiązane

- [Architektura](architecture-overview.md), [Przepływy danych](data-flows.md) — kontekst.
- [Technologie](../06-tech/tech-stack-options.md), [ADR-0004](../01-project/decisions/ADR-0004.md), [ADR-0008](../01-project/decisions/ADR-0008.md).
- [ADR-0015](../01-project/decisions/ADR-0015.md), [ADR-0017](../01-project/decisions/ADR-0017.md) — paczki lokalne i udostępnianie.
- [Synchronizacja](../04-launcher/mod-sync.md), [Uruchamianie](../02-minecraft/mc-launch-process.md) — kluczowe moduły.
- [Widoki](../07-product/views.md), [Design system](../05-design/design-system.md) — UI.
