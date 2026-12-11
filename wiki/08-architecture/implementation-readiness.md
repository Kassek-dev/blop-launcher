---
id: implementation-readiness
title: Gotowość do wdrożenia — luki i spike'i
category: architecture
status: draft
updated: 2026-12-11
depends_on: [architecture-overview, mvp]
related: [app-structure, vps-server, ci-release, drasl-auth-server, mod-loaders, mc-java-runtime, data-flows]
sources: []
---

# Gotowość do wdrożenia — luki i spike'i

> **TL;DR:** Wszystkie decyzje właściciela potrzebne do MVP są podjęte. Zostały **niewiadome techniczne** —
> każda przypisana do kamienia (M0–M6) jako spike z kryterium sukcesu i planem B. Żadna nie blokuje startu M0.

## Kontekst

Etap 8 kończy się listą „czego jeszcze nie wiemy”. Decyzje: [ADR-0006](../01-project/decisions/ADR-0006.md), [ADR-0007](../01-project/decisions/ADR-0007.md),
[ADR-0008](../01-project/decisions/ADR-0008.md); kamienie: [mvp](../07-product/mvp.md).

## Szczegóły

### Spike'i i weryfikacje
| # | Niewiadoma | Kamień | Kryterium sukcesu | Plan B |
|---|------------|--------|-------------------|--------|
| S-1 | Drasl 4.x: `POST /drasl/api/v3/users` z kodem bez tokenu admina | M0 | rejestracja w dev-stacku | otwarcie strony `/web/registration?invite=` |
| S-2 | Ingress: tunel przekazuje TCP 80/443, Let's Encrypt HTTP-01 działa | M6 (przed betą) | certyfikat dla `packs.` i `auth.` | `Caddyfile.behind-proxy` lub DNS-01 |
| S-3 | authlib-injector na kliencie 1.21.x (Fabric) i serwerze `itzg` → wejście na serwer kontem Drasl | M0/M2 | gracz z dev-stacku wchodzi na testowy serwer | Loki / argumenty `-Dminecraft.api.*` |
| S-4 | Runtime Java Mojanga: manifest `all.json`, komponenty dla 1.21.x (`java-runtime-delta`) na Win/Linux | M1 | pobrany JRE uruchamia vanilla | Adoptium |
| S-5 | Uruchamianie vanilla 1.21.x z Rusta (argumenty, natives, assety) | M1 | okno gry, wejście do świata | — (krytyczne) |
| S-6 | NeoForge: instalator i processors bez GUI (uruchomienie `installer.jar --install-client` vs własna implementacja processors) | M4 | instancja NeoForge 1.21.1 startuje | wywołanie oficjalnego instalatora w trybie headless |
| S-7 | Tauri updater na AppImage + NSIS (per-user) | M6 | aktualizacja 0.0.1 → 0.0.2 bez interwencji | ręczne pobranie z linku |
| S-8 | keyring na Linux bez Secret Service (np. czysty WM) | M2 | tokeny zachowane po restarcie | plik `0600` |
| S-9 | Deep link `blop://` na Windows (NSIS) i Linux (AppImage/.deb — wpis `.desktop`) | M5 | kliknięcie linku otwiera launcher z kodem | wklejenie kodu ręcznie |
| S-10 | Wersje 26.x MC (nowa numeracja, brak obfuskacji, wymagania Javy) | po MVP | — | MVP celuje w 1.21.x |

### Wyniki spike'ów
| # | Wynik | Data | Dowód |
|---|-------|------|-------|
| S-1 | ✅ **Zaliczony** na Drasl 4.0.2: rejestracja z kodem bez tokenu admina, odrzucenie bez kodu i ponownego użycia kodu, Yggdrasil authenticate/validate/refresh, API login | 2026-12-11 | `server/dev.sh smoke` (też w CI) |
| S-4 | ✅ **Zaliczony (Linux)**: runtime Mojanga `java-runtime-delta` z `all.json`; plan B Adoptium (Temurin 21, tar.gz) też działa. Windows: Mojang `javaw.exe` + Adoptium zip ✅ (workflow `spike-install`) | 2026-12-11 | `cargo run -p blop-core --example vanilla [-- --adoptium]` |
| S-5 | ✅ **Zaliczony (Linux)**: vanilla 1.21.4 uruchomiona z Rusta (biblioteki, assety, log4j, offline), kod wyjścia 0. Windows: instalacja 23 s / weryfikacja 2,3 s ✅, samo okno gry — do sprawdzenia przez właściciela | 2026-12-11 | j.w., panel „Uruchom vanilla (dev)” w aplikacji |
| S-3 | ✅ **Zaliczony**: serwer itzg Fabric 1.21.4 + authlib-injector 1.2.8; klient vanilla 1.21.4 uruchomiony przez `blop-core` z kontem Drasl (`-javaagent` + prefetch metadanych) wchodzi Quick Play na `localhost:25565` — serwer loguje UUID z Drasla, „kass joined the game” | 2026-12-11 | `server/dev.sh game`, `cargo run -p blop-core --example account -- play --server localhost:25565` |
| S-6 | ✅ **Zaliczony (Linux)**: własne wykonanie processorów instalatora NeoForge 21.1.268 (MC 1.21.1); paczka z Sodium + FerriteCore startuje do menu. Windows: instalacja z processorami ✅ w 38 s (workflow `spike-install`), okno gry — do sprawdzenia przez właściciela | 2026-12-11 | `--example pack -- play blop-neo`, `--example vanilla -- 1.21.1 x --loader neoforge:21.1.268` |
| S-7 | ✅ **Zaliczony (Linux, AppImage)**: build 0.1.0 i 0.1.1 z jednorazowym kluczem minisign, lokalny `latest.json`; stara wersja przy starcie znalazła 0.1.1, pobrała i zweryfikowała podpis, po zamknięciu okna podmieniła plik AppImage (suma = 0.1.1), nowa wersja startuje i nie widzi aktualizacji. `requireSignedVersion` włączone (ochrona przed downgrade). Windows NSIS — sprawdzenie przy pierwszych wydaniach (beta) | 2026-12-11 | `tauri build --config <test> --bundles appimage`, log `update: … installing` |
| S-9 | 🟡 **Zaimplementowany**: `tauri-plugin-deep-link` (schemat `blop`) + `single-instance` (drugie uruchomienie przekazuje URL), parsowanie `blop://invite/<kod>` z testem, kod trafia do formularza rejestracji (też przy zimnym starcie). Rejestracja w runtime na Linuksie/dev; NSIS i .deb rejestrują schemat przy instalacji — sprawdzenie na zbudowanym instalatorze w M6 | 2026-12-11 | `events::invite_from_url` (test), widok Register |
| S-8 | ✅ **Zaliczony (Linux)**: token w Secret Service (KWallet, `keyring` 3.6, czysty Rust/zbus); bez D-Bus (`DBUS_SESSION_BUS_ADDRESS` niedostępny) zapis do `<data>/account.token` z prawami `0600`, `status`/`logout` działają. Windows: Credential Manager — do sprawdzenia w aplikacji | 2026-12-11 | `--example account` |

Odkrycie przy S-3: Drasl odsyła authlib-injector (nagłówek ALI) na swój `BaseURL`, więc serwer gry musi widzieć `https://auth.<domena>`
z zaufanym certyfikatem — na produkcji spełnione (Let's Encrypt), w dev: aliasy sieci Dockera + truststore z CA Caddy.

### Rzeczy do przygotowania przez właściciela
M0–M5 działają w całości lokalnie na `server/compose.dev.yaml` (Caddy z `tls internal` na `*.localhost`,
Drasl, serwer MC `itzg` z authlib-injector) — prawdziwa infrastruktura nie jest potrzebna do developmentu.

| Zadanie | Potrzebne od | Do tego czasu w dev |
|---------|--------------|---------------------|
| 🧑 Klucz API CurseForge (CurseForge for Studios) → `server/data/secrets/` | M3, tylko dla modów z CF | paczki testowe wyłącznie z Modrinth |
| 🧑 Subdomeny `auth.` i `packs.` w DNS → publiczny punkt wejścia | M6 (beta) | `auth.localhost`, `packs.localhost` |
| 🧑 VM na Proxmoxie (Debian 13, Docker), przekierowanie TCP 80/443 przez WireGuard | M6 (beta) | ten sam compose lokalnie |
| 🧑 Maszyna dla serwera gry z możliwością dodania `-javaagent` | M6 (beta) | kontener `itzg/minecraft-server` w compose |

### Ryzyka
| Ryzyko | Wpływ | Mitigacja |
|--------|-------|-----------|
| Domowe łącze / awaria Proxmoxa | brak aktualizacji i logowania | gra offline na zainstalowanej wersji; ważne tokeny; kopie zapasowe |
| Zmiany API Drasla między wersjami | rejestracja/logowanie | przypięta wersja obrazu Drasla; testy kontraktowe w dev-stacku |
| Mody CF bez dystrybucji | brak moda w paczce | `pack-builder check` + zamienniki z Modrinth |
| SmartScreen na Windows | nieufność graczy | instrukcja instalacji; ewentualny certyfikat później |

### Plan M0 (pierwsze zadania wdrożenia) — ✅ zrobione 2026-12-11
1. ✅ Szkielet monorepo: `app/` (Tauri 2 + Svelte 5 + workspace Cargo z `blop-core`), `server/`, `tools/pack-builder/`, `.github/workflows/ci.yml`.
2. ✅ `server/compose.dev.yaml` + `dev.sh`: Caddy (lokalne CA dla `*.localhost`), Drasl 4.0.2 (RequireInvite, seed admina i kodu), serwer MC Fabric 1.21.4 z authlib-injector.
3. ✅ pack-builder: `keygen`, `init`, `add` (Modrinth + zależności, direct), `remove`, `update`, `release`, `verify` → `public/` w dev-stacku.
4. ✅ S-1, S-3, S-4, S-5, S-6, S-8 (Linux). S-2 przy wdrożeniu na VM, przed betą.

### Następny kamień: M1 — rdzeń vanilla
`blop-core`: `http` (reqwest, retry), `download` (kolejka, hashe, cache), `meta` (version manifest, version JSON), `java` (runtime Mojanga — S-4),
`launch` (S-5) → uruchomienie vanilla 1.21.4 z launchera (bez kont: tryb offline tylko w dev).

## Wpływ na launcher

- Etap 9 może zacząć się od M0 bez dalszych decyzji właściciela.

## Otwarte pytania

- [ ] Wynik spike'ów S-2…S-9 — aktualizować tabelę „Wyniki spike'ów” w trakcie M1–M6 (S-1, S-3, S-4, S-5, S-6, S-7 Linux, S-8 ✅; S-9 zaimplementowany, test instalatora w M6).

## Powiązane

- [Architektura](architecture-overview.md), [Przepływy](data-flows.md), [Struktura aplikacji](app-structure.md).
- [Serwer VPS](vps-server.md), [CI/CD](ci-release.md), [MVP](../07-product/mvp.md).
- [Drasl](../02-minecraft/drasl-auth-server.md), [Loadery](../03-modding/mod-loaders.md), [Java](../02-minecraft/mc-java-runtime.md).
