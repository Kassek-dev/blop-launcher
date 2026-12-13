---
id: app-structure
title: Struktura aplikacji (moduły, foldery)
category: architecture
status: draft
updated: 2026-12-13
depends_on: [architecture-overview, ADR-0004, ADR-0008]
related: [tech-stack-options, mod-sync, mc-launch-process, data-flows, views, design-system]
sources: []
---

# Struktura aplikacji (moduły, foldery)

> **TL;DR:** `app/` = workspace Cargo + projekt Vite. Cała logika w czystym crate **`blop-core`** (bez Tauri, testowalny),
> cienka powłoka **`src-tauri`** wystawia komendy i zdarzenia, a UI w **Svelte 5** odpowiada za widoki z makiet v2.
> Typy TS generowane z Rusta (`tauri-specta`), teksty w plikach i18n PL/EN.

## Kontekst

Stos: Tauri 2 + Svelte 5 + TypeScript + Rust ([ADR-0002](../01-project/decisions/ADR-0002.md), [ADR-0004](../01-project/decisions/ADR-0004.md)).
MVP ([ADR-0005](../01-project/decisions/ADR-0005.md)) wymaga od początku: abstrakcji loaderów (Forge dojdzie później), i18n,
rozszerzalnych zakładek serwera oraz miejsca na zasobnik, okno crasha i logi.

## Szczegóły

### Drzewo folderów `app/`
```
app/
  Cargo.toml                 # [workspace] members = ["src-tauri", "crates/*"]
  package.json  vite.config.ts  svelte.config.js  tsconfig.json
  crates/
    blop-core/               # cała logika, bez zależności od Tauri
      src/
        lib.rs               # Core { paths, http, settings, events }
        paths.rs             # <data>, shared/, instances/, local-packs/ (ADR-0008, ADR-0015)
        http.rs              # reqwest: retry, limit prędkości, User-Agent
        events.rs            # trait EventSink (postęp, logi) — implementuje src-tauri
        auth/                # mod.rs (Drasl v3 register + Yggdrasil login/validate/refresh/invalidate), store.rs (keyring / plik 0600), authlib.rs (agent jar + argumenty)
        play.rs              # przygotowanie startu: instalacja + authlib-injector + komenda (M2: vanilla; M3+: paczki)
        meta/                # version_manifest.rs, version_json.rs (scalanie inheritsFrom, rules)
        download/            # queue.rs, verify.rs (sha1/sha512/sha256), cache.rs (content-addressed)
        java/                # mojang.rs, adoptium.rs, detect.rs
        loaders/             # mod.rs: install(loader) → wersja scalona; fabric.rs (M3), neoforge.rs (M4), forge.rs (po MVP)
        packs/               # catalog.rs, manifest.rs, signature.rs (ed25519, keyId → klucz), types.rs (serde, zgodne ze schemas/)
        sync.rs              # plan() (czysta funkcja: stan + manifest → plan), scan(), apply() (staging → przeniesienie)
        instance.rs          # instance.json (stan + ustawienia gracza), zapis atomowy
        modrinth.rs          # 0.6.0 (ADR-0015): wyszukiwanie, projekt, wybór wersji, zależności required, /version_files/update
        local/               # 0.6.0 (ADR-0015): paczki lokalne local-packs/<id>/pack.json — create, copy_server_pack, duplicate,
                             #   add/remove/set_enabled/update, stats/delete, odcisk zestawu modów; play::prepare_local
        settings.rs          # settings.json (język, afterLaunch, download.parallel, domyślny RAM, lastPack, seenCatalogSerial; nieznane pola zachowane)
        launch/              # command.rs (argumenty gry/JVM, authlib-injector), process.rs (spawn, logi, wyjście)
        crash.rs             # V-09: analiza logu i najnowszego crash-reportu → podpowiedź (memory/mods/java/graphics) + końcówka logu
        status.rs            # Server List Ping (F-19): handshake + status, timeout, bez SRV (host/port z katalogu)
        install_kind.rs      # AppImage / NSIS / pakiet systemowy → czy auto-update
      tests/                 # testy kontraktowe na schemas/examples/*
    blop-testkit/            # (opcjonalnie) atrapy HTTP dla testów
  src-tauri/
    tauri.conf.json  capabilities/  icons/
    src/
      main.rs  lib.rs        # builder: pluginy (updater, deep-link, single-instance, shell, os)
      commands/              # #[tauri::command] — cienkie wywołania blop-core: auth.rs, packs.rs (katalog, szczegóły, assety, status, Graj, ustawienia serwera), settings.rs (ustawienia launchera, RAM systemu), social.rs (znajomi, obecność, skiny, zgłoszenia — ADR-0009), local.rs (paczki lokalne i Modrinth — ADR-0015)
      events.rs              # EventSink → app.emit("progress", …)
      state.rs               # AppState { core, current job, cancellation token }
      (lib.rs)               # blop://invite/<kod>: deep-link + single-instance → zdarzenie InviteLink / invite_pending (zimny start)
      bindings.rs            # tauri-specta → ../src/lib/api/bindings.ts
  src/                       # UI (Svelte 5, runes)
    app.html  main.ts  App.svelte
    lib/
      api/                   # bindings.ts (generowane), client.ts (wrappery + obsługa błędów)
      state/app.svelte.ts    # jeden stan aplikacji (runy): trasa, sesja, katalog, assety, status serwerów, zadanie, gra, komunikaty
      i18n/                  # pl.json, en.json, index.ts (własny: t(), tx(), formatBytes/Date/Ago), state.svelte.ts (reaktywny język)
      design/                # tokens.css (generowane z wiki/05-design/design-tokens.json), fonts/ (Pixelify, Inter, JetBrains Mono — lokalnie)
      design/components.css  # klasy komponentów: .btn, .play, .chip, .panel, .input, .switch, .seg, .alert, .bar
      components/            # TitleBar, Sidebar, ServerBanner, ServerStatus, PackArt, PackIcon, Avatar, Ground, Changelog, InstallSteps;
                             # 0.6.0: LocalBanner, LocalIcon, LocalCreate (kreator), LocalDialogs (nazwa/ikona, duplikat, usunięcie), ModrinthPanel (wyszukiwarka + karta moda)
      views/                 # Welcome, Register, Login, Start, Server (zakładki Przegląd/Mody/Zmiany/Ustawienia), Settings, Friends, Account (skin),
                             # Local (paczka lokalna: Przegląd/Zawartość/Ustawienia; trasa `local`, zadania i zdarzenia `local:<id>`)
                             # routing = `app.route` w stanie (bez URL)
    assets/                  # logo (SVG z makiety, wariant A), ikony pikselowe
```
`*` = po MVP (miejsce zarezerwowane).

### Moduły i odpowiedzialności
| Moduł (`blop-core`) | Odpowiedzialność | Wiedza |
|---------------------|------------------|--------|
| `auth` | rejestracja (API v3), logowanie Yggdrasil, odświeżanie, tokeny w keyringu | [drasl-auth-server](../02-minecraft/drasl-auth-server.md), [ADR-0008](../01-project/decisions/ADR-0008.md) |
| `meta` | manifest wersji, version JSON, scalanie, reguły | [mc-version-manifest](../02-minecraft/mc-version-manifest.md) |
| `download` | kolejka, hashe, retry, cache, limit prędkości | [mc-game-files](../02-minecraft/mc-game-files.md) |
| `java` | runtime Mojang, fallback Adoptium | [mc-java-runtime](../02-minecraft/mc-java-runtime.md) |
| `loaders` | `trait Loader { resolve(), install() }` → Fabric, NeoForge; Forge później | [mod-loaders](../03-modding/mod-loaders.md) |
| `packs` | katalog, manifest, podpis, walidacja | [modpack-manifest](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) |
| `sync` | planner (czysty) + executor (I/O, staging) | [mod-sync](../04-launcher/mod-sync.md) |
| `instances` | `instance.json`, ustawienia z hierarchią | [instance-settings](../04-launcher/instance-settings.md) |
| `launch` | komenda, proces gry, logi, kod wyjścia | [mc-launch-process](../02-minecraft/mc-launch-process.md) |
| `status` | ping serwera gry | [features](../07-product/features.md) F-19 |
| updater | `tauri-plugin-updater` w `src-tauri` | [self-update](../04-launcher/self-update.md) |

### Kontrakt UI ↔ rdzeń
- **Komendy** (asynchroniczne, zwracają `Result<T, AppError>`): `auth_register`, `auth_login`, `auth_logout`, `session_get`,
  `catalog_refresh`, `pack_state`, `pack_settings_get/set`, `pack_optional_set`, `play(packId)` (sync + launch jako jedno zadanie),
  `job_cancel`, `settings_get/set`, `system_info` (RAM), `updater_status/restart`.
- **Zdarzenia**: `job:progress {jobId, phase, done, total, bytesPerSec}`, `job:finished {jobId, result}`, `game:exited {code, crashed}`,
  `updater:ready {version}`, `deeplink:invite {code}`.
- **Błędy**: `AppError { code: "network" | "signature" | "hash" | "auth.invalid" | "auth.invite" | "java" | "game" | …, details }` — UI tłumaczy po `code` (i18n).

### Zasady
- `blop-core` nie zna Tauri: postęp przez `EventSink`, anulowanie przez `CancellationToken` → testy bez okna.
- Jedno aktywne zadanie „play/sync” na raz (blokada w `AppState`); single-instance plugin.
- Tokeny projektu generowane do CSS z `design-tokens.json` (skrypt w `tools/`), fonty dołączone lokalnie (bez Google Fonts w produkcji).
- Wszystkie teksty UI z `i18n/*.json` od pierwszego commita ([R-18](../01-project/requirements.md)).
- Logi: `tracing` → plik w `<data>/logs/` (rotacja); bez telemetrii. Wysyłka logów do admina (F-26) po MVP — endpoint na `packs.<domena>/api`.

### Stan (M0, 2026-12-11)
- Jest: workspace Cargo (`src-tauri`, `crates/blop-core`), `blop-core::{paths, events, error, packs}` (typy kontraktu ADR-0006, weryfikacja podpisu
  Ed25519 + `serial` + sha256 manifestu + bezpieczne ścieżki), testy kontraktowe na `schemas/examples`; powłoka Tauri z komendą `app_info`,
  `single-instance`, oknem bez dekoracji (własny TitleBar); UI: tokeny CSS generowane `tools/design_tokens.py`, fonty lokalne z `@fontsource-variable`
  (podzbiory latin + latin-ext), i18n PL/EN (własny lekki moduł), ikony z logo A (`tauri icon`).
- `tauri-specta` 2.0.0-rc.30: komendy wymagają tylko `#[tauri::command]`; błędy komend przychodzą jako odrzucona obietnica z `AppError`
  (wrapper `src/lib/api/client.ts` → `CoreError`). Bindings regeneruje `cargo test -p blop-launcher`, CI sprawdza zgodność z commitem.
- Klucze katalogu i adres w czasie builda (`src-tauri/build.rs`: `BLOP_CATALOG_URL`, `BLOP_CATALOG_PUBKEYS`; w dev klucz z `server/data/secrets`).
- Identyfikator aplikacji Tauri: `io.github.kassek-dev.blop-launcher` (folder danych i tak liczy `blop-core::paths`, ADR-0008).
- UI używa TypeScript 6 (svelte-check nie działa z natywnym TS 7).

## Wpływ na launcher

- Kolejność implementacji (M1–M5) idzie po modułach: `paths/http/download/meta/java/launch` → `auth` → `packs/sync/loaders::fabric` → `loaders::neoforge` → UI.
- Testy kontraktowe w `crates/blop-core/tests/` czytają `schemas/examples/*` — zmiana formatu psuje testy po obu stronach.

## Otwarte pytania

- [x] Mapowanie modułów na foldery → jak wyżej (2026-12-11).
- [x] Format logów / telemetria → `tracing` do pliku, **bez telemetrii**; wysyłka logów do admina po MVP (F-26).
- [x] Internacjonalizacja → **PL + EN** ([R-18](../01-project/requirements.md)); pliki `src/lib/i18n/pl.json`, `en.json`.
- [ ] Biblioteka i18n: `svelte-i18n` czy własny loader (decyzja przy M5, techniczna).

## Powiązane

- [Architektura](architecture-overview.md), [Przepływy danych](data-flows.md) — kontekst.
- [Technologie](../06-tech/tech-stack-options.md), [ADR-0008](../01-project/decisions/ADR-0008.md).
- [Synchronizacja](../04-launcher/mod-sync.md), [Uruchamianie](../02-minecraft/mc-launch-process.md) — kluczowe moduły.
- [Widoki](../07-product/views.md), [Design system](../05-design/design-system.md) — UI.
